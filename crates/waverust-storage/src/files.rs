use serde::{Serialize, de::DeserializeOwned};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use waverust_audio::Result;

const MAX_JSON_BYTES: u64 = 8 * 1024 * 1024;

/// Resolve user data independently of the current working directory.
/// A marker beside the executable explicitly opts into portable storage.
pub fn preferences_path() -> Option<PathBuf> {
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        && let Some(path) = portable_preferences(&directory)
    {
        return Some(path);
    }
    #[cfg(target_os = "windows")]
    let path = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let path = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    Some(path?.join("WaveRust/preferences.json"))
}

fn portable_preferences(directory: &Path) -> Option<PathBuf> {
    directory
        .join("portable.txt")
        .is_file()
        .then(|| directory.join("WaveRust/preferences.json"))
}

/// Find an installed tool without searching the app's working directory.
pub fn find_executable(name: &str) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let defaults = if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin", "/usr/local/bin"][..]
    } else {
        &[]
    };
    std::env::split_paths(&path)
        .chain(defaults.iter().map(PathBuf::from))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(&name))
        .find(|path| path.is_file())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_storage_requires_a_marker_file() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(portable_preferences(directory.path()), None);
        std::fs::create_dir(directory.path().join("portable.txt")).unwrap();
        assert_eq!(portable_preferences(directory.path()), None);
        std::fs::remove_dir(directory.path().join("portable.txt")).unwrap();
        File::create(directory.path().join("portable.txt")).unwrap();
        assert_eq!(
            portable_preferences(directory.path()),
            Some(directory.path().join("WaveRust/preferences.json"))
        );
    }
}
