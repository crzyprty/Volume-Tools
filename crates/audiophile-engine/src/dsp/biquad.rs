#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub fn from_raw(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let mut filter = Self::default();
        filter.set_raw(b0, b1, b2, a0, a1, a2);
        filter
    }

    pub fn set_raw(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inverse = if a0.abs() > 1.0e-18 { 1.0 / a0 } else { 1.0 };
        self.b0 = b0 * inverse;
        self.b1 = b1 * inverse;
        self.b2 = b2 * inverse;
        self.a1 = a1 * inverse;
        self.a2 = a2 * inverse;
    }

    pub fn low_pass(frequency_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let mut filter = Self::default();
        filter.set_low_pass(frequency_hz, sample_rate_hz, q);
        filter
    }

    /// Updates low-pass coefficients in-place while preserving internal delay state `z1`/`z2`
    /// so cutoff adaptation never emits step clicks.
    pub fn set_low_pass(&mut self, frequency_hz: f64, sample_rate_hz: f64, q: f64) {
        let (sin, cos) = omega(frequency_hz, sample_rate_hz);
        let alpha = sin / (2.0 * q.max(0.05));
        self.set_raw(
            (1.0 - cos) * 0.5,
            1.0 - cos,
            (1.0 - cos) * 0.5,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        );
    }

    pub fn high_pass(frequency_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let mut filter = Self::default();
        filter.set_high_pass(frequency_hz, sample_rate_hz, q);
        filter
    }

    /// Updates high-pass coefficients in-place while preserving internal delay state `z1`/`z2`.
    pub fn set_high_pass(&mut self, frequency_hz: f64, sample_rate_hz: f64, q: f64) {
        let (sin, cos) = omega(frequency_hz, sample_rate_hz);
        let alpha = sin / (2.0 * q.max(0.05));
        self.set_raw(
            (1.0 + cos) * 0.5,
            -(1.0 + cos),
            (1.0 + cos) * 0.5,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        );
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let input = if input.is_finite() { input } else { 0.0 };
        let output = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        flush_denormal(output)
    }
}

fn omega(frequency_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
    let frequency_hz = frequency_hz.clamp(5.0, sample_rate_hz * 0.49);
    let angle = std::f64::consts::TAU * frequency_hz / sample_rate_hz;
    angle.sin_cos()
}

fn flush_denormal(value: f64) -> f64 {
    if value.is_finite() && value.abs() >= 1.0e-30 {
        value
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_never_preserve_non_finite_state() {
        let mut filter = Biquad::low_pass(1_000.0, 48_000.0, 0.707);
        assert_eq!(filter.process(f64::NAN), 0.0);
        for _ in 0..2_000 {
            assert!(filter.process(0.25).is_finite());
        }
    }

    #[test]
    fn in_place_reconfigure_preserves_delay_memory() {
        let mut filter = Biquad::high_pass(12_000.0, 48_000.0, 0.707);
        for i in 0..64 {
            let _ = filter.process((i as f64 * 0.3).sin());
        }
        let z1_before = filter.z1;
        filter.set_high_pass(14_000.0, 48_000.0, 0.707);
        assert_eq!(filter.z1, z1_before);
    }
}
