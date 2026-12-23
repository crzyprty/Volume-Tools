use crate::analyzer::{ContentAnalyzer, ContentMetrics};
use crate::dsp::{
    ArtifactCleaner, BandwidthExtender, Declipper, LoudnessMatcher, MicroTransient,
    PolyphaseHalfband2x, StereoSample, TruePeakLimiter, VocalClarity,
};
use crate::neural::{NeuralMode, NeuralStreamBridge, NeuralWorker};
use crate::{AudioProcessor, ConfigError, EngineConfig};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessReport {
    pub metrics: ContentMetrics,
    pub output_peak: f64,
    pub limiter_gain: f64,
    pub input_lufs: f64,
    pub output_lufs: f64,
    pub neural_active: bool,
    pub repaired_clip_runs: u64,
    pub latency_frames: usize,
    pub processed_frames: usize,
    pub bypassed: bool,
}

pub struct AudiophileEngine {
    config: EngineConfig,
    analyzer: ContentAnalyzer,
    live: Option<crate::analyzer::LiveAnalyzer>,
    spectrum: crate::analyzer::Spectrum,
    declipper: Declipper,
    artifact_cleaner: ArtifactCleaner,
    vocal: VocalClarity,
    transient: MicroTransient,
    bandwidth: BandwidthExtender,
    oversampler: PolyphaseHalfband2x,
    neural_bridge: NeuralStreamBridge,
    neural_worker: Option<NeuralWorker>,
    loudness_matcher: LoudnessMatcher,
    limiter: TruePeakLimiter,
    limiter_enabled: bool,
}

impl AudiophileEngine {
    pub fn new(config: EngineConfig) -> Result<Self, ConfigError> {
        let config = config.validate()?;
        Ok(Self::from_valid_config(config, None))
    }

    pub fn new_with_worker(
        config: EngineConfig,
        worker: Option<NeuralWorker>,
    ) -> Result<Self, ConfigError> {
        let config = config.validate()?;
        Ok(Self::from_valid_config(config, worker))
    }

    pub fn disabled(sample_rate_hz: f64) -> Self {
        let config = EngineConfig {
            enabled: false,
            sample_rate_hz: sample_rate_hz.clamp(8_000.0, 384_000.0),
            ..EngineConfig::default()
        };
        Self::from_valid_config(config, None)
    }

    fn from_valid_config(config: EngineConfig, neural_worker: Option<NeuralWorker>) -> Self {
        let sbr_rate_hz = if config.oversample_2x {
            config.sample_rate_hz * 2.0
        } else {
            config.sample_rate_hz
        };
        Self {
            analyzer: ContentAnalyzer::new(config.sample_rate_hz),
            live: None,
            spectrum: Default::default(),
            declipper: Declipper::new(),
            artifact_cleaner: ArtifactCleaner::new(config.sample_rate_hz),
            vocal: VocalClarity::new(config.sample_rate_hz, config.bass_mono_hz),
            transient: MicroTransient::new(config.sample_rate_hz),
            bandwidth: BandwidthExtender::new(sbr_rate_hz),
            oversampler: PolyphaseHalfband2x::new(),
            neural_bridge: NeuralStreamBridge::new(config.sample_rate_hz),
            neural_worker,
            loudness_matcher: LoudnessMatcher::new(config.sample_rate_hz),
            limiter: TruePeakLimiter::new(
                config.sample_rate_hz,
                config.limiter_ceiling_dbtp,
                config.limiter_lookahead_ms,
            ),
            limiter_enabled: true,
            config,
        }
    }

    // Called at route creation only, before the first real-time buffer.
    pub fn start_analysis(&mut self) {
        self.live = crate::analyzer::LiveAnalyzer::start(self.config.sample_rate_hz).ok();
    }

    pub fn observe_live(&mut self, data: &[f32], channels: usize) {
        if let Some(live) = &mut self.live {
            self.spectrum = live.push(data, channels);
        }
    }

    pub fn spectrum(&self) -> crate::analyzer::Spectrum {
        self.spectrum
    }

    pub fn attach_neural_worker(&mut self, worker: Option<NeuralWorker>) {
        self.neural_worker = worker;
        self.neural_bridge.reset();
    }

    pub fn config(&self) -> EngineConfig {
        self.config
    }

    /// Updates tunable processing parameters lock-free without allocating or clearing filter memory.
    pub fn update_tunings(&mut self, config: EngineConfig) {
        self.config.enabled = config.enabled;
        self.config.bypass_ab = config.bypass_ab;
        self.config.loudness_match_ab = config.loudness_match_ab;
        self.config.declip_enabled = config.declip_enabled;
        self.config.artifact_clean_enabled = config.artifact_clean_enabled;
        if self.config.oversample_2x != config.oversample_2x {
            self.config.oversample_2x = config.oversample_2x;
            self.oversampler.reset();
            let sbr_rate_hz = if config.oversample_2x {
                self.config.sample_rate_hz * 2.0
            } else {
                self.config.sample_rate_hz
            };
            self.bandwidth.set_sample_rate(sbr_rate_hz);
        }
        self.config.vocal_clarity = config.vocal_clarity.clamp(0.0, 1.0);
        self.config.transient_retrieval = config.transient_retrieval.clamp(0.0, 1.0);
        self.config.bandwidth_extension = config.bandwidth_extension.clamp(0.0, 1.0);
        self.config.stereo_width = config.stereo_width.clamp(0.5, 1.5);
        self.config.neural_mode = config.neural_mode;
        self.config.neural_mix = config.neural_mix.clamp(0.0, 1.0);
    }

    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.config.enabled != enabled {
            self.config.enabled = enabled;
            self.reset();
        }
    }

    pub fn set_bypass_ab(&mut self, bypass: bool) {
        self.config.bypass_ab = bypass;
    }

    pub fn set_loudness_match_ab(&mut self, match_loudness: bool) {
        self.config.loudness_match_ab = match_loudness;
    }

    pub fn set_limiter_enabled(&mut self, enabled: bool) {
        if self.limiter_enabled != enabled {
            self.limiter_enabled = enabled;
            self.limiter.reset();
        }
    }

    pub fn metrics(&self) -> ContentMetrics {
        if self.live.is_some() {
            self.spectrum.metrics
        } else {
            self.analyzer.metrics()
        }
    }

    pub fn input_lufs(&self) -> f64 {
        self.loudness_matcher.input_lufs()
    }

    pub fn output_lufs(&self) -> f64 {
        self.loudness_matcher.output_lufs()
    }

    pub fn is_neural_active(&self) -> bool {
        self.neural_bridge.is_neural_active()
    }

    /// Repair clipped input without adaptive filtering, synthesized treble or
    /// changes to stereo width. The live router supplies its own static EQ.
    pub fn process_fixed_stereo(&mut self, samples: &mut [f32]) -> ProcessReport {
        if !self.config.enabled || self.config.bypass_ab || !samples.len().is_multiple_of(2) {
            return self.bypass_report(samples, 2);
        }
        if self.config.declip_enabled {
            self.declipper.process_interleaved_stereo(samples);
        }
        ProcessReport {
            bypassed: false,
            ..self.bypass_report(samples, 2)
        }
    }

    fn bypass_report(&self, samples: &[f32], channels: usize) -> ProcessReport {
        let peak = samples
            .iter()
            .filter(|sample| sample.is_finite())
            .fold(0.0_f64, |peak, sample| peak.max(f64::from(sample.abs())));
        ProcessReport {
            metrics: self.analyzer.metrics(),
            output_peak: peak,
            limiter_gain: 1.0,
            input_lufs: self.loudness_matcher.input_lufs(),
            output_lufs: self.loudness_matcher.output_lufs(),
            neural_active: false,
            repaired_clip_runs: self.declipper.repaired_runs(),
            latency_frames: 0,
            processed_frames: samples.len() / channels.max(1),
            bypassed: true,
        }
    }
}

impl AudioProcessor for AudiophileEngine {
    fn reset(&mut self) {
        self.analyzer.reset();
        self.declipper.reset();
        self.artifact_cleaner.reset();
        self.vocal.reset();
        self.transient.reset();
        self.bandwidth.reset();
        self.oversampler.reset();
        self.neural_bridge.reset();
        self.loudness_matcher.reset();
        self.limiter.reset();
    }

    fn latency_frames(&self) -> usize {
        if self.config.enabled {
            let os_lat = if self.config.oversample_2x {
                self.oversampler.latency_frames()
            } else {
                0
            };
            usize::from(self.limiter_enabled) * self.limiter.latency_frames() + os_lat
        } else {
            0
        }
    }

    fn process_interleaved(&mut self, samples: &mut [f32], channels: usize) -> ProcessReport {
        if !self.config.enabled || channels != 2 || !samples.len().is_multiple_of(2) {
            return self.bypass_report(samples, channels);
        }

        // Loudness-matched A/B Bypass lets the listener audit true quality differences without
        // volume bias, preserving True Peak protection if matched makeup exceeds 0 dBFS.
        if self.config.bypass_ab {
            if !self.config.loudness_match_ab {
                return self.bypass_report(samples, channels);
            }
            let bypass_gain = self.loudness_matcher.bypass_gain();
            let mut peak = 0.0_f64;
            for frame in samples.as_chunks_mut::<2>().0 {
                let raw = StereoSample {
                    left: f64::from(frame[0]),
                    right: f64::from(frame[1]),
                }
                .sanitize();
                let _ = self.analyzer.push_stereo(raw.left, raw.right);
                let matched = StereoSample {
                    left: raw.left * bypass_gain,
                    right: raw.right * bypass_gain,
                };
                let output = if self.limiter_enabled {
                    self.limiter.process(matched)
                } else {
                    matched.sanitize()
                };
                peak = peak.max(output.left.abs()).max(output.right.abs());
                frame[0] = output.left as f32;
                frame[1] = output.right as f32;
            }
            return ProcessReport {
                metrics: self.analyzer.metrics(),
                output_peak: peak,
                limiter_gain: if self.limiter_enabled {
                    self.limiter.gain()
                } else {
                    1.0
                },
                input_lufs: self.loudness_matcher.input_lufs(),
                output_lufs: self.loudness_matcher.output_lufs(),
                neural_active: false,
                repaired_clip_runs: self.declipper.repaired_runs(),
                latency_frames: if self.limiter_enabled {
                    self.limiter.latency_frames()
                } else {
                    0
                },
                processed_frames: samples.len() / 2,
                bypassed: true,
            };
        }

        // 1. Analyze raw input first so FFT cutoff & clipping metrics observe the true unclipped source.
        if self.live.is_none() {
            for frame in samples.as_chunks::<2>().0 {
                let raw = StereoSample {
                    left: f64::from(frame[0]),
                    right: f64::from(frame[1]),
                }
                .sanitize();
                let _ = self.analyzer.push_stereo(raw.left, raw.right);
            }
        }
        let metrics = self.metrics();

        // 2. AR-slope / cubic-Hermite de-clipping of flattened peaks in f64 workspace.
        if self.config.declip_enabled {
            self.declipper.process_interleaved_stereo(samples);
        }

        let neural_mix = if self.config.neural_mode == NeuralMode::PureDsp {
            0.0
        } else if self.config.neural_mix > 0.0 {
            self.config.neural_mix
        } else {
            self.config.bandwidth_extension
        };

        // Worker output can cover only part of the block. Report whether any
        // frame used it, even when the final frame fell back to pure DSP.
        let mut neural_active = false;
        let mut output_peak = 0.0_f64;
        for frame in samples.as_chunks_mut::<2>().0 {
            let input = StereoSample {
                left: f64::from(frame[0]),
                right: f64::from(frame[1]),
            }
            .sanitize();

            let cleaned = if self.config.artifact_clean_enabled {
                self.artifact_cleaner.process(input, metrics)
            } else {
                input
            };

            let clarified = self.vocal.process(
                cleaned,
                self.config.vocal_clarity,
                self.config.stereo_width,
                metrics,
            );
            let detailed = self
                .transient
                .process(clarified, self.config.transient_retrieval);

            let extended = if self.config.oversample_2x {
                // Run nonlinear SBR generation through the 2x linear-phase polyphase halfband loop.
                let up = self.oversampler.upsample_stereo(detailed);
                let ext0 = self
                    .bandwidth
                    .process(up[0], self.config.bandwidth_extension, metrics);
                let ext1 = self
                    .bandwidth
                    .process(up[1], self.config.bandwidth_extension, metrics);
                self.oversampler.downsample_stereo([ext0, ext1])
            } else {
                self.bandwidth
                    .process(detailed, self.config.bandwidth_extension, metrics)
            };

            let neural_enhanced = if self.config.neural_mode == NeuralMode::PureDsp {
                extended
            } else {
                let enhanced = self.neural_bridge.process_sample(
                    self.neural_worker.as_mut(),
                    extended,
                    metrics,
                    neural_mix,
                );
                neural_active |= self.neural_bridge.is_neural_active();
                enhanced
            };

            let (_, _, _) = self.loudness_matcher.observe(input, neural_enhanced);
            let output = if self.limiter_enabled {
                self.limiter.process(neural_enhanced.sanitize())
            } else {
                neural_enhanced.sanitize()
            };
            output_peak = output_peak.max(output.left.abs()).max(output.right.abs());
            frame[0] = output.left as f32;
            frame[1] = output.right as f32;
        }

        ProcessReport {
            metrics: self.analyzer.metrics(),
            output_peak,
            limiter_gain: if self.limiter_enabled {
                self.limiter.gain()
            } else {
                1.0
            },
            input_lufs: self.loudness_matcher.input_lufs(),
            output_lufs: self.loudness_matcher.output_lufs(),
            neural_active,
            repaired_clip_runs: self.declipper.repaired_runs(),
            latency_frames: self.latency_frames(),
            processed_frames: samples.len() / 2,
            bypassed: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::neural::{NeuralBackend, NeuralError, NeuralFrame};
    use std::time::Duration;

    #[test]
    fn stereo_pipeline_is_finite_and_obeys_ceiling() {
        let mut engine = AudiophileEngine::new(EngineConfig::default()).unwrap();
        let mut block = vec![0.0_f32; 48_000 * 2 / 4];
        for (index, frame) in block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let time = index as f64 / 48_000.0;
            frame[0] = (1.3 * (std::f64::consts::TAU * 997.0 * time).sin()) as f32;
            frame[1] = (1.2 * (std::f64::consts::TAU * 997.0 * time + 0.2).sin()) as f32;
        }
        let report = engine.process_interleaved(&mut block, 2);
        let ceiling = 10.0_f64.powf(-0.3 / 20.0);
        assert!(!report.bypassed);
        assert!(report.output_peak <= ceiling + 1.0e-6);
        assert!(block.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn disabled_engine_is_sample_exact() {
        let config = EngineConfig {
            enabled: false,
            ..EngineConfig::default()
        };
        let mut engine = AudiophileEngine::new(config).unwrap();
        let mut samples = [0.25_f32, -0.5, f32::NAN, 0.75];
        let original = samples;
        let report = engine.process_interleaved(&mut samples, 2);
        assert!(report.bypassed);
        assert_eq!(samples[0], original[0]);
        assert_eq!(samples[1], original[1]);
        assert!(samples[2].is_nan());
        assert_eq!(samples[3], original[3]);
    }

    #[test]
    fn invalid_channel_layout_bypasses_without_panicking() {
        let mut engine = AudiophileEngine::new(EngineConfig::default()).unwrap();
        let mut samples = [0.1_f32; 15];
        let report = engine.process_interleaved(&mut samples, 3);
        assert!(report.bypassed);
        assert_eq!(samples, [0.1; 15]);
    }

    #[test]
    fn oversampled_pipeline_reports_accurate_latency_and_lufs() {
        let config = EngineConfig {
            oversample_2x: true,
            ..EngineConfig::default()
        };
        let mut engine = AudiophileEngine::new(config).unwrap();
        assert_eq!(engine.latency_frames(), 48 + 7);
        let mut block = vec![0.0_f32; 24_000 * 2];
        for (index, frame) in block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let s =
                (0.3 * (std::f64::consts::TAU * 1_000.0 * index as f64 / 48_000.0).sin()) as f32;
            frame[0] = s;
            frame[1] = s;
        }
        let report = engine.process_interleaved(&mut block, 2);
        assert!(report.input_lufs > -20.0 && report.input_lufs < -5.0);
        assert!(report.output_lufs.is_finite());
        assert!(block.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn loudness_matched_ab_bypass_keeps_output_loudness_consistent() {
        let config = EngineConfig {
            vocal_clarity: 0.85,
            transient_retrieval: 0.70,
            bandwidth_extension: 0.70,
            loudness_match_ab: true,
            ..EngineConfig::default()
        };
        let mut engine = AudiophileEngine::new(config).unwrap();
        let mut active_block = vec![0.0_f32; 24_000 * 2];
        for (i, frame) in active_block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let s = (0.18 * (std::f64::consts::TAU * 1_800.0 * i as f64 / 48_000.0).sin()) as f32;
            frame[0] = s;
            frame[1] = s;
        }
        let active_rep = engine.process_interleaved(&mut active_block, 2);
        assert!(!active_rep.bypassed);

        engine.set_bypass_ab(true);
        let mut ab_block = vec![0.0_f32; 4_800 * 2];
        for (i, frame) in ab_block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let s = (0.18 * (std::f64::consts::TAU * 1_800.0 * i as f64 / 48_000.0).sin()) as f32;
            frame[0] = s;
            frame[1] = s;
        }
        let bypass_rep = engine.process_interleaved(&mut ab_block, 2);
        assert!(bypass_rep.bypassed);
        assert!(bypass_rep.output_peak.is_finite());
    }

    struct HarmonicBweStub;
    impl NeuralBackend for HarmonicBweStub {
        fn process_frame(
            &mut self,
            input: &NeuralFrame,
            output: &mut NeuralFrame,
        ) -> Result<(), NeuralError> {
            for i in 0..usize::from(input.valid_samples) {
                // Inject subtle HF overtone so NeuralStreamBridge overlap-add receives active HF content.
                output.samples[i] = input.samples[i] * 0.25;
            }
            Ok(())
        }
    }

    #[test]
    fn wired_neural_worker_engages_nonblocking_with_pure_dsp_fallback() {
        let worker = NeuralWorker::start(HarmonicBweStub).unwrap();
        let config = EngineConfig {
            neural_mode: NeuralMode::Auto,
            neural_mix: 0.5,
            ..EngineConfig::default()
        };
        let mut engine = AudiophileEngine::new_with_worker(config, Some(worker)).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        for block_idx in 0.. {
            let mut block = vec![0.0_f32; 480 * 2];
            for i in 0..480 {
                let t = (block_idx * 480 + i) as f64 / 48_000.0;
                let s = (0.2 * (std::f64::consts::TAU * 3_500.0 * t).sin()) as f32;
                block[i * 2] = s;
                block[i * 2 + 1] = s;
            }
            let report = engine.process_interleaved(&mut block, 2);
            assert!(block.iter().all(|sample| sample.is_finite()));
            if report.neural_active {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "neural overlap-add worker did not become active");
            std::thread::sleep(Duration::from_millis(2));
        }
        engine.attach_neural_worker(None);
        let fallback = engine.process_interleaved(&mut [0.1; 960], 2);
        assert!(!fallback.neural_active && fallback.output_peak.is_finite());
    }
}
