//! 暴露给前端的 Tauri 命令。

use std::path::Path;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::cache::Cache;
use crate::config::{self, Config};
use crate::error::{AppError, AppResult};
use crate::hotkeys;
use crate::model::{ContentKind, Lookup, QueryResponse, WordEntry};
use crate::offline_mt::{self, SourceLanguage};
use crate::state::{AppState, PendingPopup};
use crate::vocabulary::{entry_from_lookup, differs};

#[derive(serde::Serialize)]
pub struct InitInfo {
    pub config: Config,
    pub vocab_count: usize,
    pub vocab_path: String,
    pub cache_count: usize,
    pub notice: Option<String>,
    pub log_path: String,
    pub autostart_supported: bool,
    /// 启动后需要直接打开的页面（托盘「设置」触发）
    pub pending_page: Option<String>,
}

#[derive(serde::Serialize)]
pub struct AddResult {
    /// "added" | "exists"
    pub status: &'static str,
    pub entry: WordEntry,
}

#[derive(serde::Serialize)]
pub struct ImportResult {
    pub imported: usize,
    pub skipped: usize,
}

#[derive(serde::Serialize)]
pub struct ScreenshotInfo {
    pub png_base64: String,
    pub width: u32,
    pub height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
}

fn config_of(state: &AppState) -> Config {
    state.config.lock().map(|c| c.clone()).unwrap_or_default()
}

// ---------- 初始化与配置 ----------

#[tauri::command]
pub fn get_init_info(app: AppHandle, state: State<'_, AppState>) -> AppResult<InitInfo> {
    let cfg = config_of(&state);
    let cache_count = state.cache.lock().map(|c| c.as_ref().map(|c| c.len()).unwrap_or(0)).unwrap_or(0);
    let vocab_path = state.vocab.lock().map(|v| v.path_str()).unwrap_or_default();
    let vocab_count = state.vocab.lock().map(|v| v.len()).unwrap_or(0);
    let notice = state.startup_notice.lock().ok().and_then(|mut n| n.take());
    let pending_page = state.pending_page.lock().ok().and_then(|mut p| p.take());
    Ok(InitInfo {
        config: cfg.clone(),
        vocab_count,
        vocab_path,
        cache_count,
        notice,
        log_path: crate::config::log_dir(&app).to_string_lossy().to_string(),
        autostart_supported: true,
        pending_page,
    })
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Config {
    config_of(&state)
}

/// 保存配置：同步快捷键、开机启动
#[tauri::command]
pub async fn save_config(app: AppHandle, state: State<'_, AppState>, mut config: Config) -> AppResult<Config> {
    let _write = state.settings_write.lock().await;
    let old = config_of(&state);
    // 词库路径只能通过单独的迁移命令修改。
    config.vocabulary_path.clone_from(&old.vocabulary_path);
    config.window_scale_pct = config.window_scale_pct.clamp(85, 400);

    let autostart = app.autolaunch();
    let set_autostart = |enabled| {
        (if enabled { autostart.enable() } else { autostart.disable() })
            .map_err(|e| AppError::msg(format!("设置开机启动失败: {e}")))
    };
    crate::replace_shortcuts(&app, &old.shortcuts, &config.shortcuts, || {
        let mut saved = state.config.lock().map_err(|_| AppError::msg("配置被占用"))?;
        let autostart_changed = old.behavior.autostart != config.behavior.autostart;
        if autostart_changed { set_autostart(config.behavior.autostart)?; }
        if let Err(e) = config::save(&app, &config) {
            if autostart_changed {
                if let Err(rollback) = set_autostart(old.behavior.autostart) {
                    log::warn!("还原开机启动设置失败: {}", rollback);
                }
            }
            return Err(e);
        }
        *saved = config.clone();
        Ok(())
    })?;
    // 托盘菜单文字要在主线程更新，异步派发，保存不必等它。
    let tray_app = app.clone();
    let tray_shortcuts = config.shortcuts.clone();
    let _ = app.run_on_main_thread(move || crate::refresh_tray_shortcuts(&tray_app, &tray_shortcuts));
    if config.window_scale_pct != old.window_scale_pct {
        crate::apply_main_window_scale(&app, config.window_scale_pct);
    }
    Ok(config)
}

#[tauri::command]
pub fn validate_shortcut(value: String) -> hotkeys::ShortcutCheck {
    hotkeys::validate(&value)
}

/// 录制快捷键期间暂停全部全局快捷键：否则已注册的组合键会被系统截走，设置页收不到按键。
#[tauri::command]
pub async fn suspend_shortcuts(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let _write = state.settings_write.lock().await;
    app.global_shortcut()
        .unregister_all()
        .map_err(|e| AppError::msg(format!("暂停快捷键失败: {e}")))
}

/// 录制结束后恢复当前配置里的快捷键（已注册的跳过，失败只记日志）。
#[tauri::command]
pub async fn resume_shortcuts(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let _write = state.settings_write.lock().await;
    let shortcuts = config_of(&state).shortcuts;
    for (name, text) in hotkeys::configured(&shortcuts) {
        let Ok(shortcut) = hotkeys::parse_shortcut(text) else { continue };
        if app.global_shortcut().is_registered(shortcut) {
            continue;
        }
        if let Err(e) = app.global_shortcut().register(shortcut) {
            log::warn!("恢复快捷键「{}」({}) 失败: {}", name, text, e);
        }
    }
    Ok(())
}

/// 试注册一次，判断组合键是否已被其他软件占用。
#[tauri::command]
pub async fn probe_shortcut(app: AppHandle, state: State<'_, AppState>, value: String) -> AppResult<hotkeys::ShortcutCheck> {
    let _write = state.settings_write.lock().await;
    let shortcut = match hotkeys::parse_shortcut(&value) {
        Ok(shortcut) => shortcut,
        Err(e) => return Ok(hotkeys::ShortcutCheck { ok: false, message: e.to_string() }),
    };
    // 本程序正在使用的组合键（录制未暂停时）直接视为可用
    if app.global_shortcut().is_registered(shortcut) {
        return Ok(hotkeys::ShortcutCheck { ok: true, message: String::new() });
    }
    Ok(match app.global_shortcut().register(shortcut) {
        Ok(()) => {
            if let Err(e) = app.global_shortcut().unregister(shortcut) {
                log::warn!("检测后注销快捷键 {} 失败: {}", value, e);
            }
            hotkeys::ShortcutCheck { ok: true, message: String::new() }
        }
        Err(_) => hotkeys::ShortcutCheck { ok: false, message: "已被其他软件占用".into() },
    })
}

// ---------- 查询 ----------

/// 本地翻译、缓存及词库状态。
pub async fn run_query(state: &AppState, resource_dir: Option<std::path::PathBuf>, text: &str, force: bool) -> AppResult<QueryResponse> {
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

fn offline_cache_key(source: SourceLanguage, kind: ContentKind, text: &str) -> String {
    // v2：单词改为词典优先，旧缓存的模型释义不再命中。
    format!("argos-v2:{}:{}", source.code(), Cache::key_for(kind, text))
}

/// 浮窗挂载后取走待处理请求
#[tauri::command]
pub fn take_pending_popup(state: State<'_, AppState>) -> Option<PendingPopup> {
    state.pending_popup.lock().ok().and_then(|mut p| p.take())
}

// ---------- 词库 ----------

#[tauri::command]
pub fn vocabulary_list(state: State<'_, AppState>) -> AppResult<Vec<WordEntry>> {
    let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let mut words = v.all();
    // 展示时实时刷新音标：词典或规范化规则更新后，已收藏词条自动用上新音标，无需人工改
    for w in &mut words {
        refresh_entry_for_display(w);
    }
    Ok(words)
}

/// 展示前整理词条：音标按词典最新规则刷新（词典里没有的词保留原音标），并去掉旧数据里残留的 \r。
fn refresh_entry_for_display(entry: &mut WordEntry) {
    let phonetic = crate::dictionary::best_phonetic(&entry.word);
    if !phonetic.is_empty() {
        entry.phonetic = phonetic;
    }
    entry.meaning = entry.meaning.replace('\r', "");
    for example in &mut entry.examples {
        example.english = example.english.replace('\r', "");
        example.chinese = example.chinese.replace('\r', "");
    }
}

#[tauri::command]
pub fn vocabulary_get(state: State<'_, AppState>, id: String) -> AppResult<WordEntry> {
    let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let mut entry = v.get(&id).cloned().ok_or_else(|| AppError::msg("词条不存在"))?;
    refresh_entry_for_display(&mut entry);
    Ok(entry)
}

/// 收藏翻译结果中的单词
#[tauri::command]
pub fn vocabulary_add_from_lookup(state: State<'_, AppState>, lookup: Lookup) -> AppResult<AddResult> {
    let entry = entry_from_lookup(&lookup).ok_or_else(|| AppError::msg("只有单词可以收藏"))?;
    add_entry(state, entry)
}

/// 手动新增词条
#[tauri::command]
pub fn vocabulary_add(state: State<'_, AppState>, entry: WordEntry) -> AppResult<AddResult> {
    add_entry(state, entry)
}

fn add_entry(state: State<'_, AppState>, mut entry: WordEntry) -> AppResult<AddResult> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    entry.word = entry.word.trim().to_string();
    if entry.word.is_empty() {
        return Err(AppError::msg("单词不能为空"));
    }
    let (entry, existed) = v.add(entry)?;
    Ok(AddResult { status: if existed { "exists" } else { "added" }, entry })
}

#[tauri::command]
pub fn vocabulary_update(state: State<'_, AppState>, id: String, patch: WordEntry) -> AppResult<WordEntry> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    v.update(&id, patch)
}

#[tauri::command]
pub fn vocabulary_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    v.remove(&id)
}

/// 用最新 AI 结果更新词条（用户在界面上确认后调用）
#[tauri::command]
pub async fn vocabulary_retranslate(app: AppHandle, state: State<'_, AppState>, id: String, force: Option<bool>) -> AppResult<WordEntry> {
    let original = {
        let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
        v.get(&id).cloned().ok_or_else(|| AppError::msg("词条不存在"))?
    };
    let word = &original.word;
    let cfg = config_of(&state);
    let resource_dir = app.path().resource_dir().ok();
    let lookup = offline_mt::query(resource_dir, word, SourceLanguage::En).await?;
    if cfg.cache.enabled {
        let key = offline_cache_key(SourceLanguage::En, ContentKind::Word, word);
        let _ = state.cache.lock().ok().and_then(|mut c| c.as_mut().map(|c| c.put(&key, lookup.clone())));
    }
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    if v.get(&id) != Some(&original) {
        return Err(AppError::msg("查询期间词条已变化，请核对后重试"));
    }
    v.apply_translation(&id, &lookup, force.unwrap_or(false))
}

#[tauri::command]
pub fn vocabulary_import(state: State<'_, AppState>, path: String) -> AppResult<ImportResult> {
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let (imported, skipped) = v.import(Path::new(&path))?;
    Ok(ImportResult { imported, skipped })
}

#[tauri::command]
pub fn vocabulary_export(state: State<'_, AppState>, path: String) -> AppResult<()> {
    let v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    v.export(Path::new(&path))
}

/// 修改词库文件位置
#[tauri::command]
pub async fn vocabulary_set_location(app: AppHandle, state: State<'_, AppState>, path: String) -> AppResult<String> {
    let _write = state.settings_write.lock().await;
    let target = config::validate_vocabulary_target(&path)?;
    let mut v = state.vocab.lock().map_err(|_| AppError::msg("词库被占用"))?;
    let mut saved = state.config.lock().map_err(|_| AppError::msg("配置被占用"))?;
    let backups = config::vocabulary_backups_dir(&app, &target);
    let relocated = v.prepare_relocation(&target, &backups)?;
    let mut candidate = saved.clone();
    let target = target.to_string_lossy().into_owned();
    candidate.vocabulary_path = Some(target.clone());
    config::save(&app, &candidate)?;
    *saved = candidate;
    *v = relocated;
    Ok(target)
}

#[tauri::command]
pub fn open_path(path: String) -> AppResult<()> {
    let p = Path::new(&path);
    let target = if p.is_dir() { p } else { p.parent().filter(|p| p.is_dir()).ok_or_else(|| AppError::msg("目录不存在"))? };
    std::process::Command::new("explorer").arg(target).spawn().map_err(|e| AppError::msg(format!("打开目录失败: {}", e)))?;
    Ok(())
}

#[tauri::command]
pub fn clear_cache(state: State<'_, AppState>) -> AppResult<usize> {
    let mut c = state.cache.lock().map_err(|_| AppError::msg("缓存被占用"))?;
    let n = c.as_ref().map(|c| c.len()).unwrap_or(0);
    if let Some(c) = c.as_mut() {
        c.clear()?;
    }
    Ok(n)
}

// ---------- 截图与 OCR ----------

/// 截图窗口挂载后取走整屏截图
#[tauri::command]
pub async fn take_screenshot(state: State<'_, AppState>) -> AppResult<ScreenshotInfo> {
    let sc = state.screenshot.lock().ok().and_then(|slot| slot.clone())
        .ok_or_else(|| AppError::msg("截图已失效，请重新截图"))?;
    tauri::async_runtime::spawn_blocking(move || {
        Ok(ScreenshotInfo {
            png_base64: sc.to_png_base64()?,
            width: sc.width,
            height: sc.height,
            origin_x: sc.origin_x,
            origin_y: sc.origin_y,
        })
    }).await.map_err(|e| AppError::msg(format!("截图编码失败: {e}")))?
}

/// 裁剪截图。OCR 在截图窗口的本地 Worker 中运行。
#[tauri::command]
pub async fn crop_screenshot(state: State<'_, AppState>, x: i32, y: i32, w: i32, h: i32) -> AppResult<String> {
    if w < 4 || h < 4 {
        return Err(AppError::msg("框选区域太小"));
    }
    let sc = state.screenshot.lock().ok().and_then(|g| g.clone())
        .ok_or_else(|| AppError::msg("截图已失效，请重新截图"))?;
    tauri::async_runtime::spawn_blocking(move || {
        use base64::Engine;
        let bytes = sc.crop_png(x, y, w, h)?;
        Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
    }).await.map_err(|e| AppError::msg(format!("截图裁剪失败: {e}")))?
}

/// 截图窗口关闭时释放截图内存
#[tauri::command]
pub fn release_screenshot(state: State<'_, AppState>) {
    if let Ok(mut g) = state.screenshot.lock() {
        *g = None;
    }
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    crate::show_main(&app);
}

/// 钉住当前浮窗：在原位置按原大小克隆成独立置顶窗口（label 唯一），可最小化可关闭，超出上限时最早的自动关闭。
/// 翻译内容通过 pending_popup 传给新窗口。原浮窗保留到新窗口渲染完成（popup_pinned_ready），避免中间出现空白闪烁。
/// 必须是 async：Windows 上同步 command 里创建 WebView 窗口会死锁（Tauri 官方文档说明）。
#[tauri::command]
pub async fn pin_popup(app: AppHandle, window: tauri::WebviewWindow, text: String, title: String) -> AppResult<()> {
    // 生成唯一 label
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let label = format!("popup-pinned-{ts}");

    let pos = window.outer_position().unwrap_or_default();
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window.inner_size().map(|s| (s.width as f64 / scale, s.height as f64 / scale)).unwrap_or((480.0, 320.0));
    if let Ok(mut pending) = app.state::<AppState>().pending_popup.lock() {
        *pending = Some(crate::state::PendingPopup { text: Some(text), error: None, cursor_x: pos.x, cursor_y: pos.y });
    }
    // 新独立窗口：置顶、可最小化、进任务栏分组
    tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::App("index.html".into()))
        .title(&title)
        .inner_size(size.0, size.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(false)
        .focused(false)
        .visible(false)
        .build()
        .and_then(|w| {
            w.set_position(tauri::PhysicalPosition::new(pos.x, pos.y))?;
            w.show()
        })
        .map_err(|e| AppError::msg(e.to_string()))?;

    crate::register_pinned_popup(&app, label);
    Ok(())
}

/// 钉住的新窗口渲染完成后调用：把它拉到前台，并关闭被它替换的原浮窗。
#[tauri::command]
pub fn popup_pinned_ready(app: AppHandle, window: tauri::WebviewWindow) {
    let _ = window.set_focus();
    if let Some(original) = app.get_webview_window("popup") {
        let _ = original.close();
    }
}

/// 学习小窗：置顶的小窗口，放在屏幕旁边背单词。已存在时只拉到前台。
#[tauri::command]
pub async fn open_learn_mini(app: AppHandle) -> AppResult<()> {
    if let Some(existing) = app.get_webview_window("learn-mini") {
        existing.show().map_err(|e| AppError::msg(e.to_string()))?;
        existing.set_focus().map_err(|e| AppError::msg(e.to_string()))?;
        return Ok(());
    }
    let (width, height) = (340.0, 168.0);
    let window = tauri::WebviewWindowBuilder::new(&app, "learn-mini", tauri::WebviewUrl::App("index.html".into()))
        .title("译界学习")
        .inner_size(width, height)
        .min_inner_size(240.0, 120.0)
        .decorations(false)
        .always_on_top(true)
        .resizable(true)
        .skip_taskbar(false)
        .visible(false)
        .build()
        .map_err(|e| AppError::msg(e.to_string()))?;
    // 默认放在主屏工作区右下角
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let area = monitor.work_area();
        let factor = monitor.scale_factor();
        let x = area.position.x + area.size.width as i32 - ((width + 24.0) * factor) as i32;
        let y = area.position.y + area.size.height as i32 - ((height + 24.0) * factor) as i32;
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
    window.show().map_err(|e| AppError::msg(e.to_string()))?;
    window.set_focus().map_err(|e| AppError::msg(e.to_string()))
}

/// 从主窗口发起查询后，用浮窗展示（复用划词浮窗）
#[tauri::command]
pub async fn open_popup_with_text(app: AppHandle, state: State<'_, AppState>, text: String) -> AppResult<()> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::msg("内容为空"));
    }
    let (cx, cy) = tauri::async_runtime::spawn_blocking(|| {
        uiautomation::inputs::Mouse::get_cursor_pos().map(|p| (p.get_x(), p.get_y())).unwrap_or((200, 200))
    })
    .await
    .unwrap_or((200, 200));
    {
        let mut p = state.pending_popup.lock().map_err(|_| AppError::msg("状态被占用"))?;
        *p = Some(PendingPopup { text: Some(text), error: None, cursor_x: cx, cursor_y: cy });
    }
    crate::show_popup(&app, cx, cy).map_err(|e| AppError::msg(e.to_string()))
}
