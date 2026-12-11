//! 翻译查询：本地翻译、缓存与词库状态。

use tauri::{AppHandle, Manager, State};

use super::config_of;
use crate::cache::Cache;
use crate::error::{AppError, AppResult};
use crate::model::{ContentKind, Lookup, QueryResponse};
use crate::offline_mt::{self, SourceLanguage};
use crate::state::{AppState, PendingPopup};
use crate::vocabulary::differs;

/// 本地翻译、缓存及词库状态。
async fn run_query(state: &AppState, resource_dir: Option<std::path::PathBuf>, text: &str, force: bool) -> AppResult<QueryResponse> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::msg("查询内容为空"));
    }
    let cfg = config_of(state);
    let source = cfg.source_language.resolve(text)?;
    let kind = source.content_kind(text);
    let key = offline_cache_key(source, kind, text);

    let mut lookup: Option<Lookup> = None;
    let mut from_cache = false;
    let mut notice: Option<String> = None;

    if !force && cfg.cache.enabled {
        let hit = state.cache.lock().ok().and_then(|mut c| c.as_mut().and_then(|c| c.get(&key)));
        if let Some(mut cached) = hit {
            if let Lookup::Word { entry } = &mut cached {
                // 旧版本缓存里可能是未规范化或借用词干的音标，统一按当前规则重算
                entry.phonetic = crate::dictionary::best_phonetic(&entry.word);
            }
            lookup = Some(cached);
            from_cache = true;
        }
    }

    if lookup.is_none() {
        let result = offline_mt::query(resource_dir, text, source).await;
        match result {
            Ok(l) => {
                if cfg.cache.enabled {
                    let _ = state.cache.lock().ok().and_then(|mut c| c.as_mut().map(|c| c.put(&key, l.clone())));
                }
                lookup = Some(l);
            }
            Err(e) => notice = Some(e.to_string()),
        }
    }

    let (in_vocab, vocab_entry, vocab_differs) = {
        let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
        if kind == ContentKind::Word {
            match v.find(text) {
                Some(stored) => (true, Some(stored.clone()), lookup.as_ref().map(|l| differs(stored, l)).unwrap_or(false)),
                None => (false, None, false),
            }
        } else {
            (false, None, false)
        }
    };

    // 翻译失败时仍可显示已经收藏的释义。
    if lookup.is_none() {
        if let Some(stored) = &vocab_entry {
            lookup = Some(Lookup::Word { entry: stored.clone() });
        }
    }

    match lookup {
        Some(l) => Ok(QueryResponse { lookup: l, from_cache, in_vocabulary: in_vocab, vocabulary: vocab_entry, vocab_differs, notice }),
        None => Err(AppError::msg(notice.unwrap_or_else(|| "查询失败".into()))),
    }
}

#[tauri::command]
pub async fn query_text(app: AppHandle, state: State<'_, AppState>, text: String, force: Option<bool>) -> AppResult<QueryResponse> {
    let resource_dir = app.path().resource_dir().ok();
    run_query(&state, resource_dir, &text, force.unwrap_or(false)).await
}

pub(super) fn offline_cache_key(source: SourceLanguage, kind: ContentKind, text: &str) -> String {
    // v2：单词改为词典优先，旧缓存的模型释义不再命中。
        format!("bergamot-v1:{}:{}", source.code(), Cache::key_for(kind, text))
}

/// 浮窗挂载后取走待处理请求
#[tauri::command]
pub fn take_pending_popup(state: State<'_, AppState>) -> Option<PendingPopup> {
    state.pending_popup.lock().ok().and_then(|mut p| p.take())
}
