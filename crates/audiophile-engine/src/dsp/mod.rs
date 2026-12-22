mod artifact;
mod biquad;
mod declip;
mod limiter;
mod lufs;
mod oversample;
mod sbr;
mod transient;
mod vocal;

pub use artifact::ArtifactCleaner;
pub use biquad::Biquad;
pub use declip::Declipper;
pub use limiter::TruePeakLimiter;
pub use lufs::{KWeightingFilter, LoudnessMatcher, LufsMeter};
pub use oversample::PolyphaseHalfband2x;
pub use sbr::BandwidthExtender;
pub use transient::MicroTransient;
pub use vocal::VocalClarity;

#[derive(Clone, Copy, Debug, Default)]
pub struct StereoSample {
    pub left: f64,
    pub right: f64,
}

impl StereoSample {
    pub fn sanitize(self) -> Self {
        Self {
            left: finite(self.left).clamp(-8.0, 8.0),
            right: finite(self.right).clamp(-8.0, 8.0),
        }
    }
}

fn finite(value: f64) -> f64 {
    if value.is_finite() && value.abs() >= 1.0e-30 {
        value
    } else {
        0.0
    }
}
