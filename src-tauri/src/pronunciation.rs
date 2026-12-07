//! General American IPA data from ipa-dict. See data/IPA-NOTICE.txt.

use crate::textdb::find_row;

const EN_US: &[u8] = include_bytes!("../data/ipa-en-us.tsv");

pub fn phonetic(word: &str) -> Option<&'static str> {
    let key = word.trim().to_ascii_lowercase().replace('’', "'");
    if key.is_empty() {
        return None;
    }
    let row = find_row(EN_US, &key)?;
    let separator = row.iter().position(|&b| b == b'\t')?;
    std::str::from_utf8(&row[separator + 1..]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_embedded_pronunciations() {
        assert_eq!(phonetic("Retrieve"), Some("/ɹiˈtɹiv/"));
        assert_eq!(phonetic("it’s"), Some("/ˈɪts/"));
        assert_eq!(phonetic("'bout"), Some("/ˈbaʊt/"));
        assert_eq!(phonetic("zywicki"), Some("/zɪˈwɪki/"));
        assert_eq!(phonetic("unlisted-test-entry-xyz"), None);
    }
}
