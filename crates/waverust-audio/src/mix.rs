use crate::{
    dynamics::DynamicsProcessor,
    eq::{Eq, RADIUS},
};
use std::collections::HashMap;
use std::sync::Arc;
use waverust_core::{Audio, Clip, Frame, Library, Pattern, Session, TrackId, model::Dynamics};

struct Voice {
    audio: Arc<Audio>,
    clip: Clip,
    gain: Frame,
    fade_in: usize,
    fade_out: usize,
    eq: Option<Eq>,
}

struct TrackBus {
    key: (TrackId, usize),
    voices: Vec<Voice>,
    eq: Option<Eq>,
    dynamics: Dynamics,
}

/// Track processor history for one continuous playback or export stream.
#[derive(Clone, Default)]
pub struct TrackMixState {
    dynamics: HashMap<(TrackId, usize), DynamicsProcessor>,
}

impl TrackMixState {
    pub fn update_mix(&mut self, mix: &Mix) {
        self.dynamics.retain(|id, _| {
            mix.tracks
                .iter()
                .any(|bus| bus.key == *id && bus.dynamics.active())
        });
    }
}

pub struct Mix {
    pub(crate) metronome: Option<(f64, usize, f32)>,
    tracks: Vec<TrackBus>,
    spectral: Option<waverust_dsp::spectral::Spectral>,
    pub end: usize,
    pub dynamics: waverust_core::model::Dynamics,
}

impl Mix {
    /// Adds a playback-only click. Offline mix rendering does not use this flag.
    pub fn with_metronome(mut self, bpm: f64, anchor: usize, db: Option<f32>) -> Self {
        self.metronome = db
            .filter(|db| db.is_finite())
            .filter(|_| bpm.is_finite() && bpm > 0.0)
            .map(|db| (bpm, anchor, db.clamp(-60.0, 0.0)));
        self
    }

    pub fn new(session: &Session, audio: &Library) -> Self {
        Self::new_with_crossfade(session, audio, false)
    }

    /// Mixes the session. With `auto_crossfade`, overlapping clips on one track crossfade over
    /// their shared region (the earlier clip fades out, the later clip fades in).
    pub fn new_with_crossfade(session: &Session, audio: &Library, auto_crossfade: bool) -> Self {
        let solo = session.solo_active();
        let mut tracks = Vec::new();
        for (index, track) in session
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| track.is_audible(solo))
        {
            let mut voices = Vec::new();
            for (index, clip) in track.clips.iter().enumerate() {
                if clip.effects.silent {
                    continue;
                }
                let Some(file) = audio.get(&clip.path).cloned() else {
                    continue;
                };
                let (fade_in, fade_out) = track.effective_fades(index, auto_crossfade);
                voices.push(Voice {
                    audio: file,
                    clip: clip.clone(),
                    gain: {
                        let gain = track.gain * 10.0_f32.powf(clip.effects.gain_db / 20.0);
                        [
                            gain * (1.0 - track.pan.max(0.0)),
                            gain * (1.0 + track.pan.min(0.0)),
                        ]
                    },
                    fade_in,
                    fade_out,
                    eq: Eq::new(clip.effects.eq_db),
                });
            }
            if !voices.is_empty() {
                tracks.push(TrackBus {
                    // Sessions built directly can contain tracks without an allocated ID.
                    key: (track.id, if track.id == TrackId::NONE { index } else { 0 }),
                    voices,
                    eq: Eq::new(track.effects.eq_db),
                    dynamics: track.effects.dynamics,
                });
            }
        }
        let spectral = tracks
            .iter()
            .flat_map(|bus| &bus.voices)
            .any(|voice| {
                voice.clip.effects.noise_strength > 0.0
                    && !voice.clip.effects.noise_profile.is_empty()
            })
            .then(waverust_dsp::spectral::Spectral::default);
        Self {
            metronome: None,
            tracks,
            spectral,
            end: session.end(),
            dynamics: session.dynamics,
        }
    }

    pub fn audition(pattern: &Pattern, audio: &Library, bpm: f64) -> Self {
        let (session, end) = pattern.audition_session(audio, bpm);
        let mut mix = Self::new_with_crossfade(&session, audio, true);
        mix.end = end;
        mix
    }

    pub fn render(&self, start: usize, output: &mut [Frame]) {
        if self.render_unclamped(start, output).is_err() {
            output.fill([0.0; 2]);
        }
        DynamicsProcessor::new(self.dynamics).process(output);
        for frame in output {
            *frame = frame.map(|sample| sample.clamp(-1.0, 1.0));
        }
    }

    pub fn render_unclamped(&self, start: usize, output: &mut [Frame]) -> std::io::Result<()> {
        self.render_with_state(start, output, &mut TrackMixState::default())
    }

    /// Render track effects before applying any master processing.
    pub fn render_with_state(
        &self,
        start: usize,
        output: &mut [Frame],
        state: &mut TrackMixState,
    ) -> std::io::Result<()> {
        output.fill([0.0; 2]);
        for bus in &self.tracks {
            if bus.eq.is_none() && !bus.dynamics.active() {
                self.sum_voices(bus, start, output)?;
                continue;
            }
            let mut track_output = [[0.0; 2]; crate::output::BLOCK];
            let mut context = [[0.0; 2]; crate::output::BLOCK + 2 * RADIUS];
            let mut dynamics = bus.dynamics.active().then(|| {
                let processor = state
                    .dynamics
                    .entry(bus.key)
                    .or_insert_with(|| DynamicsProcessor::new(bus.dynamics));
                processor.update_settings(bus.dynamics);
                processor
            });
            for (index, chunk) in output.chunks_mut(crate::output::BLOCK).enumerate() {
                let start = start + index * crate::output::BLOCK;
                let signal = &mut track_output[..chunk.len()];
                if let Some(eq) = &bus.eq {
                    let context = &mut context[..chunk.len() + 2 * RADIUS];
                    context.fill([0.0; 2]);
                    self.sum_voices(
                        bus,
                        start.saturating_sub(RADIUS),
                        &mut context[RADIUS.saturating_sub(start)..],
                    )?;
                    eq.process(context, signal);
                } else {
                    signal.fill([0.0; 2]);
                    self.sum_voices(bus, start, signal)?;
                }
                if let Some(processor) = dynamics.as_deref_mut() {
                    processor.process(signal);
                }
                for (dst, src) in chunk.iter_mut().zip(signal) {
                    dst[0] += src[0];
                    dst[1] += src[1];
                }
            }
        }
        Ok(())
    }

    fn sum_voices(
        &self,
        bus: &TrackBus,
        start: usize,
        output: &mut [Frame],
    ) -> std::io::Result<()> {
        for voice in &bus.voices {
            self.render_voice(voice, start, output)?;
        }
        Ok(())
    }

    fn render_voice(
        &self,
        voice: &Voice,
        start: usize,
        output: &mut [Frame],
    ) -> std::io::Result<()> {
        let from = start.max(voice.clip.start);
        let to = (start + output.len()).min(voice.clip.end());
        if from >= to {
            return Ok(());
        }
        let clip_end = voice.clip.end();
        let mut filtered = [[0.0; 2]; crate::output::BLOCK];
        let effects = &voice.clip.effects;
        for (chunk, destinations) in output[from - start..to - start]
            .chunks_mut(crate::output::BLOCK)
            .enumerate()
        {
            let chunk_start = from + chunk * crate::output::BLOCK;
            let filter = self
                .spectral
                .as_ref()
                .filter(|_| effects.noise_strength > 0.0 && !effects.noise_profile.is_empty());
            let source = voice.clip.offset
                + if effects.reversed {
                    clip_end - chunk_start - destinations.len()
                } else {
                    chunk_start - voice.clip.start
                };
            let samples = &mut filtered[..destinations.len()];
            if let Some(eq) = &voice.eq {
                let left = (source - voice.clip.offset).min(RADIUS);
                let right =
                    (voice.clip.offset + voice.clip.length - source - samples.len()).min(RADIUS);
                let mut context = [[0.0; 2]; crate::output::BLOCK + 2 * RADIUS];
                let end = RADIUS + samples.len();
                Self::read_source(
                    voice,
                    filter,
                    source - left,
                    &mut context[RADIUS - left..end + right],
                )?;
                eq.process(&context[..end + RADIUS], samples);
            } else {
                Self::read_source(voice, filter, source, samples)?;
            }
            for fade in &voice.clip.range_fades {
                let from = fade.start.max(source);
                let to = fade.end.min(source + samples.len());
                if from < to {
                    for (index, frame) in samples[from - source..to - source].iter_mut().enumerate()
                    {
                        let gain = fade.gain_at(from + index);
                        *frame = frame.map(|sample| sample * gain);
                    }
                }
            }
            if effects.reversed {
                samples.reverse();
            }
            for (offset, (dst, src)) in destinations.iter_mut().zip(samples.iter()).enumerate() {
                let frame = chunk_start + offset;
                let mut envelope = 1.0_f32;
                if voice.fade_in > 0 && frame < voice.clip.start + voice.fade_in {
                    envelope *= (frame - voice.clip.start + 1) as f32 / voice.fade_in as f32;
                }
                if voice.fade_out > 0 && frame >= clip_end - voice.fade_out {
                    envelope *= (clip_end - frame) as f32 / voice.fade_out as f32;
                }
                if voice.clip.effects.logarithmic_fades {
                    envelope = (10.0_f32.powf(2.0 * envelope) - 1.0) / 99.0;
                }
                dst[0] += src[0] * voice.gain[0] * envelope;
                dst[1] += src[1] * voice.gain[1] * envelope;
            }
        }
        Ok(())
    }

    fn read_source(
        voice: &Voice,
        spectral: Option<&waverust_dsp::spectral::Spectral>,
        source: usize,
        samples: &mut [Frame],
    ) -> std::io::Result<()> {
        let Some(spectral) = spectral else {
            return voice.audio.read_into(source, samples);
        };
        const WINDOW: usize = waverust_core::model::SPECTRAL_WINDOW;
        const HOP: usize = WINDOW / 2;
        let context_start = (source / HOP).saturating_sub(1) * HOP;
        let context_end = (source + samples.len() + WINDOW).min(voice.audio.len());
        let mut context = [[0.0; 2]; WINDOW * 3];
        let context = &mut context[..context_end - context_start];
        voice.audio.read_into(context_start, context)?;
        spectral.reduce(
            context,
            source - context_start,
            samples,
            &voice.clip.effects.noise_profile,
            voice.clip.effects.noise_strength,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use waverust_core::Track;

    #[test]
    fn track_compressor_and_eq_are_continuous_across_render_blocks() {
        let path = PathBuf::from("tone.wav");
        let length = 4096;
        let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.5; 2]; length])))]);
        let mut track = Track::new("Track".into(), 0);
        track.effects.eq_db = [-6.0, 0.0, 0.0];
        track.effects.dynamics = Dynamics {
            compressor: true,
            threshold_db: -18.0,
            ratio: 4.0,
            ..Default::default()
        };
        track.clips.push(Clip::new(path, 0, 0, length));
        let mix = Mix::new(&Session::with_tracks(vec![track]), &audio);
        let mut complete = vec![[0.0; 2]; length];
        mix.render_unclamped(0, &mut complete).unwrap();
        let mut parts = vec![[0.0; 2]; length];
        let mut state = TrackMixState::default();
        for (index, frames) in parts.chunks_mut(317).enumerate() {
            mix.render_with_state(index * 317, frames, &mut state)
                .unwrap();
        }
        assert_eq!(parts, complete);
        let settled = complete[length - 256][0];
        let expected =
            10.0_f32.powf(-18.0 / 20.0) * (0.5_f32 * 10.0_f32.powf(12.0 / 20.0)).powf(0.25);
        assert!((settled - expected).abs() < 0.001);
    }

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
