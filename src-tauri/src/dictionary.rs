//! 内置英汉词典。数据筛选自 ECDICT（MIT），见 data/ECDICT-NOTICE.txt。

use crate::textdb::find_row;

const ROWS: &[u8] = include_bytes!("../data/dict-en-zh.tsv");

/// 词典命中结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictHit {
    /// ECDICT 音标（不含斜杠）；ipa-dict 音标优先，这里作兜底。
    pub phonetic: &'static str,
    /// 词性标签，如 "n./v."；可能为空。
    pub part_of_speech: &'static str,
    /// 义项，最多 3 条，以 \x1f 分隔。
    pub glosses: &'static str,
    /// 派生还原命中的词干；直接命中为 None。
    pub stem: Option<&'static str>,
}

impl DictHit {
    /// 词条释义：义项按行分隔；派生命中时附带来源说明。
    pub fn meaning_text(&self) -> String {
        let glosses = self.glosses.replace('\u{1f}', "\n");
        match self.stem {
            Some(stem) => format!("{glosses}\n（由 {stem} 派生）"),
            None => glosses,
        }
    }
}

/// ECDICT 音标是旧版写法（' 表重音、: 表长音、西里尔 ә 表 ə、ai/ei/әu 表双元音、
/// 短元音 i/u 不区分松紧），这里转成现行教材写法（ˈlaɪtweɪt）并补上斜杠。
pub fn normalize_phonetic(raw: &str) -> String {
    let first_variant = keep_first_variant(raw);
    let trimmed = first_variant.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('/') {
        return normalize_us_phonetic(trimmed);
    }
    let raw_chars: Vec<char> = trimmed.chars().collect();
    let mut mapped = String::with_capacity(trimmed.len() + 8);
    for (index, &c) in raw_chars.iter().enumerate() {
        let followed_by_sound = raw_chars.get(index + 1).is_some_and(|next| !next.is_whitespace());
        match c {
            '\'' => mapped.push('ˈ'),
            ':' => mapped.push('ː'),
            '\u{04d9}' => mapped.push('ə'),
            '\u{0454}' | '\u{03b5}' => mapped.push('e'),
            '^' => mapped.push('ʌ'),
            'g' => mapped.push('ɡ'),
            'c' => mapped.push('k'),
            '\u{02ca}' => mapped.push('ˈ'),
            '\u{025b}' => mapped.push('e'),
            '\u{025d}' => mapped.push_str("ɜː"),
            '\u{025a}' => mapped.push('ə'),
            // ECDICT 用 . 或 , 标次重音（.ækəˈdiːmiə）
            '.' | ',' if followed_by_sound => mapped.push('ˌ'),
            _ => mapped.push(c),
        }
    }
    let old_to_new = [
        ("ɒː", "ɔː"),
        ("əː", "ɜː"),
        ("ai", "aɪ"),
        ("ei", "eɪ"),
        ("ɔi", "ɔɪ"),
        ("ɒi", "ɔɪ"),
        ("au", "aʊ"),
        ("əu", "əʊ"),
        ("ou", "əʊ"),
    ];
    for (old, new) in old_to_new {
        mapped = mapped.replace(old, new);
    }
    // 剩下的短 i/u：在辅音前写成 ɪ/ʊ（sit → sɪt、book → bʊk）；
    // 词尾、元音前和长音保留 i/u（city → ˈsɪti、medium → ˈmiːdiəm）。
    // 例外是音节开头的 iə/uə，它是双元音 ɪə/ʊə（near → nɪə、tour → tʊə）。
    const VOWELS: &str = "ːəeæaɑɔɒʌɜiuɪʊo";
    let chars: Vec<char> = mapped.chars().collect();
    let mut out = String::with_capacity(mapped.len() + 2);
    let mut vowel_in_syllable = false;
    for (index, &c) in chars.iter().enumerate() {
        let next = chars.get(index + 1).copied();
        let before_consonant = next.is_some_and(|n| n.is_alphabetic() && !VOWELS.contains(n));
        let centring_diphthong = next == Some('ə') && !vowel_in_syllable;
        match c {
            'i' if before_consonant || centring_diphthong => out.push('ɪ'),
            'u' if before_consonant || centring_diphthong => out.push('ʊ'),
            _ => out.push(c),
        }
        if c == 'ˈ' || c == 'ˌ' || c.is_whitespace() {
            vowel_in_syllable = false;
        } else if VOWELS.contains(c) {
            vowel_in_syllable = true;
        }
    }
    // 词尾弱读的 ɪ 按现行词典写成 i（happy /ˈhæpi/），单独的 ɜ 补长音符号。
    let out = out.replace("ɜː", "ɜ").replace('ɜ', "ɜː");
    let out = match out.strip_suffix('ɪ') {
        Some(stem) if stem.chars().last().is_some_and(|last| !VOWELS.contains(last)) => format!("{stem}i"),
        _ => out,
    };
    format!("/{out}/")
}

/// ECDICT 一条音标里可能挤着多个读法和备注（"a, -b; c (for v.)"），只保留第一个，
/// 并去掉括号里的可选音（(r)）、方括号、问号等非音标符号。
fn keep_first_variant(raw: &str) -> String {
    let mut text = raw.trim();
    for separator in [";", "；", ", ", " (for", " 意大利语"] {
        if let Some(position) = text.find(separator) {
            text = &text[..position];
        }
    }
    text.replace("(r)", "")
        .chars()
        .filter(|c| !matches!(c, '(' | ')' | '（' | '）' | '[' | ']' | '?' | '@' | '=' | '-'))
        .collect()
}

/// ipa-dict 兜底音标是美式宽式字母（ɹ ɫ ɝ ɚ），改成剑桥词典美式写法。
fn normalize_us_phonetic(slashed: &str) -> String {
    let converted = slashed
        .replace('ɫ', "l")
        .replace('ɹ', "r")
        .replace('ɝ', "ɜːr")
        .replace('ɚ', "ər")
        .replace('ɛ', "e")
        .replace('g', "ɡ");
    let mut out = String::with_capacity(converted.len() + 4);
    let chars: Vec<char> = converted.chars().collect();
    for (index, &c) in chars.iter().enumerate() {
        out.push(c);
        let next = chars.get(index + 1).copied();
        // ɑ、ɔ 在美式词典里写长音（ɑː、ɔː），ɔɪ 双元音除外。
        let needs_length = match c {
            'ɑ' => next != Some('ː'),
            'ɔ' => !matches!(next, Some('ː') | Some('ɪ')),
            _ => false,
        };
        if needs_length {
            out.push('ː');
        }
    }
    out
}

pub fn lookup(word: &str) -> Option<DictHit> {
    parse_row(find_row(ROWS, word)?)
}

/// 单词的展示音标：ECDICT 原词优先（派生词不借用词干音标），再用 ipa-dict，统一规范化。
pub fn best_phonetic(word: &str) -> String {
    let key = word.trim().to_lowercase().replace('’', "'");
    let from_dict = lookup(&key).map(|hit| normalize_phonetic(hit.phonetic)).unwrap_or_default();
    if !from_dict.is_empty() {
        return from_dict;
    }
    crate::pronunciation::phonetic(&key).map(normalize_phonetic).unwrap_or_default()
}

/// 先直接查词；查不到再按常见后缀还原词干查（如 checkpointer → checkpoint）。
pub fn lookup_with_derivation(word: &str) -> Option<DictHit> {
    if let Some(hit) = lookup(word) {
        return Some(hit);
    }
    for candidate in stem_candidates(word) {
        if let Some(row) = find_row(ROWS, &candidate) {
            let mut hit = parse_row(row)?;
            let stem = std::str::from_utf8(row)
                .ok()
                .and_then(|text| text.split('\t').next())
                .unwrap_or("");
            hit.stem = Some(stem);
            return Some(hit);
        }
    }
    None
}

fn parse_row(row: &'static [u8]) -> Option<DictHit> {
    let text = std::str::from_utf8(row).ok()?;
    let mut fields = text.split('\t');
    fields.next()?; // 词本身
    let phonetic = fields.next().unwrap_or("");
    let part_of_speech = fields.next().unwrap_or("");
    let glosses = fields.next().unwrap_or("");
    if glosses.is_empty() {
        return None;
    }
    Some(DictHit { phonetic, part_of_speech, glosses, stem: None })
}

/// 常见英语后缀的还原候选，按尝试顺序返回。
fn stem_candidates(word: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |stem: String| {
        if stem.len() >= 3 && !out.contains(&stem) {
            out.push(stem);
        }
    };
    for suffix in ["ies", "ing", "ed", "es", "er", "or", "ly", "ness", "ment", "s"] {
        if let Some(stem) = word.strip_suffix(suffix) {
            push(stem.to_owned());
            // running → runn → run：去掉重叠辅音
            let bytes = stem.as_bytes();
            if bytes.len() >= 2 {
                let last = bytes[bytes.len() - 1];
                if last == bytes[bytes.len() - 2] && last.is_ascii_alphabetic() {
                    push(stem[..stem.len() - 1].to_owned());
                }
            }
            // abrade → abrad：补回词尾 e
            push(format!("{stem}e"));
        }
    }
    // abilities → ability
    if let Some(stem) = word.strip_suffix("ies") {
        push(format!("{stem}y"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_multi_sense_glosses() {
        let hit = lookup("present").expect("present 应在词典中");
        assert!(hit.glosses.contains('\u{1f}'), "present 应有多个义项：{}", hit.glosses);
        assert!(hit.stem.is_none());
        let meaning = hit.meaning_text();
        assert!(meaning.lines().count() >= 2, "释义应多行：{meaning}");
    }

    #[test]
    fn derives_inflected_and_agent_forms() {
        let abilities = lookup_with_derivation("abilities").expect("abilities 应能还原");
        assert_eq!(abilities.stem, Some("ability"));
        assert!(abilities.meaning_text().contains("（由 ability 派生）"));

        let checkpointer = lookup_with_derivation("checkpointer").expect("checkpointer 应能还原");
        assert_eq!(checkpointer.stem, Some("checkpoint"));
    }

    #[test]
    fn misses_unknown_words() {
        assert!(lookup_with_derivation("unlisted-test-entry-xyz").is_none());
    }

    #[test]
    fn normalizes_ecdict_phonetics_to_ipa() {
        assert_eq!(best_phonetic("lightweight"), "/ˈlaɪtweɪt/");
        assert_eq!(best_phonetic("medium"), "/ˈmiːdiəm/");
        assert_eq!(best_phonetic("global"), "/ˈɡləʊbl/");
        assert_eq!(normalize_phonetic("'preznt"), "/ˈpreznt/");
        assert_eq!(normalize_phonetic("di'velәp"), "/dɪˈveləp/");
        assert_eq!(normalize_phonetic("mi:nz"), "/miːnz/");
        assert_eq!(normalize_phonetic("'laitweit"), "/ˈlaɪtweɪt/");
        assert_eq!(normalize_phonetic("'mi:diәm"), "/ˈmiːdiəm/");
        assert_eq!(normalize_phonetic("'siti"), "/ˈsɪti/");
        assert_eq!(normalize_phonetic("buk"), "/bʊk/");
        assert_eq!(normalize_phonetic("gou"), "/ɡəʊ/");
        assert_eq!(normalize_phonetic("bɒi"), "/bɔɪ/");
        assert_eq!(normalize_phonetic("nau"), "/naʊ/");
        assert_eq!(normalize_phonetic(".ækә'di:miә"), "/ˌækəˈdiːmiə/");
        assert_eq!(normalize_phonetic("ɒ:l'ðou"), "/ɔːlˈðəʊ/");
        assert_eq!(normalize_phonetic("'æktʃuәl"), "/ˈæktʃuəl/");
        assert_eq!(normalize_phonetic("niә"), "/nɪə/");
        assert_eq!(normalize_phonetic("ai'diә"), "/aɪˈdɪə/");
        assert_eq!(normalize_phonetic("tuә"), "/tʊə/");
        assert_eq!(normalize_phonetic("/ɹiˈtɹiv/"), "/riˈtriv/");
        assert_eq!(normalize_phonetic("ə'ki:mənid; ə'kem-"), "/əˈkiːmənɪd/");
        assert_eq!(normalize_phonetic("æb'keiʒə, -zi:ə, -'ka:-"), "/æbˈkeɪʒə/");
        assert_eq!(normalize_phonetic("ˈbɪzɪ"), "/ˈbɪzi/");
        assert_eq!(normalize_phonetic("'ɛrɡʌn"), "/ˈerɡʌn/");
        assert_eq!(normalize_phonetic("/ˈlɝnɪŋ/"), "/ˈlɜːrnɪŋ/");
        assert_eq!(normalize_phonetic("/ˈkɔɹs/"), "/ˈkɔːrs/");
        assert_eq!(normalize_phonetic("/ˈfɑðɚ/"), "/ˈfɑːðər/");
        assert_eq!(normalize_phonetic("/ˈbɔɪ/"), "/ˈbɔɪ/");
        assert_eq!(normalize_phonetic(""), "");
        let hit = lookup("present").expect("present 应在词典中");
        assert!(hit.phonetic.starts_with('\'') || hit.phonetic.starts_with('/'));
    }
}
