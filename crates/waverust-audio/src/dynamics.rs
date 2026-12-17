use waverust_core::{Frame, SAMPLE_RATE, model::Dynamics};

/// Stereo-linked dynamics for a continuous stream of project frames.
#[derive(Clone)]
pub struct DynamicsProcessor {
    settings: Dynamics,
    threshold: f32,
    slope: f32,
    ceiling: f32,
    compressor_gain: f32,
    limiter_gain: f32,
    attack: f32,
    release: f32,
}

impl DynamicsProcessor {
    pub fn new(settings: Dynamics) -> Self {
        let coefficient = |seconds: f32| 1.0 - (-1.0 / (seconds * SAMPLE_RATE as f32)).exp();
        let mut processor = Self {
            settings,
            threshold: 1.0,
            slope: 0.0,
            ceiling: 1.0,
            compressor_gain: 1.0,
            limiter_gain: 1.0,
            attack: coefficient(0.010),
            release: coefficient(0.100),
        };
        processor.set_settings(settings);
        processor
    }

    pub fn set_settings(&mut self, settings: Dynamics) {
        self.settings = settings;
        self.threshold = 10.0_f32.powf(settings.threshold_db / 20.0);
        self.slope = 1.0 - 1.0 / settings.ratio;
        self.ceiling = 10.0_f32.powf(settings.ceiling_db / 20.0);
        if !settings.compressor {
            self.compressor_gain = 1.0;
        }
        if !settings.limiter {
            self.limiter_gain = 1.0;
        }
    }

    pub fn update_settings(&mut self, settings: Dynamics) {
        if self.settings != settings {
            self.set_settings(settings);
        }
    }

    pub fn process(&mut self, frames: &mut [Frame]) {
        if !self.settings.active() {
            return;
        }
        for frame in frames {
            let peak = frame[0].abs().max(frame[1].abs());
            if self.settings.compressor {
                let target = if peak > self.threshold {
                    (self.threshold / peak).powf(self.slope)
                } else {
                    1.0
                };
                let rate = if target < self.compressor_gain {
                    self.attack
                } else {
                    self.release
                };
                self.compressor_gain += (target - self.compressor_gain) * rate;
            }
            if self.settings.limiter {
                let compressed_peak = peak * self.compressor_gain;
                let target = if compressed_peak > self.ceiling {
                    self.ceiling / compressed_peak
                } else {
                    1.0
                };
                self.limiter_gain =
                    target.min(self.limiter_gain + (1.0 - self.limiter_gain) * self.release);
            }
            let gain = self.compressor_gain * self.limiter_gain;
            *frame = frame.map(|value| value * gain);
        }
    }

    /// Protect against new sample peaks created by export resampling.
    pub fn protect_resampled_frame(&self, frame: Frame) -> Frame {
        let peak = frame[0].abs().max(frame[1].abs());
        if self.settings.limiter && peak > self.ceiling {
            frame.map(|sample| sample * (self.ceiling / peak))
        } else {
            frame
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compressor_settles_without_changing_stereo_balance() {
        let settings = Dynamics {
            compressor: true,
            threshold_db: -12.0,
            ratio: 4.0,
            ..Default::default()
        };
        let mut processor = DynamicsProcessor::new(settings);
        let mut signal = vec![[1.0, -0.5]; SAMPLE_RATE as usize / 4];
        processor.process(&mut signal[..512]);
        processor.process(&mut signal[512..]);
        let last = signal.last().unwrap();
        let expected = 10.0_f32.powf(-9.0 / 20.0);
        assert!((last[0] - expected).abs() < 0.0001);
        assert_eq!(last[1] / last[0], -0.5);
    }
}
