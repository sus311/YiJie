//! 内置英汉词典。数据筛选自 ECDICT（MIT），见 data/ECDICT-NOTICE.txt。

use crate::textdb::find_row;

const ROWS: &[u8] = include_bytes!("../data/dict-en-zh.tsv");
/// 不规则词形到原形的对照表（ran → run），由 tools/build_forms.py 生成。
const FORM_ROWS: &[u8] = include_bytes!("../data/dict-forms.tsv");
/// 常用短语表（give up、by the way），由 tools/build_phrases.py 生成。
const PHRASE_ROWS: &[u8] = include_bytes!("../data/dict-phrases.tsv");
/// 短语表里最长的短语词数。
const MAX_PHRASE_WORDS: usize = 5;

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
    /// 词形说明，如 "过去式"；只有经变形表命中时才有。
    pub form_label: Option<&'static str>,
}

impl DictHit {
    /// 词条释义：义项按行分隔；派生命中时附带来源说明。
    pub fn meaning_text(&self) -> String {
        let glosses = self.glosses.replace('\u{1f}', "\n");
        match (self.stem, self.form_label) {
            (Some(stem), Some(label)) => format!("（{stem} 的{label}）\n{glosses}"),
            (Some(stem), None) => format!("{glosses}\n（由 {stem} 派生）"),
            (None, _) => glosses,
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
        let converted = normalize_us_phonetic(trimmed);
        let inner = converted.trim_matches('/');
        return format!("/{}/", drop_stress_on_monosyllable(inner, "ːəeæaɑɔɒʌɜiuɪʊo"));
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
    format!("/{}/", drop_stress_on_monosyllable(&out, VOWELS))
}

/// 单音节词在现行词典里不标重音（ran /ræn/、mice /maɪs/）。
/// 夹在辅音之间或接在辅音后结尾的 l/n/m 是成音节辅音（apple /ˈæpl/、present /ˈpreznt/），
/// 这类词按多音节处理，保留重音。
fn drop_stress_on_monosyllable(phonetic: &str, vowels: &str) -> String {
    let Some(unstressed) = phonetic.strip_prefix('ˈ') else {
        return phonetic.to_owned();
    };
    if unstressed.contains(['ˈ', 'ˌ', ' ']) {
        return phonetic.to_owned();
    }
    let mut vowel_groups = 0;
    let mut previous_was_vowel = false;
    for c in unstressed.chars() {
        let is_vowel = vowels.contains(c);
        if is_vowel && !previous_was_vowel {
            vowel_groups += 1;
        }
        previous_was_vowel = is_vowel;
    }
    let chars: Vec<char> = unstressed.chars().collect();
    let has_syllabic_consonant = chars.iter().enumerate().any(|(index, &c)| {
        let follows_consonant = index > 0 && !vowels.contains(chars[index - 1]) && chars[index - 1] != 'r';
        let precedes_consonant_or_end = chars.get(index + 1).is_none_or(|next| !vowels.contains(*next));
        matches!(c, 'l' | 'n' | 'm') && follows_consonant && precedes_consonant_or_end
    });
    if vowel_groups == 1 && !has_syllabic_consonant {
        unstressed.to_owned()
    } else {
        phonetic.to_owned()
    }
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

/// 查常用短语表，返回按行分隔的释义。大小写和多余空格不影响命中；带标点的句子不查。
pub fn lookup_phrase(text: &str) -> Option<String> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let is_phrase_shaped = (2..=MAX_PHRASE_WORDS).contains(&words.len())
        && words.iter().all(|word| word.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '-'));
    if !is_phrase_shaped {
        return None;
    }
    let row = std::str::from_utf8(find_row(PHRASE_ROWS, &words.join(" "))?).ok()?;
    let glosses = row.split_once('\t')?.1;
    Some(glosses.replace('\u{1f}', "\n"))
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

/// 先直接查词；再查不规则词形表（ran → run）；最后按常见后缀还原词干（checkpointer → checkpoint）。
pub fn lookup_with_derivation(word: &str) -> Option<DictHit> {
    if let Some(hit) = lookup(word) {
        return Some(hit);
    }
    if let Some(hit) = lookup_irregular_form(word) {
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

fn lookup_irregular_form(word: &str) -> Option<DictHit> {
    let form_row = std::str::from_utf8(find_row(FORM_ROWS, word)?).ok()?;
    let mut fields = form_row.split('\t');
    fields.next()?; // 词形本身
    let lemma = fields.next()?;
    let label = fields.next().filter(|label| !label.is_empty());
    let lemma_row = find_row(ROWS, lemma)?;
    let mut hit = parse_row(lemma_row)?;
    hit.stem = Some(lemma_row_word(lemma_row));
    hit.form_label = label;
    Some(hit)
}

fn lemma_row_word(row: &'static [u8]) -> &'static str {
    std::str::from_utf8(row).ok().and_then(|text| text.split('\t').next()).unwrap_or("")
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
    Some(DictHit { phonetic, part_of_speech, glosses, stem: None, form_label: None })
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
    fn resolves_irregular_forms_to_their_lemma() {
        let ran = lookup_with_derivation("ran").expect("ran 应还原为 run");
        assert_eq!(ran.stem, Some("run"));
        assert!(ran.meaning_text().starts_with("（run 的过去式）"), "{}", ran.meaning_text());
        assert_eq!(lookup_with_derivation("went").and_then(|hit| hit.stem), Some("go"));
        assert_eq!(lookup_with_derivation("mice").and_then(|hit| hit.stem), Some("mouse"));
        assert_eq!(lookup_with_derivation("happiest").and_then(|hit| hit.stem), Some("happy"));
        // 词典里直接有的词不走变形表
        assert_eq!(lookup_with_derivation("children").and_then(|hit| hit.stem), None);
    }

    #[test]
    fn looks_up_common_phrases() {
        assert!(lookup_phrase("give up").is_some_and(|meaning| meaning.starts_with("放弃")));
        assert_eq!(lookup_phrase("  By   The Way ").as_deref(), Some("在途中, 顺便"));
        assert_eq!(lookup_phrase("as soon as possible").as_deref(), Some("尽快"));
        assert!(lookup_phrase("give up.").is_none(), "带标点的句子不查短语表");
        assert!(lookup_phrase("give").is_none(), "单个词走词典");
        assert!(lookup_phrase("this is not a phrase in the table").is_none());
    }

    #[test]
    fn common_inflections_use_the_everyday_meaning_of_their_lemma() {
        for (form, lemma) in [("greatest", "great"), ("faster", "fast"), ("increasing", "increase"), ("trading", "trade")] {
            let hit = lookup_with_derivation(form).unwrap_or_else(|| panic!("{form} 应能查到"));
            assert_eq!(hit.stem, Some(lemma), "{form}");
            assert!(!hit.meaning_text().starts_with('['), "{form}: {}", hit.meaning_text());
        }
    }

    #[test]
    fn reviewed_common_words_replace_domain_only_meanings() {
        assert!(lookup("laptop").is_some_and(|hit| hit.glosses.contains("笔记本电脑")));
        assert!(lookup("affordable").is_some_and(|hit| hit.glosses.contains("负担得起")));
        assert!(lookup("download").is_some_and(|hit| hit.glosses.starts_with("v. 下载")));
        assert!(lookup("internet").is_some_and(|hit| !hit.glosses.contains('[')));
    }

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
        assert_eq!(normalize_phonetic("/ˈkɔɹs/"), "/kɔːrs/");
        assert_eq!(normalize_phonetic("/ˈlɝn/"), "/lɜːrn/");
        assert_eq!(normalize_phonetic("/ˈfɑðɚ/"), "/ˈfɑːðər/");
        assert_eq!(normalize_phonetic("/ˈbɔɪ/"), "/bɔɪ/");
        assert_eq!(normalize_phonetic("/ˈræn/"), "/ræn/");
        assert_eq!(normalize_phonetic("/ˈwɛnt/"), "/went/");
        assert_eq!(normalize_phonetic("'ræn"), "/ræn/");
        assert_eq!(normalize_phonetic("'mais"), "/maɪs/");
        assert_eq!(normalize_phonetic("'æpl"), "/ˈæpl/");
        assert_eq!(normalize_phonetic("'bʌtn"), "/ˈbʌtn/");
        assert_eq!(normalize_phonetic(""), "");
        let hit = lookup("present").expect("present 应在词典中");
        assert!(hit.phonetic.starts_with('\'') || hit.phonetic.starts_with('/'));
    }
}
