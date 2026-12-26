use std::fs::OpenOptions;
use std::io;
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use memmap2::{MmapMut, MmapOptions};

const CONTROL_MAGIC: u32 = 0x5642_4F53;
const CONTROL_ABI: u32 = 8;
const MAX_BOOST_PERCENT: i32 = volume_boss_dsp::MAX_BOOST_PERCENT as i32;

pub const AUDIOPHILE_FLAG_ENABLED: u32 = 1 << 0;
pub const AUDIOPHILE_FLAG_BYPASS_AB: u32 = 1 << 1;
pub const AUDIOPHILE_FLAG_LOUDNESS_MATCH_AB: u32 = 1 << 2;
pub const AUDIOPHILE_FLAG_RAW_APO_BYPASS: u32 = 1 << 3;
pub const AUDIOPHILE_FLAG_DECLIP: u32 = 1 << 4;
pub const AUDIOPHILE_FLAG_ARTIFACT_CLEAN: u32 = 1 << 5;
pub const AUDIOPHILE_FLAG_OVERSAMPLE_2X: u32 = 1 << 6;
pub const AUDIOPHILE_BOOST_MODE_SHIFT: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudiophileControlSettings {
    pub enabled: bool,
    pub bypass_ab: bool,
    pub loudness_match_ab: bool,
    pub raw_apo_bypass: bool,
    pub declip_enabled: bool,
    pub artifact_clean_enabled: bool,
    pub oversample_2x: bool,
    /// RAW (0) and explicit Clean (3). Old 1/2 values never select a live effect.
    pub boost_mode: u8,
    pub neural_mode: u8, // 0 = Auto, 1 = PureDsp, 2 = Required
    pub vocal_clarity_pct: u8,
    pub transient_pct: u8,
    pub bwe_pct: u8,
}

impl Default for AudiophileControlSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            bypass_ab: false,
            loudness_match_ab: false,
            // Shared-mode WASAPI is the stable default. RAW bypass is an explicit
            // diagnostic/advanced opt-in because some hardware drivers produce
            // crackling when their APO chain is bypassed.
            raw_apo_bypass: false,
            declip_enabled: true,
            artifact_clean_enabled: true,
            oversample_2x: false,
            boost_mode: 0,
            neural_mode: 1,
            vocal_clarity_pct: 0,
            transient_pct: 0,
            bwe_pct: 0,
        }
    }
}

impl AudiophileControlSettings {
    /// Apply the same live output policy on startup and after every switch change.
    pub fn set_live_output(&mut self, enabled: bool, clean: bool) {
        self.enabled = enabled;
        self.bypass_ab = false;
        self.loudness_match_ab = false;
        self.raw_apo_bypass = false;
        self.declip_enabled = true;
        self.artifact_clean_enabled = true;
        self.oversample_2x = false;
        self.boost_mode = if clean { volume_tools_router::LIVE_CLEAN_MODE as u8 } else { 0 };
    }

    pub fn clean_output(&self) -> bool {
        self.boost_mode == volume_tools_router::LIVE_CLEAN_MODE as u8
    }

    pub fn pack(self) -> u32 {
        let mut bits = 0_u32;
        if self.enabled {
            bits |= AUDIOPHILE_FLAG_ENABLED;
        }
        if self.bypass_ab {
            bits |= AUDIOPHILE_FLAG_BYPASS_AB;
        }
        if self.loudness_match_ab {
            bits |= AUDIOPHILE_FLAG_LOUDNESS_MATCH_AB;
        }
        if self.raw_apo_bypass {
            bits |= AUDIOPHILE_FLAG_RAW_APO_BYPASS;
        }
        if self.declip_enabled {
            bits |= AUDIOPHILE_FLAG_DECLIP;
        }
        if self.artifact_clean_enabled {
            bits |= AUDIOPHILE_FLAG_ARTIFACT_CLEAN;
        }
        if self.oversample_2x {
            bits |= AUDIOPHILE_FLAG_OVERSAMPLE_2X;
        }
        bits |= u32::from(self.boost_mode & 3) << AUDIOPHILE_BOOST_MODE_SHIFT;
        bits |= u32::from(self.neural_mode.min(2)) << 7;
        bits |= u32::from(self.vocal_clarity_pct.min(100)) << 9;
        bits |= u32::from(self.transient_pct.min(100)) << 16;
        bits |= u32::from(self.bwe_pct.min(100)) << 23;
        bits
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn unpack(bits: u32) -> Self {
        Self {
            enabled: (bits & AUDIOPHILE_FLAG_ENABLED) != 0,
            bypass_ab: (bits & AUDIOPHILE_FLAG_BYPASS_AB) != 0,
            loudness_match_ab: (bits & AUDIOPHILE_FLAG_LOUDNESS_MATCH_AB) != 0,
            raw_apo_bypass: (bits & AUDIOPHILE_FLAG_RAW_APO_BYPASS) != 0,
            declip_enabled: (bits & AUDIOPHILE_FLAG_DECLIP) != 0,
            artifact_clean_enabled: (bits & AUDIOPHILE_FLAG_ARTIFACT_CLEAN) != 0,
            oversample_2x: (bits & AUDIOPHILE_FLAG_OVERSAMPLE_2X) != 0,
            boost_mode: (bits >> AUDIOPHILE_BOOST_MODE_SHIFT) as u8,
            neural_mode: ((bits >> 7) & 0x3) as u8,
            vocal_clarity_pct: (((bits >> 9) & 0x7f) as u8).min(100),
            transient_pct: (((bits >> 16) & 0x7f) as u8).min(100),
            bwe_pct: (((bits >> 23) & 0x7f) as u8).min(100),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudiophileTelemetry {
    pub active: bool,
    pub cutoff_hz: u16,
    pub content_kind: u8, // 0 = Music, 1 = Speech, 2 = Game/Cinema
    pub full_bandwidth: bool,
    pub brickwalled: bool,
    pub neural_active: bool,
    pub output_lufs: f32,
    pub input_lufs: f32,
    pub repaired_clip_runs: u32,
}

impl AudiophileTelemetry {
    pub fn unpack(packed: u64) -> Self {
        let active = ((packed >> 21) & 1) != 0;
        let out_tenths = ((packed >> 22) & 0x3ff) as f32;
        let in_tenths = ((packed >> 32) & 0x3ff) as f32;
        Self {
            active,
            cutoff_hz: (packed & 0xffff) as u16,
            content_kind: ((packed >> 16) & 0x3) as u8,
            full_bandwidth: ((packed >> 18) & 1) != 0,
            brickwalled: ((packed >> 19) & 1) != 0,
            neural_active: ((packed >> 20) & 1) != 0,
            output_lufs: -out_tenths * 0.1,
            input_lufs: -in_tenths * 0.1,
            repaired_clip_runs: ((packed >> 42) & 0x3f_ffff) as u32,
        }
    }
}

#[repr(C)]
struct ControlBlock {
    magic: u32,
    abi_version: u32,
    boost_percent: AtomicI32,
    processing_mode_state: AtomicU32,
    processed_blocks: AtomicI64,
    mask_percent: AtomicU32,
    sound_3d_params: AtomicU32,
    stage_params: AtomicU32,
    stage_bands: AtomicU32,
    sound_3d_ext: AtomicU32,
    custom_profile_lo: AtomicU32,
    custom_profile_hi: AtomicU32,
    stage_band_elevs: AtomicU32,
    hrtf_profile: AtomicU32,
    audiophile_params: AtomicU32,
    clipped_samples: AtomicU64,
    output_peak_bits: AtomicU32,
    sample_rate_hz: AtomicU32,
    channel_layout: AtomicU32,
    reserved_v8: AtomicU32, // Keep the shared memory layout stable.
    audiophile_telemetry: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DirectDriveTelemetry {
    pub meter: volume_tools_router::MeterReading,
    pub boost_hundredths: u16,
    pub peak: f32,
    pub clipped_samples: u64,
    pub sample_rate_hz: u32,
    pub capture_channels: u16,
    pub render_channels: u16,
    pub processed_blocks: i64,
    pub sound_3d_active: bool,
    pub audiophile: AudiophileTelemetry,
}

struct Mapping {
    view: MmapMut,
}

impl Mapping {
    fn open() -> io::Result<Self> {
        use std::os::windows::fs::OpenOptionsExt;

        // Match Win32 FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE so concurrent
        // engine readers/writers in the audio service never fail with sharing violations.
        const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_ALL)
            .open(control_file_path()?)?;
        if file.metadata()?.len() < size_of::<ControlBlock>() as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Volume Tools control file is too small",
            ));
        }
        let view = unsafe {
            MmapOptions::new()
                .len(size_of::<ControlBlock>())
                .map_mut(&file)?
        };
        Ok(Self { view })
    }

    fn control(&self) -> &ControlBlock {
        unsafe { &*self.view.as_ptr().cast::<ControlBlock>() }
    }
}

fn control_file_path() -> io::Result<PathBuf> {
    let program_data = std::env::var_os("PROGRAMDATA")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "PROGRAMDATA is not defined"))?;
    Ok(PathBuf::from(program_data)
        .join("Volume Tools")
        .join("control.v3.bin"))
}

#[derive(Default)]
pub struct EngineControl {
    mapping: Option<Mapping>,
    last_open_failure: Option<Instant>,
}

impl EngineControl {
    fn open_control_with_backoff(&mut self, backoff: Duration) -> Result<&ControlBlock, String> {
        if self.mapping.is_none() {
            if let Some(failed_at) = self.last_open_failure
                && failed_at.elapsed() < backoff
            {
                return Err("Audio router not ready (backoff).".to_owned());
            }
            match Mapping::open() {
                Ok(mapping) => {
                    self.last_open_failure = None;
                    self.mapping = Some(mapping);
                }
                Err(error) => {
                    self.last_open_failure = Some(Instant::now());
                    return Err(format!(
                        "Audio router not ready ({error}). Reinstall and reboot."
                    ));
                }
            }
        }
        let abi_ok = {
            let Some(mapping) = self.mapping.as_ref() else {
                return Err("Audio router mapping unavailable.".to_owned());
            };
            let control = mapping.control();
            control.magic == CONTROL_MAGIC && control.abi_version == CONTROL_ABI
        };
        if !abi_ok {
            self.mapping = None;
            self.last_open_failure = Some(Instant::now());
            return Err("Control block ABI mismatch. Reinstall and reboot.".to_owned());
        }
        Ok(self
            .mapping
            .as_ref()
            .expect("mapping checked immediately above")
            .control())
    }

    fn open_control(&mut self) -> Result<&ControlBlock, String> {
        self.open_control_with_backoff(Duration::from_millis(150))
    }

    pub fn set_boost(&mut self, percent: u16) -> Result<(), String> {
        let control = self.open_control()?;
        control.boost_percent.store(
            i32::from(percent).clamp(0, MAX_BOOST_PERCENT),
            Ordering::Release,
        );
        Ok(())
    }

    pub fn set_eq(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control
            .processing_mode_state
            .store(packed, Ordering::Release);
        Ok(())
    }

    pub fn set_3d_params(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.sound_3d_params.store(packed, Ordering::Release);
        Ok(())
    }

    pub fn set_3d_ext(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.sound_3d_ext.store(packed, Ordering::Release);
        Ok(())
    }

    pub fn set_custom_3d_profile(&mut self, lo: u32, hi: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.custom_profile_lo.store(lo, Ordering::Release);
        control.custom_profile_hi.store(hi, Ordering::Release);
        Ok(())
    }

    pub fn set_stage_params(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.stage_params.store(packed, Ordering::Release);
        Ok(())
    }

    pub fn set_stage_bands(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.stage_bands.store(packed, Ordering::Release);
        Ok(())
    }

    pub fn set_stage_band_elevs(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.stage_band_elevs.store(packed, Ordering::Release);
        Ok(())
    }

    pub fn set_hrtf_profile(&mut self, profile_id: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.hrtf_profile.store(
            profile_id.min((volume_boss_dsp::HRTF_PROFILE_COUNT - 1) as u32),
            Ordering::Release,
        );
        Ok(())
    }

    pub fn set_mask_percent(&mut self, percent: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control
            .mask_percent
            .store(percent.min(100), Ordering::Release);
        Ok(())
    }

    pub fn set_audiophile_params(&mut self, packed: u32) -> Result<(), String> {
        let control = self.open_control()?;
        control.audiophile_params.store(packed, Ordering::Release);
        Ok(())
    }

    // Do this once before the router starts. A device handoff during the
    // session must keep effects explicitly selected by the user.
    pub fn reset_session() {
        Self::reset_controls(true);
    }

    /// Immediately resets audio engine boost gain to 100% (unity) from any thread without locking,
    /// used on hardware device plug/unplug events before the worker finishes re-attaching.
    pub fn force_unity_boost() {
        Self::reset_controls(false);
    }

    fn reset_controls(new_session: bool) {
        let Ok(mapping) = Mapping::open() else {
            return;
        };
        let control = mapping.control();
        if control.magic == CONTROL_MAGIC && control.abi_version == CONTROL_ABI {
            control.boost_percent.store(100, Ordering::Release);
            control.mask_percent.store(0, Ordering::Release);
            if new_session {
                control.processing_mode_state.store(0, Ordering::Release);
                control.audiophile_params.store(0, Ordering::Release);
                control.stage_params.store(0, Ordering::Release);
            }
        }
    }

    /// Number of audio blocks the engine has processed inside Windows audio.
    /// If this stays the same while sound is playing, Windows is not running the engine.
    #[allow(dead_code)]
    pub fn processed_blocks(&mut self) -> Option<i64> {
        let control = self
            .open_control_with_backoff(Duration::from_secs(1))
            .ok()?;
        Some(control.processed_blocks.load(Ordering::Acquire))
    }

    pub fn direct_drive_telemetry(&mut self) -> Option<DirectDriveTelemetry> {
        let control = self
            .open_control_with_backoff(Duration::from_secs(1))
            .ok()?;
        let channels = control.channel_layout.load(Ordering::Acquire);
        let processing_mode = control.processing_mode_state.load(Ordering::Acquire);
        // The shared peak alone has no gain tag. Consume the in-process snapshot
        // instead so a previous gain cannot be attributed to the new level.
        let meter = volume_tools_router::take_meter();
        control.output_peak_bits.swap(0, Ordering::AcqRel);
        let peak = meter.output;
        let audiophile =
            AudiophileTelemetry::unpack(control.audiophile_telemetry.load(Ordering::Acquire));
        Some(DirectDriveTelemetry {
            meter,
            boost_hundredths: if meter.samples > 0 { meter.gain } else {
                control.boost_percent.load(Ordering::Acquire).clamp(0, MAX_BOOST_PERCENT) as u16
            },
            peak: if peak.is_finite() { peak.max(0.0) } else { 0.0 },
            clipped_samples: control.clipped_samples.load(Ordering::Acquire),
            sample_rate_hz: control.sample_rate_hz.load(Ordering::Acquire),
            capture_channels: (channels & 0xffff) as u16,
            render_channels: (channels >> 16) as u16,
            processed_blocks: control.processed_blocks.load(Ordering::Acquire),
            sound_3d_active: (processing_mode & volume_boss_dsp::SOUND_3D_FLAG_ENABLED) != 0,
            audiophile,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_block_matches_native_layout() {
        assert_eq!(size_of::<ControlBlock>(), 96);
        assert_eq!(std::mem::align_of::<ControlBlock>(), 8);
    }

    #[test]
    fn channel_layout_decodes_capture_and_render_counts() {
        let packed = u32::from(8_u16) | (u32::from(2_u16) << 16);
        assert_eq!((packed & 0xffff) as u16, 8);
        assert_eq!((packed >> 16) as u16, 2);
    }

    #[test]
    fn sound_3d_flag_decodes_from_processing_state() {
        let state_on = std::hint::black_box(volume_boss_dsp::SOUND_3D_FLAG_ENABLED);
        let state_off = std::hint::black_box(0_u32);
        assert_ne!(state_on & volume_boss_dsp::SOUND_3D_FLAG_ENABLED, 0);
        assert_eq!(state_off & volume_boss_dsp::SOUND_3D_FLAG_ENABLED, 0);
    }

    #[test]
    fn audiophile_settings_pack_roundtrip() {
        let cfg = AudiophileControlSettings {
            enabled: true,
            bypass_ab: true,
            loudness_match_ab: true,
            raw_apo_bypass: true,
            declip_enabled: true,
            artifact_clean_enabled: false,
            oversample_2x: true,
            boost_mode: 2,
            neural_mode: 2,
            vocal_clarity_pct: 65,
            transient_pct: 40,
            bwe_pct: 85,
        };
        assert_eq!(AudiophileControlSettings::unpack(cfg.pack()), cfg);
    }

    #[test]
    fn live_amp_switch_discards_stale_output_modes_and_keeps_raw_gain() {
        let mut cfg = AudiophileControlSettings::default();
        for (mode, enabled) in [(1, true), (2, false), (0, true)] {
            cfg.boost_mode = mode;
            cfg.loudness_match_ab = true;
            cfg.set_live_output(enabled, false);
            let packed = cfg.pack();
            assert_eq!(packed >> AUDIOPHILE_BOOST_MODE_SHIFT, volume_boss_dsp::BOOST_OUTPUT_MODE_RAW);
            assert_eq!(AudiophileControlSettings::unpack(packed).enabled, enabled);
            assert_eq!(packed & AUDIOPHILE_FLAG_LOUDNESS_MATCH_AB, 0);
        }
    }

    #[test]
    fn clean_mode_is_independent_of_amp_and_preserves_the_studio_controls() {
        let mut cfg = AudiophileControlSettings { bwe_pct: 91, ..Default::default() };
        for enabled in [true, false] {
            for clean in [true, false] {
                cfg.set_live_output(enabled, clean);
                let restored = AudiophileControlSettings::unpack(cfg.pack());
                assert_eq!((restored.enabled, restored.clean_output()), (enabled, clean));
                assert_eq!(restored.bwe_pct, 91);
                assert!(!restored.raw_apo_bypass);
            }
        }
    }

    #[test]
    fn audiophile_defaults_use_only_the_built_in_rust_engine() {
        let cfg = AudiophileControlSettings::default();
        assert!(!cfg.raw_apo_bypass);
        assert_eq!(cfg.neural_mode, 1);
    }
}
