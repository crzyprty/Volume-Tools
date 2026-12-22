use std::f64::consts::FRAC_1_SQRT_2;

use crate::analyzer::{ContentKind, ContentMetrics};

use super::{StereoSample, biquad::Biquad};

struct ChannelState {
    even_hp: Biquad,
    even_lp: Biquad,
    odd_hp: Biquad,
    odd_lp: Biquad,
    // Linkwitz-Riley 4th-order high-pass (cascaded 2x Butterworth) keeps generated harmonics
    // cleanly above `cutoff_hz` with zero sub-cutoff phase comb cancellation.
    output_hp_1: Biquad,
    output_hp_2: Biquad,
    output_lp: Biquad,
}

impl ChannelState {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let (even_low, even_high, odd_low, odd_high) = source_bands(sample_rate_hz, cutoff_hz);
        Self {
            even_hp: Biquad::high_pass(even_low, sample_rate_hz, FRAC_1_SQRT_2),
            even_lp: Biquad::low_pass(even_high, sample_rate_hz, FRAC_1_SQRT_2),
            odd_hp: Biquad::high_pass(odd_low, sample_rate_hz, FRAC_1_SQRT_2),
            odd_lp: Biquad::low_pass(odd_high, sample_rate_hz, FRAC_1_SQRT_2),
            output_hp_1: Biquad::high_pass(cutoff_hz, sample_rate_hz, FRAC_1_SQRT_2),
            output_hp_2: Biquad::high_pass(cutoff_hz, sample_rate_hz, FRAC_1_SQRT_2),
            output_lp: Biquad::low_pass(
                21_500.0_f64.min(sample_rate_hz * 0.455),
                sample_rate_hz,
                FRAC_1_SQRT_2,
            ),
        }
    }

    /// Reconfigures band edges in-place without clearing `z1`/`z2` filter memory, avoiding
    /// clicks when the FFT analyzer adapts to lossy cutoff transitions.
    fn reconfigure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let (even_low, even_high, odd_low, odd_high) = source_bands(sample_rate_hz, cutoff_hz);
        self.even_hp
            .set_high_pass(even_low, sample_rate_hz, FRAC_1_SQRT_2);
        self.even_lp
            .set_low_pass(even_high, sample_rate_hz, FRAC_1_SQRT_2);
        self.odd_hp
            .set_high_pass(odd_low, sample_rate_hz, FRAC_1_SQRT_2);
        self.odd_lp
            .set_low_pass(odd_high, sample_rate_hz, FRAC_1_SQRT_2);
        self.output_hp_1
            .set_high_pass(cutoff_hz, sample_rate_hz, FRAC_1_SQRT_2);
        self.output_hp_2
            .set_high_pass(cutoff_hz, sample_rate_hz, FRAC_1_SQRT_2);
        self.output_lp.set_low_pass(
            21_500.0_f64.min(sample_rate_hz * 0.455),
            sample_rate_hz,
            FRAC_1_SQRT_2,
        );
    }

    fn reset(&mut self) {
        self.even_hp.reset();
        self.even_lp.reset();
        self.odd_hp.reset();
        self.odd_lp.reset();
        self.output_hp_1.reset();
        self.output_hp_2.reset();
        self.output_lp.reset();
    }

    #[inline]
    fn generate(&mut self, input: f64) -> f64 {
        let even_band = self.even_lp.process(self.even_hp.process(input));
        let odd_band = self.odd_lp.process(self.odd_hp.process(input));
        // Analogue-modeled soft even + gentle 3rd harmonic without sharp aliasing foldback.
        let even = even_band.abs() - (even_band * even_band * 0.35).min(0.25);
        let odd_shaped = (odd_band * 1.4).tanh() - odd_band * 1.4;
        let combined = even * 0.34 - odd_shaped * 0.28;
        let hp = self.output_hp_2.process(self.output_hp_1.process(combined));
        self.output_lp.process(hp)
    }
}

pub struct BandwidthExtender {
    sample_rate_hz: f64,
    configured_cutoff_hz: f64,
    mid: ChannelState,
    side: ChannelState,
    wet: f64,
}

impl BandwidthExtender {
    pub fn new(sample_rate_hz: f64) -> Self {
        let cutoff_hz = 16_000.0_f64.min(sample_rate_hz * 0.36);
        Self {
            sample_rate_hz,
            configured_cutoff_hz: cutoff_hz,
            mid: ChannelState::new(sample_rate_hz, cutoff_hz),
            side: ChannelState::new(sample_rate_hz, cutoff_hz),
            wet: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        let sample_rate_hz = sample_rate_hz.clamp(8_000.0, 768_000.0);
        if (self.sample_rate_hz - sample_rate_hz).abs() > 0.5 {
            self.sample_rate_hz = sample_rate_hz;
            let cutoff = self
                .configured_cutoff_hz
                .max(8_000.0).min(sample_rate_hz * 0.455);
            self.configured_cutoff_hz = cutoff;
            self.mid.reconfigure(sample_rate_hz, cutoff);
            self.side.reconfigure(sample_rate_hz, cutoff);
        }
    }

    pub fn reset(&mut self) {
        self.mid.reset();
        self.side.reset();
        self.wet = 0.0;
    }

    #[inline]
    pub fn process(
        &mut self,
        input: StereoSample,
        amount: f64,
        metrics: ContentMetrics,
    ) -> StereoSample {
        // No usable extension band between 8 kHz and Nyquist on speech devices.
        if self.sample_rate_hz < 18_000.0 { return input; }
        if amount <= 0.0 && self.wet <= 1.0e-6 {
            self.wet = 0.0;
            return input;
        }
        let cutoff = metrics
            .codec_cutoff_hz
            .clamp(8_000.0, self.sample_rate_hz * 0.455);
        if (cutoff - self.configured_cutoff_hz).abs() >= 250.0 {
            self.configured_cutoff_hz = cutoff;
            self.mid.reconfigure(self.sample_rate_hz, cutoff);
            self.side.reconfigure(self.sample_rate_hz, cutoff);
        }
        let content_scale = match metrics.content {
            ContentKind::Music => 1.0,
            ContentKind::Speech => 0.62,
            ContentKind::GameCinema => 0.76,
        };
        let bandwidth_scale = if metrics.full_bandwidth { 0.05 } else { 1.0 };
        let flatness_guard = (1.0 - metrics.spectral_flatness * 1.6).clamp(0.20, 1.0);
        let target = amount.clamp(0.0, 1.0) * content_scale * bandwidth_scale * flatness_guard;
        self.wet += (target - self.wet) * 0.000_8;

        let dry_mid = (input.left + input.right) * 0.5;
        let dry_side = (input.left - input.right) * 0.5;
        let generated_mid = self.mid.generate(dry_mid);
        let generated_side = self.side.generate(dry_side) * 0.55;
        let output_mid = dry_mid + generated_mid * self.wet;
        let output_side = dry_side + generated_side * self.wet;
        StereoSample {
            left: output_mid + output_side,
            right: output_mid - output_side,
        }
    }
}

fn source_bands(sample_rate_hz: f64, cutoff_hz: f64) -> (f64, f64, f64, f64) {
    if sample_rate_hz < 18_000.0 {
        return (0.10 * sample_rate_hz, 0.20 * sample_rate_hz, 0.06 * sample_rate_hz, 0.14 * sample_rate_hz);
    }
    let maximum_source = sample_rate_hz * 0.225;
    let even_low = (cutoff_hz * 0.48).clamp(2_500.0, maximum_source - 1_000.0);
    let even_high = (cutoff_hz * 0.68).clamp(even_low + 500.0, maximum_source);
    let odd_low = (cutoff_hz * 0.31).clamp(1_500.0, maximum_source - 800.0);
    let odd_high = (cutoff_hz * 0.40).clamp(odd_low + 400.0, maximum_source);
    (even_low, even_high, odd_low, odd_high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutoff_shift_does_not_click_steady_tone() {
        let mut sbr = BandwidthExtender::new(48_000.0);
        let mut metrics = ContentMetrics {
            codec_cutoff_hz: 14_000.0,
            full_bandwidth: false,
            content: ContentKind::Music,
            ..ContentMetrics::default()
        };
        let mut max_step = 0.0_f64;
        let mut prev = 0.0_f64;
        for i in 0..4_000 {
            if i == 2_000 {
                metrics.codec_cutoff_hz = 16_000.0;
            }
            let x = 0.2 * (std::f64::consts::TAU * 6_000.0 * i as f64 / 48_000.0).sin();
            let out = sbr.process(StereoSample { left: x, right: x }, 0.6, metrics);
            if (1_990..=2_020).contains(&i) {
                max_step = max_step.max((out.left - prev).abs());
            }
            prev = out.left;
        }
        assert!(
            max_step < 0.35,
            "cutoff adaptation caused step discontinuity: {max_step}"
        );
    }
}
