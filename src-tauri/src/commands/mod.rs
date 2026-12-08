//! 暴露给前端的 Tauri 命令，按领域分文件。

pub mod popups;
pub mod query;
pub mod screenshot;
pub mod settings;
pub mod vocab;

use crate::config::Config;
use crate::state::AppState;

fn config_of(state: &AppState) -> Config {
    state.config.lock().map(|c| c.clone()).unwrap_or_default()
}
