use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::sync::Arc;
use waverust_core::{Frame, model::SPECTRAL_WINDOW as N};

const HOP: usize = N / 2;

pub struct Spectral {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    window: [f32; N],
}

impl Default for Spectral {
    fn default() -> Self {
        let mut planner = FftPlanner::new();
        Self {
            forward: planner.plan_fft_forward(N),
            inverse: planner.plan_fft_inverse(N),
            window: std::array::from_fn(|i| (std::f32::consts::PI * i as f32 / N as f32).sin()),
        }
    }
}

impl Spectral {
    /// One spectrum from a stereo source window. Averaging power preserves antiphase signals.
    pub fn magnitude_db(&self, frames: &[Frame]) -> [f32; N / 2 + 1] {
        let left = self.analyze(frames, 0, 0);
        let right = self.analyze(frames, 0, 1);
        let coherent_gain: f32 = self.window.iter().sum();
        std::array::from_fn(|bin| {
            let compensation = if bin == 0 || bin == N / 2 { 1.0 } else { 2.0 };
            let amplitude = ((left[bin].norm_sqr() + right[bin].norm_sqr()) * 0.5).sqrt()
                * compensation
                / coherent_gain;
            (20.0 * amplitude.max(1e-6).log10()).clamp(-120.0, 0.0)
        })
    }

    /// Mean stereo power spectrum of a noise-only selection.
    pub fn profile(&self, frames: &[Frame]) -> Vec<f32> {
        let mut power = vec![0.0; N / 2 + 1];
        let mut count = 0;
        for start in (0..frames.len()).step_by(HOP) {
            for channel in 0..2 {
                let bins = self.analyze(frames, start as isize, channel);
                for (power, bin) in power.iter_mut().zip(bins) {
                    *power += bin.norm_sqr();
                }
                count += 1;
            }
        }
        for bin in &mut power {
            *bin /= count.max(1) as f32;
        }
        power
    }

    /// Render a source range with weighted overlap-add. Windows stay aligned across block boundaries.
    pub fn reduce(
        &self,
        source: &[Frame],
        start: usize,
        output: &mut [Frame],
        profile: &[f32],
        strength: f32,
    ) {
        if profile.len() != N / 2 + 1 || strength <= 0.0 {
            output.copy_from_slice(&source[start..start + output.len()]);
            return;
        }
        output.fill([0.0; 2]);
        let first = (start / HOP) as isize * HOP as isize - HOP as isize;
        let end = (start + output.len()) as isize;
        for window_start in (first..end).step_by(HOP) {
            for channel in [0, 1] {
                let mut bins = self.analyze(source, window_start, channel);
                for (i, bin) in bins.iter_mut().enumerate() {
                    let noise = profile[i.min(N - i)];
                    let power = bin.norm_sqr();
                    let gain = (1.0 - strength * noise / (power + 1e-12)).clamp(0.2, 1.0);
                    *bin *= gain;
                }
                self.inverse.process(&mut bins);
                let from = window_start.max(start as isize);
                let to = end.min(window_start + N as isize);
                for index in from..to {
                    let i = (index - window_start) as usize;
                    output[index as usize - start][channel] +=
                        bins[i].re * self.window[i] / N as f32;
                }
            }
        }
    }

    /// Positive spectral flux with a local peak test. Used to evaluate onset timing.
    pub fn onset_candidates(&self, frames: &[Frame]) -> Vec<usize> {
        let mut previous = [0.0; N / 2 + 1];
        let mut flux = Vec::new();
        for start in (0..frames.len()).step_by(HOP) {
            let left = self.analyze(frames, start as isize - HOP as isize, 0);
            let right = self.analyze(frames, start as isize - HOP as isize, 1);
            let mut energy = 0.0;
            for (i, last) in previous.iter_mut().enumerate() {
                let current = left[i].norm() + right[i].norm();
                energy += (current - *last).max(0.0);
                *last = current;
            }
            flux.push(energy);
        }
        let threshold = flux.iter().copied().fold(0.0, f32::max) * 0.15;
        flux.windows(3)
            .enumerate()
            .filter_map(|(i, window)| {
                (window[1] > threshold && window[1] >= window[0] && window[1] > window[2])
                    .then_some((i + 1) * HOP)
            })
            .collect()
    }

    fn analyze(&self, source: &[Frame], start: isize, channel: usize) -> [Complex32; N] {
        let mut bins = std::array::from_fn(|i| {
            let frame = source
                .get((start + i as isize) as usize)
                .map_or(0.0, |frame| frame[channel]);
            Complex32::new(frame * self.window[i], 0.0)
        });
        self.forward.process(&mut bins);
        bins
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_finds_bin_for_antiphase_stereo_tone() {
        let frames: Vec<_> = (0..N)
            .map(|i| {
                let tone = (std::f32::consts::TAU * 32.0 * i as f32 / N as f32).sin() * 0.5;
                [tone, -tone]
            })
            .collect();
        let fft = Spectral::default();
        let db = fft.magnitude_db(&frames);
        let (bin, peak) = db
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        assert_eq!(bin, 32);
        assert!((*peak + 6.0206).abs() < 0.01);
        assert!(
            fft.magnitude_db(&[[0.0; 2]; N])
                .iter()
                .all(|bin| *bin == -120.0)
        );
    }

    #[test]
    fn overlap_add_preserves_signal_and_reduces_profiled_noise() {
        let signal: Vec<_> = (0..4096)
            .map(|i| [(i as f32 * 0.31).sin() * 0.1; 2])
            .collect();
        let fft = Spectral::default();
        let mut output = vec![[0.0; 2]; signal.len()];
        fft.reduce(&signal, 0, &mut output, &[0.0; N / 2 + 1], 1.0);
        for (original, rebuilt) in signal.iter().zip(&output) {
            assert!((original[0] - rebuilt[0]).abs() < 1e-5);
        }
        let profile = fft.profile(&signal[512..3584]);
        fft.reduce(&signal, 0, &mut output, &profile, 1.0);
        let energy = |frames: &[Frame]| frames[512..3584].iter().map(|f| f[0] * f[0]).sum::<f32>();
        assert!(energy(&output) < energy(&signal) * 0.5);
        let mut partial = [[0.0; 2]; 512];
        fft.reduce(&signal, 937, &mut partial, &profile, 1.0);
        assert_eq!(partial, output[937..1449]);
    }
}
