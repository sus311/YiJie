//! 初始化信息、配置保存、快捷键录制与检测、缓存与目录。

use std::path::Path;

use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use super::config_of;
use crate::config::{self, Config};
use crate::error::{AppError, AppResult};
use crate::hotkeys;
use crate::state::AppState;

#[derive(serde::Serialize)]
pub struct InitInfo {
    pub config: Config,
    pub vocab_count: usize,
    pub vocab_path: String,
    pub cache_count: usize,
    pub notice: Option<String>,
    pub log_path: String,
    pub autostart_supported: bool,
    /// 启动后需要直接打开的页面（托盘「设置」触发）
    pub pending_page: Option<String>,
}

#[tauri::command]
pub fn get_init_info(app: AppHandle, state: State<'_, AppState>) -> AppResult<InitInfo> {
    let cfg = config_of(&state);
    let cache_count = state.cache.lock().map(|c| c.as_ref().map(|c| c.len()).unwrap_or(0)).unwrap_or(0);
    let vocab_path = state.vocab.lock().map(|v| v.path_str()).unwrap_or_default();
    let vocab_count = state.vocab.lock().map(|v| v.len()).unwrap_or(0);
    let notice = state.startup_notice.lock().ok().and_then(|mut n| n.take());
    let pending_page = state.pending_page.lock().ok().and_then(|mut p| p.take());
    Ok(InitInfo {
        config: cfg.clone(),
        vocab_count,
        vocab_path,
        cache_count,
        notice,
        log_path: crate::config::log_dir(&app).to_string_lossy().to_string(),
        autostart_supported: true,
        pending_page,
    })
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Config {
    config_of(&state)
}

/// 保存配置：同步快捷键、开机启动
#[tauri::command]
pub async fn save_config(app: AppHandle, state: State<'_, AppState>, mut config: Config) -> AppResult<Config> {
    let _write = state.settings_write.lock().await;
    let old = config_of(&state);
    // 词库路径只能通过单独的迁移命令修改。
    config.vocabulary_path.clone_from(&old.vocabulary_path);
    config.window_scale_pct = config.window_scale_pct.clamp(85, 400);

    let autostart = app.autolaunch();
    let set_autostart = |enabled| {
        (if enabled { autostart.enable() } else { autostart.disable() })
            .map_err(|e| AppError::msg(format!("设置开机启动失败: {e}")))
    };
    crate::shortcuts::replace_shortcuts(&app, &old.shortcuts, &config.shortcuts, || {
        let mut saved = state.config.lock().map_err(|_| AppError::msg("配置被占用"))?;
        let autostart_changed = old.behavior.autostart != config.behavior.autostart;
        if autostart_changed { set_autostart(config.behavior.autostart)?; }
        if let Err(e) = config::save(&app, &config) {
            if autostart_changed {
                if let Err(rollback) = set_autostart(old.behavior.autostart) {
                    log::warn!("还原开机启动设置失败: {}", rollback);
                }
            }
            return Err(e);
        }
        *saved = config.clone();
        Ok(())
    })?;
    // 托盘菜单文字要在主线程更新，异步派发，保存不必等它。
    let tray_app = app.clone();
    let tray_shortcuts = config.shortcuts.clone();
    let _ = app.run_on_main_thread(move || crate::tray::refresh_tray_shortcuts(&tray_app, &tray_shortcuts));
    if config.window_scale_pct != old.window_scale_pct {
        crate::app_windows::apply_main_window_scale(&app, config.window_scale_pct);
    }
    Ok(config)
}

#[tauri::command]
pub fn validate_shortcut(value: String) -> hotkeys::ShortcutCheck {
    hotkeys::validate(&value)
}

/// 录制快捷键期间暂停全部全局快捷键：否则已注册的组合键会被系统截走，设置页收不到按键。
#[tauri::command]
pub async fn suspend_shortcuts(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let _write = state.settings_write.lock().await;
    app.global_shortcut()
        .unregister_all()
        .map_err(|e| AppError::msg(format!("暂停快捷键失败: {e}")))
}

/// 录制结束后恢复当前配置里的快捷键（已注册的跳过，失败只记日志）。
#[tauri::command]
pub async fn resume_shortcuts(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let _write = state.settings_write.lock().await;
    let shortcuts = config_of(&state).shortcuts;
    for (name, text) in hotkeys::configured(&shortcuts) {
        let Ok(shortcut) = hotkeys::parse_shortcut(text) else { continue };
        if app.global_shortcut().is_registered(shortcut) {
            continue;
        }
        if let Err(e) = app.global_shortcut().register(shortcut) {
            log::warn!("恢复快捷键「{}」({}) 失败: {}", name, text, e);
        }
    }
    Ok(())
}

/// 试注册一次，判断组合键是否已被其他软件占用。
#[tauri::command]
pub async fn probe_shortcut(app: AppHandle, state: State<'_, AppState>, value: String) -> AppResult<hotkeys::ShortcutCheck> {
    let _write = state.settings_write.lock().await;
    let shortcut = match hotkeys::parse_shortcut(&value) {
        Ok(shortcut) => shortcut,
        Err(e) => return Ok(hotkeys::ShortcutCheck { ok: false, message: e.to_string() }),
    };
    // 本程序正在使用的组合键（录制未暂停时）直接视为可用
    if app.global_shortcut().is_registered(shortcut) {
        return Ok(hotkeys::ShortcutCheck { ok: true, message: String::new() });
    }
    Ok(match app.global_shortcut().register(shortcut) {
        Ok(()) => {
            if let Err(e) = app.global_shortcut().unregister(shortcut) {
                log::warn!("检测后注销快捷键 {} 失败: {}", value, e);
            }
            hotkeys::ShortcutCheck { ok: true, message: String::new() }
        }
        Err(_) => hotkeys::ShortcutCheck { ok: false, message: "已被其他软件占用".into() },
    })
}

#[tauri::command]
pub fn open_path(path: String) -> AppResult<()> {
    let p = Path::new(&path);
    let target = if p.is_dir() { p } else { p.parent().filter(|p| p.is_dir()).ok_or_else(|| AppError::msg("目录不存在"))? };
    std::process::Command::new("explorer").arg(target).spawn().map_err(|e| AppError::msg(format!("打开目录失败: {}", e)))?;
    Ok(())
}

#[tauri::command]
pub fn clear_cache(state: State<'_, AppState>) -> AppResult<usize> {
    let mut c = state.cache.lock().map_err(|_| AppError::msg("缓存被占用"))?;
    let n = c.as_ref().map(|c| c.len()).unwrap_or(0);
    if let Some(c) = c.as_mut() {
        c.clear()?;
    }
    Ok(n)
}
