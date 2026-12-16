use std::sync::Arc;
use waverust_core::{Audio, Clip, Frame, Library, Pattern, Session};

struct Voice {
    audio: Arc<Audio>,
    clip: Clip,
    gain: f32,
    fade_in: usize,
    fade_out: usize,
}

pub struct Mix {
    voices: Vec<Voice>,
    pub end: usize,
}

impl Mix {
    pub fn new(session: &Session, audio: &Library) -> Self {
        Self::new_with_crossfade(session, audio, false)
    }

    /// Mixes the session. With `auto_crossfade`, overlapping clips on one track crossfade over
    /// their shared region (the earlier clip fades out, the later clip fades in).
    pub fn new_with_crossfade(session: &Session, audio: &Library, auto_crossfade: bool) -> Self {
        let solo = session.solo_active();
        let mut voices = Vec::new();
        for track in session.tracks.iter().filter(|track| track.is_audible(solo)) {
            for (index, clip) in track.clips.iter().enumerate() {
                let Some(file) = audio.get(&clip.path).cloned() else {
                    continue;
                };
                let (fade_in, fade_out) = track.effective_fades(index, auto_crossfade);
                voices.push(Voice {
                    audio: file,
                    clip: clip.clone(),
                    gain: track.gain,
                    fade_in,
                    fade_out,
                });
            }
        }
        Self {
            voices,
            end: session.end(),
        }
    }

    pub fn audition(pattern: &Pattern, audio: &Library, bpm: f64) -> Self {
        let (session, end) = pattern.audition_session(audio, bpm);
        let mut mix = Self::new_with_crossfade(&session, audio, true);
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
            let clip_end = voice.clip.end();
            for (offset, (dst, src)) in output[from - start..to - start]
                .iter_mut()
                .zip(&voice.audio.frames[source..source + to - from])
                .enumerate()
            {
                let frame = from + offset;
                let mut envelope = 1.0_f32;
                if voice.fade_in > 0 && frame < voice.clip.start + voice.fade_in {
                    envelope *= (frame - voice.clip.start + 1) as f32 / voice.fade_in as f32;
                }
                if voice.fade_out > 0 && frame >= clip_end - voice.fade_out {
                    envelope *= (clip_end - frame) as f32 / voice.fade_out as f32;
                }
                let gain = voice.gain * envelope;
                dst[0] += src[0] * gain;
                dst[1] += src[1] * gain;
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

    #[test]
    fn fade_handles_and_automatic_crossfades_shape_the_mix() {
        let path = PathBuf::from("tone.wav");
        let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.5, 0.5]; 8])))]);
        let mut track = Track::new("Tone".into(), 0);
        let mut first = Clip::new(path.clone(), 0, 0, 8);
        first.fade_in = 4;
        first.fade_out = 4;
        track.clips.push(first);
        let session = Session::with_tracks(vec![track]);
        let mut out = [[0.0; 2]; 8];
        Mix::new(&session, &audio).render(0, &mut out);
        assert!((out[0][0] - 0.125).abs() < 1e-5);
        assert!((out[3][0] - 0.5).abs() < 1e-5);
        assert!((out[7][0] - 0.125).abs() < 1e-5);

        let mut track = Track::new("Overlap".into(), 0);
        track.clips.push(Clip::new(path.clone(), 0, 0, 6));
        track.clips.push(Clip::new(path.clone(), 4, 0, 4));
        let session = Session::with_tracks(vec![track]);
        let mut raw = [[0.0; 2]; 8];
        Mix::new_with_crossfade(&session, &audio, false).render(0, &mut raw);
        assert!((raw[4][0] - 1.0).abs() < 1e-5);
        let mut cross = [[0.0; 2]; 8];
        Mix::new_with_crossfade(&session, &audio, true).render(0, &mut cross);
        assert!((cross[4][0] - 0.75).abs() < 1e-5);
        assert!((cross[5][0] - 0.75).abs() < 1e-5);
    }
}
