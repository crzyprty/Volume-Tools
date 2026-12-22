/// Phase-coherent, music-safe lossy codec artifact cleaner (`f64`).
///
/// Attenuates high-frequency MP3/Opus pre-echo, birdies, and hiss above ~68% of the detected
/// codec cutoff without smearing transients or harming natural lossless cymbal/air textures.
use std::f64::consts::FRAC_1_SQRT_2;

use crate::analyzer::{ContentKind, ContentMetrics};

use super::{StereoSample, biquad::Biquad};

pub struct ArtifactCleaner {
    sample_rate_hz: f64,
    configured_split_hz: f64,
    split_lp_l: Biquad,
    split_lp_r: Biquad,
    noise_floor_env: f64,
    signal_env: f64,
    gain_smooth: f64,
    alpha_sig_att: f64,
    alpha_sig_rel: f64,
    alpha_floor_down: f64,
    alpha_floor_up: f64,
    alpha_gain: f64,
}

impl ArtifactCleaner {
    pub fn new(sample_rate_hz: f64) -> Self {
        let split_hz = (sample_rate_hz * 0.22).clamp(6_000.0, 12_500.0);
        Self {
            sample_rate_hz,
            configured_split_hz: split_hz,
            split_lp_l: Biquad::low_pass(split_hz, sample_rate_hz, FRAC_1_SQRT_2),
            split_lp_r: Biquad::low_pass(split_hz, sample_rate_hz, FRAC_1_SQRT_2),
            noise_floor_env: 1.0e-5,
            signal_env: 1.0e-4,
            gain_smooth: 1.0,
            alpha_sig_att: 1.0 - (-1.0 / (sample_rate_hz * 0.002)).exp(),
            alpha_sig_rel: 1.0 - (-1.0 / (sample_rate_hz * 0.030)).exp(),
            alpha_floor_down: 1.0 - (-1.0 / (sample_rate_hz * 0.025)).exp(),
            alpha_floor_up: 1.0 - (-1.0 / (sample_rate_hz * 0.450)).exp(),
            alpha_gain: 1.0 - (-1.0 / (sample_rate_hz * 0.006)).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.split_lp_l.reset();
        self.split_lp_r.reset();
        self.noise_floor_env = 1.0e-5;
        self.signal_env = 1.0e-4;
        self.gain_smooth = 1.0;
    }

    #[inline]
    pub fn process(&mut self, input: StereoSample, metrics: ContentMetrics) -> StereoSample {
        if self.sample_rate_hz < 16_000.0 { return input; }
        let desired_split =
            (metrics.codec_cutoff_hz * 0.68).clamp(5_500.0, self.sample_rate_hz * 0.35);
        if (desired_split - self.configured_split_hz).abs() >= 300.0 {
            self.configured_split_hz = desired_split;
            self.split_lp_l
                .set_low_pass(desired_split, self.sample_rate_hz, FRAC_1_SQRT_2);
            self.split_lp_r
                .set_low_pass(desired_split, self.sample_rate_hz, FRAC_1_SQRT_2);
        }

        let low_l = self.split_lp_l.process(input.left);
        let low_r = self.split_lp_r.process(input.right);
        let high_l = input.left - low_l;
        let high_r = input.right - low_r;

        // Stereo-linked energy tracking preserves exact L/R phase alignment.
        let hf_mag = 0.5 * (high_l.abs() + high_r.abs());
        let alpha_sig = if hf_mag > self.signal_env {
            self.alpha_sig_att
        } else {
            self.alpha_sig_rel
        };
        self.signal_env += alpha_sig * (hf_mag - self.signal_env);

        let alpha_floor = if self.signal_env < self.noise_floor_env {
            self.alpha_floor_down
        } else {
            self.alpha_floor_up
        };
        self.noise_floor_env += alpha_floor * (self.signal_env - self.noise_floor_env);

        // Music-safe: gentle Wiener gating strictly near quiet HF floor; almost bypassed on full-bandwidth streams.
        let activity = if metrics.full_bandwidth {
            0.05
        } else if metrics.content == ContentKind::Speech {
            0.70
        } else {
            0.42
        };

        let power_sig = self.signal_env * self.signal_env + 1.0e-18;
        let power_noise = (self.noise_floor_env * 1.45).powi(2);
        let wiener = ((power_sig - power_noise) / power_sig).clamp(0.45, 1.0);
        let target_gain = 1.0 - activity * (1.0 - wiener);
        self.gain_smooth += self.alpha_gain * (target_gain - self.gain_smooth);

        StereoSample {
            left: low_l + high_l * self.gain_smooth,
            right: low_r + high_r * self.gain_smooth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_stereo_phase_and_passes_sub_cutoff_signals() {
        let mut cleaner = ArtifactCleaner::new(48_000.0);
        let metrics = ContentMetrics {
            codec_cutoff_hz: 15_000.0,
            full_bandwidth: false,
            content: ContentKind::Music,
            ..ContentMetrics::default()
        };
        let mut peak_diff = 0.0_f64;
        for i in 0..2_048 {
            let x = 0.4 * (std::f64::consts::TAU * 800.0 * i as f64 / 48_000.0).sin();
            let out = cleaner.process(StereoSample { left: x, right: x }, metrics);
            peak_diff = peak_diff.max((out.left - out.right).abs());
            if i > 256 {
                assert!((out.left - x).abs() < 0.02);
            }
        }
        assert!(peak_diff < 1.0e-12);
    }
}
