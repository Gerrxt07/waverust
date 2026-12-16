pub const SAMPLE_RATE: u32 = 48_000;
pub type Frame = [f32; 2];
const HOP: usize = 480;

#[derive(Clone, Copy, Debug)]
pub struct Tempo {
    pub bpm: f64,
    pub first_beat: usize,
}

pub fn detect(frames: &[Frame]) -> Option<Tempo> {
    let energy: Vec<_> = frames
        .as_chunks::<HOP>()
        .0
        .iter()
        .take(9_000)
        .map(|block| (block.iter().map(|[l, r]| l * l + r * r).sum::<f32>() / HOP as f32).sqrt())
        .collect();
    if energy.len() < 400 {
        return None;
    }
    let onset: Vec<_> = energy
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).max(0.0))
        .collect();
    let power = onset.iter().map(|x| x * x).sum::<f32>();
    if power < 0.00001 {
        return None;
    }
    let (lag, strength) = (33..=100)
        .map(|lag| {
            let score = onset[lag..]
                .iter()
                .zip(&onset)
                .map(|(a, b)| a * b)
                .sum::<f32>()
                / power;
            (lag, score)
        })
        .max_by(|a, b| {
            let weighted =
                |(lag, score): (usize, f32)| score * (1.0 - (lag as f32 - 48.0).abs() * 0.004);
            weighted(*a).total_cmp(&weighted(*b))
        })?;
    if strength < 0.14 {
        return None;
    }
    let phase = (0..lag).max_by(|&a, &b| {
        let sum = |phase| onset.iter().skip(phase).step_by(lag).sum::<f32>();
        sum(a).total_cmp(&sum(b))
    })?;
    Some(Tempo {
        bpm: 6_000.0 / lag as f64,
        first_beat: (phase + 1) % lag * HOP,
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
        assert_eq!(tempo.bpm, 120.0);
        assert_eq!(tempo.first_beat, 4_800);
        assert_eq!(snap(27_000, tempo.bpm, tempo.first_beat), 28_800);
    }

    #[test]
    fn silence_has_no_estimate() {
        assert!(detect(&vec![[0.0; 2]; SAMPLE_RATE as usize * 5]).is_none());
    }
}
