use crate::tempo::{Frame, SAMPLE_RATE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub const MAX_FRAMES: usize = SAMPLE_RATE as usize * 60 * 30;
pub const PEAK_BLOCK: usize = 256;
pub const COLORS: [[u8; 3]; 5] = [
    [116, 145, 255],
    [45, 205, 176],
    [249, 149, 103],
    [220, 125, 214],
    [231, 197, 104],
];

pub struct Audio {
    pub frames: Vec<Frame>,
    pub peaks: Vec<f32>,
}

impl Audio {
    pub fn new(frames: Vec<Frame>) -> Self {
        let peaks = frames.chunks(PEAK_BLOCK).map(peak).collect();
        Self { frames, peaks }
    }

    pub fn peak(&self, start: usize, end: usize) -> f32 {
        if end - start < PEAK_BLOCK * 2 {
            return peak(&self.frames[start..end]);
        }
        let left = start.div_ceil(PEAK_BLOCK);
        let right = end / PEAK_BLOCK;
        self.peaks[left..right]
            .iter()
            .copied()
            .fold(0.0, f32::max)
            .max(peak(&self.frames[start..left * PEAK_BLOCK]))
            .max(peak(&self.frames[right * PEAK_BLOCK..end]))
    }
}

fn peak(frames: &[Frame]) -> f32 {
    frames
        .iter()
        .map(|[l, r]| l.abs().max(r.abs()))
        .fold(0.0, f32::max)
}

pub type Library = HashMap<PathBuf, Arc<Audio>>;

#[derive(Clone, Serialize, Deserialize)]
pub struct Clip {
    pub path: PathBuf,
    pub start: usize,
    pub offset: usize,
    pub length: usize,
}

impl Clip {
    pub fn end(&self) -> usize {
        self.start + self.length
    }

    pub fn split(&mut self, frame: usize) -> Option<Self> {
        if !(self.start < frame && frame < self.end()) {
            return None;
        }
        let left = frame - self.start;
        let right = Self {
            path: self.path.clone(),
            start: frame,
            offset: self.offset + left,
            length: self.length - left,
        };
        self.length = left;
        Some(right)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub color: [u8; 3],
    pub waveform: [u8; 3],
    pub gain: f32,
    pub mute: bool,
    pub solo: bool,
    pub clips: Vec<Clip>,
}

impl Track {
    pub fn new(name: String, index: usize) -> Self {
        Self {
            name,
            color: COLORS[index % COLORS.len()],
            waveform: [217, 231, 255],
            gain: 1.0,
            mute: false,
            solo: false,
            clips: Vec::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub bpm: f64,
    pub anchor: usize,
    pub tracks: Vec<Track>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            anchor: 0,
            tracks: Vec::new(),
        }
    }
}

impl Session {
    pub fn end(&self) -> usize {
        self.tracks
            .iter()
            .flat_map(|t| &t.clips)
            .map(Clip::end)
            .max()
            .unwrap_or(0)
    }

    pub fn validate(&self, audio: &Library) -> bool {
        (60.0..=200.0).contains(&self.bpm)
            && self.anchor <= MAX_FRAMES
            && self.tracks.iter().all(|track| {
                (0.0..=2.0).contains(&track.gain)
                    && track.clips.iter().all(|clip| {
                        clip.length > 0
                            && clip
                                .start
                                .checked_add(clip.length)
                                .is_some_and(|end| end <= MAX_FRAMES)
                            && clip.offset.checked_add(clip.length).is_some_and(|end| {
                                audio
                                    .get(&clip.path)
                                    .is_some_and(|file| end <= file.frames.len())
                            })
                    })
            })
    }
}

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
        let solo = session.tracks.iter().any(|t| t.solo);
        let voices = session
            .tracks
            .iter()
            .filter(|t| !t.mute && (!solo || t.solo))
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

    #[test]
    fn split_preserves_render_and_source_offset() {
        let path = PathBuf::from("kick.wav");
        let audio = Library::from([(
            path.clone(),
            Arc::new(Audio::new(vec![[0.25, 0.5], [0.5, 0.75], [0.75, 1.0]])),
        )]);
        let mut track = Track::new("Kick".into(), 0);
        track.clips.push(Clip {
            path,
            start: 2,
            offset: 1,
            length: 2,
        });
        let mut session = Session {
            tracks: vec![track],
            ..Session::default()
        };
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
}
