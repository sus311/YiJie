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
                Response::Success { translation } if !translation.trim().is_empty() => Ok(translation),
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
            meaning: translation,
            note: String::new(),
        },
        ContentKind::Sentence => Lookup::Sentence { text: text.to_owned(), translation },
    })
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
