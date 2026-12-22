use super::{StereoSample, biquad::Biquad};

#[derive(Clone, Copy, Debug, Default)]
struct Envelope {
    fast: f64,
    slow: f64,
}

pub struct MicroTransient {
    low: [Biquad; 2],
    high_split: [Biquad; 2],
    envelopes: [Envelope; 3],
    fast_release: f64,
    slow_release: f64,
}

impl MicroTransient {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            low: [
                Biquad::low_pass(250.0, sample_rate_hz, 0.707),
                Biquad::low_pass(250.0, sample_rate_hz, 0.707),
            ],
            high_split: [
                Biquad::low_pass(4_000.0, sample_rate_hz, 0.707),
                Biquad::low_pass(4_000.0, sample_rate_hz, 0.707),
            ],
            envelopes: [Envelope::default(); 3],
            fast_release: (-1.0 / (sample_rate_hz * 0.008)).exp(),
            slow_release: (-1.0 / (sample_rate_hz * 0.090)).exp(),
        }
    }

    pub fn reset(&mut self) {
        for filter in &mut self.low {
            filter.reset();
        }
        for filter in &mut self.high_split {
            filter.reset();
        }
        self.envelopes = [Envelope::default(); 3];
    }

    #[inline]
    pub fn process(&mut self, input: StereoSample, amount: f64) -> StereoSample {
        let samples = [input.left, input.right];
        let mut bands = [[0.0; 2]; 3];
        for channel in 0..2 {
            let low = self.low[channel].process(samples[channel]);
            let below_high = self.high_split[channel].process(samples[channel]);
            bands[0][channel] = low;
            bands[1][channel] = below_high - low;
            bands[2][channel] = samples[channel] - below_high;
        }

        let mut gains = [1.0; 3];
        let weights = [0.10, 0.24, 0.18];
        for band in 0..3 {
            let detected = bands[band][0].abs().max(bands[band][1].abs());
            let envelope = &mut self.envelopes[band];
            envelope.fast = if detected > envelope.fast {
                detected
            } else {
                detected + self.fast_release * (envelope.fast - detected)
            };
            envelope.slow = if detected > envelope.slow {
                envelope.slow + 0.08 * (detected - envelope.slow)
            } else {
                detected + self.slow_release * (envelope.slow - detected)
            };
            let contrast =
                ((envelope.fast - envelope.slow) / (envelope.slow + 1.0e-6)).clamp(0.0, 1.0);
            gains[band] += amount.clamp(0.0, 1.0) * weights[band] * contrast;
        }

        StereoSample {
            left: bands[0][0] * gains[0] + bands[1][0] * gains[1] + bands[2][0] * gains[2],
            right: bands[0][1] * gains[0] + bands[1][1] * gains[1] + bands[2][1] * gains[2],
        }
    }
}
