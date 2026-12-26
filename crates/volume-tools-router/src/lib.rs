use std::ptr::NonNull;

use audiophile_engine::{
    AudioProcessor, AudiophileEngine, ContentKind, ContentMetrics, EngineConfig, NeuralMode,
    ProcessReport,
};
use volume_boss_dsp::{
    BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE, BOOST_OUTPUT_MODE_RAW, BiquadCoeffs, BiquadState,
    EQ_BAND_COUNT, MAX_BOOST_PERCENT, NUM_7_1_CHANNELS, SOUND_3D_FLAG_ENABLED, VolumeBossDsp,
    VolumeBossDspReport, loudness_overdrive_sample, pack_eq_state_3d, volume_boss_dsp_create,
    volume_boss_dsp_destroy, volume_boss_dsp_process_7_1_to_stereo_f32,
    volume_boss_dsp_process_f32, volume_boss_dsp_reset, volume_boss_dsp_set_3d_ext,
    volume_boss_dsp_set_3d_params, volume_boss_dsp_set_boost, volume_boss_dsp_set_boost_mode,
    volume_boss_dsp_set_custom_3d_profile, volume_boss_dsp_set_eq,
    volume_boss_dsp_set_hrtf_profile, volume_boss_dsp_set_sample_rate,
    volume_boss_dsp_set_stage_band_elevs, volume_boss_dsp_set_stage_bands,
    volume_boss_dsp_set_stage_params,
};

pub const VIRTUAL_ENDPOINT_NAME: &str = "Volume Tools";
/// Explicit live peak control. Values 1 and 2 in older shared mappings are
/// discarded at the WASAPI boundary. This value never enters the core DSP ABI.
pub const LIVE_CLEAN_MODE: u32 = 3;

// WAVEFORMATEXTENSIBLE speaker positions. Keep these values in one place so
// routing, dialogue output and tests agree on the Windows channel order.
pub const SPEAKER_FRONT_LEFT: u32 = 0x0001;
pub const SPEAKER_FRONT_RIGHT: u32 = 0x0002;
pub const SPEAKER_FRONT_CENTER: u32 = 0x0004;
pub const SPEAKER_LOW_FREQUENCY: u32 = 0x0008;
pub const SPEAKER_BACK_LEFT: u32 = 0x0010;
pub const SPEAKER_BACK_RIGHT: u32 = 0x0020;
pub const SPEAKER_SIDE_LEFT: u32 = 0x0200;
pub const SPEAKER_SIDE_RIGHT: u32 = 0x0400;
pub const SPEAKER_TOP_FRONT_LEFT: u32 = 0x1000;
pub const SPEAKER_TOP_FRONT_RIGHT: u32 = 0x4000;
pub const SPEAKER_TOP_BACK_LEFT: u32 = 0x8000;
pub const SPEAKER_TOP_BACK_RIGHT: u32 = 0x20000;

pub const CHANNEL_MASK_MONO: u32 = SPEAKER_FRONT_CENTER;
pub const CHANNEL_MASK_STEREO: u32 = SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT;
pub const CHANNEL_MASK_5_1: u32 = SPEAKER_FRONT_LEFT
    | SPEAKER_FRONT_RIGHT
    | SPEAKER_FRONT_CENTER
    | SPEAKER_LOW_FREQUENCY
    | SPEAKER_SIDE_LEFT
    | SPEAKER_SIDE_RIGHT;
pub const CHANNEL_MASK_7_1: u32 = CHANNEL_MASK_5_1 | SPEAKER_BACK_LEFT | SPEAKER_BACK_RIGHT;
pub const CHANNEL_MASK_5_1_REAR: u32 = SPEAKER_FRONT_LEFT
    | SPEAKER_FRONT_RIGHT
    | SPEAKER_FRONT_CENTER
    | SPEAKER_LOW_FREQUENCY
    | SPEAKER_BACK_LEFT
    | SPEAKER_BACK_RIGHT;
pub const CHANNEL_MASK_5_1_2: u32 =
    CHANNEL_MASK_5_1 | SPEAKER_TOP_FRONT_LEFT | SPEAKER_TOP_FRONT_RIGHT;
pub const CHANNEL_MASK_7_1_4: u32 = CHANNEL_MASK_7_1
    | SPEAKER_TOP_FRONT_LEFT
    | SPEAKER_TOP_FRONT_RIGHT
    | SPEAKER_TOP_BACK_LEFT
    | SPEAKER_TOP_BACK_RIGHT;

pub fn canonical_channel_mask(channels: usize) -> Option<u32> {
    match channels {
        1 => Some(CHANNEL_MASK_MONO),
        2 => Some(CHANNEL_MASK_STEREO),
        6 => Some(CHANNEL_MASK_5_1),
        8 => Some(CHANNEL_MASK_7_1),
        12 => Some(CHANNEL_MASK_7_1_4),
        _ => None,
    }
}

fn channel_index(mask: u32, bit: u32) -> Option<usize> {
    (mask & bit != 0).then(|| (mask & bit.wrapping_sub(1)).count_ones() as usize)
}

/// Use declared positions, including non-standard orders. Only assume a front
/// pair when the device provides no usable position information.
pub fn dialogue_channel_gains(channels: usize, mask: Option<u32>) -> Vec<f32> {
    let mut gains = vec![0.0; channels];
    if let Some(mask) = mask.filter(|value| value.count_ones() as usize == channels) {
        if let Some(index) = channel_index(mask, SPEAKER_FRONT_CENTER) {
            gains[index] = 1.0;
        } else {
            for bit in [SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT] {
                if let Some(index) = channel_index(mask, bit) {
                    gains[index] = 1.0;
                }
            }
        }
    } else {
        gains.iter_mut().take(2).for_each(|gain| *gain = 1.0);
    }
    gains
}

/// The original shared control keeps the 0..31623 curve. Extend only
/// the protected renderer, without changing persisted volume or the C ABI.
pub fn requested_gain(hundredths: u16, extended: bool) -> f32 {
    let normal = f32::from(hundredths.min(MAX_BOOST_PERCENT)) / 100.;
    if extended && normal > 1. {
        (normal * normal).min(100_000.)
    } else {
        normal
    }
}

pub mod speaker_probe;
mod meter;
mod listening;
pub use listening::Listening;
mod master;
pub use meter::{MeterReading, take_meter, measure_peak};
pub use speaker_probe::{
    CALIBRATION_TEST_CAP_PERCENT, CalibrationProgress, CalibrationStopReason,
    SpeakerCalibrationResult, SpeakerDeviceClass, SpeakerHardwareInfo,
    probe_active_physical_speaker, run_speaker_calibration,
};

#[cfg(target_os = "windows")]
mod driver;
#[cfg(windows)]
mod device_format;
#[cfg(windows)]
pub use device_format::DeviceFormat;
#[cfg(target_os = "windows")]
pub use driver::route_diagnostic;
#[cfg(target_os = "windows")]
mod live;
#[cfg(windows)]
pub use live::diagnostics;
#[cfg(windows)]
pub mod spatial;
#[cfg(target_os = "windows")]
pub use live::{native_latency, route_running};
#[cfg(target_os = "windows")]
mod outputs;
#[cfg(target_os = "windows")]
pub use outputs::{notify_output_change, output_snapshot, select_output, routed_output_id};
#[cfg(target_os = "windows")]
pub use live::{
    ApplicationAudioCapture, check_application_capture,
    dubbing_capture_endpoint_id, request_router_shutdown, restore_physical_default, run_live_route,
    run_live_route_auto, run_live_route_auto_until,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioEndpoint {
    pub id: String,
    pub is_default: bool,
    pub is_virtual: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutePlan {
    pub capture_endpoint_id: String,
    pub render_endpoint_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteReadiness {
    Ready(RoutePlan),
    VirtualDriverMissing,
    PhysicalOutputMissing,
}

pub fn plan_route(endpoints: &[AudioEndpoint]) -> RouteReadiness {
    let Some(capture) = endpoints.iter().find(|endpoint| endpoint.is_virtual) else {
        return RouteReadiness::VirtualDriverMissing;
    };
    let physical = endpoints
        .iter()
        .find(|endpoint| endpoint.is_default && !endpoint.is_virtual)
        .or_else(|| endpoints.iter().find(|endpoint| !endpoint.is_virtual));
    let Some(render) = physical else {
        return RouteReadiness::PhysicalOutputMissing;
    };
    if capture.id == render.id {
        return RouteReadiness::PhysicalOutputMissing;
    }
    RouteReadiness::Ready(RoutePlan {
        capture_endpoint_id: capture.id.clone(),
        render_endpoint_id: render.id.clone(),
    })
}

pub struct RouterDsp {
    engine: NonNull<VolumeBossDsp>,
    speech_mask: SpeechMask,
    dialogue: listening::Dialogue,
    warmth: WarmTone,
    master: master::Master,
    rate: f32,
    #[cfg(windows)]
    pub(crate) height_angle: f32,
    mix_peak: f32,
    tone_peak: f32,
    audiophile: AudiophileEngine,
    last_audiophile_params: u32,
    last_audiophile_report: ProcessReport,
    requested_boost_percent: u32,
    post_gain: f64,
    post_gain_target: f32,
    dub_bed_target: f64,
    extended_boost: bool,
    boost_output_mode: u32,
    live_route_mode: bool,
    effects_requested: bool,
    clear_history_on_bypass: bool,
}

// Static, channel-independent EQ. No envelope or gain control.
struct WarmTone {
    coeffs: [BiquadCoeffs; 3],
    state: [[BiquadState; 3]; NUM_7_1_CHANNELS],
    mix: f32,
    step: f32,
}
impl WarmTone {
    fn new(rate: f32) -> Self {
        Self {
            coeffs: [
                // Preserve bass headroom. Shape the relative balance with cuts only.
                BiquadCoeffs::high_shelf(480.0, rate, -0.45),
                BiquadCoeffs::peaking(3450.0_f32.min(rate * 0.32), rate, 0.95, -3.4),
                BiquadCoeffs::high_shelf(6200.0_f32.min(rate * 0.42), rate, -3.4),
            ],
            state: Default::default(),
            mix: 0.0,
            step: 1.0 / (rate * 0.005).max(1.0),
        }
    }
    fn process(&mut self, samples: &mut [f32], channels: usize, enabled: bool) {
        if !(1..=NUM_7_1_CHANNELS).contains(&channels) || (!enabled && self.mix == 0.0) {
            return;
        }
        for frame in samples.chunks_exact_mut(channels) {
            // Only a manual toggle changes this mix. No level detector or gain envelope.
            self.mix = if enabled { (self.mix + self.step).min(1.0) }
                       else { (self.mix - self.step).max(0.0) };
            if self.mix == 0.0 {
                self.state = Default::default();
                break;
            }
            for (sample, filters) in frame.iter_mut().zip(&mut self.state) {
                let dry = *sample;
                for (state, coeffs) in filters.iter_mut().zip(&self.coeffs) {
                    *sample = state.process(*sample, coeffs);
                }
                if self.mix < 1.0 {
                    *sample = dry + self.mix * (*sample - dry);
                }
            }
        }
    }
}

struct SpeechMask {
    high_pass: BiquadState,
    low_pass: BiquadState,
    high_pass_coeffs: BiquadCoeffs,
    low_pass_coeffs: BiquadCoeffs,
    wet: f32,
    target: f32,
    smoothing: f32,
}

impl SpeechMask {
    fn new(sample_rate: f32) -> Self {
        Self {
            high_pass: BiquadState::default(),
            low_pass: BiquadState::default(),
            high_pass_coeffs: BiquadCoeffs::high_pass(180.0, sample_rate, 0.707),
            low_pass_coeffs: BiquadCoeffs::low_pass(3800.0, sample_rate, 0.707),
            wet: 0.0,
            target: 0.0,
            smoothing: 1.0 / (sample_rate * 0.02).max(1.0),
        }
    }

    fn process(&mut self, samples: &mut [f32], channels: u32) {
        self.process_layout(samples, channels, channels == 2);
    }

    // Stereo can be carried in the first two lanes of an eight-channel
    // scratch frame. A genuine eight-channel source always keeps its own FC.
    fn process_layout(&mut self, samples: &mut [f32], channels: u32, stereo: bool) {
        let channels = channels as usize;
        if !matches!(channels, 2 | 6 | 8 | 12) || (self.wet == 0.0 && self.target == 0.0) {
            return;
        }
        for frame in samples.chunks_exact_mut(channels) {
            self.wet += (self.target - self.wet) * self.smoothing;
            if self.wet < 0.0001 && self.target == 0.0 {
                self.wet = 0.0;
                continue;
            }
            // Discrete dialogue must not leak into otherwise silent front channels.
            let mid = if stereo {
                (frame[0] + frame[1]) * 0.5
            } else {
                frame[2]
            };
            let speech = self.low_pass.process(
                self.high_pass.process(mid, &self.high_pass_coeffs),
                &self.low_pass_coeffs,
            );
            let removed = speech * self.wet;
            if stereo {
                frame[0] -= removed;
                frame[1] -= removed;
            } else {
                frame[2] -= removed;
            }
        }
    }
}

impl RouterDsp {
    pub fn new(sample_rate: f32, boost_percent: u32, spatial_3d: bool) -> Self {
        let sample_rate = if (8000.0..=384000.0).contains(&sample_rate) {
            sample_rate
        } else {
            48_000.0
        };
        let engine = NonNull::new(volume_boss_dsp_create()).expect("DSP allocation failed");
        let bands = [0.0; EQ_BAND_COUNT];
        let requested_boost_percent = boost_percent.min(u32::from(MAX_BOOST_PERCENT));
        // The restoration engine is opt-in through the explicit control block only. Do not let a
        // stale process environment silently re-enable it and reintroduce driver-specific noise.
        let audiophile_enabled = false;
        unsafe {
            volume_boss_dsp_set_sample_rate(engine.as_ptr(), sample_rate);
            volume_boss_dsp_set_boost(
                engine.as_ptr(),
                if audiophile_enabled {
                    100
                } else {
                    requested_boost_percent
                },
            );
            volume_boss_dsp_set_eq(engine.as_ptr(), pack_eq_state_3d(false, spatial_3d, &bands));
            volume_boss_dsp_reset(engine.as_ptr());
        }
        let mut audiophile_config = EngineConfig {
            sample_rate_hz: f64::from(sample_rate),
            enabled: audiophile_enabled,
            neural_mode: NeuralMode::PureDsp,
            ..EngineConfig::default()
        };
        if audiophile_config.bass_mono_hz >= audiophile_config.sample_rate_hz * 0.45 {
            audiophile_config.bass_mono_hz = (audiophile_config.sample_rate_hz * 0.20).max(40.0);
        }
        let mut audiophile = AudiophileEngine::new(audiophile_config)
            .unwrap_or_else(|_| AudiophileEngine::disabled(f64::from(sample_rate)));
        // The restoration engine must never add a second gain stage.
        audiophile.set_limiter_enabled(false);
        let post_gain = if audiophile.is_enabled() {
            requested_boost_percent as f32 / 100.0
        } else {
            1.0
        };
        Self {
            engine,
            speech_mask: SpeechMask::new(sample_rate),
            dialogue: listening::Dialogue::new(sample_rate),
            warmth: WarmTone::new(sample_rate),
            master: master::Master::new(f64::from(sample_rate)),
            rate: sample_rate,
            #[cfg(windows)]
            height_angle: 0.,
            mix_peak: 0.,
            tone_peak: 0.,
            audiophile,
            last_audiophile_params: u32::MAX,
            last_audiophile_report: ProcessReport::default(),
            requested_boost_percent,
            post_gain: f64::from(post_gain),
            post_gain_target: post_gain,
            dub_bed_target: 1.,
            extended_boost: false,
            boost_output_mode: BOOST_OUTPUT_MODE_RAW,
            live_route_mode: false,
            effects_requested: spatial_3d,
            clear_history_on_bypass: false,
        }
    }

    pub fn start_studio(&mut self) {
        self.audiophile.start_analysis();
        if self.rate == 48_000.0 {
            if let Some(worker) = master::model_worker() {
                self.audiophile.attach_neural_worker(Some(worker));
            }
        }
    }

    fn protected(&self) -> bool {
        self.live_route_mode && matches!(self.boost_output_mode,
            volume_boss_dsp::BOOST_OUTPUT_MODE_CLEAN_LIMITER | LIVE_CLEAN_MODE)
    }

    fn legacy_dynamics(&self) -> bool {
        self.protected() && self.boost_output_mode != LIVE_CLEAN_MODE
    }

    pub fn reduction_db(&self) -> f32 { self.master.reduction }

    pub fn set_extended_boost(&mut self, enabled: bool) {
        self.extended_boost = enabled;
    }

    pub fn set_live_route_mode(&mut self, enabled: bool) {
        if self.live_route_mode != enabled {
            self.live_route_mode = enabled;
            self.sync_gain_path(true);
            unsafe { volume_boss_dsp_reset(self.engine.as_ptr()) };
        }
    }

    #[cfg(target_os = "windows")]
    fn clear_pending_output(&mut self) {
        self.post_gain = 0.0;
        self.height_angle = 0.;
        self.dub_bed_target = 1.;
        self.master.reset();
        self.speech_mask.high_pass = Default::default();
        self.speech_mask.low_pass = Default::default();
        self.speech_mask.wet = 0.;
        self.last_audiophile_report = ProcessReport::default();
        self.dialogue = listening::Dialogue::new(self.rate);
        unsafe { volume_boss_dsp_reset(self.engine.as_ptr()) };
        self.audiophile.reset();
        self.warmth.state = Default::default();
    }

    // No preset, spatial processing, tone, restoration or speech filter in
    // ordinary playback. Finish only the manual switch fades to avoid a pop.
    fn spatial_fade_active(&mut self) -> bool {
        // SAFETY: only this route's audio thread can access the DSP.
        unsafe { self.engine.as_mut().spatial_fade_active() }
    }

    fn direct_playback(&mut self) -> bool {
        if !self.live_route_mode || self.effects_requested || self.audiophile.is_enabled()
            || self.warmth.mix != 0.0 || self.speech_mask.target != 0.0 || self.speech_mask.wet != 0.0
        {
            self.clear_history_on_bypass = true;
            return false;
        }
        if self.clear_history_on_bypass {
            // SAFETY: RouterDsp owns the engine exclusively on the audio thread.
            if self.spatial_fade_active() {
                return false;
            }
            unsafe { volume_boss_dsp_reset(self.engine.as_ptr()) };
            self.speech_mask.high_pass = Default::default();
            self.speech_mask.low_pass = Default::default();
            self.clear_history_on_bypass = false;
        }
        true
    }

    fn direct_output(&mut self, samples: &mut [f32], channels: usize) -> VolumeBossDspReport {
        self.mix_peak = meter::peak(samples);
        self.tone_peak = self.mix_peak;
        let (peak, clipped_samples) = self.master_output(samples, channels);
        VolumeBossDspReport { peak, clipped_samples, status: 0 }
    }

    pub fn process_interleaved(
        &mut self,
        samples: &mut [f32],
        channels: u32,
    ) -> VolumeBossDspReport {
        if channels != 0 && samples.len().is_multiple_of(channels as usize) {
            self.audiophile.observe_live(samples, channels as usize);
            if (channels <= 8 || channels == 12) && self.direct_playback() {
                return self.direct_output(samples, channels as usize);
            }
            if matches!(channels, 2 | 6 | 8 | 12)
                && (self.speech_mask.target > 0.0 || self.speech_mask.wet > 0.0)
            {
                // The mask precedes the core DSP's input sanitation. Keep invalid
                // samples out of the mask's persistent filter state as well.
                for sample in samples.iter_mut() {
                    *sample = if sample.is_finite() {
                        sample.clamp(-8.0, 8.0)
                    } else {
                        0.0
                    };
                }
            }
            self.speech_mask.process(samples, channels);
        }
        let mut report = unsafe {
            volume_boss_dsp_process_f32(
                self.engine.as_ptr(),
                samples.as_mut_ptr(),
                samples.len(),
                channels,
            )
        };
        if report.status == 0 && channels == 2 && self.audiophile.is_enabled() {
            let enhanced = if self.live_route_mode && !self.legacy_dynamics() {
                self.audiophile.process_fixed_stereo(samples)
            } else {
                self.audiophile.process_interleaved(samples, 2)
            };
            self.last_audiophile_report = enhanced;
        }
        if report.status == 0 {
            self.finish_output(samples, channels as usize, &mut report);
        }
        report
    }

    pub fn update(&mut self, boost_percent: u32, packed_eq: u32) {
        self.requested_boost_percent = boost_percent.min(u32::from(MAX_BOOST_PERCENT));
        self.effects_requested =
            packed_eq & (SOUND_3D_FLAG_ENABLED | volume_boss_dsp::EQ_FLAG_ENABLED) != 0;
        self.sync_gain_path(false);
        unsafe {
            volume_boss_dsp_set_eq(self.engine.as_ptr(), packed_eq);
        }
    }

    pub fn set_3d_params(&mut self, packed_3d: u32) {
        unsafe {
            volume_boss_dsp_set_3d_params(self.engine.as_ptr(), packed_3d);
        }
    }

    pub fn set_3d_ext(&mut self, packed_ext: u32) {
        unsafe {
            volume_boss_dsp_set_3d_ext(self.engine.as_ptr(), packed_ext);
        }
    }

    pub fn set_custom_3d_profile(&mut self, lo: u32, hi: u32) {
        unsafe {
            volume_boss_dsp_set_custom_3d_profile(self.engine.as_ptr(), lo, hi);
        }
    }

    pub fn set_stage_params(&mut self, packed_stage: u32) {
        unsafe {
            volume_boss_dsp_set_stage_params(self.engine.as_ptr(), packed_stage);
        }
    }

    pub fn set_stage_bands(&mut self, packed_bands: u32) {
        unsafe {
            volume_boss_dsp_set_stage_bands(self.engine.as_ptr(), packed_bands);
        }
    }

    pub fn set_stage_band_elevs(&mut self, packed_elevs: u32) {
        unsafe {
            volume_boss_dsp_set_stage_band_elevs(self.engine.as_ptr(), packed_elevs);
        }
    }

    pub fn set_mask_percent(&mut self, percent: u32) {
        self.speech_mask.target = percent.min(100) as f32 / 100.0 * 0.90;
    }

    // Only the dubbing guard requests a dip in the whole backing track.
    // Callers using the speech filter alone keep the other channels intact.
    #[cfg(target_os = "windows")]
    fn set_dubbing_percent(&mut self, percent: u32) {
        self.set_mask_percent(percent);
        self.dub_bed_target = master::duck_target(percent.min(100) as f32 / 100.);
    }

    pub fn prepare_listening(&mut self, pcm: &mut [f32], channels: usize, settings: Listening) {
        // SAFETY: the audio thread owns this engine for the full route.
        unsafe { self.engine.as_mut().tune_headphones(settings.head_pct, settings.pinna_pct); }
        self.dialogue.process(pcm, channels, settings);
    }

    pub fn set_hrtf_profile(&mut self, profile_id: u32) {
        unsafe {
            volume_boss_dsp_set_hrtf_profile(self.engine.as_ptr(), profile_id);
        }
    }

    pub fn set_audiophile_enabled(&mut self, enabled: bool) {
        let changed = self.audiophile.is_enabled() != enabled;
        self.audiophile.set_enabled(enabled);
        self.sync_gain_path(changed && !self.live_route_mode);
    }

    pub fn set_boost_output_mode(&mut self, mode: u32) {
        let clamped = if mode == LIVE_CLEAN_MODE { mode } else { mode.min(BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE) };
        if self.boost_output_mode != clamped {
            self.master.reset();
            self.boost_output_mode = clamped;
            if !self.protected() {
                // Never transfer an extended protected gain to raw playback.
                self.post_gain = self.post_gain.min(f64::from(self.post_gain_target));
            }
        }
        self.audiophile.set_limiter_enabled(false);
        // The core renders at unity on the live route.
        let core_mode = if clamped == BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE {
            BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE
        } else {
            BOOST_OUTPUT_MODE_RAW
        };
        unsafe {
            volume_boss_dsp_set_boost_mode(self.engine.as_ptr(), core_mode);
        }
    }

    pub fn set_audiophile_params(&mut self, packed: u32) {
        if packed == self.last_audiophile_params {
            return;
        }
        self.last_audiophile_params = packed;
        let requested = (packed >> 30) & 3;
        let mode = if self.live_route_mode && requested == BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE {
            BOOST_OUTPUT_MODE_RAW
        } else { requested };
        self.set_boost_output_mode(mode);
        if packed == 0 {
            let changed = self.audiophile.is_enabled();
            self.audiophile.set_enabled(false);
            self.sync_gain_path(changed && !self.live_route_mode);
            return;
        }
        let mut cfg = self.audiophile.config();
        let want_enabled = (packed & (1 << 0)) != 0;
        cfg.enabled = want_enabled;
        cfg.bypass_ab = (packed & (1 << 1)) != 0;
        cfg.loudness_match_ab = (packed & (1 << 2)) != 0;
        cfg.declip_enabled = (packed & (1 << 4)) != 0;
        cfg.artifact_clean_enabled = (packed & (1 << 5)) != 0;
        cfg.oversample_2x = (packed & (1 << 6)) != 0;
        cfg.neural_mode = if self.legacy_dynamics() && (packed >> 7) & 3 == 0 {
            NeuralMode::Auto
        } else { NeuralMode::PureDsp };
        cfg.vocal_clarity = f64::from(((packed >> 9) & 0x7f).min(100)) / 100.0;
        cfg.transient_retrieval = f64::from(((packed >> 16) & 0x7f).min(100)) / 100.0;
        cfg.bandwidth_extension = f64::from(((packed >> 23) & 0x7f).min(100)) / 100.0;
        let enabled_changed = cfg.enabled != self.audiophile.is_enabled();
        if enabled_changed {
            self.audiophile.set_enabled(cfg.enabled);
        }
        self.audiophile.update_tunings(cfg);
        self.sync_gain_path(enabled_changed && !self.live_route_mode);
    }

    pub fn audiophile_telemetry_packed(&self) -> u64 {
        let rep = self.last_audiophile_report;
        let m = rep.metrics;
        let active = u64::from(self.audiophile.is_enabled() && !rep.bypassed);
        let cutoff = (m.codec_cutoff_hz.round() as i64).clamp(0, 65535) as u64;
        let content = match m.content {
            ContentKind::Music => 0_u64,
            ContentKind::Speech => 1_u64,
            ContentKind::GameCinema => 2_u64,
        };
        let out_tenths = ((-rep.output_lufs.clamp(-100.0, 0.0) * 10.0).round() as u64).min(0x3ff);
        let in_tenths = ((-rep.input_lufs.clamp(-100.0, 0.0) * 10.0).round() as u64).min(0x3ff);
        let clip_runs = rep.repaired_clip_runs.min(0x3f_ffff);
        cutoff
            | (content << 16)
            | (u64::from(m.full_bandwidth) << 18)
            | (u64::from(m.brickwalled) << 19)
            | (u64::from(rep.neural_active) << 20)
            | (active << 21)
            | (out_tenths << 22)
            | (in_tenths << 32)
            | (clip_runs << 42)
    }

    pub fn audiophile_metrics(&self) -> ContentMetrics {
        self.audiophile.metrics()
    }

    pub fn audiophile_latency_frames(&self) -> usize {
        self.audiophile.latency_frames()
    }

    pub(crate) fn output_latency_frames(&self) -> usize {
        if self.protected() {
            self.master.latency_frames()
        } else {
            0
        }
    }

    pub fn process_7_1_to_stereo(
        &mut self,
        in_samples: &mut [f32],
        out_stereo: &mut Vec<f32>,
    ) -> VolumeBossDspReport {
        self.process_expanded_to_stereo(in_samples, out_stereo, false)
    }

    fn process_expanded_to_stereo(
        &mut self,
        in_samples: &mut [f32],
        out_stereo: &mut Vec<f32>,
        stereo_source: bool,
    ) -> VolumeBossDspReport {
        if in_samples.len().is_multiple_of(NUM_7_1_CHANNELS) {
            self.audiophile.observe_live(in_samples, NUM_7_1_CHANNELS);
            if self.direct_playback() {
                // Keep FL/FR untouched for stereo carried in a 7.1 container.
                // Fold genuine center and surrounds only when present.
                out_stereo.clear();
                for frame in in_samples.as_chunks::<NUM_7_1_CHANNELS>().0 {
                    if frame[2..].iter().all(|v| *v == 0.0) {
                        out_stereo.extend_from_slice(&frame[..2]);
                    } else {
                        let (left, right) =
                            volume_boss_dsp::binaural_hrir::downmix_7_1_to_stereo_itu(frame);
                        out_stereo.extend_from_slice(&[left, right]);
                    }
                }
                return self.direct_output(out_stereo, 2);
            }
            if self.speech_mask.target > 0.0 || self.speech_mask.wet > 0.0 {
                for sample in in_samples.iter_mut() {
                    *sample = if sample.is_finite() {
                        sample.clamp(-8.0, 8.0)
                    } else {
                        0.0
                    };
                }
            }
            self.speech_mask
                .process_layout(in_samples, NUM_7_1_CHANNELS as u32, stereo_source);
        }
        let frames = in_samples.len() / NUM_7_1_CHANNELS;
        out_stereo.resize(frames * 2, 0.0);
        let mut report = unsafe {
            volume_boss_dsp_process_7_1_to_stereo_f32(
                self.engine.as_ptr(),
                in_samples.as_ptr(),
                in_samples.len(),
                out_stereo.as_mut_ptr(),
                out_stereo.len(),
            )
        };
        if report.status == 0 && self.audiophile.is_enabled() {
            let enhanced = if self.live_route_mode && !self.legacy_dynamics() {
                self.audiophile.process_fixed_stereo(out_stereo)
            } else {
                self.audiophile.process_interleaved(out_stereo, 2)
            };
            self.last_audiophile_report = enhanced;
        }
        if report.status == 0 {
            self.finish_output(out_stereo, 2, &mut report);
        }
        report
    }

    fn finish_output(
        &mut self,
        samples: &mut [f32],
        channels: usize,
        report: &mut VolumeBossDspReport,
    ) {
        if self.live_route_mode {
            self.mix_peak = report.peak;
            let enabled = self.audiophile.is_enabled() && self.last_audiophile_params & 3 == 1;
            if !self.legacy_dynamics() { self.warmth.process(samples, channels, enabled); }
            self.tone_peak = meter::peak(samples);
        }
        if self.live_route_mode || self.audiophile.is_enabled() {
            (report.peak, report.clipped_samples) = self.master_output(samples, channels);
        }
    }

    fn sync_gain_path(&mut self, immediate: bool) {
        let use_post_gain = self.live_route_mode || self.audiophile.is_enabled();
        unsafe {
            volume_boss_dsp_set_boost(
                self.engine.as_ptr(),
                if use_post_gain {
                    100
                } else {
                    self.requested_boost_percent
                },
            );
        }
        self.post_gain_target = if use_post_gain {
            self.requested_boost_percent as f32 / 100.0
        } else {
            1.0
        };
        if immediate {
            self.post_gain = f64::from(self.post_gain_target);
        }
    }

    fn master_output(&mut self, samples: &mut [f32], channels: usize) -> (f32, u32) {
        let frames = samples.len() / channels.max(1);
        if frames == 0 {
            return (0.0, 0);
        }
        if self.protected() {
            let legacy = self.legacy_dynamics();
            let restore = legacy && self.audiophile.is_enabled() && self.last_audiophile_params & 3 == 1;
            let extended = legacy && self.extended_boost;
            let mut gain = master::Gain {
                current: self.post_gain,
                target: f64::from(requested_gain(
                    self.requested_boost_percent as u16, extended,
                )),
                extended_from: extended.then_some(f64::from(self.post_gain_target)),
            };
            let result = self.master.process(
                samples, channels, &mut gain,
                restore, self.speech_mask.target / 0.90,
            );
            self.post_gain = gain.current;
            return result;
        }
        let target = f64::from(self.post_gain_target);
        let gain_step = (target - self.post_gain) / frames as f64;
        let mut peak = 0.0_f32;
        let mut over_range = 0_u32;
        for frame in samples.chunks_exact_mut(channels) {
            let gain = if self.live_route_mode {
                self.post_gain = self.master.manual_gain(self.post_gain, target);
                self.post_gain * self.master.next_duck(self.dub_bed_target)
            } else {
                self.post_gain += gain_step;
                self.post_gain
            };
            for sample in frame {
                let mut out = *sample * gain as f32;
                if self.boost_output_mode == BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE
                    && self.post_gain > 1.0001
                {
                    out = loudness_overdrive_sample(out);
                }
                *sample = if out.is_finite() { out } else { 0.0 };
                peak = peak.max(sample.abs());
                over_range = over_range.saturating_add(u32::from(sample.abs() > 1.0));
            }
        }
        if !self.live_route_mode {
            self.post_gain = target;
        }
        (peak, over_range)
    }
}

impl Drop for RouterDsp {
    fn drop(&mut self) {
        unsafe { volume_boss_dsp_destroy(self.engine.as_ptr()) };
    }
}

#[cfg(target_os = "windows")]
pub fn enumerate_render_endpoints() -> Result<Vec<AudioEndpoint>, String> {
    use wasapi::{DeviceEnumerator, Direction, Role};

    let _com = live::ComGuard::enter()?;
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    let default_id = enumerator
        .get_default_device_for_role(Direction::Render, Role::Multimedia)
        .ok()
        .and_then(|device| device.get_id().ok());
    let collection = enumerator
        .get_device_collection(Direction::Render)
        .map_err(|error| format!("render endpoint enumeration failed: {error}"))?;

    let configured_virtual_id = live::virtual_endpoint_id().ok();

    let mut endpoints = Vec::new();
    for result in &collection {
        let Ok(device) = result else {
            continue;
        };
        let Ok(id) = device.get_id() else {
            continue;
        };
        let name = device.get_friendlyname().unwrap_or_default();
        let is_virt = configured_virtual_id.as_deref() == Some(id.as_str());
        if !is_virt && live::virtual_or_reserved(&id, &name) {
            continue;
        }
        endpoints.push(AudioEndpoint {
            is_default: default_id.as_deref() == Some(id.as_str()),
            is_virtual: is_virt,
            id,
        });
    }
    Ok(endpoints)
}

#[cfg(not(target_os = "windows"))]
pub fn enumerate_render_endpoints() -> Result<Vec<AudioEndpoint>, String> {
    Err("audio endpoint probing is only supported on Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_mask_targets_center_voice_band_without_lowering_stereo_sides() {
        let mut mask = SpeechMask::new(48_000.0);
        mask.target = 0.90;
        let mut center = Vec::with_capacity(48_000 * 2);
        let mut sides = Vec::with_capacity(48_000 * 2);
        let mut bass = Vec::with_capacity(48_000 * 2);
        for i in 0..48_000 {
            let voice = (i as f32 * 2.0 * std::f32::consts::PI * 1000.0 / 48_000.0).sin() * 0.5;
            let low = (i as f32 * 2.0 * std::f32::consts::PI * 80.0 / 48_000.0).sin() * 0.5;
            center.extend([voice, voice]);
            sides.extend([voice, -voice]);
            bass.extend([low, low]);
        }
        let mut original_center = center.clone();
        let original_sides = sides.clone();
        let original_bass = bass.clone();
        mask.process(&mut center, 2);
        mask.process(&mut sides, 2);
        mask.process(&mut bass, 2);
        let rms = |signal: &[f32]| {
            (signal[48_000..].iter().map(|x| x * x).sum::<f32>() / signal[48_000..].len() as f32)
                .sqrt()
        };
        assert!(rms(&center) < rms(&original_center) * 0.45);
        assert!(rms(&bass) > rms(&original_bass) * 0.70);
        assert!(rms(&sides) > rms(&original_sides) * 0.99);
        for (output, input) in sides
            .as_chunks::<2>()
            .0
            .iter()
            .zip(original_sides.as_chunks::<2>().0)
        {
            assert!(((output[0] - output[1]) - (input[0] - input[1])).abs() < 1e-5);
        }
        mask.target = 0.0;
        mask.process(&mut original_center, 2);
        assert!(mask.wet < 0.01);
    }

    #[test]
    fn speech_mask_handles_multichannel_beds_without_touching_lfe_or_height() {
        for channels in [6usize, 8, 12] {
            let mut mask = SpeechMask::new(48_000.0);
            mask.target = 0.90;
            let mut samples = vec![0.0_f32; 48_000 * channels];
            for (i, frame) in samples.chunks_exact_mut(channels).enumerate() {
                let voice = (i as f32 * 2.0 * std::f32::consts::PI * 1000.0 / 48_000.0).sin() * 0.5;
                frame[0] = voice;
                frame[1] = voice;
                frame[2] = voice;
                frame[3] = 0.25;
                if channels >= 8 {
                    frame[6] = 0.125;
                    frame[7] = -0.125;
                }
                if channels == 12 {
                    frame[8] = 0.2;
                    frame[9] = -0.2;
                    frame[10] = 0.15;
                    frame[11] = -0.15;
                }
            }
            let original = samples.clone();
            mask.process(&mut samples, channels as u32);
            let rms = |channel: usize, signal: &[f32]| {
                (signal
                    .chunks_exact(channels)
                    .skip(48_000 / 2)
                    .map(|frame| frame[channel] * frame[channel])
                    .sum::<f32>()
                    / (48_000 / 2) as f32)
                    .sqrt()
            };
            assert!(
                rms(2, &samples) < rms(2, &original) * 0.55,
                "channels={channels}"
            );
            for (out, input) in samples
                .chunks_exact(channels)
                .zip(original.chunks_exact(channels))
            {
                assert_eq!(&out[..2], &input[..2]);
                assert_eq!(&out[3..], &input[3..]);
            }
        }
    }

    #[test]
    fn live_multichannel_route_attenuates_center_and_preserves_other_channels() {
        for n in [6usize, 8] {
            let mut dsp = RouterDsp::new(48_000., 100, false);
            dsp.set_live_route_mode(true);
            dsp.set_mask_percent(100);
            let mut data = vec![0.; 12_000 * n];
            for (i, frame) in data.chunks_exact_mut(n).enumerate() {
                frame[2] = 0.1 * (std::f32::consts::TAU * i as f32 / 48.).sin();
                frame[3..].fill(0.03);
            }
            let before = data.clone();
            assert_eq!(dsp.process_interleaved(&mut data, n as u32).status, 0);
            let mut peak = 0.0f32;
            for (a, b) in data.chunks_exact(n).zip(before.chunks_exact(n)).skip(6000) {
                peak = peak.max(a[2].abs());
                assert_eq!(&a[0..2], &b[0..2]);
                assert_eq!(&a[3..], &b[3..]);
            }
            assert!(peak < 0.055, "{n} channels, peak {peak}");
        }
    }

    #[test]
    fn dialogue_channel_gains_keep_surround_lfe_and_height_silent() {
        assert_eq!(dialogue_channel_gains(2, Some(0x18)), [0., 0.]);
        assert_eq!(dialogue_channel_gains(2, Some(0x0c)), [1., 0.]);
        assert_eq!(dialogue_channel_gains(8, Some(CHANNEL_MASK_5_1_2))[2], 1.);
        assert_eq!(
            dialogue_channel_gains(6, Some(CHANNEL_MASK_7_1)),
            dialogue_channel_gains(6, None)
        );
        assert_eq!(
            dialogue_channel_gains(1, Some(CHANNEL_MASK_MONO)),
            vec![1.0]
        );
        assert_eq!(
            dialogue_channel_gains(2, Some(CHANNEL_MASK_STEREO)),
            vec![1.0, 1.0]
        );
        assert_eq!(
            dialogue_channel_gains(6, Some(CHANNEL_MASK_5_1)),
            vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(
            dialogue_channel_gains(8, Some(CHANNEL_MASK_7_1)),
            vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(
            dialogue_channel_gains(12, Some(CHANNEL_MASK_7_1_4)),
            vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(
            dialogue_channel_gains(6, None),
            vec![1.0, 1.0, 0.0, 0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn protected_volume_slew_is_independent_of_short_packet_size() {
        for rate in [44100, 48000, 96000, 192000] {
            let mut gains = Vec::new();
            for packet in [1, 16, 48] {
                let mut dsp = RouterDsp::new(rate as f32, 100, false);
                dsp.set_live_route_mode(true);
                dsp.set_boost_output_mode(volume_boss_dsp::BOOST_OUTPUT_MODE_CLEAN_LIMITER);
                dsp.set_extended_boost(true);
                dsp.update(31623, 0);
                for _ in 0..(480 / packet) {
                    let mut data = [0.00001; 96];
                    dsp.master_output(&mut data[..packet*2], 2);
                }
                gains.push(dsp.post_gain);
            }
            assert!(gains[0] > 1. && gains[0] < 6.);
            assert!(gains.iter().all(|g| (g - gains[0]).abs() < 0.001));
        }
    }

    #[test]
    fn live_gain_ramp_matches_across_packet_boundaries_in_both_directions() {
        fn render(packet: usize) -> Vec<f32> {
            let mut dsp = RouterDsp::new(48000., 100, false);
            dsp.set_live_route_mode(true);
            dsp.set_audiophile_params(1 << 30);
            dsp.set_extended_boost(true);
            let mut output = Vec::new();
            for request in [400, 100] {
                dsp.update(request, 0);
                let mut section = vec![0.02; 16000];
                for chunk in section.chunks_mut(packet) {
                    dsp.process_interleaved(chunk, 1);
                }
                output.extend(section);
            }
            output
        }
        let reference = render(480);
        for packet in [7, 127, 4096] {
            assert_eq!(reference, render(packet));
        }
        assert!((reference[15999] - 0.32).abs() < 1e-5);
        assert!((reference[31999] - 0.02).abs() < 1e-5);
    }

    #[test]
    fn raw_live_gain_follows_the_clock_through_packet_and_control_updates() {
        fn render(rate: usize, packet: usize) -> Vec<f32> {
            let mut dsp = RouterDsp::new(rate as f32, 100, false);
            dsp.set_live_route_mode(true);
            let mut output = Vec::new();
            for request in [31_623, 100] {
                let mut pcm = vec![0.001; rate / 10 * 2];
                for (i, chunk) in pcm.chunks_mut(packet * 2).enumerate() {
                    // WASAPI refreshes the settings for every capture batch.
                    dsp.update(request, 0);
                    // Change a tuning bit to force a control refresh mid-ramp.
                    dsp.set_audiophile_params(((i & 1) as u32) << 9);
                    dsp.process_interleaved(chunk, 2);
                }
                assert!(pcm.chunks_exact(2).all(|f| f[0] == f[1]));
                assert_eq!(pcm.last(), Some(&(0.001 * (request as f32 / 100.))));
                output.extend(pcm);
            }
            output
        }
        for rate in [44_100, 48_000, 96_000] {
            let reference = render(rate, 480);
            for packet in [1, 7, 127, 4096] {
                assert!(reference == render(rate, packet), "{rate} Hz, packet {packet}");
            }
            // A +50 dB step takes several packets. Halfway through the
            // first 100 ms the same gain should be reached at every rate.
            let midpoint = reference[rate / 10 - 2];
            assert!((midpoint - 0.199).abs() < 1e-6, "{rate}: {midpoint}");
        }
    }

    #[test]
    fn stream_reset_removes_speech_filter_history() {
        let mut dsp = RouterDsp::new(48000., 1000, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1 << 30);
        dsp.set_mask_percent(100);
        let mut speech = vec![0.; 4096];
        speech[4094..].fill(0.7);
        dsp.process_interleaved(&mut speech, 2);
        dsp.clear_pending_output();
        let mut silence = [0.; 960];
        dsp.process_interleaved(&mut silence, 2);
        assert!(silence.iter().all(|&x| x == 0.));
    }

    #[test]
    fn silent_input_never_creates_a_tone_at_any_boost() {
        for spatial in [false, true] {
            let mut dsp = RouterDsp::new(48_000.0, 100, spatial);
            let eq = pack_eq_state_3d(false, spatial, &[0.0; EQ_BAND_COUNT]);
            for boost in [100, 200, 532, 1414, 3761, 10_000, 100] {
                dsp.update(boost, eq);
                let mut samples = [0.0; 960];
                for _ in 0..100 {
                    assert_eq!(dsp.process_interleaved(&mut samples, 2).status, 0);
                    assert!(samples.iter().all(|sample| *sample == 0.0));
                }
            }
        }
    }

    #[test]
    fn route_uses_virtual_capture_and_default_physical_output() {
        let endpoints = vec![
            AudioEndpoint {
                id: "speaker".into(),
                is_default: true,
                is_virtual: false,
            },
            AudioEndpoint {
                id: "virtual".into(),
                is_default: false,
                is_virtual: true,
            },
        ];
        assert_eq!(
            plan_route(&endpoints),
            RouteReadiness::Ready(RoutePlan {
                capture_endpoint_id: "virtual".into(),
                render_endpoint_id: "speaker".into(),
            })
        );
    }

    #[test]
    fn route_never_loops_virtual_output_back_into_itself() {
        let endpoints = vec![AudioEndpoint {
            id: "virtual".into(),
            is_default: true,
            is_virtual: true,
        }];
        assert_eq!(
            plan_route(&endpoints),
            RouteReadiness::PhysicalOutputMissing
        );
    }

    #[test]
    fn boost_is_applied_by_router_dsp() {
        let mut dsp = RouterDsp::new(48_000.0, 200, false);
        let mut samples = [0.1_f32, -0.1];
        let report = dsp.process_interleaved(&mut samples, 2);
        assert_eq!(report.status, 0);
        assert!(samples[0] > 0.19 && samples[1] < -0.19, "{samples:?}");
    }

    #[test]
    fn audiophile_engine_is_explicitly_toggleable_without_hidden_limiter() {
        let mut dsp = RouterDsp::new(48_000.0, 100, false);
        dsp.set_audiophile_params(1 | (1 << 1) | (1 << 2));
        assert_eq!(dsp.audiophile_latency_frames(), 0);
        let mut samples = vec![1.20_f32; 8_192];
        let report = dsp.process_interleaved(&mut samples, 2);
        assert_eq!(report.status, 0);
        assert!(report.peak > 1.10, "peak={}", report.peak);
        assert!(report.clipped_samples > 0);
        assert!(samples.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn audiophile_restore_does_not_limit_requested_linear_post_gain() {
        let mut dsp = RouterDsp::new(48_000.0, 800, false);
        dsp.set_audiophile_params(1 | (1 << 1) | (1 << 2) | (1 << 3));
        let mut samples = Vec::with_capacity(8_192);
        for i in 0..4_096 {
            let sample = (i as f32 * 2.0 * std::f32::consts::PI * 440.0 / 48_000.0).sin() * 0.20;
            samples.extend([sample, sample]);
        }

        let report = dsp.process_interleaved(&mut samples, 2);

        assert_eq!(report.status, 0);
        assert!(
            report.peak > 1.20,
            "linear post-gain was limited: {}",
            report.peak
        );
        assert!(report.clipped_samples > 0);
        assert!(samples.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn invalid_capture_samples_do_not_poison_spatial_processing_with_mask() {
        let mut dirty = RouterDsp::new(48_000.0, 600, true);
        let mut clean = RouterDsp::new(48_000.0, 600, true);
        dirty.set_mask_percent(75);
        clean.set_mask_percent(75);
        dirty.process_interleaved(&mut [f32::NAN, f32::INFINITY, f32::MAX, -f32::MAX], 2);
        clean.process_interleaved(&mut [0.0, 0.0, 8.0, -8.0], 2);

        let mut actual = [0.2; 2048];
        let mut expected = actual;
        dirty.process_interleaved(&mut actual, 2);
        clean.process_interleaved(&mut expected, 2);
        assert!(expected.iter().any(|sample| sample.abs() > 0.01));
        assert_eq!(actual, expected);
        assert!(actual.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn router_dsp_processes_8_channel_7_1_into_binaural_stereo_with_speech_mask() {
        let mut dsp = RouterDsp::new(48_000.0, 150, true);
        dsp.set_hrtf_profile(2);
        dsp.set_mask_percent(100);
        let frames = 256usize;
        let mut in_7_1 = vec![0.0_f32; frames * 8];
        let center_tone = volume_boss_dsp::generate_sine_wave(900.0, 48_000.0, frames, 0.4);
        let side_tone = volume_boss_dsp::generate_sine_wave(3_000.0, 48_000.0, frames, 0.35);
        for i in 0..frames {
            // Voice in FC (2) + side step in SL (6)
            in_7_1[i * 8 + 2] = center_tone[i];
            in_7_1[i * 8 + 6] = side_tone[i];
        }
        let mut out_stereo = Vec::new();
        let report = dsp.process_7_1_to_stereo(&mut in_7_1, &mut out_stereo);
        assert_eq!(report.status, 0);
        assert_eq!(out_stereo.len(), frames * 2);
        assert!(out_stereo.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn live_binaural_max_boost_stays_finite() {
        let mut dsp = RouterDsp::new(48_000.0, 1_000, true);
        dsp.set_live_route_mode(true);
        let mut in_7_1 = vec![0.0_f32; 1_024 * 8];
        for frame in in_7_1.as_chunks_mut::<8>().0 {
            frame[2] = 0.10;
            frame[6] = 0.08;
        }
        let mut out_stereo = Vec::new();
        let report = dsp.process_7_1_to_stereo(&mut in_7_1, &mut out_stereo);

        assert_eq!(report.status, 0);
        assert!(report.peak > 0.4, "peak={}", report.peak);
        assert!(out_stereo.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn live_boost_keeps_linear_gain_and_reports_overload() {
        let mut dsp_500 = RouterDsp::new(48_000.0, 500, false);
        dsp_500.set_live_route_mode(true);
        let mut quiet_500 = vec![0.08_f32; 512 * 2];
        let rep_500 = dsp_500.process_interleaved(&mut quiet_500, 2);

        let mut dsp_1000 = RouterDsp::new(48_000.0, 1_000, false);
        dsp_1000.set_live_route_mode(true);
        let mut quiet_1000 = vec![0.08_f32; 512 * 2];
        let rep_1000 = dsp_1000.process_interleaved(&mut quiet_1000, 2);

        assert_eq!(rep_500.status, 0);
        assert_eq!(rep_1000.status, 0);
        assert!(
            rep_1000.peak > rep_500.peak * 1.9,
            "1000% boost must genuinely amplify above 500%: p500={}, p1000={}",
            rep_500.peak,
            rep_1000.peak
        );

        let mut loud_1000 = vec![0.14_f32; 512 * 2];
        let report = dsp_1000.process_interleaved(&mut loud_1000, 2);
        assert_eq!(report.status, 0);
        assert!(
            (report.peak - 1.4).abs() < 1e-5 && report.clipped_samples == 1024,
            "output gain changed: {}",
            report.peak
        );
        assert!(loud_1000.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn raw_live_boost_has_no_limiter_or_lookahead_delay() {
        let mut dsp = RouterDsp::new(48_000.0, 1_000, false);
        dsp.set_live_route_mode(true);
        assert_eq!(dsp.output_latency_frames(), 0);
        let mut samples = vec![0.14_f32; 64 * 2];
        let report = dsp.process_interleaved(&mut samples, 2);
        assert_eq!(report.status, 0);
        assert!((report.peak - 1.4).abs() < 1e-5);
        assert_eq!(report.clipped_samples, samples.len() as u32);
        assert!(samples.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn spatial_engine_produces_stereo_width_and_echo_tail() {
        let mut dsp = RouterDsp::new(48_000.0, 100, true);
        let mut impulse = vec![0.0_f32; 4096];
        impulse[0] = 0.5;
        impulse[1] = 0.0;
        dsp.process_interleaved(&mut impulse, 2);
        let width = impulse
            .as_chunks::<2>()
            .0
            .iter()
            .map(|frame| (frame[0] - frame[1]).abs())
            .fold(0.0_f32, f32::max);
        let mut tail = vec![0.0_f32; 4096];
        dsp.process_interleaved(&mut tail, 2);
        let tail_energy: f32 = tail.iter().map(|sample| sample.abs()).sum();
        assert!(width > 0.01, "3D width was not produced: {width}");
        assert!(
            tail_energy > 0.0001,
            "echo/reverb tail was silent: {tail_energy}"
        );
        assert!(tail.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn router_dsp_packs_audiophile_params_and_telemetry() {
        let mut dsp = RouterDsp::new(48_000.0, 100, false);
        // Bit 0=enabled, 2=r128_match, 4=declip, 5=artifact_clean, vocal=28, transient=22, bwe=20
        let packed = (1_u32 << 0)
            | (1_u32 << 2)
            | (1_u32 << 4)
            | (1_u32 << 5)
            | (28_u32 << 9)
            | (22_u32 << 16)
            | (20_u32 << 23);
        dsp.set_audiophile_params(packed);
        assert!(dsp.audiophile.is_enabled());
        assert_eq!(dsp.audiophile.config().neural_mode, NeuralMode::PureDsp);
        let mut samples = vec![0.0_f32; 8_192];
        for (i, frame) in samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let s = (0.25 * (std::f64::consts::TAU * 1_000.0 * i as f64 / 48_000.0).sin()) as f32;
            frame[0] = s;
            frame[1] = s;
        }
        let report = dsp.process_interleaved(&mut samples, 2);
        assert_eq!(report.status, 0);
        let telem = dsp.audiophile_telemetry_packed();
        let active = ((telem >> 21) & 1) != 0;
        let cutoff = telem & 0xffff;
        assert!(active);
        assert!(cutoff > 0);
    }
}

#[cfg(test)]
mod amp_bypass_tests {
    use super::{BOOST_OUTPUT_MODE_RAW, RouterDsp};

    #[test]
    fn internal_amp_and_bypass_both_report_overload_without_ducking() {
        let make_signal = || -> Vec<f32> {
            (0..2_400)
                .flat_map(|i| {
                    let s = (i as f32 * 2.0 * std::f32::consts::PI * 440.0 / 48_000.0).sin() * 0.25;
                    [s, s]
                })
                .collect()
        };

        let mut amp_on = RouterDsp::new(48_000.0, 1_000, false);
        amp_on.set_live_route_mode(true);
        amp_on.set_audiophile_params((1 << 0) | (1 << 3) | (1 << 4) | (1 << 5));
        let mut buf_on = make_signal();
        let rep_on = amp_on.process_interleaved(&mut buf_on, 2);
        assert_eq!(rep_on.status, 0);
        assert!(rep_on.peak > 2.0);
        assert!(rep_on.clipped_samples > 0);

        let mut amp_off = RouterDsp::new(48_000.0, 1_000, false);
        amp_off.set_live_route_mode(true);
        amp_off.set_audiophile_params((1 << 3) | (BOOST_OUTPUT_MODE_RAW << 30));
        let mut buf_off = make_signal();
        let rep_off = amp_off.process_interleaved(&mut buf_off, 2);
        assert_eq!(rep_off.status, 0);
        assert!(rep_off.peak > 2.0);
        assert!(rep_off.clipped_samples > 0);
    }

    #[test]
    fn live_downmix_at_unity_handles_correlated_surround_channels() {
        let mut dsp = RouterDsp::new(48_000.0, 100, false);
        dsp.set_live_route_mode(true);
        let mut input = vec![0.8; 960 * 8];
        let mut output = Vec::new();
        let report = dsp.process_7_1_to_stereo(&mut input, &mut output);
        assert_eq!(report.status, 0);
        assert!((report.peak - 2.731371).abs() < 0.0001);
        assert_eq!(report.clipped_samples, 960 * 2);
    }

    #[test]
    fn live_level_recovers_after_an_isolated_peak_and_stays_steady() {
        for amp in [false, true] {
            let mut dsp = RouterDsp::new(48_000.0, 500, false);
            dsp.set_live_route_mode(true);
            if amp {
                dsp.set_audiophile_params(
                    1 | (1 << 4) | (1 << 5) | (28 << 9) | (22 << 16) | (20 << 23),
                );
            }
            let mut rms = Vec::new();
            for packet in 0..300 {
                let mut input = vec![0.0; 480 * 8];
                for (i, f) in input.chunks_exact_mut(8).enumerate() {
                    let s = (i as f32 * std::f32::consts::TAU / 48.0).sin() * 0.1;
                    f[0] = s;
                    f[1] = s;
                }
                if packet == 100 {
                    input[0] = 0.92;
                }
                let mut output = Vec::new();
                let report = dsp.process_7_1_to_stereo(&mut input, &mut output);
                assert_eq!(report.status, 0);
                if packet == 100 {
                    assert!(report.clipped_samples > 0);
                }
                rms.push((output.iter().map(|v| v * v).sum::<f32>() / output.len() as f32).sqrt());
            }
            let relative_db = |idx: usize| 20.0 * (rms[idx] / rms[90]).log10();
            eprintln!(
                "Amp={amp}, RMS before={:.4}, +60 ms={:.3} dB, +1 s={:.3} dB, end={:.3} dB",
                rms[90],
                relative_db(106),
                relative_db(200),
                relative_db(299)
            );
            assert!(rms[90] > 0.3);
            assert!(relative_db(101).abs() < 0.1);
            assert!(relative_db(106).abs() < 0.1);
            assert!(relative_db(200).abs() < 0.1);
            assert!(relative_db(299).abs() < 0.1);
        }
    }

    #[test]
    fn sustained_loud_bass_does_not_fade_at_max_volume() {
        for rate in [44_100, 48_000, 96_000] {
            let mut dsp = RouterDsp::new(rate as f32, 31_623, false);
            dsp.set_live_route_mode(true);
            let mut levels = Vec::new();
            for _ in 0..20 {
                let mut block: Vec<_> = (0..rate / 4)
                    .flat_map(|i| {
                        let sample =
                            0.003 * (std::f32::consts::TAU * 20.0 * i as f32 / rate as f32).sin();
                        [sample, sample]
                    })
                    .collect();
                let report = dsp.process_interleaved(&mut block, 2);
                assert!((report.peak - 0.94869).abs() < 0.0001);
                assert_eq!(report.clipped_samples, 0);
                levels.push((block.iter().map(|v| v * v).sum::<f32>() / block.len() as f32).sqrt());
            }
            let drift = 20.0 * (levels[19] / levels[1]).log10();
            eprintln!(
                "{rate} Hz, 20 Hz bass, 1000%, RMS={:.4}, level change={drift:.4} dB",
                levels[19]
            );
            assert!(levels[19] > 0.65 && drift.abs() < 0.01);
        }
    }

    #[test]
    fn live_fixed_gain_has_no_lookahead_or_ducking_after_repeated_peaks() {
        let mut dsp = RouterDsp::new(48_000.0, 31_623, false);
        dsp.set_live_route_mode(true);
        for packet in 0..100 {
            let mut block = vec![0.001; 480 * 2];
            block[50] = 0.1;
            let report = dsp.process_interleaved(&mut block, 2);
            if packet == 99 {
                eprintln!(
                    "50 dB test: before={:.5}, transient={:.5}, other channel={:.5}, after={:.5}",
                    block[48], block[50], block[51], block[400]
                );
            }
            for (idx, value) in block.iter().enumerate() {
                let expected = if idx == 50 { 31.623 } else { 0.31623 };
                assert!(
                    (value - expected).abs() < 0.0001,
                    "index={idx} value={value}"
                );
            }
            assert_eq!(report.clipped_samples, 1);
        }
    }

    #[test]
    fn direct_stereo_matches_gain_sample_for_sample_including_surround_container() {
        for boost in [100, 681, 2448, 31623] {
            let mut live = RouterDsp::new(48000.0, boost, false);
            live.set_live_route_mode(true);
            live.set_audiophile_params(8);
            live.update(boost, volume_boss_dsp::pack_eq_state(false, &[6.; volume_boss_dsp::EQ_BAND_COUNT]));
            let mut stereo = vec![0.0_f32, -0.0, 0.001, -0.7, 0.8, -0.00003, 1e-17, 0.2];
            let mut surround = Vec::new();
            for pair in stereo.chunks_exact(2) {
                surround.extend_from_slice(pair);
                surround.extend_from_slice(&[0.; 6]);
            }
            let expected = stereo.iter().map(|s| (s * (boost as f32 / 100.)).to_bits()).collect::<Vec<_>>();
            let mut folded = Vec::new();
            let a = live.process_interleaved(&mut stereo, 2);
            let b = live.process_7_1_to_stereo(&mut surround, &mut folded);
            assert_eq!(a, b);
            for result in [stereo, folded] {
                assert_eq!(result.iter().map(|s| s.to_bits()).collect::<Vec<_>>(), expected);
            }
        }
    }

    #[test]
    fn disabling_all_effects_returns_to_direct_output_without_history() {
        let mut live = RouterDsp::new(48000., 100, true);
        live.set_live_route_mode(true);
        live.set_mask_percent(75);
        live.set_audiophile_params(1);
        live.process_interleaved(&mut vec![0.12; 4096], 2);
        live.update(100, 0);
        live.set_mask_percent(0);
        live.set_audiophile_params(8);
        for _ in 0..30 {
            live.process_interleaved(&mut [0.; 960], 2);
        }
        assert!(live.direct_playback());
        let mut impulse = [0.7, 0., 0., 0., 0., 0.];
        let original = impulse;
        live.process_interleaved(&mut impulse, 2);
        assert_eq!(impulse, original);
    }

    #[test]
    fn live_3d_has_no_additional_trim_or_stereo_widening() {
        let mut direct = RouterDsp::new(48000.0, 100, true);
        let mut live = RouterDsp::new(48000.0, 100, true);
        live.set_live_route_mode(true);
        let mut input = vec![0.0; 8 * 2048];
        input[6] = 0.2;
        let mut expected = Vec::new();
        let mut output = Vec::new();
        direct.process_7_1_to_stereo(&mut input.clone(), &mut expected);
        live.process_7_1_to_stereo(&mut input, &mut output);
        assert!(output.iter().any(|s| s.abs() > 0.01));
        assert_eq!(output, expected);
    }

    #[test]
    fn amp_tone_is_stable_on_voice_usb_and_surround_formats() {
        for rate in [8000, 16000, 24000, 44100, 48000, 96000, 192000] {
            for channels in [1, 2, 6, 8] {
                let mut tone = super::WarmTone::new(rate as f32);
                let mut buf = vec![0.0; channels * rate / 4];
                for (i, frame) in buf.chunks_exact_mut(channels).enumerate() {
                    frame[0] = 0.85 * (std::f32::consts::TAU * 100.0 * i as f32 / rate as f32).sin();
                }
                tone.process(&mut buf, channels, true);
                assert!(buf.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
                assert!(buf.chunks_exact(channels).all(|f| f[1..].iter().all(|v| *v == 0.0)));
                assert!(buf[buf.len()/2..].iter().any(|v| v.abs() > 0.80));
            }
        }
    }

    #[test]
    fn live_amp_does_not_overload_strong_bass_or_click_on_toggle() {
        for hz in [44_100, 48_000, 96_000] {
            for channels in [2, 8] {
                let mut dsp = RouterDsp::new(hz as f32, 100, false);
                dsp.set_live_route_mode(true);
                let mut previous = 0.0_f32;
                let mut rendered = vec![];
                for packet in 0..100 {
                    dsp.set_audiophile_params(if (10..80).contains(&packet) { 1 } else { 0 });
                    let mut source = vec![0.0; hz / 100 * channels];
                    for (i, frame) in source.chunks_exact_mut(channels).enumerate() {
                        let t = (packet * (hz / 100) + i) as f64 / hz as f64;
                        frame[..2].fill(0.9 * (std::f64::consts::TAU * 90.0 * t).sin() as f32);
                    }
                    let report = if channels == 8 {
                        dsp.process_7_1_to_stereo(&mut source, &mut rendered)
                    } else {
                        rendered = source;
                        dsp.process_interleaved(&mut rendered, 2)
                    };
                    assert_eq!((report.status, report.clipped_samples), (0, 0));
                    assert!(report.peak > 0.87);
                    for frame in rendered.chunks_exact(2) {
                        assert!((frame[0] - previous).abs() < 0.016);
                        assert_eq!(frame[0], frame[1]);
                        previous = frame[0];
                    }
                }
            }
        }
    }

    #[test]
    fn amp_tone_and_gain_on_direct_and_surround_routes() {
        for rate in [44100.0, 48000.0, 96000.0] {
            for channels in [2, 8] {
                for freq in [90.0, 1000.0, 3450.0, 10000.0] {
                    let render = |amp: bool, gain| {
                        let mut dsp = RouterDsp::new(rate, gain, false);
                        dsp.set_live_route_mode(true);
                        if amp {
                            dsp.set_audiophile_params(1 | 16);
                        }
                        let mut source = vec![0.0; channels * 8192];
                        for (i, frame) in source.chunks_exact_mut(channels).enumerate() {
                            frame[0] =
                                0.001 * (std::f32::consts::TAU * freq * i as f32 / rate).sin();
                            frame[1] = frame[0];
                        }
                        let mut out = vec![];
                        if channels == 8 {
                            assert_eq!(dsp.process_7_1_to_stereo(&mut source, &mut out).status, 0);
                        } else {
                            assert_eq!(dsp.process_interleaved(&mut source, 2).status, 0);
                            out = source;
                        }
                        out[8192..].iter().map(|x| x * x).sum::<f32>().sqrt()
                    };
                    let plain = render(false, 100);
                    let warm = render(true, 100);
                    let db = 20.0 * (warm / plain).log10();
                    eprintln!("tone {rate} {channels}ch {freq} Hz {db:.2} dB");
                    if freq == 90.0 {
                        assert!((-0.1..=0.0).contains(&db), "bass {db} dB");
                    } else if freq == 1000.0 {
                        assert!(db.abs() < 1.0);
                    } else {
                        assert!(db < -3.0 && db > -5.0);
                    }
                    for (amp, reference) in [(false, plain), (true, warm)] {
                        let boost_db = 20.0 * (render(amp, 31623) / reference).log10();
                        assert!((boost_db - 50.0).abs() < 0.01, "gain={boost_db}");
                    }
                }
            }
        }
    }

    #[test]
    fn centered_audio_gets_real_side_energy_with_room_off() {
        // 1.3.1 configuration captured on an 8-channel virtual endpoint,
        // with the room switched off and the Wide Cinema stage enabled.
        for (profile, stage, controls) in [
            (1, 0xb2c9_afbf, 0x8000_0000),
            (volume_boss_dsp::HrtfProfile::Base as u32, 0,
                volume_boss_dsp::pack_sound_3d_params_ex(0,0,0,volume_boss_dsp::ROOM_OFF)),
        ] {
        for speakers in [true, false] {
            let mut dsp=RouterDsp::new(48_000.,681,false);
            dsp.set_live_route_mode(true);
            dsp.set_extended_boost(true);
            dsp.set_audiophile_params(0x4a16_3831);
            dsp.set_stage_params(stage);
            dsp.set_hrtf_profile(profile);
            dsp.set_3d_params(controls);
            let mut run=|on| {
                dsp.update(681, volume_boss_dsp::pack_eq_state_3d(false,on,&[0.;6]));
                let mut energy=[0f64;2];
                let mut out=Vec::new();
                let mut input=vec![0.;480*8];
                for k in 0..45 {
                    for (i,f) in input.chunks_exact_mut(8).enumerate(){
                        f.fill(0.);
                        let t=(i+480*k) as f32/48000.;
                        let x=0.008*((t*2431.).sin()+(t*4519.).cos()+0.7*(t*8900.).sin());
                        f[0]=x;f[1]=x;
                    }
                    let (pcm,stride)=if speakers {
                        dsp.process_interleaved(&mut input,8);
                        (&input,8)
                    } else {
                        dsp.process_7_1_to_stereo(&mut input,&mut out);
                        (&out,2)
                    };
                    if k<30 {continue;}
                    for frame in pcm.chunks_exact(stride){
                        let [a,b]=[frame[0] as f64,frame[1] as f64];
                        energy[0]+=(a+b).powi(2);
                        energy[1]+=(a-b).powi(2);
                    }
                }
                assert!(energy[0]>0.1);
                (energy[1]/energy[0]).sqrt()
            };
            let before=run(false);
            let on=run(true);
            let off=run(false);
            eprintln!("Room off profile={profile} speakers={speakers} side/mid before={before:.4} on={on:.4} off={off:.4}");
            assert!(on>0.12 && on<0.85 && before<0.001 && off<0.001);
        }
        }
    }

    #[test]
    fn spatial_toggle_changes_centered_speech_then_returns_to_dry() {
        let mut dsp=RouterDsp::new(48000.,100,false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1<<30);
        let mut input=vec![0.;8*9600];
        for (i,f) in input.chunks_exact_mut(8).enumerate(){
            let x=(i as f32*0.13).sin()*0.09+(i as f32*0.27).sin()*0.07;
            f[0]=x;f[1]=x;
        }
        let mut out=vec![];
        let mut run=|active| {
            dsp.update(100,volume_boss_dsp::pack_eq_state_3d(false,active,&[0.;6]));
            dsp.process_7_1_to_stereo(&mut input,&mut out);
            out[9600..].to_vec()
        };
        let dry=run(false);
        let on=run(true);
        let off=run(false);
        let rms=|s:&[f32]|(s.iter().map(|x|x*x).sum::<f32>()/s.len() as f32).sqrt();
        let levels=(rms(&dry),rms(&on));
        let diff=(dry.iter().zip(&on).map(|(a,b)|(a/levels.0-b/levels.1).powi(2)).sum::<f32>()/dry.len() as f32).sqrt();
        eprintln!("Mono speech level-matched on/off difference={diff}");
        assert!(diff>0.05);
        assert_eq!(dry,off);
    }

    #[test]
    fn spatial_speaker_output_routes_fronts_into_surround_and_preserves_lfe() {
        let mut dsp=RouterDsp::new(48000.,100,true);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1<<30);
        let mut bed=vec![0.;4800*8];
        for (i,frame) in bed.chunks_exact_mut(8).enumerate() {
            frame[0]=(i as f32*0.06).sin()*0.1;
            frame[1]=(i as f32*0.09).cos()*0.1;
            frame[3]=0.033;
        }
        assert_eq!(dsp.process_interleaved(&mut bed,8).status,0);
        for ch in [2,4,5,6,7] {assert!(bed.chunks_exact(8).any(|f| f[ch].abs()>0.006));}
        assert_eq!(bed[bed.len()-5],0.033);
    }

    #[test]
    fn ten_choices_per_menu_are_distinct_through_live_peak_protection() {
        use volume_boss_dsp::{
            PROFILE_MENU, ROOM_MENU, MOTION_MENU, pack_sound_3d_params_ex,
        };
        let mut source = vec![0.0; 8 * 8192];
        for (i, f) in source.chunks_exact_mut(8).enumerate() {
            f[0] = (i as f32 * 0.057).sin() * 0.11;
            f[1] = (i as f32 * 0.12).cos() * 0.07;
            if i % 631 == 0 {
                f[0] += 0.3;
            }
        }
        for (group, choices) in [
            ("profile", PROFILE_MENU.to_vec()),
            ("room", ROOM_MENU.to_vec()),
            ("motion", MOTION_MENU.to_vec()),
        ] {
            assert_eq!(choices.len(), 10);
            let mut results: Vec<(usize, Vec<f32>)> = vec![];
            let mut nearest = Vec::new();
            for choice in choices {
                let mut dsp = RouterDsp::new(48000.0, 100, true);
                dsp.set_live_route_mode(true);
                dsp.set_extended_boost(true);
                dsp.set_audiophile_params(1 << 30);
                dsp.set_hrtf_profile(if group == "profile" { choice as u32 } else { 0 });
                let room = if group == "room" { choice as u8 } else { 2 };
                let motion = if group == "motion" { choice as u8 } else { 0 };
                dsp.set_3d_params(pack_sound_3d_params_ex(room, 0, 0, motion));
                let mut output = Vec::new();
                let report = dsp.process_7_1_to_stereo(&mut source.clone(), &mut output);
                assert_eq!(report.status, 0);
                assert!(report.peak > 0.01 && output.iter().all(|x| x.is_finite()));
                for (other, samples) in &results {
                    let diff = (output
                        .iter()
                        .zip(samples)
                        .map(|(a, b)| (a - b).powi(2))
                        .sum::<f32>()
                        / output.len() as f32)
                        .sqrt();
                    let rms = |pcm: &[f32]| {
                        (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt()
                    };
                    let (a, b) = (rms(&output), rms(samples));
                    let matched = (output.iter().zip(samples).map(|(x,y)| (x/a - y/b).powi(2)).sum::<f32>()
                        / output.len() as f32).sqrt();
                    assert!(matched > if group=="motion" {0.002} else {0.04}, "{group} {choice} vs {other}: {matched}");
                    nearest.push((matched, *other, choice));
                    assert!(
                        diff > 0.00001,
                        "{group}: {choice} vs {other} difference={diff}"
                    );
                }
                results.push((choice, output));
            }
            nearest.sort_by(|a,b| a.0.total_cmp(&b.0));
            assert_eq!(nearest.len(), 45);
            eprintln!("{group}: three closest level-matched pairs {:?}", &nearest[..3]);
        }
    }
}
#[cfg(windows)]
mod scene_output;
#[cfg(windows)]
pub use scene_output::play_scene;
