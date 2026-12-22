/// Zero-allocation 64-bit ITU-R BS.1770-4 / EBU R128 K-weighted momentary loudness meter
/// and loudness-matched A/B bypass compensator.
use super::{StereoSample, biquad::Biquad};

const BLOCK_WINDOWS: usize = 4; // 4 x 100 ms = 400 ms Momentary window

#[derive(Clone)]
pub struct KWeightingFilter {
    stage1_shelf: Biquad,
    stage2_rlb_hp: Biquad,
}

impl KWeightingFilter {
    pub fn new(sample_rate_hz: f64) -> Self {
        let fs = sample_rate_hz.clamp(8_000.0, 384_000.0);
        // Stage 1: +3.99984385 dB acoustic head-shadow high shelf @ 1681.974 Hz, Q = 0.707175
        let db = 3.999_843_853_973_347;
        let vh = 10.0_f64.powf(db / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let f0 = 1_681.974_450_955_533;
        let q1 = 0.707_175_236_955_419_6;
        let k1 = (std::f64::consts::PI * f0 / fs).tan();
        let a0 = 1.0 + k1 / q1 + k1 * k1;
        let b0 = vh + vb * k1 / q1 + k1 * k1;
        let b1 = 2.0 * (k1 * k1 - vh);
        let b2 = vh - vb * k1 / q1 + k1 * k1;
        let a1 = 2.0 * (k1 * k1 - 1.0);
        let a2 = 1.0 - k1 / q1 + k1 * k1;
        let stage1_shelf = Biquad::from_raw(b0, b1, b2, a0, a1, a2);

        // Stage 2: RLB 2nd-order Butterworth high-pass @ 38.135 Hz, Q = 0.500327
        let f2 = 38.135_470_876_024_44;
        let q2 = 0.500_327_037_323_877_3;
        let k2 = (std::f64::consts::PI * f2 / fs).tan();
        let a0_hp = 1.0 + k2 / q2 + k2 * k2;
        let stage2_rlb_hp = Biquad::from_raw(
            1.0,
            -2.0,
            1.0,
            a0_hp,
            2.0 * (k2 * k2 - 1.0),
            1.0 - k2 / q2 + k2 * k2,
        );
        Self {
            stage1_shelf,
            stage2_rlb_hp,
        }
    }

    pub fn reset(&mut self) {
        self.stage1_shelf.reset();
        self.stage2_rlb_hp.reset();
    }

    #[inline]
    pub fn process(&mut self, sample: f64) -> f64 {
        let s1 = self.stage1_shelf.process(sample);
        self.stage2_rlb_hp.process(s1)
    }
}

pub struct LufsMeter {
    filter_l: KWeightingFilter,
    filter_r: KWeightingFilter,
    block_frames: usize,
    frame_acc: usize,
    current_sum: f64,
    ring: [f64; BLOCK_WINDOWS],
    ring_idx: usize,
    momentary_lufs: f64,
}

impl LufsMeter {
    pub fn new(sample_rate_hz: f64) -> Self {
        let block_frames = ((sample_rate_hz * 0.100).round() as usize).max(16);
        Self {
            filter_l: KWeightingFilter::new(sample_rate_hz),
            filter_r: KWeightingFilter::new(sample_rate_hz),
            block_frames,
            frame_acc: 0,
            current_sum: 0.0,
            ring: [1.0e-7; BLOCK_WINDOWS],
            ring_idx: 0,
            momentary_lufs: -70.0,
        }
    }

    pub fn reset(&mut self) {
        self.filter_l.reset();
        self.filter_r.reset();
        self.frame_acc = 0;
        self.current_sum = 0.0;
        self.ring.fill(1.0e-7);
        self.ring_idx = 0;
        self.momentary_lufs = -70.0;
    }

    #[inline]
    pub fn push_stereo(&mut self, sample: StereoSample) -> f64 {
        let kl = self.filter_l.process(sample.left);
        let kr = self.filter_r.process(sample.right);
        self.current_sum += kl * kl + kr * kr;
        self.frame_acc += 1;

        if self.frame_acc >= self.block_frames {
            self.ring[self.ring_idx] = self.current_sum / (self.frame_acc as f64);
            self.ring_idx = (self.ring_idx + 1) % BLOCK_WINDOWS;
            self.current_sum = 0.0;
            self.frame_acc = 0;
            let mean_power = self.ring.iter().sum::<f64>() / (BLOCK_WINDOWS as f64);
            self.momentary_lufs =
                (-0.691 + 10.0 * (mean_power + 1.0e-12).log10()).clamp(-70.0, 0.0);
        } else if (self.frame_acc & 63) == 0 || self.frame_acc == 1 {
            // Smooth partial feedback inside the 100ms block without per-sample log10 overhead.
            let live_mean = (self.ring.iter().sum::<f64>()
                + self.current_sum / (self.frame_acc as f64))
                / ((BLOCK_WINDOWS + 1) as f64);
            self.momentary_lufs =
                (-0.691 + 10.0 * (live_mean + 1.0e-12).log10()).clamp(-70.0, 0.0);
        }
        self.momentary_lufs
    }

    pub fn momentary_lufs(&self) -> f64 {
        self.momentary_lufs
    }
}

pub struct LoudnessMatcher {
    dry_meter: LufsMeter,
    wet_meter: LufsMeter,
    bypass_gain: f64,
    target_gain: f64,
    cached_lufs_bits: (u64, u64),
    smooth_alpha: f64,
}

impl LoudnessMatcher {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            dry_meter: LufsMeter::new(sample_rate_hz),
            wet_meter: LufsMeter::new(sample_rate_hz),
            bypass_gain: 1.0,
            target_gain: 1.0,
            cached_lufs_bits: (u64::MAX, u64::MAX),
            smooth_alpha: 1.0 - (-1.0 / (sample_rate_hz * 0.030)).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.dry_meter.reset();
        self.wet_meter.reset();
        self.bypass_gain = 1.0;
        self.target_gain = 1.0;
        self.cached_lufs_bits = (u64::MAX, u64::MAX);
    }

    #[inline]
    pub fn observe(&mut self, dry: StereoSample, wet: StereoSample) -> (f64, f64, f64) {
        let dry_lufs = self.dry_meter.push_stereo(dry);
        let wet_lufs = self.wet_meter.push_stereo(wet);
        let key = (dry_lufs.to_bits(), wet_lufs.to_bits());
        if key != self.cached_lufs_bits {
            self.cached_lufs_bits = key;
            self.target_gain = if dry_lufs > -60.0 && wet_lufs > -60.0 {
                let diff_db = (wet_lufs - dry_lufs).clamp(-6.0, 6.0);
                10.0_f64.powf(diff_db / 20.0)
            } else {
                1.0
            };
        }
        self.bypass_gain += self.smooth_alpha * (self.target_gain - self.bypass_gain);
        (dry_lufs, wet_lufs, self.bypass_gain)
    }

    pub fn bypass_gain(&self) -> f64 {
        self.bypass_gain
    }

    pub fn input_lufs(&self) -> f64 {
        self.dry_meter.momentary_lufs()
    }

    pub fn output_lufs(&self) -> f64 {
        self.wet_meter.momentary_lufs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k_weighted_1khz_sine_measures_accurate_lufs() {
        let mut meter = LufsMeter::new(48_000.0);
        // Full-scale 1 kHz stereo sine (amplitude 1.0) in BS.1770 measures right near -0.69 LUFS
        // because 1 kHz sits near 0 dB on the K-weighting curve and mean square = 0.5 + 0.5 = 1.0.
        for i in 0..24_000 {
            let s = (std::f64::consts::TAU * 1_000.0 * i as f64 / 48_000.0).sin();
            meter.push_stereo(StereoSample { left: s, right: s });
        }
        let lufs = meter.momentary_lufs();
        assert!((-1.2..=0.0).contains(&lufs), "1 kHz full-scale LUFS={lufs}");
    }
}
