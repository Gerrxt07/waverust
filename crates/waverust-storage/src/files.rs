use serde::{Serialize, de::DeserializeOwned};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use waverust_audio::Result;

const MAX_JSON_BYTES: u64 = 8 * 1024 * 1024;

pub fn preferences_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let path = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let path = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    Some(path?.join("WaveRust/preferences.json"))
}

pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_JSON_BYTES {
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
    if file.as_file().metadata()?.len() > MAX_JSON_BYTES {
        return Err("File exceeds the project size limit".into());
    }
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
