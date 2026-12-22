use crate::analyzer::{ContentKind, ContentMetrics};

use super::{StereoSample, biquad::Biquad};

pub struct VocalClarity {
    vocal_hp: Biquad,
    vocal_lp: Biquad,
    mud_hp: Biquad,
    mud_lp: Biquad,
    sibilance_hp: Biquad,
    side_hp: Biquad,
    sibilance_envelope: f64,
    envelope_release: f64,
}

impl VocalClarity {
    pub fn new(sample_rate_hz: f64, bass_mono_hz: f64) -> Self {
        Self {
            vocal_hp: Biquad::high_pass(1_500.0, sample_rate_hz, 0.707),
            vocal_lp: Biquad::low_pass(5_000.0, sample_rate_hz, 0.707),
            mud_hp: Biquad::high_pass(200.0, sample_rate_hz, 0.707),
            mud_lp: Biquad::low_pass(400.0, sample_rate_hz, 0.707),
            sibilance_hp: Biquad::high_pass(5_200.0, sample_rate_hz, 0.707),
            side_hp: Biquad::high_pass(bass_mono_hz, sample_rate_hz, 0.707),
            sibilance_envelope: 0.0,
            envelope_release: (-1.0 / (sample_rate_hz * 0.080)).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.vocal_hp.reset();
        self.vocal_lp.reset();
        self.mud_hp.reset();
        self.mud_lp.reset();
        self.sibilance_hp.reset();
        self.side_hp.reset();
        self.sibilance_envelope = 0.0;
    }

    #[inline]
    pub fn process(
        &mut self,
        input: StereoSample,
        amount: f64,
        stereo_width: f64,
        metrics: ContentMetrics,
    ) -> StereoSample {
        let mid = (input.left + input.right) * 0.5;
        let side = (input.left - input.right) * 0.5;
        let vocal = self.vocal_lp.process(self.vocal_hp.process(mid));
        let mud = self.mud_lp.process(self.mud_hp.process(mid));
        let sibilance = self.sibilance_hp.process(mid);

        let detected = sibilance.abs();
        self.sibilance_envelope = if detected > self.sibilance_envelope {
            detected
        } else {
            detected + self.envelope_release * (self.sibilance_envelope - detected)
        };
        let threshold = 0.055;
        let deess = ((self.sibilance_envelope - threshold) / (threshold * 3.0)).clamp(0.0, 0.72);
        let content_scale = match metrics.content {
            ContentKind::Speech => 1.0,
            ContentKind::Music => 0.68,
            ContentKind::GameCinema => 0.56,
        };
        let strength = amount.clamp(0.0, 1.0) * content_scale;
        let clarified_mid = mid + vocal * (0.24 * strength)
            - mud * (0.20 * strength)
            - sibilance * (deess * 0.34 * strength);
        let coherent_side = self.side_hp.process(side) * stereo_width.clamp(0.5, 1.5);
        StereoSample {
            left: clarified_mid + coherent_side,
            right: clarified_mid - coherent_side,
        }
    }
}
