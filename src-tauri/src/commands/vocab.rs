//! 词库的增删改查、导入导出与位置迁移。

use std::path::Path;

use tauri::{AppHandle, Manager, State};

use super::config_of;
use crate::config;
use crate::error::{AppError, AppResult};
use crate::model::{ContentKind, Lookup, WordEntry};
use crate::offline_mt::{self, SourceLanguage};
use crate::state::AppState;
use crate::vocabulary::entry_from_lookup;

#[derive(serde::Serialize)]
pub struct AddResult {
    /// "added" | "exists"
    pub status: &'static str,
    pub entry: WordEntry,
}

#[derive(serde::Serialize)]
pub struct ImportResult {
    pub imported: usize,
    pub skipped: usize,
}

#[tauri::command]
pub fn vocabulary_list(state: State<'_, AppState>) -> AppResult<Vec<WordEntry>> {
    let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let mut words = v.all();
    // 展示时实时刷新音标：词典或规范化规则更新后，已收藏词条自动用上新音标，无需人工改
    for w in &mut words {
        refresh_entry_for_display(w);
    }
    Ok(words)
}

/// 展示前整理词条：音标按词典最新规则刷新（词典里没有的词保留原音标），并去掉旧数据里残留的 \r。
fn refresh_entry_for_display(entry: &mut WordEntry) {
    let phonetic = crate::dictionary::best_phonetic(&entry.word);
    if !phonetic.is_empty() {
        entry.phonetic = phonetic;
    }
    entry.meaning = entry.meaning.replace('\r', "");
    for example in &mut entry.examples {
        example.english = example.english.replace('\r', "");
        example.chinese = example.chinese.replace('\r', "");
    }
}

#[tauri::command]
pub fn vocabulary_get(state: State<'_, AppState>, id: String) -> AppResult<WordEntry> {
    let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let mut entry = v.get(&id).cloned().ok_or_else(|| AppError::msg("词条不存在"))?;
    refresh_entry_for_display(&mut entry);
    Ok(entry)
}

/// 收藏翻译结果中的单词
#[tauri::command]
pub fn vocabulary_add_from_lookup(state: State<'_, AppState>, lookup: Lookup) -> AppResult<AddResult> {
    let entry = entry_from_lookup(&lookup).ok_or_else(|| AppError::msg("只有单词可以收藏"))?;
    add_entry(state, entry)
}

/// 手动新增词条
#[tauri::command]
pub fn vocabulary_add(state: State<'_, AppState>, entry: WordEntry) -> AppResult<AddResult> {
    add_entry(state, entry)
}

fn add_entry(state: State<'_, AppState>, mut entry: WordEntry) -> AppResult<AddResult> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    entry.word = entry.word.trim().to_string();
    if entry.word.is_empty() {
        return Err(AppError::msg("单词不能为空"));
    }
    let (entry, existed) = v.add(entry)?;
    Ok(AddResult { status: if existed { "exists" } else { "added" }, entry })
}

#[tauri::command]
pub fn vocabulary_update(state: State<'_, AppState>, id: String, patch: WordEntry) -> AppResult<WordEntry> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    v.update(&id, patch)
}

#[tauri::command]
pub fn vocabulary_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    v.remove(&id)
}

/// 用最新 AI 结果更新词条（用户在界面上确认后调用）
#[tauri::command]
pub async fn vocabulary_retranslate(app: AppHandle, state: State<'_, AppState>, id: String, force: Option<bool>) -> AppResult<WordEntry> {
    let original = {
        let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
        v.get(&id).cloned().ok_or_else(|| AppError::msg("词条不存在"))?
    };
    let word = &original.word;
    let cfg = config_of(&state);
    let resource_dir = app.path().resource_dir().ok();
    let lookup = offline_mt::query(resource_dir, word, SourceLanguage::En).await?;
    if cfg.cache.enabled {
        let key = super::query::offline_cache_key(SourceLanguage::En, ContentKind::Word, word);
        let _ = state.cache.lock().ok().and_then(|mut c| c.as_mut().map(|c| c.put(&key, lookup.clone())));
    }
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    if v.get(&id) != Some(&original) {
        return Err(AppError::msg("查询期间词条已变化，请核对后重试"));
    }
    v.apply_translation(&id, &lookup, force.unwrap_or(false))
}

#[tauri::command]
pub fn vocabulary_import(state: State<'_, AppState>, path: String) -> AppResult<ImportResult> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let (imported, skipped) = v.import(Path::new(&path))?;
    Ok(ImportResult { imported, skipped })
}

#[tauri::command]
pub fn vocabulary_export(state: State<'_, AppState>, path: String) -> AppResult<()> {
    let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    v.export(Path::new(&path))
}

/// 修改词库文件位置
#[tauri::command]
pub async fn vocabulary_set_location(app: AppHandle, state: State<'_, AppState>, path: String) -> AppResult<String> {
    let _write = state.settings_write.lock().await;
    let target = config::validate_vocabulary_target(&path)?;
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let mut saved = state.config.lock().map_err(|_| AppError::msg("配置被占用"))?;
    let backups = config::vocabulary_backups_dir(&app, &target);
    let relocated = v.prepare_relocation(&target, &backups)?;
    let mut candidate = saved.clone();
    let target = target.to_string_lossy().into_owned();
    candidate.vocabulary_path = Some(target.clone());
    config::save(&app, &candidate)?;
    *saved = candidate;
    *v = relocated;
    Ok(target)
}
