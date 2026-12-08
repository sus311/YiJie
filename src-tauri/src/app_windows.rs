//! 窗口管理：翻译浮窗、截图遮罩、主窗口（含缩放百分比）与钉住浮窗的数量上限。

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::state::AppState;

const POPUP_WIDTH: f64 = 480.0;
const POPUP_HEIGHT: f64 = 320.0;
const MAIN_WINDOW_WIDTH: f64 = 860.0;
const MAIN_WINDOW_HEIGHT: f64 = 470.0;
const MIN_SCALE_PCT: f64 = 85.0;

/// 在鼠标附近显示翻译浮窗（已存在则复用并通知）。
pub fn show_popup(app: &AppHandle, cursor_x: i32, cursor_y: i32) -> Result<(), String> {
    let (x, y) = popup_physical_pos(app, cursor_x, cursor_y, POPUP_WIDTH, POPUP_HEIGHT);
    if let Some(window) = app.get_webview_window("popup") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
        let _ = window.set_focus();
        let _ = window.emit("popup-request", ());
        return Ok(());
    }

    WebviewWindowBuilder::new(app, "popup", WebviewUrl::App("index.html".into()))
        .title("翻译")
        .inner_size(POPUP_WIDTH, POPUP_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .and_then(|window| {
            window.set_position(tauri::PhysicalPosition::new(x, y))?;
            window.show()?;
            window.set_focus()
        })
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

/// 创建覆盖虚拟屏幕的遮罩。先设物理尺寸和位置，再显示窗口。
pub fn open_screenshot_window(app: &AppHandle) -> Result<(), String> {
    let capture = app.state::<AppState>().screenshot.lock().map(|g| g.clone()).map_err(|e| e.to_string())?;
    let capture = capture.ok_or_else(|| "截图已失效".to_string())?;
    let window = WebviewWindowBuilder::new(app, "ocr", WebviewUrl::App("index.html".into()))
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
    window
        .set_position(tauri::PhysicalPosition::new(capture.origin_x, capture.origin_y))
        .and_then(|_| window.set_size(tauri::PhysicalSize::new(capture.width, capture.height)))
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus())
        .map_err(|e| e.to_string())
}

/// 显示主窗口。主窗口按需创建，关闭即销毁，进程保留在托盘。
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    let scale_pct = app
        .try_state::<AppState>()
        .and_then(|state| state.config.lock().ok().map(|cfg| cfg.window_scale_pct))
        .unwrap_or(100);
    let (width, height) = main_window_size(app, scale_pct);
    let result = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("译界")
        .decorations(false)
        .inner_size(width, height)
        .min_inner_size(MAIN_WINDOW_WIDTH * MIN_SCALE_PCT / 100.0, MAIN_WINDOW_HEIGHT * MIN_SCALE_PCT / 100.0)
        .center()
        .visible(false)
        .build()
        .and_then(|window| {
            let app_handle = app.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    remember_main_window_scale(&app_handle);
                }
            });
            window.show()?;
            window.set_focus()
        });
    if let Err(e) = result {
        log::error!("创建主窗口失败: {}", e);
    }
}

/// 关闭前把当前宽度折算成缩放百分比，下次打开时恢复。最大化或最小化状态下不记录。
fn remember_main_window_scale(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let resting = !window.is_maximized().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
    let Ok(size) = window.inner_size() else { return };
    if !resting {
        return;
    }
    let logical_width = size.width as f64 / window.scale_factor().unwrap_or(1.0);
    let scale_pct = ((logical_width / MAIN_WINDOW_WIDTH) * 100.0).round().max(MIN_SCALE_PCT) as u32;
    let Some(state) = app.try_state::<AppState>() else { return };
    let Ok(mut cfg) = state.config.lock() else { return };
    cfg.window_scale_pct = scale_pct;
    let _ = crate::config::save(app, &cfg);
}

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

/// 主窗口的关闭与最小化行为，以及截图窗口销毁后释放截图数据。
pub fn handle_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    let app = window.app_handle();
    let Some(state) = app.try_state::<AppState>() else { return };

    if window.label() == "main" {
        let behavior = state.config.lock().map(|c| c.behavior.clone()).unwrap_or_default();
        match event {
            tauri::WindowEvent::CloseRequested { api, .. } if !behavior.close_to_tray => {
                api.prevent_close();
                state.quitting.store(true, std::sync::atomic::Ordering::Release);
                app.exit(0);
            }
            tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(false)
                if behavior.minimize_to_tray && window.is_minimized().unwrap_or(false) =>
            {
                let _ = window.hide();
            }
            _ => {}
        }
    }
    if window.label() == "ocr" && matches!(event, tauri::WindowEvent::Destroyed) {
        if let Ok(mut slot) = state.screenshot.lock() {
            *slot = None;
        }
    }
}

/// 钉住浮窗数量上限：超出配置时最早钉住的自动关闭。
/// 全局状态按钉住顺序记录窗口 label。
pub fn enforce_pin_limit(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let limit = state.config.lock().map(|c| c.pin_limit).unwrap_or(5).clamp(1, 10);
    let Ok(mut pinned) = state.pinned_popups.lock() else { return };
    pinned.retain(|label| app.get_webview_window(label).is_some());
    while pinned.len() > limit {
        let label = pinned.remove(0);
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.close();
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
