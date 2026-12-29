pub mod spectral;
pub mod tempo;

pub use tempo::{Tempo, detect};
pub use waverust_core::{Frame, MAX_BPM, MIN_BPM, SAMPLE_RATE, beat_frames, snap};

/// Non-destructive audio processing interface for time-domain frame buffers.
pub trait Processor: Send {
    fn process(&mut self, frames: &mut [Frame]);
}

pub mod stretch;
pub mod transients;
