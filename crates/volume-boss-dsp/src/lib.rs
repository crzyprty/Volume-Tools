extern crate alloc;
use core::sync::atomic::{AtomicU32, Ordering};

pub mod binaural_hrir;
pub mod object_scene;
pub use binaural_hrir::{
    BinauralRenderParams, HRTF_PROFILE_COUNT, HrtfProfile, Multichannel71BinauralEngine,
    NUM_7_1_CHANNELS,
};

pub const UNITY_PERCENT: u16 = 100;
pub const MAX_BOOST_PERCENT: u16 = 31_623;
pub const WINDOWS_LIMITER_CEILING: f32 = 1.0;
const BOOST_LIMITER_CEILING: f32 = 0.995;
const PEAK_GAIN_TRANSITION_SECONDS: f32 = 0.001;
pub const STUDIO_LIMITER_THRESHOLD: f32 = 0.85;
pub const DSP_ABI_VERSION: u32 = 2;
pub const DSP_STATUS_OK: i32 = 0;
pub const DSP_STATUS_INVALID_ARGUMENT: i32 = 1;
const REVERB_WET_KNEE: f32 = 0.72;

pub const EQ_FLAG_ENABLED: u32 = 1 << 31;
pub const SOUND_3D_FLAG_ENABLED: u32 = 1 << 30;
pub const MAX_DSP_CHANNELS: usize = 8;
pub const EQ_BAND_COUNT: usize = 6;
pub const EQ_FREQUENCIES: [f32; EQ_BAND_COUNT] = [60.0, 150.0, 400.0, 1000.0, 3000.0, 10000.0];

/// Generate a bounded sine test signal for deterministic audio-path checks.
///
/// This is intentionally a test/diagnostic primitive, not a live effect. Inputs
/// are sanitized and the result is always finite and bounded to [-1, 1], so a
/// diagnostic tone cannot introduce the clipping failure of the old demo gain
/// function.
pub fn generate_sine_wave(
    frequency_hz: f32,
    sample_rate_hz: f32,
    frames: usize,
    amplitude: f32,
) -> alloc::vec::Vec<f32> {
    if frames == 0
        || !frequency_hz.is_finite()
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
        || !amplitude.is_finite()
    {
        return alloc::vec::Vec::new();
    }

    let frequency_hz = frequency_hz.max(0.0).min(sample_rate_hz * 0.5);
    let amplitude = amplitude.clamp(0.0, 1.0);
    let phase_step = core::f32::consts::TAU * frequency_hz / sample_rate_hz;
    let mut phase = 0.0_f32;
    let mut output = alloc::vec::Vec::with_capacity(frames);
    for _ in 0..frames {
        output.push((phase.sin() * amplitude).clamp(-1.0, 1.0));
        phase += phase_step;
        if phase >= core::f32::consts::TAU {
            phase -= core::f32::consts::TAU;
        }
    }
    output
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    #[inline]
    pub fn is_identity(&self) -> bool {
        (self.b0 - 1.0).abs() < 1e-5
            && self.b1.abs() < 1e-5
            && self.b2.abs() < 1e-5
            && self.a1.abs() < 1e-5
            && self.a2.abs() < 1e-5
    }

    pub fn low_shelf(freq_hz: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self::IDENTITY;
        }
        let freq_hz = freq_hz.clamp(10.0, (sample_rate * 0.45).max(10.0));
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * core::f32::consts::PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * 0.5 * core::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        let a2 = ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;

        Self { b0, b1, b2, a1, a2 }
    }

    pub fn peaking(freq_hz: f32, sample_rate: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self::IDENTITY;
        }
        let freq_hz = freq_hz.clamp(10.0, (sample_rate * 0.45).max(10.0));
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * core::f32::consts::PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.01));

        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;

        let b0 = (1.0 + alpha * a) * inv_a0;
        let b1 = (-2.0 * cos_w0) * inv_a0;
        let b2 = (1.0 - alpha * a) * inv_a0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha / a) * inv_a0;

        Self { b0, b1, b2, a1, a2 }
    }

    pub fn high_shelf(freq_hz: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self::IDENTITY;
        }
        let freq_hz = freq_hz.clamp(10.0, (sample_rate * 0.45).max(10.0));
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * core::f32::consts::PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * 0.5 * core::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        let a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;

        Self { b0, b1, b2, a1, a2 }
    }

    pub fn low_pass(freq_hz: f32, sample_rate: f32, q: f32) -> Self {
        let freq_hz = freq_hz.clamp(10.0, (sample_rate * 0.45).max(10.0));
        let w0 = 2.0 * core::f32::consts::PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.01));

        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;

        let b0 = (1.0 - cos_w0) * 0.5 * inv_a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b2 = (1.0 - cos_w0) * 0.5 * inv_a0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;

        Self { b0, b1, b2, a1, a2 }
    }

    pub fn high_pass(freq_hz: f32, sample_rate: f32, q: f32) -> Self {
        let freq_hz = freq_hz.clamp(10.0, (sample_rate * 0.45).max(10.0));
        let w0 = 2.0 * core::f32::consts::PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.01));

        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;

        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b2 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;

        Self { b0, b1, b2, a1, a2 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BiquadState {
    pub s1: f32,
    pub s2: f32,
}

impl BiquadState {
    #[inline]
    pub fn process(&mut self, x: f32, coeffs: &BiquadCoeffs) -> f32 {
        let input = sanitize_audio_sample(x);
        let y = sanitize_audio_sample(coeffs.b0 * input + self.s1);
        self.s1 = sanitize_audio_sample(coeffs.b1 * input - coeffs.a1 * y + self.s2);
        self.s2 = sanitize_audio_sample(coeffs.b2 * input - coeffs.a2 * y);
        y
    }

    #[inline]
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

pub fn pack_eq_state(enabled: bool, bands: &[f32; EQ_BAND_COUNT]) -> u32 {
    let mut packed = if enabled { EQ_FLAG_ENABLED } else { 0 };
    for (i, &gain_db) in bands.iter().enumerate() {
        let code = (gain_db.round().clamp(-12.0, 12.0) as i32 + 12) as u32;
        packed |= code << (i * 5);
    }
    packed
}

pub fn unpack_eq_state(packed: u32) -> (bool, [f32; EQ_BAND_COUNT]) {
    let enabled = (packed & EQ_FLAG_ENABLED) != 0;
    let mut bands = [0.0_f32; EQ_BAND_COUNT];
    for (i, band) in bands.iter_mut().enumerate() {
        let code = (((packed >> (i * 5)) & 0x1F) as i32) - 12;
        *band = code as f32;
    }
    (enabled, bands)
}

pub fn pack_eq_state_3d(enabled: bool, sound_3d: bool, bands: &[f32; EQ_BAND_COUNT]) -> u32 {
    let mut packed = pack_eq_state(enabled, bands);
    if sound_3d {
        packed |= SOUND_3D_FLAG_ENABLED;
    }
    packed
}

pub fn unpack_eq_state_3d(packed: u32) -> (bool, bool, [f32; EQ_BAND_COUNT]) {
    let sound_3d = (packed & SOUND_3D_FLAG_ENABLED) != 0;
    let (enabled, bands) = unpack_eq_state(packed);
    (enabled, sound_3d, bands)
}

const COMB_CAP: usize = 8192;
const COMB_MASK: usize = COMB_CAP - 1;
const AP_CAP: usize = 4096;
const AP_MASK: usize = AP_CAP - 1;
pub const ROOM_SCALE_MIN: f32 = 0.35;
pub const ROOM_SCALE_MAX: f32 = 3.50;
pub const STAGE_WIDTH_MIN: f32 = 0.40;
pub const STAGE_WIDTH_MAX: f32 = 3.20;

const COMB_LENGTHS: [usize; 16] = [
    // Left channel (calibrated for 48000 Hz: lengths * 48000 / 44100)
    1214, 1293, 1389, 1475, 1547, 1622, 1694, 1760,
    // Right channel (stereo decorrelation offset by 25 samples)
    1239, 1318, 1414, 1500, 1572, 1647, 1719, 1785,
];

const AP_LENGTHS: [usize; 8] = [
    // Left channel
    605, 480, 371, 244, // Right channel
    630, 505, 396, 269,
];

/// Studio-grade Freeverb Algorithmic Stereo Reverberator
/// 8 parallel low-pass feedback comb filters + 4 series all-pass diffusers per channel.
/// Uses power-of-two ring buffers with bitwise masking and dynamic room-size delay scaling.
pub struct FreeverbStereo {
    buffer: Box<[f32]>,
    comb_offsets: [usize; 16],
    comb_delays: [usize; 16],
    comb_filter: [f32; 16],
    comb_write: usize,
    ap_offsets: [usize; 8],
    ap_delays: [usize; 8],
    ap_write: usize,
    room_size: f32,
}

impl Default for FreeverbStereo {
    fn default() -> Self {
        Self::new()
    }
}

impl FreeverbStereo {
    pub fn new() -> Self {
        let mut comb_offsets = [0; 16];
        let mut offset = 0;
        for slot in &mut comb_offsets {
            *slot = offset;
            offset += COMB_CAP;
        }
        let mut ap_offsets = [0; 8];
        for slot in &mut ap_offsets {
            *slot = offset;
            offset += AP_CAP;
        }
        let buffer = vec![0.0_f32; offset].into_boxed_slice();
        Self {
            buffer,
            comb_offsets,
            comb_delays: COMB_LENGTHS,
            comb_filter: [0.0; 16],
            comb_write: 0,
            ap_offsets,
            ap_delays: AP_LENGTHS,
            ap_write: 0,
            room_size: 1.0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.comb_delays = COMB_LENGTHS;
        self.comb_filter.fill(0.0);
        self.comb_write = 0;
        self.ap_delays = AP_LENGTHS;
        self.ap_write = 0;
        self.room_size = 1.0;
    }

    #[inline]
    fn update_room_scale(&mut self, target_room_size: f32) {
        const MAX_SR_SCALED_ROOM: f32 = 4.50;
        let clamped = target_room_size.clamp(ROOM_SCALE_MIN, MAX_SR_SCALED_ROOM);
        if (clamped - self.room_size).abs() > 0.002 {
            // Smooth convergence prevents zipper noise when dragging Room Size live
            self.room_size += (clamped - self.room_size) * 0.002;
            let scale = self.room_size;
            for (i, &base) in COMB_LENGTHS.iter().enumerate() {
                self.comb_delays[i] =
                    ((base as f32 * scale).round() as usize).clamp(128, COMB_CAP - 16);
            }
            for (i, &base) in AP_LENGTHS.iter().enumerate() {
                self.ap_delays[i] = ((base as f32 * scale).round() as usize).clamp(48, AP_CAP - 16);
            }
        }
    }

    #[inline]
    pub fn process(&mut self, input_l: f32, input_r: f32) -> (f32, f32) {
        self.process_with_params_and_room(input_l, input_r, 0.84, 0.35, 1.0)
    }

    #[inline]
    pub fn process_with_params(
        &mut self,
        input_l: f32,
        input_r: f32,
        feedback: f32,
        damp: f32,
    ) -> (f32, f32) {
        self.process_with_params_and_room(input_l, input_r, feedback, damp, 1.0)
    }

    #[inline]
    pub fn process_with_params_and_room(
        &mut self,
        input_l: f32,
        input_r: f32,
        feedback: f32,
        damp: f32,
        room_size: f32,
    ) -> (f32, f32) {
        self.update_room_scale(room_size);
        let feedback = feedback.clamp(0.10, 0.98);
        let damp = damp.clamp(0.05, 0.90);
        let wet_damp = 1.0 - damp;
        // Keep the reverb send at the calibrated level.  The comb bank sums eight
        // independent taps, so increasing this value looks harmless on a single
        // tap but can overdrive the whole wet path on dense material.
        const INPUT_SCALE: f32 = 0.30;

        let in_l_scaled = (input_l * 0.75 + input_r * 0.25) * INPUT_SCALE;
        let in_r_scaled = (input_r * 0.75 + input_l * 0.25) * INPUT_SCALE;

        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        let cw = self.comb_write;

        // 8 Left Comb Filters (power-of-2 bitmask ring indexing, zero modulo branches)
        for i in 0..8 {
            let base = self.comb_offsets[i];
            let read_idx = base + (cw.wrapping_sub(self.comb_delays[i]) & COMB_MASK);
            let write_idx = base + cw;
            let buf_out = self.buffer[read_idx];

            let filtered = sanitize_audio_sample(buf_out * wet_damp + self.comb_filter[i] * damp);
            self.comb_filter[i] = filtered;
            self.buffer[write_idx] = sanitize_audio_sample(in_l_scaled + filtered * feedback);
            out_l += buf_out;
        }

        // 8 Right Comb Filters
        for i in 8..16 {
            let base = self.comb_offsets[i];
            let read_idx = base + (cw.wrapping_sub(self.comb_delays[i]) & COMB_MASK);
            let write_idx = base + cw;
            let buf_out = self.buffer[read_idx];

            let filtered = sanitize_audio_sample(buf_out * wet_damp + self.comb_filter[i] * damp);
            self.comb_filter[i] = filtered;
            self.buffer[write_idx] = sanitize_audio_sample(in_r_scaled + filtered * feedback);
            out_r += buf_out;
        }
        self.comb_write = (cw + 1) & COMB_MASK;

        let aw = self.ap_write;
        // 4 Left All-Pass Filters (Unitary Gain Schroeder Diffusers: |H| = 1.000)
        for i in 0..4 {
            let base = self.ap_offsets[i];
            let read_idx = base + (aw.wrapping_sub(self.ap_delays[i]) & AP_MASK);
            let write_idx = base + aw;
            let buf_out = self.buffer[read_idx];

            let ap_out = sanitize_audio_sample(-0.5 * out_l + buf_out);
            self.buffer[write_idx] = sanitize_audio_sample(out_l + 0.5 * ap_out);
            out_l = ap_out;
        }

        // 4 Right All-Pass Filters (Unitary Gain Schroeder Diffusers: |H| = 1.000)
        for i in 4..8 {
            let base = self.ap_offsets[i];
            let read_idx = base + (aw.wrapping_sub(self.ap_delays[i]) & AP_MASK);
            let write_idx = base + aw;
            let buf_out = self.buffer[read_idx];

            let ap_out = sanitize_audio_sample(-0.5 * out_r + buf_out);
            self.buffer[write_idx] = sanitize_audio_sample(out_r + 0.5 * ap_out);
            out_r = ap_out;
        }
        self.ap_write = (aw + 1) & AP_MASK;

        (out_l, out_r)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound3dModeProfile {
    pub side_expansion: f32,
    pub wet_gain: f32,
    pub reverb_feedback: f32,
    pub reverb_damp: f32,
    pub sub_bass_gain: f32,
    pub vocal_focus_gain: f32,
    pub cross_bleed: f32,
    pub early_refl_gain: f32,
}

pub const SOUND_3D_MODE_COUNT: usize = 28;
pub const SOUND_3D_CUSTOM_MODE: u8 = 27;
// Preserve DSP and persisted IDs. Only curated entries appear in the UI.
pub const PROFILE_MENU: [usize; 10] = [0, 1, 2, 3, 5, 9, 18, 25, 37, 38];
pub const ROOM_MENU: [usize; 10] = [0, 2, 3, 4, 5, 6, 7, 8, 10, 14];
pub const MOTION_MENU: [usize; 10] = [1, 2, 3, 5, 6, 7, 10, 11, 12, 15];
pub const SPATIAL_MOTION_MODE_COUNT: usize = 21;
/// The room and movement selectors are independent. Legacy 0x80 still
/// suppresses both to preserve old stage-only clients.
pub const ROOM_OFF: u8 = 0x40;

#[inline]
pub fn pack_sound_3d_params(mode: u8, reverb_percent: u8, intensity_percent: u8) -> u32 {
    pack_sound_3d_params_ex(mode, reverb_percent, intensity_percent, 0)
}

#[inline]
fn stereo_width(profile_width: f32, intensity: u8) -> f32 {
    if intensity == 0 {
        (profile_width * 1.08).clamp(1.05, 1.65)
    } else {
        0.65 + f32::from(intensity.min(100)) * 0.0125
    }
}

#[inline]
pub fn pack_sound_3d_params_ex(
    mode: u8,
    reverb_percent: u8,
    intensity_percent: u8,
    motion_mode: u8,
) -> u32 {
    (mode as u32)
        | ((reverb_percent as u32) << 8)
        | ((intensity_percent as u32) << 16)
        | ((motion_mode as u32) << 24)
}

#[inline]
pub fn unpack_sound_3d_params(packed: u32) -> (u8, u8, u8) {
    let (m, r, i, _) = unpack_sound_3d_params_ex(packed);
    (m, r, i)
}

#[inline]
pub fn unpack_sound_3d_params_ex(packed: u32) -> (u8, u8, u8, u8) {
    (
        (packed & 0xFF) as u8,
        ((packed >> 8) & 0xFF) as u8,
        ((packed >> 16) & 0xFF) as u8,
        ((packed >> 24) & 0xFF) as u8,
    )
}

/// Encodes an optional Elevation Z percentage (`None` = Auto -> 0, `Some(-100..=100)` -> 1..=201).
#[inline]
pub fn encode_elevation_opt(elev_pct: Option<i8>) -> u8 {
    match elev_pct {
        None => 0,
        Some(v) => (v.clamp(-100, 100) as i32 + 101) as u8,
    }
}

/// Decodes an optional Elevation Z percentage from encoded byte (`0` = Auto).
#[inline]
pub fn decode_elevation_opt(code: u8) -> Option<i8> {
    if code == 0 || code > 201 {
        None
    } else {
        Some((code as i32 - 101).clamp(-100, 100) as i8)
    }
}

/// Converts room percent (`1..=100`, where `50` = 1.0x reference) to acoustic room multiplier (`0.35..=3.50`).
#[inline]
pub fn room_percent_to_scale(room_percent: u8) -> f32 {
    if room_percent == 0 {
        1.0
    } else if room_percent <= 50 {
        let t = f32::from(room_percent.saturating_sub(1)) / 49.0;
        ROOM_SCALE_MIN + t * (1.0 - ROOM_SCALE_MIN)
    } else {
        let t = f32::from(room_percent.min(100) - 50) / 50.0;
        1.0 + t * (ROOM_SCALE_MAX - 1.0)
    }
}

/// Packs extended 3D parameters:
/// - `room_size_percent`: `0` = Auto (profile-driven), `1..=100` = explicit room scale (`0.35x..3.50x`)
/// - `elevation_pct`: `None` = Auto (profile/motion/stage), `Some(-100..=100)` = manual HRTF Z angle
/// - `custom_room_percent`: Custom profile's preferred room size (`0` = default 50%, `1..=100`)
/// - `custom_elev_pct`: Custom profile's preferred Z elevation (`None` = 0%, `Some(-100..=100)`)
#[inline]
pub fn pack_sound_3d_ext(
    room_size_percent: u8,
    elevation_pct: Option<i8>,
    custom_room_percent: u8,
    custom_elev_pct: Option<i8>,
) -> u32 {
    (room_size_percent.min(100) as u32)
        | ((encode_elevation_opt(elevation_pct) as u32) << 8)
        | ((custom_room_percent.min(100) as u32) << 16)
        | ((encode_elevation_opt(custom_elev_pct) as u32) << 24)
}

#[inline]
pub fn unpack_sound_3d_ext(packed: u32) -> (u8, Option<i8>, u8, Option<i8>) {
    (
        ((packed & 0xFF) as u8).min(100),
        decode_elevation_opt(((packed >> 8) & 0xFF) as u8),
        (((packed >> 16) & 0xFF) as u8).min(100),
        decode_elevation_opt(((packed >> 24) & 0xFF) as u8),
    )
}

#[inline]
fn encode_u8_nz(val: f32, min: f32, max: f32) -> u32 {
    let norm = ((val.clamp(min, max) - min) / (max - min)).clamp(0.0, 1.0);
    1 + (norm * 254.0).round() as u32
}

#[inline]
fn decode_u8_nz(bits: u32, min: f32, max: f32) -> f32 {
    let b = (bits & 0xFF).saturating_sub(1).min(254) as f32 / 254.0;
    min + b * (max - min)
}

/// Packs all 8 `Sound3dModeProfile` parameters into two atomic `u32` words (`(lo, hi)`).
/// Reserves `(0, 0)` to mean unset so any valid slider combination encodes non-zero (`1..=255` per field).
pub fn pack_custom_3d_profile(p: Sound3dModeProfile) -> (u32, u32) {
    let lo = encode_u8_nz(p.side_expansion, 0.50, 2.20)
        | (encode_u8_nz(p.wet_gain, 0.00, 0.65) << 8)
        | (encode_u8_nz(p.reverb_feedback, 0.30, 0.96) << 16)
        | (encode_u8_nz(p.reverb_damp, 0.05, 0.85) << 24);
    let hi = encode_u8_nz(p.sub_bass_gain, 0.60, 1.80)
        | (encode_u8_nz(p.vocal_focus_gain, 0.70, 1.60) << 8)
        | (encode_u8_nz(p.cross_bleed, 0.02, 0.40) << 16)
        | (encode_u8_nz(p.early_refl_gain, 0.00, 0.50) << 24);
    (lo, hi)
}

/// Unpacks a custom profile from `(lo, hi)` produced by [`pack_custom_3d_profile`].
/// If `(lo, hi) == (0, 0)`, returns `get_sound_3d_mode_profile(0)` (Default baseline).
pub fn unpack_custom_3d_profile(lo: u32, hi: u32) -> Sound3dModeProfile {
    if lo == 0 && hi == 0 {
        return get_sound_3d_mode_profile(0);
    }
    Sound3dModeProfile {
        side_expansion: decode_u8_nz(lo, 0.50, 2.20),
        wet_gain: decode_u8_nz(lo >> 8, 0.00, 0.65),
        reverb_feedback: decode_u8_nz(lo >> 16, 0.30, 0.96),
        reverb_damp: decode_u8_nz(lo >> 24, 0.05, 0.85),
        sub_bass_gain: decode_u8_nz(hi, 0.60, 1.80),
        vocal_focus_gain: decode_u8_nz(hi >> 8, 0.70, 1.60),
        cross_bleed: decode_u8_nz(hi >> 16, 0.02, 0.40),
        early_refl_gain: decode_u8_nz(hi >> 24, 0.00, 0.50),
    }
}

/// Per-band Z elevation coordinates (`-1.0` floor to `+1.0` overhead) plus overall stage elevation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StageBandElevs {
    pub bass: Option<f32>,
    pub vocal: Option<f32>,
    pub inst: Option<f32>,
    pub air: Option<f32>,
    pub global: Option<f32>,
}

/// Packs 4-band Z elevations (4 bits each) plus weighted global stage Z (`bits 16..24`) into one `u32`.
pub fn pack_stage_3d_band_elevs(elevs: StageBandElevs) -> u32 {
    if elevs.bass.is_none()
        && elevs.vocal.is_none()
        && elevs.inst.is_none()
        && elevs.air.is_none()
        && elevs.global.is_none()
    {
        return 0;
    }
    let b = encode_band_coord(elevs.bass);
    let v = encode_band_coord(elevs.vocal) << 4;
    let i = encode_band_coord(elevs.inst) << 8;
    let a = encode_band_coord(elevs.air) << 12;
    let g_pct = elevs
        .global
        .map(|z| (z.clamp(-1.0, 1.0) * 100.0).round() as i8);
    let g = (encode_elevation_opt(g_pct) as u32) << 16;
    b | v | i | a | g | (1 << 31)
}

pub fn unpack_stage_3d_band_elevs(packed: u32) -> StageBandElevs {
    if packed == 0 {
        return StageBandElevs::default();
    }
    StageBandElevs {
        bass: decode_band_coord(packed & 0xF),
        vocal: decode_band_coord((packed >> 4) & 0xF),
        inst: decode_band_coord((packed >> 8) & 0xF),
        air: decode_band_coord((packed >> 12) & 0xF),
        global: decode_elevation_opt(((packed >> 16) & 0xFF) as u8).map(|pct| pct as f32 / 100.0),
    }
}

fn encode_stage_signed(value: f32) -> u32 {
    (31 + (value.clamp(-1.0, 1.0) * 31.0).round() as i32).clamp(0, 62) as u32
}

fn decode_stage_signed(bits: u32) -> f32 {
    ((bits.min(62) as i32 - 31) as f32 / 31.0).clamp(-1.0, 1.0)
}

fn encode_stage_scale(value: f32, min: f32, max: f32) -> u32 {
    let norm = ((value.clamp(min, max) - min) / (max - min)).clamp(0.0, 1.0);
    (norm * 62.0).round() as u32
}

fn decode_stage_scale(bits: u32, min: f32, max: f32) -> f32 {
    min + (bits.min(62) as f32 / 62.0) * (max - min)
}

pub const STAGE_FLAG_AUTO: u32 = 1 << 31;

static LIVE_STAGE_AUTO_BANDS: AtomicU32 = AtomicU32::new(0);
static LIVE_STAGE_AUTO_ELEV: AtomicU32 = AtomicU32::new(0);

/// Returns the latest live auto-detected `(pan, depth)` coordinates for Bass, Vocal, Instruments, and Air.
pub fn live_stage_auto_bands() -> StageBandCoords {
    unpack_stage_3d_bands(LIVE_STAGE_AUTO_BANDS.load(Ordering::Relaxed))
}

/// Returns the latest live auto-detected Z elevations for Bass, Vocal, Instruments, and Air.
pub fn live_stage_auto_elevs() -> StageBandElevs {
    unpack_stage_3d_band_elevs(LIVE_STAGE_AUTO_ELEV.load(Ordering::Relaxed))
}

/// Packs active 3D Stage black-box positioning parameters into one atomic `u32`.
/// Returns `0` when inactive so live audio uses the normal 3D profile unchanged.
pub fn pack_stage_3d_params(
    active: bool,
    pan_x: f32,
    depth_y: f32,
    width: f32,
    bass_boost: f32,
    vocal_focus: f32,
) -> u32 {
    pack_stage_3d_params_ex(
        active,
        false,
        pan_x,
        depth_y,
        width,
        bass_boost,
        vocal_focus,
    )
}

/// Packs active 3D Stage black-box positioning parameters, including Auto localization mode.
pub fn pack_stage_3d_params_ex(
    active: bool,
    auto_detect: bool,
    pan_x: f32,
    depth_y: f32,
    width: f32,
    bass_boost: f32,
    vocal_focus: f32,
) -> u32 {
    if !active {
        return 0;
    }
    let auto_bit = if auto_detect { STAGE_FLAG_AUTO } else { 0 };
    1 | auto_bit
        | (encode_stage_signed(pan_x) << 1)
        | (encode_stage_signed(depth_y) << 7)
        | (encode_stage_scale(width, STAGE_WIDTH_MIN, STAGE_WIDTH_MAX) << 13)
        | (encode_stage_scale(bass_boost, 0.6, 1.6) << 19)
        | (encode_stage_scale(vocal_focus, 0.6, 1.6) << 25)
}

/// Unpacks `(active, pan_x, depth_y, width, bass_boost, vocal_focus)` from [`pack_stage_3d_params`].
pub fn unpack_stage_3d_params(packed: u32) -> (bool, f32, f32, f32, f32, f32) {
    if (packed & 1) == 0 {
        return (false, 0.0, 0.0, 1.0, 1.0, 1.0);
    }
    (
        true,
        decode_stage_signed((packed >> 1) & 0x3F),
        decode_stage_signed((packed >> 7) & 0x3F),
        decode_stage_scale((packed >> 13) & 0x3F, STAGE_WIDTH_MIN, STAGE_WIDTH_MAX),
        decode_stage_scale((packed >> 19) & 0x3F, 0.6, 1.6),
        decode_stage_scale((packed >> 25) & 0x3F, 0.6, 1.6),
    )
}

fn encode_band_coord(value: Option<f32>) -> u32 {
    match value {
        None => 15,
        Some(v) => (7 + (v.clamp(-1.0, 1.0) * 7.0).round() as i32).clamp(0, 14) as u32,
    }
}

fn decode_band_coord(bits: u32) -> Option<f32> {
    let b = bits & 0xF;
    if b >= 15 {
        None
    } else {
        Some(((b as i32 - 7) as f32 / 7.0).clamp(-1.0, 1.0))
    }
}

/// Per-band `(pan_x, depth_y)` stage coordinates for Bass, Vocal, Instruments, and Air.
/// `None` means no instrument from that band is placed on the stage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StageBandCoords {
    pub bass: Option<(f32, f32)>,
    pub vocal: Option<(f32, f32)>,
    pub inst: Option<(f32, f32)>,
    pub air: Option<(f32, f32)>,
}

// An absent pair always emits FF. 0F (one absent axis) is otherwise unreachable.
const ALL_BANDS_FRONT_LEFT: u32 = 0x0000_000f;

/// Packs 4-band 3D stage coordinates into one atomic `u32` (4 bits per axis, `0xF` = unset).
pub fn pack_stage_3d_bands(coords: StageBandCoords) -> u32 {
    let pack_pair = |pair: Option<(f32, f32)>| -> u32 {
        match pair {
            None => 0xFF,
            Some((x, y)) => encode_band_coord(Some(x)) | (encode_band_coord(Some(y)) << 4),
        }
    };
    let bits = pack_pair(coords.bass)
        | (pack_pair(coords.vocal) << 8)
        | (pack_pair(coords.inst) << 16)
        | (pack_pair(coords.air) << 24);
    if bits == 0 { ALL_BANDS_FRONT_LEFT } else { bits }
}

/// Unpacks 4-band 3D stage coordinates from [`pack_stage_3d_bands`].
pub fn unpack_stage_3d_bands(packed: u32) -> StageBandCoords {
    if packed == 0 {
        return StageBandCoords::default();
    }
    let packed = if packed == ALL_BANDS_FRONT_LEFT { 0 } else { packed };
    let unpack_pair = |byte: u32| -> Option<(f32, f32)> {
        let x = decode_band_coord(byte & 0xF)?;
        let y = decode_band_coord((byte >> 4) & 0xF)?;
        Some((x, y))
    };
    StageBandCoords {
        bass: unpack_pair(packed & 0xFF),
        vocal: unpack_pair((packed >> 8) & 0xFF),
        inst: unpack_pair((packed >> 16) & 0xFF),
        air: unpack_pair((packed >> 24) & 0xFF),
    }
}

pub fn get_sound_3d_mode_profile(mode: u8) -> Sound3dModeProfile {
    match mode {
        // 0: Default - Balanced holographic stereo soundstage & mono sub-bass
        0 => Sound3dModeProfile {
            side_expansion: 1.25,
            wet_gain: 0.20,
            reverb_feedback: 0.80,
            reverb_damp: 0.35,
            sub_bass_gain: 1.05,
            vocal_focus_gain: 1.10,
            cross_bleed: 0.16,
            early_refl_gain: 0.22,
        },
        // 1: Atmos - Wide multi-dimensional Dolby soundstage & deep background room height
        1 => Sound3dModeProfile {
            side_expansion: 1.68,
            wet_gain: 0.33,
            reverb_feedback: 0.86,
            reverb_damp: 0.30,
            sub_bass_gain: 1.15,
            vocal_focus_gain: 1.15,
            cross_bleed: 0.26,
            early_refl_gain: 0.30,
        },
        // 2: Club - Sub-bass mono-lock (<120Hz) + punchy dance acoustics
        2 => Sound3dModeProfile {
            side_expansion: 1.35,
            wet_gain: 0.16,
            reverb_feedback: 0.72,
            reverb_damp: 0.40,
            sub_bass_gain: 1.45,
            vocal_focus_gain: 0.95,
            cross_bleed: 0.14,
            early_refl_gain: 0.18,
        },
        // 3: Concert - 16-comb Schroeder reverberation & wide reflection
        3 => Sound3dModeProfile {
            side_expansion: 1.50,
            wet_gain: 0.38,
            reverb_feedback: 0.88,
            reverb_damp: 0.32,
            sub_bass_gain: 1.10,
            vocal_focus_gain: 1.10,
            cross_bleed: 0.20,
            early_refl_gain: 0.30,
        },
        // 4: Gaming 360° - Pinpoint HRTF binaural positioning for competitive play
        4 => Sound3dModeProfile {
            side_expansion: 1.55,
            wet_gain: 0.10,
            reverb_feedback: 0.50,
            reverb_damp: 0.55,
            sub_bass_gain: 0.90,
            vocal_focus_gain: 1.25,
            cross_bleed: 0.26,
            early_refl_gain: 0.15,
        },
        // 5: Cinema IMAX - Massive dynamic range & deep sub-bass immersion
        5 => Sound3dModeProfile {
            side_expansion: 1.40,
            wet_gain: 0.30,
            reverb_feedback: 0.85,
            reverb_damp: 0.28,
            sub_bass_gain: 1.40,
            vocal_focus_gain: 1.20,
            cross_bleed: 0.22,
            early_refl_gain: 0.28,
        },
        // 6: Studio Pro - Ultra-flat binaural monitoring with zero phase smear
        6 => Sound3dModeProfile {
            side_expansion: 1.05,
            wet_gain: 0.06,
            reverb_feedback: 0.45,
            reverb_damp: 0.50,
            sub_bass_gain: 1.00,
            vocal_focus_gain: 1.00,
            cross_bleed: 0.10,
            early_refl_gain: 0.10,
        },
        // 7: Stadium - Live Arena & Stadium: Expansive open-air crowd reflections
        7 => Sound3dModeProfile {
            side_expansion: 1.70,
            wet_gain: 0.45,
            reverb_feedback: 0.91,
            reverb_damp: 0.25,
            sub_bass_gain: 1.20,
            vocal_focus_gain: 1.05,
            cross_bleed: 0.26,
            early_refl_gain: 0.35,
        },
        // 8: Cathedral - Long reverberant decay, lush celestial dispersion
        8 => Sound3dModeProfile {
            side_expansion: 1.65,
            wet_gain: 0.52,
            reverb_feedback: 0.95,
            reverb_damp: 0.18,
            sub_bass_gain: 1.15,
            vocal_focus_gain: 0.95,
            cross_bleed: 0.24,
            early_refl_gain: 0.38,
        },
        // 9: Jazz Lounge - Intimate Jazz Lounge: Warm front stage, wooden reflections
        9 => Sound3dModeProfile {
            side_expansion: 1.20,
            wet_gain: 0.22,
            reverb_feedback: 0.76,
            reverb_damp: 0.45,
            sub_bass_gain: 1.15,
            vocal_focus_gain: 1.15,
            cross_bleed: 0.16,
            early_refl_gain: 0.24,
        },
        // 10: Vocal Center - Pinpoint phantom center with airy side ambience
        10 => Sound3dModeProfile {
            side_expansion: 1.30,
            wet_gain: 0.24,
            reverb_feedback: 0.78,
            reverb_damp: 0.32,
            sub_bass_gain: 0.95,
            vocal_focus_gain: 1.45,
            cross_bleed: 0.18,
            early_refl_gain: 0.20,
        },
        // 11: Surround 7.1 - Full 8-channel discrete binaural layout
        11 => Sound3dModeProfile {
            side_expansion: 1.60,
            wet_gain: 0.26,
            reverb_feedback: 0.82,
            reverb_damp: 0.30,
            sub_bass_gain: 1.25,
            vocal_focus_gain: 1.10,
            cross_bleed: 0.28,
            early_refl_gain: 0.28,
        },
        // 12: Binaural 8D - Dynamic 8D Holographic (Symmetrical 360 binaural immersion)
        12 => Sound3dModeProfile {
            side_expansion: 1.75,
            wet_gain: 0.32,
            reverb_feedback: 0.86,
            reverb_damp: 0.28,
            sub_bass_gain: 1.15,
            vocal_focus_gain: 1.10,
            cross_bleed: 0.30,
            early_refl_gain: 0.30,
        },
        // 13: Night Mode - Clear whisper dialogues & tamed explosions
        13 => Sound3dModeProfile {
            side_expansion: 1.10,
            wet_gain: 0.12,
            reverb_feedback: 0.55,
            reverb_damp: 0.65,
            sub_bass_gain: 0.85,
            vocal_focus_gain: 1.35,
            cross_bleed: 0.12,
            early_refl_gain: 0.14,
        },
        // 14: Bass Extreme - Deep Sub-Bass Expansion
        14 => Sound3dModeProfile {
            side_expansion: 1.30,
            wet_gain: 0.18,
            reverb_feedback: 0.75,
            reverb_damp: 0.40,
            sub_bass_gain: 1.65,
            vocal_focus_gain: 1.00,
            cross_bleed: 0.16,
            early_refl_gain: 0.20,
        },
        // 15: Open World - Atmospheric field diffusion and ambient wind staging
        15 => Sound3dModeProfile {
            side_expansion: 1.65,
            wet_gain: 0.34,
            reverb_feedback: 0.87,
            reverb_damp: 0.26,
            sub_bass_gain: 1.10,
            vocal_focus_gain: 1.05,
            cross_bleed: 0.25,
            early_refl_gain: 0.32,
        },
        // 16: Lo-Fi Room - Warm retro tape saturation and intimate close-mic feel
        16 => Sound3dModeProfile {
            side_expansion: 1.15,
            wet_gain: 0.20,
            reverb_feedback: 0.68,
            reverb_damp: 0.55,
            sub_bass_gain: 1.20,
            vocal_focus_gain: 1.05,
            cross_bleed: 0.14,
            early_refl_gain: 0.22,
        },
        // 17: Live Opera - Grand Opera House: Tiered balcony reflections
        17 => Sound3dModeProfile {
            side_expansion: 1.55,
            wet_gain: 0.42,
            reverb_feedback: 0.92,
            reverb_damp: 0.22,
            sub_bass_gain: 1.05,
            vocal_focus_gain: 1.30,
            cross_bleed: 0.22,
            early_refl_gain: 0.34,
        },
        // 18: Cyberpunk - Wide holographic stereo field and metallic echoes
        18 => Sound3dModeProfile {
            side_expansion: 1.80,
            wet_gain: 0.36,
            reverb_feedback: 0.89,
            reverb_damp: 0.16,
            sub_bass_gain: 1.35,
            vocal_focus_gain: 1.00,
            cross_bleed: 0.28,
            early_refl_gain: 0.35,
        },
        // 19: ASMR Micro - Ultra-Close ASMR: Micro-detail proximity effect
        19 => Sound3dModeProfile {
            side_expansion: 0.95,
            wet_gain: 0.05,
            reverb_feedback: 0.40,
            reverb_damp: 0.60,
            sub_bass_gain: 0.90,
            vocal_focus_gain: 1.40,
            cross_bleed: 0.08,
            early_refl_gain: 0.08,
        },
        // 20: Audiophile - Pristine high-resolution staging with natural air
        20 => Sound3dModeProfile {
            side_expansion: 1.28,
            wet_gain: 0.18,
            reverb_feedback: 0.78,
            reverb_damp: 0.38,
            sub_bass_gain: 1.02,
            vocal_focus_gain: 1.08,
            cross_bleed: 0.15,
            early_refl_gain: 0.20,
        },
        // 21: Festival EDM - Punchy 85 Hz bass, wide synth stage & tight club decay
        21 => Sound3dModeProfile {
            side_expansion: 1.52,
            wet_gain: 0.22,
            reverb_feedback: 0.78,
            reverb_damp: 0.34,
            sub_bass_gain: 1.48,
            vocal_focus_gain: 1.05,
            cross_bleed: 0.20,
            early_refl_gain: 0.22,
        },
        // 22: Hip-Hop / 10D - Heavy 808 sub-bass anchor + deep 10D spatial hall
        22 => Sound3dModeProfile {
            side_expansion: 1.48,
            wet_gain: 0.27,
            reverb_feedback: 0.85,
            reverb_damp: 0.36,
            sub_bass_gain: 1.60,
            vocal_focus_gain: 1.12,
            cross_bleed: 0.24,
            early_refl_gain: 0.24,
        },
        // 23: Acoustic Room - Intimate wooden hall & natural guitar/vocal shimmer
        23 => Sound3dModeProfile {
            side_expansion: 1.24,
            wet_gain: 0.19,
            reverb_feedback: 0.70,
            reverb_damp: 0.42,
            sub_bass_gain: 1.08,
            vocal_focus_gain: 1.22,
            cross_bleed: 0.16,
            early_refl_gain: 0.26,
        },
        // 24: Symphonic Hall - Grand golden symphony hall & lush strings panorama
        24 => Sound3dModeProfile {
            side_expansion: 1.58,
            wet_gain: 0.36,
            reverb_feedback: 0.89,
            reverb_damp: 0.26,
            sub_bass_gain: 1.12,
            vocal_focus_gain: 1.14,
            cross_bleed: 0.22,
            early_refl_gain: 0.32,
        },
        // 25: Podcast Voice - Ultra-clear frontal broadcast voice, minimal echo distraction
        25 => Sound3dModeProfile {
            side_expansion: 1.08,
            wet_gain: 0.08,
            reverb_feedback: 0.48,
            reverb_damp: 0.58,
            sub_bass_gain: 0.92,
            vocal_focus_gain: 1.50,
            cross_bleed: 0.12,
            early_refl_gain: 0.12,
        },
        // 26: Thriller Dark - Deep atmospheric tension, wide surround shadows
        26 => Sound3dModeProfile {
            side_expansion: 1.72,
            wet_gain: 0.40,
            reverb_feedback: 0.90,
            reverb_damp: 0.20,
            sub_bass_gain: 1.38,
            vocal_focus_gain: 1.18,
            cross_bleed: 0.28,
            early_refl_gain: 0.36,
        },
        // 27+: Custom baseline (Engine swaps in user's live custom profile when mode == SOUND_3D_CUSTOM_MODE)
        _ => Sound3dModeProfile {
            side_expansion: 1.32,
            wet_gain: 0.22,
            reverb_feedback: 0.80,
            reverb_damp: 0.34,
            sub_bass_gain: 1.10,
            vocal_focus_gain: 1.12,
            cross_bleed: 0.18,
            early_refl_gain: 0.24,
        },
    }
}

/// Returns recommended `(room_size_scale, elevation_z)` defaults when Auto Room/Elevation are selected.
pub fn get_sound_3d_mode_defaults(mode: u8) -> (f32, f32) {
    match mode {
        0 => (1.00, 0.00),   // Default (1.0x reference)
        1 => (1.42, 0.45),   // Atmos (wide background room & elevated ceiling height)
        2 => (0.95, 0.00),   // Club
        3 => (1.35, 0.20),   // Concert
        4 => (0.85, 0.15),   // Gaming 360°
        5 => (1.42, 0.25),   // Cinema IMAX
        6 => (0.65, 0.00),   // Studio Pro (tight booth)
        7 => (1.75, 0.35),   // Stadium
        8 => (1.68, 0.55),   // Cathedral (high vaulted dome)
        9 => (0.82, 0.05),   // Jazz Lounge
        10 => (0.92, 0.10),  // Vocal Center
        11 => (1.20, 0.15),  // Surround 7.1
        12 => (1.30, 0.25),  // Binaural 8D
        13 => (0.68, -0.05), // Night Mode
        14 => (1.05, -0.20), // Bass Extreme
        15 => (1.55, 0.30),  // Open World
        16 => (0.62, -0.10), // Lo-Fi Room
        17 => (1.50, 0.40),  // Live Opera
        18 => (1.40, 0.30),  // Cyberpunk
        19 => (0.40, 0.00),  // ASMR Micro (ultra-close proximity)
        20 => (1.05, 0.08),  // Audiophile
        21 => (1.18, 0.15),  // Festival EDM
        22 => (1.22, 0.10),  // Hip-Hop / 10D
        23 => (0.78, 0.05),  // Acoustic Room
        24 => (1.52, 0.30),  // Symphonic Hall
        25 => (0.50, 0.05),  // Podcast Voice
        26 => (1.58, -0.25), // Thriller Dark
        _ => (1.00, 0.00),
    }
}

/// Pure FLAC Audiophile Holographic 3D Spatial Engine
///
/// Delivers wide holographic soundstage, distinct vocal/instrument separation,
/// and natural acoustic room envelopment with ZERO distortion, ZERO buzzing,
/// and ZERO slapback echo:
///
/// 1. True Instrument & Vocal Separation:
///    - Mid channel: Crisp frontal projection (lead vocal / dialogue / crosshair center).
///    - Side channel: Expanded lateral soundstage (guitars, pianos, synths, cymbals,
///      and footsteps placed into distinct 3D physical locations).
///    - High-pass filtered at 120 Hz to anchor kick and sub-bass squarely in center.
///
/// 2. Reference-Matched Binaural Orbit:
///    - 12.5 second horizontal circle with a fatigue-safe ±0.48 pan limit.
///    - 28-sample ITD at 48 kHz plus 3.5 kHz head shadow.
///    - Sub-bass remains centered while the >120 Hz scene moves around the listener.
///
/// 3. Rich 3D acoustic-room / concert-hall depth:
///    - Schroeder-Moorer 16-comb + 8-allpass reverberation with smooth decay (~1.65s RT60).
///    - Multi-tap early reflections with 4.5 kHz acoustic wall absorption.
///    - WET_GAIN = 0.22 matching the measured reference-room ambience.
///
/// 4. Controlled high-gain output:
///    - Quiet detail remains linear while a smooth peak limiter prevents downstream hard clipping.
const ITD_CAP: usize = 256;
const ITD_MASK: usize = ITD_CAP - 1;
const REFL_CAP: usize = 8192;
const REFL_MASK: usize = REFL_CAP - 1;
const BAND_ITD_CAP: usize = 64;
const BAND_ITD_MASK: usize = BAND_ITD_CAP - 1;

// A centered source has no stereo difference to widen. Use short, unequal
// paths for the upper band only. Adding the result with opposite signs
// preserves the mono sum, without adding feedback or moving the direct voice.
struct CenterField {
    delay: Box<[f32]>,
    write: usize,
    low: f32,
}
impl Default for CenterField {
    fn default() -> Self {
        Self { delay: vec![0.; 4096].into_boxed_slice(), write: 0, low: 0. }
    }
}
impl CenterField {
    fn clear(&mut self) {
        self.delay.fill(0.);
        self.low = 0.;
        self.write = 0;
    }
    #[inline]
    fn side(&mut self, mid: f32, sr: f32, lp: f32) -> f32 {
        self.low = sanitize_audio_sample(lp*self.low + (1.-lp)*mid);
        let i = self.write;
        self.delay[i] = sanitize_audio_sample(mid-self.low);
        let tap = |seconds:f32| self.delay[i.wrapping_sub((sr*seconds).round() as usize) & 4095];
        let side = 0.24*tap(0.00317) - 0.115*tap(0.00743) + 0.065*tap(0.00139);
        self.write = (i+1) & 4095;
        side
    }
}

pub struct Spatial3dEngine {
    field: CenterField,
    mid_bass: BiquadState,
    mid_vocal: BiquadState,
    air_l: BiquadState,
    air_r: BiquadState,
    side_hp: BiquadState,
    orbit_mid_hp: BiquadState,
    itd_l: Box<[f32]>,
    itd_r: Box<[f32]>,
    itd_idx: usize,
    head_shadow_l: BiquadState,
    head_shadow_r: BiquadState,
    elev_peak_l: BiquadState,
    elev_peak_r: BiquadState,
    elev_notch_l: BiquadState,
    elev_notch_r: BiquadState,
    elev_peak_coeffs: BiquadCoeffs,
    elev_notch_coeffs: BiquadCoeffs,
    cached_elev_key: i32,
    refl_l: Box<[f32]>,
    refl_r: Box<[f32]>,
    refl_idx: usize,
    refl_damp_l: BiquadState,
    refl_damp_r: BiquadState,
    reverb: FreeverbStereo,
    azimuth: f32,
    last_motion: [f32; 3],
    wet_mix: f32,
    power_l: f32,
    power_r: f32,
    power_lr: f32,
    mode: u8,
    reverb_percent: u8,
    intensity_percent: u8,
    motion_mode: u8,
    room_size_percent: u8,
    elevation_pct: Option<i8>,
    custom_profile: Sound3dModeProfile,
    custom_room_percent: u8,
    custom_elev_pct: Option<i8>,
    stage_active: bool,
    stage_auto: bool,
    stage_pan: f32,
    stage_depth: f32,
    stage_width: f32,
    stage_bass: f32,
    stage_vocal: f32,
    stage_only: bool,
    stage_bands: StageBandCoords,
    stage_band_elevs: StageBandElevs,
    band_bass_lp_l: BiquadState,
    band_bass_lp_r: BiquadState,
    band_vocal_lp_l: BiquadState,
    band_vocal_lp_r: BiquadState,
    band_inst_lp_l: BiquadState,
    band_inst_lp_r: BiquadState,
    band_back_lp_l: [f32; 4],
    band_back_lp_r: [f32; 4],
    band_itd_l: [[f32; BAND_ITD_CAP]; 4],
    band_itd_r: [[f32; BAND_ITD_CAP]; 4],
    band_itd_idx: usize,
    stage_eq_l: [BiquadState; 5],
    stage_eq_r: [BiquadState; 5],
    stage_coeffs_l: [BiquadCoeffs; 5],
    stage_coeffs_r: [BiquadCoeffs; 5],
    stage_coeffs_tick: u16,
    cached_stage_key: u64,
    auto_l: [f32; 4],
    auto_r: [f32; 4],
    auto_lr: [f32; 4],
    auto_lag_l: [f32; 4],
    auto_lag_r: [f32; 4],
    auto_pan: [f32; 4],
    auto_depth: [f32; 4],
    auto_elev: [f32; 4],
    auto_active_mask: u8,
    // Sample-rate-invariant cache (avoids per-sample .exp() calls)
    cached_sr: f32,
    ema_a_25ms: f32,
    smooth_a_32ms: f32,
    lp_a_1ms: f32,
    band_probe_lag: usize,
    base_itd_samples: f32,
    hrtf_tuning: [i8; 2],
    hrtf_profile: HrtfProfile,
    room_ext: binaural_hrir::RoomExternalizer,
    stereo_side_hrir_l: binaural_hrir::DirectionalHrirFilter,
    stereo_side_hrir_r: binaural_hrir::DirectionalHrirFilter,
    cached_stereo_hrtf_key: u64,
    discrete_surround_env: f32,
    surround_mix: f32,
    center_pan: f32,
    upmix_bass_lp: f32,
    upmix_side_lp: f32,
    upmix_width: f32,
}

impl Default for Spatial3dEngine {
    fn default() -> Self {
        let mut s = Self {
            mid_bass: BiquadState::default(),
            mid_vocal: BiquadState::default(),
            air_l: BiquadState::default(),
            air_r: BiquadState::default(),
            side_hp: BiquadState::default(),
            orbit_mid_hp: BiquadState::default(),
            itd_l: vec![0.0_f32; ITD_CAP].into_boxed_slice(),
            itd_r: vec![0.0_f32; ITD_CAP].into_boxed_slice(),
            itd_idx: 0,
            head_shadow_l: BiquadState::default(),
            head_shadow_r: BiquadState::default(),
            elev_peak_l: BiquadState::default(),
            elev_peak_r: BiquadState::default(),
            elev_notch_l: BiquadState::default(),
            elev_notch_r: BiquadState::default(),
            elev_peak_coeffs: BiquadCoeffs::IDENTITY,
            elev_notch_coeffs: BiquadCoeffs::IDENTITY,
            cached_elev_key: i32::MIN,
            refl_l: vec![0.0_f32; REFL_CAP].into_boxed_slice(),
            refl_r: vec![0.0_f32; REFL_CAP].into_boxed_slice(),
            refl_idx: 0,
            refl_damp_l: BiquadState::default(),
            refl_damp_r: BiquadState::default(),
            reverb: FreeverbStereo::default(),
            azimuth: 0.0,
            last_motion: [0.; 3],
            field: CenterField::default(),
            wet_mix: 0.0,
            power_l: 0.0,
            power_r: 0.0,
            power_lr: 0.0,
            mode: 0,
            reverb_percent: 0,
            intensity_percent: 0,
            motion_mode: 0,
            room_size_percent: 0,
            elevation_pct: None,
            custom_profile: get_sound_3d_mode_profile(0),
            custom_room_percent: 50,
            custom_elev_pct: None,
            stage_active: false,
            stage_auto: false,
            stage_pan: 0.0,
            stage_depth: 0.0,
            stage_width: 1.0,
            stage_bass: 1.0,
            stage_vocal: 1.0,
            stage_only: false,
            stage_bands: StageBandCoords::default(),
            stage_band_elevs: StageBandElevs::default(),
            band_bass_lp_l: BiquadState::default(),
            band_bass_lp_r: BiquadState::default(),
            band_vocal_lp_l: BiquadState::default(),
            band_vocal_lp_r: BiquadState::default(),
            band_inst_lp_l: BiquadState::default(),
            band_inst_lp_r: BiquadState::default(),
            band_back_lp_l: [0.0; 4],
            band_back_lp_r: [0.0; 4],
            band_itd_l: [[0.0; BAND_ITD_CAP]; 4],
            band_itd_r: [[0.0; BAND_ITD_CAP]; 4],
            band_itd_idx: 0,
            stage_eq_l: [BiquadState::default(); 5],
            stage_eq_r: [BiquadState::default(); 5],
            stage_coeffs_l: [BiquadCoeffs::IDENTITY; 5],
            stage_coeffs_r: [BiquadCoeffs::IDENTITY; 5],
            stage_coeffs_tick: 0,
            cached_stage_key: u64::MAX,
            auto_l: [0.0; 4],
            auto_r: [0.0; 4],
            auto_lr: [0.0; 4],
            auto_lag_l: [0.0; 4],
            auto_lag_r: [0.0; 4],
            auto_pan: [0.0; 4],
            auto_depth: [0.0; 4],
            auto_elev: [0.0; 4],
            auto_active_mask: 0,
            cached_sr: 0.0,
            ema_a_25ms: 0.0,
            smooth_a_32ms: 0.0,
            lp_a_1ms: 0.0,
            band_probe_lag: 4,
            base_itd_samples: 12.0,
            hrtf_tuning: [0; 2],
            hrtf_profile: HrtfProfile::BalancedStudio,
            room_ext: binaural_hrir::RoomExternalizer::default(),
            stereo_side_hrir_l: binaural_hrir::DirectionalHrirFilter::default(),
            stereo_side_hrir_r: binaural_hrir::DirectionalHrirFilter::default(),
            cached_stereo_hrtf_key: u64::MAX,
            discrete_surround_env: 0.0,
            surround_mix: 0.0,
            center_pan: 0.0,
            upmix_bass_lp: 0.0,
            upmix_side_lp: 0.0,
            upmix_width: 1.0,
        };
        s.ensure_sr_cache(48_000.0);
        s.ensure_stereo_side_hrir(48_000.0, 0.0);
        s
    }
}

#[inline]
fn advance_motion_trajectory(motion_mode: u8, azimuth: &mut f32, sr: f32) -> (f32, f32, f32) {
    if motion_mode == 0 {
        return (0.0, 0.0, 0.0);
    }
    let (speed, max_pan) = match motion_mode {
        1 => (12.0, 0.65),  // 8D Orbit Slow
        2 => (6.0, 0.72),   // 8D Orbit Fast
        3 => (3.0, 0.82),   // Ping-Pong L-R
        4 => (4.5, 0.58),   // Sine Wave Pan
        5 => (8.0, 0.70),   // Spiral 3D
        6 => (5.0, 0.64),   // Front Sweep
        7 => (7.0, 0.66),   // Rear Arc Sweep
        8 => (4.0, 0.75),   // Vortex Swirl
        9 => (10.0, 0.40),  // Floating Drift
        10 => (10.0, 0.68), // 8D Helical (XYZ)
        11 => (8.0, 0.72),  // Figure-8 Infinity
        12 => (9.0, 0.58),  // Overhead Halo
        13 => (11.0, 0.48), // Breathing Dome
        14 => (7.5, 0.70), // Reverse orbit
        15 => (6.5, 0.27), // Vertical loop
        16 => (9.5, 0.66), // Clover
        17 => (4.8, 0.76), // Flyby
        18 => (13.0, 0.52), // Tilted ring
        19 => (7.2, 0.33), // Front to back
        20 => (12.5, 0.72), // Double helix
        _ => (12.0, 0.0),
    };
    let d_theta = core::f32::consts::TAU / (sr.max(1.0) * speed);
    *azimuth = (*azimuth + d_theta) % core::f32::consts::TAU;
    let th = *azimuth;
    let s = th.sin();
    let c = th.cos();

    match motion_mode {
        1 | 2 => (s * max_pan, -c * 0.45, 0.0),
        3 => {
            let ax = s.abs();
            let ax_s = ax.sqrt();
            (s.signum() * (ax * ax_s).sqrt() * max_pan, 0.0, 0.0)
        }
        4 => (s * max_pan, 0.0, 0.0),
        5 => {
            let radius = 0.55 - 0.35 * c;
            (
                s * max_pan * radius,
                -c * 0.45 * radius,
                c * 0.25,
            )
        }
        6 => (s * max_pan, -0.55 + 0.20 * s.abs(), 0.05),
        7 => (s * max_pan, 0.55 + 0.25 * c, -0.05),
        8 => {
            let phase = th + 0.65 * s;
            (phase.sin() * max_pan, phase.cos() * 0.50, s * 0.25)
        }
        9 => (
            (s * 0.65 + (th * 2.0).sin() * 0.35) * max_pan,
            c * 0.30,
            (th * 3.0).sin() * 0.22,
        ),
        10 => (s * max_pan, -c * 0.45, (2.0 * th).sin() * 0.60),
        11 => (s * max_pan, (2.0 * th).sin() * 0.48, c * 0.22),
        12 => (s * max_pan, -c * 0.40, 0.65 + 0.15 * (2.0 * th).cos()),
        13 => (
            s * max_pan,
            -0.25 + 0.35 * c,
            0.45 * (1.0 - c),
        ),
        14 => (-s * max_pan, -0.48 * c, 0.08 * s),
        15 => (s * c * max_pan, -0.68 * c, 0.80 * s),
        16 => {
            let radius = 0.60 + 0.37 * (3.0 * th).cos();
            (s * max_pan * radius, -0.72 * c * radius, 0.28 * (3.0 * th).sin())
        }
        17 => (s * max_pan, -0.65 * c * c, 0.52 * c),
        18 => ((s + c) * max_pan * 0.70, 0.47 * (s - c), -0.63 * s),
        19 => (max_pan * (2.0 * th).sin(), -0.82 * c, 0.10 + 0.18 * s),
        20 => (max_pan * (2.0 * th).sin(), -0.51 * (2.0 * th).cos(), 0.68 * c),
        _ => (s * max_pan, 0.0, 0.0),
    }
}

fn compute_manual_stage_coeffs(
    sr: f32,
    bands: StageBandCoords,
    elevs: StageBandElevs,
) -> ([BiquadCoeffs; 5], [BiquadCoeffs; 5]) {
    let manual_coords = [bands.bass, bands.vocal, bands.inst, bands.air];
    let manual_elevs = [elevs.bass, elevs.vocal, elevs.inst, elevs.air];
    let mut db_l = [0.0_f32; 5];
    let mut db_r = [0.0_f32; 5];
    let mut back_l_sum = 0.0_f32;
    let mut back_r_sum = 0.0_f32;
    let mut placed = 0.0_f32;
    for (b, coord) in manual_coords.iter().enumerate() {
        if let Some((pan, depth)) = *coord {
            let pan_c = pan.clamp(-1.0, 1.0);
            let mag = pan_c.abs();
            let front = (-depth).max(0.0);
            let back = depth.max(0.0);
            let depth_db = front * 1.8 - back * 3.0;
            let bz = manual_elevs[b].unwrap_or(0.0);
            let elev_band_db = match b {
                0 => (-bz).max(0.0) * 1.6 - bz.max(0.0) * 0.8,
                1 => -bz.max(0.0) * 0.8 + bz.clamp(-0.5, 0.5) * 0.5,
                _ => bz * 2.0,
            };
            let (pan_l, pan_r) = if pan_c < 0.0 {
                (mag * 2.2, -mag * 13.5)
            } else {
                (-mag * 13.5, mag * 2.2)
            };
            db_l[b] = (pan_l + depth_db + elev_band_db).clamp(-15.0, 5.5);
            db_r[b] = (pan_r + depth_db + elev_band_db).clamp(-15.0, 5.5);
            back_l_sum += back * (1.0 - pan_c * 0.4);
            back_r_sum += back * (1.0 + pan_c * 0.4);
            placed += 1.0;
        }
    }
    let rear_l_db = if placed > 0.0 {
        -(back_l_sum / placed).clamp(0.0, 1.5) * 3.8
    } else {
        0.0
    };
    let rear_r_db = if placed > 0.0 {
        -(back_r_sum / placed).clamp(0.0, 1.5) * 3.8
    } else {
        0.0
    };
    (
        [
            BiquadCoeffs::low_shelf(145.0, sr, db_l[0]),
            BiquadCoeffs::peaking(800.0, sr, 1.80, db_l[1]),
            BiquadCoeffs::peaking(2800.0, sr, 1.80, db_l[2]),
            BiquadCoeffs::high_shelf(5800.0, sr, db_l[3]),
            BiquadCoeffs::high_shelf(4200.0, sr, rear_l_db),
        ],
        [
            BiquadCoeffs::low_shelf(145.0, sr, db_r[0]),
            BiquadCoeffs::peaking(800.0, sr, 1.80, db_r[1]),
            BiquadCoeffs::peaking(2800.0, sr, 1.80, db_r[2]),
            BiquadCoeffs::high_shelf(5800.0, sr, db_r[3]),
            BiquadCoeffs::high_shelf(4200.0, sr, rear_r_db),
        ],
    )
}

impl Spatial3dEngine {
    // Follow mode changes without moving the PCM clock or buffering audio.
    #[inline]
    fn advance_motion(&mut self, sr: f32) -> (f32, f32, f32) {
        let (x, y, z) = advance_motion_trajectory(self.motion_mode, &mut self.azimuth, sr);
        let follow = (200.0 / sr.max(1.0)).min(1.0);
        for (pos, target) in self.last_motion.iter_mut().zip([x, y, z]) {
            *pos += (target - *pos) * follow;
            if target == 0.0 && pos.abs() < 1e-6 {
                *pos = 0.0;
            }
        }
        let [x, y, z] = self.last_motion;
        (x, y, z)
    }

    #[inline]
    fn pan_gains(pan: f32) -> (f32, f32) {
        // Unity at centre, constant power through the centre crossing.
        let angle = pan * core::f32::consts::FRAC_PI_4;
        let (s, c) = angle.sin_cos();
        (c - s, c + s)
    }

    #[inline]
    fn ensure_sr_cache(&mut self, sample_rate: f32) -> f32 {
        let sr = sample_rate.max(8000.0);
        if (sr - self.cached_sr).abs() > 0.1 {
            self.cached_sr = sr;
            self.ema_a_25ms = (-1.0 / (sr * 0.025)).exp();
            self.smooth_a_32ms = 1.0 - (-1.0 / (sr * 0.032)).exp();
            self.lp_a_1ms = (-1.0 / (sr * 0.001)).exp();
            self.cached_stage_key = u64::MAX;
            self.band_probe_lag = ((4.0 * sr / 48_000.0).round() as usize).clamp(1, 32);
            self.base_itd_samples = (12.0 * sr / 48_000.0).clamp(2.0, 120.0);
            self.cached_elev_key = i32::MIN;
        }
        sr
    }

    #[inline]
    fn ensure_stereo_side_hrir(&mut self, sr: f32, elev: f32) {
        let elev_key = (elev.clamp(-1.0, 1.0) * 16.0).round() as i8 as u8 as u64;
        let key = ((sr.round() as u64) << 16) | (elev_key << 8) | (self.hrtf_profile as u64);
        if self.cached_stereo_hrtf_key != key {
            self.cached_stereo_hrtf_key = key;
            let elev_deg = elev.clamp(-1.0, 1.0) * 45.0;
            self.stereo_side_hrir_l
                .configure_personal(-95.0, elev_deg, sr, self.hrtf_profile, self.hrtf_tuning);
            self.stereo_side_hrir_r
                .configure_personal(95.0, elev_deg, sr, self.hrtf_profile, self.hrtf_tuning);
        }
    }

    #[inline]
    fn ensure_elev_coeffs(&mut self, elev: f32, sr: f32) {
        let scaled = elev.clamp(-1.0, 1.0) * 50.0;
        if (scaled - self.cached_elev_key as f32).abs() <= 0.75
            && self.cached_elev_key != i32::MIN
        {
            return;
        }
        let key = scaled.round() as i32;
        if key != self.cached_elev_key {
            self.cached_elev_key = key;
            let z = key as f32 / 50.0;
            if z.abs() < 0.02 {
                self.elev_peak_coeffs = BiquadCoeffs::IDENTITY;
                self.elev_notch_coeffs = BiquadCoeffs::IDENTITY;
            } else if z >= 0.02 {
                // Overhead Pinna Ridge (~7.2-8.6 kHz lift) + Pinna Elevation Notch (~3.75-4.2 kHz dip)
                let e = z;
                self.elev_peak_coeffs =
                    BiquadCoeffs::peaking((7200.0 + e * 1400.0).min(sr * 0.44), sr, 1.6, 3.2 * e);
                self.elev_notch_coeffs =
                    BiquadCoeffs::peaking((4200.0 - e * 450.0).min(sr * 0.44), sr, 2.2, -2.5 * e);
            } else {
                // Floor/Below HRTF Cue: torso warmth resonance + upper pinna high shadow
                let e = -z;
                self.elev_peak_coeffs =
                    BiquadCoeffs::peaking(285.0_f32.min(sr * 0.44), sr, 1.1, 2.4 * e);
                self.elev_notch_coeffs =
                    BiquadCoeffs::peaking(7600.0_f32.min(sr * 0.44), sr, 1.2, -3.2 * e);
            }
        }
    }

    #[inline]
    fn apply_elevation_hrtf(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut ol = l;
        let mut or = r;
        if !self.elev_peak_coeffs.is_identity() {
            ol = self.elev_peak_l.process(ol, &self.elev_peak_coeffs);
            or = self.elev_peak_r.process(or, &self.elev_peak_coeffs);
        }
        if !self.elev_notch_coeffs.is_identity() {
            ol = self.elev_notch_l.process(ol, &self.elev_notch_coeffs);
            or = self.elev_notch_r.process(or, &self.elev_notch_coeffs);
        }
        (ol, or)
    }

    pub fn reset(&mut self) {
        self.mid_bass.reset();
        self.mid_vocal.reset();
        self.air_l.reset();
        self.air_r.reset();
        self.side_hp.reset();
        self.orbit_mid_hp.reset();
        self.itd_l.fill(0.0);
        self.itd_r.fill(0.0);
        self.itd_idx = 0;
        self.head_shadow_l.reset();
        self.head_shadow_r.reset();
        self.elev_peak_l.reset();
        self.elev_peak_r.reset();
        self.elev_notch_l.reset();
        self.elev_notch_r.reset();
        self.elev_peak_coeffs = BiquadCoeffs::IDENTITY;
        self.elev_notch_coeffs = BiquadCoeffs::IDENTITY;
        self.cached_elev_key = i32::MIN;
        self.refl_l.fill(0.0);
        self.refl_r.fill(0.0);
        self.refl_idx = 0;
        self.refl_damp_l.reset();
        self.refl_damp_r.reset();
        self.reverb.reset();
        self.azimuth = 0.0;
        self.field.clear();
        self.wet_mix = 0.0;
        self.power_l = 0.0;
        self.power_r = 0.0;
        self.power_lr = 0.0;
        self.band_bass_lp_l.reset();
        self.band_bass_lp_r.reset();
        self.band_vocal_lp_l.reset();
        self.band_vocal_lp_r.reset();
        self.band_inst_lp_l.reset();
        self.band_inst_lp_r.reset();
        self.band_back_lp_l.fill(0.0);
        self.band_back_lp_r.fill(0.0);
        for b in 0..4 {
            self.band_itd_l[b].fill(0.0);
            self.band_itd_r[b].fill(0.0);
        }
        self.band_itd_idx = 0;
        for s in 0..5 {
            self.stage_eq_l[s].reset();
            self.stage_eq_r[s].reset();
            self.stage_coeffs_l[s] = BiquadCoeffs::IDENTITY;
            self.stage_coeffs_r[s] = BiquadCoeffs::IDENTITY;
        }
        self.stage_coeffs_tick = 0;
        self.cached_stage_key = u64::MAX;
        self.auto_l.fill(0.0);
        self.auto_r.fill(0.0);
        self.auto_lr.fill(0.0);
        self.auto_lag_l.fill(0.0);
        self.auto_lag_r.fill(0.0);
        self.auto_pan.fill(0.0);
        self.auto_depth.fill(0.0);
        self.auto_elev.fill(0.0);
        self.auto_active_mask = 0;
        self.room_ext.reset();
        self.stereo_side_hrir_l.reset();
        self.stereo_side_hrir_r.reset();
        self.discrete_surround_env = 0.0;
        self.surround_mix = 0.0;
        self.center_pan = 0.0;
        self.upmix_bass_lp = 0.0;
        self.upmix_side_lp = 0.0;
        self.upmix_width = 1.0;
    }

    #[inline]
    pub fn set_params(&mut self, mode: u8, reverb_percent: u8, intensity_percent: u8) {
        self.set_params_ex(mode, reverb_percent, intensity_percent, 0);
    }

    #[inline]
    pub fn set_params_ex(
        &mut self,
        mode: u8,
        reverb_percent: u8,
        intensity_percent: u8,
        motion_mode: u8,
    ) {
        self.stage_only = motion_mode & (0x80 | ROOM_OFF) != 0;
        self.mode = mode.min((SOUND_3D_MODE_COUNT - 1) as u8);
        self.reverb_percent = reverb_percent.min(100);
        self.intensity_percent = intensity_percent.min(100);
        self.motion_mode = if motion_mode & 0x80 != 0 {
            0
        } else {
            (motion_mode & 0x3F).min((SPATIAL_MOTION_MODE_COUNT - 1) as u8)
        };
    }

    #[inline]
    pub fn set_3d_ext(&mut self, packed_ext: u32) {
        let (room, elev, custom_room, custom_elev) = unpack_sound_3d_ext(packed_ext);
        self.room_size_percent = room;
        self.elevation_pct = elev;
        self.custom_room_percent = custom_room;
        self.custom_elev_pct = custom_elev;
    }

    #[inline]
    pub fn set_custom_profile(&mut self, lo: u32, hi: u32) {
        self.custom_profile = unpack_custom_3d_profile(lo, hi);
    }

    #[inline]
    pub fn set_stage_params(&mut self, packed: u32) {
        let (active, pan, depth, width, bass, vocal) = unpack_stage_3d_params(packed);
        self.stage_active = active;
        let auto = active && (packed & STAGE_FLAG_AUTO) != 0;
        if self.stage_auto != auto {
            // Automatic and manual positioning share the front filter bank.
            self.cached_stage_key = u64::MAX;
            self.stage_coeffs_tick = 0;
        }
        self.stage_auto = auto;
        self.stage_pan = pan;
        self.stage_depth = depth;
        self.stage_width = width;
        self.stage_bass = bass;
        self.stage_vocal = vocal;
    }

    #[inline]
    pub fn set_stage_bands(&mut self, packed: u32) {
        self.stage_bands = unpack_stage_3d_bands(packed);
    }

    #[inline]
    pub fn set_stage_band_elevs(&mut self, packed: u32) {
        self.stage_band_elevs = unpack_stage_3d_band_elevs(packed);
    }

    pub fn live_auto_bands(&self) -> StageBandCoords {
        if !self.stage_auto {
            return StageBandCoords::default();
        }
        let get = |b: usize| -> Option<(f32, f32)> {
            ((self.auto_active_mask & (1 << b)) != 0).then_some((
                (self.auto_pan[b] * 1.45).clamp(-1.0, 1.0),
                (self.auto_depth[b] * 1.18).clamp(-1.0, 1.0),
            ))
        };
        StageBandCoords {
            bass: get(0),
            vocal: get(1),
            inst: get(2),
            air: get(3),
        }
    }

    pub fn live_auto_elevs(&self) -> StageBandElevs {
        if !self.stage_auto {
            return StageBandElevs::default();
        }
        let get = |b: usize| -> Option<f32> {
            ((self.auto_active_mask & (1 << b)) != 0).then_some(self.auto_elev[b])
        };
        let mut sum = 0.0_f32;
        let mut cnt = 0.0_f32;
        for b in 0..4 {
            if (self.auto_active_mask & (1 << b)) != 0 {
                sum += self.auto_elev[b];
                cnt += 1.0;
            }
        }
        StageBandElevs {
            bass: get(0),
            vocal: get(1),
            inst: get(2),
            air: get(3),
            global: (cnt > 0.0).then_some((sum / cnt).clamp(-1.0, 1.0)),
        }
    }

    #[inline]
    fn active_stage_global_elevation(&self) -> f32 {
        if self.stage_auto {
            let mut sum = 0.0_f32;
            let mut count = 0.0_f32;
            for band in 0..4 {
                if (self.auto_active_mask & (1 << band)) != 0 {
                    sum += self.auto_elev[band];
                    count += 1.0;
                }
            }
            if count > 0.0 {
                return (sum / count).clamp(-1.0, 1.0);
            }
            0.0
        } else {
            self.stage_band_elevs.global.unwrap_or(0.0).clamp(-1.0, 1.0)
        }
    }

    #[inline]
    pub fn params(&self) -> (u8, u8, u8) {
        (self.mode, self.reverb_percent, self.intensity_percent)
    }

    #[inline]
    pub fn motion_mode(&self) -> u8 {
        self.motion_mode
    }

    fn track_speaker_bed(&mut self, frame: &[f32]) {
        // Windows 5.1 and 7.1 orders share FL, FR, FC, LFE and a surround pair.
        let (fl, fr, fc, lfe) = (frame[0], frame[1], frame[2], frame[3]);
        let (bl, br, sl, sr_s) = if frame.len() == 8 {
            (frame[4], frame[5], frame[6], frame[7])
        } else {
            (0., 0., frame[4], frame[5])
        };
        let ema_a = self.ema_a_25ms;
        let one_m_ema = 1. - ema_a;
        let smooth_a = self.smooth_a_32ms;
        let bass_l = fl * 0.35 + sl * 0.35 + bl * 0.35 + lfe * 0.5;
        let bass_r = fr * 0.35 + sr_s * 0.35 + br * 0.35 + lfe * 0.5;
        let vocal_l = fc * 0.707 + fl * 0.5;
        let vocal_r = fc * 0.707 + fr * 0.5;
        let inst_l = fl * 0.45 + sl * 0.85 + bl * 0.85;
        let inst_r = fr * 0.45 + sr_s * 0.85 + br * 0.85;
        let air_l = bl * 0.7 + sl * 0.5 + fl * 0.3;
        let air_r = br * 0.7 + sr_s * 0.5 + fr * 0.3;

        let rear_e = bl * bl + br * br + (sl * sl + sr_s * sr_s) * 0.35;
        let front_e = fl * fl + fr * fr + fc * fc;
        let raw_depth_surround =
            ((rear_e - front_e) / (rear_e + front_e + 1e-6)).clamp(-0.85, 0.90);

        let bands = [
            (bass_l, bass_r),
            (vocal_l, vocal_r),
            (inst_l, inst_r),
            (air_l, air_r),
        ];
        let mut mask = 0u8;
        for (b, &(bl_s, br_s)) in bands.iter().enumerate() {
            self.auto_l[b] =
                self.auto_l[b] * ema_a + bl_s * bl_s * one_m_ema;
            self.auto_r[b] =
                self.auto_r[b] * ema_a + br_s * br_s * one_m_ema;
            let tot = self.auto_l[b] + self.auto_r[b];
            if tot > 3e-6 {
                mask |= 1 << b;
                let pan = ((self.auto_r[b] - self.auto_l[b])
                    / (tot + 1e-7))
                    .clamp(-1.0, 1.0);
                let target_depth = if b <= 1 {
                    raw_depth_surround * 0.45 - 0.25
                } else {
                    raw_depth_surround
                };
                let target_elev = match b {
                    0 => -0.20,
                    1 => 0.08,
                    2 => 0.16,
                    _ => 0.32,
                };
                self.auto_pan[b] += (pan - self.auto_pan[b]) * smooth_a;
                self.auto_depth[b] += (target_depth.clamp(-0.90, 0.90)
                    - self.auto_depth[b])
                    * smooth_a;
                self.auto_elev[b] +=
                    (target_elev - self.auto_elev[b]) * smooth_a;
            }
        }
        self.auto_active_mask = mask;
    }

    fn has_manual_bands(&self) -> bool {
        self.stage_active && !self.stage_auto && (self.stage_bands.bass.is_some()
            || self.stage_bands.vocal.is_some() || self.stage_bands.inst.is_some()
            || self.stage_bands.air.is_some())
    }

    fn prepare_manual_bands(&mut self, sr: f32) {
        let key = u64::from(pack_stage_3d_bands(self.stage_bands))
            | (u64::from(pack_stage_3d_band_elevs(self.stage_band_elevs)) << 32);
        if self.cached_stage_key != key {
            (self.stage_coeffs_l, self.stage_coeffs_r) =
                compute_manual_stage_coeffs(sr, self.stage_bands, self.stage_band_elevs);
            self.cached_stage_key = key;
        }
    }

    fn position_front_bands(&mut self, mut left: f32, mut right: f32) -> (f32, f32) {
        for s in 0..5 {
            if !self.stage_coeffs_l[s].is_identity() {
                left = self.stage_eq_l[s].process(left, &self.stage_coeffs_l[s]);
            }
            if !self.stage_coeffs_r[s].is_identity() {
                right = self.stage_eq_r[s].process(right, &self.stage_coeffs_r[s]);
            }
        }
        (left, right)
    }

    #[inline]
    fn process_speaker_bed(&mut self, frame:&mut [f32], rate:f32) {
        // Keep a real speaker bed for multichannel outputs. Headphone
        // filtering belongs to the final renderer, never to the front pair.
        let profile=if self.mode==SOUND_3D_CUSTOM_MODE {self.custom_profile}
            else {get_sound_3d_mode_profile(self.mode)};
        let sr=self.ensure_sr_cache(rate);
        let (pan,depth,height)=self.advance_motion(sr);
        let bands = self.has_manual_bands();
        let manual=self.stage_active && !self.stage_auto;
        if self.stage_auto {
            self.track_speaker_bed(frame);
        }
        let (left, right) = if bands {
            self.position_front_bands(frame[0], frame[1])
        } else {
            (frame[0], frame[1])
        };
        let pan=(pan+if manual && !bands {self.stage_pan}else{0.}).clamp(-0.95,0.95);
        let depth=(depth+if manual && !bands {self.stage_depth}else{0.}).clamp(-1.,1.);
        let wet=self.wet_mix;
        let width=if self.stage_only {stereo_width(1.22,self.intensity_percent)}
            else{stereo_width(profile.side_expansion,self.intensity_percent)};
        let (front_angle,side_angle,_,lift)=self.hrtf_profile.placement();
        let spread=width*(front_angle/30.).sqrt() * if self.stage_active {self.stage_width}else{1.};
        let mid=(left+right)*0.5;
        let side=(left-right)*0.5;
        let field=self.field.side(mid+0.707*frame[2],sr,self.lp_a_1ms)*width.min(1.6);
        let field=field*(1.-0.7*pan.abs());
        let low_a=self.ema_a_25ms;
        self.upmix_bass_lp+=((1.-low_a)*16.).min(1.)*(mid-self.upmix_bass_lp);
        let highs=mid-self.upmix_bass_lp;
        let (room,default_elev)=get_sound_3d_mode_defaults(self.mode);
        let room=if self.room_size_percent>0 {room_percent_to_scale(self.room_size_percent)}else{room};
        let echo=if self.stage_only {0.}else if self.reverb_percent==0 {profile.wet_gain}else{self.reverb_percent as f32*0.42/100.};
        let (rl,rr)=if echo>0. {self.reverb.process_with_params_and_room(frame[0],frame[1],
            profile.reverb_feedback,profile.reverb_damp,room*sr/48000.)}else{(0.,0.)};
        let back=(0.18*side_angle/90.+0.65*depth.max(0.)+0.1*height).clamp(0.,0.9);
        let l=(mid+side*spread)*(1.-pan).sqrt();
        let r=(mid-side*spread)*(1.+pan).sqrt();
        let center=if self.stage_only {0.}else{0.23*profile.vocal_focus_gain};
        let elev = if manual {
            self.active_stage_global_elevation() + self.elevation_pct.map_or(0., |v| v as f32 / 100.)
        } else {
            self.elevation_pct.map_or(default_elev, |v| v as f32 / 100.)
        };
        self.ensure_elev_coeffs((height+elev+lift/90.).clamp(-1.,1.),sr);
        let (l,r)=self.apply_elevation_hrtf(l,r);
        let front=(1.-back*back).sqrt();
        frame[0]+=wet*(front*(l-mid*center*0.5)+field-frame[0]);
        frame[1]+=wet*(front*(r-mid*center*0.5)-field-frame[1]);
        frame[2]+=wet*center*highs*(1.-pan.abs());
        let last=frame.len()-2;
        let ambience=if self.stage_only {0.}else{profile.early_refl_gain};
        frame[last]+=wet*(side*0.45+field*0.65+highs*ambience+stabilize_reverb_wet(rl)*echo);
        frame[last+1]+=wet*(-side*0.45-field*0.65+highs*ambience+stabilize_reverb_wet(rr)*echo);
        frame[4]+=wet*back*l;
        frame[5]+=wet*back*r;
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_stereo(
        &mut self,
        left: f32,
        right: f32,
        mid_bass_coeffs: &BiquadCoeffs,
        mid_vocal_coeffs: &BiquadCoeffs,
        mid_air_coeffs: &BiquadCoeffs,
        side_hp_coeffs: &BiquadCoeffs,
        shadow_coeffs: &BiquadCoeffs,
        refl_damp_coeffs: &BiquadCoeffs,
        band_bass_coeffs: &BiquadCoeffs,
        band_vocal_coeffs: &BiquadCoeffs,
        band_inst_coeffs: &BiquadCoeffs,
        sample_rate: f32,
    ) -> (f32, f32) {
        let sr = self.ensure_sr_cache(sample_rate);
        let profile = if self.stage_only {
            Sound3dModeProfile {
                side_expansion: 1.0,
                wet_gain: 0.0,
                reverb_feedback: 0.0,
                reverb_damp: 0.5,
                sub_bass_gain: 1.0,
                vocal_focus_gain: 1.0,
                cross_bleed: 0.0,
                early_refl_gain: 0.0,
            }
        } else if self.mode == SOUND_3D_CUSTOM_MODE {
            self.custom_profile
        } else {
            get_sound_3d_mode_profile(self.mode)
        };

        let (default_room, default_elev) = if self.mode == SOUND_3D_CUSTOM_MODE {
            (
                room_percent_to_scale(self.custom_room_percent),
                self.custom_elev_pct.map_or(0.0, |v| v as f32 / 100.0),
            )
        } else {
            get_sound_3d_mode_defaults(self.mode)
        };
        let eff_room = if self.room_size_percent == 0 {
            default_room
        } else {
            room_percent_to_scale(self.room_size_percent)
        };

        let has_band_stage = self.stage_active
            && (self.stage_auto
                || self.stage_bands.bass.is_some()
                || self.stage_bands.vocal.is_some()
                || self.stage_bands.inst.is_some()
                || self.stage_bands.air.is_some());

        let (in_l, in_r) = if has_band_stage {
            let idx = self.band_itd_idx;
            let ema_a = self.ema_a_25ms;
            let one_m_ema = 1.0 - ema_a;
            let smooth_a = self.smooth_a_32ms;

            if self.stage_auto {
                // Side-chain 4-band analyzer ONLY (never subtracted into output audio -> zero hollow/well sound!)
                let bass_l = self.band_bass_lp_l.process(left, band_bass_coeffs);
                let bass_r = self.band_bass_lp_r.process(right, band_bass_coeffs);
                let hi_l = left - bass_l;
                let hi_r = right - bass_r;
                let up6_l = self.band_inst_lp_l.process(hi_l, band_inst_coeffs);
                let up6_r = self.band_inst_lp_r.process(hi_r, band_inst_coeffs);
                let air_l = hi_l - up6_l;
                let air_r = hi_r - up6_r;
                let vocal_l = self.band_vocal_lp_l.process(hi_l, band_vocal_coeffs);
                let vocal_r = self.band_vocal_lp_r.process(hi_r, band_vocal_coeffs);
                let inst_l = up6_l - vocal_l;
                let inst_r = up6_r - vocal_r;

                let bands_in = [
                    (bass_l, bass_r),
                    (vocal_l, vocal_r),
                    (inst_l, inst_r),
                    (air_l, air_r),
                ];

                let mut mask = 0u8;
                let probe_idx = idx.wrapping_sub(self.band_probe_lag) & BAND_ITD_MASK;

                for (b, &(bl, br)) in bands_in.iter().enumerate() {
                    self.auto_l[b] = self.auto_l[b] * ema_a + (bl * bl) * one_m_ema;
                    self.auto_r[b] = self.auto_r[b] * ema_a + (br * br) * one_m_ema;
                    self.auto_lr[b] = self.auto_lr[b] * ema_a + (bl * br) * one_m_ema;

                    if b <= 1 {
                        let prev_l = self.band_itd_l[b][probe_idx];
                        let prev_r = self.band_itd_r[b][probe_idx];
                        self.auto_lag_l[b] = self.auto_lag_l[b] * ema_a + (prev_l * br) * one_m_ema;
                        self.auto_lag_r[b] = self.auto_lag_r[b] * ema_a + (bl * prev_r) * one_m_ema;
                    }
                    self.band_itd_l[b][idx] = bl;
                    self.band_itd_r[b][idx] = br;
                }

                // Spectral pinna tilt: dark/head-shadowed HF relative to Vocal/Low-Mid helps spot rear vs overhead cues.
                let body_e = self.auto_l[0] + self.auto_r[0] + self.auto_l[1] + self.auto_r[1];
                let air_e =
                    self.auto_l[3] + self.auto_r[3] + 0.35 * (self.auto_l[2] + self.auto_r[2]);
                let air_ratio = if body_e > 1e-5 {
                    (air_e / (body_e + 1e-7)).clamp(0.0, 2.0)
                } else {
                    0.4
                };
                let pinna_rear_nudge = ((0.22 - air_ratio) / 0.22).clamp(0.0, 1.0) * 0.55;
                let elev_air_bias = ((air_ratio - 0.30) * 0.85).clamp(-0.35, 0.55);

                for b in 0..4 {
                    let total = self.auto_l[b] + self.auto_r[b];
                    if total > 3e-6 {
                        mask |= 1 << b;
                        let ild_pan =
                            ((self.auto_r[b] - self.auto_l[b]) / (total + 1e-7)).clamp(-1.0, 1.0);
                        let ax = ild_pan.abs();
                        // Fast exact x^0.75 = sqrt(x * sqrt(x)), replacing transcendental powf()
                        let ax_s = ax.sqrt();
                        let ild_shaped = ild_pan.signum() * (ax * ax_s).sqrt();
                        let corr_denom = (self.auto_l[b] * self.auto_r[b]).sqrt() + 1e-7;
                        let corr = (self.auto_lr[b] / corr_denom).clamp(-1.0, 1.0);
                        let raw_pan = if b <= 1 {
                            let itd_pan = ((self.auto_lag_r[b] - self.auto_lag_l[b])
                                / (corr_denom + 1e-7))
                                .clamp(-1.0, 1.0);
                            (ild_shaped * 0.88 + itd_pan * 0.22).clamp(-1.0, 1.0)
                        } else {
                            ild_shaped.clamp(-1.0, 1.0)
                        };
                        let corr_depth = if corr >= 0.80 {
                            -0.75 * ((corr - 0.80) / 0.20)
                        } else {
                            0.90 * ((0.80 - corr) / 1.40).clamp(0.0, 1.0)
                        };
                        let raw_depth = (corr_depth + if b <= 2 { pinna_rear_nudge } else { 0.0 })
                            .clamp(-0.90, 0.90);
                        let raw_elev = match b {
                            0 => (-0.25 + elev_air_bias * 0.3).clamp(-0.85, 0.4),
                            1 => (0.05 + elev_air_bias * 0.4).clamp(-0.5, 0.6),
                            2 => (0.12 + elev_air_bias * 0.6).clamp(-0.5, 0.75),
                            _ => (0.28 + elev_air_bias * 0.8).clamp(-0.3, 0.9),
                        };
                        self.auto_pan[b] += (raw_pan - self.auto_pan[b]) * smooth_a;
                        self.auto_depth[b] += (raw_depth - self.auto_depth[b]) * smooth_a;
                        self.auto_elev[b] += (raw_elev - self.auto_elev[b]) * smooth_a;
                    } else {
                        self.auto_pan[b] *= 0.9992;
                        self.auto_depth[b] *= 0.9992;
                        self.auto_elev[b] *= 0.9992;
                    }
                }
                self.auto_active_mask = mask;
                self.band_itd_idx = (idx + 1) & BAND_ITD_MASK;

                // Refresh smooth minimum-phase spectral panning filters every 64 samples (~1.3 ms)
                if self.stage_coeffs_tick == 0 {
                    let mut db_l = [0.0_f32; 5];
                    let mut db_r = [0.0_f32; 5];
                    let mut back_sum = 0.0_f32;
                    let mut pan_sum = 0.0_f32;
                    let mut depth_sum = 0.0_f32;
                    let mut spread_sum = 0.0_f32;
                    let mut elev_sum = 0.0_f32;
                    let mut active_cnt = 0.0_f32;
                    for b in 0..4 {
                        if (mask & (1 << b)) != 0 {
                            let pan = (self.auto_pan[b] * 1.45).clamp(-1.0, 1.0);
                            let mag = pan.abs();
                            let depth = self.auto_depth[b];
                            let depth_db = (-depth).max(0.0) * 2.0 - depth.max(0.0) * 3.8;
                            let base_presence = match b {
                                0 => 1.2, // Warm Bass/Kick punch
                                1 => 1.5, // Forward Vocal/Dialogue clarity
                                _ => 0.4,
                            };
                            let (pan_l, pan_r) = if pan < 0.0 {
                                (mag * 2.8, -mag * 13.0)
                            } else {
                                (-mag * 13.0, mag * 2.8)
                            };
                            db_l[b] = (pan_l + depth_db + base_presence).clamp(-14.0, 5.0);
                            db_r[b] = (pan_r + depth_db + base_presence).clamp(-14.0, 5.0);
                            pan_sum += self.auto_pan[b];
                            depth_sum += depth;
                            spread_sum += self.auto_pan[b].abs();
                            back_sum += depth.max(0.0);
                            elev_sum += self.auto_elev[b];
                            active_cnt += 1.0;
                        }
                    }
                    if active_cnt > 0.0 {
                        self.stage_pan = (pan_sum / active_cnt).clamp(-1.0, 1.0);
                        self.stage_depth = (depth_sum / active_cnt).clamp(-1.0, 1.0);
                        self.stage_width =
                            (1.15 + (spread_sum / active_cnt) * 1.65).clamp(0.85, 2.80);
                        self.stage_band_elevs.global =
                            Some((elev_sum / active_cnt).clamp(-1.0, 1.0));
                    }
                    let avg_back = if active_cnt > 0.0 {
                        back_sum / active_cnt
                    } else {
                        0.0
                    };
                    let rear_cut = -avg_back * 6.0;
                    self.stage_coeffs_l = [
                        BiquadCoeffs::low_shelf(145.0, sr, db_l[0]),
                        BiquadCoeffs::peaking(800.0, sr, 1.80, db_l[1]),
                        BiquadCoeffs::peaking(2800.0, sr, 1.80, db_l[2]),
                        BiquadCoeffs::high_shelf(5800.0, sr, db_l[3]),
                        BiquadCoeffs::high_shelf(4200.0, sr, rear_cut),
                    ];
                    self.stage_coeffs_r = [
                        BiquadCoeffs::low_shelf(145.0, sr, db_r[0]),
                        BiquadCoeffs::peaking(800.0, sr, 1.80, db_r[1]),
                        BiquadCoeffs::peaking(2800.0, sr, 1.80, db_r[2]),
                        BiquadCoeffs::high_shelf(5800.0, sr, db_r[3]),
                        BiquadCoeffs::high_shelf(4200.0, sr, rear_cut),
                    ];
                }
                self.stage_coeffs_tick = (self.stage_coeffs_tick + 1) & 63;

                let mut out_l = left;
                let mut out_r = right;
                for s in 0..5 {
                    if !self.stage_coeffs_l[s].is_identity() {
                        out_l = self.stage_eq_l[s].process(out_l, &self.stage_coeffs_l[s]);
                    }
                    if !self.stage_coeffs_r[s].is_identity() {
                        out_r = self.stage_eq_r[s].process(out_r, &self.stage_coeffs_r[s]);
                    }
                }
                // Zero-echo 3D Mid/Side + phase-aligned 64-tap lateral HRIR (stereo upmix for YT/3D videos)
                let mid = (out_l + out_r) * 0.5;
                let side = (out_l - out_r) * 0.5;
                let lp_a = self.lp_a_1ms;
                self.band_back_lp_l[0] = self.band_back_lp_l[0] * lp_a + side * (1.0 - lp_a);
                let lo_side = self.band_back_lp_l[0];
                let hi_side = side - lo_side;
                let width_boost = (1.75 + (self.stage_width - 1.0) * 0.60).clamp(1.55, 3.00);

                let stage_z = self.active_stage_global_elevation();
                let base_z = self.elevation_pct.map_or(0.0, |v| v as f32 / 100.0);
                let auto_z = (stage_z + base_z).clamp(-1.0, 1.0);
                self.ensure_stereo_side_hrir(sr, auto_z);

                let side_drive = hi_side * width_boost;
                let (sl_l, sl_r) = self.stereo_side_hrir_l.process_mono(side_drive);
                let (sr_l, sr_r) = self.stereo_side_hrir_r.process_mono(-side_drive);
                let side_bin_l = (sl_l + sr_l) * 0.55 + side_drive * 0.45;
                let side_bin_r = (sl_r + sr_r) * 0.55 - side_drive * 0.45;
                out_l = (mid + lo_side + side_bin_l) * 0.98;
                out_r = (mid - lo_side + side_bin_r) * 0.98;

                if self.stage_only {
                    self.ensure_elev_coeffs(auto_z, sr);
                    let (el, er) = self.apply_elevation_hrtf(out_l, out_r);
                    return (sanitize_audio_sample(el), sanitize_audio_sample(er));
                }
                (out_l, out_r)
            } else {
                self.auto_active_mask = 0;
                self.prepare_manual_bands(sr);
                let (out_l, out_r) = self.position_front_bands(left, right);
                if self.stage_only {
                    let stage_z = self.active_stage_global_elevation();
                    let base_z = self.elevation_pct.map_or(0.0, |v| v as f32 / 100.0);
                    self.ensure_elev_coeffs((stage_z + base_z).clamp(-1.0, 1.0), sr);
                    let (el, er) = self.apply_elevation_hrtf(out_l, out_r);
                    return (sanitize_audio_sample(el), sanitize_audio_sample(er));
                }
                (out_l, out_r)
            }
        } else {
            self.auto_active_mask = 0;
            (left, right)
        };

        // 1. Stage Mid / Side Decomposition
        let mid = (in_l + in_r) * 0.5;
        let side = (in_l - in_r) * 0.5;

        // 2. Sub-Bass Mono Anchoring (Strict 120 Hz crossover partition):
        // When Bass band is explicitly positioned on the 3D Stage, preserve its stereo pan;
        // otherwise anchor sub-bass 100% in mono center.
        let mid_hi = self.orbit_mid_hp.process(mid, side_hp_coeffs);
        let mid_lo = mid - mid_hi;
        let sub_bass_scale = if self.stage_active {
            self.stage_bass
        } else {
            1.0
        };
        let side_hi = self.side_hp.process(side, side_hp_coeffs);
        let (sub_bass_l, sub_bass_r, hp_side) =
            if has_band_stage && (self.stage_auto || self.stage_bands.bass.is_some()) {
                let bass_side_lo = side - side_hi;
                let sub_m = self.mid_bass.process(mid_lo, mid_bass_coeffs)
                    * profile.sub_bass_gain
                    * sub_bass_scale;
                (
                    sub_m + bass_side_lo * sub_bass_scale,
                    sub_m - bass_side_lo * sub_bass_scale,
                    side_hi,
                )
            } else {
                let sub_m = self.mid_bass.process(mid_lo, mid_bass_coeffs)
                    * profile.sub_bass_gain
                    * sub_bass_scale;
                (sub_m, sub_m, side_hi)
            };

        // 4. YeraySG Primary / Ambience Correlation on mid_hi
        // Leaky short-time power tracking (tau ~ 25 ms) for zero-latency source separation
        let alpha = self.ema_a_25ms;
        let one_m_alpha = 1.0 - alpha;
        self.power_l = self.power_l * alpha + (left * left) * one_m_alpha;
        self.power_r = self.power_r * alpha + (right * right) * one_m_alpha;
        self.power_lr = self.power_lr * alpha + (left * right) * one_m_alpha;

        let denom = self.power_l + self.power_r + 1.0e-7;
        let psi = ((2.0 * self.power_lr.abs()) / denom).clamp(0.0, 1.0);
        let w_pri = psi.sqrt();

        // Vocal presence enhancement with warm, non-harsh focus
        let vocal_scale = if self.stage_active {
            self.stage_vocal
        } else {
            1.0
        };
        let vocal_focus = mid_hi * (0.45 + 0.55 * w_pri) * profile.vocal_focus_gain * vocal_scale;
        let vocal_elevated = self.mid_vocal.process(vocal_focus, mid_vocal_coeffs);
        let vocal_anchor = (vocal_elevated - vocal_focus) * 0.28;

        let (reverb_pct, intensity_pct) = if self.stage_only {
            (0, 0)
        } else {
            (self.reverb_percent, self.intensity_percent)
        };

        // 5. Smooth, clean stereo width expansion without harsh treble boost
        let mut side_expansion = if self.stage_only {
            (profile.side_expansion * 0.90).clamp(0.85, 1.55)
        } else {
            stereo_width(profile.side_expansion, intensity_pct)
        };
        if self.stage_active {
            side_expansion = (side_expansion * self.stage_width).clamp(0.35, STAGE_WIDTH_MAX);
        }

        let raw_bleed = if intensity_pct == 0 {
            profile.cross_bleed
        } else {
            (0.06 + (intensity_pct as f32 / 100.0) * 0.24).clamp(0.04, 0.35)
        };
        let cross_bleed = raw_bleed * 0.60;

        const DIRECT_SCALE: f32 = 1.02;

        let (motion_pan, motion_depth, motion_elev) = self.advance_motion(sr);
        let stage_offset = if self.stage_active && !has_band_stage {
            self.stage_pan * 0.70
        } else {
            0.0
        };
        let active_pan = (motion_pan + stage_offset).clamp(-0.90, 0.90);
        let (pan_l, pan_r) = Self::pan_gains(active_pan);

        let stage_elev = if self.stage_active {
            self.active_stage_global_elevation()
        } else {
            0.0
        };
        let base_elev = self
            .elevation_pct
            .map_or(default_elev, |pct| pct as f32 / 100.0);
        let eff_elev = (base_elev + stage_elev + motion_elev).clamp(-1.0, 1.0);
        let itd_elev_cos = (eff_elev.abs() * core::f32::consts::FRAC_PI_2 * 0.62)
            .cos()
            .clamp(0.42, 1.0);

        // Lateral 64-tap HRIR for stereo imaging/3D stems (zero center latency -> exact mono/sub-bass symmetry)
        self.ensure_stereo_side_hrir(sr, eff_elev);
        let center_sum = mid_hi + vocal_anchor;
        let side_in = hp_side * side_expansion;
        let (sl_l, sl_r) = self.stereo_side_hrir_l.process_mono(side_in);
        let (sr_l, sr_r) = self.stereo_side_hrir_r.process_mono(-side_in);
        // The delayed HRIR difference can cancel the direct stereo side at
        // some frequencies. Keep the coherent path dominant for music.
        let reflected = if self.stage_only { 0.55 } else { 0.30 };
        let side_bin_l = (sl_l + sr_l) * reflected + side_in * (1.0 - reflected);
        let side_bin_r = (sl_r + sr_r) * reflected - side_in * (1.0 - reflected);

        let direct_l = (center_sum + side_bin_l) * pan_l;
        let direct_r = (center_sum + side_bin_r) * pan_r;

        // 6. Clean short-lag ITD (12 samples @ 48k ~ 0.25 ms) scaled by cos(elevation) & warm Head Shadow
        let base_itd = self.base_itd_samples * itd_elev_cos;
        let pan_shift = (stage_offset + motion_pan * 0.5) * (24.0 * sr / 48_000.0) * itd_elev_cos;
        let itd_l_samples = (base_itd + pan_shift.max(0.0)).round() as usize;
        let itd_r_samples = (base_itd + (-pan_shift).max(0.0)).round() as usize;
        let itd_l_samples = itd_l_samples.clamp(2, ITD_CAP - 16);
        let itd_r_samples = itd_r_samples.clamp(2, ITD_CAP - 16);
        self.itd_l[self.itd_idx] = direct_l;
        self.itd_r[self.itd_idx] = direct_r;

        let read_l = self.itd_idx.wrapping_sub(itd_r_samples) & ITD_MASK;
        let read_r = self.itd_idx.wrapping_sub(itd_l_samples) & ITD_MASK;

        let delayed_to_r = self.itd_l[read_l];
        let delayed_to_l = self.itd_r[read_r];
        self.itd_idx = (self.itd_idx + 1) & ITD_MASK;

        let shadowed_r = self.head_shadow_r.process(delayed_to_r, shadow_coeffs);
        let shadowed_l = self.head_shadow_l.process(delayed_to_l, shadow_coeffs);

        // Binaural synthesis: direct sound + cross-ear shadowed delayed sound
        let binaural_l = direct_l * DIRECT_SCALE + shadowed_l * cross_bleed;
        let binaural_r = direct_r * DIRECT_SCALE + shadowed_r * cross_bleed;

        // 6b. True Pinna HRTF Vertical Elevation Stage (Z-axis -1.0 floor .. +1.0 overhead)
        self.ensure_elev_coeffs(eff_elev, sr);
        let (hrtf_l, hrtf_r) = self.apply_elevation_hrtf(binaural_l, binaural_r);

        // 7. Pinna & Distance Depth Attenuation (Externalization + Front/Rear Depth)
        let eff_depth = ((if self.stage_active {
            self.stage_depth
        } else {
            0.0
        }) + motion_depth)
            .clamp(-1.0, 1.0);
        let (elev_scale, air_blend) = if self.stage_active || self.motion_mode != 0 {
            let depth_norm = ((eff_depth + 1.0) * 0.5).clamp(0.0, 1.0);
            (
                1.06 - depth_norm * 0.20,
                (0.14 + depth_norm * 0.52).clamp(0.10, 0.72),
            )
        } else {
            (1.00, 0.24)
        };
        let elevated_l = hrtf_l * elev_scale;
        let elevated_r = hrtf_r * elev_scale;

        // 8. Air Distance Absorption (High-frequency atmospheric roll-off)
        let air_l = self.air_l.process(elevated_l, mid_air_coeffs);
        let air_r = self.air_r.process(elevated_r, mid_air_coeffs);
        let wide_l = elevated_l + (air_l - elevated_l) * air_blend;
        let wide_r = elevated_r + (air_r - elevated_r) * air_blend;

        // 9. Multi-Tap Torso & Hall Depth Staging (scaled dynamically by Room Size & Elevation)
        self.refl_l[self.refl_idx] = wide_l;
        self.refl_r[self.refl_idx] = wide_r;

        let max_refl = REFL_CAP - 16;
        let torso_scale = 0.70 + 0.30 * eff_room;
        let d0 = ((0.0018 * sr * torso_scale).round() as usize).clamp(8, max_refl); // Torso bounce
        let d1 = ((0.0068 * sr * eff_room).round() as usize).clamp(16, max_refl); // Floor/ceiling bounce
        let d2 = ((0.0145 * sr * eff_room).round() as usize).clamp(32, max_refl); // Lateral wall bounce
        let d3 = ((0.0230 * sr * eff_room).round() as usize).clamp(64, max_refl); // Rear hall bounce

        let r0 = self.refl_idx.wrapping_sub(d0) & REFL_MASK;
        let r1 = self.refl_idx.wrapping_sub(d1) & REFL_MASK;
        let r2 = self.refl_idx.wrapping_sub(d2) & REFL_MASK;
        let r3 = self.refl_idx.wrapping_sub(d3) & REFL_MASK;

        let early_scale = profile.early_refl_gain;
        // Downward sound emphasizes chest/torso tap; overhead softens torso & brightens ceiling bounce
        let torso_w = (0.35 - eff_elev * 0.10).clamp(0.18, 0.48);
        let ceil_w = (0.30 + eff_elev * 0.08).clamp(0.18, 0.42);
        let raw_early_l = (self.refl_l[r0] * torso_w
            + self.refl_l[r1] * ceil_w
            + self.refl_r[r2] * 0.22
            + self.refl_l[r3] * 0.13)
            * early_scale;
        let raw_early_r = (self.refl_r[r0] * torso_w
            + self.refl_r[r1] * ceil_w
            + self.refl_l[r2] * 0.22
            + self.refl_r[r3] * 0.13)
            * early_scale;
        self.refl_idx = (self.refl_idx + 1) & REFL_MASK;

        let refl_damped_l = self.refl_damp_l.process(raw_early_l, refl_damp_coeffs);
        let refl_damped_r = self.refl_damp_r.process(raw_early_r, refl_damp_coeffs);

        // Dynamic Reverb control with Room Size scaling:
        // When Mode & Motion is OFF (stage_only), strictly zero Freeverb or early reflections (zero echo!).
        let (out_l, out_r) = if self.stage_only {
            (sub_bass_l + wide_l, sub_bass_r + wide_r)
        } else {
            let (wet_gain, feedback) = if reverb_pct == 0 {
                (profile.wet_gain, profile.reverb_feedback)
            } else {
                let rev_factor = reverb_pct as f32 / 100.0;
                (
                    rev_factor * 0.55,
                    (0.40 + rev_factor * 0.54).clamp(0.20, 0.95),
                )
            };
            let depth_wet_scale = if self.stage_active {
                (1.0 + self.stage_depth * 0.30).clamp(0.65, 1.35)
            } else {
                1.0
            };
            let damp = profile.reverb_damp.max(0.40);
            let sr_room_scale = eff_room * (sr / 48_000.0).clamp(0.5, 4.0);
            let (rev_l, rev_r) = self
                .reverb
                .process_with_params_and_room(wide_l, wide_r, feedback, damp, sr_room_scale);
            let rev_l = stabilize_reverb_wet(rev_l);
            let rev_r = stabilize_reverb_wet(rev_r);
            let (ext_l, ext_r) = self.room_ext.process(
                wide_l,
                wide_r,
                eff_room,
                early_scale * 0.32 * depth_wet_scale,
                sr,
            );
            let norm = 1.0 / (1.0 + wet_gain * 0.32 + early_scale * 0.22);
            (
                (sub_bass_l
                    + wide_l
                    + refl_damped_l * 0.90 * depth_wet_scale
                    + ext_l
                    + rev_l * wet_gain * 0.90 * depth_wet_scale)
                    * norm,
                (sub_bass_r
                    + wide_r
                    + refl_damped_r * 0.90 * depth_wet_scale
                    + ext_r
                    + rev_r * wet_gain * 0.90 * depth_wet_scale)
                    * norm,
            )
        };

        (sanitize_audio_sample(out_l), sanitize_audio_sample(out_r))
    }
}

/// Legacy full-scale clamp retained for ABI/source compatibility.
/// The live boost and spatial signal paths do not call this helper.
#[inline]
pub fn soft_knee_limiter_8d(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    sample.clamp(-WINDOWS_LIMITER_CEILING, WINDOWS_LIMITER_CEILING)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlockReport {
    pub peak: f32,
    pub clipped_samples: usize,
}

pub struct RawGainEngine {
    boost_percent: u16,
}

impl RawGainEngine {
    pub const fn new() -> Self {
        Self {
            boost_percent: UNITY_PERCENT,
        }
    }

    pub fn boost_percent(&self) -> u16 {
        self.boost_percent
    }

    pub fn set_boost_percent(&mut self, percent: u16) {
        self.boost_percent = percent.min(MAX_BOOST_PERCENT);
    }

    pub fn process_interleaved(&self, samples: &mut [f32]) -> BlockReport {
        let gain = f32::from(self.boost_percent) / f32::from(UNITY_PERCENT);
        let mut report = BlockReport::default();
        for sample in samples {
            let input = if sample.is_finite() { *sample } else { 0.0 };
            let scaled = input * gain;
            let clean = sanitize_audio_sample(scaled);
            *sample = clean;
            report.peak = report.peak.max(clean.abs());
            report.clipped_samples += usize::from(clean.abs() > 1.0);
        }
        report
    }
}

impl Default for RawGainEngine {
    fn default() -> Self {
        Self::new()
    }
}

pub const BOOST_OUTPUT_MODE_RAW: u32 = 0;
pub const BOOST_OUTPUT_MODE_CLEAN_LIMITER: u32 = 1;
pub const BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE: u32 = 2;

#[derive(Clone, Copy, Debug, Default)]
struct BoostLimiterState {
    mode: u32,
}

impl BoostLimiterState {
    fn reset(&mut self) {}
}

pub struct VolumeBossDsp {
    boost_percent: AtomicU32,
    boost_output_mode: AtomicU32,
    current_gain_bits: AtomicU32,
    applied_gain_bits: AtomicU32,
    boost_limiter: core::cell::UnsafeCell<BoostLimiterState>,
    packed_eq: AtomicU32,
    eq_channels: core::cell::UnsafeCell<[[BiquadState; EQ_BAND_COUNT]; MAX_DSP_CHANNELS]>,
    cached_eq: AtomicU32,
    cached_coeffs: core::cell::UnsafeCell<[BiquadCoeffs; EQ_BAND_COUNT]>,
    spatial_engine: core::cell::UnsafeCell<Spatial3dEngine>,
    hrir_7_1: core::cell::UnsafeCell<Multichannel71BinauralEngine>,
    hrtf_profile: AtomicU32,
    mid_bass_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    mid_vocal_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    mid_air_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    side_hp_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    shadow_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    refl_damp_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    band_bass_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    band_vocal_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    band_inst_coeffs: core::cell::UnsafeCell<BiquadCoeffs>,
    sample_rate: AtomicU32,
    packed_3d_params: AtomicU32,
    packed_stage_params: AtomicU32,
    packed_stage_bands: AtomicU32,
    packed_3d_ext: AtomicU32,
    custom_profile_lo: AtomicU32,
    custom_profile_hi: AtomicU32,
    packed_stage_band_elevs: AtomicU32,
}

impl VolumeBossDsp {
    /// Last trajectory sample actually used by the renderer. Read on the audio thread.
    pub fn rendered_motion(&mut self) -> Option<(u8, [f32; 3])> {
        let spatial = self.spatial_engine.get_mut();
        (spatial.motion_mode != 0 && spatial.wet_mix > 0.)
            .then_some((spatial.motion_mode, spatial.last_motion))
    }

    /// Only the processing thread may inspect the in-progress manual 3D fade.
    pub fn spatial_fade_active(&mut self) -> bool {
        self.spatial_engine.get_mut().wet_mix > 0.0
    }

    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Acquire))
    }

    pub fn set_sample_rate(&self, rate: f32) {
        if (8000.0..=384000.0).contains(&rate) {
            self.sample_rate.store(rate.to_bits(), Ordering::Release);
            self.cached_eq.store(u32::MAX, Ordering::Release);
            unsafe {
                *self.mid_bass_coeffs.get() = BiquadCoeffs::low_shelf(75.0, rate, 0.5);
                *self.mid_vocal_coeffs.get() = BiquadCoeffs::peaking(2200.0, rate, 1.6, 2.0);
                *self.mid_air_coeffs.get() = BiquadCoeffs::high_shelf(8000.0, rate, 1.5);
                *self.side_hp_coeffs.get() = BiquadCoeffs::high_pass(120.0, rate, 0.707);
                *self.shadow_coeffs.get() = BiquadCoeffs::low_pass(2400.0, rate, 0.707);
                *self.refl_damp_coeffs.get() = BiquadCoeffs::low_pass(3000.0, rate, 0.707);
                *self.band_bass_coeffs.get() = BiquadCoeffs::low_pass(180.0, rate, 0.707);
                *self.band_vocal_coeffs.get() = BiquadCoeffs::low_pass(2500.0, rate, 0.707);
                *self.band_inst_coeffs.get() = BiquadCoeffs::low_pass(6500.0, rate, 0.707);
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VolumeBossDspReport {
    pub peak: f32,
    pub clipped_samples: u32,
    pub status: i32,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceGender {
    Unknown = 0,
    Male = 1,
    Female = 2,
}

pub fn detect_voice_pitch_gender(samples: &[f32], sample_rate: f32) -> (VoiceGender, f32) {
    if samples.len() < 128 || sample_rate < 1000.0 {
        return (VoiceGender::Unknown, 0.0);
    }

    // 1. 4th-Order Butterworth High-Pass Filter at 75 Hz (cascaded 2x biquad stages)
    // Completely strips 50 Hz & 60 Hz mains hum, subwoofer rumble, and acoustic pops without
    // touching human fundamental vocal frequencies (male 85-155 Hz, female 165-255 Hz).
    let fc = 75.0_f32;
    let omega = 2.0_f32 * core::f32::consts::PI * fc / sample_rate;
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0_f32 * core::f32::consts::FRAC_1_SQRT_2);
    let b0 = (1.0 + cos_w) * 0.5;
    let b1 = -(1.0 + cos_w);
    let b2 = (1.0 + cos_w) * 0.5;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha;

    let b0_norm = b0 / a0;
    let b1_norm = b1 / a0;
    let b2_norm = b2 / a0;
    let a1_norm = a1 / a0;
    let a2_norm = a2 / a0;

    let mut filtered = alloc::vec::Vec::with_capacity(samples.len());
    let mut x1 = 0.0_f32;
    let mut x2 = 0.0_f32;
    let mut y1 = 0.0_f32;
    let mut y2 = 0.0_f32;

    for &x0 in samples {
        let y0 = b0_norm * x0 + b1_norm * x1 + b2_norm * x2 - a1_norm * y1 - a2_norm * y2;
        filtered.push(y0);
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
    }

    // Second stage of 4th-order filter
    x1 = 0.0;
    x2 = 0.0;
    y1 = 0.0;
    y2 = 0.0;
    for sample in filtered.iter_mut() {
        let x0 = *sample;
        let y0 = b0_norm * x0 + b1_norm * x1 + b2_norm * x2 - a1_norm * y1 - a2_norm * y2;
        *sample = y0;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
    }

    let min_lag = ((sample_rate / 480.0).round() as usize).max(2);
    let max_lag = ((sample_rate / 75.0).round() as usize).min(samples.len().saturating_sub(1));

    if min_lag >= max_lag {
        return (VoiceGender::Unknown, 0.0);
    }

    // 2. High-Frequency Spectral Energy Ratio (Formant Centroid disambiguation)
    let mut low_energy = 0.0_f32;
    let mut high_energy = 0.0_f32;
    for i in 1..filtered.len() {
        let diff = filtered[i] - filtered[i - 1];
        high_energy += diff * diff;
        low_energy += filtered[i] * filtered[i];
    }
    let formant_ratio = if low_energy > 1e-6 {
        high_energy / low_energy
    } else {
        0.0
    };

    // 3. YIN Pitch Estimation (CMNDF - Cumulative Mean Normalized Difference Function)
    // Eliminates octave drops by searching for the first local minimum below threshold from high to low pitch.
    let frame_len = 512.min(filtered.len().saturating_sub(max_lag));
    if frame_len < 64 {
        // A short/non-voiced buffer cannot provide a reliable fundamental. Do not
        // manufacture a male/female result from spectral energy: the caller uses
        // Unknown to keep the last confirmed speaker voice.
        return (VoiceGender::Unknown, 0.0);
    }

    let hop = (frame_len / 2).max(64);
    let mut f0s: alloc::vec::Vec<(f32, f32)> = alloc::vec::Vec::new();
    let threshold = 0.28_f32;

    let mut start = 0;
    while start + frame_len + max_lag <= filtered.len() {
        let frame_start = start;
        start += hop;

        // Energy gate: check if frame has voiced energy
        let mut energy = 0.0_f32;
        for &s in &filtered[frame_start..frame_start + frame_len] {
            energy += s * s;
        }
        let rms = (energy / frame_len as f32).sqrt();
        if rms < 0.003 {
            continue;
        }

        // Difference function: d(tau) = sum_j (x[j] - x[j+tau])^2
        let mut df = alloc::vec![0.0_f32; max_lag + 1];
        for tau in 1..=max_lag {
            let mut diff_sum = 0.0_f32;
            for j in 0..frame_len {
                let diff = filtered[frame_start + j] - filtered[frame_start + j + tau];
                diff_sum += diff * diff;
            }
            df[tau] = diff_sum;
        }

        // CMNDF: d'(tau) = d(tau) / ((1/tau) * sum_{j=1}^tau d(j))
        let mut cmndf = alloc::vec![1.0_f32; max_lag + 1];
        let mut running_sum = 0.0_f32;
        for tau in 1..=max_lag {
            running_sum += df[tau];
            if running_sum > 1e-6 {
                cmndf[tau] = df[tau] / (running_sum / tau as f32);
            }
        }

        // Search for first local minimum below threshold
        let mut pitch_lag = 0;
        for tau in min_lag..max_lag {
            if cmndf[tau] < threshold {
                let mut min_t = tau;
                while min_t + 1 < max_lag && cmndf[min_t + 1] < cmndf[min_t] {
                    min_t += 1;
                }
                pitch_lag = min_t;
                break;
            }
        }

        // Prevent octave-up errors (e.g. locking onto 2*F0 or 3*F0 when a male voice's
        // fundamental was attenuated below harmonics): promote 2x/3x subharmonic lags only
        // when the subharmonic dip is substantially deeper than the first minimum.
        if pitch_lag > 0 {
            for mult in [2_usize, 3] {
                let target = pitch_lag * mult;
                if target + 2 >= max_lag {
                    break;
                }
                let lo = target.saturating_sub(3).max(min_lag);
                let hi = (target + 3).min(max_lag - 1);
                let mut sub_lag = lo;
                for cand in (lo + 1)..=hi {
                    if cmndf[cand] < cmndf[sub_lag] {
                        sub_lag = cand;
                    }
                }
                if cmndf[sub_lag] < threshold
                    && cmndf[sub_lag] + 0.04 < cmndf[pitch_lag]
                    && cmndf[sub_lag] <= cmndf[pitch_lag] * 0.72
                {
                    pitch_lag = sub_lag;
                }
            }
        }

        // If no dip was below threshold, select the global minimum in range
        if pitch_lag == 0 {
            let mut best_val = f32::MAX;
            let mut best_idx = min_lag;
            for (offset, &val) in cmndf[min_lag..max_lag].iter().enumerate() {
                if val < best_val {
                    best_val = val;
                    best_idx = min_lag + offset;
                }
            }
            if best_val < 0.65 {
                pitch_lag = best_idx;
            }
        }

        if pitch_lag > 0 {
            // Parabolic interpolation for sub-sample accuracy
            let refined_lag = if pitch_lag > min_lag && pitch_lag < max_lag {
                let alpha_p = cmndf[pitch_lag - 1];
                let beta_p = cmndf[pitch_lag];
                let gamma_p = cmndf[pitch_lag + 1];
                let denom = 2.0 * (alpha_p - 2.0 * beta_p + gamma_p);
                if denom.abs() > 1e-6 {
                    pitch_lag as f32 + (alpha_p - gamma_p) / denom
                } else {
                    pitch_lag as f32
                }
            } else {
                pitch_lag as f32
            };

            let f0 = sample_rate / refined_lag;
            if (75.0..=480.0).contains(&f0) {
                f0s.push((f0, rms));
            }
        }
    }

    if f0s.is_empty() {
        // Formant energy alone is not enough to identify a speaker's gender.
        // Returning Unknown prevents silence/noise from selecting the wrong TTS
        // profile (and lets Auto mode retain the last confirmed profile).
        return (VoiceGender::Unknown, 0.0);
    }

    // Energy-weighted median locks onto the dominant active speaker when quieter
    // background voices or murmur overlap in the same capture window.
    f0s.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
    let total_weight: f32 = f0s.iter().map(|&(_, w)| w).sum();
    let half_weight = total_weight * 0.5;
    let mut accum_weight = 0.0_f32;
    let mut median_f0 = f0s[f0s.len() / 2].0;
    for &(f0, w) in &f0s {
        accum_weight += w;
        if accum_weight >= half_weight {
            median_f0 = f0;
            break;
        }
    }

    let gender = if median_f0 >= 178.0 {
        VoiceGender::Female
    } else if median_f0 < 145.0 {
        VoiceGender::Male
    } else {
        // Borderline pitch (145..178 Hz): Disambiguate using vocal formant ratio
        if formant_ratio > 0.35 {
            VoiceGender::Female
        } else {
            VoiceGender::Male
        }
    };

    (gender, median_f0)
}

/// Detects vocal pitch fundamental frequency and inferred gender from an audio buffer.
///
/// # Safety
///
/// `samples` must point to `count` contiguous, readable `f32` samples if non-null.
/// `out_f0` must be null or point to a writable `f32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_detect_gender(
    samples: *const f32,
    count: usize,
    sample_rate: f32,
    out_f0: *mut f32,
) -> u32 {
    if samples.is_null() || count == 0 {
        return VoiceGender::Unknown as u32;
    }
    let slice = unsafe { core::slice::from_raw_parts(samples, count) };
    let (gender, f0) = detect_voice_pitch_gender(slice, sample_rate);
    if !out_f0.is_null() {
        unsafe { *out_f0 = f0 };
    }
    gender as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn volume_boss_dsp_abi_version() -> u32 {
    DSP_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn volume_boss_dsp_create() -> *mut VolumeBossDsp {
    Box::into_raw(Box::new(VolumeBossDsp {
        boost_percent: AtomicU32::new(u32::from(UNITY_PERCENT)),
        boost_output_mode: AtomicU32::new(BOOST_OUTPUT_MODE_RAW),
        current_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
        applied_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
        boost_limiter: core::cell::UnsafeCell::new(BoostLimiterState::default()),
        packed_eq: AtomicU32::new(0),
        eq_channels: core::cell::UnsafeCell::new(
            [[BiquadState::default(); EQ_BAND_COUNT]; MAX_DSP_CHANNELS],
        ),
        cached_eq: AtomicU32::new(u32::MAX),
        cached_coeffs: core::cell::UnsafeCell::new([BiquadCoeffs::IDENTITY; EQ_BAND_COUNT]),
        spatial_engine: core::cell::UnsafeCell::new(Spatial3dEngine::default()),
        hrir_7_1: core::cell::UnsafeCell::new(Multichannel71BinauralEngine::default()),
        hrtf_profile: AtomicU32::new(0),
        mid_bass_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::low_shelf(75.0, 48000.0, 0.5)),
        mid_vocal_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::peaking(
            2200.0, 48000.0, 1.6, 2.0,
        )),
        mid_air_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::high_shelf(8000.0, 48000.0, 1.5)),
        side_hp_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::high_pass(120.0, 48000.0, 0.707)),
        shadow_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::low_pass(3500.0, 48000.0, 0.707)),
        refl_damp_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::low_pass(
            4500.0, 48000.0, 0.707,
        )),
        band_bass_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::low_pass(
            180.0, 48000.0, 0.707,
        )),
        band_vocal_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::low_pass(
            2500.0, 48000.0, 0.707,
        )),
        band_inst_coeffs: core::cell::UnsafeCell::new(BiquadCoeffs::low_pass(
            6500.0, 48000.0, 0.707,
        )),
        sample_rate: AtomicU32::new(f32::to_bits(48000.0)),
        packed_3d_params: AtomicU32::new(pack_sound_3d_params(0, 0, 0)),
        packed_stage_params: AtomicU32::new(0),
        packed_stage_bands: AtomicU32::new(0),
        packed_3d_ext: AtomicU32::new(0),
        custom_profile_lo: AtomicU32::new(0),
        custom_profile_hi: AtomicU32::new(0),
        packed_stage_band_elevs: AtomicU32::new(0),
    }))
}

/// Sets the real-time audio sampling rate for filter coefficient scaling.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_sample_rate(
    engine: *const VolumeBossDsp,
    sample_rate: f32,
) {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return;
    };
    engine.set_sample_rate(sample_rate);
}

/// Resets internal smoothing state to the currently configured boost.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_reset(engine: *mut VolumeBossDsp) {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return;
    };
    let boost_percent = engine.boost_percent.load(Ordering::Acquire);
    let target_gain = boost_percent as f32 / f32::from(UNITY_PERCENT);
    engine
        .current_gain_bits
        .store(target_gain.to_bits(), Ordering::Release);
    engine
        .applied_gain_bits
        .store(target_gain.to_bits(), Ordering::Release);
    unsafe { (*engine.boost_limiter.get()).reset() };

    let states = unsafe { &mut *engine.eq_channels.get() };
    for ch in states.iter_mut() {
        for band in ch.iter_mut() {
            band.reset();
        }
    }

    let spatial = unsafe { &mut *engine.spatial_engine.get() };
    spatial.reset();
    let hrir_7_1 = unsafe { &mut *engine.hrir_7_1.get() };
    hrir_7_1.reset();
}

/// Releases an engine created by [`volume_boss_dsp_create`].
///
/// # Safety
///
/// `engine` must be null or a live pointer returned by
/// [`volume_boss_dsp_create`]. No other thread may use it during or after this
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_destroy(engine: *mut VolumeBossDsp) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// Returns the currently requested raw boost percentage.
///
/// # Safety
///
/// `engine` must be null or point to a live engine. The returned value is zero
/// for a null pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_boost(engine: *const VolumeBossDsp) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.boost_percent.load(Ordering::Acquire)
}

/// Changes raw boost without locking the real-time processing thread.
///
/// # Safety
///
/// `engine` must be null or point to a live engine. The returned value is zero
/// for a null pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_boost(
    engine: *const VolumeBossDsp,
    percent: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    let percent = percent.min(u32::from(MAX_BOOST_PERCENT));
    engine.boost_percent.store(percent, Ordering::Release);
    percent
}

/// Sets the boost output shaping mode:
/// - `0` ([`BOOST_OUTPUT_MODE_RAW`]): uncapped sample-exact linear gain
/// - `1` ([`BOOST_OUTPUT_MODE_CLEAN_LIMITER`]): smooth peak limiter below [`BOOST_LIMITER_CEILING`] (`Calibrate` ON)
/// - `2` ([`BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE`]): dense RMS overdrive saturation below `0.998` (`Calibrate` OFF)
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_boost_mode(engine: *const VolumeBossDsp, mode: u32) {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return;
    };
    engine.boost_output_mode.store(
        mode.min(BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE),
        Ordering::Release,
    );
}

/// Enables or disables the smooth peak limiter above unity gain (`0` = raw, `1` = clean limiter).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_boost_limiter(
    engine: *const VolumeBossDsp,
    enabled: bool,
) {
    let mode = if enabled {
        BOOST_OUTPUT_MODE_CLEAN_LIMITER
    } else {
        BOOST_OUTPUT_MODE_RAW
    };
    unsafe { volume_boss_dsp_set_boost_mode(engine, mode) };
}

/// Returns the currently requested equalizer configuration.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_eq(engine: *const VolumeBossDsp) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.packed_eq.load(Ordering::Acquire)
}

/// Updates the packed equalizer configuration.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_eq(
    engine: *const VolumeBossDsp,
    packed_eq: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.packed_eq.store(packed_eq, Ordering::Release);
    packed_eq
}

/// Returns the currently requested 3D spatial parameters (mode, reverb, intensity).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_3d_params(engine: *const VolumeBossDsp) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.packed_3d_params.load(Ordering::Acquire)
}

/// Updates the 3D spatial parameters (mode, reverb, intensity).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_3d_params(
    engine: *const VolumeBossDsp,
    packed_3d: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.packed_3d_params.store(packed_3d, Ordering::Release);
    packed_3d
}

/// Updates the interactive 3D Stage positioning parameters.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_stage_params(
    engine: *const VolumeBossDsp,
    packed_stage: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine
        .packed_stage_params
        .store(packed_stage, Ordering::Release);
    packed_stage
}

/// Updates the per-band 3D Stage positioning coordinates.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_stage_bands(
    engine: *const VolumeBossDsp,
    packed_bands: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine
        .packed_stage_bands
        .store(packed_bands, Ordering::Release);
    packed_bands
}

/// Returns the currently requested extended 3D parameters (Room Size, Elevation Z, Custom defaults).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_3d_ext(engine: *const VolumeBossDsp) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.packed_3d_ext.load(Ordering::Acquire)
}

/// Updates extended 3D parameters (Room Size, Elevation Z, Custom defaults).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_3d_ext(
    engine: *const VolumeBossDsp,
    packed_ext: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.packed_3d_ext.store(packed_ext, Ordering::Release);
    packed_ext
}

/// Updates the 8-parameter custom 3D spatial profile `(lo, hi)`.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_custom_3d_profile(
    engine: *const VolumeBossDsp,
    lo: u32,
    hi: u32,
) {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return;
    };
    engine.custom_profile_lo.store(lo, Ordering::Release);
    engine.custom_profile_hi.store(hi, Ordering::Release);
}

/// Updates per-band 3D Stage Z elevation coordinates.
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_stage_band_elevs(
    engine: *const VolumeBossDsp,
    packed_elevs: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine
        .packed_stage_band_elevs
        .store(packed_elevs, Ordering::Release);
    packed_elevs
}

/// Returns the active HRTF anatomical profile index (`0..HRTF_PROFILE_COUNT`).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_hrtf_profile(engine: *const VolumeBossDsp) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    engine.hrtf_profile.load(Ordering::Acquire)
}

/// Sets the active HRTF anatomical/headphone profile (`0..HRTF_PROFILE_COUNT`).
///
/// # Safety
///
/// `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_set_hrtf_profile(
    engine: *const VolumeBossDsp,
    profile_id: u32,
) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    let clamped = profile_id.min((HRTF_PROFILE_COUNT - 1) as u32);
    engine.hrtf_profile.store(clamped, Ordering::Release);
    clamped
}

#[inline]
fn sync_eq_and_spatial(engine: &VolumeBossDsp) -> (f32, bool, bool, [BiquadCoeffs; EQ_BAND_COUNT]) {
    let boost_percent = engine.boost_percent.load(Ordering::Acquire);
    let target_gain = boost_percent as f32 / f32::from(UNITY_PERCENT);
    let packed_eq = engine.packed_eq.load(Ordering::Acquire);
    let cached_eq = engine.cached_eq.load(Ordering::Acquire);
    if packed_eq != cached_eq {
        let (enabled, _sound_3d, bands) = unpack_eq_state_3d(packed_eq);
        let sr = engine.sample_rate();
        let coeffs = if enabled {
            [
                BiquadCoeffs::low_shelf(EQ_FREQUENCIES[0].min(sr * 0.45), sr, bands[0]),
                BiquadCoeffs::peaking(EQ_FREQUENCIES[1].min(sr * 0.45), sr, 1.2, bands[1]),
                BiquadCoeffs::peaking(EQ_FREQUENCIES[2].min(sr * 0.45), sr, 1.2, bands[2]),
                BiquadCoeffs::peaking(EQ_FREQUENCIES[3].min(sr * 0.45), sr, 1.2, bands[3]),
                BiquadCoeffs::peaking(EQ_FREQUENCIES[4].min(sr * 0.45), sr, 1.2, bands[4]),
                BiquadCoeffs::high_shelf(EQ_FREQUENCIES[5].min(sr * 0.45), sr, bands[5]),
            ]
        } else {
            [BiquadCoeffs::IDENTITY; EQ_BAND_COUNT]
        };
        unsafe { *engine.cached_coeffs.get() = coeffs };
        engine.cached_eq.store(packed_eq, Ordering::Release);
    }
    let coeffs = unsafe { *engine.cached_coeffs.get() };
    let eq_active = (packed_eq & EQ_FLAG_ENABLED) != 0 && coeffs.iter().any(|c| !c.is_identity());
    let sound_3d_active = (packed_eq & SOUND_3D_FLAG_ENABLED) != 0;

    let spatial = unsafe { &mut *engine.spatial_engine.get() };
    let (mode, reverb, intensity, motion_mode) =
        unpack_sound_3d_params_ex(engine.packed_3d_params.load(Ordering::Acquire));
    spatial.set_params_ex(mode, reverb, intensity, motion_mode);
    spatial.set_3d_ext(engine.packed_3d_ext.load(Ordering::Acquire));
    spatial.set_custom_profile(
        engine.custom_profile_lo.load(Ordering::Acquire),
        engine.custom_profile_hi.load(Ordering::Acquire),
    );
    spatial.set_stage_params(engine.packed_stage_params.load(Ordering::Acquire));
    spatial.set_stage_bands(engine.packed_stage_bands.load(Ordering::Acquire));
    // Always replace the manual Z state. Skipping a zero packet while entering
    // Auto mode left the previous manual elevation alive.
    spatial.set_stage_band_elevs(engine.packed_stage_band_elevs.load(Ordering::Acquire));
    spatial.hrtf_profile = HrtfProfile::from_u8(engine.hrtf_profile.load(Ordering::Acquire) as u8);

    (target_gain, eq_active, sound_3d_active, coeffs)
}

/// Applies raw gain to an interleaved `f32` audio block in place.
///
/// # Safety
///
/// When `sample_count` is non-zero, `samples` must point to that many writable,
/// initialized `f32` values. `engine` must be null or point to a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_process_f32(
    engine: *mut VolumeBossDsp,
    samples: *mut f32,
    sample_count: usize,
    channel_count: u32,
) -> VolumeBossDspReport {
    // Use shared access so concurrent set_boost/boost calls never alias &mut VolumeBossDsp.
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return VolumeBossDspReport {
            status: DSP_STATUS_INVALID_ARGUMENT,
            ..VolumeBossDspReport::default()
        };
    };

    if channel_count == 0
        || !sample_count.is_multiple_of(channel_count as usize)
        || sample_count > isize::MAX as usize / core::mem::size_of::<f32>()
        || (sample_count != 0 && (samples.is_null() || !samples.is_aligned()))
    {
        return VolumeBossDspReport {
            status: DSP_STATUS_INVALID_ARGUMENT,
            ..VolumeBossDspReport::default()
        };
    }

    let (target_gain, eq_active, sound_3d_active, coeffs) = sync_eq_and_spatial(engine);
    let states = unsafe { &mut *engine.eq_channels.get() };

    let report = if sample_count == 0 {
        BlockReport::default()
    } else {
        let samples = unsafe { core::slice::from_raw_parts_mut(samples, sample_count) };
        let spatial = unsafe { &mut *engine.spatial_engine.get() };
        let mid_bass_c = unsafe { &*engine.mid_bass_coeffs.get() };
        let mid_vocal_c = unsafe { &*engine.mid_vocal_coeffs.get() };
        let mid_air_c = unsafe { &*engine.mid_air_coeffs.get() };
        let side_hp_c = unsafe { &*engine.side_hp_coeffs.get() };
        let shadow_c = unsafe { &*engine.shadow_coeffs.get() };
        let refl_damp_c = unsafe { &*engine.refl_damp_coeffs.get() };
        let band_bass_c = unsafe { &*engine.band_bass_coeffs.get() };
        let band_vocal_c = unsafe { &*engine.band_vocal_coeffs.get() };
        let band_inst_c = unsafe { &*engine.band_inst_coeffs.get() };
        let sr = engine.sample_rate();
        let boost_limiter = unsafe { &mut *engine.boost_limiter.get() };
        boost_limiter.mode = engine.boost_output_mode.load(Ordering::Acquire);
        let report_val = process_smoothed_block(
            samples,
            &engine.current_gain_bits,
            &engine.applied_gain_bits,
            boost_limiter,
            target_gain,
            channel_count as usize,
            eq_active,
            sound_3d_active,
            &coeffs,
            states,
            spatial,
            mid_bass_c,
            mid_vocal_c,
            mid_air_c,
            side_hp_c,
            shadow_c,
            refl_damp_c,
            band_bass_c,
            band_vocal_c,
            band_inst_c,
            sr,
        );
        if sound_3d_active && spatial.stage_auto {
            LIVE_STAGE_AUTO_BANDS.store(
                pack_stage_3d_bands(spatial.live_auto_bands()),
                Ordering::Relaxed,
            );
            LIVE_STAGE_AUTO_ELEV.store(
                pack_stage_3d_band_elevs(spatial.live_auto_elevs()),
                Ordering::Relaxed,
            );
        }
        report_val
    };

    VolumeBossDspReport {
        peak: report.peak,
        clipped_samples: report.clipped_samples.min(u32::MAX as usize) as u32,
        status: DSP_STATUS_OK,
    }
}

/// Processes discrete interleaved 8-channel `7.1 Surround` audio (`FL, FR, FC, LFE, BL, BR, SL, SR`)
/// through EQ + discrete 8-channel pinna/head HRIR binaural rendering (or ITU downmix when 3D is off)
/// + controlled gain boost, writing stereo interleaved `f32` samples to `out_stereo`.
///
/// # Safety
///
/// `engine` must be null or point to a live engine. When `in_sample_count > 0`, `in_samples` must
/// point to `in_sample_count` readable `f32`s (`in_sample_count % 8 == 0`) and `out_stereo` must
/// point to at least `(in_sample_count / 8) * 2` writable `f32`s (`out_stereo_capacity`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn volume_boss_dsp_process_7_1_to_stereo_f32(
    engine: *mut VolumeBossDsp,
    in_samples: *const f32,
    in_sample_count: usize,
    out_stereo: *mut f32,
    out_stereo_capacity: usize,
) -> VolumeBossDspReport {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return VolumeBossDspReport {
            status: DSP_STATUS_INVALID_ARGUMENT,
            ..VolumeBossDspReport::default()
        };
    };

    let frames = in_sample_count / NUM_7_1_CHANNELS;
    let needed_out = frames.saturating_mul(2);
    if !in_sample_count.is_multiple_of(NUM_7_1_CHANNELS)
        || out_stereo_capacity < needed_out
        || (in_sample_count != 0
            && (in_samples.is_null()
                || out_stereo.is_null()
                || !in_samples.is_aligned()
                || !out_stereo.is_aligned()))
    {
        return VolumeBossDspReport {
            status: DSP_STATUS_INVALID_ARGUMENT,
            ..VolumeBossDspReport::default()
        };
    }

    let (target_gain, eq_active, sound_3d_active, coeffs) = sync_eq_and_spatial(engine);
    if frames == 0 {
        return VolumeBossDspReport {
            status: DSP_STATUS_OK,
            ..VolumeBossDspReport::default()
        };
    }

    let in_slice = unsafe { core::slice::from_raw_parts(in_samples, in_sample_count) };
    let out_slice = unsafe { core::slice::from_raw_parts_mut(out_stereo, needed_out) };
    let states = unsafe { &mut *engine.eq_channels.get() };
    let spatial = unsafe { &mut *engine.spatial_engine.get() };
    let hrir_7_1 = unsafe { &mut *engine.hrir_7_1.get() };
    let band_bass_c = unsafe { &*engine.band_bass_coeffs.get() };
    let band_vocal_c = unsafe { &*engine.band_vocal_coeffs.get() };
    let band_inst_c = unsafe { &*engine.band_inst_coeffs.get() };
    let sr = engine.sample_rate();
    let boost_limiter = unsafe { &mut *engine.boost_limiter.get() };
    boost_limiter.mode = engine.boost_output_mode.load(Ordering::Acquire);

    let report = process_7_1_to_stereo_block(
        in_slice,
        out_slice,
        &engine.current_gain_bits,
        &engine.applied_gain_bits,
        boost_limiter,
        target_gain,
        eq_active,
        sound_3d_active,
        &coeffs,
        states,
        spatial,
        hrir_7_1,
        band_bass_c,
        band_vocal_c,
        band_inst_c,
        sr,
    );
    if sound_3d_active && spatial.stage_auto {
        LIVE_STAGE_AUTO_BANDS.store(
            pack_stage_3d_bands(spatial.live_auto_bands()),
            Ordering::Relaxed,
        );
        LIVE_STAGE_AUTO_ELEV.store(
            pack_stage_3d_band_elevs(spatial.live_auto_elevs()),
            Ordering::Relaxed,
        );
    }

    VolumeBossDspReport {
        peak: report.peak,
        clipped_samples: report.clipped_samples.min(u32::MAX as usize) as u32,
        status: DSP_STATUS_OK,
    }
}

/// Smooth C²-continuous soft-knee limiter used whenever boost exceeds unity.
/// Keeps signals up to `KNEE` (0.82, ~ -1.7 dBFS) 100% linear while rounding
/// peaks cleanly toward `BOOST_LIMITER_CEILING` without square-wave screech or crackles.
#[inline]
fn soft_limit_boost_sample(sample: f32) -> f32 {
    const KNEE: f32 = 0.82;
    const HEADROOM: f32 = BOOST_LIMITER_CEILING - KNEE;
    if !sample.is_finite() {
        return 0.0;
    }
    let abs = sample.abs();
    if abs <= KNEE {
        sample
    } else {
        let overshoot = abs - KNEE;
        let limited = KNEE + HEADROOM * (overshoot / HEADROOM).tanh();
        sample.signum() * limited.min(BOOST_LIMITER_CEILING)
    }
}

/// Boost stage output limiter.
#[inline]
pub fn soft_clip_to_ceiling(sample: f32) -> f32 {
    soft_clip_to_ceiling_with_gain(sample, 1.0)
}

/// Loudness overdrive shaper used when `Calibrate` is OFF: keeps signals below
/// `0.35` linear while saturating driven midrange/peaks cleanly below `0.998`
/// so Windows shared-mode `CAudioLimiter` never ducks overall volume.
#[inline]
pub fn loudness_overdrive_sample(sample: f32) -> f32 {
    const KNEE: f32 = 0.35;
    const CEILING: f32 = 0.998;
    const HEADROOM: f32 = CEILING - KNEE;
    if !sample.is_finite() {
        return 0.0;
    }
    let abs = sample.abs();
    if abs <= KNEE {
        sample
    } else {
        let overshoot = abs - KNEE;
        let shaped = KNEE + HEADROOM * (overshoot / HEADROOM).tanh();
        sample.signum() * shaped.min(CEILING)
    }
}

/// Smoothly limits the signal below `WINDOWS_LIMITER_CEILING` without hard square-wave clipping.
#[inline]
pub fn soft_clip_to_ceiling_with_gain(sample: f32, _target_gain: f32) -> f32 {
    soft_limit_boost_sample(sample)
}

fn sanitize_audio_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < 1.0e-15 {
        0.0
    } else {
        sample
    }
}

/// Keep a runaway wet comb sum from becoming a full-scale transient.
/// The dry/spatial path stays linear; only the feedback-generated wet branch
/// gets a soft knee so dense material cannot turn reverb into an explosion.
#[inline]
fn stabilize_reverb_wet(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    let magnitude = sample.abs();
    if magnitude <= REVERB_WET_KNEE {
        sample
    } else {
        let excess = magnitude - REVERB_WET_KNEE;
        sample.signum() * (REVERB_WET_KNEE + excess / (1.0 + excess * 4.0))
    }
}

/// Smooth soft-knee saturation below `WINDOWS_LIMITER_CEILING`.
#[inline]
pub fn soft_knee_saturate(sample: f32) -> f32 {
    soft_limit_boost_sample(sample)
}

/// Smooth analog-style warm limiter below `WINDOWS_LIMITER_CEILING`.
#[inline]
pub fn studio_analog_warm_limit(sample: f32) -> f32 {
    soft_limit_boost_sample(sample)
}

#[inline]
fn apply_eq_frame(
    frame: &mut [f32],
    eq_active: bool,
    coeffs: &[BiquadCoeffs; EQ_BAND_COUNT],
    states: &mut [[BiquadState; EQ_BAND_COUNT]; MAX_DSP_CHANNELS],
) {
    if !eq_active {
        return;
    }
    for (ch, sample) in frame.iter_mut().enumerate() {
        if ch >= MAX_DSP_CHANNELS {
            continue;
        }
        let mut v = if sample.is_finite() { *sample } else { 0.0 };
        for band_idx in 0..EQ_BAND_COUNT {
            if !coeffs[band_idx].is_identity() {
                v = states[ch][band_idx].process(v, &coeffs[band_idx]);
            }
        }
        *sample = v;
    }
}

/// Applies a sample-exact, channel-linked linear gain across each interleaved block.
///
/// There is deliberately no limiter, compressor, suppressor, soft clipper, or level-dependent
/// envelope in this path. The only ramp is used when the user changes the volume, preventing a
/// control click without making the gain react to the audio signal.
#[allow(clippy::too_many_arguments)]
fn apply_clean_linked_gain(
    samples: &mut [f32],
    channel_count: usize,
    requested_gain: f32,
    requested_gain_changed: bool,
    applied_gain_bits: &AtomicU32,
    boost_limiter: &mut BoostLimiterState,
    sample_rate: f32,
    report: &mut BlockReport,
) {
    if samples.is_empty() || channel_count == 0 {
        return;
    }

    let requested_gain = if requested_gain.is_finite() {
        requested_gain.max(0.0)
    } else {
        0.0
    };
    let previous_gain = f32::from_bits(applied_gain_bits.load(Ordering::Acquire));
    let frame_count = samples.len().div_ceil(channel_count).max(1);
    let start_gain = if previous_gain.is_finite() {
        f64::from(previous_gain.max(0.0))
    } else {
        f64::from(requested_gain)
    };
    let req_gain_f64 = f64::from(requested_gain);
    let transition_frames = if requested_gain_changed {
        frame_count
    } else {
        ((sample_rate.max(1.0) * PEAK_GAIN_TRANSITION_SECONDS).round() as usize)
            .clamp(1, frame_count)
    };

    let mut last_gain = req_gain_f64;
    for (index, frame) in samples.chunks_mut(channel_count).enumerate() {
        let gain = if (req_gain_f64 - start_gain).abs() < 1e-6 {
            req_gain_f64
        } else {
            let progress = ((index + 1) as f64 / transition_frames as f64).min(1.0);
            start_gain + (req_gain_f64 - start_gain) * progress
        };
        last_gain = gain;
        for sample in frame {
            let clean_in = if sample.is_finite() {
                f64::from(*sample)
            } else {
                0.0
            };
            let raw_driven = sanitize_audio_sample((clean_in * gain) as f32);
            let driven = if gain > 1.0001 || boost_limiter.mode == BOOST_OUTPUT_MODE_CLEAN_LIMITER {
                match boost_limiter.mode {
                    BOOST_OUTPUT_MODE_CLEAN_LIMITER => soft_limit_boost_sample(raw_driven),
                    BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE => loudness_overdrive_sample(raw_driven),
                    _ => raw_driven,
                }
            } else {
                raw_driven
            };
            *sample = driven;
            report.clipped_samples += usize::from(driven.abs() > WINDOWS_LIMITER_CEILING);
            report.peak = report.peak.max(driven.abs());
        }
    }

    applied_gain_bits.store((last_gain as f32).to_bits(), Ordering::Release);
}

#[allow(clippy::too_many_arguments)]
fn process_7_1_to_stereo_block(
    in_samples: &[f32],
    out_stereo: &mut [f32],
    current_gain_bits: &AtomicU32,
    applied_gain_bits: &AtomicU32,
    boost_limiter: &mut BoostLimiterState,
    target_gain: f32,
    eq_active: bool,
    sound_3d_active: bool,
    coeffs: &[BiquadCoeffs; EQ_BAND_COUNT],
    states: &mut [[BiquadState; EQ_BAND_COUNT]; MAX_DSP_CHANNELS],
    spatial_engine: &mut Spatial3dEngine,
    hrir_7_1: &mut Multichannel71BinauralEngine,
    band_bass_coeffs: &BiquadCoeffs,
    band_vocal_coeffs: &BiquadCoeffs,
    band_inst_coeffs: &BiquadCoeffs,
    sample_rate: f32,
) -> BlockReport {
    let previous_requested_gain = f32::from_bits(current_gain_bits.load(Ordering::Acquire));
    let requested_gain_changed = previous_requested_gain != target_gain;
    let mut report = BlockReport::default();

    // The normal live route negotiates 7.1 input even for ordinary stereo playback. Whenever 3D
    // spatial rendering and its tail are inactive, fold 7.1 -> 2.0 ITU directly and run EQ on the
    // 2 stereo channels instead of walking 8 surround channels (4x fewer EQ biquads and zero HRIR cost).
    if !sound_3d_active && spatial_engine.wet_mix == 0.0 {
        for (in_chunk, out_frame) in in_samples
            .as_chunks::<NUM_7_1_CHANNELS>()
            .0
            .iter()
            .zip(out_stereo.as_chunks_mut::<2>().0.iter_mut())
        {
            let (left, right) = binaural_hrir::downmix_7_1_to_stereo_itu(in_chunk);
            out_frame[0] = left;
            out_frame[1] = right;
            apply_eq_frame(out_frame, eq_active, coeffs, states);
        }
        apply_clean_linked_gain(
            out_stereo,
            2,
            target_gain,
            requested_gain_changed,
            applied_gain_bits,
            boost_limiter,
            sample_rate,
            &mut report,
        );
        current_gain_bits.store(target_gain.to_bits(), Ordering::Release);
        return report;
    }

    let profile = if spatial_engine.stage_only {
        // The selected room is disabled. Do not leak its bass/voice/width settings.
        Sound3dModeProfile {
            side_expansion: 1., wet_gain: 0., reverb_feedback: 0., reverb_damp: 0.5,
            sub_bass_gain: 1., vocal_focus_gain: 1., cross_bleed: 0., early_refl_gain: 0.,
        }
    } else if spatial_engine.mode == SOUND_3D_CUSTOM_MODE {
        spatial_engine.custom_profile
    } else {
        get_sound_3d_mode_profile(spatial_engine.mode)
    };
    let (default_room, default_elev) = if spatial_engine.mode == SOUND_3D_CUSTOM_MODE {
        (
            room_percent_to_scale(spatial_engine.custom_room_percent),
            spatial_engine
                .custom_elev_pct
                .map_or(0.0, |v| v as f32 / 100.0),
        )
    } else {
        get_sound_3d_mode_defaults(spatial_engine.mode)
    };
    let eff_room = if spatial_engine.room_size_percent == 0 {
        default_room
    } else {
        room_percent_to_scale(spatial_engine.room_size_percent)
    };
    let room_wet = if spatial_engine.stage_only {
        0.0
    } else if spatial_engine.reverb_percent == 0 {
        profile.early_refl_gain * 0.90
    } else {
        (spatial_engine.reverb_percent as f32 / 100.0) * 0.42
    };
    let reverb_wet = if spatial_engine.stage_only {
        0.0
    } else if spatial_engine.reverb_percent == 0 {
        profile.wet_gain * 0.55
    } else {
        (spatial_engine.reverb_percent as f32 / 100.0) * 0.42
    };
    let mut surround_gain = if spatial_engine.stage_only {
        1.0
    } else if spatial_engine.intensity_percent == 0 {
        profile.side_expansion.clamp(0.75, 1.55)
    } else {
        (0.60 + (spatial_engine.intensity_percent as f32 / 100.0) * 0.90).clamp(0.60, 1.65)
    };
    let width_target = stereo_width(
        if spatial_engine.stage_only { 1.22 } else { profile.side_expansion },
        spatial_engine.intensity_percent,
    );
    let mut bass_gain = profile.sub_bass_gain;
    let mut vocal_gain = profile.vocal_focus_gain;
    if spatial_engine.stage_active {
        bass_gain = (bass_gain * spatial_engine.stage_bass).clamp(0.40, 2.20);
        vocal_gain = (vocal_gain * spatial_engine.stage_vocal).clamp(0.50, 2.20);
        surround_gain = (surround_gain * spatial_engine.stage_width).clamp(0.45, STAGE_WIDTH_MAX);
    }

    let base_elev = if spatial_engine.stage_active {
        let sz = spatial_engine.active_stage_global_elevation();
        let bz = spatial_engine
            .elevation_pct
            .map_or(0.0, |v| v as f32 / 100.0);
        (sz + bz).clamp(-1.0, 1.0)
    } else {
        spatial_engine
            .elevation_pct
            .map_or(default_elev, |pct| pct as f32 / 100.0)
            .clamp(-1.0, 1.0)
    };
    let sr = spatial_engine.ensure_sr_cache(sample_rate);
    let ema_a = spatial_engine.ema_a_25ms;
    let one_m_ema = 1.0 - ema_a;
    let smooth_a = spatial_engine.smooth_a_32ms;
    let bass_lp_a = (-core::f32::consts::TAU * 115.0 / sr).exp();
    let side_lp_a = (-core::f32::consts::TAU * 165.0 / sr).exp();
    let rear_lp_a = (-core::f32::consts::TAU * 8_500.0 / sr).exp();
    let d_bl = ((0.0072 * sr).round() as usize).clamp(8, REFL_CAP - 16);
    let d_br = ((0.0101 * sr).round() as usize).clamp(12, REFL_CAP - 16);
    let has_manual_bands = spatial_engine.has_manual_bands();

    let center_pan_target = if has_manual_bands {
        spatial_engine.stage_bands.vocal.map_or(0., |(x, _)| x)
    } else {
        0.
    };
    if has_manual_bands {
        spatial_engine.prepare_manual_bands(sr);
    }

    for (in_chunk, out_frame) in in_samples
        .as_chunks::<NUM_7_1_CHANNELS>()
        .0
        .iter()
        .zip(out_stereo.as_chunks_mut::<2>().0.iter_mut())
    {
        let mut frame8 = *in_chunk;
        apply_eq_frame(&mut frame8, eq_active, coeffs, states);

        // The crossfade reference must be the unmodified signal, never
        // another fold of the channels we synthesize below.
        let (itu_l, itu_r) = binaural_hrir::downmix_7_1_to_stereo_itu(&frame8);
        let mut stereo_reference = None;
        let fl = frame8[binaural_hrir::CH_FL];
        let fr = frame8[binaural_hrir::CH_FR];
        let fc = frame8[binaural_hrir::CH_FC];
        let lfe = frame8[binaural_hrir::CH_LFE];
        let bl = frame8[binaural_hrir::CH_BL];
        let br = frame8[binaural_hrir::CH_BR];
        let sl = frame8[binaural_hrir::CH_SL];
        let sr_s = frame8[binaural_hrir::CH_SR];

        // Track discrete multichannel energy with instant attack & ~40ms release:
        // True 5.1/7.1 apps/games keep discrete separation with ZERO artificial bleed;
        // Stereo in an eight-channel container needs a separate mix from a real surround bed.
        let discrete_e = fc * fc + lfe * lfe + bl * bl + br * br + sl * sl + sr_s * sr_s;
        if discrete_e > 1e-8 {
            spatial_engine.discrete_surround_env =
                spatial_engine.discrete_surround_env.max(discrete_e);
        } else {
            spatial_engine.discrete_surround_env =
                sanitize_audio_sample(spatial_engine.discrete_surround_env * ema_a);
        }
        // A rear channel starting or falling silent must not change the
        // transfer function of both front speakers in a single sample.
        let target = if spatial_engine.discrete_surround_env > 1e-8 { 1.0 } else { 0.0 };
        let step = 1.0 / (0.025 * sr);
        spatial_engine.surround_mix = if spatial_engine.wet_mix == 0.0 {
            target
        } else {
            spatial_engine.surround_mix
                + (target - spatial_engine.surround_mix).clamp(-step, step)
        };
        let discrete_mix = spatial_engine.surround_mix;
        let is_discrete = discrete_mix > 0.0;

        let (motion_pan, motion_depth, motion_elev) = if sound_3d_active {
            spatial_engine.advance_motion(sr)
        } else {
            (0.0, 0.0, 0.0)
        };
        spatial_engine.last_motion = [motion_pan, motion_depth, motion_elev];
        let eff_elev = (base_elev + motion_elev).clamp(-1.0, 1.0);

        // Share the filtered fronts across both paths during the stereo/surround
        // crossfade. Advance each filter exactly once and leave the ITU dry mix intact.
        let (st_l, st_r) = if has_manual_bands && (sound_3d_active || spatial_engine.wet_mix > 0.0) {
            spatial_engine.position_front_bands(fl, fr)
        } else {
            (fl, fr)
        };
        let field = spatial_engine.field.side(
            0.5 * (st_l + st_r) + 0.707 * fc, sr, spatial_engine.lp_a_1ms,
        );
        if is_discrete {
            if sound_3d_active && spatial_engine.stage_auto {
                spatial_engine.track_speaker_bed(&frame8);
            }
            frame8[binaural_hrir::CH_FL] = st_l;
            frame8[binaural_hrir::CH_FR] = st_r;
            if sound_3d_active && spatial_engine.motion_mode != 0 {
                // Smoothly tilt L/R & front/rear weighting around the 8ch room during Motion orbit
                let pan_c = motion_pan.clamp(-0.90, 0.90);
                let l_w = (1.0 - pan_c * 0.42).clamp(0.45, 1.42);
                let r_w = (1.0 + pan_c * 0.42).clamp(0.45, 1.42);
                let front_w = (1.0 - motion_depth * 0.30).clamp(0.65, 1.30);
                let rear_w = (1.0 + motion_depth * 0.35).clamp(0.65, 1.35);
                frame8[binaural_hrir::CH_FL] *= l_w * front_w;
                frame8[binaural_hrir::CH_FR] *= r_w * front_w;
                frame8[binaural_hrir::CH_SL] *= l_w;
                frame8[binaural_hrir::CH_SR] *= r_w;
                frame8[binaural_hrir::CH_BL] *= l_w * rear_w;
                frame8[binaural_hrir::CH_BR] *= r_w * rear_w;
            }
        }
        if discrete_mix < 1.0 && (sound_3d_active || spatial_engine.wet_mix > 0.0) {
            let original = frame8;
            // Stereo 2.0 stream in 7.1 container (YouTube, Chrome, Spotify):
            // Decode into discrete FL, FR, FC, LFE, SL, SR, BL, BR stems + Black Box / Motion cues!
            if spatial_engine.stage_active && spatial_engine.stage_auto && !is_discrete {
                let bass_l = spatial_engine
                    .band_bass_lp_l
                    .process(st_l, band_bass_coeffs);
                let bass_r = spatial_engine
                    .band_bass_lp_r
                    .process(st_r, band_bass_coeffs);
                let hi_l = st_l - bass_l;
                let hi_r = st_r - bass_r;
                let up6_l = spatial_engine
                    .band_inst_lp_l
                    .process(hi_l, band_inst_coeffs);
                let up6_r = spatial_engine
                    .band_inst_lp_r
                    .process(hi_r, band_inst_coeffs);
                let air_l = hi_l - up6_l;
                let air_r = hi_r - up6_r;
                let vocal_l = spatial_engine
                    .band_vocal_lp_l
                    .process(hi_l, band_vocal_coeffs);
                let vocal_r = spatial_engine
                    .band_vocal_lp_r
                    .process(hi_r, band_vocal_coeffs);
                let inst_l = up6_l - vocal_l;
                let inst_r = up6_r - vocal_r;
                let bands_in = [
                    (bass_l, bass_r),
                    (vocal_l, vocal_r),
                    (inst_l, inst_r),
                    (air_l, air_r),
                ];
                let mut mask = 0u8;
                for (b, &(bl_s, br_s)) in bands_in.iter().enumerate() {
                    spatial_engine.auto_l[b] =
                        spatial_engine.auto_l[b] * ema_a + (bl_s * bl_s) * one_m_ema;
                    spatial_engine.auto_r[b] =
                        spatial_engine.auto_r[b] * ema_a + (br_s * br_s) * one_m_ema;
                    spatial_engine.auto_lr[b] =
                        spatial_engine.auto_lr[b] * ema_a + (bl_s * br_s) * one_m_ema;
                    let tot = spatial_engine.auto_l[b] + spatial_engine.auto_r[b];
                    if tot > 3e-6 {
                        mask |= 1 << b;
                        let ild_pan = ((spatial_engine.auto_r[b] - spatial_engine.auto_l[b])
                            / (tot + 1e-7))
                            .clamp(-1.0, 1.0);
                        let corr_denom =
                            (spatial_engine.auto_l[b] * spatial_engine.auto_r[b]).sqrt() + 1e-7;
                        let corr = (spatial_engine.auto_lr[b] / corr_denom).clamp(-1.0, 1.0);
                        let raw_depth = if corr >= 0.80 {
                            -0.75 * ((corr - 0.80) / 0.20)
                        } else {
                            0.90 * ((0.80 - corr) / 1.40).clamp(0.0, 1.0)
                        };
                        let target_elev = match b {
                            0 => -0.20,
                            1 => 0.06,
                            2 => 0.14,
                            _ => 0.28,
                        };
                        spatial_engine.auto_pan[b] +=
                            (ild_pan - spatial_engine.auto_pan[b]) * smooth_a;
                        spatial_engine.auto_depth[b] +=
                            (raw_depth - spatial_engine.auto_depth[b]) * smooth_a;
                        spatial_engine.auto_elev[b] +=
                            (target_elev - spatial_engine.auto_elev[b]) * smooth_a;
                    }
                }
                spatial_engine.auto_active_mask = mask;
            }

            let mid = (st_l + st_r) * 0.5;
            let side = (st_l - st_r) * 0.5;

            spatial_engine.upmix_bass_lp =
                sanitize_audio_sample(spatial_engine.upmix_bass_lp * bass_lp_a + mid * (1.0 - bass_lp_a));
            // The original stereo carries the center and bass already.
            // Use only residual profile adjustments on the spatial send.
            let low = spatial_engine.upmix_bass_lp;
            let lfe_stem = if spatial_engine.stage_only { 0. } else { low * 0.08 };
            let fc_stem = if spatial_engine.stage_only { 0. } else { (mid - low) * 0.10 };

            spatial_engine.upmix_side_lp =
                sanitize_audio_sample(spatial_engine.upmix_side_lp * side_lp_a + side * (1.0 - side_lp_a));
            let side_hp = side - spatial_engine.upmix_side_lp;

            // Share difference energy between the virtual speakers. The old
            // matrix sent multiple full copies of L-R to each ear.
            // Difference-only ambience collapses on mono dialogue. Send the
            // high-passed center to staggered rear taps, preserving the direct voice.
            let ambience = (mid-low) * (0.13 + room_wet * 0.4);
            let raw_bl = side_hp * 0.32 + ambience;
            let raw_br = -side_hp * 0.32 + ambience;
            let (bl_stem, br_stem) = if spatial_engine.stage_only {
                (0., 0.)
            } else {
                let wi = spatial_engine.refl_idx;
                spatial_engine.refl_l[wi] = raw_bl;
                spatial_engine.refl_r[wi] = raw_br;
                let tap_l = spatial_engine.refl_l[wi.wrapping_sub(d_bl) & REFL_MASK];
                let tap_r = spatial_engine.refl_r[wi.wrapping_sub(d_br) & REFL_MASK];
                spatial_engine.refl_idx = (wi + 1) & REFL_MASK;
                spatial_engine.band_back_lp_l[1] =
                    spatial_engine.band_back_lp_l[1] * rear_lp_a + tap_l * (1.0 - rear_lp_a);
                spatial_engine.band_back_lp_r[1] =
                    spatial_engine.band_back_lp_r[1] * rear_lp_a + tap_r * (1.0 - rear_lp_a);
                (
                    spatial_engine.band_back_lp_l[1] * 0.62,
                    spatial_engine.band_back_lp_r[1] * 0.62,
                )
            };

            let sl_stem = side_hp * if spatial_engine.stage_only { 0.08 } else { 0.20 };
            let sr_stem = -sl_stem;
            let center = if spatial_engine.stage_only { mid * 0.40 } else { mid * 0.58 };
            let fl_stem = center + side * 0.48;
            let fr_stem = center - side * 0.48;

            let stage_pan =
                if spatial_engine.stage_active && !spatial_engine.stage_auto && !has_manual_bands {
                    spatial_engine.stage_pan * 0.75
                } else {
                    0.0
                };
            let stage_depth =
                if spatial_engine.stage_active && !spatial_engine.stage_auto && !has_manual_bands {
                    spatial_engine.stage_depth * 0.85
                } else {
                    0.0
                };
            let eff_pan = (motion_pan + stage_pan).clamp(-0.92, 0.92);
            let eff_depth = (motion_depth + stage_depth).clamp(-1.0, 1.0);

            // Retain a phase-coherent stereo image. Pan by reducing the
            // opposite side, without adding a second copy of the voice.
            // Stereo packed into the front pair of a Windows 7.1 stream has
            // no discrete surrounds. Apply width to the direct image too.
            // Smooth changes and keep the original low-frequency difference.
            spatial_engine.upmix_width += smooth_a * (width_target - spatial_engine.upmix_width);
            let (anchor, spread) = if spatial_engine.stage_only {
                (mid * 0.66, side * 0.70)
            } else {
                (mid * 0.48, side * 0.56)
            };
            stereo_reference = Some((
                (anchor + spread) * (1. - eff_pan.max(0.) * 0.65),
                (anchor - spread) * (1. + eff_pan.min(0.) * 0.65),
            ));
            if eff_pan.abs() > 1e-4 || eff_depth.abs() > 1e-4 {
                let l_g = (1.0 - eff_pan * 0.60).clamp(0.28, 1.55);
                let r_g = (1.0 + eff_pan * 0.60).clamp(0.28, 1.55);
                // eff_depth < 0 pushes energy to FL/FR/FC; eff_depth > 0 sweeps around sides to BL/BR!
                let front_g = (1.0 - eff_depth.max(0.0) * 0.55 + (-eff_depth).max(0.0) * 0.25)
                    .clamp(0.35, 1.25);
                let movement = (eff_pan.abs().max(eff_depth.abs()) * 4.0).min(1.0);
                let side_g = (1.0 + movement * (1.0 - eff_depth.abs()) * 0.35).clamp(0.70, 1.40);
                let rear_g = (1.0 + eff_depth * 0.75).clamp(0.45, 1.85);
                let rear_orbit_feed = eff_depth.max(0.0) * 0.45;
                frame8[binaural_hrir::CH_FL] = fl_stem * l_g * front_g;
                frame8[binaural_hrir::CH_FR] = fr_stem * r_g * front_g;
                frame8[binaural_hrir::CH_FC] = fc_stem * front_g;
                frame8[binaural_hrir::CH_LFE] = lfe_stem;
                frame8[binaural_hrir::CH_SL] = sl_stem * l_g * side_g;
                frame8[binaural_hrir::CH_SR] = sr_stem * r_g * side_g;
                frame8[binaural_hrir::CH_BL] = (bl_stem + fl_stem * rear_orbit_feed) * l_g * rear_g;
                frame8[binaural_hrir::CH_BR] = (br_stem + fr_stem * rear_orbit_feed) * r_g * rear_g;
            } else {
                frame8[binaural_hrir::CH_FL] = fl_stem;
                frame8[binaural_hrir::CH_FR] = fr_stem;
                frame8[binaural_hrir::CH_FC] = fc_stem;
                frame8[binaural_hrir::CH_LFE] = lfe_stem;
                frame8[binaural_hrir::CH_BL] = bl_stem;
                frame8[binaural_hrir::CH_BR] = br_stem;
                frame8[binaural_hrir::CH_SL] = sl_stem;
                frame8[binaural_hrir::CH_SR] = sr_stem;
            }
            if discrete_mix > 0.0 {
                // Retain real center, LFE and surround inputs while the
                // front image and the virtual sends transition.
                for ch in 0..NUM_7_1_CHANNELS {
                    let amount = if ch < 2 { discrete_mix } else { 1.0 };
                    frame8[ch] = frame8[ch] * (1.0 - discrete_mix) + original[ch] * amount;
                }
            }
        }

        if sound_3d_active || spatial_engine.wet_mix > 0.0 {
            let step = 1.0 / (sample_rate.max(1.0) * 0.020);
            spatial_engine.wet_mix = if sound_3d_active {
                (spatial_engine.wet_mix + step).min(1.0)
            } else {
                (spatial_engine.wet_mix - step).max(0.0)
            };
            spatial_engine.center_pan += smooth_a * (center_pan_target - spatial_engine.center_pan);
            let (mut bin_l, mut bin_r) = hrir_7_1.process_with_center_pan(
                &frame8,
                BinauralRenderParams {
                    sample_rate,
                    profile: spatial_engine.hrtf_profile,
                    room_scale: eff_room,
                    room_wet,
                    bass_gain,
                    vocal_gain,
                    surround_gain,
                },
                spatial_engine.center_pan * discrete_mix,
            );
            spatial_engine.ensure_elev_coeffs(eff_elev, sample_rate);
            (bin_l, bin_r) = spatial_engine.apply_elevation_hrtf(bin_l, bin_r);
            if reverb_wet > 0.001 {
                let sr_room_scale = eff_room * (sample_rate / 48_000.0).clamp(0.5, 4.0);
                let (rev_l, rev_r) = spatial_engine.reverb.process_with_params_and_room(
                    bin_l,
                    bin_r,
                    profile.reverb_feedback,
                    profile.reverb_damp.max(0.40),
                    sr_room_scale,
                );
                bin_l += stabilize_reverb_wet(rev_l) * reverb_wet;
                bin_r += stabilize_reverb_wet(rev_r) * reverb_wet;
            }
            if let Some((left, right)) = stereo_reference {
                let send = if spatial_engine.stage_only { 0.75 } else { 0.89 };
                let stereo_mix = 1.0 - discrete_mix;
                let spatial_send = send * stereo_mix + discrete_mix;
                bin_l = left * stereo_mix + spatial_send * bin_l;
                bin_r = right * stereo_mix + spatial_send * bin_r;
                // Apply width after the virtual speaker signals recombine. Scaling
                // the dry side alone can cancel the delayed side at some frequencies.
                let delta = (bin_l-bin_r)*0.5*(spatial_engine.upmix_width-1.)*stereo_mix;
                bin_l += delta;
                bin_r -= delta;
            }
            // Give mono dialogue spatial cues even with the room and motion off.
            // Genuine surround already contains direction, keep its image anchored.
            let pan = motion_pan.abs().max(spatial_engine.center_pan.abs());
            let field = field * (1.-0.40*discrete_mix) * (1.-0.7*pan)
                * spatial_engine.upmix_width.min(1.6);
            bin_l += field;
            bin_r -= field;
            // A discrete center channel bypasses the front and surround pans.
            // Steer the recombined binaural image too, using constant power.
            if motion_pan != 0. {
                let pan = motion_pan * (0.52 + 0.43 * discrete_mix);
                bin_l *= (1. - pan).sqrt();
                bin_r *= (1. + pan).sqrt();
            }
            let wet = spatial_engine.wet_mix;
            out_frame[0] = itu_l + (bin_l - itu_l) * wet;
            out_frame[1] = itu_r + (bin_r - itu_r) * wet;
            if !sound_3d_active && wet == 0.0 {
                hrir_7_1.reset();
                spatial_engine.reset();
            }
        } else {
            out_frame[0] = itu_l;
            out_frame[1] = itu_r;
        }
    }

    apply_clean_linked_gain(
        out_stereo,
        2,
        target_gain,
        requested_gain_changed,
        applied_gain_bits,
        boost_limiter,
        sample_rate,
        &mut report,
    );
    current_gain_bits.store(target_gain.to_bits(), Ordering::Release);
    report
}

#[allow(clippy::too_many_arguments)]
fn process_smoothed_block(
    samples: &mut [f32],
    current_gain_bits: &AtomicU32,
    applied_gain_bits: &AtomicU32,
    boost_limiter: &mut BoostLimiterState,
    target_gain: f32,
    channel_count: usize,
    eq_active: bool,
    sound_3d_active: bool,
    coeffs: &[BiquadCoeffs; EQ_BAND_COUNT],
    states: &mut [[BiquadState; EQ_BAND_COUNT]; MAX_DSP_CHANNELS],
    spatial_engine: &mut Spatial3dEngine,
    mid_bass_coeffs: &BiquadCoeffs,
    mid_vocal_coeffs: &BiquadCoeffs,
    mid_air_coeffs: &BiquadCoeffs,
    side_hp_coeffs: &BiquadCoeffs,
    shadow_coeffs: &BiquadCoeffs,
    refl_damp_coeffs: &BiquadCoeffs,
    band_bass_coeffs: &BiquadCoeffs,
    band_vocal_coeffs: &BiquadCoeffs,
    band_inst_coeffs: &BiquadCoeffs,
    sample_rate: f32,
) -> BlockReport {
    let start_gain = f32::from_bits(current_gain_bits.load(Ordering::Acquire));
    let steady_gain = start_gain == target_gain;
    let mut report = BlockReport::default();

    // Pristine linear attenuation/unity when boost is <= 100% and no EQ/3D is active.
    if steady_gain
        && target_gain <= 1.0001
        && !eq_active
        && !sound_3d_active
        && spatial_engine.wet_mix == 0.0
    {
        for sample in samples.iter_mut() {
            let input = if sample.is_finite() { *sample } else { 0.0 };
            let amplified = input * target_gain;
            *sample = sanitize_audio_sample(amplified);
            report.clipped_samples += usize::from(amplified.abs() > WINDOWS_LIMITER_CEILING);
            report.peak = report.peak.max(amplified.abs());
        }
        current_gain_bits.store(target_gain.to_bits(), Ordering::Release);
        applied_gain_bits.store(target_gain.to_bits(), Ordering::Release);
        return report;
    }

    if matches!(channel_count, 6 | 8) && spatial_engine.has_manual_bands() {
        spatial_engine.ensure_sr_cache(sample_rate);
        spatial_engine.prepare_manual_bands(sample_rate);
    }
    // 1. Equalizer and 3D Stages
    for frame in samples.chunks_mut(channel_count) {
        apply_eq_frame(frame, eq_active, coeffs, states);

        if frame.len() >= 2 && (sound_3d_active || spatial_engine.wet_mix > 0.0) {
            let step = 1.0 / (sample_rate.max(1.0) * 0.020);
            spatial_engine.wet_mix = if sound_3d_active {
                (spatial_engine.wet_mix + step).min(1.0)
            } else {
                (spatial_engine.wet_mix - step).max(0.0)
            };
            if matches!(frame.len(),6|8) {
                for x in &mut *frame { *x=sanitize_audio_sample(*x); }
                spatial_engine.process_speaker_bed(frame,sample_rate);
                if !sound_3d_active && spatial_engine.wet_mix==0. {spatial_engine.reset();}
                continue;
            }
            let in_l = if frame[0].is_finite() { frame[0] } else { 0.0 };
            let in_r = if frame[1].is_finite() { frame[1] } else { 0.0 };
            let (out_l, out_r) = spatial_engine.process_stereo(
                in_l,
                in_r,
                mid_bass_coeffs,
                mid_vocal_coeffs,
                mid_air_coeffs,
                side_hp_coeffs,
                shadow_coeffs,
                refl_damp_coeffs,
                band_bass_coeffs,
                band_vocal_coeffs,
                band_inst_coeffs,
                sample_rate,
            );
            let wet = spatial_engine.wet_mix;
            frame[0] = in_l + (out_l - in_l) * wet;
            frame[1] = in_r + (out_r - in_r) * wet;
            if !sound_3d_active && wet == 0.0 {
                spatial_engine.reset();
            }
        }
    }

    // 2. Sample-exact linear gain. No signal-dependent dynamics or ceiling.
    apply_clean_linked_gain(
        samples,
        channel_count,
        target_gain,
        !steady_gain,
        applied_gain_bits,
        boost_limiter,
        sample_rate,
        &mut report,
    );

    current_gain_bits.store(target_gain.to_bits(), Ordering::Release);
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_changes_are_continuous_and_center_has_unity_gain() {
        assert_eq!(Spatial3dEngine::pan_gains(0.), (1., 1.));
        for x in [-0.00011, 0.00011] {
            let (l, r) = Spatial3dEngine::pan_gains(x);
            assert!((l - r).abs() < 0.001);
            assert!((l*l + r*r - 2.).abs() < 1e-5);
        }
        for rate in [44100, 48000, 96000, 192000] {
            let mut engine = Spatial3dEngine::default();
            for mode in [1, 3, 7, 2, 0] {
                engine.motion_mode = mode;
                for _ in 0..rate/10 {
                    let last = engine.last_motion;
                    engine.advance_motion(rate as f32);
                    for (a,b) in last.into_iter().zip(engine.last_motion) {
                        assert!((a-b).abs() < 0.011);
                    }
                }
            }
            assert_eq!(engine.last_motion, [0.; 3]);
        }
    }

    #[test]
    fn disabling_3d_fades_to_exact_bypass_and_clears_old_tail() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]));
            let mut samples = vec![0.1; 4096];
            volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2);
            assert_eq!((*(*engine).spatial_engine.get()).wet_mix, 1.0);
            volume_boss_dsp_set_eq(
                engine,
                pack_eq_state_3d(false, false, &[0.0; EQ_BAND_COUNT]),
            );
            samples.fill(0.1);
            volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2);
            assert_eq!((*(*engine).spatial_engine.get()).wet_mix, 0.0);
            assert_eq!((*(*engine).spatial_engine.get()).azimuth, 0.0);
            assert!(samples[2048..].iter().all(|sample| *sample == 0.1));
            samples.fill(0.0);
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]));
            volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2);
            assert!(samples.iter().all(|sample| *sample == 0.0));
            volume_boss_dsp_destroy(engine);
        }
    }

    #[test]
    fn extreme_equalizer_settings_are_bounded() {
        let bands = [
            f32::MAX,
            f32::MIN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            0.0,
        ];
        assert_eq!(
            unpack_eq_state(pack_eq_state(true, &bands)).1,
            [12.0, -12.0, 12.0, -12.0, 0.0, 0.0]
        );
    }

    #[test]
    fn diagnostic_sine_wave_is_finite_and_bounded() {
        let tone = generate_sine_wave(440.0, 48_000.0, 4_800, 0.75);
        assert_eq!(tone.len(), 4_800);
        assert!(tone.iter().all(|sample| sample.is_finite()));
        assert!(tone.iter().all(|sample| sample.abs() <= 0.75 + 1.0e-6));

        assert!(generate_sine_wave(f32::NAN, 48_000.0, 128, 1.0).is_empty());
        assert!(generate_sine_wave(440.0, 0.0, 128, 1.0).is_empty());
        assert!(generate_sine_wave(440.0, 48_000.0, 128, f32::INFINITY).is_empty());
    }

    #[test]
    fn eq_pack_unpack_roundtrip() {
        let bands_in = [6.0, -3.0, 4.0, -1.0, 2.0, 5.0];
        let packed = pack_eq_state(true, &bands_in);
        let (enabled, bands_out) = unpack_eq_state(packed);
        assert!(enabled);
        assert_eq!(bands_out, bands_in);

        let bypassed = pack_eq_state(false, &[0.0; EQ_BAND_COUNT]);
        let (enabled, bands_out) = unpack_eq_state(bypassed);
        assert!(!enabled);
        assert_eq!(bands_out, [0.0; EQ_BAND_COUNT]);
    }

    #[test]
    fn eq_filters_shape_audio_when_enabled() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, 100);
            let bands = [6.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            let packed = pack_eq_state(true, &bands);
            volume_boss_dsp_set_eq(engine, packed);
        }
        let mut samples = [0.1; 128];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert!(samples[100] > 0.0);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn unity_gain_preserves_samples() {
        let engine = RawGainEngine::new();
        let mut samples = [-0.75, 0.0, 0.5, 1.0];

        let report = engine.process_interleaved(&mut samples);

        assert_eq!(samples, [-0.75, 0.0, 0.5, 1.0]);
        assert_eq!(report.peak, 1.0);
        assert_eq!(report.clipped_samples, 0);
    }

    #[test]
    fn raw_boost_multiplies_samples_without_limiting() {
        let mut engine = RawGainEngine::new();
        engine.set_boost_percent(400);
        let mut samples = [0.25, -0.5];

        let report = engine.process_interleaved(&mut samples);

        assert_eq!(samples, [1.0, -2.0]);
        assert_eq!(report.peak, 2.0);
        assert_eq!(report.clipped_samples, 1);
    }

    #[test]
    fn boost_is_capped_at_max() {
        let mut engine = RawGainEngine::new();

        engine.set_boost_percent(50_000);

        assert_eq!(engine.boost_percent(), MAX_BOOST_PERCENT);
    }

    #[test]
    fn zero_percent_mutes_the_block() {
        let mut engine = RawGainEngine::new();
        engine.set_boost_percent(0);
        let mut samples = [0.5, -0.5];

        let report = engine.process_interleaved(&mut samples);

        assert_eq!(samples, [0.0, 0.0]);
        assert_eq!(report, BlockReport::default());
    }

    #[test]
    fn ffi_state_starts_at_unity_and_caps_boost() {
        let engine = volume_boss_dsp_create();

        assert!(!engine.is_null());
        assert_eq!(
            unsafe { volume_boss_dsp_boost(engine) },
            UNITY_PERCENT.into()
        );
        assert_eq!(
            unsafe { volume_boss_dsp_set_boost(engine, 50_000) },
            MAX_BOOST_PERCENT.into()
        );
        assert_eq!(
            unsafe { volume_boss_dsp_boost(engine) },
            MAX_BOOST_PERCENT.into()
        );
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_boost_uses_one_clean_gain_for_the_whole_block() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, 400);
            volume_boss_dsp_reset(engine);
        }
        // Stereo `[L=0.25, R=-0.5]` frames stay channel-linked at every instant!
        let mut samples = [0.25, -0.5].repeat(64);
        let mut warmup = samples.clone();
        unsafe { volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2) };

        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2) };

        assert!((samples[0] / 0.25 - samples[1] / -0.5).abs() < 1e-5);
        assert!((samples[0] - 1.0).abs() < 1e-6);
        assert!((samples[1] + 2.0).abs() < 1e-6);
        assert!((report.peak - 2.0).abs() < 1e-6);
        assert!(report.clipped_samples >= 1);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_unity_gain_leaves_full_scale_samples_untouched() {
        let engine = volume_boss_dsp_create();
        let mut samples = [1.0, -1.0];

        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 1) };

        assert_eq!(report.status, DSP_STATUS_OK);
        assert_eq!(samples, [1.0, -1.0]);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_ramps_each_gain_change_across_the_next_block() {
        let engine = volume_boss_dsp_create();
        unsafe { volume_boss_dsp_set_boost(engine, 400) };
        let mut samples = [0.2; 4];

        unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2) };

        assert_eq!(samples, [0.5, 0.5, 0.8, 0.8]);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_covers_boost_percentages_up_to_max() {
        let engine = volume_boss_dsp_create();
        for percent in (0..=1000).chain((1050..=MAX_BOOST_PERCENT).step_by(50)) {
            unsafe {
                volume_boss_dsp_set_boost(engine, u32::from(percent));
                volume_boss_dsp_reset(engine);
            };
            let mut transition = [0.005; 128];
            unsafe { volume_boss_dsp_process_f32(engine, transition.as_mut_ptr(), 128, 2) };
            let mut samples = [0.005, -0.005];
            let report = unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), 2, 2) };
            let expected = 0.005 * f32::from(percent) / 100.0;
            assert_eq!(report.status, DSP_STATUS_OK);
            assert!((samples[0] - expected).abs() < 0.0001, "percent={percent}");
            assert!((samples[1] + expected).abs() < 0.0001, "percent={percent}");
        }
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn mute_ramp_never_inverts_phase_and_ends_at_zero() {
        let gain = AtomicU32::new(1.0_f32.to_bits());
        let limiter_att = AtomicU32::new(1.0_f32.to_bits());
        let mut samples = [1.0; 2000];
        let coeffs = [BiquadCoeffs::IDENTITY; EQ_BAND_COUNT];
        let mut states = [[BiquadState::default(); EQ_BAND_COUNT]; MAX_DSP_CHANNELS];
        let mut spatial = Spatial3dEngine::default();
        let mid_bass_c = BiquadCoeffs::IDENTITY;
        let mid_vocal_c = BiquadCoeffs::IDENTITY;
        let mid_air_c = BiquadCoeffs::IDENTITY;
        let side_hp_c = BiquadCoeffs::IDENTITY;
        let shadow_c = BiquadCoeffs::IDENTITY;
        let refl_damp_c = BiquadCoeffs::IDENTITY;
        let mut boost_limiter = BoostLimiterState::default();
        process_smoothed_block(
            &mut samples,
            &gain,
            &limiter_att,
            &mut boost_limiter,
            0.0,
            2,
            false,
            false,
            &coeffs,
            &mut states,
            &mut spatial,
            &mid_bass_c,
            &mid_vocal_c,
            &mid_air_c,
            &side_hp_c,
            &shadow_c,
            &refl_damp_c,
            &BiquadCoeffs::IDENTITY,
            &BiquadCoeffs::IDENTITY,
            &BiquadCoeffs::IDENTITY,
            48000.0,
        );
        assert!(samples.iter().all(|sample| *sample >= 0.0));
        assert_eq!(&samples[1998..], &[0.0, 0.0]);
        assert_eq!(f32::from_bits(gain.load(Ordering::Acquire)), 0.0);
    }

    #[test]
    fn ffi_reset_snaps_current_gain_to_requested_boost() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, 400);
            volume_boss_dsp_reset(engine);
        }
        let mut samples = [0.1, -0.1];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert_eq!(samples, [0.4, -0.4]);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_sanitizes_non_finite_and_subnormal_samples() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, 0);
            volume_boss_dsp_reset(engine);
        }
        let mut samples = [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1.0e-30];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 1) };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert_eq!(samples, [0.0, 0.0, 0.0, 0.0]);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_rejects_misaligned_pointer_without_ub() {
        let engine = volume_boss_dsp_create();
        let bytes = [0_u8; 16];
        let misaligned = unsafe { bytes.as_ptr().add(1).cast::<f32>().cast_mut() };
        let report = unsafe { volume_boss_dsp_process_f32(engine, misaligned, 2, 1) };
        assert_eq!(report.status, DSP_STATUS_INVALID_ARGUMENT);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_rejects_partial_frames_without_changing_samples_or_gain() {
        let engine = volume_boss_dsp_create();
        unsafe { volume_boss_dsp_set_boost(engine, 400) };
        let mut partial = [0.25; 3];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, partial.as_mut_ptr(), partial.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_INVALID_ARGUMENT);
        assert_eq!(partial, [0.25; 3]);
        let mut valid = [0.2; 4];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, valid.as_mut_ptr(), valid.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert_eq!(valid, [0.5, 0.5, 0.8, 0.8]);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_empty_blocks_do_not_consume_the_gain_ramp() {
        let engine = volume_boss_dsp_create();
        unsafe { volume_boss_dsp_set_boost(engine, 400) };
        let report = unsafe { volume_boss_dsp_process_f32(engine, core::ptr::null_mut(), 0, 2) };
        assert_eq!(report.status, DSP_STATUS_OK);
        let mut samples = [0.2; 4];
        unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2) };
        assert_eq!(samples, [0.5, 0.5, 0.8, 0.8]);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn ffi_rejects_null_state_without_touching_samples() {
        let mut samples = [0.25, -0.5];

        let report = unsafe {
            volume_boss_dsp_process_f32(
                core::ptr::null_mut(),
                samples.as_mut_ptr(),
                samples.len(),
                1,
            )
        };

        assert_eq!(samples, [0.25, -0.5]);
        assert_eq!(report.status, DSP_STATUS_INVALID_ARGUMENT);
    }

    #[test]
    fn eq_and_3d_state_packing() {
        let bands = [1.0, 2.0, -3.0, 4.0, 0.0, -2.0];
        let packed = pack_eq_state_3d(true, true, &bands);
        let (eq_en, s3d_en, unpacked_bands) = unpack_eq_state_3d(packed);
        assert!(eq_en);
        assert!(s3d_en);
        assert_eq!(bands, unpacked_bands);

        let packed_no_3d = pack_eq_state_3d(true, false, &bands);
        let (_, s3d_en2, _) = unpack_eq_state_3d(packed_no_3d);
        assert!(!s3d_en2);
    }

    #[test]
    fn spatial_3d_engine_widens_stereo_without_clipping() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe { volume_boss_dsp_set_eq(engine, packed) };
        unsafe { volume_boss_dsp_set_boost(engine, 100) };

        let mut samples = [0.4, -0.4, 0.2, 0.5, -0.1, 0.3];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert!(samples[0].is_finite());
        assert!(samples[1].is_finite());
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_anchors_bass_and_expands_comfortable_soundstage() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // Test 1: Symmetrical input (mono speech/vocal) starts centered and smoothly transitions
        let mut block = [0.3_f32; 1024];
        let rep =
            unsafe { volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2) };
        assert_eq!(rep.status, DSP_STATUS_OK);
        for frame in block.as_chunks::<2>().0 {
            let diff = (frame[0] - frame[1]).abs();
            assert!(
                diff < 0.01,
                "Stationary balance violated: L={} R={} diff={}",
                frame[0],
                frame[1],
                diff
            );
        }

        // Test 2: Sub-bass input (mono 60 Hz) is reinforced with punch and preserved in exact phase
        let mut sub_block = [0.25_f32; 256];
        let rep2 = unsafe {
            volume_boss_dsp_process_f32(engine, sub_block.as_mut_ptr(), sub_block.len(), 2)
        };
        assert_eq!(rep2.status, DSP_STATUS_OK);
        assert!(
            sub_block[0] > 0.20 && sub_block[1] > 0.20,
            "Sub-bass attenuated unexpectedly"
        );
        assert!(
            (sub_block[0] - sub_block[1]).abs() < 0.01,
            "Sub-bass phase asymmetry detected"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_has_lush_8d_reverb_envelopment() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // 8D master audio: after an impulse, verify a smooth concert-hall reverberation tail.
        let mut impulse = [1.0, 1.0];
        unsafe {
            volume_boss_dsp_process_f32(engine, impulse.as_mut_ptr(), impulse.len(), 2);
        }
        let mut tail_block = [0.0_f32; 512];
        unsafe {
            volume_boss_dsp_process_f32(engine, tail_block.as_mut_ptr(), tail_block.len(), 2);
        }
        let tail_energy: f32 = tail_block.iter().map(|s| s * s).sum();
        assert!(
            tail_energy > 0.00001,
            "Reverb tail must be active and enveloping: {tail_energy}"
        );
        for &s in tail_block.iter() {
            assert!(
                s.is_finite() && s.abs() <= 1.0,
                "Reverb tail diverged or clipped: sample={s}"
            );
        }

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_reports_full_scale_over_range_without_limiting() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // Spatial energy may exceed full scale; keep it linear and report the condition.
        let mut loud_block = [1.0_f32; 512];
        let report = unsafe {
            volume_boss_dsp_process_f32(engine, loud_block.as_mut_ptr(), loud_block.len(), 2)
        };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert!(loud_block.iter().all(|sample| sample.is_finite()));
        assert!(
            loud_block
                .iter()
                .any(|sample| sample.abs() > WINDOWS_LIMITER_CEILING)
        );
        assert!(report.clipped_samples > 0);

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_elevates_vocal_and_places_lateral_instruments() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // Test 1: Lateral left instrument (0.6, 0.0) must place strongly on the left stage
        let mut left_inst = [0.6_f32, 0.0, 0.6, 0.0];
        let rep = unsafe {
            volume_boss_dsp_process_f32(engine, left_inst.as_mut_ptr(), left_inst.len(), 2)
        };
        assert_eq!(rep.status, DSP_STATUS_OK);
        assert!(
            left_inst[0] > left_inst[1] * 2.0,
            "Left instrument not localized to left stage: L={} R={}",
            left_inst[0],
            left_inst[1]
        );

        // Test 2: Center vocal (0.5, 0.5) must maintain full level and crystal clarity without volume drop
        let mut center_vocal = [0.5_f32; 128];
        let rep2 = unsafe {
            volume_boss_dsp_process_f32(engine, center_vocal.as_mut_ptr(), center_vocal.len(), 2)
        };
        assert_eq!(rep2.status, DSP_STATUS_OK);
        assert!(
            center_vocal[0] >= 0.45,
            "Center vocal suffered volume drop: {}",
            center_vocal[0]
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_follows_reference_orbit_and_pan_limit() {
        let sample_rate = 48_000.0;
        let mut engine = Spatial3dEngine::default();
        let mid_bass = BiquadCoeffs::low_shelf(70.0, sample_rate, 5.0);
        let mid_vocal = BiquadCoeffs::peaking(2200.0, sample_rate, 1.6, 2.0);
        let mid_air = BiquadCoeffs::high_shelf(8000.0, sample_rate, 1.5);
        let side_hp = BiquadCoeffs::high_pass(120.0, sample_rate, 0.707);
        let shadow = BiquadCoeffs::low_pass(3500.0, sample_rate, 0.707);
        let reflection = BiquadCoeffs::low_pass(4500.0, sample_rate, 0.707);
        let total_frames = 4800;
        let mut left_energy = 0.0_f64;
        let mut right_energy = 0.0_f64;

        for index in 0..total_frames {
            let input = 0.2 * (core::f32::consts::TAU * 1000.0 * index as f32 / sample_rate).sin();
            let (left, right) = engine.process_stereo(
                input,
                input,
                &mid_bass,
                &mid_vocal,
                &mid_air,
                &side_hp,
                &shadow,
                &reflection,
                &BiquadCoeffs::IDENTITY,
                &BiquadCoeffs::IDENTITY,
                &BiquadCoeffs::IDENTITY,
                sample_rate,
            );
            left_energy += f64::from(left * left);
            right_energy += f64::from(right * right);
        }

        // Stereo symmetry: perfectly balanced left & right, no right-to-left swimming
        let diff = (left_energy - right_energy).abs() / left_energy.max(right_energy);
        assert!(
            diff < 0.01,
            "3D soundstage must be symmetrically balanced: diff={diff}"
        );
    }

    #[test]
    fn voice_gender_detection_distinguishes_male_and_female_pitches() {
        let sample_rate = 16000.0;

        // 120 Hz sine wave (Male vocal pitch)
        let mut male_samples = [0.0_f32; 1600];
        for (i, sample) in male_samples.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            *sample = (2.0 * core::f32::consts::PI * 120.0 * t).sin();
        }
        let (gender_m, f0_m) = detect_voice_pitch_gender(&male_samples, sample_rate);
        assert_eq!(gender_m, VoiceGender::Male);
        assert!((f0_m - 120.0).abs() < 5.0, "Expected ~120 Hz, got {}", f0_m);

        // 220 Hz sine wave (Female vocal pitch)
        let mut female_samples = [0.0_f32; 1600];
        for (i, sample) in female_samples.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            *sample = (2.0 * core::f32::consts::PI * 220.0 * t).sin();
        }
        let (gender_f, f0_f) = detect_voice_pitch_gender(&female_samples, sample_rate);
        assert_eq!(gender_f, VoiceGender::Female);
        assert!((f0_f - 220.0).abs() < 6.0, "Expected ~220 Hz, got {}", f0_f);

        // Robustness: Female voice corrupted by strong 50 Hz & 60 Hz mains hum and rumble
        let mut noisy_female = [0.0_f32; 3200];
        for (i, sample) in noisy_female.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            let female_voice = 0.5 * (2.0 * core::f32::consts::PI * 230.0 * t).sin()
                + 0.35 * (2.0 * core::f32::consts::PI * 460.0 * t).sin();
            let hum_rumble = 0.45 * (2.0 * core::f32::consts::PI * 50.0 * t).sin()
                + 0.40 * (2.0 * core::f32::consts::PI * 60.0 * t).sin();
            *sample = female_voice + hum_rumble;
        }
        let (gender_nf, f0_nf) = detect_voice_pitch_gender(&noisy_female, sample_rate);
        assert_eq!(
            gender_nf,
            VoiceGender::Female,
            "Female with 50/60Hz hum must detect as Female"
        );
        assert!(
            (f0_nf - 230.0).abs() < 10.0,
            "Expected ~230 Hz, got {}",
            f0_nf
        );

        // Robustness: Male voice corrupted by 50 Hz & 60 Hz hum
        let mut noisy_male = [0.0_f32; 3200];
        for (i, sample) in noisy_male.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            let male_voice = 0.5 * (2.0 * core::f32::consts::PI * 115.0 * t).sin()
                + 0.35 * (2.0 * core::f32::consts::PI * 230.0 * t).sin();
            let hum_rumble = 0.35 * (2.0 * core::f32::consts::PI * 50.0 * t).sin()
                + 0.30 * (2.0 * core::f32::consts::PI * 60.0 * t).sin();
            *sample = male_voice + hum_rumble;
        }
        let (gender_nm, f0_nm) = detect_voice_pitch_gender(&noisy_male, sample_rate);
        assert_eq!(
            gender_nm,
            VoiceGender::Male,
            "Male with 50/60Hz hum must detect as Male"
        );
        assert!(
            (f0_nm - 115.0).abs() < 10.0,
            "Expected ~115 Hz, got {}",
            f0_nm
        );

        // Harmonic-rich male speech (where 2nd harmonic 230 Hz & 3rd harmonic 345 Hz exceed F0 115 Hz,
        // e.g. laptop speakers / YouTube compressed vocal / high-pass filtered mic)
        let mut harmonic_male = [0.0_f32; 3200];
        for (i, sample) in harmonic_male.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            *sample = 0.25 * (2.0 * core::f32::consts::PI * 115.0 * t).sin()
                + 0.55 * (2.0 * core::f32::consts::PI * 230.0 * t).sin()
                + 0.35 * (2.0 * core::f32::consts::PI * 345.0 * t).sin();
        }
        let (gender_hm, f0_hm) = detect_voice_pitch_gender(&harmonic_male, sample_rate);
        assert_eq!(
            gender_hm,
            VoiceGender::Male,
            "Harmonic male (F0=115 Hz) misdetected as {gender_hm:?} ({f0_hm} Hz)"
        );

        // Extreme speaker-attenuated fundamental: 105 Hz fundamental is 4x weaker than 210 Hz harmonic
        let mut thin_male = [0.0_f32; 3200];
        for (i, sample) in thin_male.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            *sample = 0.15 * (2.0 * core::f32::consts::PI * 105.0 * t).sin()
                + 0.60 * (2.0 * core::f32::consts::PI * 210.0 * t).sin()
                + 0.40 * (2.0 * core::f32::consts::PI * 315.0 * t).sin();
        }
        let (gender_tm, f0_tm) = detect_voice_pitch_gender(&thin_male, sample_rate);
        assert_eq!(
            gender_tm,
            VoiceGender::Male,
            "Attenuated-F0 male (105 Hz) misdetected as {gender_tm:?} ({f0_tm} Hz)"
        );
        assert!(
            (f0_tm - 105.0).abs() < 10.0,
            "Expected subharmonic F0 ~105 Hz, got {}",
            f0_tm
        );

        // Dominant speaker energy weighting: a quiet background speaker during pauses must
        // not pull the foreground speaker's gender classification.
        let mut fg_female_bg_male = [0.0_f32; 6400];
        for (i, sample) in fg_female_bg_male.iter_mut().enumerate() {
            let t = i as f32 / sample_rate;
            *sample = if i < 3600 {
                0.60 * (2.0 * core::f32::consts::PI * 220.0 * t).sin()
            } else {
                0.05 * (2.0 * core::f32::consts::PI * 115.0 * t).sin()
            };
        }
        let (dom_f, _) = detect_voice_pitch_gender(&fg_female_bg_male, sample_rate);
        assert_eq!(
            dom_f,
            VoiceGender::Female,
            "Dominant female foreground must outweigh quiet male background"
        );
    }

    #[test]
    fn extreme_boost_high_amplitude_inputs_remain_linear_without_peak_suppression() {
        let engine = volume_boss_dsp_create();
        let boost_levels = [200, 300, 500, 800, 1000];
        let test_amplitudes = [0.90_f32, 1.00_f32, 1.50_f32];

        for &boost in &boost_levels {
            unsafe {
                volume_boss_dsp_set_boost(engine, boost);
                volume_boss_dsp_reset(engine);
            }

            for &amp in &test_amplitudes {
                let mut block = [0.0_f32; 192];
                for (i, sample) in block.iter_mut().enumerate() {
                    let t = i as f32 / 48000.0;
                    *sample = amp * (2.0 * core::f32::consts::PI * 1000.0 * t).sin();
                }

                let report = unsafe {
                    volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 1)
                };
                assert_eq!(report.status, DSP_STATUS_OK);

                let max_sample = block.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
                let dry_peak = (0..block.len())
                    .map(|i| {
                        let t = i as f32 / 48000.0;
                        (amp * (2.0 * core::f32::consts::PI * 1000.0 * t).sin()).abs()
                    })
                    .fold(0.0_f32, f32::max);
                let expected_peak = dry_peak * boost as f32 / 100.0;
                assert!((max_sample - expected_peak).abs() < 1e-4);
            }
        }
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn extreme_boost_preserves_linear_clarity_for_sub_threshold_signals() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, 400); // 4.0x gain
            volume_boss_dsp_reset(engine);
        }
        // Small input below threshold (0.05 * 4.0 = 0.2000)
        let mut samples = [0.05_f32, -0.05, 0.10, -0.10];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 1) };
        assert_eq!(report.status, DSP_STATUS_OK);
        assert!((samples[0] - 0.20).abs() < 1e-6);
        assert!((samples[1] + 0.20).abs() < 1e-6);
        assert!((samples[2] - 0.40).abs() < 1e-6);
        assert!((samples[3] + 0.40).abs() < 1e-6);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn boosted_sine_preserves_its_waveform_without_electrical_harmonics() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, 440);
            volume_boss_dsp_reset(engine);
        }

        let frames = 4_800;
        let mut input = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            let sample = 0.30 * (core::f32::consts::TAU * 1_000.0 * frame as f32 / 48_000.0).sin();
            input.extend_from_slice(&[sample, sample]);
        }
        let mut output = input.clone();
        for packet in output.chunks_mut(480 * 2) {
            let report = unsafe {
                volume_boss_dsp_process_f32(engine, packet.as_mut_ptr(), packet.len(), 2)
            };
            assert_eq!(report.status, DSP_STATUS_OK);
            assert!(report.peak <= 1.321);
        }

        let skip = 480 * 2;
        let (dot, input_power) = input[skip..].iter().zip(&output[skip..]).fold(
            (0.0_f64, 0.0_f64),
            |(dot, power), (&dry, &wet)| {
                (
                    dot + f64::from(dry) * f64::from(wet),
                    power + f64::from(dry) * f64::from(dry),
                )
            },
        );
        let fitted_gain = dot / input_power.max(f64::EPSILON);
        let (residual_power, output_power) = input[skip..].iter().zip(&output[skip..]).fold(
            (0.0_f64, 0.0_f64),
            |(residual, output), (&dry, &wet)| {
                let error = f64::from(wet) - fitted_gain * f64::from(dry);
                (
                    residual + error * error,
                    output + f64::from(wet) * f64::from(wet),
                )
            },
        );
        let residual_ratio = (residual_power / output_power.max(f64::EPSILON)).sqrt();
        assert!(
            residual_ratio < 0.001,
            "boost limiter added electrical harmonic distortion: {residual_ratio:.5}"
        );
        assert!(
            (fitted_gain - 4.4).abs() < 1e-5,
            "boost was not linear: {fitted_gain:.3}x"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn max_boost_preserves_music_waveform_with_exact_linear_gain() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, u32::from(MAX_BOOST_PERCENT));
            volume_boss_dsp_reset(engine);
        }
        let mut input = [0.08_f32; 128];
        for (i, sample) in input.iter_mut().enumerate() {
            if i % 2 == 1 {
                *sample = -0.08;
            }
        }
        input[0] = 0.75;
        input[64] = -0.75;
        let mut output = input;
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, output.as_mut_ptr(), output.len(), 2) };
        let gain = MAX_BOOST_PERCENT as f32 / 100.0;
        for (&dry, &wet) in input.iter().zip(&output) {
            assert!((wet - dry * gain).abs() < 1e-4);
        }
        assert!((report.peak - 0.75 * gain).abs() < 1e-4);
        assert!(report.clipped_samples > 0);
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn max_boost_does_not_duck_after_a_loud_block() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_boost(engine, u32::from(MAX_BOOST_PERCENT));
            volume_boss_dsp_reset(engine);
        }

        let mut loud = [0.40_f32; 480];
        let loud_report =
            unsafe { volume_boss_dsp_process_f32(engine, loud.as_mut_ptr(), loud.len(), 1) };
        let gain = MAX_BOOST_PERCENT as f32 / 100.0;
        assert!((loud_report.peak - 0.40 * gain).abs() < 1e-4);
        assert!(
            loud.iter()
                .all(|sample| (*sample - 0.40 * gain).abs() < 1e-4)
        );

        let mut quiet = [0.001_f32; 5760];
        let quiet_report =
            unsafe { volume_boss_dsp_process_f32(engine, quiet.as_mut_ptr(), quiet.len(), 1) };
        let expected = 0.001 * (MAX_BOOST_PERCENT as f32 / 100.0);
        assert!(quiet.iter().all(|sample| (*sample - expected).abs() < 1e-4));
        assert!((quiet_report.peak - expected).abs() < 1e-4);

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn limiter_and_biquad_nan_subnormal_immunity() {
        assert_eq!(soft_knee_limiter_8d(f32::NAN), 0.0);
        assert_eq!(soft_knee_limiter_8d(f32::INFINITY), 0.0);
        assert_eq!(soft_knee_saturate(f32::NAN), 0.0);
        assert_eq!(soft_knee_saturate(f32::NEG_INFINITY), 0.0);
        assert_eq!(studio_analog_warm_limit(f32::NAN), 0.0);
        assert_eq!(studio_analog_warm_limit(f32::INFINITY), 0.0);

        let mut biquad = BiquadState::default();
        let coeffs = BiquadCoeffs::peaking(1000.0, 48000.0, 1.0, 3.0);
        let out = biquad.process(f32::NAN, &coeffs);
        assert_eq!(out, 0.0);
        assert_eq!(biquad.s1, 0.0);
        assert_eq!(biquad.s2, 0.0);

        // Subnormal input
        let out_sub = biquad.process(1.0e-36, &coeffs);
        assert_eq!(out_sub, 0.0);
    }

    #[test]
    fn sample_rate_adaptation() {
        let sample_rates = [
            8000.0, 11025.0, 16000.0, 22050.0, 32000.0, 44100.0, 48000.0, 88200.0, 96000.0,
            176400.0, 192000.0, 384000.0,
        ];
        let engine = volume_boss_dsp_create();
        for &rate in &sample_rates {
            unsafe {
                volume_boss_dsp_set_sample_rate(engine, rate);
                assert_eq!((*engine).sample_rate(), rate);

                // Enable both EQ and 3D spatial
                let bands = [3.0, -2.0, 1.0, 2.0, -1.0, 4.0];
                let packed = pack_eq_state_3d(true, true, &bands);
                volume_boss_dsp_set_eq(engine, packed);
                volume_boss_dsp_set_boost(engine, 150);

                let mut samples = [0.2_f32; 256];
                let report =
                    volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2);
                assert_eq!(report.status, DSP_STATUS_OK);

                // Output samples must remain finite and stable. Boost is intentionally unbounded.
                for &s in samples.iter() {
                    assert!(s.is_finite(), "Sample diverged at rate={rate}: {s}");
                }
            }
        }
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn gain_sweep_0_to_1000_percent_is_linear_at_every_level() {
        let engine = volume_boss_dsp_create();
        let sweep_percents = [0, 25, 50, 75, 100, 125, 200, 300, 500, 750, 1000];
        let input_amplitudes = [0.05, 0.1, 0.5, 0.9, 1.0, 2.0];

        for &percent in &sweep_percents {
            for &amp in &input_amplitudes {
                unsafe {
                    volume_boss_dsp_set_boost(engine, percent);
                    volume_boss_dsp_reset(engine);
                }
                let mut block = [amp; 128];
                let report = unsafe {
                    volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2)
                };
                assert_eq!(report.status, DSP_STATUS_OK);

                if percent == 0 {
                    for &s in block.iter() {
                        assert_eq!(s, 0.0, "Zero percent did not mute");
                    }
                } else {
                    let expected = amp * percent as f32 / 100.0;
                    for &s in block.iter() {
                        assert!(s.is_finite());
                        assert!(
                            (s - expected).abs() < 1e-4,
                            "percent={percent}, amp={amp}, got={s}"
                        );
                    }
                }
            }
        }
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn boost_delivers_high_rms_without_transient_pumping() {
        let engine = volume_boss_dsp_create();
        let sr = 48_000.0_f32;
        let frames = 960usize;
        let mut dry = vec![0.0_f32; frames * 2];
        for i in 0..frames {
            let t = i as f32 / sr;
            let body = 0.18 * (core::f32::consts::TAU * 440.0 * t).sin();
            let v = if i == 100 || i == 400 { 0.92 } else { body };
            dry[i * 2] = v;
            dry[i * 2 + 1] = v;
        }
        let rms = |buf: &[f32]| -> f64 {
            let s: f64 = buf.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
            (s / buf.len() as f64).sqrt()
        };
        let dry_rms = rms(&dry);

        for pct in [200_u32, 440, 1000] {
            let mut wet = dry.clone();
            unsafe {
                volume_boss_dsp_set_boost(engine, pct);
                volume_boss_dsp_reset(engine);
                let rep = volume_boss_dsp_process_f32(engine, wet.as_mut_ptr(), wet.len(), 2);
                assert_eq!(rep.status, DSP_STATUS_OK);
                let expected_peak = 0.92 * pct as f32 / 100.0;
                assert!((rep.peak - expected_peak).abs() < 1e-4);
            }
            let wet_rms = rms(&wet);
            assert!(
                (wet_rms - dry_rms * f64::from(pct) / 100.0).abs() < 1e-5,
                "boost {pct}% was not linear: dry_rms={dry_rms:.4}, wet_rms={wet_rms:.4}"
            );
        }
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn stereo_in_7_1_centered_vocal_keeps_itu_level() {
        let engine = volume_boss_dsp_create();
        let sr = 192_000.0_f32;
        let frames = 4096usize;
        let mut in71 = vec![0.0_f32; frames * NUM_7_1_CHANNELS];
        for i in 0..frames {
            let t = i as f32 / sr;
            let v = 0.35 * (core::f32::consts::TAU * 600.0 * t).sin();
            in71[i * NUM_7_1_CHANNELS + binaural_hrir::CH_FL] = v;
            in71[i * NUM_7_1_CHANNELS + binaural_hrir::CH_FR] = v;
        }
        unsafe {
            volume_boss_dsp_set_sample_rate(engine, sr);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_set_eq(
                engine,
                pack_eq_state_3d(false, false, &[0.0; EQ_BAND_COUNT]),
            );
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(1, 50, 80, 0x02));
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params_ex(true, true, 0.0, 0.0, 1.0, 1.0, 1.0),
            );
            volume_boss_dsp_reset(engine);
        }
        let mut out_st = vec![0.0_f32; frames * 2];
        unsafe {
            let rep = volume_boss_dsp_process_7_1_to_stereo_f32(
                engine,
                in71.as_ptr(),
                in71.len(),
                out_st.as_mut_ptr(),
                out_st.len(),
            );
            assert_eq!(rep.status, DSP_STATUS_OK);
        }
        let in_rms = (in71
            .as_chunks::<NUM_7_1_CHANNELS>()
            .0
            .iter()
            .skip(1024)
            .map(|f| {
                let l = f64::from(f[0]);
                l * l
            })
            .sum::<f64>()
            / (frames - 1024) as f64)
            .sqrt();
        let out_rms = (out_st
            .as_chunks::<2>()
            .0
            .iter()
            .skip(1024)
            .map(|f| {
                let l = f64::from(f[0]);
                l * l
            })
            .sum::<f64>()
            / (frames - 1024) as f64)
            .sqrt();
        assert!(
            out_rms >= in_rms * 0.95,
            "centered vocal dropped in 7.1 stage_only: in={in_rms:.4}, out={out_rms:.4}"
        );
        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn itd_and_sub_bass_phase_alignment() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // 60 Hz low-frequency pure tone (sub-bass)
        let sample_rate = 48000.0;
        let mut sub_bass = [0.0_f32; 480];
        for i in 0..240 {
            let t = i as f32 / sample_rate;
            let val = 0.5 * (2.0 * core::f32::consts::PI * 60.0 * t).sin();
            sub_bass[i * 2] = val; // Left
            sub_bass[i * 2 + 1] = val; // Right
        }

        let report = unsafe {
            volume_boss_dsp_process_f32(engine, sub_bass.as_mut_ptr(), sub_bass.len(), 2)
        };
        assert_eq!(report.status, DSP_STATUS_OK);

        // Sub-bass phase between L and R channels must have minimal difference (< 0.05)
        for frame in sub_bass.as_chunks::<2>().0 {
            let l = frame[0];
            let r = frame[1];
            let diff = (l - r).abs();
            assert!(
                diff < 0.05,
                "Sub-bass mono phase coherence violated: L={l}, R={r}, diff={diff}"
            );
        }

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_orbit_starts_smoothly_without_a_center_jump() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // The first 42 ms of the 12.5 s orbit must begin smoothly without an abrupt pan jump.
        let sample_rate = 48000.0;
        let mut vocal_track = [0.0_f32; 4096];
        for i in 0..2048 {
            let t = i as f32 / sample_rate;
            let val = 0.40 * (2.0 * core::f32::consts::PI * 2200.0 * t).sin();
            vocal_track[i * 2] = val; // Left
            vocal_track[i * 2 + 1] = val; // Right
        }

        let report = unsafe {
            volume_boss_dsp_process_f32(engine, vocal_track.as_mut_ptr(), vocal_track.len(), 2)
        };
        assert_eq!(report.status, DSP_STATUS_OK);

        // The orbit begins at center and should move gradually during this short window.
        let mut max_diff = 0.0_f32;
        for frame in vocal_track.as_chunks::<2>().0 {
            let diff = (frame[0] - frame[1]).abs();
            max_diff = max_diff.max(diff);
        }
        assert!(
            max_diff < 0.02,
            "8D orbit started with an abrupt center jump: max_diff={max_diff}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_wide_symmetrical_instrument_soundstage() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // Left-panned instrument (0.7, 0.0)
        let mut left_block = [0.0_f32; 128];
        for i in 0..64 {
            left_block[i * 2] = 0.70;
            left_block[i * 2 + 1] = 0.00;
        }
        let rep_l = unsafe {
            volume_boss_dsp_process_f32(engine, left_block.as_mut_ptr(), left_block.len(), 2)
        };
        assert_eq!(rep_l.status, DSP_STATUS_OK);

        let left_energy_l: f32 = left_block.iter().step_by(2).map(|s| s * s).sum();
        let right_energy_l: f32 = left_block.iter().skip(1).step_by(2).map(|s| s * s).sum();
        assert!(
            left_energy_l > right_energy_l * 2.0,
            "Left instrument not localized to left soundstage: L_energy={left_energy_l}, R_energy={right_energy_l}"
        );

        // Reset and test right-panned instrument (0.0, 0.7)
        unsafe { volume_boss_dsp_reset(engine) };
        let mut right_block = [0.0_f32; 128];
        for i in 0..64 {
            right_block[i * 2] = 0.00;
            right_block[i * 2 + 1] = 0.70;
        }
        let rep_r = unsafe {
            volume_boss_dsp_process_f32(engine, right_block.as_mut_ptr(), right_block.len(), 2)
        };
        assert_eq!(rep_r.status, DSP_STATUS_OK);

        let left_energy_r: f32 = right_block.iter().step_by(2).map(|s| s * s).sum();
        let right_energy_r: f32 = right_block.iter().skip(1).step_by(2).map(|s| s * s).sum();
        assert!(
            right_energy_r > left_energy_r * 2.0,
            "Right instrument not localized to right soundstage: L_energy={left_energy_r}, R_energy={right_energy_r}"
        );

        // Soundstage symmetry: left energy of left inst must roughly match right energy of right inst
        let diff_ratio = (left_energy_l - right_energy_r).abs() / left_energy_l.max(right_energy_r);
        assert!(
            diff_ratio < 0.10,
            "Soundstage asymmetry between L and R: ratio={diff_ratio}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_rich_concert_hall_reverberant_decay() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        // Measure the room after the enable crossfade has settled.
        let mut warmup = [0.0_f32; 4096];
        unsafe {
            volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);
        }
        // Send a stereo impulse [0.8, 0.8]
        let mut impulse = [0.8_f32, 0.8_f32];
        unsafe {
            volume_boss_dsp_process_f32(engine, impulse.as_mut_ptr(), impulse.len(), 2);
        }

        // Collect reverberation tail over 2048 frames (4096 samples ~ 42 ms)
        let mut tail = [0.0_f32; 4096];
        unsafe {
            volume_boss_dsp_process_f32(engine, tail.as_mut_ptr(), tail.len(), 2);
        }

        let tail_energy: f32 = tail.iter().map(|s| s * s).sum();
        assert!(
            tail_energy > 0.005,
            "Reverberation tail energy too weak for rich 3D room depth: {tail_energy}"
        );

        // Every sample in tail must be finite, stable, and bounded within ceiling
        for &s in tail.iter() {
            assert!(
                s.is_finite() && s.abs() <= WINDOWS_LIMITER_CEILING,
                "Reverb sample out of bounds: {s}"
            );
        }

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_engine_extreme_boost_stays_finite_without_hidden_limiting() {
        let engine = volume_boss_dsp_create();
        let packed = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed);
            volume_boss_dsp_set_boost(engine, 300); // 300% boost + 3D
            volume_boss_dsp_reset(engine);
        }

        // Test with massive +2.5 full scale input
        let mut loud = [2.5_f32; 512];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, loud.as_mut_ptr(), loud.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_OK);

        assert!(
            loud.iter().all(|s| s.is_finite()),
            "Output contains non-finite sample"
        );
        assert!(loud.iter().any(|s| s.abs() > 0.90), "Boost was too quiet");
        assert!(
            loud.iter().any(|s| s.abs() > BOOST_LIMITER_CEILING),
            "A hidden limiter still capped the spatial output"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn spatial_3d_at_unity_does_not_hide_over_range_samples() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]));
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_reset(engine);
        }

        let mut loud = [2.5_f32; 2048];
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, loud.as_mut_ptr(), loud.len(), 2) };

        assert_eq!(report.status, DSP_STATUS_OK);
        assert!(loud.iter().all(|sample| sample.is_finite()));
        assert!(
            loud.iter()
                .any(|sample| sample.abs() > WINDOWS_LIMITER_CEILING),
            "The spatial path silently limited the signal at unity gain"
        );
        assert!(report.clipped_samples > 0);

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn test_sound_3d_pack_unpack_and_profiles() {
        for mode in 0..SOUND_3D_MODE_COUNT as u8 {
            let packed = pack_sound_3d_params(mode, 35, 75);
            let (m, r, i) = unpack_sound_3d_params(packed);
            assert_eq!(m, mode);
            assert_eq!(r, 35);
            assert_eq!(i, 75);

            let profile = get_sound_3d_mode_profile(mode);
            assert!(profile.side_expansion > 0.5 && profile.side_expansion <= 2.5);
            assert!(profile.wet_gain > 0.0 && profile.wet_gain <= 0.8);
            assert!(profile.reverb_feedback >= 0.3 && profile.reverb_feedback <= 0.98);
            assert!(profile.sub_bass_gain >= 0.7 && profile.sub_bass_gain <= 2.0);
            let (room, elev) = get_sound_3d_mode_defaults(mode);
            assert!((0.35..=1.85).contains(&room), "mode={mode} room={room}");
            assert!((-1.0..=1.0).contains(&elev), "mode={mode} elev={elev}");
        }
    }

    #[test]
    fn room_control_reaches_a_large_acoustic_space() {
        assert!((room_percent_to_scale(1) - ROOM_SCALE_MIN).abs() < f32::EPSILON);
        assert!((room_percent_to_scale(50) - 1.0).abs() < f32::EPSILON);
        assert!((room_percent_to_scale(100) - ROOM_SCALE_MAX).abs() < f32::EPSILON);
    }

    #[test]
    fn test_sound_3d_modes_produce_distinct_dsp_output() {
        let engine = volume_boss_dsp_create();
        let packed_eq = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed_eq);
            volume_boss_dsp_set_boost(engine, 100);
        }

        // Test Modes: Default (0), Club (2), Gaming (4), Cathedral (8), Bass Extreme (14)
        let test_modes = [0u8, 2, 4, 8, 14];
        let mut mode_outputs = alloc::vec::Vec::new();

        for &mode in &test_modes {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(mode, 30, 50));
            }

            // Warm up fade
            let mut warmup = [0.0_f32; 2048];
            unsafe {
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);
            }

            // Input: Rich stereo signal (bass + vocal + side instrument)
            let mut block = [0.0_f32; 1024];
            for i in 0..512 {
                let t = i as f32 / 48000.0;
                let bass = 0.3 * (2.0 * core::f32::consts::PI * 60.0 * t).sin();
                let vocal = 0.25 * (2.0 * core::f32::consts::PI * 1000.0 * t).sin();
                let side = 0.2 * (2.0 * core::f32::consts::PI * 3500.0 * t).sin();
                block[i * 2] = bass + vocal + side;
                block[i * 2 + 1] = bass + vocal - side;
            }

            unsafe {
                volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2);
            }
            mode_outputs.push(block);
        }

        // Verify that every tested mode produces a mathematically distinct sound output
        for i in 0..mode_outputs.len() {
            for j in (i + 1)..mode_outputs.len() {
                let diff_energy: f32 = mode_outputs[i]
                    .iter()
                    .zip(mode_outputs[j].iter())
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    diff_energy > 0.5,
                    "Modes {} and {} must sound distinctly different! diff_energy={diff_energy}",
                    test_modes[i],
                    test_modes[j]
                );
            }
        }

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn test_sound_3d_sliders_dynamically_modulate_reverb_and_width() {
        let engine = volume_boss_dsp_create();
        let packed_eq = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed_eq);
            volume_boss_dsp_set_boost(engine, 100);
        }

        // 1. Verify Reverb Slider modulation (1% vs 100%)
        // Send an impulse and measure tail energy over 8192 samples (4096 frames, covering Freeverb combs > 1214 frames)
        let measure_reverb_tail = |reverb_pct: u8| -> f32 {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(0, reverb_pct, 50));
                let mut warmup = [0.0_f32; 2048];
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);

                let mut impulse = [0.0_f32; 128];
                impulse[0] = 0.8;
                impulse[1] = 0.8;
                volume_boss_dsp_process_f32(engine, impulse.as_mut_ptr(), impulse.len(), 2);

                let mut tail = [0.0_f32; 8192];
                volume_boss_dsp_process_f32(engine, tail.as_mut_ptr(), tail.len(), 2);
                tail.iter().map(|s| s * s).sum()
            }
        };

        let low_reverb_energy = measure_reverb_tail(1);
        let high_reverb_energy = measure_reverb_tail(100);
        assert!(
            high_reverb_energy > low_reverb_energy * 1.5,
            "Reverb slider must modulate tail energy: low={low_reverb_energy}, high={high_reverb_energy}"
        );

        // 2. Verify 3D Width / Intensity Slider modulation (1% vs 100%)
        // Measure stereo side difference energy (L - R)
        let measure_side_energy = |intensity_pct: u8| -> f32 {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(0, 50, intensity_pct));
                let mut warmup = [0.0_f32; 2048];
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);

                let mut block = [0.0_f32; 512];
                for i in 0..256 {
                    block[i * 2] = 0.5; // Left
                    block[i * 2 + 1] = 0.0; // Right
                }
                volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2);

                let mut side_sum = 0.0_f32;
                for i in 0..256 {
                    let diff = block[i * 2] - block[i * 2 + 1];
                    side_sum += diff * diff;
                }
                side_sum
            }
        };

        let low_width = measure_side_energy(1);
        let high_width = measure_side_energy(100);
        assert!(
            high_width > low_width * 1.5,
            "3D Width slider must modulate stereo width: low={low_width}, high={high_width}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn test_sound_3d_auto_mode_follows_profiles() {
        let engine = volume_boss_dsp_create();
        let packed_eq = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed_eq);
            volume_boss_dsp_set_boost(engine, 100);
        }

        // Auto mode (0 for reverb, 0 for intensity) across multiple profiles
        let test_modes = [0u8, 2, 4, 8, 14, 20];
        let mut mode_outputs = alloc::vec::Vec::new();

        for &mode in &test_modes {
            unsafe {
                volume_boss_dsp_reset(engine);
                // Sliders at 0 = Auto (must follow the profile's wet_gain, feedback, side_expansion, etc.)
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(mode, 0, 0));
            }

            let mut warmup = [0.0_f32; 2048];
            unsafe {
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);
            }

            let mut block = [0.0_f32; 1024];
            for i in 0..512 {
                let t = i as f32 / 48000.0;
                let bass = 0.3 * (2.0 * core::f32::consts::PI * 60.0 * t).sin();
                let vocal = 0.25 * (2.0 * core::f32::consts::PI * 1000.0 * t).sin();
                let side = 0.2 * (2.0 * core::f32::consts::PI * 3500.0 * t).sin();
                block[i * 2] = bass + vocal + side;
                block[i * 2 + 1] = bass + vocal - side;
            }

            unsafe {
                volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2);
            }
            mode_outputs.push(block);
        }

        // Verify all modes produce distinct output in Auto mode
        for i in 0..mode_outputs.len() {
            for j in (i + 1)..mode_outputs.len() {
                let diff_energy: f32 = mode_outputs[i]
                    .iter()
                    .zip(mode_outputs[j].iter())
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    diff_energy > 0.5,
                    "Auto Mode {} and {} must sound distinctly different! diff_energy={diff_energy}",
                    test_modes[i],
                    test_modes[j]
                );
            }
        }

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn stage_3d_params_pack_unpack_and_spatial_pan_depth() {
        assert_eq!(unpack_stage_3d_params(0), (false, 0.0, 0.0, 1.0, 1.0, 1.0));
        let packed = pack_stage_3d_params(true, -0.75, 0.50, 1.5, 1.3, 1.2);
        let (active, pan, depth, width, bass, vocal) = unpack_stage_3d_params(packed);
        assert!(active);
        assert!((pan - (-0.75)).abs() < 0.04, "pan={pan}");
        assert!((depth - 0.50).abs() < 0.04, "depth={depth}");
        assert!((width - 1.5).abs() < 0.05, "width={width}");
        assert!((bass - 1.3).abs() < 0.05, "bass={bass}");
        assert!((vocal - 1.2).abs() < 0.05, "vocal={vocal}");
        let (_, _, _, max_width, _, _) =
            unpack_stage_3d_params(pack_stage_3d_params(true, 0.0, 0.0, 9.0, 1.0, 1.0));
        assert!(
            (max_width - STAGE_WIDTH_MAX).abs() < 0.05,
            "max_width={max_width}"
        );

        let engine = volume_boss_dsp_create();
        let packed_eq = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed_eq);
            volume_boss_dsp_set_boost(engine, 100);
        }

        let measure_lr = |pan_x: f32| -> (f32, f32) {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(0, 0, 0));
                volume_boss_dsp_set_stage_params(
                    engine,
                    pack_stage_3d_params(true, pan_x, -0.5, 1.0, 1.0, 1.0),
                );
            }
            let mut warmup = [0.0_f32; 2048];
            unsafe { volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2) };
            let mut block = [0.0_f32; 1024];
            for i in 0..512 {
                let s = 0.4 * (2.0 * core::f32::consts::PI * 900.0 * (i as f32 / 48000.0)).sin();
                block[i * 2] = s;
                block[i * 2 + 1] = s;
            }
            unsafe { volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2) };
            let l_energy: f32 = block.iter().step_by(2).map(|v| v * v).sum();
            let r_energy: f32 = block.iter().skip(1).step_by(2).map(|v| v * v).sum();
            (l_energy, r_energy)
        };

        let (left_l, left_r) = measure_lr(-0.9);
        assert!(
            left_l > left_r * 1.3,
            "expected left pan bias: L={left_l}, R={left_r}"
        );
        let (right_l, right_r) = measure_lr(0.9);
        assert!(
            right_r > right_l * 1.3,
            "expected right pan bias: L={right_l}, R={right_r}"
        );

        // Test per-band 3D stage packing & independent multi-band panning
        let coords = StageBandCoords {
            bass: Some((-0.85, -0.5)),
            vocal: Some((-0.85, -0.7)),
            inst: Some((0.85, 0.7)),
            air: None,
        };
        let packed_bands = pack_stage_3d_bands(coords);
        let unpacked = unpack_stage_3d_bands(packed_bands);
        assert!((unpacked.bass.unwrap().0 - (-0.85)).abs() < 0.16);
        assert!((unpacked.vocal.unwrap().0 - (-0.85)).abs() < 0.16);
        assert!((unpacked.inst.unwrap().0 - 0.85).abs() < 0.16);
        assert_eq!(unpacked.air, None);

        unsafe {
            volume_boss_dsp_reset(engine);
            // Stage-only mode (0x80 flag on motion_mode disables Mode & Motion orbit/profile)
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(12, 50, 50, 0x81));
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params(true, 0.0, 0.0, 1.0, 1.0, 1.0),
            );
            volume_boss_dsp_set_stage_bands(engine, packed_bands);
        }
        let mut warmup = [0.0_f32; 2048];
        unsafe { volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2) };

        // 1 kHz vocal tone should pan LEFT even though inst is RIGHT
        let mut vocal_block = [0.0_f32; 1024];
        for i in 0..512 {
            let s = 0.4 * (2.0 * core::f32::consts::PI * 900.0 * (i as f32 / 48000.0)).sin();
            vocal_block[i * 2] = s;
            vocal_block[i * 2 + 1] = s;
        }
        unsafe {
            volume_boss_dsp_process_f32(engine, vocal_block.as_mut_ptr(), vocal_block.len(), 2);
        }
        let vl: f32 = vocal_block.iter().step_by(2).map(|v| v * v).sum();
        let vr: f32 = vocal_block.iter().skip(1).step_by(2).map(|v| v * v).sum();
        assert!(
            vl > vr * 1.4,
            "vocal band should pan left independently: L={vl}, R={vr}"
        );

        // 4 kHz instrument tone should pan RIGHT
        let mut inst_block = [0.0_f32; 1024];
        for i in 0..512 {
            let s = 0.4 * (2.0 * core::f32::consts::PI * 4200.0 * (i as f32 / 48000.0)).sin();
            inst_block[i * 2] = s;
            inst_block[i * 2 + 1] = s;
        }
        unsafe {
            volume_boss_dsp_process_f32(engine, inst_block.as_mut_ptr(), inst_block.len(), 2);
        }
        let il: f32 = inst_block.iter().step_by(2).map(|v| v * v).sum();
        let ir: f32 = inst_block.iter().skip(1).step_by(2).map(|v| v * v).sum();
        assert!(
            ir > il * 1.4,
            "instrument band should pan right independently: L={il}, R={ir}"
        );

        // Verify placing ONLY Inst (Piano) to left leaves Vocal (800 Hz) & Bass (80 Hz) centered!
        unsafe {
            volume_boss_dsp_reset(engine);
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params(true, -0.95, 0.0, 1.0, 1.0, 1.0),
            );
            volume_boss_dsp_set_stage_bands(
                engine,
                pack_stage_3d_bands(StageBandCoords {
                    bass: None,
                    vocal: None,
                    inst: Some((-0.95, 0.0)),
                    air: None,
                }),
            );
        }
        let mut warmup2 = [0.0_f32; 2048];
        unsafe { volume_boss_dsp_process_f32(engine, warmup2.as_mut_ptr(), warmup2.len(), 2) };
        let mut vocal_solo = [0.0_f32; 1024];
        for i in 0..512 {
            let s = 0.4 * (2.0 * core::f32::consts::PI * 800.0 * (i as f32 / 48000.0)).sin();
            vocal_solo[i * 2] = s;
            vocal_solo[i * 2 + 1] = s;
        }
        unsafe {
            volume_boss_dsp_process_f32(engine, vocal_solo.as_mut_ptr(), vocal_solo.len(), 2)
        };
        let vl_iso: f32 = vocal_solo.iter().step_by(2).map(|v| v * v).sum();
        let vr_iso: f32 = vocal_solo.iter().skip(1).step_by(2).map(|v| v * v).sum();
        assert!(
            (vl_iso - vr_iso).abs() / vl_iso.max(vr_iso).max(1e-6) < 0.25,
            "moving Piano alone must NOT pull center Vocal: L={vl_iso}, R={vr_iso}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn stage_auto_keeps_low_frequency_side_out_of_the_center() {
        let engine = volume_boss_dsp_create();
        let mut samples = Vec::new();
        for i in 0..8192 {
            let tone = 0.1 * (core::f32::consts::TAU * 25. * i as f32 / 48_000.).sin();
            samples.extend([tone, -tone]);
        }
        unsafe {
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.; 6]));
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(0, 0, 0, ROOM_OFF));
            volume_boss_dsp_set_stage_params(engine, pack_stage_3d_params_ex(true, true, 0., 0., 1., 1., 1.));
            volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), 2);
            volume_boss_dsp_destroy(engine);
        }
        let mut mid = 0.;
        let mut side = 0.;
        for frame in samples[8192..].chunks_exact(2) {
            mid += (frame[0] + frame[1]).powi(2);
            side += (frame[0] - frame[1]).powi(2);
        }
        assert!(side > 8. * mid, "low side energy {side}, center energy {mid}");
    }

    #[test]
    fn stage_auto_detects_rear_right_on_speaker_beds() {
        for channels in [6, 8] {
            let engine = volume_boss_dsp_create();
            let mut samples = vec![0.; 8192 * channels];
            for (i, frame) in samples.chunks_exact_mut(channels).enumerate() {
                frame[5] = 0.1 * (core::f32::consts::TAU * 800. * i as f32 / 48_000.).sin();
            }
            let bands = unsafe {
                volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.; 6]));
                volume_boss_dsp_set_stage_params(engine, pack_stage_3d_params_ex(true, true, 0., 0., 1., 1., 1.));
                volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), channels as u32);
                let bands = (*(*engine).spatial_engine.get()).live_auto_bands();
                volume_boss_dsp_destroy(engine);
                bands
            };
            assert!(bands.inst.is_some_and(|(x, y)| x > 0.5 && y > 0.5), "{channels}ch {bands:?}");
        }
    }

    #[test]
    fn stage_manual_bands_move_separately_on_speaker_beds() {
        for channels in [6, 8] {
            for (hz, want_left) in [(800., true), (2800., false)] {
                let engine = volume_boss_dsp_create();
                let mut samples = vec![0.; 8192 * channels];
                for (i, frame) in samples.chunks_exact_mut(channels).enumerate() {
                    let tone = 0.1 * (core::f32::consts::TAU * hz * i as f32 / 48_000.).sin();
                    frame[..2].fill(tone);
                    frame[3] = 0.0625;
                }
                unsafe {
                    volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.; 6]));
                    volume_boss_dsp_set_stage_params(engine, pack_stage_3d_params(true, 0., 0., 1., 1., 1.));
                    volume_boss_dsp_set_stage_bands(engine, pack_stage_3d_bands(StageBandCoords {
                        vocal: Some((-1., 0.)), inst: Some((1., 0.)), ..Default::default()
                    }));
                    volume_boss_dsp_process_f32(engine, samples.as_mut_ptr(), samples.len(), channels as u32);
                    volume_boss_dsp_destroy(engine);
                }
                let (mut left, mut right) = (0., 0.);
                for frame in samples[4096 * channels..].chunks_exact(channels) {
                    left += frame[0] * frame[0];
                    right += frame[1] * frame[1];
                    assert_eq!(frame[3], 0.0625);
                }
                let (near, far) = if want_left { (left, right) } else { (right, left) };
                assert!(near > 2. * far, "{channels}ch {hz} Hz: left {left}, right {right}");
            }
        }
    }

    #[test]
    fn stage_manual_bands_steer_discrete_fronts_in_headphones() {
        let mut samples = vec![0.; 8192 * 8];
        for (i, frame) in samples.chunks_exact_mut(8).enumerate() {
            let tone = 0.1 * (core::f32::consts::TAU * 800. * i as f32 / 48_000.).sin();
            frame[..2].fill(tone);
            frame[binaural_hrir::CH_LFE] = 0.001; // Keep real 7.1 detection active.
        }
        let render = |pan| {
            let mut out = vec![0.; 8192 * 2];
            let engine = volume_boss_dsp_create();
            unsafe {
                volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.; 6]));
                volume_boss_dsp_set_stage_params(engine, pack_stage_3d_params(true, 0., 0., 1., 1., 1.));
                volume_boss_dsp_set_stage_bands(engine, pack_stage_3d_bands(StageBandCoords {
                    vocal: Some((pan, 0.)), ..Default::default()
                }));
                let report = volume_boss_dsp_process_7_1_to_stereo_f32(
                    engine, samples.as_ptr(), samples.len(), out.as_mut_ptr(), out.len(),
                );
                volume_boss_dsp_destroy(engine);
                assert_eq!(report.status, DSP_STATUS_OK);
            }
            out[8192..].chunks_exact(2).fold((0., 0.), |(l, r), frame| {
                (l + frame[0].powi(2), r + frame[1].powi(2))
            })
        };
        let (ll, lr) = render(-1.);
        let (rl, rr) = render(1.);
        assert!(ll > rl * 1.10 && rr > lr * 1.10, "{ll} {lr} vs {rl} {rr}");
    }

    #[test]
    fn stage_auto_tracks_sound_direction_without_echo() {
        let engine = volume_boss_dsp_create();
        let packed_eq = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed_eq);
            volume_boss_dsp_set_boost(engine, 100);
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(12, 50, 50, 0x80));
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params_ex(true, true, 0.0, 0.0, 1.0, 1.0, 1.0),
            );
            volume_boss_dsp_set_stage_bands(engine, 0);
        }

        // Feed 900 Hz (Vocal) on RIGHT only, 4200 Hz (Inst) on LEFT only
        let mut block = [0.0_f32; 8192];
        for i in 0..4096 {
            let t = i as f32 / 48000.0;
            block[i * 2] = 0.35 * (2.0 * core::f32::consts::PI * 4200.0 * t).sin();
            block[i * 2 + 1] = 0.35 * (2.0 * core::f32::consts::PI * 900.0 * t).sin();
        }
        unsafe {
            volume_boss_dsp_process_f32(engine, block.as_mut_ptr(), block.len(), 2);
        }
        // A parallel test can publish a different scene to the process-wide UI.
        let detected = unsafe { (*(*engine).spatial_engine.get()).live_auto_bands() };
        assert!(
            detected.vocal.is_some_and(|(x, _)| x > 0.35),
            "Auto should track right-panned vocal: {:?}",
            detected.vocal
        );
        assert!(
            detected.inst.is_some_and(|(x, _)| x < -0.35),
            "Auto should track left-panned instrument/SFX: {:?}",
            detected.inst
        );

        // Verify strictly ZERO echo/reverb tail when Mode & Motion is OFF (stage_only = 0x80)
        unsafe {
            volume_boss_dsp_reset(engine);
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(8, 90, 50, 0x80));
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params_ex(true, false, -0.7, 0.5, 1.0, 1.0, 1.0),
            );
            volume_boss_dsp_set_stage_bands(
                engine,
                pack_stage_3d_bands(StageBandCoords {
                    bass: None,
                    vocal: Some((-0.7, 0.5)),
                    inst: None,
                    air: None,
                }),
            );
        }
        let mut impulse = vec![0.0_f32; 4096];
        impulse[0] = 0.8;
        impulse[1] = 0.8;
        unsafe {
            volume_boss_dsp_process_f32(engine, impulse.as_mut_ptr(), impulse.len(), 2);
        }
        // Beyond 15 ms (720 frames = 1440 samples), any echo/reverb tail would have nonzero energy.
        let tail_energy: f32 = impulse[1440..].iter().map(|s| s.abs()).sum();
        assert!(
            tail_energy < 1e-4,
            "Stage-only 3D black box must have zero echo/reverb tail: tail_energy={tail_energy}"
        );

        // When Mode & Motion IS enabled (0x00) alongside the 3D Stage black box, both affect the output
        let measure_combined_tail = |reverb: u8, depth: f32| -> f32 {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(0, reverb, 50, 0x01));
                volume_boss_dsp_set_stage_params(
                    engine,
                    pack_stage_3d_params_ex(true, false, -0.5, depth, 1.0, 1.0, 1.0),
                );
            }
            let mut buf = vec![0.0_f32; 4096];
            buf[0] = 0.8;
            buf[1] = 0.8;
            unsafe {
                volume_boss_dsp_process_f32(engine, buf.as_mut_ptr(), buf.len(), 2);
            }
            buf[1440..].iter().map(|s| s.abs()).sum()
        };
        let tail_front_low = measure_combined_tail(10, -0.8);
        let tail_back_high = measure_combined_tail(85, 0.8);
        assert!(
            tail_back_high > tail_front_low * 2.0 && tail_front_low > 1e-3,
            "Mode & Motion + Stage should combine interactively: front_low={tail_front_low}, back_high={tail_back_high}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn sound_3d_ext_custom_profile_and_elevation_pack_roundtrip() {
        let ext_auto = pack_sound_3d_ext(0, None, 50, None);
        assert_eq!(unpack_sound_3d_ext(ext_auto), (0, None, 50, None));
        let ext_man = pack_sound_3d_ext(82, Some(-65), 35, Some(75));
        assert_eq!(unpack_sound_3d_ext(ext_man), (82, Some(-65), 35, Some(75)));
        let ext_zero = pack_sound_3d_ext(1, Some(0), 100, Some(-100));
        assert_eq!(unpack_sound_3d_ext(ext_zero), (1, Some(0), 100, Some(-100)));

        let custom = Sound3dModeProfile {
            side_expansion: 1.95,
            wet_gain: 0.42,
            reverb_feedback: 0.91,
            reverb_damp: 0.22,
            sub_bass_gain: 1.55,
            vocal_focus_gain: 1.32,
            cross_bleed: 0.31,
            early_refl_gain: 0.37,
        };
        let (lo, hi) = pack_custom_3d_profile(custom);
        assert!(lo != 0 && hi != 0);
        let decoded = unpack_custom_3d_profile(lo, hi);
        assert!((decoded.side_expansion - custom.side_expansion).abs() < 0.015);
        assert!((decoded.wet_gain - custom.wet_gain).abs() < 0.01);
        assert!((decoded.reverb_feedback - custom.reverb_feedback).abs() < 0.01);
        assert!((decoded.reverb_damp - custom.reverb_damp).abs() < 0.01);
        assert!((decoded.sub_bass_gain - custom.sub_bass_gain).abs() < 0.015);
        assert!((decoded.vocal_focus_gain - custom.vocal_focus_gain).abs() < 0.015);
        assert!((decoded.cross_bleed - custom.cross_bleed).abs() < 0.008);
        assert!((decoded.early_refl_gain - custom.early_refl_gain).abs() < 0.008);

        // Minimal edge values never collide with (0, 0) unset sentinel
        let min_p = Sound3dModeProfile {
            side_expansion: 0.50,
            wet_gain: 0.00,
            reverb_feedback: 0.30,
            reverb_damp: 0.05,
            sub_bass_gain: 0.60,
            vocal_focus_gain: 0.70,
            cross_bleed: 0.02,
            early_refl_gain: 0.00,
        };
        let (mlo, mhi) = pack_custom_3d_profile(min_p);
        assert!(mlo != 0 && mhi != 0);
        assert_eq!(unpack_custom_3d_profile(0, 0), get_sound_3d_mode_profile(0));

        let elevs = StageBandElevs {
            bass: Some(-0.7),
            vocal: Some(0.14),
            inst: None,
            air: Some(0.85),
            global: Some(0.25),
        };
        let packed_el = pack_stage_3d_band_elevs(elevs);
        let unpacked_el = unpack_stage_3d_band_elevs(packed_el);
        assert!((unpacked_el.bass.unwrap() - (-0.7)).abs() < 0.16);
        assert!((unpacked_el.vocal.unwrap() - 0.14).abs() < 0.16);
        assert_eq!(unpacked_el.inst, None);
        assert!((unpacked_el.air.unwrap() - 0.85).abs() < 0.16);
        assert!((unpacked_el.global.unwrap() - 0.25).abs() < 0.02);
    }

    #[test]
    fn hrtf_elevation_and_room_size_and_custom_mode_modulate_audio() {
        let engine = volume_boss_dsp_create();
        let packed_eq = pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]);
        unsafe {
            volume_boss_dsp_set_eq(engine, packed_eq);
            volume_boss_dsp_set_boost(engine, 100);
        }

        // 1. Elevation Z (+100% overhead vs -100% floor) creates clear spectral HRTF difference
        let run_elev = |elev: i8| -> Vec<f32> {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(0, 1, 50));
                volume_boss_dsp_set_3d_ext(engine, pack_sound_3d_ext(50, Some(elev), 50, None));
                let mut warmup = [0.0_f32; 2048];
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);
                let mut buf = vec![0.0_f32; 1024];
                for i in 0..512 {
                    let t = i as f32 / 48000.0;
                    // Broadband 4.2kHz notch & 8.2kHz pinna ridge test signal
                    let s = 0.25 * (core::f32::consts::TAU * 4200.0 * t).sin()
                        + 0.25 * (core::f32::consts::TAU * 8200.0 * t).sin();
                    buf[i * 2] = s;
                    buf[i * 2 + 1] = s;
                }
                volume_boss_dsp_process_f32(engine, buf.as_mut_ptr(), buf.len(), 2);
                buf
            }
        };
        let high_z = run_elev(100);
        let low_z = run_elev(-100);
        let z_diff: f32 = high_z
            .iter()
            .zip(low_z.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(
            z_diff > 2.0,
            "Z elevation HRTF should differentiate overhead vs floor: {z_diff}"
        );

        // 2. Room Size (15% booth vs 100% hall) modulates reflection & reverb structure
        let run_room = |room_pct: u8| -> Vec<f32> {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(3, 75, 50));
                volume_boss_dsp_set_3d_ext(engine, pack_sound_3d_ext(room_pct, Some(0), 50, None));
                let mut warmup = [0.0_f32; 2048];
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);
                let mut impulse = vec![0.0_f32; 4096];
                impulse[0] = 0.8;
                impulse[1] = 0.8;
                volume_boss_dsp_process_f32(engine, impulse.as_mut_ptr(), impulse.len(), 2);
                impulse
            }
        };
        let small_room = run_room(15);
        let large_room = run_room(100);
        let room_diff: f32 = small_room
            .iter()
            .zip(large_room.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(
            room_diff > 0.2,
            "Room size should scale reflections/reverb delays: {room_diff}"
        );

        // 3. All new Motion modes (10..13) & Custom Profile (mode 27) produce valid distinct stereo output
        let dry_custom = Sound3dModeProfile {
            side_expansion: 0.65,
            wet_gain: 0.02,
            reverb_feedback: 0.35,
            reverb_damp: 0.80,
            sub_bass_gain: 0.70,
            vocal_focus_gain: 1.50,
            cross_bleed: 0.04,
            early_refl_gain: 0.02,
        };
        let wide_custom = Sound3dModeProfile {
            side_expansion: 2.10,
            wet_gain: 0.55,
            reverb_feedback: 0.94,
            reverb_damp: 0.12,
            sub_bass_gain: 1.65,
            vocal_focus_gain: 0.90,
            cross_bleed: 0.36,
            early_refl_gain: 0.45,
        };
        let eval_custom = |p: Sound3dModeProfile| -> Vec<f32> {
            let (lo, hi) = pack_custom_3d_profile(p);
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_custom_3d_profile(engine, lo, hi);
                volume_boss_dsp_set_3d_params(
                    engine,
                    pack_sound_3d_params_ex(SOUND_3D_CUSTOM_MODE, 0, 0, 10),
                );
                let mut warmup = [0.0_f32; 2048];
                volume_boss_dsp_process_f32(engine, warmup.as_mut_ptr(), warmup.len(), 2);
                let mut buf = vec![0.0_f32; 1024];
                for i in 0..512 {
                    let t = i as f32 / 48000.0;
                    buf[i * 2] = 0.3 * (core::f32::consts::TAU * 500.0 * t).sin()
                        + 0.2 * (core::f32::consts::TAU * 3200.0 * t).sin();
                    buf[i * 2 + 1] = 0.3 * (core::f32::consts::TAU * 500.0 * t).sin()
                        - 0.2 * (core::f32::consts::TAU * 3200.0 * t).sin();
                }
                volume_boss_dsp_process_f32(engine, buf.as_mut_ptr(), buf.len(), 2);
                buf
            }
        };
        let c1 = eval_custom(dry_custom);
        let c2 = eval_custom(wide_custom);
        let cdiff: f32 = c1.iter().zip(c2.iter()).map(|(a, b)| (a - b).abs()).sum();
        assert!(
            cdiff > 5.0,
            "Custom profile must shape live DSP output: {cdiff}"
        );
        assert!(
            c1.iter()
                .chain(c2.iter())
                .all(|s| s.is_finite() && s.abs() <= 1.0)
        );

        for m in 0..SPATIAL_MOTION_MODE_COUNT as u8 {
            unsafe {
                volume_boss_dsp_reset(engine);
                volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(21, 0, 0, m));
                let mut buf = vec![0.25_f32; 512];
                let rep = volume_boss_dsp_process_f32(engine, buf.as_mut_ptr(), buf.len(), 2);
                assert_eq!(rep.status, DSP_STATUS_OK);
                assert!(
                    buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0),
                    "motion {m} out of bounds"
                );
            }
        }

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn boost_raises_loudness_cleanly_without_suppression_or_bass_bloat() {
        let sr = 48_000.0_f32;
        let frames = 4800; // 100 ms
        let mut dry = vec![0.0_f32; frames * 2];
        for i in 0..frames {
            let t = i as f32 / sr;
            let bass = 0.25 * (core::f32::consts::TAU * 60.0 * t).sin();
            let vocal = 0.20 * (core::f32::consts::TAU * 1500.0 * t).sin();
            dry[i * 2] = bass + vocal;
            dry[i * 2 + 1] = bass + vocal;
        }

        let tone_amp = |buf: &[f32], freq_hz: f64| -> f32 {
            let mut sum_cos = 0.0_f64;
            let mut sum_sin = 0.0_f64;
            let start = frames / 2;
            let count = (frames - start) as f64;
            for i in start..frames {
                let phase = 2.0 * core::f64::consts::PI * freq_hz * (i as f64 / f64::from(sr));
                let s = f64::from(buf[i * 2]);
                sum_cos += s * phase.cos();
                sum_sin += s * phase.sin();
            }
            ((2.0 / count) * (sum_cos.hypot(sum_sin))) as f32
        };

        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_sample_rate(engine, sr);
            volume_boss_dsp_set_boost(engine, 200); // 2.0x linear headroom signal -> ~2x RMS
            volume_boss_dsp_reset(engine);
        }
        let mut boosted = dry.clone();
        let report =
            unsafe { volume_boss_dsp_process_f32(engine, boosted.as_mut_ptr(), boosted.len(), 2) };
        assert_eq!(report.status, DSP_STATUS_OK);

        let dry_vocal = tone_amp(&dry, 1500.0);
        let boosted_vocal = tone_amp(&boosted, 1500.0);
        let dry_bass = tone_amp(&dry, 60.0);
        let boosted_bass = tone_amp(&boosted, 60.0);
        let max_sample = boosted.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);

        // No compressor/limiter suppression: 200% doubles cleanly (~1.95x..2.0x) while staying <= 1.0
        assert!(
            boosted_vocal > dry_vocal * 1.90,
            "Vocal gain was suppressed: dry={dry_vocal}, boosted={boosted_vocal}"
        );
        assert!(
            boosted_bass > dry_bass * 1.90,
            "Bass gain was unexpectedly suppressed: dry={dry_bass}, boosted={boosted_bass}"
        );
        assert!(
            max_sample <= WINDOWS_LIMITER_CEILING,
            "Output exceeded DAC rail: max={max_sample}"
        );

        // 3D ON (Audiophile mode 20) + 150% boost must keep vocals prominent without heavy bass mud
        unsafe {
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]));
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params(20, 0, 0));
            volume_boss_dsp_set_boost(engine, 150);
            volume_boss_dsp_reset(engine);
        }
        let mut warm = vec![0.0_f32; 4096];
        unsafe {
            volume_boss_dsp_process_f32(engine, warm.as_mut_ptr(), warm.len(), 2);
        }
        let mut audio_3d = dry.clone();
        unsafe {
            volume_boss_dsp_process_f32(engine, audio_3d.as_mut_ptr(), audio_3d.len(), 2);
        }
        let vocal_3d = tone_amp(&audio_3d, 1500.0);
        let bass_3d = tone_amp(&audio_3d, 60.0);
        assert!(
            vocal_3d > dry_vocal * 1.35,
            "3D Audiophile @ 150% attenuated vocals too much: dry={dry_vocal}, 3d={vocal_3d}"
        );
        assert!(
            bass_3d / vocal_3d <= (dry_bass / dry_vocal) * 1.15,
            "3D Audiophile bloated bass over vocals: bass={bass_3d}, vocal={vocal_3d}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn hrir_7_1_renders_side_itd_head_shadow_and_front_vs_rear_pinna_cues() {
        let sr = 48_000.0_f32;
        let frames = 2048;
        let mut engine = Multichannel71BinauralEngine::default();

        // 1. Hard-left Side Surround (SL, ch=6, -100 deg): Left ear must lead and be much louder than Right ear
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        for i in 0..frames {
            let t = i as f32 / sr;
            let s = 0.5 * (core::f32::consts::TAU * 3200.0 * t).sin();
            let mut frame = [0.0_f32; NUM_7_1_CHANNELS];
            frame[binaural_hrir::CH_SL] = s;
            let (ol, or) = engine.process_frame_7_1(
                &frame,
                BinauralRenderParams {
                    sample_rate: sr,
                    profile: HrtfProfile::BalancedStudio,
                    room_scale: 1.0,
                    room_wet: 0.0,
                    bass_gain: 1.0,
                    vocal_gain: 1.0,
                    surround_gain: 1.0,
                },
            );
            if i >= 256 {
                sum_l += f64::from(ol * ol);
                sum_r += f64::from(or * or);
            }
        }
        assert!(
            sum_l > sum_r * 4.0,
            "Side-Left HRIR must produce strong contralateral head shadow: L={sum_l}, R={sum_r}"
        );

        // 2. Front Center (FC, 0 deg) vs Rear Surround (BL+BR, ±145 deg) at 3.2kHz+7.2kHz pinna bands
        let measure_7_1 = |ch_a: usize, ch_b: Option<usize>, freq_hz: f32| -> f64 {
            let mut e = Multichannel71BinauralEngine::default();
            let mut energy = 0.0_f64;
            for i in 0..frames {
                let t = i as f32 / sr;
                let s = 0.4 * (core::f32::consts::TAU * freq_hz * t).sin();
                let mut f = [0.0_f32; NUM_7_1_CHANNELS];
                f[ch_a] = s;
                if let Some(b) = ch_b {
                    f[b] = s;
                }
                let (ol, or) = e.process_frame_7_1(
                    &f,
                    BinauralRenderParams {
                        sample_rate: sr,
                        profile: HrtfProfile::FpsAcousticRadar,
                        room_scale: 1.0,
                        room_wet: 0.0,
                        bass_gain: 1.0,
                        vocal_gain: 1.0,
                        surround_gain: 1.0,
                    },
                );
                if i >= 256 {
                    energy += f64::from(ol * ol + or * or);
                }
            }
            energy
        };

        let front_7k = measure_7_1(binaural_hrir::CH_FL, Some(binaural_hrir::CH_FR), 7200.0);
        let rear_7k = measure_7_1(binaural_hrir::CH_BL, Some(binaural_hrir::CH_BR), 7200.0);
        assert!(
            front_7k > rear_7k * 2.2,
            "Rear pinna notch at 7.2kHz must distinctly attenuate rear over front: front={front_7k}, rear={rear_7k}"
        );
    }

    #[test]
    fn volume_boss_dsp_processes_7_1_discrete_to_binaural_stereo_and_zero_echo_radar() {
        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_sample_rate(engine, 48_000.0);
            volume_boss_dsp_set_boost(engine, 150);
            volume_boss_dsp_set_hrtf_profile(engine, HrtfProfile::FpsAcousticRadar as u32);
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]));
            // Mode 0 + stage_only zero-echo bit (0x80)
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(0, 0, 50, 0x80));
            volume_boss_dsp_reset(engine);
        }

        // Send discrete SR (+100 deg) impulse burst on block 1, then silence on block 2 to verify zero echo tail
        let frames = 256usize;
        let mut in_buf = vec![0.0_f32; frames * NUM_7_1_CHANNELS];
        for i in 0..frames {
            let t = i as f32 / 48_000.0;
            in_buf[i * NUM_7_1_CHANNELS + binaural_hrir::CH_SR] =
                0.35 * (core::f32::consts::TAU * 2500.0 * t).sin();
        }
        let mut out_stereo = vec![0.0_f32; frames * 2];
        let report = unsafe {
            volume_boss_dsp_process_7_1_to_stereo_f32(
                engine,
                in_buf.as_ptr(),
                in_buf.len(),
                out_stereo.as_mut_ptr(),
                out_stereo.len(),
            )
        };
        assert_eq!(report.status, DSP_STATUS_OK);
        let l_e: f32 = out_stereo.iter().step_by(2).map(|x| x * x).sum();
        let r_e: f32 = out_stereo.iter().skip(1).step_by(2).map(|x| x * x).sum();
        assert!(
            r_e > l_e * 3.0,
            "SR channel must image strongly right: L={l_e}, R={r_e}"
        );

        // Verify distinct HRTF profile ID stored via FFI
        assert_eq!(
            unsafe { volume_boss_dsp_hrtf_profile(engine) },
            HrtfProfile::FpsAcousticRadar as u32
        );

        // Verify Black Box Auto radar telemetry tracks Rear-Left (BL, ch=4) accurately in 7.1 mode
        unsafe {
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params_ex(true, true, 0.0, 0.0, 1.0, 1.0, 1.0),
            );
            volume_boss_dsp_reset(engine);
        }
        let bl_frames = 2048usize;
        let mut bl_in = vec![0.0_f32; bl_frames * NUM_7_1_CHANNELS];
        for i in 0..bl_frames {
            let t = i as f32 / 48_000.0;
            bl_in[i * NUM_7_1_CHANNELS + binaural_hrir::CH_BL] =
                0.5 * (core::f32::consts::TAU * 1200.0 * t).sin();
        }
        let mut bl_out = vec![0.0_f32; bl_frames * 2];
        unsafe {
            volume_boss_dsp_process_7_1_to_stereo_f32(
                engine,
                bl_in.as_ptr(),
                bl_in.len(),
                bl_out.as_mut_ptr(),
                bl_out.len(),
            );
        }
        let bands = live_stage_auto_bands();
        let inst = bands
            .inst
            .expect("7.1 Auto radar must detect Rear-Left Surround");
        assert!(
            inst.0 < -0.5 && inst.1 > 0.4,
            "Expected rear-left radar dot, got {inst:?}"
        );

        // Stereo 2.0 stream inside 7.1 container (e.g. YouTube Dolby/3D) must upmix across surround
        // & rear HRIR channels, engage Motion orbit, and still maintain zero-echo when stage_only.
        unsafe {
            volume_boss_dsp_reset(engine);
            volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.0; EQ_BAND_COUNT]));
            volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(1, 50, 80, 0x02));
            volume_boss_dsp_set_stage_params(
                engine,
                pack_stage_3d_params_ex(true, true, 0.0, 0.0, 1.0, 1.0, 1.0),
            );
        }
        let st_frames = 4096usize;
        let mut st_in = vec![0.0_f32; st_frames * NUM_7_1_CHANNELS];
        for i in 0..st_frames {
            let t = i as f32 / 48_000.0;
            let s_l = 0.35 * (core::f32::consts::TAU * 900.0 * t).sin();
            let s_r = 0.35 * (core::f32::consts::TAU * 2800.0 * t).sin();
            st_in[i * NUM_7_1_CHANNELS + binaural_hrir::CH_FL] = s_l;
            st_in[i * NUM_7_1_CHANNELS + binaural_hrir::CH_FR] = s_r;
        }
        let mut st_out = vec![0.0_f32; st_frames * 2];
        unsafe {
            volume_boss_dsp_process_7_1_to_stereo_f32(
                engine,
                st_in.as_ptr(),
                st_in.len(),
                st_out.as_mut_ptr(),
                st_out.len(),
            );
        }
        let cross_diff: f32 = st_in
            .as_chunks::<NUM_7_1_CHANNELS>()
            .0
            .iter()
            .zip(st_out.as_chunks::<2>().0.iter())
            .skip(512)
            .map(|(inp, out)| (inp[0] - out[0]).abs() + (inp[1] - out[1]).abs())
            .sum();
        assert!(
            cross_diff > 50.0,
            "2.0-in-7.1 must actively synthesize surround/HRIR stage, diff={cross_diff}"
        );
        let st_bands = live_stage_auto_bands();
        assert!(
            st_bands.vocal.is_some() || st_bands.inst.is_some(),
            "2.0-in-7.1 stereo should drive live radar dots too: {st_bands:?}"
        );

        unsafe { volume_boss_dsp_destroy(engine) };
    }

    #[test]
    fn linear_boost_does_not_add_brick_wall_high_frequency_aliasing() {
        let sr = 48_000.0_f32;
        let frames = 2048usize;
        let mut dry = Vec::with_capacity(frames * 2);
        let mut hard_clipped = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = 0.72 * (core::f32::consts::TAU * 1000.0 * i as f32 / sr).sin();
            dry.push(s);
            dry.push(s);
            let hc = (s * 2.0).clamp(-BOOST_LIMITER_CEILING, BOOST_LIMITER_CEILING);
            hard_clipped.push(hc);
            hard_clipped.push(hc);
        }

        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_sample_rate(engine, sr);
            volume_boss_dsp_set_boost(engine, 200);
            volume_boss_dsp_reset(engine);
            let report = volume_boss_dsp_process_f32(engine, dry.as_mut_ptr(), dry.len(), 2);
            assert_eq!(report.status, DSP_STATUS_OK);
            volume_boss_dsp_destroy(engine);
        }

        // Measure 2nd-derivative roughness (high-frequency screech/harmonic energy) on L channel
        let roughness = |buf: &[f32]| -> f64 {
            let mono: Vec<f32> = buf.iter().step_by(2).copied().collect();
            mono.windows(3)
                .skip(16)
                .map(|w| {
                    let d2 = f64::from(w[2]) - 2.0 * f64::from(w[1]) + f64::from(w[0]);
                    d2 * d2
                })
                .sum()
        };
        let linear_rough = roughness(&dry);
        let hard_rough = roughness(&hard_clipped);
        assert!(
            linear_rough < hard_rough * 0.80,
            "linear gain added more roughness than hard clipping: linear={linear_rough}, hard={hard_rough}"
        );
        assert!(dry.iter().any(|s| s.abs() > BOOST_LIMITER_CEILING));
    }

    #[test]
    fn boost_limiter_switch_toggles_between_raw_uncapped_gain_and_soft_ceiling() {
        let sr = 48_000.0_f32;
        let mut raw_buf = vec![0.5_f32; 512];
        let mut limited_buf = vec![0.5_f32; 512];
        let mut quiet_limited_buf = vec![0.05_f32; 512];

        let engine = volume_boss_dsp_create();
        unsafe {
            volume_boss_dsp_set_sample_rate(engine, sr);
            volume_boss_dsp_set_boost(engine, 400);
            volume_boss_dsp_reset(engine);

            // Default / Calibrate OFF: raw linear overdrive with zero ceiling compression
            volume_boss_dsp_set_boost_limiter(engine, false);
            let raw_report =
                volume_boss_dsp_process_f32(engine, raw_buf.as_mut_ptr(), raw_buf.len(), 2);
            assert_eq!(raw_report.status, DSP_STATUS_OK);
            assert!((raw_report.peak - 2.0).abs() < 0.01);

            // Calibrate ON: smooth peak limiter caps loud peaks <= BOOST_LIMITER_CEILING,
            // while quiet signals stay purely linear (0.05 * 4.0 = 0.20).
            volume_boss_dsp_set_boost_limiter(engine, true);
            let lim_report =
                volume_boss_dsp_process_f32(engine, limited_buf.as_mut_ptr(), limited_buf.len(), 2);
            assert_eq!(lim_report.status, DSP_STATUS_OK);
            assert!(lim_report.peak <= BOOST_LIMITER_CEILING + 1e-5);

            let quiet_report = volume_boss_dsp_process_f32(
                engine,
                quiet_limited_buf.as_mut_ptr(),
                quiet_limited_buf.len(),
                2,
            );
            assert_eq!(quiet_report.status, DSP_STATUS_OK);
            assert!((quiet_report.peak - 0.20).abs() < 0.01);

            // Calibrate OFF (LoudnessOverdrive): raises RMS density while staying < 1.0
            // so Windows CAudioLimiter never ducks overall loudness.
            volume_boss_dsp_set_boost_mode(engine, BOOST_OUTPUT_MODE_LOUDNESS_OVERDRIVE);
            let mut od_buf = vec![0.25_f32; 512];
            let od_report =
                volume_boss_dsp_process_f32(engine, od_buf.as_mut_ptr(), od_buf.len(), 2);
            assert_eq!(od_report.status, DSP_STATUS_OK);
            assert!(od_report.peak <= 0.998 + 1e-5 && od_report.peak > 0.80);

            volume_boss_dsp_destroy(engine);
        }
    }
}

#[test]
fn high_shelf_preserves_dc_and_reaches_requested_nyquist_gain() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for db in [-6.0, -2.8, 1.5, 6.0] {
            let c = BiquadCoeffs::high_shelf(5800.0, rate, db);
            let dc = (c.b0 + c.b1 + c.b2) / (1.0 + c.a1 + c.a2);
            let high = (c.b0 - c.b1 + c.b2) / (1.0 - c.a1 + c.a2);
            assert!((dc - 1.0).abs() < 0.0001);
            assert!((high - 10.0_f32.powf(db / 20.0)).abs() < 0.0001);
        }
    }
}
pub mod vtos;

impl VolumeBossDsp {
    /// Audio-thread only. Relative to the current profile, in percent.
    pub fn tune_headphones(&mut self, head: i8, pinna: i8) {
        let tuning = [head.clamp(-20, 20), pinna.clamp(-30, 30)];
        let spatial = self.spatial_engine.get_mut();
        if spatial.hrtf_tuning != tuning {
            spatial.hrtf_tuning = tuning;
            spatial.cached_stereo_hrtf_key = u64::MAX;
        }
        self.hrir_7_1.get_mut().tune(tuning);
    }
}
