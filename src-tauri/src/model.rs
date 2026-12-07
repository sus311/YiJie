//! 词库与查询结果的数据结构（与前端 types.ts 一一对应）。

use serde::{Deserialize, Serialize};

/// 例句
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Example {
    pub english: String,
    pub chinese: String,
}

/// 词库中的一个词条
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WordEntry {
    #[serde(default)]
    pub id: String,
    pub word: String,
    #[serde(default)]
    pub phonetic: String,
    #[serde(default)]
    pub meaning: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_of_speech: Option<String>,
    #[serde(default)]
    pub examples: Vec<Example>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    /// 用户是否手动修改过；修改过的词条不会被 AI 结果无提示覆盖
    #[serde(default)]
    pub edited: bool,
}

impl WordEntry {
    pub fn now_stamp() -> String {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    }

    pub fn new_id() -> String {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let n = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let c = COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("word_{n:x}_{c:x}")
    }

    /// 供前端编辑的词条（去掉只读字段）
    pub fn content_key(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.word,
            self.phonetic,
            self.meaning,
            self.part_of_speech.clone().unwrap_or_default(),
            self.examples
                .iter()
                .map(|e| format!("{}={}", e.english, e.chinese))
                .collect::<Vec<_>>()
                .join("||")
        )
        .to_lowercase()
    }
}

/// vocabulary.json 文件结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabularyFile {
    #[serde(default)]
    pub version: u32,
    pub words: Vec<WordEntry>,
}

impl Default for VocabularyFile {
    fn default() -> Self {
        VocabularyFile { version: 1, words: Vec::new() }
    }
}

/// 内容类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Word,
    Phrase,
    Sentence,
}

/// AI / 缓存返回的查询结果
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Lookup {
    Word {
        #[serde(flatten)]
        entry: WordEntry,
    },
    Phrase {
        text: String,
        meaning: String,
        #[serde(default)]
        note: String,
    },
    Sentence {
        text: String,
        translation: String,
    },
}

impl Lookup {
    pub fn kind(&self) -> ContentKind {
        match self {
            Lookup::Word { .. } => ContentKind::Word,
            Lookup::Phrase { .. } => ContentKind::Phrase,
            Lookup::Sentence { .. } => ContentKind::Sentence,
        }
    }
}

/// 返回给前端的完整查询响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResponse {
    pub lookup: Lookup,
    pub from_cache: bool,
    pub in_vocabulary: bool,
    /// 词库中已有的词条（若存在）
    pub vocabulary: Option<WordEntry>,
    /// AI 结果与词库词条内容是否不同（仅单词）
    pub vocab_differs: bool,
    /// 失败时给前端的提示（查询失败但词库中存在时仍返回词库数据）
    pub notice: Option<String>,
}

/// 缓存文件 cache.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub created_at: String,
    pub lookup: Lookup,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CacheFile {
    pub version: u32,
    pub entries: std::collections::HashMap<String, CacheEntry>,
}

/// 规范化单词：小写、去首尾空白、合并空白
pub fn normalize_word(s: &str) -> String {
    s.trim().split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// 规范化句子（保留大小写）
pub fn normalize_text(s: &str) -> String {
    s.trim().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 判断内容类型：单词 / 短语 / 句子
pub fn classify(text: &str) -> ContentKind {
    let t = text.trim();
    if t.is_empty() {
        return ContentKind::Sentence;
    }
    // 含句末标点或换行，视为句子
    if t.contains(['.', '!', '?', ';', ':', '\n']) && t.len() > 12 {
        return ContentKind::Sentence;
    }
    let tokens: Vec<&str> = t.split_whitespace().collect();
    let is_word_token = |w: &str| {
        w.chars()
            .all(|c| c.is_alphabetic() || c == '\'' || c == '-' || c == '’')
    };
    if tokens.len() == 1 && is_word_token(tokens[0]) {
        return ContentKind::Word;
    }
    // 开头大写的双词组合更可能是句子（如 “It works”），其余短组合按短语处理
    let starts_cap = t.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
    if tokens.len() == 2 && starts_cap {
        return ContentKind::Sentence;
    }
    if tokens.len() <= 4 && tokens.iter().all(|w| is_word_token(w)) {
        return ContentKind::Phrase;
    }
    ContentKind::Sentence
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_works() {
        assert_eq!(classify("retrieve"), ContentKind::Word);
        assert_eq!(classify("  Retrieve "), ContentKind::Word);
        assert_eq!(classify("give up"), ContentKind::Phrase);
        assert_eq!(classify("as soon as possible"), ContentKind::Phrase);
        assert_eq!(classify("The system retrieves relevant documents."), ContentKind::Sentence);
        assert_eq!(classify("It works"), ContentKind::Sentence);
        assert_eq!(classify("give up"), ContentKind::Phrase);
    }

    #[test]
    fn normalize_works() {
        assert_eq!(normalize_word("  Hello   World "), "hello world");
    }
}
