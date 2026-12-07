//! 清理托盘区里已死进程留下的图标残影。
//!
//! 进程被强杀、崩溃或被安装程序终止时来不及向资源管理器发送 NIM_DELETE，图标会留在托盘里，
//! 直到鼠标划过才被资源管理器发现窗口句柄失效并移除。这里在启动时向托盘工具栏的每个位置
//! 发送一次鼠标移动，效果与用户手动划过托盘相同。

#[cfg(windows)]
mod imp {
    use windows::core::{w, BOOL};
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, FindWindowW, GetClassNameW, GetClientRect, SendMessageTimeoutW,
        SMTO_ABORTIFHUNG, WM_MOUSEMOVE,
    };

    const HOVER_STEP_PX: usize = 4;
    const SEND_TIMEOUT_MS: u32 = 50;

    pub fn sweep() {
        // 资源管理器卡死时发消息会阻塞，放到独立线程里，不拖慢启动。
        std::thread::spawn(|| {
            for class in [w!("Shell_TrayWnd"), w!("NotifyIconOverflowWindow")] {
                let Ok(tray_window) = (unsafe { FindWindowW(class, None) }) else {
                    continue;
                };
                for toolbar in toolbars_in(tray_window) {
                    hover_every_cell(toolbar);
                }
            }
        });
    }

    fn toolbars_in(parent: HWND) -> Vec<HWND> {
        let mut toolbars: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumChildWindows(Some(parent), Some(collect_toolbar), LPARAM(&mut toolbars as *mut _ as isize));
        }
        toolbars
    }

    unsafe extern "system" fn collect_toolbar(window: HWND, collected: LPARAM) -> BOOL {
        let mut class_name = [0u16; 32];
        let length = unsafe { GetClassNameW(window, &mut class_name) }.max(0) as usize;
        if String::from_utf16_lossy(&class_name[..length]) == "ToolbarWindow32" {
            unsafe { (*(collected.0 as *mut Vec<HWND>)).push(window) };
        }
        BOOL(1)
    }

    fn hover_every_cell(toolbar: HWND) {
        let mut area = RECT::default();
        if unsafe { GetClientRect(toolbar, &mut area) }.is_err() {
            return;
        }
        for y in (0..area.bottom as usize).step_by(HOVER_STEP_PX) {
            for x in (0..area.right as usize).step_by(HOVER_STEP_PX) {
                let position = LPARAM(((y << 16) | x) as isize);
                unsafe {
                    SendMessageTimeoutW(toolbar, WM_MOUSEMOVE, WPARAM(0), position, SMTO_ABORTIFHUNG, SEND_TIMEOUT_MS, None);
                }
            }
        }
    }
}

#[cfg(windows)]
pub use imp::sweep;

#[cfg(not(windows))]
pub fn sweep() {}
