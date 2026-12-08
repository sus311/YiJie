//! 离线中英互译：使用 Argos Translate 发布的量化 OPUS-MT 模型，在 CPU 上推理。

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

use crate::error::{AppError, AppResult};
use crate::model::{classify, ContentKind, Lookup, WordEntry};

const IDLE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceLanguage {
    #[default]
    Auto,
    En,
    Zh,
}

impl SourceLanguage {
    pub fn resolve(self, text: &str) -> AppResult<Self> {
        if self != Self::Auto {
            return Ok(self);
        }

        let mut han = false;
        for c in text.chars() {
            match c {
                '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{3134f}' => han = true,
                '\u{3040}'..='\u{30ff}' | '\u{ff66}'..='\u{ff9f}' | '\u{0400}'..='\u{052f}' | '\u{ac00}'..='\u{d7af}' => {
                    return Err(AppError::msg("译界只支持英语和中文互译"));
                }
                _ => {}
            }
        }
        Ok(if han { Self::Zh } else { Self::En })
    }

    pub fn content_kind(self, text: &str) -> ContentKind {
        if self == Self::En { classify(text) } else { ContentKind::Sentence }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::En => "en",
            Self::Zh => "zh",
        }
    }
}

struct Worker {
    directory: PathBuf,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    last_used: Instant,
}

#[derive(Serialize)]
struct Request<'a> {
    source: &'static str,
    rows: Vec<Vec<&'a str>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Response {
    Success { translation: String },
    Failure { error: String },
}

static WORKER: Mutex<Option<Worker>> = Mutex::new(None);

const CHINESE_PUNCTUATION: [(char, char); 6] =
    [(',', '，'), ('.', '。'), ('?', '？'), ('!', '！'), (':', '：'), (';', '；')];
const CHINESE_ENDINGS: &str = "。！？…”’）)";
/// 短语译文末尾模型常加的语气词（give up → 放弃吧）。
const TRAILING_PARTICLES: [char; 5] = ['吧', '啊', '呀', '呢', '啦'];

fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{3134f}')
}

fn is_chinese_punctuation(c: char) -> bool {
    CHINESE_PUNCTUATION.iter().any(|&(_, full)| full == c) || matches!(c, '、' | '（' | '）')
}

/// 中文译文：标点改全角，去掉汉字之间和标点前后的多余空格，补回原文的句尾标点。
fn polish_chinese_line(original: &str, line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let has_han = chars.iter().copied().any(is_han);
    if !has_han {
        return line.to_owned();
    }
    let mut converted = String::with_capacity(line.len());
    for (index, &c) in chars.iter().enumerate() {
        let full = CHINESE_PUNCTUATION.iter().find(|&&(ascii, _)| ascii == c).map(|&(_, full)| full);
        let Some(full) = full else {
            converted.push(c);
            continue;
        };
        let previous = index.checked_sub(1).map(|i| chars[i]);
        let next = chars.get(index + 1).copied();
        // 3.5、12:30 这类数字里的标点保持原样。
        let inside_number = previous.is_some_and(|p| p.is_ascii_digit()) && next.is_some_and(|n| n.is_ascii_digit());
        let next_word_char = next.is_some_and(|n| n.is_alphanumeric());
        let after_han = previous.is_some_and(is_han);
        // 汉字后的标点，或一句话末尾的标点，改成全角；英文缩写（e.g.）里的点保持原样。
        if !inside_number && (after_han || next.is_none() || (!next_word_char && previous.is_some_and(|p| !p.is_ascii_alphanumeric()))) {
            converted.push(full);
        } else {
            converted.push(c);
        }
    }

    let kept: Vec<char> = converted.chars().collect();
    let mut spaced = String::with_capacity(converted.len());
    for (index, &c) in kept.iter().enumerate() {
        if c == ' ' {
            let previous = spaced.chars().last();
            let next = kept[index + 1..].iter().copied().find(|&n| n != ' ');
            let hugging_han = previous.is_some_and(|p| is_han(p) || is_chinese_punctuation(p))
                && next.is_some_and(|n| is_han(n) || is_chinese_punctuation(n));
            let before_punctuation = next.is_some_and(is_chinese_punctuation);
            let after_punctuation = previous.is_some_and(is_chinese_punctuation);
            if hugging_han || before_punctuation || after_punctuation {
                continue;
            }
        }
        spaced.push(c);
    }

    let ends_properly = spaced.trim_end().chars().last().is_some_and(|c| CHINESE_ENDINGS.contains(c));
    let closing = match original.trim_end().chars().last() {
        Some('?' | '？') => Some('？'),
        Some('!' | '！') => Some('！'),
        Some('.' | '。') => Some('。'),
        _ => None,
    };
    match closing {
        Some(mark) if !ends_properly => {
            // 译文以逗号、顿号等停顿标点收尾时，换成原文的句尾标点，而不是叠在后面。
            let body = spaced.trim_end().trim_end_matches(['，', '、', '；', '：']);
            format!("{body}{mark}")
        }
        _ => spaced,
    }
}

/// 英文译文：原文没有句尾标点时（单词、短语、标题），去掉模型多加的句号；有句尾标点时补回。
fn polish_english_line(original: &str, line: &str) -> String {
    let trimmed = line.trim_end();
    let original_ends = original.trim_end().chars().last();
    let had_ending = matches!(original_ends, Some('。' | '？' | '！' | '.' | '?' | '!'));
    if !had_ending {
        return trimmed.trim_end_matches('.').to_owned();
    }
    let ends_properly = trimmed.chars().last().is_some_and(|c| matches!(c, '.' | '?' | '!' | '"' | '\'' | ')'));
    let mark = match original_ends {
        Some('？' | '?') => '?',
        Some('！' | '!') => '!',
        _ => '.',
    };
    if ends_properly { trimmed.to_owned() } else { format!("{trimmed}{mark}") }
}

fn polish_translation(source: SourceLanguage, original: &str, translation: &str) -> String {
    let original_lines: Vec<&str> = original.lines().collect();
    let translated_lines: Vec<&str> = translation.lines().collect();
    let paired = original_lines.len() == translated_lines.len();
    translated_lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let original_line = if paired { original_lines[index] } else { original };
            match source {
                SourceLanguage::En => polish_chinese_line(original_line, line),
                SourceLanguage::Zh => polish_english_line(original_line, line),
                SourceLanguage::Auto => (*line).to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 没有任何文字的输入（数字、符号）或网址，不交给模型，避免胡乱翻译。
fn reject_untranslatable(text: &str) -> AppResult<()> {
    if !text.chars().any(char::is_alphabetic) {
        return Err(AppError::msg("没有可翻译的文字"));
    }
    let single_token = !text.contains(char::is_whitespace);
    if single_token && (text.contains("://") || text.starts_with("www.")) {
        return Err(AppError::msg("网址不需要翻译"));
    }
    Ok(())
}

fn resource_root(resource_dir: Option<PathBuf>) -> AppResult<PathBuf> {
    if let Some(dir) = resource_dir {
        if dir.join("translation-runtime/python.exe").is_file() {
            return Ok(dir);
        }
    }
    #[cfg(debug_assertions)]
    {
        let development = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        if development.join("translation-runtime/python.exe").is_file() {
            return Ok(development);
        }
    }
    Err(AppError::msg("离线翻译文件缺失，请重新安装应用"))
}

pub fn unload() {
    if let Ok(mut worker) = WORKER.lock() {
        *worker = None;
    }
}

pub fn translate_sync(
    resource_dir: Option<PathBuf>,
    text: &str,
    source: SourceLanguage,
) -> AppResult<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::msg("查询内容为空"));
    }
    if text.len() > 24_000 {
        return Err(AppError::msg("文字太长，请分段翻译"));
    }

    let source = source.resolve(text)?;
    reject_untranslatable(text)?;
    let directory = resource_root(resource_dir)?;
    let mut active = WORKER.lock().map_err(|_| AppError::msg("离线引擎状态异常"))?;
    if active.as_ref().map(|worker| &worker.directory) != Some(&directory) {
        *active = None;
        *active = Some(Worker::start(directory)?);
    }
    let worker = active.as_mut().expect("worker initialized");
    match worker.request(text, source) {
        Ok(response) => {
            worker.last_used = Instant::now();
            match response {
                Response::Success { translation } if !translation.trim().is_empty() => {
                    Ok(polish_translation(source, text, &translation))
                }
                Response::Success { .. } => Err(AppError::msg("离线翻译未产生结果")),
                Response::Failure { error } => Err(AppError::msg(format!("离线翻译失败：{error}"))),
            }
        }
        Err(error) => {
            *active = None;
            Err(error)
        }
    }
}

pub async fn query(resource_dir: Option<PathBuf>, text: &str, source: SourceLanguage) -> AppResult<Lookup> {
    let source = source.resolve(text)?;
    let kind = source.content_kind(text);
    // 单词优先查内置词典：命中时不启动离线模型，响应更快也更省内存。
    if kind == ContentKind::Word {
        let word = text.trim().to_lowercase().replace('’', "'");
        if let Some(hit) = crate::dictionary::lookup_with_derivation(&word) {
            return Ok(Lookup::Word {
                entry: WordEntry {
                    id: String::new(),
                    phonetic: crate::dictionary::best_phonetic(&word),
                    meaning: hit.meaning_text(),
                    part_of_speech: if hit.part_of_speech.is_empty() {
                        None
                    } else {
                        Some(hit.part_of_speech.to_owned())
                    },
                    examples: crate::examples::lookup(hit.stem.unwrap_or(word.as_str())),
                    word,
                    created_at: String::new(),
                    updated_at: String::new(),
                    edited: false,
                },
            });
        }
    }
    let input = text.to_owned();
    if source == SourceLanguage::En && kind != ContentKind::Word {
        if let Some(meaning) = crate::dictionary::lookup_phrase(text) {
            return Ok(Lookup::Phrase { text: text.to_owned(), meaning, note: String::new() });
        }
    }
    let result = tauri::async_runtime::spawn_blocking(move || translate_sync(resource_dir, &input, source))
        .await;
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(IDLE_TIMEOUT).await;
        // 模型只在连续空闲时释放。正在翻译的请求会在完成后再次安排检查。
        if let Ok(mut active) = WORKER.try_lock() {
            if active.as_ref().is_some_and(|loaded| loaded.last_used.elapsed() >= IDLE_TIMEOUT) {
                *active = None;
                log::info!("离线语言模型已释放");
            }
        }
    });
    let translation = result.map_err(|e| AppError::msg(format!("离线翻译任务失败：{e}")))??;

    Ok(match kind {
        ContentKind::Word => {
            let word = text.trim().to_lowercase().replace('’', "'");
            Lookup::Word {
                entry: WordEntry {
                    id: String::new(),
                    phonetic: crate::dictionary::best_phonetic(&word),
                    meaning: translation,
                    part_of_speech: None,
                    examples: Vec::new(),
                    word,
                    created_at: String::new(),
                    updated_at: String::new(),
                    edited: false,
                },
            }
        }
        ContentKind::Phrase => Lookup::Phrase {
            text: text.to_owned(),
            meaning: strip_trailing_particles(&translation),
            note: String::new(),
        },
        ContentKind::Sentence => Lookup::Sentence { text: text.to_owned(), translation },
    })
}

/// 短语译文去掉末尾语气词，但保留至少两个字（"好啊" 不能只剩 "好"）。
fn strip_trailing_particles(translation: &str) -> String {
    let stripped = translation.trim_end_matches(&TRAILING_PARTICLES[..]);
    if stripped.chars().count() >= 2 { stripped.to_owned() } else { translation.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polished(original: &str, translation: &str) -> String {
        polish_translation(SourceLanguage::En, original, translation)
    }

    #[test]
    fn chinese_punctuation_is_full_width() {
        assert_eq!(polished("Hello, world.", "你好,世界."), "你好，世界。");
        assert_eq!(polished("It costs 3.5 dollars.", "它的价格是3.5美元."), "它的价格是3.5美元。");
        assert_eq!(polished("Is it ready?", "准备好了吗?"), "准备好了吗？");
        assert_eq!(polished("See e.g. the notes.", "参见 e.g. 说明."), "参见 e.g. 说明。");
    }

    #[test]
    fn chinese_spacing_is_tightened() {
        assert_eq!(polished("It works offline.", "它在下线文本 。"), "它在下线文本。");
        assert_eq!(polished("It works.", "它 可以 工作。"), "它可以工作。");
        assert_eq!(polished("Use the bug tracker.", "使用 bug tracker 。"), "使用 bug tracker。");
    }

    #[test]
    fn missing_sentence_ending_is_restored() {
        assert_eq!(polished("Please close the door.", "请关上门"), "请关上门。");
        assert_eq!(polished("Are you ready?", "你准备好了吗"), "你准备好了吗？");
        assert_eq!(polished("Go now!", "现在就走"), "现在就走！");
        assert_eq!(polished("Please close the door", "请关上门"), "请关上门");
        assert_eq!(polished("Hi.", "你好。"), "你好。");
    }

    #[test]
    fn multi_line_text_is_polished_line_by_line() {
        assert_eq!(polished("One.\nTwo?", "一,\n二"), "一。\n二？");
        assert_eq!(polished("One, two.\nThree?", "一，二\n三"), "一，二。\n三？");
    }

    #[test]
    fn english_output_matches_source_endings() {
        let zh = |original, translation| polish_translation(SourceLanguage::Zh, original, translation);
        assert_eq!(zh("你好", "Hello."), "Hello");
        assert_eq!(zh("苹果", "Apple."), "Apple");
        assert_eq!(zh("今天天气很好。", "It's a nice day"), "It's a nice day.");
        assert_eq!(zh("你能来吗？", "Can you come"), "Can you come?");
        assert_eq!(zh("你能来吗？", "Can you come?"), "Can you come?");
    }

    #[test]
    fn rejects_text_without_letters_and_urls() {
        assert!(reject_untranslatable("12345").is_err());
        assert!(reject_untranslatable("!!!").is_err());
        assert!(reject_untranslatable("https://example.com/path?q=1").is_err());
        assert!(reject_untranslatable("www.example.com").is_err());
        assert!(reject_untranslatable("hello 123").is_ok());
        assert!(reject_untranslatable("请看 https://example.com").is_ok());
        assert!(reject_untranslatable("你好").is_ok());
    }

    #[test]
    fn phrase_particles_are_stripped_but_short_results_are_kept() {
        assert_eq!(strip_trailing_particles("放弃吧"), "放弃");
        assert_eq!(strip_trailing_particles("放松点"), "放松点");
        assert_eq!(strip_trailing_particles("好啊"), "好啊");
    }
}

impl Worker {
    fn start(directory: PathBuf) -> AppResult<Self> {
        let runtime = directory.join("translation-runtime");
        let mut command = Command::new(runtime.join("python.exe"));
        command
            .args(["-I", "-B", "-X", "utf8", "-u"])
            .arg(runtime.join("worker.py"))
            .arg(directory.join("models"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn()
            .map_err(|e| AppError::msg(format!("启动离线翻译失败：{e}")))?;
        let input = child.stdin.take().expect("piped stdin");
        let output = BufReader::new(child.stdout.take().expect("piped stdout"));
        log::info!("离线翻译进程已启动");
        Ok(Self { directory, child, input, output, last_used: Instant::now() })
    }

    fn request(&mut self, text: &str, source: SourceLanguage) -> AppResult<Response> {
        let rows = text.lines().map(|line| {
            line.split_sentence_bounds().map(str::trim).filter(|s| !s.is_empty()).collect()
        }).collect();
        let mut request = serde_json::to_vec(&Request { source: source.code(), rows })?;
        request.push(b'\n');
        self.input.write_all(&request)?;
        self.input.flush()?;

        let mut response = String::new();
        if self.output.read_line(&mut response)? == 0 {
            return Err(AppError::msg("离线翻译进程已退出，请重试"));
        }
        serde_json::from_str(&response).map_err(Into::into)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
