pub const SAMPLE_RATE: u32 = 48_000;
pub type Frame = [f32; 2];
const HOP: usize = 120;
pub const MIN_BPM: f64 = 60.0;
pub const MAX_BPM: f64 = 200.0;
const HOPS_PER_MINUTE: f64 = SAMPLE_RATE as f64 * 60.0 / HOP as f64;
const ANALYSIS_HOPS: usize = SAMPLE_RATE as usize * 120 / HOP;

#[derive(Clone, Copy, Debug)]
pub struct Tempo {
    pub bpm: f64,
    pub first_beat: usize,
}

pub fn detect(frames: &[Frame]) -> Option<Tempo> {
    let mut previous = 0.0_f32;
    let onset: Vec<_> = frames
        .as_chunks::<HOP>()
        .0
        .iter()
        .take(ANALYSIS_HOPS)
        .map(|block| {
            let energy =
                (block.iter().map(|[l, r]| l * l + r * r).sum::<f32>() / HOP as f32).sqrt();
            let rise = (energy - previous).max(0.0);
            previous = energy;
            rise
        })
        .collect();
    if let Some(tempo) = detect_period(&onset) {
        return Some(tempo);
    }

    // Long intros, breakdowns, and other sections can obscure a stable pulse
    // elsewhere in the analyzed portion.
    const SECTION: usize = 24 * SAMPLE_RATE as usize / HOP;
    if onset.len() <= SECTION {
        return None;
    }
    onset
        .chunks(SECTION)
        .enumerate()
        .find_map(|(index, section)| {
            let mut tempo = detect_period(section)?;
            let offset = index * SECTION * HOP;
            tempo.first_beat = ((tempo.first_beat + offset) as f64)
                .rem_euclid(beat_frames(tempo.bpm))
                .round() as usize;
            Some(tempo)
        })
}

fn detect_period(onset: &[f32]) -> Option<Tempo> {
    if onset.len() < 4 * SAMPLE_RATE as usize / HOP {
        return None;
    }
    let mut sum = 0.0_f32;
    const COARSE_WIDTH: usize = 7;
    // Allow a few milliseconds of timing variation for the coarse match.
    // The fine fit below still uses the original, unsmoothed transients.
    let mut coarse: Vec<_> = onset
        .iter()
        .enumerate()
        .map(|(index, value)| {
            sum += value;
            if index >= COARSE_WIDTH {
                sum -= onset[index - COARSE_WIDTH];
            }
            sum.max(0.0)
        })
        .collect();
    let mean = coarse.iter().sum::<f32>() / coarse.len() as f32;
    coarse.iter_mut().for_each(|value| *value -= mean);
    let power = coarse.iter().map(|value| value * value).sum::<f32>();
    if power < 0.00001 {
        return None;
    }
    let min_lag = HOPS_PER_MINUTE / MAX_BPM;
    let max_lag = HOPS_PER_MINUTE / MIN_BPM;
    let (lag, strength) = (min_lag.ceil() as usize..=max_lag.floor() as usize)
        .map(|lag| {
            let score = coarse[lag..]
                .iter()
                .zip(&coarse)
                .map(|(a, b)| a * b)
                .sum::<f32>()
                / power;
            (lag, score)
        })
        .max_by(|a, b| {
            // Prefer a usable beat period when a subdivision or multiple scores similarly.
            let weighted = |(lag, score): (usize, f32)| {
                let bpm = HOPS_PER_MINUTE / lag as f64;
                score * (1.0 - (bpm / 125.0).log2().abs() as f32 * 0.12)
            };
            weighted(*a).total_cmp(&weighted(*b))
        })?;
    if strength < 0.14 {
        return None;
    }

    // The integer lag locates the pulse. Fit its phase over the whole passage
    // so two close tempos can be distinguished by their accumulated drift.
    let cutoff = onset.iter().copied().fold(0.0, f32::max) * 0.045;
    let peaks: Vec<_> = onset
        .windows(3)
        .enumerate()
        .filter_map(|(index, values)| {
            let [left, middle, right] = [values[0], values[1], values[2]];
            if middle < cutoff || middle <= left || middle < right {
                return None;
            }
            let offset = 0.5 * (left - right) / (left - 2.0 * middle + right);
            Some((
                (index + 1) as f64 + f64::from(offset),
                f64::from(middle.sqrt()),
            ))
        })
        .collect();
    if peaks.len() < 4 {
        return None;
    }
    let phase_at = |period: f64| {
        let scale = std::f64::consts::TAU / period;
        peaks
            .iter()
            .fold((0.0_f64, 0.0_f64), |(sum_x, sum_y), (position, weight)| {
                let (y, x) = (position * scale).sin_cos();
                (sum_x + x * weight, sum_y + y * weight)
            })
    };
    let strength_at = |period| {
        let (x, y) = phase_at(period);
        x * x + y * y
    };
    let left = (lag as f64 - 1.5).max(min_lag);
    let right = (lag as f64 + 1.5).min(max_lag);
    let step = (right - left) / 160.0;
    let best = (0..=160)
        .map(|i| left + f64::from(i) * step)
        .map(|period| (period, strength_at(period)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let before = strength_at(best - step);
    let center = strength_at(best);
    let after = strength_at(best + step);
    let curvature = before - 2.0 * center + after;
    let correction = if curvature < 0.0 {
        (0.5 * (before - after) / curvature).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let period = (best + correction * step).clamp(left, right);
    let (x, y) = phase_at(period);
    let weight: f64 = peaks.iter().map(|(_, weight)| weight).sum();
    if x.hypot(y) < weight * 0.2 {
        return None;
    }
    let phase = (y.atan2(x) / std::f64::consts::TAU * period).rem_euclid(period);
    Some(Tempo {
        bpm: HOPS_PER_MINUTE / period,
        first_beat: (phase * HOP as f64).round() as usize,
    })
}

pub fn beat_frames(bpm: f64) -> f64 {
    f64::from(SAMPLE_RATE) * 60.0 / bpm
}

pub fn snap(frame: usize, bpm: f64, anchor: usize) -> usize {
    let beat = beat_frames(bpm);
    (anchor as f64 + ((frame as f64 - anchor as f64) / beat).round() * beat).max(0.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locates_offset_beat() {
        let mut frames = vec![[0.0; 2]; SAMPLE_RATE as usize * 8];
        for start in (4_800..frames.len() - HOP).step_by(24_000) {
            frames[start..start + HOP].fill([0.75; 2]);
        }
        let tempo = detect(&frames).unwrap();
        assert!((tempo.bpm - 120.0).abs() < 0.001);
        assert_eq!(tempo.first_beat, 4_800);
        assert_eq!(snap(27_000, tempo.bpm, tempo.first_beat), 28_800);
    }

    #[test]
    fn silence_has_no_estimate() {
        assert!(detect(&vec![[0.0; 2]; SAMPLE_RATE as usize * 5]).is_none());
    }
    #[test]
    fn distinguishes_close_fast_tempos_and_stays_aligned() {
        for expected in [166.52, 166.67] {
            let step = beat_frames(expected);
            let start = 6_000;
            let mut frames = vec![[0.0; 2]; SAMPLE_RATE as usize * 35];
            for index in 0..96 {
                let at = start + (index as f64 * step).round() as usize;
                if at + HOP >= frames.len() {
                    break;
                }
                let amp = if index % 4 == 0 { 0.75 } else { 0.55 };
                frames[at..at + HOP].fill([amp; 2]);
            }
            let tempo = detect(&frames).unwrap();
            assert!((tempo.bpm - expected).abs() < 0.02, "{}", tempo.bpm);
            let beat = start + (80.0 * step).round() as usize;
            assert!(snap(beat, tempo.bpm, tempo.first_beat).abs_diff(beat) <= HOP);
        }
    }
    #[test]
    fn locates_a_steady_section_after_an_irregular_intro() {
        let intro = SAMPLE_RATE as usize * 24;
        let mut frames = vec![[0.0; 2]; intro + SAMPLE_RATE as usize * 24];
        let mut random = 17_u32;
        for chunk in frames[..intro].as_chunks_mut::<HOP>().0 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if random.is_multiple_of(7) {
                chunk.fill([0.85; 2]);
            }
        }
        let expected = 166.52;
        let step = beat_frames(expected);
        let start = intro + 4_090;
        for beat in 0..65 {
            let at = start + (beat as f64 * step).round() as usize;
            frames[at..at + HOP].fill([0.4; 2]);
        }
        let tempo = detect(&frames).unwrap();
        assert!((tempo.bpm - expected).abs() < 0.04, "{}", tempo.bpm);
        assert!(snap(start, tempo.bpm, tempo.first_beat).abs_diff(start) < HOP * 2);
    }
}
