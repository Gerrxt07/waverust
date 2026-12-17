use std::io;
use std::ops::Range;
use waverust_core::{Audio, Frame};

/// Render a fixed-duration stereo stream using waveform-aligned overlap-add.
/// Both channels share each alignment so their stereo phase stays intact.
pub fn render<E: From<io::Error>>(
    audio: &Audio,
    source: Range<usize>,
    length: usize,
    pitch: f64,
    mut emit: impl FnMut(&[Frame]) -> Result<(), E>,
) -> Result<(), E> {
    if source.is_empty() || source.end > audio.len() || length == 0 || !(0.5..=2.0).contains(&pitch)
    {
        return Err(io::Error::other("Invalid stretch parameters").into());
    }
    let hop = 1024.min((length.min(source.len()) / 4).max(1));
    let search = 384.min(hop / 2);
    let grain_span = ((2 * hop - 1) as f64 * pitch).ceil() as usize + 1;
    let mut previous = vec![[0.0; 2]; hop];
    let mut grain = vec![[0.0; 2]; 2 * hop];
    let mut input = Vec::new();
    let mut overlap = vec![[0.0; 2]; hop];
    const RADIUS: usize = 12;
    let taps: Vec<_> = (0..2 * hop)
        .map(|index| {
            let at = index as f64 * pitch;
            let fraction = at.fract();
            let cutoff = 1.0 / pitch.max(1.0);
            let mut weights = [0.0; 2 * RADIUS + 1];
            for (index, weight) in weights.iter_mut().enumerate() {
                let x = index as f64 - RADIUS as f64 - fraction;
                let angle = std::f64::consts::PI * x * cutoff;
                let sinc = if angle.abs() < 1e-10 {
                    1.0
                } else {
                    angle.sin() / angle
                };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * x / (RADIUS + 1) as f64).cos();
                *weight = (sinc * window) as f32;
            }
            let scale = weights.iter().sum::<f32>();
            (at as usize, weights.map(|weight| weight / scale))
        })
        .collect();
    for at in (0..length).step_by(hop) {
        let tail = (length - at).min(2 * hop);
        let source_span = ((tail - 1) as f64 * pitch).ceil() as usize + 1;
        let last = source.len().saturating_sub(source_span);
        let last_output = length - tail;
        let nominal = if last_output == 0 {
            0
        } else {
            (at as f64 * last as f64 / last_output as f64).round() as usize
        };
        let radius = if at == 0 || at + tail == length {
            0
        } else {
            search
        };
        let lo = nominal.saturating_sub(radius);
        let hi = (nominal + radius).min(last);
        let from = lo.saturating_sub(RADIUS);
        let to = (hi + grain_span + RADIUS).min(source.len());
        input.resize(to - from, [0.0; 2]);
        audio.read_into(source.start + from, &mut input)?;
        let get = |index: isize| input[(index.max(0) as usize).min(source.len() - 1) - from];
        let mut best = nominal;
        let mut best_score = f32::NEG_INFINITY;
        for candidate in (lo..=hi).step_by(4).chain(std::iter::once(nominal)) {
            if lo == hi {
                break;
            }
            let mut dot = 0.0;
            let mut energy = 0.0;
            for index in (0..hop).step_by(8) {
                let sample = get((candidate + taps[index].0) as isize);
                for (value, reference) in sample.into_iter().zip(previous[index]) {
                    dot += value * reference;
                    energy += value * value;
                }
            }
            let score = dot / (energy + 1e-12).sqrt();
            if score > best_score
                || (score == best_score && candidate.abs_diff(nominal) < best.abs_diff(nominal))
            {
                best = candidate;
                best_score = score;
            }
        }
        for (frame, (offset, weights)) in grain.iter_mut().zip(&taps) {
            *frame = [0.0; 2];
            for (index, weight) in weights.iter().enumerate() {
                let sample = get((best + offset + index) as isize - RADIUS as isize);
                for channel in 0..2 {
                    frame[channel] += weight * sample[channel];
                }
            }
        }
        for index in 0..hop {
            let blend = if at == 0 {
                1.0
            } else {
                index as f32 / hop as f32
            };
            for channel in 0..2 {
                overlap[index][channel] =
                    previous[index][channel] * (1.0 - blend) + grain[index][channel] * blend;
            }
        }
        emit(&overlap[..hop.min(length - at)])?;
        previous.copy_from_slice(&grain[hop..]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::SAMPLE_RATE;

    #[test]
    fn pitch_and_length_are_independent() -> io::Result<()> {
        let rate = SAMPLE_RATE as f32;
        let source = Audio::new(
            (0..SAMPLE_RATE)
                .map(|i| {
                    let tone = (std::f32::consts::TAU * 440.0 * i as f32 / rate).sin() * 0.5;
                    [tone, -tone]
                })
                .collect(),
        );
        for (seconds, pitch) in [(0.8, 1.0), (1.3, 1.0), (1.0, 0.5), (1.0, 2.0), (1.1, 1.25)] {
            let mut out = Vec::new();
            let length = (seconds * rate) as usize;
            render(&source, 0..source.len(), length, pitch, |frames| {
                out.extend_from_slice(frames);
                Ok::<(), io::Error>(())
            })?;
            assert_eq!(out.len(), length);
            let section = &out[4096..length - 4096];
            let crossings = section
                .windows(2)
                .filter(|pair| pair[0][0] <= 0.0 && pair[1][0] > 0.0)
                .count();
            let frequency = crossings as f32 * rate / section.len() as f32;
            assert!(
                (frequency - 440.0 * pitch as f32).abs() < 4.0,
                "{seconds}s ×{pitch}: {frequency} Hz"
            );
            assert!(out.iter().all(|[l, r]| (l + r).abs() < 0.00001));
        }
        Ok(())
    }
}
