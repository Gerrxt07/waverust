use serde::{Serialize, de::DeserializeOwned};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use waverust_audio::Result;

pub fn preferences_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let path = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let path = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    Some(path?.join("WaveRust/preferences.json"))
}

pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut bytes = Vec::new();
    File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("File exceeds the project size limit".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn temporary(path: &Path) -> Result<tempfile::NamedTempFile> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(tempfile::NamedTempFile::new_in(parent)?)
}

pub fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut file = temporary(path)?;
    serde_json::to_writer_pretty(file.as_file_mut(), value)?;
    file.flush()?;
    file.persist(path)?;
    Ok(())
}
