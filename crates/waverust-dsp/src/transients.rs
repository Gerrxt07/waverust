//! Bounded onset detection for editing anchors and kick triggering.
use std::io;
use std::ops::Range;
use waverust_core::{Audio, Frame, SAMPLE_RATE};

pub fn detect(
    audio: &Audio,
    range: Range<usize>,
    kick_only: bool,
    threshold: f32,
    distance_ms: usize,
) -> io::Result<Vec<usize>> {
    detect_controlled(audio, range, kick_only, threshold, distance_ms, |_, _| {
        Ok(())
    })
}

pub fn detect_controlled(
    audio: &Audio,
    range: Range<usize>,
    kick_only: bool,
    threshold: f32,
    distance_ms: usize,
    mut progress: impl FnMut(usize, usize) -> io::Result<()>,
) -> io::Result<Vec<usize>> {
    if range.start >= range.end || range.end > audio.len() || !(0.01..=1.0).contains(&threshold) {
        return Err(io::Error::other(
            "Invalid transient analysis range or threshold",
        ));
    }
    const HOP: usize = 120;
    let mut buffer = [[0.0; 2]; HOP];
    let mut previous = 0.0_f32;
    let mut low: Frame = [0.0; 2];
    let alpha = 1.0 - (-std::f32::consts::TAU * 160.0 / SAMPLE_RATE as f32).exp();
    let mut onsets = Vec::with_capacity(range.len().div_ceil(HOP));
    for from in (range.start..range.end).step_by(HOP) {
        if (from - range.start).is_multiple_of(HOP * 128) {
            progress(from - range.start, range.len())?;
        }
        let count = HOP.min(range.end - from);
        audio.read_into(from, &mut buffer[..count])?;
        let mut energy = 0.0;
        for frame in &buffer[..count] {
            for channel in 0..2 {
                low[channel] += alpha * (frame[channel] - low[channel]);
                let value = if kick_only {
                    low[channel]
                } else {
                    frame[channel]
                };
                energy += value * value;
            }
        }
        let rms = (energy / (2 * count) as f32).sqrt();
        onsets.push((rms - previous).max(0.0));
        previous = rms;
    }
    progress(range.len(), range.len())?;
    let peak = onsets.iter().copied().fold(0.0_f32, f32::max);
    if peak < 0.0001 {
        return Ok(Vec::new());
    }
    let distance = distance_ms.clamp(10, 2000) * SAMPLE_RATE as usize / 1000;
    let mut found = Vec::new();
    let mut last_strength = 0.0;
    for (index, &value) in onsets.iter().enumerate() {
        if value < peak * threshold
            || (index > 0 && value <= onsets[index - 1])
            || onsets.get(index + 1).is_some_and(|next| value < *next)
        {
            continue;
        }
        let position = index * HOP;
        if found.last().is_some_and(|last| position - last < distance) {
            if value > last_strength {
                *found.last_mut().unwrap() = position;
                last_strength = value;
            }
        } else {
            if found.len() >= 100000 {
                return Err(io::Error::other(
                    "Too many transients; increase threshold or minimum distance",
                ));
            }
            found.push(position);
            last_strength = value;
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_known_hits_and_rejects_silence() {
        let mut frames = vec![[0.0; 2]; 48000];
        for start in [2400, 14400, 26400, 38400] {
            frames[start..start + 120].fill([0.6; 2]);
        }
        assert_eq!(
            detect(&Audio::new(frames), 0..48000, false, 0.2, 80).unwrap(),
            [2400, 14400, 26400, 38400]
        );
        assert!(
            detect(&Audio::new(vec![[0.0; 2]; 48000]), 0..48000, true, 0.2, 100)
                .unwrap()
                .is_empty()
        );
    }
}
