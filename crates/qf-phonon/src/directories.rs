//! 分 q 点目录的统一命名；旧映射仍可读取，续算前需显式规范化旧目录。
use anyhow::{ensure, Result};
use std::{fs, io::ErrorKind, path::Path};

/// 全局 q 序号至少四位；超过 9999 时不截断，与 q 点总数无关。
pub fn q_directory_name(index: usize) -> String {
    format!("q{index:04}")
}

/// 在准备、清理或计算前拒绝旧目录和目录别名，避免重复计算或覆盖旧结果。
pub fn check_q_directories(root: &Path) -> Result<()> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let digits = name.strip_prefix('q').unwrap_or(&name);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() || kind.is_symlink() {
            let canonical = digits.parse::<usize>().ok()
                .is_some_and(|i| i > 0 && name == q_directory_name(i));
            ensure!(canonical && !kind.is_symlink(),
                "input_conflict: normalize split-q directory {} to a real qNNNN directory and update recorded paths before resuming; existing data was not moved or recomputed",
                entry.path().display());
        }
    }
    Ok(())
}
