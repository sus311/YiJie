//! 全局共享状态。

use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;

use crate::cache::CacheState;
use crate::config::Config;
use crate::screenshot::ScreenCapture;
use crate::vocabulary::VocabState;

/// 浮窗待处理请求：text 为空时表示「没有取到选中文本」，用 error 说明原因
#[derive(Debug, Clone, serde::Serialize)]
pub struct PendingPopup {
    pub text: Option<String>,
    pub error: Option<String>,
    pub cursor_x: i32,
    pub cursor_y: i32,
}

pub struct AppState {
    pub config: Mutex<Config>,
    pub settings_write: tokio::sync::Mutex<()>,
    pub selection_capture: tokio::sync::Mutex<()>,
    pub screenshot_capture: tokio::sync::Mutex<()>,
    pub vocab: VocabState,
    pub cache: CacheState,
    pub pending_popup: Mutex<Option<PendingPopup>>,
    /// 启动时发现的异常提示（词库损坏等），取一次即清空
    pub startup_notice: Mutex<Option<String>>,
    /// 托盘「设置」请求主窗口打开的页面（主窗口创建后由 get_init_info 取走）
    pub pending_page: Mutex<Option<String>>,
    /// 截图热键按下后保存的整屏截图，供框选后裁剪 OCR
    pub screenshot: Mutex<Option<Arc<ScreenCapture>>>,
    /// 已钉住的浮窗 label（按钉住顺序），超出 pin_limit 时最早的自动关闭
    pub pinned_popups: Mutex<Vec<String>>,
    /// 托盘「退出」置位后才允许进程真正退出；否则所有窗口关闭后进程常驻托盘
    pub quitting: AtomicBool,
}
