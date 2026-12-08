//! 全局快捷键：分发触发的动作，按配置注册，以及事务式替换。

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::actions::{on_screenshot_hotkey, on_translate};
use crate::app_windows::show_main;
use crate::config::Shortcuts;
use crate::error::{AppError, AppResult};
use crate::hotkeys;
use crate::selection;
use crate::state::AppState;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Action {
    Translate,
    Screenshot,
    MainWindow,
    None,
}

fn action_for(cfg: &Shortcuts, triggered: Shortcut) -> Action {
    let matches = |text: &str| hotkeys::parse_shortcut(text).map(|s| s == triggered).unwrap_or(false);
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

/// 全局快捷键被按下时执行对应动作。
pub fn dispatch(app: &AppHandle, shortcut: Shortcut) {
    let cfg = app.state::<AppState>().config.lock().map(|c| c.shortcuts.clone()).unwrap_or_default();
    let action = action_for(&cfg, shortcut);
    log::info!("快捷键触发: {:?}", action);
    match action {
        Action::Translate => on_translate(app, Ok(selection::foreground_window())),
        Action::Screenshot => on_screenshot_hotkey(app),
        Action::MainWindow => show_main(app),
        Action::None => {}
    }
}

/// 根据配置重新注册全部全局快捷键
pub fn register_shortcuts(app: &AppHandle) -> AppResult<()> {
    let cfg = app.state::<AppState>().config.lock().map(|c| c.shortcuts.clone()).unwrap_or_default();
    let mut failed = Vec::new();
    for (name, text) in hotkeys::configured(&cfg) {
        match hotkeys::parse_shortcut(text) {
            Ok(shortcut) => {
                if app.global_shortcut().is_registered(shortcut) {
                    failed.push(format!("{}（{}）与另一项快捷键重复", name, text));
                } else if let Err(e) = app.global_shortcut().register(shortcut) {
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
        Err(AppError::msg(format!("部分快捷键未生效：{}", failed.join("；"))))
    }
}

/// 先尝试注册全部新按键。失败时注销已经加入的按键，保留旧配置。
pub fn replace_shortcuts<F>(app: &AppHandle, old: &Shortcuts, new: &Shortcuts, commit: F) -> AppResult<()>
where
    F: FnOnce() -> AppResult<()>,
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
                for registered in added {
                    release(registered);
                }
                log::warn!("注册快捷键「{}」失败: {}", name, e);
                return Err(AppError::msg(format!("「{name}」的快捷键注册失败，可能已被其他软件占用")));
            }
            added.push(*shortcut);
        }
    }
    if let Err(e) = commit() {
        for registered in added {
            release(registered);
        }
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
