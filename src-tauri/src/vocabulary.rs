//! 本地词库：收藏、去重、编辑、删除、备份、导入导出。JSON 是唯一主存储。

#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{AppError, AppResult};
use crate::model::{normalize_word, normalize_text, Example, Lookup, VocabularyFile, WordEntry};
use crate::store;

const BACKUP_KEEP: usize = 10;
const BACKUP_EVERY_WRITES: u32 = 20;
const BACKUP_MIN_INTERVAL_MIN: i64 = 30;

pub struct Vocabulary {
    pub path: PathBuf,
    pub backups_dir: PathBuf,
    data: VocabularyFile,
    writes: u32,
    last_backup: Option<chrono::DateTime<chrono::Local>>,
}

impl Vocabulary {
    /// 从文件加载；文件损坏时原文件会被移到一边并返回提示
    pub fn load(path: &Path, backups_dir: &Path) -> AppResult<(Self, Option<String>)> {
        let (data, mut notice) = store::read_json::<VocabularyFile>(path)?;
        let mut data = Self::validated(data)?;
        if let Some(message) = notice.as_mut() {
            match Self::restore_backup(path, backups_dir) {
                Ok(Some(restored)) => {
                    data = restored;
                    message.push_str(" 已从最近一份有效备份恢复词库。");
                }
                Ok(None) => message.push_str(" 没有可用的词库备份，当前使用空词库。"),
                Err(e) => message.push_str(&format!(" 自动恢复失败：{e}")),
            }
        }
        Ok((Self::from_data(path, backups_dir, data), notice))
    }

    fn from_data(path: &Path, backups_dir: &Path, data: VocabularyFile) -> Self {
        Self { path: path.to_path_buf(), backups_dir: backups_dir.to_path_buf(), data, writes: 0, last_backup: None }
    }

    fn validated(mut data: VocabularyFile) -> AppResult<VocabularyFile> {
        match data.version {
            0 => data.version = 1,
            1 => {}
            version => return Err(AppError::msg(format!("词库版本 {version} 暂不支持"))),
        }
        if data.words.iter().any(|word| normalize_word(&word.word).is_empty()) {
            return Err(AppError::msg("词库数据校验失败：存在空单词"));
        }
        let mut ids = std::collections::HashSet::new();
        for word in &mut data.words {
            while word.id.is_empty() || !ids.insert(word.id.clone()) {
                word.id = WordEntry::new_id();
            }
        }
        Ok(data)
    }

    fn read_existing(path: &Path) -> AppResult<VocabularyFile> {
        let (data, notice) = store::read_json_keep(path)?;
        if let Some(error) = notice {
            return Err(AppError::msg(error));
        }
        Self::validated(data)
    }

    fn restore_backup(path: &Path, backups_dir: &Path) -> AppResult<Option<VocabularyFile>> {
        for backup in store::backup_paths(path, backups_dir)? {
            if let Ok(data) = Self::read_existing(&backup) {
                store::write_json_atomic(path, &data)?;
                return Ok(Some(data));
            }
        }
        Ok(None)
    }

    pub fn path_str(&self) -> String {
        self.path.to_string_lossy().to_string()
    }

    pub fn len(&self) -> usize {
        self.data.words.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.data.words.is_empty()
    }

    pub fn all(&self) -> Vec<WordEntry> {
        let mut v = self.data.words.clone();
        v.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.updated_at.cmp(&a.updated_at)));
        v
    }

    pub fn find(&self, word: &str) -> Option<&WordEntry> {
        let key = normalize_word(word);
        self.data.words.iter().find(|w| normalize_word(&w.word) == key)
    }

    pub fn get(&self, id: &str) -> Option<&WordEntry> {
        self.data.words.iter().find(|w| w.id == id)
    }

    /// 收藏；返回 (词条, 是否已存在)
    pub fn add(&mut self, entry: WordEntry) -> AppResult<(WordEntry, bool)> {
        if normalize_text(&entry.word).is_empty() {
            return Err(AppError::msg("单词不能为空"));
        }
        if let Some(existing) = self.find(&entry.word) {
            return Ok((existing.clone(), true));
        }
        let mut e = entry;
        if e.id.is_empty() {
            e.id = WordEntry::new_id();
        }
        e.word = normalize_text(&e.word);
        if e.created_at.is_empty() {
            e.created_at = WordEntry::now_stamp();
        }
        e.updated_at = WordEntry::now_stamp();
        let mut data = self.data.clone();
        data.words.push(e.clone());
        self.commit(data)?;
        Ok((e, false))
    }

    /// 用户手动编辑：标记 edited = true
    pub fn update(&mut self, id: &str, patch: WordEntry) -> AppResult<WordEntry> {
        let pos = self.data.words.iter().position(|w| w.id == id).ok_or_else(|| AppError::msg("词条不存在"))?;
        let key = normalize_word(&patch.word);
        if key.is_empty() {
            return Err(AppError::msg("单词不能为空"));
        }
        if let Some(other) = self.data.words.iter().position(|w| w.id != id && normalize_word(&w.word) == key) {
            let name = self.data.words[other].word.clone();
            return Err(AppError::msg(format!("已存在单词「{}」，请合并为一个词条", name)));
        }
        let mut data = self.data.clone();
        let old = &mut data.words[pos];
        old.word = normalize_text(&patch.word);
        old.phonetic = patch.phonetic.trim().to_string();
        old.meaning = patch.meaning.trim().to_string();
        old.part_of_speech = patch.part_of_speech.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        old.examples = patch.examples.into_iter().filter(|e| !e.english.trim().is_empty()).collect();
        old.edited = true;
        old.updated_at = WordEntry::now_stamp();
        let out = old.clone();
        self.commit(data)?;
        Ok(out)
    }

    /// 用本地翻译更新词条释义（用户明确确认后调用）；已手动编辑的词条必须 force = true
    pub fn apply_translation(&mut self, id: &str, lookup: &Lookup, force: bool) -> AppResult<WordEntry> {
        let Lookup::Word { entry } = lookup else {
            return Err(AppError::msg("只有单词词条可以更新离线释义"));
        };
        let pos = self.data.words.iter().position(|w| w.id == id).ok_or_else(|| AppError::msg("词条不存在"))?;
        if self.data.words[pos].edited && !force {
            return Err(AppError::msg("这个词条被你手动修改过，已阻止覆盖。请到词库页确认后使用「用 AI 结果更新」。"));
        }
        let mut data = self.data.clone();
        let old = &mut data.words[pos];
        if old.phonetic.is_empty() {
            old.phonetic.clone_from(&entry.phonetic);
        }
        old.meaning.clone_from(&entry.meaning);
        old.updated_at = WordEntry::now_stamp();
        let out = old.clone();
        self.commit(data)?;
        Ok(out)
    }

    pub fn remove(&mut self, id: &str) -> AppResult<()> {
        let pos = self.data.words.iter().position(|w| w.id == id).ok_or_else(|| AppError::msg("词条不存在"))?;
        let mut data = self.data.clone();
        data.words.remove(pos);
        self.commit(data)
    }

    /// 导入另一个 JSON 词库文件，按单词去重合并（只读源文件，不会修改或移动它）
    pub fn import(&mut self, path: &Path) -> AppResult<(usize, usize)> {
        let incoming = Self::read_existing(path).map_err(|e| AppError::msg(format!("导入失败：{e}")))?;
        let mut data = self.data.clone();
        let mut words: std::collections::HashSet<_> = data.words.iter().map(|w| normalize_word(&w.word)).collect();
        let mut imported = 0;
        let mut skipped = 0;
        for mut e in incoming.words {
            if !words.insert(normalize_word(&e.word)) {
                skipped += 1;
                continue;
            }
            e.id = WordEntry::new_id();
            e.created_at = if e.created_at.is_empty() { WordEntry::now_stamp() } else { e.created_at };
            e.updated_at = if e.updated_at.is_empty() { e.created_at.clone() } else { e.updated_at };
            data.words.push(e);
            imported += 1;
        }
        if imported > 0 {
            self.commit(data)?;
        }
        Ok((imported, skipped))
    }

    pub fn export(&self, path: &Path) -> AppResult<()> {
        store::write_json_atomic(path, &self.data)
    }

    /// 切换词库位置：目标不存在则复制当前词库；存在则加载它
    pub fn prepare_relocation(&self, new_path: &Path, backups_dir: &Path) -> AppResult<Self> {
        let data = if new_path.exists() {
            Self::read_existing(new_path)?
        } else {
            store::write_json_atomic(new_path, &self.data)?;
            self.data.clone()
        };
        Ok(Self::from_data(new_path, backups_dir, data))
    }

    fn commit(&mut self, data: VocabularyFile) -> AppResult<()> {
        let data = Self::validated(data)?;
        self.maybe_backup()?;
        store::write_json_atomic(&self.path, &data)?;
        self.data = data;
        self.writes += 1;
        Ok(())
    }

    fn maybe_backup(&mut self) -> AppResult<()> {
        if !self.path.exists() {
            return Ok(());
        }
        let due_time = self
            .last_backup
            .map(|t| chrono::Local::now().signed_duration_since(t).num_minutes() >= BACKUP_MIN_INTERVAL_MIN)
            .unwrap_or(true);
        let due_writes = self.writes % BACKUP_EVERY_WRITES == 0;
        if due_time || (due_writes && self.writes > 0) {
            store::backup_file(&self.path, &self.backups_dir, BACKUP_KEEP)?;
            self.last_backup = Some(chrono::Local::now());
        }
        Ok(())
    }
}

/// 进程内共享的词库句柄
pub struct VocabState(pub Mutex<Vocabulary>);

impl VocabState {
    pub fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, Vocabulary>> {
        self.0.lock()
    }
}

#[allow(dead_code)]
pub type SharedVocab = std::sync::Arc<VocabState>;

/// 从 AI 结果构造可收藏的词条
pub fn entry_from_lookup(lookup: &Lookup) -> Option<WordEntry> {
    match lookup {
        Lookup::Word { entry } => {
            let mut e = entry.clone();
            e.id = String::new();
            e.created_at = String::new();
            e.updated_at = String::new();
            e.edited = false;
            Some(e)
        }
        _ => None,
    }
}

/// 判断本次释义与词库释义是否不同
pub fn differs(stored: &WordEntry, lookup: &Lookup) -> bool {
    match lookup {
        Lookup::Word { entry } => stored.meaning.trim() != entry.meaning.trim(),
        _ => false,
    }
}

#[allow(dead_code)]
fn _unused(_: Example) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("lt-vocab-{}", name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (dir.join("vocabulary.json"), dir.join("backups"), dir)
    }

    fn sample(word: &str) -> WordEntry {
        WordEntry {
            id: String::new(),
            word: word.into(),
            phonetic: "/x/".into(),
            meaning: "测试".into(),
            part_of_speech: Some("n.".into()),
            examples: vec![Example { english: "a b".into(), chinese: "甲".into() }],
            created_at: String::new(),
            updated_at: String::new(),
            edited: false,
        }
    }

    #[test]
    fn add_dedupe_edit_delete() {
        let (p, b, _dir) = temp("basic");
        let (mut v, _) = Vocabulary::load(&p, &b).unwrap();
        let (e1, existed) = v.add(sample("Retrieve")).unwrap();
        assert!(!existed);
        assert_eq!(e1.word, "Retrieve");
        let (_, existed2) = v.add(sample("retrieve")).unwrap();
        assert!(existed2, "大小写不敏感去重");
        assert_eq!(v.len(), 1);

        let mut patch = sample("retrieve");
        patch.meaning = "检索；取回".into();
        let updated = v.update(&e1.id, patch).unwrap();
        assert!(updated.edited);
        assert_eq!(v.get(&e1.id).unwrap().meaning, "检索；取回");

        // 落盘后重新加载
        let (v2, notice) = Vocabulary::load(&p, &b).unwrap();
        assert!(notice.is_none());
        assert_eq!(v2.len(), 1);
        assert_eq!(v2.all()[0].meaning, "检索；取回");

        v.remove(&e1.id).unwrap();
        assert!(v.is_empty());
        let _ = fs::remove_dir_all(_dir);
    }

    #[test]
    fn failed_write_keeps_current_words_and_invalid_target() {
        let (path, backups, dir) = temp("save-failure");
        let (mut vocab, _) = Vocabulary::load(&path, &backups).unwrap();
        vocab.add(sample("retrieve")).unwrap();

        let invalid = dir.join("other.json");
        fs::write(&invalid, b"{broken").unwrap();
        assert!(vocab.prepare_relocation(&invalid, &backups).is_err());
        assert_eq!(fs::read(&invalid).unwrap(), b"{broken");

        // A file where the backup directory should be makes the next write fail.
        fs::write(&backups, b"blocked").unwrap();
        assert!(vocab.add(sample("second")).is_err());
        assert!(vocab.find("second").is_none());
        let (reopened, _) = Vocabulary::load(&path, &backups).unwrap();
        assert_eq!(reopened.len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn restores_latest_valid_backup_without_losing_corrupt_file() {
        let (path, backups, dir) = temp("recovery");
        let (mut vocab, _) = Vocabulary::load(&path, &backups).unwrap();
        vocab.add(sample("retrieve")).unwrap();
        vocab.add(sample("second")).unwrap();
        fs::write(&path, b"{broken").unwrap();
        let (recovered, notice) = Vocabulary::load(&path, &backups).unwrap();
        assert!(notice.unwrap().contains("恢复"));
        assert!(recovered.find("retrieve").is_some());
        assert!(recovered.find("second").is_none());
        assert!(fs::read_dir(&dir).unwrap().filter_map(Result::ok).any(|entry| {
            entry.file_name().to_string_lossy().contains(".corrupt-")
                && fs::read(entry.path()).is_ok_and(|data| data == b"{broken")
        }));
        assert!(Vocabulary::load(&path, &backups).unwrap().1.is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn edited_not_overwritten_implicitly() {
        let (p, b, _dir) = temp("edit");
        let (mut v, _) = Vocabulary::load(&p, &b).unwrap();
        let (e, _) = v.add(sample("word")).unwrap();
        let mut patch = sample("word");
        patch.meaning = "用户改的".into();
        v.update(&e.id, patch).unwrap();
        let lookup = Lookup::Word { entry: sample("word") };
        assert!(v.apply_translation(&e.id, &lookup, false).is_err());
        assert_eq!(v.get(&e.id).unwrap().meaning, "用户改的");
        let after = v.apply_translation(&e.id, &lookup, true).unwrap();
        assert!(after.edited);
        assert_eq!(after.meaning, sample("word").meaning);
        let _ = fs::remove_dir_all(_dir);
    }
}
