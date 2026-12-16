use crate::audio::{self, Result};
use crate::session::{Library, Session};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Serialize, Deserialize)]
struct Project {
    version: u32,
    session: Session,
}

pub fn save(path: &Path, session: &Session) -> Result<()> {
    write(
        path,
        &Project {
            version: 1,
            session: session.clone(),
        },
    )
}

pub fn open(path: &Path) -> Result<(Session, Library)> {
    let Project { version, session } = read(path)?;
    if version != 1 {
        return Err("Unsupported project version".into());
    }
    let mut files = Library::new();
    let mut remaining = audio::MAX_PROJECT_AUDIO;
    let sources = session
        .tracks
        .iter()
        .flat_map(|t| t.clips.iter().map(|clip| &clip.path))
        .chain(session.pattern.lanes.iter().map(|lane| &lane.sample));
    for path in sources {
        if files.contains_key(path) {
            continue;
        }
        let file = if let Some(built_in) = crate::beat::built_in(path) {
            built_in
        } else {
            if !path.is_absolute() {
                return Err("Project needs absolute audio paths".into());
            }
            audio::decode(path, remaining)
                .map_err(|error| format!("{}: {error}", path.display()))?
        };
        remaining = remaining.saturating_sub(file.frames.len());
        files.insert(path.clone(), Arc::new(file));
    }
    if !session.validate(&files) {
        return Err("Project contains invalid clip ranges or track settings".into());
    }
    Ok((session, files))
}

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

pub fn scan(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut folders = vec![folder.to_path_buf()];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file()
                && entry
                    .path()
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| {
                        audio::EXTENSIONS
                            .iter()
                            .any(|e| e.eq_ignore_ascii_case(ext))
                    })
            {
                files.push(entry.path());
            }
        }
    }
    files.sort_unstable();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Audio, Clip, Mix, Track};
    use crate::tempo::SAMPLE_RATE;

    #[test]
    fn reopens_project_and_exports_trimmed_mix() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("source.wav");
        let project_path = temp.path().join("remix.wave");
        let mix_path = temp.path().join("remix.wav");
        let frames = vec![[0.25, -0.5]; SAMPLE_RATE as usize];
        let length = frames.len();
        let library = Library::from([(source.clone(), Arc::new(Audio::new(frames)))]);
        let mut track = Track::new("Kick".into(), 0);
        track.clips.push(Clip {
            path: source.clone(),
            start: 0,
            offset: 0,
            length,
        });
        let mut session = Session {
            tracks: vec![track],
            ..Session::default()
        };
        audio::export(&source, &Mix::new(&session, &library))?;
        let clip = &mut session.tracks[0].clips[0];
        clip.offset = 100;
        clip.start = 500;
        clip.length = 1000;
        session.tracks[0].gain = 0.5;
        save(&project_path, &session)?;
        let (reopened, library) = open(&project_path)?;
        audio::export(&mix_path, &Mix::new(&reopened, &library))?;
        let exported = audio::decode(&mix_path, crate::session::MAX_FRAMES)?;
        assert_eq!(exported.frames.len(), 1500);
        assert!(
            exported.frames[..500]
                .iter()
                .all(|frame| *frame == [0.0; 2])
        );
        assert!((exported.frames[500][0] - 0.125).abs() < 0.001);
        assert!((exported.frames[1499][1] + 0.25).abs() < 0.001);
        Ok(())
    }
}
