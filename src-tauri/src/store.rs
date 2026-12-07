//! JSON 文件的安全读写：临时文件 + 原子替换 + 备份 + 损坏保护。

use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{AppError, AppResult};

/// 读取 JSON；文件不存在返回 Default。解析失败时把原文件改名保留，返回提示。
pub fn read_json<T: DeserializeOwned + Default>(path: &Path) -> AppResult<(T, Option<String>)> {
    if !path.exists() {
        return Ok((T::default(), None));
    }
    let raw = fs::read_to_string(path)?;
    match serde_json::from_str::<T>(&raw) {
        Ok(v) => Ok((v, None)),
        Err(e) => {
            let ts = chrono::Local::now().format("%Y%m%d-%H%M%S-%f");
            let bad = path.with_extension(format!("corrupt-{}.json", ts));
            if let Err(err) = fs::rename(path, &bad) {
                return Err(AppError::msg(format!(
                    "词库文件已损坏且无法备份原文件（{}），为保护数据不会继续写入。",
                    err
                )));
            }
            let notice = format!(
                "文件格式损坏（{}），原文件已保留为 {}。",
                e,
                bad.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
            );
            log::warn!("{}", notice);
            Ok((T::default(), Some(notice)))
        }
    }
}

/// 只读解析，不动文件（导入外部文件时用，避免改用户源文件）
pub fn read_json_keep<T: DeserializeOwned + Default>(path: &Path) -> AppResult<(T, Option<String>)> {
    if !path.exists() {
        return Err(AppError::msg("文件不存在"));
    }
    let raw = fs::read_to_string(path)?;
    match serde_json::from_str::<T>(&raw) {
        Ok(v) => Ok((v, None)),
        Err(e) => Ok((T::default(), Some(format!("文件不是有效的 JSON：{}", e)))),
    }
}

/// 先写临时文件，再原子替换目标文件
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let content = serde_json::to_vec_pretty(value)?;
    let (tmp, mut file) = TemporaryFile::create(parent)?;
    file.write_all(&content).and_then(|()| file.sync_all())?;
    drop(file);
    fs::rename(&tmp.0, path).map_err(|e| AppError::msg(format!("保存失败：{e}")))?;
    Ok(())
}

/// 把文件复制到备份目录，按时间命名，并只保留最近 keep 个
pub fn backup_file(path: &Path, backups_dir: &Path, keep: usize) -> AppResult<()> {
    if !path.exists() {
        return Ok(());
    }
    fs::create_dir_all(backups_dir)?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S-%f");
    let stem = backup_stem(path);
    let target = backups_dir.join(format!("{}-{}.json", stem, ts));
    fs::copy(path, target)?;

    for old in backup_paths(path, backups_dir)?.into_iter().skip(keep) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

fn backup_stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "data".into())
}

pub fn backup_paths(path: &Path, backups_dir: &Path) -> AppResult<Vec<PathBuf>> {
    if !backups_dir.is_dir() {
        return Ok(Vec::new());
    }
    let prefix = format!("{}-", backup_stem(path));
    let mut backups: Vec<PathBuf> = fs::read_dir(backups_dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json")
            && path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&prefix)))
        .collect();
    backups.sort_unstable_by(|a, b| b.file_name().cmp(&a.file_name()));
    Ok(backups)
}

/// 测试目录是否可写
pub fn ensure_writable_dir(dir: &Path) -> AppResult<()> {
    fs::create_dir_all(dir)?;
    let (_probe, _) = TemporaryFile::create(dir)?;
    Ok(())
}

struct TemporaryFile(PathBuf);

impl TemporaryFile {
    fn create(dir: &Path) -> std::io::Result<(Self, fs::File)> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!(".lt-{}-{number}.tmp", std::process::id());
            let path = dir.join(name);
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((Self(path), file)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_and_corrupt_protection() {
        let dir = std::env::temp_dir().join("lt-store-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("vocab.json");
        write_json_atomic(&p, &serde_json::json!({"a": 1})).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap().replace("\r\n", "\n"), "{\n  \"a\": 1\n}");

        fs::write(&p, "{ not json").unwrap();
        let (v, notice): (serde_json::Value, Option<String>) = read_json(&p).unwrap();
        assert!(v.is_null());
        assert!(notice.unwrap().contains("损坏"));
        assert!(!p.exists(), "损坏文件应被移走");
        assert!(fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("corrupt")));

        backup_file(&dir.join("corrupt-x.json"), &dir.join("backups"), 2).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
