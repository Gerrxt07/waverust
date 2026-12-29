use crate::{
    beat::Pattern,
    id::{ClipId, TrackId},
    timing::{Frame, MAX_BPM, MIN_BPM, SAMPLE_RATE},
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

pub const MAX_MINUTES: usize = 120;
pub const MAX_FRAMES: usize = SAMPLE_RATE as usize * 60 * MAX_MINUTES;
pub const PEAK_BLOCK: usize = 256;
pub const COLORS: [[u8; 3]; 5] = [
    [92, 130, 195],
    [83, 158, 145],
    [195, 137, 108],
    [164, 129, 175],
    [190, 163, 99],
];

#[derive(Clone, Copy)]
pub struct Peaks {
    pub min: Frame,
    pub max: Frame,
}

impl Peaks {
    fn empty() -> Self {
        Self {
            min: [f32::INFINITY; 2],
            max: [f32::NEG_INFINITY; 2],
        }
    }

    fn merge(&mut self, other: Self) {
        for channel in 0..2 {
            self.min[channel] = self.min[channel].min(other.min[channel]);
            self.max[channel] = self.max[channel].max(other.max[channel]);
        }
    }

    pub fn scan(frames: &[Frame]) -> Self {
        let mut peaks = Self::empty();
        for &frame in frames {
            peaks.merge(Self {
                min: frame,
                max: frame,
            });
        }
        peaks
    }
}

enum AudioFrames {
    Memory(Vec<Frame>),
    Disk(crate::audio_cache::DiskFrames),
}

pub struct Audio {
    frames: AudioFrames,
    levels: Vec<Vec<Peaks>>,
}

impl Audio {
    pub fn new(frames: Vec<Frame>) -> Self {
        let level = frames.chunks(PEAK_BLOCK).map(Peaks::scan).collect();
        Self::with_levels(AudioFrames::Memory(frames), level)
    }

    /// Build a source backed by temporary little-endian interleaved f32 data.
    pub fn from_disk(
        file: std::fs::File,
        count: usize,
        level: Vec<Peaks>,
    ) -> std::io::Result<Self> {
        if count > MAX_FRAMES
            || file.metadata()?.len() != count as u64 * 8
            || level.len() != count.div_ceil(PEAK_BLOCK)
        {
            return Err(std::io::Error::other("Invalid decoded audio cache"));
        }
        Ok(Self::with_levels(
            AudioFrames::Disk(crate::audio_cache::DiskFrames::new(file, count)),
            level,
        ))
    }

    fn with_levels(frames: AudioFrames, mut level: Vec<Peaks>) -> Self {
        let mut levels = Vec::new();
        while level.len() > 1 {
            let next = level
                .chunks(2)
                .map(|pair| {
                    let mut peaks = pair[0];
                    if let Some(&right) = pair.get(1) {
                        peaks.merge(right);
                    }
                    peaks
                })
                .collect();
            levels.push(level);
            level = next;
        }
        levels.push(level);
        Self { frames, levels }
    }

    pub fn len(&self) -> usize {
        match &self.frames {
            AudioFrames::Memory(frames) => frames.len(),
            AudioFrames::Disk(frames) => frames.len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn read_into(&self, start: usize, output: &mut [Frame]) -> std::io::Result<()> {
        if start > self.len() || output.len() > self.len() - start {
            return Err(std::io::Error::other(
                "Audio cache read exceeds source bounds",
            ));
        }
        match &self.frames {
            AudioFrames::Memory(frames) => {
                output.copy_from_slice(&frames[start..start + output.len()]);
                Ok(())
            }
            AudioFrames::Disk(frames) => frames.read(start, output),
        }
    }

    pub fn read_range(&self, range: std::ops::Range<usize>) -> std::io::Result<Vec<Frame>> {
        if range.end > self.len() || range.start > range.end {
            return Err(std::io::Error::other("Invalid audio cache range"));
        }
        let mut frames = vec![[0.0; 2]; range.len()];
        self.read_into(range.start, &mut frames)?;
        Ok(frames)
    }

    fn scan_range(&self, start: usize, end: usize) -> Peaks {
        let mut frames = [[0.0; 2]; PEAK_BLOCK * 2];
        let frames = &mut frames[..end - start];
        let _ = self.read_into(start, frames);
        Peaks::scan(frames)
    }

    /// Exact stereo extrema, assembled from the largest aligned cached blocks.
    pub fn extrema(&self, start: usize, end: usize) -> Peaks {
        let end = end.min(self.len());
        if start >= end {
            return Peaks {
                min: [0.0; 2],
                max: [0.0; 2],
            };
        }
        let left = start.div_ceil(PEAK_BLOCK);
        let right = end / PEAK_BLOCK;
        if left >= right {
            return self.scan_range(start, end);
        }
        let mut peaks = self.scan_range(start, left * PEAK_BLOCK);
        let mut block = left;
        while block < right {
            let alignment = block.trailing_zeros();
            let fit = (right - block).ilog2();
            let level = alignment.min(fit) as usize;
            peaks.merge(self.levels[level][block >> level]);
            block += 1 << level;
        }
        peaks.merge(self.scan_range(right * PEAK_BLOCK, end));
        peaks
    }
}

pub type Library = HashMap<PathBuf, Arc<Audio>>;

pub const SPECTRAL_WINDOW: usize = 1024;
pub const GENERATED_SILENCE: &str = "waverust:silence";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipEffects {
    pub gain_db: f32,
    pub reversed: bool,
    pub invert_left: bool,
    pub invert_right: bool,
    pub phase_delay: [i32; 2],
    pub silent: bool,
    pub logarithmic_fades: bool,
    pub eq_db: [f32; 3],
    pub noise_strength: f32,
    pub noise_profile: Vec<f32>,
}

impl ClipEffects {
    pub fn valid(&self) -> bool {
        (-60.0..=60.0).contains(&self.gain_db)
            && self
                .phase_delay
                .iter()
                .all(|delay| (-2048..=2048).contains(delay))
            && self.eq_db.iter().all(|gain| (-18.0..=18.0).contains(gain))
            && (0.0..=1.0).contains(&self.noise_strength)
            && (self.noise_profile.is_empty()
                || self.noise_profile.len() == SPECTRAL_WINDOW / 2 + 1)
            && self
                .noise_profile
                .iter()
                .all(|power| power.is_finite() && *power >= 0.0)
    }
}

/// Linear gain ramp within a clip's source frames, with an exclusive end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RangeFade {
    pub start: usize,
    pub end: usize,
    pub first_gain: f32,
    pub last_gain: f32,
}

impl RangeFade {
    pub fn gain_at(&self, frame: usize) -> f32 {
        let span = (self.end - self.start - 1).max(1);
        let fraction = (frame - self.start) as f32 / span as f32;
        self.first_gain + (self.last_gain - self.first_gain) * fraction
    }

    /// Keep the portion audible in the original clip and scale it to the new source.
    pub fn rescaled(self, offset: usize, old_length: usize, new_length: usize) -> Option<Self> {
        let start = self.start.max(offset);
        let end = self.end.min(offset + old_length);
        if start >= end {
            return None;
        }
        let scaled = |frame| (frame - offset) as u64 * new_length as u64;
        Some(Self {
            start: (scaled(start) / old_length as u64) as usize,
            end: scaled(end).div_ceil(old_length as u64) as usize,
            first_gain: self.gain_at(start),
            last_gain: self.gain_at(end - 1),
        })
    }

    fn valid(&self) -> bool {
        self.start < self.end
            && self.end <= MAX_FRAMES
            && (0.0..=1.0).contains(&self.first_gain)
            && (0.0..=1.0).contains(&self.last_gain)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub source: usize,
    pub target: usize,
}

pub fn valid_warp(markers: &[WarpMarker], source_length: usize, output_length: usize) -> bool {
    markers.is_empty()
        || (markers.len() >= 2
            && markers.len() <= 64
            && markers
                .first()
                .is_some_and(|marker| marker.source == 0 && marker.target == 0)
            && markers.last().is_some_and(|marker| {
                marker.source == source_length && marker.target == output_length
            })
            && markers.windows(2).all(|pair| {
                pair[0].source < pair[1].source
                    && pair[0].target < pair[1].target
                    && (0.25..=4.0).contains(
                        &((pair[1].target - pair[0].target) as f64
                            / (pair[1].source - pair[0].source) as f64),
                    )
            }))
}

/// Original source retained for non-destructive stretch and pitch edits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StretchSource {
    #[serde(default)]
    pub warp: Vec<WarpMarker>,
    pub path: PathBuf,
    pub offset: usize,
    pub length: usize,
    pub semitones: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    #[serde(default)]
    pub transients: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch: Option<StretchSource>,
    #[serde(default)]
    pub id: ClipId,
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub start: usize,
    pub offset: usize,
    pub length: usize,
    #[serde(default)]
    pub fade_in: usize,
    #[serde(default)]
    pub fade_out: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub range_fades: Vec<RangeFade>,
    #[serde(default)]
    pub effects: ClipEffects,
}

impl Clip {
    pub fn new(path: PathBuf, start: usize, offset: usize, length: usize) -> Self {
        Self {
            id: ClipId::NONE,
            stretch: None,
            transients: Vec::new(),
            path,
            name: None,
            start,
            offset,
            length,
            fade_in: 0,
            fade_out: 0,
            range_fades: Vec::new(),
            effects: ClipEffects::default(),
        }
    }

    pub fn display_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| crate::timing::display_name(&self.path))
    }

    pub fn end(&self) -> usize {
        self.start + self.length
    }

    pub fn slice(&self, from: usize, to: usize) -> Option<Self> {
        let start = self.start.max(from);
        let end = self.end().min(to);
        (start < end).then(|| {
            let length = end - start;
            let fades = self.fades_for_slice(start, length);
            Self {
                id: ClipId::NONE,
                transients: self
                    .transients
                    .iter()
                    .copied()
                    .filter(|&frame| frame >= start - self.start && frame < end - self.start)
                    .map(|frame| frame - (start - self.start))
                    .collect(),
                stretch: self.stretch_for_slice(start, end),
                path: self.path.clone(),
                name: self.name.clone(),
                start,
                offset: self.offset
                    + if self.effects.reversed {
                        self.end() - end
                    } else {
                        start - self.start
                    },
                length,
                fade_in: fades.0,
                fade_out: fades.1,
                range_fades: self.range_fades.clone(),
                effects: self.effects.clone(),
            }
        })
    }

    fn stretch_for_slice(&self, start: usize, end: usize) -> Option<StretchSource> {
        let source = self.stretch.as_ref()?;
        // A cut starts a new editable source at the audible processed media.
        if !source.warp.is_empty() {
            return None;
        }
        let (left, right) = if self.effects.reversed {
            (self.end() - end, self.end() - start)
        } else {
            (start - self.start, end - self.start)
        };
        let first = (left as u64 * source.length as u64 / self.length as u64) as usize;
        let last = (right as u64 * source.length as u64).div_ceil(self.length as u64) as usize;
        Some(StretchSource {
            warp: Vec::new(),
            path: source.path.clone(),
            offset: source.offset + first,
            length: last.saturating_sub(first).max(1),
            semitones: source.semitones,
        })
    }

    fn fades_for_slice(&self, from: usize, length: usize) -> (usize, usize) {
        let left = from.saturating_sub(self.start);
        let right = self.end().saturating_sub(from + length);
        let fade_in = if left == 0 {
            self.fade_in.min(length)
        } else {
            0
        };
        let fade_out = if right == 0 {
            self.fade_out.min(length)
        } else {
            0
        };
        (fade_in, fade_out)
    }

    pub fn split(&mut self, frame: usize) -> Option<Self> {
        if !(self.start < frame && frame < self.end()) {
            return None;
        }
        let right_stretch = self.stretch_for_slice(frame, self.end());
        let left_stretch = self.stretch_for_slice(self.start, frame);
        let left = frame - self.start;
        let right_length = self.length - left;
        let right = Self {
            id: ClipId::NONE,
            transients: self
                .transients
                .iter()
                .copied()
                .filter(|&position| position >= left)
                .map(|position| position - left)
                .collect(),
            stretch: right_stretch,
            path: self.path.clone(),
            name: self.name.clone(),
            start: frame,
            offset: self.offset + if self.effects.reversed { 0 } else { left },
            length: right_length,
            fade_in: 0,
            fade_out: self.fade_out.min(right_length),
            range_fades: self.range_fades.clone(),
            effects: self.effects.clone(),
        };
        if self.effects.reversed {
            self.offset += right_length;
        }
        self.transients.retain(|&position| position < left);
        self.length = left;
        self.stretch = left_stretch;
        self.fade_in = self.fade_in.min(left);
        self.fade_out = 0;
        Some(right)
    }

    pub fn clamp_fades(&mut self) {
        self.fade_in = self.fade_in.min(self.length);
        self.fade_out = self.fade_out.min(self.length);
    }
}

/// Effects applied once to the combined audio of a track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackEffects {
    pub eq_db: [f32; 3],
    pub dynamics: Dynamics,
}

impl TrackEffects {
    pub fn valid(self) -> bool {
        self.eq_db.iter().all(|gain| (-18.0..=18.0).contains(gain)) && self.dynamics.valid()
    }

    pub fn active(self) -> bool {
        self.eq_db != [0.0; 3] || self.dynamics.active()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VstParameter {
    pub id: u32,
    pub name: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VstEffect {
    pub path: PathBuf,
    pub uid: String,
    pub name: String,
    pub bypass: bool,
    pub state: Vec<u8>,
    pub parameters: Vec<VstParameter>,
}

impl VstEffect {
    pub fn valid(&self) -> bool {
        self.path.is_absolute()
            && self
                .path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("vst3"))
            && self.uid.len() <= 128
            && self.name.len() <= 256
            && self.state.len() <= 262144
            && self.parameters.len() <= 2048
            && self.parameters.iter().all(|parameter| {
                parameter.name.len() <= 256 && (0.0..=1.0).contains(&parameter.value)
            })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    #[serde(default)]
    pub plugins: Vec<VstEffect>,
    #[serde(default)]
    pub id: TrackId,
    pub name: String,
    pub color: [u8; 3],
    pub waveform: [u8; 3],
    pub gain: f32,
    #[serde(default)]
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    #[serde(default)]
    pub effects: TrackEffects,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stem_source: Option<ClipId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_shots: bool,
    pub clips: Vec<Clip>,
}

impl Track {
    pub fn is_audible(&self, solo_active: bool) -> bool {
        !self.mute && (!solo_active || self.solo)
    }

    /// The fades to render for clip `index`: its own handles plus any overlap with neighbouring
    /// clips when automatic crossfades are on (the earlier clip fades out, the later fades in).
    pub fn effective_fades(&self, index: usize, auto_crossfade: bool) -> (usize, usize) {
        let Some(clip) = self.clips.get(index) else {
            return (0, 0);
        };
        let mut fade_in = clip.fade_in.min(clip.length);
        let mut fade_out = clip.fade_out.min(clip.length);
        if auto_crossfade && !self.one_shots {
            for (other_index, other) in self.clips.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                let overlap = clip
                    .end()
                    .min(other.end())
                    .saturating_sub(clip.start.max(other.start));
                if overlap == 0 {
                    continue;
                }
                if other.start < clip.start && clip.fade_in == 0 {
                    fade_in = fade_in.max(overlap);
                } else if other.start > clip.start && clip.fade_out == 0 {
                    fade_out = fade_out.max(overlap);
                }
            }
        }
        (fade_in.min(clip.length), fade_out.min(clip.length))
    }

    pub fn new(name: String, index: usize) -> Self {
        Self {
            id: TrackId::NONE,
            name,
            color: COLORS[index % COLORS.len()],
            waveform: [30, 65, 110],
            gain: 1.0,
            pan: 0.0,
            mute: false,
            solo: false,
            effects: TrackEffects::default(),
            plugins: Vec::new(),
            stem_source: None,
            one_shots: false,
            clips: Vec::new(),
        }
    }
}

/// Settings for a stereo-linked compressor and sample-peak limiter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dynamics {
    pub compressor: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub limiter: bool,
    pub ceiling_db: f32,
}

impl Default for Dynamics {
    fn default() -> Self {
        Self {
            compressor: false,
            threshold_db: -12.0,
            ratio: 3.0,
            limiter: false,
            ceiling_db: -1.0,
        }
    }
}

impl Dynamics {
    pub fn active(self) -> bool {
        self.compressor || self.limiter
    }

    pub fn valid(self) -> bool {
        (-60.0..=0.0).contains(&self.threshold_db)
            && (1.0..=20.0).contains(&self.ratio)
            && (-12.0..=0.0).contains(&self.ceiling_db)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    #[serde(default)]
    pub loop_range: Option<[usize; 2]>,
    pub bpm: f64,
    pub anchor: usize,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub pattern: Pattern,
    #[serde(default)]
    pub dynamics: Dynamics,
    #[serde(skip, default = "default_next_id")]
    next_track_id: u64,
    #[serde(skip, default = "default_next_id")]
    next_clip_id: u64,
}

const fn default_next_id() -> u64 {
    1
}

impl Default for Session {
    fn default() -> Self {
        Self {
            loop_range: None,
            bpm: 120.0,
            anchor: 0,
            tracks: Vec::new(),
            pattern: Pattern::default(),
            dynamics: Dynamics::default(),
            next_track_id: 1,
            next_clip_id: 1,
        }
    }
}

impl Session {
    pub fn with_tracks(tracks: Vec<Track>) -> Self {
        let mut session = Self {
            tracks,
            ..Self::default()
        };
        session.ensure_ids();
        session
    }

    pub fn allocate_track_id(&mut self) -> TrackId {
        if self.next_track_id == 0 {
            self.next_track_id = 1;
        }
        let id = TrackId(self.next_track_id);
        self.next_track_id += 1;
        id
    }

    pub fn allocate_clip_id(&mut self) -> ClipId {
        if self.next_clip_id == 0 {
            self.next_clip_id = 1;
        }
        let id = ClipId(self.next_clip_id);
        self.next_clip_id += 1;
        id
    }

    pub fn id_floors(&self) -> (u64, u64) {
        (self.next_track_id, self.next_clip_id)
    }

    pub fn sync_id_floors(&mut self, next_track_id: u64, next_clip_id: u64) {
        self.next_track_id = self.next_track_id.max(next_track_id).max(1);
        self.next_clip_id = self.next_clip_id.max(next_clip_id).max(1);
    }

    /// Assigns unique non-zero identifiers to any tracks or clips missing one,
    /// and advances internal ID counters beyond all existing IDs.
    pub fn ensure_ids(&mut self) {
        let mut max_track = self.next_track_id.saturating_sub(1);
        let mut max_clip = self.next_clip_id.saturating_sub(1);
        for track in &self.tracks {
            max_track = max_track.max(track.id.0);
            for clip in &track.clips {
                max_clip = max_clip.max(clip.id.0);
            }
        }
        self.next_track_id = max_track + 1;
        self.next_clip_id = max_clip + 1;

        let mut seen_tracks = HashSet::new();
        let mut seen_clips = HashSet::new();
        for row in 0..self.tracks.len() {
            let current = self.tracks[row].id;
            if !current.is_valid() || !seen_tracks.insert(current) {
                let id = self.allocate_track_id();
                self.tracks[row].id = id;
                seen_tracks.insert(id);
            }
            for index in 0..self.tracks[row].clips.len() {
                let clip_id = self.tracks[row].clips[index].id;
                if !clip_id.is_valid() || !seen_clips.insert(clip_id) {
                    let id = self.allocate_clip_id();
                    self.tracks[row].clips[index].id = id;
                    seen_clips.insert(id);
                }
            }
        }
    }

    pub fn track_index(&self, id: TrackId) -> Option<usize> {
        id.is_valid()
            .then(|| self.tracks.iter().position(|track| track.id == id))
            .flatten()
    }

    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.track_index(id).map(|row| &self.tracks[row])
    }

    pub fn track_mut(&mut self, id: TrackId) -> Option<&mut Track> {
        self.track_index(id).map(|row| &mut self.tracks[row])
    }

    pub fn add_track(&mut self, name: String) -> TrackId {
        let id = self.allocate_track_id();
        let mut track = Track::new(name, self.tracks.len());
        track.id = id;
        self.tracks.push(track);
        id
    }

    pub fn remove_track(&mut self, id: TrackId) -> Option<Track> {
        let row = self.track_index(id)?;
        Some(self.tracks.remove(row))
    }

    /// Moves the track at `from` so it ends up at `to` (clamped to the last row).
    pub fn reorder_track(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tracks.len() || self.tracks.len() < 2 {
            return false;
        }
        let to = to.min(self.tracks.len() - 1);
        if from == to {
            return false;
        }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        true
    }

    pub fn clip_location(&self, id: ClipId) -> Option<(usize, usize)> {
        if !id.is_valid() {
            return None;
        }
        for (row, track) in self.tracks.iter().enumerate() {
            if let Some(index) = track.clips.iter().position(|clip| clip.id == id) {
                return Some((row, index));
            }
        }
        None
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        let (row, index) = self.clip_location(id)?;
        Some(&self.tracks[row].clips[index])
    }

    pub fn clip_mut(&mut self, id: ClipId) -> Option<&mut Clip> {
        let (row, index) = self.clip_location(id)?;
        Some(&mut self.tracks[row].clips[index])
    }

    pub fn insert_clip(&mut self, track_id: TrackId, mut clip: Clip) -> Option<ClipId> {
        let row = self.track_index(track_id)?;
        if !clip.id.is_valid() || self.clip_location(clip.id).is_some() {
            clip.id = self.allocate_clip_id();
        }
        let id = clip.id;
        self.tracks[row].clips.push(clip);
        Some(id)
    }

    pub fn remove_clip(&mut self, id: ClipId) -> Option<Clip> {
        let (row, index) = self.clip_location(id)?;
        Some(self.tracks[row].clips.remove(index))
    }

    pub fn clip_at_row(&self, row: usize, frame: usize) -> Option<ClipId> {
        self.tracks
            .get(row)?
            .clips
            .iter()
            .rev()
            .find(|clip| clip.start <= frame && frame < clip.end())
            .map(|clip| clip.id)
    }

    pub fn clip_at(&self, track_id: TrackId, frame: usize) -> Option<ClipId> {
        let row = self.track_index(track_id)?;
        self.clip_at_row(row, frame)
    }

    pub fn split_clip(&mut self, id: ClipId, frame: usize) -> Option<(ClipId, Clip)> {
        let (row, index) = self.clip_location(id)?;
        let right = self.tracks[row].clips[index].split(frame)?;
        let mut right = right;
        right.id = self.allocate_clip_id();
        let right_id = right.id;
        self.tracks[row].clips.insert(index + 1, right.clone());
        Some((right_id, right))
    }

    pub fn solo_active(&self) -> bool {
        self.tracks.iter().any(|track| track.solo)
    }

    pub fn end(&self) -> usize {
        self.tracks
            .iter()
            .flat_map(|t| &t.clips)
            .map(Clip::end)
            .max()
            .unwrap_or(0)
    }

    pub fn validate_layout(&self) -> bool {
        (MIN_BPM..=MAX_BPM).contains(&self.bpm)
            && self
                .loop_range
                .is_none_or(|[start, end]| start < end && end <= MAX_FRAMES)
            && self.dynamics.valid()
            && self.anchor <= MAX_FRAMES
            && self.tracks.iter().all(|track| {
                (0.0..=10.0).contains(&track.gain)
                    && (-1.0..=1.0).contains(&track.pan)
                    && track.effects.valid()
                    && track.plugins.len() <= 8
                    && track.plugins.iter().all(VstEffect::valid)
                    && track.clips.iter().all(|clip| {
                        clip.length > 0
                            && clip.transients.len() <= 100_000
                            && clip
                                .transients
                                .iter()
                                .all(|&position| position < clip.length)
                            && clip.transients.windows(2).all(|pair| pair[0] < pair[1])
                            && clip.stretch.as_ref().is_none_or(|source| {
                                source.length > 0
                                    && valid_warp(&source.warp, source.length, clip.length)
                                    && (-12.0..=12.0).contains(&source.semitones)
                                    && source
                                        .offset
                                        .checked_add(source.length)
                                        .is_some_and(|end| end <= MAX_FRAMES)
                            })
                            && clip.effects.valid()
                            && clip.range_fades.iter().all(RangeFade::valid)
                            && clip.fade_in <= clip.length
                            && clip.fade_out <= clip.length
                            && clip
                                .start
                                .checked_add(clip.length)
                                .is_some_and(|end| end <= MAX_FRAMES)
                            && clip
                                .offset
                                .checked_add(clip.length)
                                .is_some_and(|end| end <= MAX_FRAMES)
                    })
            })
    }

    pub fn validate(&self, audio: &Library) -> bool {
        self.validate_layout()
            && self.pattern.valid(audio)
            && self
                .tracks
                .iter()
                .flat_map(|track| &track.clips)
                .all(|clip| {
                    if clip.stretch.as_ref().is_some_and(|source| {
                        !audio.get(&source.path).is_some_and(|audio| {
                            source
                                .offset
                                .checked_add(source.length)
                                .is_some_and(|end| end <= audio.len())
                        })
                    }) {
                        return false;
                    }
                    (clip.effects.silent && clip.path == std::path::Path::new(GENERATED_SILENCE))
                        || audio
                            .get(&clip.path)
                            .is_some_and(|source| clip.offset + clip.length <= source.len())
                })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_pyramid_matches_exact_samples_at_multiple_scales() {
        let frames = (0..4099)
            .map(|i| [(i % 31) as f32, -((i % 23) as f32)])
            .collect();
        let audio = Audio::new(frames);
        for (start, end) in [(0, 4099), (3, 4098), (256, 4096), (901, 3101), (1024, 1025)] {
            let expected = Peaks::scan(&audio.read_range(start..end).unwrap());
            let found = audio.extrema(start, end);
            assert_eq!(found.min, expected.min);
            assert_eq!(found.max, expected.max);
        }
    }

    #[test]
    fn ensure_ids_assigns_unique_identifiers_and_preserves_backward_compat() {
        let legacy_json = r#"{
            "bpm": 120.0,
            "anchor": 0,
            "tracks": [{
                "name": "Kick",
                "color": [92, 130, 195],
                "waveform": [30, 65, 110],
                "gain": 1.0,
                "mute": false,
                "solo": false,
                "clips": [{"path": "kick.wav", "start": 0, "offset": 0, "length": 100}]
            }]
        }"#;
        let mut session: Session = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(session.tracks[0].id, TrackId::NONE);
        assert_eq!(session.tracks[0].clips[0].id, ClipId::NONE);

        session.ensure_ids();
        let tid = session.tracks[0].id;
        let cid = session.tracks[0].clips[0].id;
        assert!(tid.is_valid());
        assert!(cid.is_valid());
        assert_eq!(session.track_index(tid), Some(0));
        assert_eq!(session.clip_location(cid), Some((0, 0)));

        let (right_id, _) = session.split_clip(cid, 40).unwrap();
        assert_ne!(right_id, cid);
        assert_eq!(session.clip(cid).unwrap().length, 40);
        assert_eq!(session.clip(right_id).unwrap().start, 40);
        assert_eq!(session.clip(right_id).unwrap().length, 60);
    }

    #[test]
    fn legacy_clips_default_fades_to_zero_and_reorder_keeps_ids() {
        let legacy_json = r#"{
            "bpm": 120.0,
            "anchor": 0,
            "tracks": [
                {"name": "A", "color": [1,2,3], "waveform": [1,2,3], "gain": 1.0, "mute": false, "solo": false,
                 "clips": [{"path": "a.wav", "start": 0, "offset": 0, "length": 100}]},
                {"name": "B", "color": [1,2,3], "waveform": [1,2,3], "gain": 1.0, "mute": false, "solo": false, "clips": []}
            ]
        }"#;
        let mut session: Session = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(session.tracks[0].clips[0].fade_in, 0);
        assert_eq!(session.tracks[0].clips[0].fade_out, 0);
        session.ensure_ids();
        let (a, b) = (session.tracks[0].id, session.tracks[1].id);
        assert!(session.reorder_track(0, 1));
        assert_eq!(session.tracks[0].id, b);
        assert_eq!(session.tracks[1].id, a);
        assert_eq!(
            session.clip_location(session.tracks[1].clips[0].id),
            Some((1, 0))
        );
    }
}
