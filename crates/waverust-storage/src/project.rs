use crate::{codec, files};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use waverust_audio::Result;
use waverust_core::{Library, Session, built_in};

#[derive(Serialize, Deserialize)]
struct Project {
    version: u32,
    session: Session,
}

pub fn save(path: &Path, session: &Session) -> Result<()> {
    files::write(
        path,
        &Project {
            version: 1,
            session: session.clone(),
        },
    )
}

pub fn open(path: &Path) -> Result<(Session, Library)> {
    let Project {
        version,
        mut session,
    } = files::read(path)?;
    if version != 1 {
        return Err("Unsupported project version".into());
    }
    session.ensure_ids();
    let mut files = Library::new();
    let mut remaining = codec::MAX_PROJECT_AUDIO;
    let sources = session
        .tracks
        .iter()
        .flat_map(|t| {
            t.clips
                .iter()
                .filter(|clip| {
                    !(clip.effects.silent
                        && clip.path == Path::new(waverust_core::model::GENERATED_SILENCE))
                })
                .map(|clip| &clip.path)
        })
        .chain(session.pattern.lanes.iter().map(|lane| &lane.sample));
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
        remaining = remaining.saturating_sub(file.frames.len());
        files.insert(path.clone(), Arc::new(file));
    }
    if !session.validate(&files) {
        return Err("Project contains invalid clip ranges or track settings".into());
    }
    Ok((session, files))
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_audio::Mix;
    use waverust_core::{Audio, Clip, MAX_FRAMES, SAMPLE_RATE, Track};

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
