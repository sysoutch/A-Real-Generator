//! Small helpers for files.

use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes JSON beside the target first, so a crash never leaves half a file.
pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let fresh = path.with_extension("json.new");
    std::fs::write(&fresh, serde_json::to_vec_pretty(value)?)
        .and_then(|_| std::fs::rename(&fresh, path))
        .with_context(|| format!("cannot write {}", path.display()))
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Fails with the missing amount when the drive has less than `needed` bytes free.
pub fn ensure_space(folder: &Path, needed: u64) -> Result<()> {
    let free = fs4::available_space(folder).with_context(|| format!("cannot read the drive of {}", folder.display()))?;
    ensure!(
        free >= needed,
        "Not enough disk space: {} more is needed on the drive of {}",
        size_text(needed - free),
        folder.display()
    );
    Ok(())
}

pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..100_000_000 => format!("{} MB", bytes.div_ceil(1_000_000)),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

/// Unpacks a zip file. Also restores which files are programs, which Linux needs.
pub fn unzip(archive: &Path, folder: &Path) -> Result<()> {
    let name = || format!("cannot unpack {}", archive.display());
    zip::ZipArchive::new(std::fs::File::open(archive).with_context(name)?).and_then(|mut z| z.extract(folder)).with_context(name)
}
