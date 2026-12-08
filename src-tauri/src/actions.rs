//! 快捷键与托盘菜单触发的动作：划词翻译、截图翻译、打开设置、退出。

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use crate::app_windows::{open_screenshot_window, show_main, show_popup};
use crate::error::{AppError, AppResult};
use crate::screenshot;
use crate::selection;
use crate::state::{AppState, PendingPopup};

const FALLBACK_CURSOR: (i32, i32) = (200, 200);

fn cursor_position() -> (i32, i32) {
    uiautomation::inputs::Mouse::get_cursor_pos()
        .map(|p| (p.get_x(), p.get_y()))
        .unwrap_or(FALLBACK_CURSOR)
}

/// 划词翻译：抓取目标窗口的选中文本，放入待处理弹窗并显示浮窗。
pub fn on_translate(app: &AppHandle, target: AppResult<isize>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(_capture) = state.selection_capture.try_lock() else { return };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let cursor = cursor_position();
            (target.and_then(selection::capture_from), cursor)
        })
        .await;
        let (text, (cursor_x, cursor_y)) = result.unwrap_or_else(|e| {
            (Err(AppError::msg(format!("后台任务失败: {}", e))), FALLBACK_CURSOR)
        });
        let (text, error) = match text {
            Ok(t) if !t.trim().is_empty() => (Some(t), None),
            Ok(_) => (None, Some("选中的内容为空".to_string())),
            Err(e) => (None, Some(e.to_string())),
        };
        if let Ok(mut pending) = state.pending_popup.lock() {
            *pending = Some(PendingPopup { text, error, cursor_x, cursor_y });
        }
        if let Err(e) = show_popup(&app, cursor_x, cursor_y) {
            log::error!("打开翻译浮窗失败: {}", e);
        }
    });
}

/// 截图翻译：截取全部屏幕并打开遮罩窗口，失败时在浮窗里提示原因。
pub fn on_screenshot_hotkey(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(_capture) = state.screenshot_capture.try_lock() else { return };
        if let Some(window) = app.get_webview_window("ocr") {
            let _ = window.set_focus();
            return;
        }
        let captured = tauri::async_runtime::spawn_blocking(screenshot::capture_screen).await;
        let error = match captured {
            Ok(Ok(capture)) => {
                let Ok(mut slot) = state.screenshot.lock() else { return };
                *slot = Some(Arc::new(capture));
                drop(slot);
                match open_screenshot_window(&app) {
                    Ok(()) => return,
                    Err(e) => {
                        if let Some(window) = app.get_webview_window("ocr") {
                            let _ = window.close();
                        }
                        if let Ok(mut slot) = state.screenshot.lock() {
                            *slot = None;
                        }
                        format!("打开截图窗口失败: {e}")
                    }
                }
            }
            Ok(Err(e)) => e.to_string(),
            Err(e) => format!("截图任务失败: {e}"),
        };
        log::warn!("{}", error);
        let (cursor_x, cursor_y) = cursor_position();
        if let Ok(mut pending) = state.pending_popup.lock() {
            *pending = Some(PendingPopup { text: None, error: Some(error), cursor_x, cursor_y });
        }
        let _ = show_popup(&app, cursor_x, cursor_y);
    });
}

/// 托盘「设置」：标记目标页面，打开主窗口并通知前端。
pub fn open_settings(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut page) = state.pending_page.lock() {
            *page = Some("settings".into());
        }
    }
    show_main(app);
    let _ = app.emit("open-settings", ());
}

/// 正常退出：标记退出意图后结束进程。托盘图标由 Tauri 在退出清理时释放，Windows 随之删除图标。
pub fn quit_app(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.quitting.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    app.exit(0);
}
