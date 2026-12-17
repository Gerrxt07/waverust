use std::{hint::black_box, time::Instant};
use waverust_core::SAMPLE_RATE;
use waverust_dsp::{detect, spectral::Spectral};

fn main() {
    let period = SAMPLE_RATE as usize / 2;
    let offset = SAMPLE_RATE as usize / 5;
    let mut frames = vec![[0.0; 2]; SAMPLE_RATE as usize * 16];
    for start in (offset..frames.len()).step_by(period) {
        for (i, frame) in frames[start..].iter_mut().take(400).enumerate() {
            *frame = [(i as f32 * 0.17).cos() * (1.0 - i as f32 / 400.0); 2];
        }
    }
    let started = Instant::now();
    let tempo = detect(black_box(&frames)).expect("synthetic 120 BPM click track");
    let baseline = started.elapsed();
    let started = Instant::now();
    let onsets = Spectral::default().onset_candidates(black_box(&frames));
    let spectral = started.elapsed();
    let matched = onsets
        .iter()
        .filter(|&&frame| {
            let phase = frame.abs_diff(offset) % period;
            phase.min(period - phase) <= SAMPLE_RATE as usize / 50
        })
        .count();
    println!(
        "Existing tempo estimator: {baseline:?}, {tempo:?}; spectral flux: {spectral:?}, {matched}/{} candidates within 20 ms of click grid",
        onsets.len()
    );
}
