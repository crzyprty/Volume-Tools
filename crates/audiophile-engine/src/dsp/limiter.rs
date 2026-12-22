use super::StereoSample;

const MAX_LOOKAHEAD_FRAMES: usize = 768;

pub struct TruePeakLimiter {
    ceiling: f64,
    delay_left: [f64; MAX_LOOKAHEAD_FRAMES],
    delay_right: [f64; MAX_LOOKAHEAD_FRAMES],
    delay_frames: usize,
    delay_index: usize,
    primed_frames: usize,
    gain: f64,
    release: f64,
    previous: StereoSample,
    before_previous: StereoSample,
}

impl TruePeakLimiter {
    pub fn new(sample_rate_hz: f64, ceiling_dbtp: f64, lookahead_ms: f64) -> Self {
        let delay_frames = (sample_rate_hz * lookahead_ms * 0.001).round() as usize;
        Self {
            ceiling: 10.0_f64.powf(ceiling_dbtp / 20.0),
            delay_left: [0.0; MAX_LOOKAHEAD_FRAMES],
            delay_right: [0.0; MAX_LOOKAHEAD_FRAMES],
            delay_frames: delay_frames.clamp(1, MAX_LOOKAHEAD_FRAMES),
            delay_index: 0,
            primed_frames: 0,
            gain: 1.0,
            release: 1.0 - (-1.0 / (sample_rate_hz * 0.080)).exp(),
            previous: StereoSample::default(),
            before_previous: StereoSample::default(),
        }
    }

    pub fn latency_frames(&self) -> usize {
        self.delay_frames
    }

    pub fn gain(&self) -> f64 {
        self.gain
    }

    pub fn reset(&mut self) {
        self.delay_left.fill(0.0);
        self.delay_right.fill(0.0);
        self.delay_index = 0;
        self.primed_frames = 0;
        self.gain = 1.0;
        self.previous = StereoSample::default();
        self.before_previous = StereoSample::default();
    }

    #[inline]
    pub fn process(&mut self, input: StereoSample) -> StereoSample {
        let predicted_peak = segment_true_peak(self.before_previous, self.previous, input);
        let target_gain = if predicted_peak > self.ceiling {
            self.ceiling / predicted_peak
        } else {
            1.0
        };
        if target_gain < self.gain {
            self.gain = target_gain;
        } else {
            self.gain += (target_gain - self.gain) * self.release;
        }

        let delayed = StereoSample {
            left: self.delay_left[self.delay_index],
            right: self.delay_right[self.delay_index],
        };
        self.delay_left[self.delay_index] = input.left;
        self.delay_right[self.delay_index] = input.right;
        self.delay_index += 1;
        if self.delay_index == self.delay_frames {
            self.delay_index = 0;
        }
        self.before_previous = self.previous;
        self.previous = input;

        if self.primed_frames < self.delay_frames {
            self.primed_frames += 1;
            return StereoSample::default();
        }
        StereoSample {
            left: (delayed.left * self.gain).clamp(-self.ceiling, self.ceiling),
            right: (delayed.right * self.gain).clamp(-self.ceiling, self.ceiling),
        }
    }
}

fn segment_true_peak(p0: StereoSample, p1: StereoSample, p2: StereoSample) -> f64 {
    let mut peak = p1
        .left
        .abs()
        .max(p1.right.abs())
        .max(p2.left.abs())
        .max(p2.right.abs());
    for phase in 1..4 {
        let t = phase as f64 * 0.25;
        let left = cubic_hermite(p0.left, p1.left, p2.left, p2.left, t);
        let right = cubic_hermite(p0.right, p1.right, p2.right, p2.right, t);
        peak = peak.max(left.abs()).max(right.abs());
    }
    peak
}

fn cubic_hermite(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let a = 2.0 * p1 - 2.0 * p2 + 0.5 * (p2 - p0) + 0.5 * (p1 - p3);
    let b = -3.0 * p1 + 3.0 * p2 - (p2 - p0) - 0.5 * (p1 - p3);
    let c = 0.5 * (p2 - p0);
    ((a * t + b) * t + c) * t + p1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_stereo_peaks_to_minus_point_three_dbtp() {
        let mut limiter = TruePeakLimiter::new(48_000.0, -0.3, 1.0);
        let ceiling = 10.0_f64.powf(-0.3 / 20.0);
        let mut peak = 0.0_f64;
        for index in 0..2_000 {
            let sample = if index % 2 == 0 { 1.4 } else { -1.4 };
            let output = limiter.process(StereoSample {
                left: sample,
                right: -sample,
            });
            peak = peak.max(output.left.abs()).max(output.right.abs());
        }
        assert!(peak <= ceiling + 1.0e-12, "peak={peak}");
        assert!(limiter.gain() < 1.0);
    }
}
