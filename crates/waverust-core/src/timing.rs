use std::path::Path;

pub const SAMPLE_RATE: u32 = 48_000;
pub type Frame = [f32; 2];
pub const MIN_BPM: f64 = 60.0;
pub const MAX_BPM: f64 = 200.0;

pub fn beat_frames(bpm: f64) -> f64 {
    f64::from(SAMPLE_RATE) * 60.0 / bpm
}

pub fn snap(frame: usize, bpm: f64, anchor: usize) -> usize {
    let beat = beat_frames(bpm);
    (anchor as f64 + ((frame as f64 - anchor as f64) / beat).round() * beat).max(0.0) as usize
}

pub fn display_name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
