//! Zero-allocation 64-bit AR-slope / cubic Hermite de-clipper for packet-level restoration.
//!
//! Reconstructs flattened clipped plateaus without adding ring-buffer latency and leaves
//! unclipped signals (`|x| < threshold`) bit-exact.

const MAX_CLIP_RUN: usize = 24;
const CLIP_THRESHOLD: f64 = 0.985;
const NORMALIZED_CLIP_CEILING: f64 = 1.001;
const PLATEAU_TOLERANCE: f64 = 1.0e-6;
const MAX_RESTORE_ABS: f64 = 1.65;

pub struct Declipper {
    /// Fixed scratch workspace (used only across single block slice; zero heap allocs).
    scratch: [f64; 1024],
    repaired_runs: u64,
}

impl Default for Declipper {
    fn default() -> Self {
        Self::new()
    }
}

impl Declipper {
    pub fn new() -> Self {
        Self {
            scratch: [0.0; 1024],
            repaired_runs: 0,
        }
    }

    pub fn reset(&mut self) {
        self.scratch.fill(0.0);
        self.repaired_runs = 0;
    }

    pub fn repaired_runs(&self) -> u64 {
        self.repaired_runs
    }

    /// Scans an interleaved stereo `f32` block per channel and reconstructs clipped peaks
    /// in-place in `f64` precision. Signals strictly below `CLIP_THRESHOLD` are untouched.
    pub fn process_interleaved_stereo(&mut self, samples: &mut [f32]) {
        let frames = samples.len() / 2;
        if frames < 6 {
            return;
        }
        for ch in 0..2 {
            // Process in fixed tiles up to 1024 frames so arbitrarily large blocks never allocate.
            let mut offset = 0usize;
            while offset < frames {
                let tile_frames = (frames - offset).min(1024);
                let mut has_clip = false;
                for i in 0..tile_frames {
                    let s = f64::from(samples[(offset + i) * 2 + ch]);
                    let v = if s.is_finite() { s } else { 0.0 };
                    self.scratch[i] = v;
                    if v.abs() >= CLIP_THRESHOLD {
                        has_clip = true;
                    }
                }
                if has_clip {
                    self.repair_channel_slice(tile_frames);
                    for i in 0..tile_frames {
                        samples[(offset + i) * 2 + ch] = self.scratch[i] as f32;
                    }
                }
                offset += tile_frames;
            }
        }
    }

    fn repair_channel_slice(&mut self, len: usize) {
        let mut idx = 2usize;
        while idx + 3 < len {
            let v = self.scratch[idx];
            if v.abs() < CLIP_THRESHOLD || v.abs() > NORMALIZED_CLIP_CEILING {
                idx += 1;
                continue;
            }
            let sign = v.signum();
            let plateau_level = v.abs();
            let start = idx;
            let mut end = idx;
            while end + 3 < len
                && (end - start) < MAX_CLIP_RUN
                && self.scratch[end + 1].abs() >= CLIP_THRESHOLD
                && self.scratch[end + 1].abs() <= NORMALIZED_CLIP_CEILING
                && self.scratch[end + 1].signum() == sign
                && (self.scratch[end + 1].abs() - plateau_level).abs() <= PLATEAU_TOLERANCE
            {
                end += 1;
            }
            let run_len = end - start + 1;
            let is_plateau = run_len >= 2;
            if is_plateau && start >= 2 && end + 2 < len {
                let x0 = self.scratch[start - 1];
                let x_prev = self.scratch[start - 2];
                let x1 = self.scratch[end + 1];
                let x_next = self.scratch[end + 2];
                // Local AR(1) / secant slope matched across entry and exit of the clipped dome.
                let span = (run_len + 2) as f64;
                let m0 = (x0 - x_prev) * span;
                let m1 = (x_next - x1) * span;
                // Only apply if slopes genuinely curve upward/downward as an authentic peak dome.
                let outward_dome = (m0 * sign) > 0.01 && (m1 * sign) < -0.01;
                if outward_dome {
                    for k in 0..run_len {
                        let t = (k + 1) as f64 / (run_len + 1) as f64;
                        let reconstructed = cubic_hermite_endpoint(x0, m0, x1, m1, t);
                        if reconstructed.abs() >= self.scratch[start + k].abs() {
                            self.scratch[start + k] =
                                reconstructed.clamp(-MAX_RESTORE_ABS, MAX_RESTORE_ABS);
                        }
                    }
                    self.repaired_runs = self.repaired_runs.saturating_add(1);
                }
            }
            idx = end + 1;
        }
    }
}

#[inline]
fn cubic_hermite_endpoint(p0: f64, m0: f64, p1: f64, m1: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * p0 + h10 * m0 + h01 * p1 + h11 * m1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_unclipped_signal_is_bit_exact() {
        let mut declip = Declipper::new();
        let mut block = Vec::with_capacity(512);
        for i in 0..256 {
            let v = (0.65 * (std::f64::consts::TAU * 1_000.0 * i as f64 / 48_000.0).sin()) as f32;
            block.push(v);
            block.push(-v);
        }
        let orig = block.clone();
        declip.process_interleaved_stereo(&mut block);
        assert_eq!(block, orig);
        assert_eq!(declip.repaired_runs(), 0);
    }

    #[test]
    fn smooth_full_scale_and_float_overrange_peaks_are_not_declipped() {
        for amplitude in [0.999_f64, 1.60] {
            let mut declip = Declipper::new();
            let mut block = Vec::with_capacity(1_024);
            for i in 0..512 {
                let value = (amplitude
                    * (std::f64::consts::TAU * 1_000.0 * i as f64 / 48_000.0).sin())
                    as f32;
                block.extend([value, value]);
            }
            let original = block.clone();
            declip.process_interleaved_stereo(&mut block);
            assert_eq!(block, original, "smooth {amplitude}x peak was reshaped");
            assert_eq!(declip.repaired_runs(), 0);
        }
    }

    #[test]
    fn clipped_sine_peaks_regain_dome_curvature() {
        let mut declip = Declipper::new();
        let mut block = Vec::with_capacity(512);
        for i in 0..256 {
            let clean = 1.25 * (std::f64::consts::TAU * 600.0 * i as f64 / 48_000.0).sin();
            let clipped = clean.clamp(-0.999, 0.999) as f32;
            block.push(clipped);
            block.push(clipped);
        }
        declip.process_interleaved_stereo(&mut block);
        assert!(declip.repaired_runs() > 0);
        let peak = block.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(
            peak > 1.05 && peak < 1.5,
            "unexpected peak after declip: {peak}"
        );
    }
}
