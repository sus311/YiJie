//! 获取其他应用中选中的文本。
//! 优先走 UI Automation（不打扰剪贴板），失败时退回到「模拟 Ctrl+C + 剪贴板快照/恢复」。

use std::sync::atomic::{AtomicIsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
    EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

use crate::error::{AppError, AppResult};

static LAST_APP: AtomicIsize = AtomicIsize::new(0);

/// UI Automation 需要当前线程已初始化 COM，离开作用域时自动释放。
struct ComApartment;

impl ComApartment {
    fn initialize() -> AppResult<Self> {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|e| AppError::msg(format!("初始化 Windows COM 失败: {e}")))?;
        Ok(Self)
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
}

pub fn track_foreground() -> AppResult<()> {
    remember_foreground(unsafe { GetForegroundWindow() });
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground),
            0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.0.is_null() {
        return Err(AppError::msg("无法记录最近使用的窗口"));
    }
    // The hook belongs to the main UI thread and lives until that thread exits.
    Ok(())
}

unsafe extern "system" fn on_foreground(
    _: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32,
) {
    remember_foreground(hwnd);
}

fn remember_foreground(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 || pid == std::process::id() {
        return;
    }
    let mut class = [0; 96];
    let len = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    let class = String::from_utf16_lossy(&class[..len]);
    if class.starts_with("Shell_TrayWnd")
        || matches!(class.as_str(), "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland" | "Progman" | "WorkerW" | "#32768")
    {
        return;
    }
    LAST_APP.store(hwnd.0 as isize, Ordering::Relaxed);
}

/// Called from the tray menu handler, while Windows still allows this process to set focus.
pub fn restore_previous_app() -> AppResult<isize> {
    let target = LAST_APP.load(Ordering::Relaxed);
    let hwnd = HWND(target as _);
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return Err(AppError::msg("请先在其他窗口选中文字，再使用划词翻译"));
    }
    if unsafe { GetForegroundWindow() } != hwnd && !unsafe { SetForegroundWindow(hwnd) }.as_bool() {
        return Err(AppError::msg("未能返回原窗口，请回到原窗口后按划词快捷键"));
    }
    Ok(target)
}

const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_LWIN: i32 = 0x5B;
const VK_RWIN: i32 = 0x5C;

/// 发出 Ctrl+C 后等待剪贴板变化的时间，以及最多发送几次 Ctrl+C。
const COPY_WAIT: Duration = Duration::from_millis(800);
const COPY_ATTEMPTS: u32 = 2;

/// 等待用户松开修饰键（快捷键本身按着 Ctrl/Alt 时直接发 Ctrl+C 会变成 Ctrl+Alt+C）
fn wait_modifiers_release(timeout: Duration) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < timeout {
        let held = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .any(|&vk| unsafe { GetAsyncKeyState(vk) } < 0);
        if !held {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

/// 方案一：UI Automation 读取焦点元素的选中文本
fn capture_via_uia() -> AppResult<String> {
    use uiautomation::patterns::UITextPattern;
    use uiautomation::UIAutomation;

    let _com = ComApartment::initialize()?;
    let automation = UIAutomation::new_direct().map_err(|e| AppError::msg(format!("UIA 初始化失败: {}", e)))?;
    let focused = automation.get_focused_element().map_err(|e| AppError::msg(format!("UIA 获取焦点元素失败: {}", e)))?;
    let pattern: UITextPattern = focused
        .get_pattern()
        .map_err(|_| AppError::msg("焦点元素不支持文本选区"))?;
    let ranges = pattern.get_selection().map_err(|e| AppError::msg(format!("UIA 获取选区失败: {}", e)))?;
    let mut parts = Vec::new();
    for r in ranges {
        let t = r.get_text(-1).map_err(|e| AppError::msg(format!("UIA 读取文本失败: {}", e)))?;
        parts.push(t);
    }
    Ok(parts.join(" "))
}

/// 方案二：模拟 Ctrl+C，读取剪贴板，然后恢复原剪贴板内容
fn capture_via_clipboard() -> AppResult<String> {
    use uiautomation::clipboards::Clipboard;
    use uiautomation::inputs::Keyboard;

    let foreground = unsafe { GetForegroundWindow() };
    if !wait_modifiers_release(Duration::from_millis(900)) {
        return Err(AppError::msg("请松开快捷键后再试"));
    }

    let (snapshot, seq_before) = {
        let clip = Clipboard::open().map_err(|e| AppError::msg(format!("无法打开剪贴板: {e}")))?;
        let snapshot = clip.snapshot(true).map_err(|e| AppError::msg(format!("剪贴板快照失败: {e}")))?;
        (snapshot, unsafe { GetClipboardSequenceNumber() })
    };
    if unsafe { GetForegroundWindow() } != foreground
        || unsafe { GetClipboardSequenceNumber() } != seq_before
    {
        return Err(AppError::msg("获取选区时窗口或剪贴板已变化，请重试"));
    }
    // 浏览器等大型应用写剪贴板可能较慢，或第一次按键被页面忽略，所以最多发送两次 Ctrl+C。
    for attempt in 1..=COPY_ATTEMPTS {
        Keyboard::new().send_keys("{Ctrl}c").map_err(|e| AppError::msg(format!("发送 Ctrl+C 失败: {e}")))?;

        let start = Instant::now();
        while start.elapsed() < COPY_WAIT {
            thread::sleep(Duration::from_millis(20));
            if unsafe { GetClipboardSequenceNumber() } == seq_before {
                continue;
            }
            let Ok(clip) = Clipboard::open() else { continue };
            if unsafe { GetForegroundWindow() } != foreground {
                log::info!("剪贴板方案：复制期间前台窗口已变化");
                return Err(AppError::msg("获取选区时窗口已变化，请重试"));
            }
            let text = clip.get_text().unwrap_or_default();
            // 读取与恢复共用一次 OpenClipboard，避免覆盖两次操作之间的新副本。
            if let Err(e) = clip.restore(snapshot) {
                log::warn!("恢复剪贴板失败: {}", e);
            }
            if text.trim().is_empty() {
                log::info!("剪贴板方案：复制后剪贴板里没有文本");
                return Err(AppError::msg("选中的内容里没有可翻译的文字"));
            }
            return Ok(text);
        }
        log::info!("剪贴板方案：第 {attempt} 次 Ctrl+C 后 {} 毫秒内剪贴板没有变化", COPY_WAIT.as_millis());
    }
    Err(AppError::msg("未获取到选区，请在原窗口选中文字后再试"))
}

/// 获取选中文本；UIA 失败则退回剪贴板方案
pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

pub fn capture_from(target: isize) -> AppResult<String> {
    let hwnd = HWND(target as _);
    let focused = || (unsafe { GetForegroundWindow() }) == hwnd && !hwnd.0.is_null();
    // SetForegroundWindow may complete asynchronously after the native tray menu closes.
    let start = Instant::now();
    while !focused() && start.elapsed() < Duration::from_millis(200) {
        thread::sleep(Duration::from_millis(10));
    }
    if !focused() {
        return Err(AppError::msg("原窗口焦点已变化，请重新选中文字后再试"));
    }
    match capture_via_uia() {
        Ok(t) if !t.trim().is_empty() && focused() => {
            log::info!("选中文本（UIA）: {} 字符", t.chars().count());
            return Ok(t);
        }
        Ok(_) => {}
        Err(e) => log::info!("UIA 不可用，改用剪贴板: {}", e),
    }
    if !focused() {
        return Err(AppError::msg("原窗口焦点已变化，请重新选中文字后再试"));
    }
    let t = capture_via_clipboard()?;
    log::info!("选中文本（剪贴板）: {} 字符", t.chars().count());
    Ok(t)
}

/// 诊断：仅跑 UIA 路径
pub fn debug_uia() -> AppResult<String> {
    capture_via_uia()
}

/// 诊断：仅跑剪贴板路径，使用同样的恢复逻辑。
pub fn debug_clipboard() -> AppResult<String> {
    capture_via_clipboard()
}
