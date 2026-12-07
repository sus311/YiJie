//! 内置例句库。数据来自 Tatoeba（CC-BY 2.0 FR），见 data/TATOEBA-NOTICE.txt。

use crate::model::Example;
use crate::textdb::find_row;

const ROWS: &[u8] = include_bytes!("../data/examples-en-zh.tsv");

/// 返回某个词的 1-2 条例句；没有时为空列表。
pub fn lookup(word: &str) -> Vec<Example> {
    let Some(row) = find_row(ROWS, word) else { return Vec::new() };
    let Some(separator) = row.iter().position(|&b| b == b'\t') else { return Vec::new() };
    let Ok(payload) = std::str::from_utf8(&row[separator + 1..]) else { return Vec::new() };
    payload
        .split('\u{1e}')
        .filter_map(|pair| {
            let (english, chinese) = pair.split_once('\u{1f}')?;
            Some(Example { english: english.to_owned(), chinese: chinese.to_owned() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_examples_for_common_words() {
        let examples = lookup("time");
        assert!(!examples.is_empty(), "time 应有例句");
        assert!(examples.len() <= 2);
        assert!(examples.iter().all(|e| !e.english.is_empty()));
    }

    #[test]
    fn misses_unknown_words() {
        assert!(lookup("unlisted-test-entry-xyz").is_empty());
    }
}
