use crate::{codec, files};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{collections::HashMap, sync::Arc};
use waverust_audio::Result;
use waverust_core::{Library, Session, built_in};

#[derive(Serialize, Deserialize)]
struct Project {
    version: u32,
    session: Session,
    #[serde(default)]
    master_db: Option<f32>,
}

const VERSION: u32 = 2;

fn source_paths(session: &mut Session) -> impl Iterator<Item = &mut PathBuf> {
    session
        .tracks
        .iter_mut()
        .flat_map(|track| &mut track.clips)
        .flat_map(|clip| {
            std::iter::once(&mut clip.path)
                .chain(clip.stretch.iter_mut().map(|source| &mut source.path))
        })
        .chain(
            session
                .pattern
                .lanes
                .iter_mut()
                .map(|lane| &mut lane.sample),
        )
}

fn project_folder(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn virtual_source(path: &Path) -> bool {
    path == Path::new(waverust_core::model::GENERATED_SILENCE)
        || matches!(
            path.to_str(),
            Some(
                "@waverust/Kick"
                    | "@waverust/Snare"
                    | "@waverust/Hat"
                    | "@waverust\\Kick"
                    | "@waverust\\Snare"
                    | "@waverust\\Hat"
            )
        )
}

pub fn save(path: &Path, session: &Session) -> Result<()> {
    write_project(path, session, None, false)
}

pub fn save_with_options(
    path: &Path,
    session: &Session,
    master_db: f32,
    backup: bool,
) -> Result<()> {
    write_project(path, session, Some(master_db), backup)
}

fn write_project(
    path: &Path,
    session: &Session,
    master_db: Option<f32>,
    backup: bool,
) -> Result<()> {
    if master_db.is_some_and(|db| !(-60.0..=0.0).contains(&db)) {
        return Err("Invalid project master volume".into());
    }
    let directory = project_folder(path).canonicalize()?;
    let mut session = session.clone();
    for source in source_paths(&mut session) {
        if let Ok(relative) = source.strip_prefix(&directory) {
            *source = relative.to_owned();
        }
    }
    if backup && path.is_file() {
        let mut backup_name = path.as_os_str().to_os_string();
        backup_name.push(".bak");
        let backup_path = PathBuf::from(backup_name);
        let mut temporary = files::temporary(&backup_path)?;
        std::io::copy(&mut std::fs::File::open(path)?, temporary.as_file_mut())?;
        temporary.as_file().sync_all()?;
        temporary.persist(backup_path)?;
    }
    files::write(
        path,
        &Project {
            version: VERSION,
            session,
            master_db,
        },
    )
}

pub fn save_portable(path: &Path, session: &Session) -> Result<()> {
    save_portable_with_master(path, session, None)
}

pub fn save_portable_with_master(
    path: &Path,
    session: &Session,
    master_db: Option<f32>,
) -> Result<()> {
    let directory = project_folder(path).canonicalize()?;
    let audio_dir = tempfile::Builder::new()
        .prefix("WaveRust-audio-")
        .tempdir_in(&directory)?;
    let mut copies = HashMap::<PathBuf, PathBuf>::new();
    let mut session = session.clone();
    for source in source_paths(&mut session) {
        if virtual_source(source) {
            continue;
        }
        if let Some(copy) = copies.get(source) {
            *source = copy.clone();
            continue;
        }
        let name = source.file_name().ok_or("Source audio has no filename")?;
        let mut filename = std::ffi::OsString::from(format!("{}-", copies.len() + 1));
        filename.push(name);
        let copy = audio_dir.path().join(filename);
        std::fs::copy(&*source, &copy)
            .map_err(|error| format!("Could not copy {}: {error}", source.display()))?;
        copies.insert(source.clone(), copy.clone());
        *source = copy;
    }
    write_project(path, &session, master_db, false)?;
    let _ = audio_dir.keep();
    Ok(())
}

pub fn open(path: &Path) -> Result<(Session, Library)> {
    open_project(path, None).map(|(session, library, _)| (session, library))
}

/// Resolve missing sources against an explicitly selected folder, by exact filename.
pub fn open_relinked(path: &Path, replacement_folder: Option<&Path>) -> Result<(Session, Library)> {
    open_project(path, replacement_folder).map(|(session, library, _)| (session, library))
}

pub fn open_project(
    path: &Path,
    replacement_folder: Option<&Path>,
) -> Result<(Session, Library, Option<f32>)> {
    let Project {
        version,
        mut session,
        master_db,
    } = files::read(path)?;
    if master_db.is_some_and(|db| !(-60.0..=0.0).contains(&db)) {
        return Err("Invalid project master volume".into());
    }
    match version {
        1 => { /* Legacy source paths are absolute; serde supplies newer clip fields. */ }
        VERSION => {
            let directory = project_folder(path).canonicalize()?;
            for source in source_paths(&mut session) {
                if source.is_relative() && !virtual_source(source) {
                    if !source
                        .components()
                        .all(|part| matches!(part, std::path::Component::Normal(_)))
                    {
                        return Err("Invalid project-relative audio path".into());
                    }
                    *source = directory.join(&*source);
                }
            }
        }
        _ => return Err("Unsupported project version".into()),
    }
    if !session.validate_layout() {
        return Err("Project contains invalid clip ranges or track settings".into());
    }
    if let Some(folder) = replacement_folder {
        let folder = folder.canonicalize()?;
        let mut replacements = HashMap::new();
        for source in source_paths(&mut session) {
            if virtual_source(source) || source.is_file() {
                continue;
            }
            let name = source.file_name().ok_or("Missing source has no filename")?;
            let candidate = folder.join(name);
            if !candidate.is_file() {
                continue;
            }
            if replacements
                .insert(candidate.clone(), source.clone())
                .is_some_and(|prior| prior != *source)
            {
                return Err(format!("Ambiguous replacement audio: {}", candidate.display()).into());
            }
            *source = candidate;
        }
    }
    session.ensure_ids();
    let mut files = Library::new();
    let mut remaining = codec::MAX_PROJECT_AUDIO;
    let sources: Vec<_> = session
        .tracks
        .iter()
        .flat_map(|t| {
            t.clips
                .iter()
                .filter(|clip| {
                    !(clip.effects.silent
                        && clip.path == Path::new(waverust_core::model::GENERATED_SILENCE))
                })
                .flat_map(|clip| {
                    std::iter::once(&clip.path)
                        .chain(clip.stretch.iter().map(|source| &source.path))
                })
        })
        .chain(session.pattern.lanes.iter().map(|lane| &lane.sample))
        .collect();
    for &source in &sources {
        if !virtual_source(source) && !source.is_file() {
            return Err(format!("Missing audio source: {}", source.display()).into());
        }
    }
    for path in sources {
        if files.contains_key(path) {
            continue;
        }
        let file = if let Some(built_in) = built_in(path) {
            built_in
        } else {
            if !path.is_absolute() {
                return Err("Project needs absolute audio paths".into());
            }
            codec::decode(path, remaining)
                .map_err(|error| format!("{}: {error}", path.display()))?
        };
        remaining = remaining.saturating_sub(file.len());
        files.insert(path.clone(), Arc::new(file));
    }
    if !session.validate(&files) {
        return Err("Project contains invalid clip ranges or track settings".into());
    }
    Ok((session, files, master_db))
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_audio::Mix;
    use waverust_core::{Audio, Clip, MAX_FRAMES, SAMPLE_RATE, Track};

    #[test]
    fn backup_keeps_previous_saved_project_and_master_settings() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let project = directory.path().join("mix.wave");
        let mut session = Session::default();
        session.bpm = 112.0;
        save_with_options(&project, &session, -14.0, true)?;
        session.bpm = 118.0;
        save_with_options(&project, &session, -7.0, true)?;
        let (current, _, current_db) = open_project(&project, None)?;
        let (backup, _, backup_db) = open_project(&directory.path().join("mix.wave.bak"), None)?;
        assert_eq!((current.bpm, current_db), (118.0, Some(-7.0)));
        assert_eq!((backup.bpm, backup_db), (112.0, Some(-14.0)));
        Ok(())
    }

    #[test]
    fn portable_project_moves_and_missing_sources_can_be_relinked() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let source_folder = temp.path().join("original");
        let project_folder = temp.path().join("portable");
        std::fs::create_dir(&source_folder)?;
        std::fs::create_dir(&project_folder)?;
        let source = source_folder.join("source.wav");
        let mut track = Track::new("Track".into(), 0);
        track.clips.push(Clip::new(source.clone(), 0, 0, 64));
        let session = Session::with_tracks(vec![track]);
        let library =
            Library::from([(source.clone(), Arc::new(Audio::new(vec![[0.25, -0.5]; 64])))]);
        codec::export(&source, &Mix::new(&session, &library))?;
        let project = project_folder.join("remix.wave");
        save_portable(&project, &session)?;
        let moved = temp.path().join("moved");
        std::fs::rename(project_folder, &moved)?;
        let (opened, _) = open(&moved.join("remix.wave"))?;
        let copied = &opened.tracks[0].clips[0].path;
        assert!(copied.starts_with(moved.canonicalize()?));
        let replacements = temp.path().join("replacements");
        std::fs::create_dir(&replacements)?;
        let replacement = replacements
            .canonicalize()?
            .join(copied.file_name().unwrap());
        std::fs::rename(copied, &replacement)?;
        let error = open(&moved.join("remix.wave"))
            .err()
            .expect("missing audio");
        assert!(error.to_string().contains("Missing audio source"));
        let (relinked, _) = open_relinked(&moved.join("remix.wave"), Some(&replacements))?;
        assert_eq!(relinked.tracks[0].clips[0].path, replacement);
        assert!(source.is_file());
        Ok(())
    }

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
        track.clips.push(Clip::new(source.clone(), 0, 0, length));
        let mut session = Session::with_tracks(vec![track]);
        codec::export(&source, &Mix::new(&session, &library))?;
        let clip = &mut session.tracks[0].clips[0];
        clip.offset = 100;
        clip.start = 500;
        clip.length = 1000;
        session.tracks[0].gain = 0.5;
        save(&project_path, &session)?;
        let (reopened, library) = open(&project_path)?;
        assert!(reopened.tracks[0].id.is_valid());
        assert!(reopened.tracks[0].clips[0].id.is_valid());
        codec::export(&mix_path, &Mix::new(&reopened, &library))?;
        let exported = codec::decode(&mix_path, MAX_FRAMES)?;
        assert_eq!(exported.len(), 1500);
        let samples = exported.read_range(0..1500)?;
        assert!(samples[..500].iter().all(|frame| *frame == [0.0; 2]));
        assert!((samples[500][0] - 0.125).abs() < 0.001);
        assert!((samples[1499][1] + 0.25).abs() < 0.001);
        Ok(())
    }

    #[test]
    fn opens_legacy_project_without_ids() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("legacy.wav");
        let project_path = temp.path().join("legacy.wave");
        let frames = vec![[0.25, -0.25]; 4800];
        let library = Library::from([(source.clone(), Arc::new(Audio::new(frames)))]);
        let mut track = Track::new("Legacy".into(), 0);
        track.clips.push(Clip::new(source.clone(), 0, 0, 4800));
        let session = Session::with_tracks(vec![track]);
        codec::export(&source, &Mix::new(&session, &library))?;

        let legacy_json = serde_json::json!({
            "version": 1,
            "session": {
                "bpm": 120.0,
                "anchor": 0,
                "tracks": [{
                    "name": "Legacy",
                    "color": [92, 130, 195],
                    "waveform": [30, 65, 110],
                    "gain": 1.0,
                    "mute": false,
                    "solo": false,
                    "clips": [{
                        "path": source,
                        "start": 0,
                        "offset": 0,
                        "length": 4800
                    }]
                }]
            }
        });
        files::write(&project_path, &legacy_json)?;
        let (reopened, _) = open(&project_path)?;
        assert!(reopened.tracks[0].id.is_valid());
        assert!(reopened.tracks[0].clips[0].id.is_valid());
        Ok(())
    }
}
