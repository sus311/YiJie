//! 窗口相关命令：主窗口、钉住浮窗、学习小窗与主窗口发起的浮窗查询。

use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, AppResult};
use crate::state::{AppState, PendingPopup};

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    crate::app_windows::show_main(&app);
}

/// 钉住当前浮窗：在原位置按原大小克隆成独立置顶窗口（label 唯一），可最小化可关闭，超出上限时最早的自动关闭。
/// 翻译内容通过 pending_popup 传给新窗口。原浮窗保留到新窗口渲染完成（popup_pinned_ready），避免中间出现空白闪烁。
/// 必须是 async：Windows 上同步 command 里创建 WebView 窗口会死锁（Tauri 官方文档说明）。
#[tauri::command]
pub async fn pin_popup(app: AppHandle, window: tauri::WebviewWindow, text: String, title: String) -> AppResult<()> {
    // 生成唯一 label
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let label = format!("popup-pinned-{ts}");

    let pos = window.outer_position().unwrap_or_default();
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window.inner_size().map(|s| (s.width as f64 / scale, s.height as f64 / scale)).unwrap_or((480.0, 320.0));
    if let Ok(mut pending) = app.state::<AppState>().pending_popup.lock() {
        *pending = Some(crate::state::PendingPopup { text: Some(text), error: None, cursor_x: pos.x, cursor_y: pos.y });
    }
    // 新独立窗口：置顶、可最小化、进任务栏分组
    tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::App("index.html".into()))
        .title(&title)
        .inner_size(size.0, size.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(false)
        .focused(false)
        .visible(false)
        .build()
        .and_then(|w| {
            w.set_position(tauri::PhysicalPosition::new(pos.x, pos.y))?;
            w.show()
        })
        .map_err(|e| AppError::msg(e.to_string()))?;

    crate::app_windows::register_pinned_popup(&app, label);
    Ok(())
}

/// 钉住的新窗口渲染完成后调用：把它拉到前台，并关闭被它替换的原浮窗。
#[tauri::command]
pub fn popup_pinned_ready(app: AppHandle, window: tauri::WebviewWindow) {
    let _ = window.set_focus();
    if let Some(original) = app.get_webview_window("popup") {
        let _ = original.close();
    }
}

/// 学习小窗：置顶的小窗口，放在屏幕旁边背单词。已存在时只拉到前台。
#[tauri::command]
pub async fn open_learn_mini(app: AppHandle) -> AppResult<()> {
    if let Some(existing) = app.get_webview_window("learn-mini") {
        existing.show().map_err(|e| AppError::msg(e.to_string()))?;
        existing.set_focus().map_err(|e| AppError::msg(e.to_string()))?;
        return Ok(());
    }
    let (width, height) = (340.0, 168.0);
    let window = tauri::WebviewWindowBuilder::new(&app, "learn-mini", tauri::WebviewUrl::App("index.html".into()))
        .title("译界学习")
        .inner_size(width, height)
        .min_inner_size(240.0, 120.0)
        .decorations(false)
        .always_on_top(true)
        .resizable(true)
        .skip_taskbar(false)
        .visible(false)
        .build()
        .map_err(|e| AppError::msg(e.to_string()))?;
    // 默认放在主屏工作区右下角
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let area = monitor.work_area();
        let factor = monitor.scale_factor();
        let x = area.position.x + area.size.width as i32 - ((width + 24.0) * factor) as i32;
        let y = area.position.y + area.size.height as i32 - ((height + 24.0) * factor) as i32;
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
    window.show().map_err(|e| AppError::msg(e.to_string()))?;
    window.set_focus().map_err(|e| AppError::msg(e.to_string()))
}

/// 从主窗口发起查询后，用浮窗展示（复用划词浮窗）
#[tauri::command]
pub async fn open_popup_with_text(app: AppHandle, state: State<'_, AppState>, text: String) -> AppResult<()> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::msg("内容为空"));
    }
    let (cx, cy) = tauri::async_runtime::spawn_blocking(|| {
        uiautomation::inputs::Mouse::get_cursor_pos().map(|p| (p.get_x(), p.get_y())).unwrap_or((200, 200))
    })
    .await
    .unwrap_or((200, 200));
    {
        let mut p = state.pending_popup.lock().map_err(|_| AppError::msg("状态被占用"))?;
        *p = Some(PendingPopup { text: Some(text), error: None, cursor_x: cx, cursor_y: cy });
    }
    crate::app_windows::show_popup(&app, cx, cy).map_err(|e| AppError::msg(e.to_string()))
}
