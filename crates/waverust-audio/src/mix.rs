use std::sync::Arc;
use waverust_core::{Audio, Clip, Frame, Library, Pattern, Session};

struct Voice {
    audio: Arc<Audio>,
    clip: Clip,
    gain: f32,
}

pub struct Mix {
    voices: Vec<Voice>,
    pub end: usize,
}

impl Mix {
    pub fn new(session: &Session, audio: &Library) -> Self {
        let solo = session.solo_active();
        let voices = session
            .tracks
            .iter()
            .filter(|track| track.is_audible(solo))
            .flat_map(|t| {
                t.clips.iter().filter_map(|clip| {
                    Some(Voice {
                        audio: audio.get(&clip.path)?.clone(),
                        clip: clip.clone(),
                        gain: t.gain,
                    })
                })
            })
            .collect();
        Self {
            voices,
            end: session.end(),
        }
    }

    pub fn audition(pattern: &Pattern, audio: &Library, bpm: f64) -> Self {
        let (session, end) = pattern.audition_session(audio, bpm);
        let mut mix = Self::new(&session, audio);
        mix.end = end;
        mix
    }

    pub fn render(&self, start: usize, output: &mut [Frame]) {
        output.fill([0.0; 2]);
        for voice in &self.voices {
            let from = start.max(voice.clip.start);
            let to = (start + output.len()).min(voice.clip.end());
            if from >= to {
                continue;
            }
            let source = voice.clip.offset + from - voice.clip.start;
            for (dst, src) in output[from - start..to - start]
                .iter_mut()
                .zip(&voice.audio.frames[source..source + to - from])
            {
                dst[0] += src[0] * voice.gain;
                dst[1] += src[1] * voice.gain;
            }
        }
        for frame in output {
            *frame = frame.map(|sample| sample.clamp(-1.0, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use waverust_core::Track;

    #[test]
    fn split_preserves_render_and_source_offset() {
        let path = PathBuf::from("kick.wav");
        let audio = Library::from([(
            path.clone(),
            Arc::new(Audio::new(vec![[0.25, 0.5], [0.5, 0.75], [0.75, 1.0]])),
        )]);
        let mut track = Track::new("Kick".into(), 0);
        track.clips.push(Clip::new(path, 2, 1, 2));
        let mut session = Session::with_tracks(vec![track]);
        let mut before = [[0.0; 2]; 5];
        Mix::new(&session, &audio).render(0, &mut before);
        let right = session.tracks[0].clips[0].split(3).unwrap();
        session.tracks[0].clips.push(right);
        let mut after = [[0.0; 2]; 5];
        Mix::new(&session, &audio).render(0, &mut after);
        assert!(session.validate(&audio));
        assert_eq!(before, after);
        assert_eq!(after[3], [0.75, 1.0]);
        session.tracks[0].mute = true;
        Mix::new(&session, &audio).render(0, &mut after);
        assert_eq!(after, [[0.0; 2]; 5]);
    }

    #[test]
    fn multiple_solo_tracks_stay_audible_and_explicit_mute_takes_precedence() {
        let path = PathBuf::from("mix.wav");
        let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.125; 2]])))]);
        let mut session = Session::default();
        for row in 0..3 {
            let mut track = Track::new(format!("Track {row}"), row);
            track.clips.push(Clip::new(path.clone(), 0, 0, 1));
            session.tracks.push(track);
        }
        session.ensure_ids();
        let mix_sample = |session: &Session| {
            let mut output = [[0.0; 2]];
            Mix::new(session, &audio).render(0, &mut output);
            output[0][0]
        };
        assert_eq!(mix_sample(&session), 0.375);
        session.tracks[0].solo = true;
        assert_eq!(mix_sample(&session), 0.125);
        session.tracks[1].solo = true;
        assert_eq!(mix_sample(&session), 0.25);
        assert!(!session.tracks[2].is_audible(session.solo_active()));
        session.tracks[0].mute = true;
        assert!(!session.tracks[0].is_audible(session.solo_active()));
        assert_eq!(mix_sample(&session), 0.125);
    }
}
