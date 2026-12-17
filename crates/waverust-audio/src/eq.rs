use waverust_core::{Frame, SAMPLE_RATE};

pub const RADIUS: usize = 128;

/// Symmetric FIR bands keep the same response when playback starts at any frame.
pub struct Eq([f32; RADIUS + 1]);

impl Eq {
    pub fn new(db: [f32; 3]) -> Option<Self> {
        if db == [0.0; 3] {
            return None;
        }
        let [low, mid, high] = db.map(|db| 10.0_f32.powf(db / 20.0));
        let low_pass = |hz: f32| {
            let cutoff = hz / SAMPLE_RATE as f32;
            let mut taps = [0.0; RADIUS + 1];
            for (index, tap) in taps.iter_mut().enumerate() {
                let angle = std::f32::consts::PI * index as f32;
                let window = 0.5 + 0.5 * (angle / RADIUS as f32).cos();
                *tap = if index == 0 {
                    2.0 * cutoff
                } else {
                    (2.0 * cutoff * angle).sin() / angle * window
                };
            }
            let scale = taps[0] + 2.0 * taps[1..].iter().sum::<f32>();
            taps.map(|tap| tap / scale)
        };
        let bass = low_pass(250.0);
        let treble = low_pass(2500.0);
        let mut taps = std::array::from_fn(|i| (low - mid) * bass[i] + (mid - high) * treble[i]);
        taps[0] += high;
        Some(Self(taps))
    }

    pub fn process(&self, context: &[Frame], output: &mut [Frame]) {
        for (window, frame) in context.windows(2 * RADIUS + 1).zip(output) {
            *frame = window[RADIUS].map(|sample| sample * self.0[0]);
            for (offset, gain) in self.0.iter().enumerate().skip(1) {
                for (channel, sample) in frame.iter_mut().enumerate() {
                    *sample += gain
                        * (window[RADIUS - offset][channel] + window[RADIUS + offset][channel]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_band_boosts_its_range_and_flat_eq_bypasses() {
        assert!(Eq::new([0.0; 3]).is_none());
        let frequencies = [60.0, 1000.0, 8000.0];
        for band in 0..3 {
            let mut db = [0.0; 3];
            db[band] = 12.0;
            let eq = Eq::new(db).unwrap();
            for (index, frequency) in frequencies.into_iter().enumerate() {
                let input: Vec<_> = (0..4096 + 2 * RADIUS)
                    .map(|n| {
                        let phase =
                            std::f32::consts::TAU * n as f32 * frequency / SAMPLE_RATE as f32;
                        let value = phase.sin() * 0.1;
                        [value, -value]
                    })
                    .collect();
                let mut out = vec![[0.0; 2]; 4096];
                eq.process(&input, &mut out);
                let peak = out.iter().map(|frame| frame[0].abs()).fold(0.0, f32::max);
                if band == index {
                    assert!(peak > 0.30, "{band} at {frequency} Hz: {peak}");
                } else {
                    assert!(peak < 0.20, "{band} at {frequency} Hz: {peak}");
                }
                assert!(out.iter().all(|[l, r]| (l + r).abs() < 0.00001));
            }
        }
    }
}
