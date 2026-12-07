//! 快捷键字符串（如 "Ctrl+Alt+D"）与 tauri 快捷键对象之间的转换。

use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

use crate::config::Shortcuts;
use crate::error::{AppError, AppResult};

/// 支持的按键名到 Code 的映射（覆盖常见需求）
fn parse_key(name: &str) -> Option<Code> {
    let n = name.to_ascii_lowercase();
    let code = match n.as_str() {
        "space" => Code::Space,
        "enter" | "return" => Code::Enter,
        "tab" => Code::Tab,
        "backspace" => Code::Backspace,
        "up" => Code::ArrowUp,
        "down" => Code::ArrowDown,
        "left" => Code::ArrowLeft,
        "right" => Code::ArrowRight,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" => Code::PageUp,
        "pagedown" => Code::PageDown,
        "insert" => Code::Insert,
        "delete" | "del" => Code::Delete,
        "," => Code::Comma,
        "." => Code::Period,
        "/" => Code::Slash,
        ";" => Code::Semicolon,
        "'" => Code::Quote,
        "[" => Code::BracketLeft,
        "]" => Code::BracketRight,
        "\\" => Code::Backslash,
        "-" => Code::Minus,
        "=" => Code::Equal,
        "`" => Code::Backquote,
        _ => {
            if n.len() == 1 {
                let c = n.chars().next().unwrap();
                if c.is_ascii_digit() {
                    return Some(match c {
                        '0' => Code::Digit0, '1' => Code::Digit1, '2' => Code::Digit2, '3' => Code::Digit3,
                        '4' => Code::Digit4, '5' => Code::Digit5, '6' => Code::Digit6, '7' => Code::Digit7,
                        '8' => Code::Digit8, _ => Code::Digit9,
                    });
                }
                if c.is_ascii_alphabetic() {
                    return Some(match c {
                        'a' => Code::KeyA, 'b' => Code::KeyB, 'c' => Code::KeyC, 'd' => Code::KeyD, 'e' => Code::KeyE,
                        'f' => Code::KeyF, 'g' => Code::KeyG, 'h' => Code::KeyH, 'i' => Code::KeyI, 'j' => Code::KeyJ,
                        'k' => Code::KeyK, 'l' => Code::KeyL, 'm' => Code::KeyM, 'n' => Code::KeyN, 'o' => Code::KeyO,
                        'p' => Code::KeyP, 'q' => Code::KeyQ, 'r' => Code::KeyR, 's' => Code::KeyS, 't' => Code::KeyT,
                        'u' => Code::KeyU, 'v' => Code::KeyV, 'w' => Code::KeyW, 'x' => Code::KeyX, 'y' => Code::KeyY,
                        _ => Code::KeyZ,
                    });
                }
            }
            if let Some(num) = n.strip_prefix('f') {
                if let Ok(k) = num.parse::<u8>() {
                    if (1..=12).contains(&k) {
                        return Some(match k {
                            1 => Code::F1, 2 => Code::F2, 3 => Code::F3, 4 => Code::F4, 5 => Code::F5, 6 => Code::F6,
                            7 => Code::F7, 8 => Code::F8, 9 => Code::F9, 10 => Code::F10, 11 => Code::F11, _ => Code::F12,
                        });
                    }
                }
            }
            return None;
        }
    };
    Some(code)
}

/// 解析快捷键文本；必须至少有一个修饰键和一个普通键
pub fn parse_shortcut(s: &str) -> AppResult<Shortcut> {
    let mut mods = Modifiers::empty();
    let mut key: Option<Code> = None;
    for raw in s.split('+') {
        let part = raw.trim();
        if part.is_empty() {
            return Err(AppError::msg(format!("快捷键「{}」格式不正确", s)));
        }
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" | "option" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "win" | "super" | "meta" | "cmd" => mods |= Modifiers::SUPER,
            _ => {
                if key.is_some() {
                    return Err(AppError::msg(format!("快捷键「{}」只能有一个普通键", s)));
                }
                key = Some(parse_key(part).ok_or_else(|| AppError::msg(format!("无法识别的按键「{}」", part)))?);
            }
        }
    }
    let key = key.ok_or_else(|| AppError::msg(format!("快捷键「{}」缺少普通键", s)))?;
    if mods.is_empty() {
        return Err(AppError::msg(format!("快捷键「{}」需要至少一个修饰键（Ctrl/Alt/Shift/Win）", s)));
    }
    Ok(Shortcut::new(Some(mods), key))
}

pub fn configured(cfg: &Shortcuts) -> [(&'static str, &str); 3] {
    [("划词翻译", &cfg.translate), ("截图翻译", &cfg.screenshot), ("主窗口", &cfg.main_window)]
}

pub fn parse_config(cfg: &Shortcuts) -> AppResult<Vec<(&'static str, Shortcut)>> {
    let mut shortcuts = Vec::new();
    for (name, text) in configured(cfg) {
        let shortcut = parse_shortcut(text)?;
        if let Some((previous, _)) = shortcuts.iter().find(|(_, existing)| *existing == shortcut) {
            return Err(AppError::msg(format!("「{previous}」和「{name}」不能使用同一个快捷键")));
        }
        shortcuts.push((name, shortcut));
    }
    Ok(shortcuts)
}

#[derive(serde::Serialize, Clone)]
pub struct ShortcutCheck {
    pub ok: bool,
    pub message: String,
}

pub fn validate(s: &str) -> ShortcutCheck {
    match parse_shortcut(s) {
        Ok(_) => ShortcutCheck { ok: true, message: String::new() },
        Err(e) => ShortcutCheck { ok: false, message: e.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_equivalent_shortcuts_for_different_actions() {
        let cfg = Shortcuts { screenshot: "Alt+Control+d".into(), ..Shortcuts::default() };
        assert!(parse_config(&cfg).is_err());
        assert_eq!(parse_config(&Shortcuts::default()).unwrap().len(), 3);
    }

    #[test]
    fn parses_common_shortcuts() {
        assert!(parse_shortcut("Ctrl+Alt+D").is_ok());
        assert!(parse_shortcut("alt + q").is_ok());
        assert!(parse_shortcut("Ctrl+Shift+F9").is_ok());
        assert!(parse_shortcut("D").is_err(), "必须带修饰键");
        assert!(parse_shortcut("Ctrl+D+D").is_err());
        assert!(parse_shortcut("Ctrl+D+Ctrl").is_ok());
    }
}
