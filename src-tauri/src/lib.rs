//! 译界：应用入口、托盘、全局快捷键、浮窗与截图窗口管理。

mod cache;
mod commands;
pub mod config;
mod dictionary;
mod error;
mod examples;
mod hotkeys;
pub mod model;
pub mod offline_mt;
mod pronunciation;
mod screenshot;
pub mod selection;
mod state;
mod store;
mod textdb;
mod tray_ghosts;
mod vocabulary;

use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::config::Shortcuts;
use crate::state::{AppState, PendingPopup};

struct ComApartment;

impl ComApartment {
    fn initialize() -> error::AppResult<Self> {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()
            .map_err(|e| error::AppError::msg(format!("初始化 Windows COM 失败: {e}")))?;
        Ok(Self)
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
}

pub fn run() {
    let mut builder = tauri::Builder::default();

    // 单实例插件必须最先注册
    builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if argv.iter().any(|arg| arg == "--quit") {
            quit_app(app);
        } else {
            show_main(app);
        }
    }));

    builder = builder
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let cfg = app.state::<AppState>().config.lock().map(|c| c.shortcuts.clone()).unwrap_or_default();
                    let action = action_for(&cfg, *shortcut);
                    log::info!("快捷键触发: {:?}", action);
                    match action {
                        Action::Translate => on_translate(app, Ok(selection::foreground_window())),
                        Action::Screenshot => on_screenshot_hotkey(app),
                        Action::MainWindow => show_main(app),
                        Action::None => {}
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_log::Builder::new()
                .target(tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                    file_name: Some("light-translate".into()),
                }))
                .level(log::LevelFilter::Info)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_init_info,
            commands::get_config,
            commands::save_config,
            commands::validate_shortcut,
            commands::suspend_shortcuts,
            commands::resume_shortcuts,
            commands::probe_shortcut,
            commands::query_text,
            commands::take_pending_popup,
            commands::vocabulary_list,
            commands::vocabulary_get,
            commands::vocabulary_add,
            commands::vocabulary_add_from_lookup,
            commands::vocabulary_update,
            commands::vocabulary_delete,
            commands::vocabulary_retranslate,
            commands::vocabulary_import,
            commands::vocabulary_export,
            commands::vocabulary_set_location,
            commands::open_path,
            commands::clear_cache,
            commands::take_screenshot,
            commands::crop_screenshot,
            commands::release_screenshot,
            commands::show_main_window,
            commands::open_popup_with_text,
            commands::pin_popup,
            commands::popup_pinned_ready,
            commands::open_learn_mini,
        ])
        .setup(|app| {
            // 安装/卸载程序用 `译界 --quit` 通知正在运行的实例正常退出；没有运行中的实例时直接结束，不创建托盘。
            if std::env::args().any(|arg| arg == "--quit") {
                std::process::exit(0);
            }
            let handle = app.handle().clone();

            // 配置、词库、缓存
            let (cfg, notice) = config::load(&handle).unwrap_or_else(|e| {
                log::error!("读取配置失败: {}", e);
                (config::Config::default(), None)
            });
            if let Some(n) = &notice {
                log::warn!("{}", n);
            }
            let vocab_path = config::vocabulary_path(&handle, &cfg);
            let (vocab, vocab_notice) = vocabulary::Vocabulary::load(&vocab_path, &config::vocabulary_backups_dir(&handle, &vocab_path))?;
            if let Some(n) = &vocab_notice {
                log::warn!("{}", n);
            }
            let cache = cache::Cache::load(&config::cache_path(&handle), cfg.cache.max_entries)?;

            app.manage(AppState {
                startup_notice: Mutex::new([notice, vocab_notice].into_iter().flatten().reduce(|a, b| format!("{a}；{b}"))),
                config: Mutex::new(cfg),
                settings_write: tokio::sync::Mutex::new(()),
                selection_capture: tokio::sync::Mutex::new(()),
                screenshot_capture: tokio::sync::Mutex::new(()),
                vocab: vocabulary::VocabState(Mutex::new(vocab)),
                cache: cache::CacheState(Mutex::new(Some(cache))),
                pending_popup: Mutex::new(None),
                screenshot: Mutex::new(None),
                pending_page: Mutex::new(None),
                pinned_popups: Mutex::new(Vec::new()),
                quitting: std::sync::atomic::AtomicBool::new(false),
            });

            // 快捷键注册失败不阻止启动：降级为启动提示，用户可在设置中换键
            if let Err(e) = register_shortcuts(&handle) {
                log::warn!("{}", e);
                let merged = app
                    .state::<AppState>()
                    .startup_notice
                    .lock()
                    .ok()
                    .and_then(|mut n| n.take())
                    .map(|prev| format!("{}；{}", prev, e))
                    .unwrap_or_else(|| e.to_string());
                if let Ok(mut n) = app.state::<AppState>().startup_notice.lock() {
                    *n = Some(merged);
                }
            }
            if let Err(e) = selection::track_foreground() {
                log::warn!("{e}");
            }
            build_tray(app.handle())?;
            tray_ghosts::sweep();

            // 主窗口按需创建：开机自启或设置「启动时最小化」时不弹出
            let hidden = std::env::args().any(|a| a == "--autostart")
                || app.state::<AppState>().config.lock().map(|c| c.behavior.start_minimized).unwrap_or(false);
            if !hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    let behavior = state.config.lock().map(|c| c.behavior.clone()).unwrap_or_default();
                    match event {
                        tauri::WindowEvent::CloseRequested { api, .. } => {
                            if !behavior.close_to_tray {
                                api.prevent_close();
                                state.quitting.store(true, std::sync::atomic::Ordering::Release);
                                window.app_handle().exit(0);
                            }
                        }
                        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(false)
                            if behavior.minimize_to_tray && window.is_minimized().unwrap_or(false) =>
                        {
                            let _ = window.hide();
                        }
                        _ => {}
                    }
                }
            }
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == "ocr" {
                    if let Ok(mut g) = window.app_handle().state::<AppState>().screenshot.lock() {
                        *g = None;
                    }
                }
            }
        });

    let app = builder.build(tauri::generate_context!()).expect("error while building tauri application");
    app.run(|handle, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            // 所有窗口关闭后默认退出进程；拦截退出让托盘与热键常驻。
            // 最后一个窗口关闭时保留托盘与全局快捷键。
            let quitting = handle
                .try_state::<AppState>()
                .map(|s| s.quitting.load(std::sync::atomic::Ordering::SeqCst))
                .unwrap_or(false);
            if quitting {
                offline_mt::unload();
            } else {
                api.prevent_exit();
            }
        }
    });
}

/// 正常退出：标记退出意图后结束进程。托盘图标由 Tauri 在退出清理时释放，Windows 随之删除图标。
fn quit_app(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.quitting.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    app.exit(0);
}

/// 窗口关闭/弹窗关闭后，闲置多久卸载离线模型（秒）
// ---------- 快捷键 ----------

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Action {
    Translate,
    Screenshot,
    MainWindow,
    None,
}

fn action_for(cfg: &Shortcuts, triggered: tauri_plugin_global_shortcut::Shortcut) -> Action {
    let matches = |s: &str| hotkeys::parse_shortcut(s).map(|x| x == triggered).unwrap_or(false);
    if matches(&cfg.translate) {
        Action::Translate
    } else if matches(&cfg.screenshot) {
        Action::Screenshot
    } else if matches(&cfg.main_window) {
        Action::MainWindow
    } else {
        Action::None
    }
}

/// 根据配置重新注册全部全局快捷键
pub fn register_shortcuts(app: &AppHandle) -> error::AppResult<()> {
    let cfg = app.state::<AppState>().config.lock().map(|c| c.shortcuts.clone()).unwrap_or_default();
    let mut failed = Vec::new();
    for (name, text) in hotkeys::configured(&cfg) {
        match hotkeys::parse_shortcut(text) {
            Ok(sc) => {
                if app.global_shortcut().is_registered(sc) {
                    failed.push(format!("{}（{}）与另一项快捷键重复", name, text));
                } else if let Err(e) = app.global_shortcut().register(sc) {
                    log::warn!("注册快捷键「{}」({}) 失败: {}", name, text, e);
                    failed.push(format!("{}（{}）可能与其他软件冲突", name, text));
                }
            }
            Err(e) => failed.push(format!("{}：{}", name, e)),
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(error::AppError::msg(format!("部分快捷键未生效：{}", failed.join("；"))))
    }
}

/// 先尝试注册全部新按键。失败时注销已经加入的按键，保留旧配置。
fn replace_shortcuts<F>(app: &AppHandle, old: &Shortcuts, new: &Shortcuts, commit: F) -> error::AppResult<()>
where
    F: FnOnce() -> error::AppResult<()>,
{
    let desired = hotkeys::parse_config(new)?;
    let shortcuts = app.global_shortcut();
    let mut added = Vec::new();
    let release = |shortcut| {
        if let Err(e) = shortcuts.unregister(shortcut) {
            log::warn!("注销快捷键 {:?} 失败: {}", shortcut, e);
        }
    };

    for (name, shortcut) in &desired {
        if !shortcuts.is_registered(*shortcut) {
            if let Err(e) = shortcuts.register(*shortcut) {
                for registered in added { release(registered); }
                log::warn!("注册快捷键「{}」失败: {}", name, e);
                return Err(error::AppError::msg(format!("「{name}」的快捷键注册失败，可能已被其他软件占用")));
            }
            added.push(*shortcut);
        }
    }
    if let Err(e) = commit() {
        for registered in added { release(registered); }
        return Err(e);
    }
    for (_, text) in hotkeys::configured(old) {
        if let Ok(shortcut) = hotkeys::parse_shortcut(text) {
            if shortcuts.is_registered(shortcut) && !desired.iter().any(|(_, key)| *key == shortcut) {
                release(shortcut);
            }
        }
    }
    Ok(())
}

// ---------- 划词翻译 ----------

fn on_translate(app: &AppHandle, target: error::AppResult<isize>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(_capture) = state.selection_capture.try_lock() else { return };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let (cx, cy) = uiautomation::inputs::Mouse::get_cursor_pos().map(|p| (p.get_x(), p.get_y())).unwrap_or((200, 200));
            let text = target.and_then(selection::capture_from);
            (text, cx, cy)
        })
        .await;
        let (text, cx, cy) = match result {
            Ok(v) => v,
            Err(e) => (Err(error::AppError::msg(format!("后台任务失败: {}", e))), 200, 200),
        };
        let pending = match text {
            Ok(t) if !t.trim().is_empty() => PendingPopup { text: Some(t), error: None, cursor_x: cx, cursor_y: cy },
            Ok(_) => PendingPopup { text: None, error: Some("选中的内容为空".into()), cursor_x: cx, cursor_y: cy },
            Err(e) => PendingPopup { text: None, error: Some(e.to_string()), cursor_x: cx, cursor_y: cy },
        };
        if let Ok(mut p) = app.state::<AppState>().pending_popup.lock() {
            *p = Some(pending);
        }
        if let Err(e) = show_popup(&app, cx, cy) {
            log::error!("打开翻译浮窗失败: {}", e);
        }
    });
}

/// 在鼠标附近显示翻译浮窗（已存在则复用并通知）。label 用于区分钉住的独立窗口。
pub fn show_popup(app: &AppHandle, cursor_x: i32, cursor_y: i32) -> Result<(), String> {
    show_popup_with_label(app, cursor_x, cursor_y, "popup")
}

pub fn show_popup_with_label(app: &AppHandle, cursor_x: i32, cursor_y: i32, label: &str) -> Result<(), String> {
    let existing = app.get_webview_window(label);
    if let Some(w) = existing {
        let _ = w.show();
        let _ = w.unminimize();
        let (px, py) = popup_physical_pos(app, cursor_x, cursor_y, 480.0, 320.0);
        let _ = w.set_position(tauri::PhysicalPosition::new(px, py));
        let _ = w.set_focus();
        let _ = w.emit("popup-request", ());
        return Ok(());
    }

    let (px, py) = popup_physical_pos(app, cursor_x, cursor_y, 480.0, 320.0);
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("翻译")
        .inner_size(480.0, 320.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .and_then(|w| {
            w.set_position(tauri::PhysicalPosition::new(px, py))?;
            w.show()?;
            w.set_focus()
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 计算浮窗的物理坐标：鼠标右下方放不下时放到左上方，并限制在显示器内
fn popup_physical_pos(app: &AppHandle, px: i32, py: i32, w: f64, h: f64) -> (i32, i32) {
    let (scale, mon_x, mon_y, mon_w, mon_h) = match app.monitor_from_point(px as f64, py as f64) {
        Ok(Some(m)) => {
            let pos = m.position();
            let size = m.size();
            (m.scale_factor(), pos.x, pos.y, size.width as f64, size.height as f64)
        }
        _ => (1.0, 0, 0, 1920.0, 1080.0),
    };
    let pw = w * scale;
    let ph = h * scale;
    let mut x = px as f64 + 16.0;
    if x + pw > (mon_x as f64 + mon_w) {
        x = (px as f64 - 16.0 - pw).max(mon_x as f64);
    }
    let mut y = py as f64 + 20.0;
    if y + ph > (mon_y as f64 + mon_h) {
        y = (py as f64 - 20.0 - ph).max(mon_y as f64);
    }
    (x as i32, y as i32)
}

// ---------- 截图翻译 ----------

fn on_screenshot_hotkey(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(_capture) = state.screenshot_capture.try_lock() else { return };
        if let Some(w) = app.get_webview_window("ocr") {
            let _ = w.set_focus();
            return;
        }
        let captured = tauri::async_runtime::spawn_blocking(screenshot::capture_screen).await;
        let error = match captured {
            Ok(Ok(sc)) => {
                let Ok(mut slot) = state.screenshot.lock() else { return };
                *slot = Some(Arc::new(sc));
                drop(slot);
                match open_screenshot_window(&app) {
                    Ok(()) => return,
                    Err(e) => {
                        if let Some(w) = app.get_webview_window("ocr") { let _ = w.close(); }
                        if let Ok(mut slot) = state.screenshot.lock() { *slot = None; }
                        format!("打开截图窗口失败: {e}")
                    }
                }
            }
            Ok(Err(e)) => e.to_string(),
            Err(e) => format!("截图任务失败: {e}"),
        };
        log::warn!("{}", error);
        let (cx, cy) = uiautomation::inputs::Mouse::get_cursor_pos()
            .map(|p| (p.get_x(), p.get_y())).unwrap_or((200, 200));
        if let Ok(mut pending) = state.pending_popup.lock() {
            *pending = Some(PendingPopup { text: None, error: Some(error), cursor_x: cx, cursor_y: cy });
        }
        let _ = show_popup(&app, cx, cy);
    });
}

/// 创建覆盖虚拟屏幕的遮罩。先设物理尺寸和位置，再显示窗口。
fn open_screenshot_window(app: &AppHandle) -> Result<(), String> {
    let sc = app.state::<AppState>().screenshot.lock().map(|g| g.clone()).map_err(|e| e.to_string())?;
    let sc = sc.ok_or_else(|| "截图已失效".to_string())?;
    let w = WebviewWindowBuilder::new(app, "ocr", WebviewUrl::App("index.html".into()))
        .title("截图翻译")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?;
    w.set_position(tauri::PhysicalPosition::new(sc.origin_x, sc.origin_y))
        .and_then(|_| w.set_size(tauri::PhysicalSize::new(sc.width, sc.height)))
        .and_then(|_| w.show())
        .and_then(|_| w.set_focus())
        .map_err(|e| e.to_string())
}

// ---------- 托盘与主窗口 ----------

struct TrayShortcuts {
    translate: MenuItem<tauri::Wry>,
    screenshot: MenuItem<tauri::Wry>,
    show: MenuItem<tauri::Wry>,
}

fn tray_label(app: &AppHandle, name: &str, key: &str) -> String {
    if hotkeys::parse_shortcut(key).is_ok_and(|s| app.global_shortcut().is_registered(s)) {
        format!("{name}  ({key})")
    } else {
        name.to_string()
    }
}

fn refresh_tray_shortcuts(app: &AppHandle, cfg: &Shortcuts) {
    if let Some(items) = app.try_state::<TrayShortcuts>() {
        for (item, name, key) in [
            (&items.translate, "划词翻译", &cfg.translate),
            (&items.screenshot, "截图翻译", &cfg.screenshot),
            (&items.show, "打开主窗口", &cfg.main_window),
        ] {
            if let Err(e) = item.set_text(tray_label(app, name, key)) {
                log::warn!("更新托盘快捷键显示失败: {e}");
            }
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let cfg = app.state::<AppState>().config.lock().map(|c| c.shortcuts.clone()).unwrap_or_default();
    let show = MenuItem::with_id(app, "show", tray_label(app, "打开主窗口", &cfg.main_window), true, None::<&str>)?;
    let translate = MenuItem::with_id(app, "translate", tray_label(app, "划词翻译", &cfg.translate), true, None::<&str>)?;
    let screenshot_item = MenuItem::with_id(app, "screenshot", tray_label(app, "截图翻译", &cfg.screenshot), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &translate, &screenshot_item, &sep, &settings, &sep2, &quit])?;

    TrayIconBuilder::new()
        .icon(app.default_window_icon().cloned().ok_or_else(|| tauri::Error::AssetNotFound("default icon".into()))?)
        .tooltip("译界")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "translate" => on_translate(app, selection::restore_previous_app()),
            "screenshot" => on_screenshot_hotkey(app),
            "settings" => open_settings(app),
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
            match event {
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
                    show_main(tray.app_handle());
                }
                // 右键弹出偶发被 Windows 吞掉（焦点被抢时），800ms 后检测菜单是否弹出，没弹则手动补一次。
                TrayIconEvent::Click { id, button: MouseButton::Right, button_state: MouseButtonState::Up, .. } => {
                    let handle = tray.app_handle().clone();
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                        if tray_menu_visible() {
                            return;
                        }
                        if let Some(icon) = handle.tray_by_id(&id) {
                            let _ = icon.show_menu();
                        }
                    });
                }
                _ => {}
            }
        })
        .build(app)?;
    app.manage(TrayShortcuts { translate, screenshot: screenshot_item, show });
    Ok(())
}

/// 托盘「设置」：标记目标页面，打开主窗口并通知前端
fn open_settings(app: &AppHandle) {
    if let Some(s) = app.try_state::<AppState>() {
        if let Ok(mut p) = s.pending_page.lock() {
            *p = Some("settings".into());
        }
    }
    show_main(app);
    let _ = app.emit("open-settings", ());
}

/// 当前是否有托盘右键菜单（Win32 弹出菜单类 #32768）可见。
#[cfg(windows)]
fn tray_menu_visible() -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
    let class: Vec<u16> = "#32768\0".encode_utf16().collect();
    unsafe {
        let hwnd: HWND = FindWindowW(
            windows::core::PCWSTR::from_raw(class.as_ptr()),
            windows::core::PCWSTR::null(),
        )
        .unwrap_or_default();
        !hwnd.0.is_null() && IsWindowVisible(hwnd).as_bool()
    }
}

#[cfg(not(windows))]
fn tray_menu_visible() -> bool {
    true
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let scale_pct = app
        .try_state::<AppState>()
        .and_then(|state| state.config.lock().ok().map(|cfg| cfg.window_scale_pct))
        .unwrap_or(100);
    let (width, height) = main_window_size(app, scale_pct);
    // 主窗口不存在时按需创建；关闭即销毁，进程保留在托盘
    let result = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("译界")
        .decorations(false)
        .inner_size(width, height)
        .min_inner_size(MAIN_WINDOW_WIDTH * MIN_SCALE_PCT / 100.0, MAIN_WINDOW_HEIGHT * MIN_SCALE_PCT / 100.0)
        .center()
        .visible(false)
        .build()
        .and_then(|w| {
            // 关闭前把当前宽度折算成缩放百分比，下次打开恢复
            let app_handle = app.clone();
            w.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    if let Some(window) = app_handle.get_webview_window("main") {
                        let resting = !window.is_maximized().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
                        if let (true, Ok(size)) = (resting, window.inner_size()) {
                            let logical_w = size.width as f64 / window.scale_factor().unwrap_or(1.0);
                            let scale_pct = ((logical_w / MAIN_WINDOW_WIDTH) * 100.0).round().max(MIN_SCALE_PCT) as u32;
                            if let Some(state) = app_handle.try_state::<AppState>() {
                                if let Ok(mut cfg) = state.config.lock() {
                                    cfg.window_scale_pct = scale_pct;
                                    let _ = crate::config::save(&app_handle, &cfg);
                                }
                            }
                        }
                    }
                }
            });
            w.show()?;
            w.set_focus()
        });
    if let Err(e) = result {
        log::error!("创建主窗口失败: {}", e);
    }
}

const MAIN_WINDOW_WIDTH: f64 = 860.0;
const MAIN_WINDOW_HEIGHT: f64 = 470.0;
const MIN_SCALE_PCT: f64 = 85.0;

/// 按缩放百分比计算主窗口逻辑尺寸，超出屏幕工作区时收缩到工作区大小（相当于最大化）。
fn main_window_size(app: &AppHandle, scale_pct: u32) -> (f64, f64) {
    let factor = (scale_pct as f64).max(MIN_SCALE_PCT) / 100.0;
    let (mut width, mut height) = (MAIN_WINDOW_WIDTH * factor, MAIN_WINDOW_HEIGHT * factor);
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let work_area = monitor.work_area();
        let dpi = monitor.scale_factor();
        width = width.min(work_area.size.width as f64 / dpi);
        height = height.min(work_area.size.height as f64 / dpi);
    }
    (width, height)
}

/// 设置里改了缩放百分比时，立即调整已打开的主窗口（最大化状态下不动）。
pub fn apply_main_window_scale(app: &AppHandle, scale_pct: u32) {
    // 窗口操作交给主线程执行，避免命令线程与主线程互相等待
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(window) = app_handle.get_webview_window("main") else { return };
        if window.is_maximized().unwrap_or(false) {
            return;
        }
        let (width, height) = main_window_size(&app_handle, scale_pct);
        let _ = window.set_size(tauri::LogicalSize::new(width, height));
        let _ = window.center();
    });
}

/// 钉住浮窗数量上限：超出配置时最早钉住的自动关闭。
/// 用全局状态记录钉住窗口的 label（按钉住顺序），超出上限关闭最早的。
pub fn enforce_pin_limit(app: &AppHandle) {
    let limit = app
        .try_state::<AppState>()
        .and_then(|s| s.config.lock().ok().map(|c| c.pin_limit))
        .unwrap_or(5)
        .clamp(1, 10);
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut pinned) = state.pinned_popups.lock() {
            // 清理已关闭的窗口
            pinned.retain(|label| app.get_webview_window(label).is_some());
            while pinned.len() > limit {
                let label = pinned.remove(0);
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.close();
                }
            }
        }
    }
}

/// 记录一个新钉住的浮窗 label。
pub fn register_pinned_popup(app: &AppHandle, label: String) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut pinned) = state.pinned_popups.lock() {
            pinned.retain(|l| l != &label);
            pinned.push(label);
        }
    }
    enforce_pin_limit(app);
}
