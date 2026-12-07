//! 查询缓存 cache.json：可重建，有上限。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::AppResult;
use crate::model::{normalize_text, normalize_word, CacheEntry, CacheFile, ContentKind, Lookup};
use crate::store;

pub struct Cache {
    path: PathBuf,
    data: CacheFile,
    max_entries: usize,
}

impl Cache {
    pub fn load(path: &Path, max_entries: usize) -> AppResult<Self> {
        let (mut data, _) = store::read_json::<CacheFile>(path)?;
        if data.version == 0 {
            data.version = 1;
        }
        Ok(Cache { path: path.to_path_buf(), data, max_entries: max_entries.max(10) })
    }

    pub fn key_for(kind: ContentKind, text: &str) -> String {
        match kind {
            ContentKind::Word => normalize_word(text),
            ContentKind::Phrase => normalize_text(text),
            ContentKind::Sentence => text.trim().to_string(),
        }
    }

    pub fn get(&mut self, key: &str) -> Option<Lookup> {
        self.data.entries.get(key).map(|e| e.lookup.clone())
    }

    pub fn put(&mut self, key: &str, lookup: Lookup) -> AppResult<()> {
        self.data.entries.insert(
            key.to_string(),
            CacheEntry { created_at: chrono::Local::now().to_rfc3339(), lookup },
        );
        // 超出上限时淘汰最早的条目
        while self.data.entries.len() > self.max_entries {
            let oldest = self
                .data
                .entries
                .iter()
                .min_by_key(|(_, e)| e.created_at.clone())
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.data.entries.remove(&k);
                }
                None => break,
            }
        }
        store::write_json_atomic(&self.path, &self.data)?;
        Ok(())
    }

    pub fn clear(&mut self) -> AppResult<()> {
        self.data.entries.clear();
        store::write_json_atomic(&self.path, &self.data)
    }

    pub fn len(&self) -> usize {
        self.data.entries.len()
    }
}

pub struct CacheState(pub Mutex<Option<Cache>>);

impl CacheState {
    pub fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, Option<Cache>>> {
        self.0.lock()
    }
}
