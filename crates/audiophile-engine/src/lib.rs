#![forbid(unsafe_op_in_unsafe_fn)]

pub mod analyzer;
pub mod dsp;
pub mod export;
pub mod neural;
pub mod pipeline;

pub use analyzer::{ContentKind, ContentMetrics};
pub use export::{
    AudioFileRestoreOptions, ExportError, FileRestoreReport, TpdfDither, resample_interleaved_sinc,
    restore_file_to_flac,
};
pub use neural::{
    NeuralBackend, NeuralError, NeuralFrame, NeuralMode, NeuralUpscaler, NeuralWorker, OnnxProfile,
};
#[cfg(feature = "onnx")]
pub use neural::{OnnxLayout, OnnxModelSpec, OrtNeuralBackend};
pub use pipeline::{AudiophileEngine, ProcessReport};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineConfig {
    pub enabled: bool,
    pub bypass_ab: bool,
    pub loudness_match_ab: bool,
    pub declip_enabled: bool,
    pub artifact_clean_enabled: bool,
    pub oversample_2x: bool,
    pub sample_rate_hz: f64,
    pub vocal_clarity: f64,
    pub transient_retrieval: f64,
    pub bandwidth_extension: f64,
    pub stereo_width: f64,
    pub bass_mono_hz: f64,
    pub limiter_ceiling_dbtp: f64,
    pub limiter_lookahead_ms: f64,
    pub neural_mode: NeuralMode,
    pub neural_mix: f64,
}

impl EngineConfig {
    pub fn validate(self) -> Result<Self, ConfigError> {
        if !(8_000.0..=384_000.0).contains(&self.sample_rate_hz) {
            return Err(ConfigError::SampleRate);
        }
        for value in [
            self.vocal_clarity,
            self.transient_retrieval,
            self.bandwidth_extension,
            self.neural_mix,
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(ConfigError::Amount);
            }
        }
        if !self.stereo_width.is_finite() || !(0.5..=1.5).contains(&self.stereo_width) {
            return Err(ConfigError::StereoWidth);
        }
        if !self.bass_mono_hz.is_finite()
            || !(40.0..=250.0).contains(&self.bass_mono_hz)
            || self.bass_mono_hz >= self.sample_rate_hz * 0.45
        {
            return Err(ConfigError::BassMono);
        }
        if !self.limiter_ceiling_dbtp.is_finite()
            || !(-6.0..=-0.05).contains(&self.limiter_ceiling_dbtp)
        {
            return Err(ConfigError::LimiterCeiling);
        }
        if !self.limiter_lookahead_ms.is_finite()
            || !(0.1..=2.0).contains(&self.limiter_lookahead_ms)
        {
            return Err(ConfigError::LimiterLookahead);
        }
        Ok(self)
    }
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bypass_ab: false,
            loudness_match_ab: true,
            declip_enabled: true,
            artifact_clean_enabled: true,
            oversample_2x: false,
            sample_rate_hz: 48_000.0,
            vocal_clarity: 0.28,
            transient_retrieval: 0.22,
            bandwidth_extension: 0.20,
            stereo_width: 1.04,
            bass_mono_hz: 120.0,
            limiter_ceiling_dbtp: -0.3,
            limiter_lookahead_ms: 1.0,
            neural_mode: NeuralMode::Auto,
            neural_mix: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    SampleRate,
    Amount,
    StereoWidth,
    BassMono,
    LimiterCeiling,
    LimiterLookahead,
}

pub trait AudioProcessor {
    fn reset(&mut self);
    fn latency_frames(&self) -> usize;
    fn process_interleaved(&mut self, samples: &mut [f32], channels: usize) -> ProcessReport;
}
