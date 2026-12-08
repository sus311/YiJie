//! 系统托盘：菜单、点击行为，以及快捷键变化后的菜单文字刷新。

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::actions::{on_screenshot_hotkey, on_translate, open_settings, quit_app};
use crate::app_windows::show_main;
use crate::config::Shortcuts;
use crate::hotkeys;
use crate::selection;
use crate::state::AppState;

/// 托盘里带快捷键提示的菜单项，设置保存后需要刷新文字。
struct TrayShortcuts {
    translate: MenuItem<tauri::Wry>,
    screenshot: MenuItem<tauri::Wry>,
    show: MenuItem<tauri::Wry>,
}

/// 快捷键已注册成功时在名称后附上按键，否则只显示名称。
fn tray_label(app: &AppHandle, name: &str, key: &str) -> String {
    if hotkeys::parse_shortcut(key).is_ok_and(|s| app.global_shortcut().is_registered(s)) {
        format!("{name}  ({key})")
    } else {
        name.to_string()
    }
}

pub fn refresh_tray_shortcuts(app: &AppHandle, cfg: &Shortcuts) {
    let Some(items) = app.try_state::<TrayShortcuts>() else { return };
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

pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let cfg = app.state::<AppState>().config.lock().map(|c| c.shortcuts.clone()).unwrap_or_default();
    let show = MenuItem::with_id(app, "show", tray_label(app, "打开主窗口", &cfg.main_window), true, None::<&str>)?;
    let translate = MenuItem::with_id(app, "translate", tray_label(app, "划词翻译", &cfg.translate), true, None::<&str>)?;
    let screenshot = MenuItem::with_id(app, "screenshot", tray_label(app, "截图翻译", &cfg.screenshot), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let separator_before_quit = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &translate, &screenshot, &separator, &settings, &separator_before_quit, &quit])?;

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
        .on_tray_icon_event(|tray, event| match event {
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
        })
        .build(app)?;
    app.manage(TrayShortcuts { translate, screenshot, show });
    Ok(())
}

/// 当前是否有托盘右键菜单（Win32 弹出菜单类 #32768）可见。
#[cfg(windows)]
fn tray_menu_visible() -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
    let class: Vec<u16> = "#32768\0".encode_utf16().collect();
    unsafe {
        let hwnd: HWND = FindWindowW(windows::core::PCWSTR::from_raw(class.as_ptr()), windows::core::PCWSTR::null())
            .unwrap_or_default();
        !hwnd.0.is_null() && IsWindowVisible(hwnd).as_bool()
    }
}

#[cfg(not(windows))]
fn tray_menu_visible() -> bool {
    true
}
