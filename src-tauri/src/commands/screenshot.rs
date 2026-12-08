//! 截图翻译：向截图窗口提供整屏截图、裁剪与释放。

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(serde::Serialize)]
pub struct ScreenshotInfo {
    pub png_base64: String,
    pub width: u32,
    pub height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
}

/// 截图窗口挂载后取走整屏截图
#[tauri::command]
pub async fn take_screenshot(state: State<'_, AppState>) -> AppResult<ScreenshotInfo> {
    let sc = state.screenshot.lock().ok().and_then(|slot| slot.clone())
        .ok_or_else(|| AppError::msg("截图已失效，请重新截图"))?;
    tauri::async_runtime::spawn_blocking(move || {
        Ok(ScreenshotInfo {
            png_base64: sc.to_png_base64()?,
            width: sc.width,
            height: sc.height,
            origin_x: sc.origin_x,
            origin_y: sc.origin_y,
        })
    }).await.map_err(|e| AppError::msg(format!("截图编码失败: {e}")))?
}

/// 裁剪截图。OCR 在截图窗口的本地 Worker 中运行。
#[tauri::command]
pub async fn crop_screenshot(state: State<'_, AppState>, x: i32, y: i32, w: i32, h: i32) -> AppResult<String> {
    if w < 4 || h < 4 {
        return Err(AppError::msg("框选区域太小"));
    }
    let sc = state.screenshot.lock().ok().and_then(|g| g.clone())
        .ok_or_else(|| AppError::msg("截图已失效，请重新截图"))?;
    tauri::async_runtime::spawn_blocking(move || {
        use base64::Engine;
        let bytes = sc.crop_png(x, y, w, h)?;
        Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
    }).await.map_err(|e| AppError::msg(format!("截图裁剪失败: {e}")))?
}

/// 截图窗口关闭时释放截图内存
#[tauri::command]
pub fn release_screenshot(state: State<'_, AppState>) {
    if let Ok(mut g) = state.screenshot.lock() {
        *g = None;
    }
}
