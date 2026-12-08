//! 译界：应用入口与启动装配。
//!
//! 分层：
//! - 基础：`error`、`model`、`store`、`textdb`
//! - 数据：`config`、`vocabulary`、`cache`、`dictionary`、`examples`、`pronunciation`、`offline_mt`
//! - 系统：`selection`、`screenshot`、`hotkeys`、`tray_ghosts`
//! - 界面编排：`app_windows`、`tray`、`shortcuts`、`actions`
//! - 前端接口：`commands`

mod actions;
mod app_windows;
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
mod shortcuts;
mod state;
mod store;
mod textdb;
mod tray;
mod tray_ghosts;
mod vocabulary;

use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::ShortcutState;

use crate::state::AppState;

/// WebView2 启动参数。界面是静态内容，关闭 GPU 加速后窗口打开时可少占约 85 MB 内存。
/// 用户已自行设置该环境变量时不覆盖。
const WEBVIEW_ARGS_ENV: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
const WEBVIEW_ARGS: &str = "--disable-gpu";

pub fn run() {
    if std::env::var_os(WEBVIEW_ARGS_ENV).is_none() {
        std::env::set_var(WEBVIEW_ARGS_ENV, WEBVIEW_ARGS);
    }

    let builder = tauri::Builder::default()
        // 单实例插件必须最先注册
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.iter().any(|arg| arg == "--quit") {
                actions::quit_app(app);
            } else {
                app_windows::show_main(app);
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        shortcuts::dispatch(app, *shortcut);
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
            commands::settings::get_init_info,
            commands::settings::get_config,
            commands::settings::save_config,
            commands::settings::validate_shortcut,
            commands::settings::suspend_shortcuts,
            commands::settings::resume_shortcuts,
            commands::settings::probe_shortcut,
            commands::settings::open_path,
            commands::settings::clear_cache,
            commands::query::query_text,
            commands::query::take_pending_popup,
            commands::vocab::vocabulary_list,
            commands::vocab::vocabulary_get,
            commands::vocab::vocabulary_add,
            commands::vocab::vocabulary_add_from_lookup,
            commands::vocab::vocabulary_update,
            commands::vocab::vocabulary_delete,
            commands::vocab::vocabulary_retranslate,
            commands::vocab::vocabulary_import,
            commands::vocab::vocabulary_export,
            commands::vocab::vocabulary_set_location,
            commands::screenshot::take_screenshot,
            commands::screenshot::crop_screenshot,
            commands::screenshot::release_screenshot,
            commands::popups::show_main_window,
            commands::popups::open_popup_with_text,
            commands::popups::pin_popup,
            commands::popups::popup_pinned_ready,
            commands::popups::open_learn_mini,
        ])
        .setup(setup)
        .on_window_event(app_windows::handle_window_event);

    let app = builder.build(tauri::generate_context!()).expect("error while building tauri application");
    app.run(|handle, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            // 所有窗口关闭后默认退出进程；除非是用户主动退出，否则拦截以保留托盘与全局快捷键。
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

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // 安装/卸载程序用 `译界 --quit` 通知正在运行的实例正常退出；没有运行中的实例时直接结束，不创建托盘。
    if std::env::args().any(|arg| arg == "--quit") {
        std::process::exit(0);
    }
    let handle = app.handle().clone();
    app.manage(build_state(&handle)?);

    // 快捷键注册失败不阻止启动：降级为启动提示，用户可在设置中换键
    if let Err(e) = shortcuts::register_shortcuts(&handle) {
        log::warn!("{}", e);
        append_startup_notice(&handle, &e.to_string());
    }
    if let Err(e) = selection::track_foreground() {
        log::warn!("{e}");
    }
    tray::build_tray(&handle)?;
    tray_ghosts::sweep();

    // 主窗口按需创建：开机自启或设置「启动时最小化」时不弹出
    let hidden = std::env::args().any(|a| a == "--autostart")
        || app.state::<AppState>().config.lock().map(|c| c.behavior.start_minimized).unwrap_or(false);
    if !hidden {
        app_windows::show_main(&handle);
    }
    Ok(())
}

/// 读取配置、词库与缓存，组装全局状态。
fn build_state(handle: &AppHandle) -> error::AppResult<AppState> {
    let (cfg, notice) = config::load(handle).unwrap_or_else(|e| {
        log::error!("读取配置失败: {}", e);
        (config::Config::default(), None)
    });
    if let Some(n) = &notice {
        log::warn!("{}", n);
    }
    let vocab_path = config::vocabulary_path(handle, &cfg);
    let (vocab, vocab_notice) = vocabulary::Vocabulary::load(&vocab_path, &config::vocabulary_backups_dir(handle, &vocab_path))?;
    if let Some(n) = &vocab_notice {
        log::warn!("{}", n);
    }
    let cache = cache::Cache::load(&config::cache_path(handle), cfg.cache.max_entries)?;

    Ok(AppState {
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
    })
}

/// 把一条提示追加到启动提示后面，前端首次加载时一并显示。
fn append_startup_notice(handle: &AppHandle, message: &str) {
    let state = handle.state::<AppState>();
    let Ok(mut notice) = state.startup_notice.lock() else { return };
    *notice = Some(match notice.take() {
        Some(previous) => format!("{previous}；{message}"),
        None => message.to_string(),
    });
}
