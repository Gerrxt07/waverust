use crate::{
    session::{Audio, Clip, Library, MAX_FRAMES, Mix, Session, Track},
    tempo::{SAMPLE_RATE, beat_frames},
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const STEPS_PER_BAR: usize = 16;
pub const MAX_BARS: usize = 4;
pub const MAX_LANES: usize = 12;

#[derive(Clone, Serialize, Deserialize)]
pub struct Lane {
    pub sample: PathBuf,
    pub gain: f32,
    pub mute: bool,
    pub steps: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pattern {
    pub bars: usize,
    pub lanes: Vec<Lane>,
}

impl Default for Pattern {
    fn default() -> Self {
        Self {
            bars: 1,
            lanes: Vec::new(),
        }
    }
}

impl Pattern {
    pub fn kit() -> Vec<Lane> {
        [
            ("Kick", 0x1111, 0.9),
            ("Snare", 0x1010, 0.65),
            ("Hat", 0x4444, 0.45),
        ]
        .into_iter()
        .map(|(name, steps, gain)| Lane {
            sample: PathBuf::from(format!("@waverust/{name}")),
            steps,
            gain,
            mute: false,
        })
        .collect()
    }

    pub fn valid(&self, audio: &Library) -> bool {
        (1..=MAX_BARS).contains(&self.bars)
            && self.lanes.len() <= MAX_LANES
            && self
                .lanes
                .iter()
                .all(|lane| (0.0..=2.0).contains(&lane.gain) && audio.contains_key(&lane.sample))
    }

    pub fn tracks(&self, audio: &Library, bpm: f64, start: usize, repeats: usize) -> Vec<Track> {
        let steps = self.bars * STEPS_PER_BAR;
        let step_size = beat_frames(bpm) / 4.0;
        self.lanes
            .iter()
            .enumerate()
            .filter_map(|(index, lane)| {
                let sound = audio.get(&lane.sample)?;
                let mut track = Track::new(crate::app::name(&lane.sample), index);
                track.gain = lane.gain;
                track.mute = lane.mute;
                for step in 0..steps * repeats {
                    if lane.steps & (1 << (step % steps)) == 0 {
                        continue;
                    }
                    let at = start + (step as f64 * step_size).round() as usize;
                    if at >= MAX_FRAMES {
                        break;
                    }
                    track.clips.push(Clip {
                        path: lane.sample.clone(),
                        start: at,
                        offset: 0,
                        length: sound.frames.len().min(MAX_FRAMES - at),
                    });
                }
                (!track.clips.is_empty()).then_some(track)
            })
            .collect()
    }

    pub fn audition(&self, audio: &Library, bpm: f64) -> Mix {
        let mut mix = Mix::new(
            &Session {
                tracks: self.tracks(audio, bpm, 0, 1),
                ..Session::default()
            },
            audio,
        );
        mix.end = (beat_frames(bpm) * (self.bars * 4) as f64).round() as usize;
        mix
    }
}

pub fn built_in(path: &Path) -> Option<Audio> {
    let (length, instrument) = match path.to_str()? {
        "@waverust/Kick" | "@waverust\\Kick" => (0.33, 0),
        "@waverust/Snare" | "@waverust\\Snare" => (0.19, 1),
        "@waverust/Hat" | "@waverust\\Hat" => (0.085, 2),
        _ => return None,
    };
    let mut random = 0x43f9015b_u32;
    let frames = (0..(length * SAMPLE_RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (random >> 8) as f32 / 8_388_608.0 - 1.0;
            let tau = std::f32::consts::TAU;
            let attack = (t * 800.0).min(1.0);
            let tail = ((length - t) * 120.0).min(1.0);
            let sound = match instrument {
                0 => (tau * (51.0 * t + 2.4 * (1.0 - (-54.0 * t).exp()))).sin() * (-15.0 * t).exp(),
                1 => (noise * 0.75 + (tau * 182.0 * t).sin() * 0.25) * (-24.0 * t).exp(),
                _ => noise * (tau * 6650.0 * t).sin() * (-53.0 * t).exp(),
            } * attack
                * tail;
            [sound; 2]
        })
        .collect();
    Some(Audio::new(frames))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn repeats_at_exact_sixteenth_steps() {
        let lane = Pattern::kit().remove(0);
        let audio = Library::from([(
            lane.sample.clone(),
            Arc::new(built_in(&lane.sample).unwrap()),
        )]);
        let pattern = Pattern {
            bars: 1,
            lanes: vec![lane],
        };
        let tracks = pattern.tracks(&audio, 120.0, 100, 2);
        let starts: Vec<_> = tracks[0].clips.iter().map(|c| c.start).collect();
        assert_eq!(
            starts,
            [100, 24100, 48100, 72100, 96100, 120100, 144100, 168100]
        );
        assert_eq!(pattern.audition(&audio, 120.0).end, 96_000);
    }
}
