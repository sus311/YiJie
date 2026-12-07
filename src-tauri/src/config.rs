//! config.json：应用配置。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::error::AppResult;
use crate::offline_mt::SourceLanguage;
use crate::store;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    pub translate: String,
    pub screenshot: String,
    pub main_window: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            translate: "Ctrl+Alt+D".into(),
            screenshot: "Ctrl+Alt+E".into(),
            main_window: "Ctrl+Alt+F".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Behavior {
    pub autostart: bool,
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
}

impl Default for Behavior {
    fn default() -> Self {
        Behavior { autostart: false, close_to_tray: true, start_minimized: false, minimize_to_tray: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CacheConfig {
    pub enabled: bool,
    pub max_entries: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        CacheConfig { enabled: true, max_entries: 500 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub source_language: SourceLanguage,
    pub shortcuts: Shortcuts,
    pub behavior: Behavior,
    pub cache: CacheConfig,
    /// 词库文件位置；None 表示使用默认数据目录下的 vocabulary.json
    pub vocabulary_path: Option<String>,
    /// 主窗口缩放百分比，以默认尺寸（860×470）为 100%，下限 85%
    pub window_scale_pct: u32,
    /// 钉住浮窗数量上限（1-10）
    pub pin_limit: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            source_language: SourceLanguage::Auto,
            shortcuts: Shortcuts::default(),
            behavior: Behavior::default(),
            cache: CacheConfig::default(),
            vocabulary_path: None,
            window_scale_pct: 100,
            pin_limit: 5,
        }
    }
}

/// 便携模式：程序所在目录存在 data 文件夹时，全部数据落在其中。
/// 换设备时把整个程序文件夹（含 data）复制过去即可直接读取词库与设置。
fn portable_data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join("data");
    dir.is_dir().then_some(dir)
}

/// 应用数据目录：便携 data 目录优先，其次 %APPDATA%\com.lighttranslate.app（tauri 解析失败时手动回退）
pub fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    let dir = portable_data_dir()
        .or_else(|| {
            app.path()
                .app_data_dir()
                .ok()
                .filter(|p| !p.as_os_str().is_empty())
        })
        .or_else(|| std::env::var_os("APPDATA").map(|v| PathBuf::from(v).join("com.lighttranslate.app")))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("创建数据目录失败 {}: {}", dir.display(), e);
    }
    log::info!("数据目录: {}", dir.display());
    dir
}

pub fn log_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_log_dir()
        .ok()
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(|v| PathBuf::from(v).join("com.lighttranslate.app").join("logs"))
        })
        .unwrap_or_else(|| data_dir(app).join("logs"))
}

pub fn config_path(app: &tauri::AppHandle) -> PathBuf {
    data_dir(app).join("config.json")
}

pub fn default_vocabulary_path(app: &tauri::AppHandle) -> PathBuf {
    data_dir(app).join("vocabulary.json")
}

pub fn cache_path(app: &tauri::AppHandle) -> PathBuf {
    data_dir(app).join("cache.json")
}

pub fn backups_dir(app: &tauri::AppHandle) -> PathBuf {
    let p = data_dir(app).join("backups");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn vocabulary_backups_dir(app: &tauri::AppHandle, path: &Path) -> PathBuf {
    if path == default_vocabulary_path(app) {
        backups_dir(app)
    } else {
        path.with_extension("backups")
    }
}

pub fn vocabulary_path(app: &tauri::AppHandle, cfg: &Config) -> PathBuf {
    match &cfg.vocabulary_path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => default_vocabulary_path(app),
    }
}

pub fn load(app: &tauri::AppHandle) -> AppResult<(Config, Option<String>)> {
    store::read_json(&config_path(app))
}

pub fn save(app: &tauri::AppHandle, cfg: &Config) -> AppResult<()> {
    store::write_json_atomic(&config_path(app), cfg)
}

/// 校验路径可否作为词库文件
pub fn validate_vocabulary_target(path: &str) -> AppResult<PathBuf> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(crate::error::AppError::msg("请选择词库文件的完整路径"));
    }
    if p.extension().map(|e| !e.eq_ignore_ascii_case("json")).unwrap_or(true) {
        return Err(crate::error::AppError::msg("词库文件必须以 .json 结尾"));
    }
    let parent = p.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    store::ensure_writable_dir(&parent)?;
    Ok(p.to_path_buf())
}
