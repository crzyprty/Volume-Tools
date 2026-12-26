use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use memmap2::{MmapMut, MmapOptions};
use wasapi::{
    AudioClient, Device, DeviceEnumerator, Direction, Role, SampleType, StreamMode, WaveFormat,
    initialize_mta,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoUninitialize};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, OpenEventW, OpenMutexW, OpenProcess, PROCESS_SYNCHRONIZE,
    ResetEvent, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject,
};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR};

use crate::RouterDsp;

#[path = "diagnostics.rs"]
pub mod diagnostics;
use crate::driver::{self, Adapter};

const CONTROL_MAGIC: u32 = 0x5642_4F53;
const CONTROL_ABI: u32 = 8;
const CHANNELS: u32 = 2;
const SAMPLE_RATE: u32 = 48_000;
const BYTES_PER_FRAME: usize = 8;
const ROUTER_STOP_EVENT_NAME: PCWSTR = windows::core::w!("Local\\VolumeTools.Router.Stop.v1");

// Buffer changes take effect on the next WASAPI reopen.
static NATIVE_LATENCY: AtomicBool = AtomicBool::new(true);

pub fn native_latency() -> bool { NATIVE_LATENCY.load(Ordering::Relaxed) }
pub fn set_native_latency(enabled:bool) { NATIVE_LATENCY.store(enabled, Ordering::Relaxed); }
pub(super) fn buffer_hns(native: bool) -> i64 { if native { 200_000 } else { 800_000 } }

// Only an explicit Clean request survives a reconnect. Values 1 and 2
// belonged to older output modes and must never restore extended gain.
fn studio_params(requested: u32) -> u32 {
    if requested >> 30 == 3 { requested } else { requested & 0x3fff_ffff }
}

/// Preserve both explicit 6-band EQ and 3D enable flags on the live route.
#[inline]
fn live_processing_state(requested: u32) -> u32 {
    requested
}

// Zero is a valid choice: Default room, automatic reverb and no motion.
// Preserve the user's choice rather than silently selecting Binaural 8D.
fn live_safe_3d_params(requested: u32) -> u32 {
    let (mode, reverb, intensity, motion) = volume_boss_dsp::unpack_sound_3d_params_ex(requested);
    if motion & 0x80 != 0 {
        volume_boss_dsp::pack_sound_3d_params_ex(mode, 0, intensity, 0x80)
    } else if motion & volume_boss_dsp::ROOM_OFF != 0 {
        volume_boss_dsp::pack_sound_3d_params_ex(0, 0, intensity, motion)
    } else {
        volume_boss_dsp::pack_sound_3d_params_ex(mode, reverb.min(100), intensity, motion)
    }
}

pub(crate) struct ComGuard(bool);

impl ComGuard {
    pub(crate) fn enter() -> Result<Self, String> {
        let result = initialize_mta();
        if result.is_err() && result != windows::Win32::Foundation::RPC_E_CHANGED_MODE {
            return Err(format!("COM initialization failed: {result}"));
        }
        Ok(Self(result.is_ok()))
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

struct RouterStopEvent<'a> {
    event: HANDLE,
    owner: Option<HANDLE>,
    stopping: &'a AtomicBool,
}

impl<'a> RouterStopEvent<'a> {
    fn create(stopping: &'a AtomicBool) -> Result<Self, String> {
        let event = unsafe { CreateEventW(None, true, false, ROUTER_STOP_EVENT_NAME) }
            .map_err(|error| format!("router stop event creation failed: {error}"))?;
        if !stopping.load(Ordering::Acquire) {
            let _ = unsafe { ResetEvent(event) };
        }
        let mut guard = Self {
            event,
            owner: None,
            stopping,
        };
        if let Ok(value) = std::env::var("VOLUME_TOOLS_EXCLUDE_PROCESS_ID") {
            let pid = value
                .parse::<u32>()
                .map_err(|_| "invalid owner process ID")?;
            guard.owner = Some(
                unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }
                    .map_err(|error| format!("router owner process is unavailable: {error}"))?,
            );
        }
        Ok(guard)
    }

    fn is_signaled(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
            || (unsafe { WaitForSingleObject(self.event, 0) }) == WAIT_OBJECT_0
            || self
                .owner
                .is_some_and(|owner| unsafe { WaitForSingleObject(owner, 0) } == WAIT_OBJECT_0)
    }

    fn wait_stop(&self, duration: Duration) {
        let deadline = Instant::now() + duration;
        while !self.is_signaled() {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let step_ms = remaining.as_millis().min(25) as u32;
            if unsafe { WaitForSingleObject(self.event, step_ms.max(1)) } == WAIT_OBJECT_0 {
                break;
            }
        }
    }
}

impl Drop for RouterStopEvent<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.event);
        }
        if let Some(owner) = self.owner {
            unsafe {
                let _ = CloseHandle(owner);
            }
        }
    }
}

pub fn request_router_shutdown() -> Result<(), String> {
    let Ok(event) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, ROUTER_STOP_EVENT_NAME) })
    else {
        return Ok(());
    };
    let result = unsafe { SetEvent(event) }
        .map_err(|error| format!("router shutdown signal failed: {error}"));
    unsafe {
        let _ = CloseHandle(event);
    }
    result?;
    // The old process must release its single-instance lock before a new one starts.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match unsafe {
            OpenMutexW(
                SYNCHRONIZATION_SYNCHRONIZE,
                false,
                windows::core::w!("Local\\VolumeTools.Router.v1"),
            )
        } {
            Ok(lock) => unsafe {
                let _ = CloseHandle(lock);
            },
            Err(error) if error.code() == HRESULT::from_win32(2) => return Ok(()),
            Err(error) => return Err(format!("router shutdown verification failed: {error}")),
        }
        if Instant::now() >= deadline {
            return Err("router shutdown timed out".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Exercise the actual capture API without playing or storing any audio.
pub fn check_application_capture(physical_output: bool, virtual_7_1: bool) -> Result<(), String> {
    let _com = ComGuard::enter()?;
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    let format = WaveFormat::new(
        32,
        32,
        SampleType::Float,
        SAMPLE_RATE as usize,
        if virtual_7_1 { 8 } else { CHANNELS as usize },
        virtual_7_1.then_some(super::CHANNEL_MASK_7_1),
    );
    let client = if physical_output {
        let mut c = enumerator
            .get_device(&auto_physical_endpoint_id()?)
            .map_err(|error| error.to_string())?
            .get_iaudioclient()
            .map_err(|error| error.to_string())?;
        c.initialize_client(
            &format,
            Direction::Capture,
            StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 200_000,
            },
            None,
        )
        .map_err(|error| error.to_string())?;
        c
    } else if virtual_7_1 {
        let mut client = AudioClient::new_application_loopback_client(std::process::id(), false)
            .map_err(|error| error.to_string())?;
        client
            .initialize_client(
                &format,
                Direction::Capture,
                StreamMode::EventsShared {
                    autoconvert: false,
                    buffer_duration_hns: 200_000,
                },
                None,
            )
            .map_err(|error| error.to_string())?;
        client
    } else {
        open_loopback_capture_client(&enumerator, None, std::process::id(), &format)?.client
    };
    let event = client.set_get_eventhandle().ok();
    let capture = client
        .get_audiocaptureclient()
        .map_err(|error| error.to_string())?;
    client.start_stream().map_err(|error| error.to_string())?;
    let mut bytes = VecDeque::new();
    let start = Instant::now();
    let mut count = 0usize;
    let mut energy = 0.0f64;
    let mut peak = 0.0f32;
    while start.elapsed() < Duration::from_secs(2) {
        if let Some(ref ev) = event {
            let _ = ev.wait_for_event(20);
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
        while capture
            .get_next_packet_size()
            .map_err(|error| error.to_string())?
            .unwrap_or(0)
            > 0
        {
            capture
                .read_from_device_to_deque(&mut bytes)
                .map_err(|error| error.to_string())?;
        }
        for sample in bytes.make_contiguous().as_chunks::<4>().0 {
            let value = f32::from_le_bytes(*sample);
            if !value.is_finite() {
                return Err("non-finite capture sample".into());
            }
            count += 1;
            energy += f64::from(value).powi(2);
            peak = peak.max(value.abs());
        }
        bytes.clear();
    }
    client.stop_stream().map_err(|error| error.to_string())?;
    println!(
        "Capture OK: physical={physical_output}, samples={count}, rms={:.6}, peak={peak:.6}; no audio rendered",
        (energy / count.max(1) as f64).sqrt()
    );
    Ok(())
}

const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

windows::core::imp::define_interface!(
    IPolicyConfig,
    IPolicyConfig_Vtbl,
    0xf8679f50_850a_41cf_9c72_430f290290c8
);
windows::core::imp::interface_hierarchy!(IPolicyConfig, IUnknown);

#[repr(C)]
#[allow(non_snake_case)]
pub struct IPolicyConfig_Vtbl {
    base__: IUnknown_Vtbl,
    GetMixFormat: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        PCWSTR,
        *mut *mut windows::Win32::Media::Audio::WAVEFORMATEX,
    ) -> HRESULT,
    GetDeviceFormat: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        PCWSTR,
        i32,
        *mut *mut windows::Win32::Media::Audio::WAVEFORMATEX,
    ) -> HRESULT,
    ResetDeviceFormat: usize,
    SetDeviceFormat: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        PCWSTR,
        *const windows::Win32::Media::Audio::WAVEFORMATEX,
        *const windows::Win32::Media::Audio::WAVEFORMATEX,
    ) -> HRESULT,
    GetProcessingPeriod: usize,
    SetProcessingPeriod: usize,
    GetShareMode: usize,
    SetShareMode: usize,
    GetPropertyValue: usize,
    SetPropertyValue: usize,
    SetDefaultEndpoint: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> HRESULT,
    SetEndpointVisibility: usize,
}

fn set_default_render_endpoint(endpoint_id: &str) -> Result<(), String> {
    let policy: IPolicyConfig = unsafe {
        CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
            .map_err(|error| format!("Windows audio policy client failed: {error}"))?
    };
    let endpoint: Vec<u16> = endpoint_id.encode_utf16().chain([0]).collect();
    // Keep the user's separate call/headset communications endpoint unchanged.
    for role in 0..=1 {
        unsafe {
            (Interface::vtable(&policy).SetDefaultEndpoint)(
                Interface::as_raw(&policy),
                PCWSTR(endpoint.as_ptr()),
                role,
            )
            .ok()
            .map_err(|error| format!("default audio role {role} update failed: {error}"))?;
        }
    }
    Ok(())
}

fn channel_mask_for_channels(channels: usize) -> Option<u32> {
    super::canonical_channel_mask(channels)
}

const CANDIDATE_SAMPLE_RATES: [u32; 6] = [192_000, 176_400, 96_000, 88_200, 48_000, 44_100];

fn is_hardware_rate_supported(client: &AudioClient, rate: u32, channels: usize, mask: Option<u32>) -> bool {
    for (container_bits, valid_bits, sample_type) in [
        (32, 32, SampleType::Float),
        (32, 24, SampleType::Int),
        (24, 24, SampleType::Int),
        (32, 32, SampleType::Int),
        (16, 16, SampleType::Int),
    ] {
        let fmt = WaveFormat::new(
            container_bits,
            valid_bits,
            sample_type,
            rate as usize,
            channels,
            mask,
        );
        if client
            .is_supported(&fmt, wasapi::ShareMode::Exclusive)
            .is_ok()
        {
            return true;
        }
    }
    let shared_fmt = WaveFormat::new(32, 32, SampleType::Float, rate as usize, channels, mask);
    matches!(
        client.is_supported(&shared_fmt, wasapi::ShareMode::Shared),
        Ok(None)
    )
}

fn candidate_quality_rates(max_hw_rate: u32, phys_mix_rate: u32, virt_mix_rate: u32) -> Vec<u32> {
    let ceiling = max_hw_rate
        .max(phys_mix_rate)
        .max(virt_mix_rate)
        .max(48_000);
    let mut rates = Vec::with_capacity(CANDIDATE_SAMPLE_RATES.len() + 3);
    // Preserve the live endpoint mix first. Requesting the hardware ceiling up front makes
    // Windows resample common 48 kHz streams to 192 kHz before our DSP without adding detail.
    // Higher supported rates remain fallbacks for endpoints whose native mix cannot be opened.
    for rate in [virt_mix_rate, phys_mix_rate, max_hw_rate]
        .into_iter()
        .chain(CANDIDATE_SAMPLE_RATES)
    {
        if rate >= 8_000 && rate <= ceiling && !rates.contains(&rate) {
            rates.push(rate);
        }
    }
    rates
}

// WAVEFORMATEXTENSIBLE uses ascending set-bit order. Eight channels can
// mean either 7.1 or 5.1.2. Never infer heights from channel count alone.
const TOP_FRONT: u32 = super::SPEAKER_TOP_FRONT_LEFT | super::SPEAKER_TOP_FRONT_RIGHT;
const TOP_BACK: u32 = super::SPEAKER_TOP_BACK_LEFT | super::SPEAKER_TOP_BACK_RIGHT;
const HEIGHT_714: u32 = super::CHANNEL_MASK_7_1_4;
pub(super) fn render_layout(channels: usize, mask: u32) -> (usize, u32) {
    use super::{CHANNEL_MASK_5_1, CHANNEL_MASK_5_1_REAR, CHANNEL_MASK_MONO, CHANNEL_MASK_STEREO};
    if (channels == 1 || channels == 2) && mask == 0 {
        return (
            channels,
            if channels == 1 {
                CHANNEL_MASK_MONO
            } else {
                CHANNEL_MASK_STEREO
            },
        );
    }
    if super::canonical_channel_mask(channels) == Some(mask)
        || (channels == 6 && mask == CHANNEL_MASK_5_1_REAR)
        || (channels == 8
            && matches!(mask & 0xfff, CHANNEL_MASK_5_1_REAR | CHANNEL_MASK_5_1)
            && matches!(mask & !0xfff, TOP_FRONT | TOP_BACK))
    {
        (channels, mask)
    } else {
        (2, CHANNEL_MASK_STEREO)
    }
}

// Try native channel layouts at the endpoint mix rates before permitting
// stereo fallback. A failed first rate should not silently discard 5.1/7.1.
fn route_attempts(rates: &[u32], multichannel: bool) -> impl Iterator<Item = (u32, bool)> + '_ {
    let preferred = if multichannel { rates.len().min(2) } else { 0 };
    rates[..preferred].iter().map(|&r| (r, false))
        .chain(rates.iter().map(|&r| (r, true)))
}

/// Probe the physical output and both live mix formats before negotiating a route.
fn negotiate_highest_audio_quality(
    virtual_dev: &Device,
    physical_dev: &Device,
) -> (Vec<u32>, usize, usize, u32, Option<WaveFormat>) {
    let phys_client = physical_dev.get_iaudioclient().ok();
    let phys_mix = phys_client.as_ref().and_then(|c| c.get_mixformat().ok());
    let virt_mix = virtual_dev
        .get_iaudioclient()
        .and_then(|c| c.get_mixformat())
        .ok();

    let (render_channels, render_mask) = phys_mix
        .as_ref()
        .map(|m| render_layout(m.get_nchannels() as usize, m.get_dwchannelmask()))
        .unwrap_or((2, 3));

    let capture_channels = virt_mix
        .as_ref()
        .map(|m| m.get_nchannels() as usize)
        .filter(|&channels| matches!(channels, 2 | 6 | 8))
        .unwrap_or(CHANNELS as usize);

    let phys_mix_rate = phys_mix
        .as_ref()
        .map(WaveFormat::get_samplespersec)
        .unwrap_or(SAMPLE_RATE);
    let virt_mix_rate = virt_mix
        .as_ref()
        .map(WaveFormat::get_samplespersec)
        .unwrap_or(SAMPLE_RATE);

    let max_hw_rate = phys_client
        .as_ref()
        .and_then(|client| {
            CANDIDATE_SAMPLE_RATES
                .into_iter()
                .find(|&rate| is_hardware_rate_supported(client, rate, render_channels, Some(render_mask)))
        })
        .unwrap_or(phys_mix_rate)
        .max(phys_mix_rate);

    let rates = candidate_quality_rates(max_hw_rate, phys_mix_rate, virt_mix_rate);
    (rates, capture_channels, render_channels, render_mask, phys_mix)
}

struct OpenedLoopback {
    client: AudioClient,
    has_events: bool,
    process_loopback: bool,
    self_isolated: bool,
}

pub(super) fn initialize_polling_loopback(
    device: &Device,
    format: &WaveFormat,
) -> Result<AudioClient, String> {
    let mut client = device
        .get_iaudioclient()
        .map_err(|error| format!("loopback client unavailable: {error}"))?;
    if client
        .initialize_client(
            format,
            Direction::Capture,
            StreamMode::PollingShared {
                autoconvert: false,
                buffer_duration_hns: buffer_hns(native_latency()),
            },
            None,
        )
        .is_err()
    {
        client = device
            .get_iaudioclient()
            .map_err(|error| format!("loopback client unavailable: {error}"))?;
        client
            .initialize_client(
                format,
                Direction::Capture,
                StreamMode::PollingShared {
                    autoconvert: true,
                    buffer_duration_hns: buffer_hns(native_latency()),
                },
                None,
            )
            .map_err(|error| format!("loopback capture initialization failed: {error}"))?;
    }
    Ok(client)
}

fn open_loopback_capture_client(
    enumerator: &DeviceEnumerator,
    virtual_dev: Option<&Device>,
    excluded_pid: u32,
    format: &WaveFormat,
) -> Result<OpenedLoopback, String> {
    // Tier 1 (Windows 11 / Server 2022+ build >= 20348): process-excluded software loopback.
    // Use this before endpoint loopback even for the virtual 7.1 device: the bundled SysVAD
    // endpoint can accept an 8-channel shared loopback stream yet return only silent packets.
    // Application loopback preserves the requested 8-channel format and excludes this router,
    // so it avoids both that driver failure and an output feedback loop.
    if let Ok(mut client) = AudioClient::new_application_loopback_client(excluded_pid, false) {
        let init_direct = client.initialize_client(
            format,
            Direction::Capture,
            StreamMode::EventsShared {
                autoconvert: false,
                buffer_duration_hns: buffer_hns(native_latency()),
            },
            None,
        );
        if init_direct.is_ok() {
            return Ok(OpenedLoopback {
                client,
                has_events: true,
                process_loopback: true,
                self_isolated: true,
            });
        }
        if let Ok(mut client_ac) = AudioClient::new_application_loopback_client(excluded_pid, false)
            && client_ac
                .initialize_client(
                    format,
                    Direction::Capture,
                    StreamMode::EventsShared {
                        autoconvert: true,
                        buffer_duration_hns: buffer_hns(native_latency()),
                    },
                    None,
                )
                .is_ok()
        {
            return Ok(OpenedLoopback {
                client: client_ac,
                has_events: true,
                process_loopback: true,
                self_isolated: true,
            });
        }
    }

    // Tier 2 (Windows 10 builds < 20348 with active virtual endpoint):
    // use endpoint loopback when application loopback is unavailable.
    if let Some(dev) = virtual_dev {
        let client = initialize_polling_loopback(dev, format)?;
        return Ok(OpenedLoopback {
            client,
            has_events: false,
            process_loopback: false,
            self_isolated: true,
        });
    }

    let default_render = enumerator
        .get_default_device_for_role(Direction::Render, Role::Multimedia)
        .ok();
    let default_is_virtual = default_render
        .as_ref()
        .and_then(|d| d.get_id().ok())
        .is_some_and(|id| matches!(driver::endpoint(&id), Adapter::Native | Adapter::Legacy));

    if default_is_virtual && let Ok(vdev) = find_virtual_device(enumerator) {
        let client = initialize_polling_loopback(&vdev, format)?;
        return Ok(OpenedLoopback {
            client,
            has_events: false,
            process_loopback: false,
            self_isolated: true,
        });
    }

    // Tier 3 (Windows 10/11 universal fallback when virtual driver is absent or inactive):
    // capture the active Windows default/physical render endpoint via standard WASAPI loopback.
    if let Some(render_dev) = default_render {
        let client = initialize_polling_loopback(&render_dev, format)?;
        return Ok(OpenedLoopback {
            client,
            has_events: false,
            process_loopback: false,
            self_isolated: false,
        });
    }

    if let Ok(phys_id) = auto_physical_endpoint_id()
        && let Ok(phys_dev) = enumerator.get_device(&phys_id)
    {
        let client = initialize_polling_loopback(&phys_dev, format)?;
        return Ok(OpenedLoopback {
            client,
            has_events: false,
            process_loopback: false,
            self_isolated: false,
        });
    }

    let vdev = find_virtual_device(enumerator)?;
    let client = initialize_polling_loopback(&vdev, format)?;
    Ok(OpenedLoopback {
        client,
        has_events: false,
        process_loopback: false,
        self_isolated: true,
    })
}

/// Source audio before our DSP/TTS output, independent of the selected device.
/// Keep this object on the thread that created it (COM apartment ownership).
pub struct ApplicationAudioCapture {
    capture: wasapi::AudioCaptureClient,
    client: AudioClient,
    _event: Option<wasapi::Handle>,
    bytes: VecDeque<u8>,
    process_loopback: bool,
    self_isolated: bool,
    _com: ComGuard,
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl ApplicationAudioCapture {
    pub fn open() -> Result<Self, String> {
        Self::open_for_process(std::process::id(), false)
    }

    /// Capture the named process tree, or capture audio outside that tree.
    pub fn open_for_process(pid: u32, include_tree: bool) -> Result<Self, String> {
        if pid == 0 {
            return Err("Select a running process for audio capture.".into());
        }
        let com = ComGuard::enter()?;
        let format = WaveFormat::new(32, 32, SampleType::Float, 48_000, 2, None);
        let (client, event, process_loopback, self_isolated) = if include_tree {
            let mut client = AudioClient::new_application_loopback_client(pid, true)
                .map_err(|error| format!("source audio capture unavailable: {error}"))?;
            client
                .initialize_client(
                    &format,
                    Direction::Capture,
                    StreamMode::EventsShared {
                        autoconvert: true,
                        buffer_duration_hns: buffer_hns(native_latency()),
                    },
                    None,
                )
                .map_err(|error| error.to_string())?;
            let event = client
                .set_get_eventhandle()
                .map_err(|error| error.to_string())?;
            (client, Some(event), true, pid != std::process::id())
        } else {
            let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
            let opened = open_loopback_capture_client(&enumerator, None, pid, &format)?;
            let event = if opened.has_events {
                Some(
                    opened
                        .client
                        .set_get_eventhandle()
                        .map_err(|error| error.to_string())?,
                )
            } else {
                None
            };
            (
                opened.client,
                event,
                opened.process_loopback,
                opened.self_isolated,
            )
        };
        let capture = client
            .get_audiocaptureclient()
            .map_err(|error| error.to_string())?;
        client.start_stream().map_err(|error| error.to_string())?;
        Ok(Self {
            capture,
            client,
            _event: event,
            bytes: VecDeque::new(),
            process_loopback,
            self_isolated,
            _com: com,
            _thread: std::marker::PhantomData,
        })
    }

    /// True when capture uses Windows 11 process-excluded loopback (independent of output endpoints).
    pub fn is_process_loopback(&self) -> bool {
        self.process_loopback
    }

    /// True when our own TTS playback is isolated from this capture stream.
    pub fn is_self_isolated(&self) -> bool {
        self.self_isolated
    }

    /// Waits for the next WASAPI capture event or sleeps briefly in polling mode.
    pub fn wait_for_audio(&self, timeout_ms: u32) {
        if let Some(ref event) = self._event {
            let _ = event.wait_for_event(timeout_ms);
        } else {
            std::thread::sleep(Duration::from_millis(u64::from(timeout_ms.min(15))));
        }
    }

    pub fn read_stereo(&mut self, output: &mut Vec<f32>) -> Result<(), String> {
        output.clear();
        if let Some(ref event) = self._event {
            let _ = event.wait_for_event(0);
        }
        while self
            .capture
            .get_next_packet_size()
            .map_err(|e| e.to_string())?
            .unwrap_or(0)
            > 0
        {
            self.capture
                .read_from_device_to_deque(&mut self.bytes)
                .map_err(|e| e.to_string())?;
        }
        let complete_bytes = (self.bytes.len() / BYTES_PER_FRAME) * BYTES_PER_FRAME;
        if complete_bytes == 0 {
            return Ok(());
        }
        output.extend(
            self.bytes.make_contiguous()[..complete_bytes]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|bytes| {
                    let value = f32::from_le_bytes(*bytes);
                    if value.is_finite() { value } else { 0.0 }
                }),
        );
        self.bytes.drain(..complete_bytes);
        Ok(())
    }
}

impl Drop for ApplicationAudioCapture {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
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

struct SharedControl {
    view: MmapMut,
}

impl SharedControl {
    fn open_or_create() -> Result<Self, String> {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
        let path = control_file_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("control directory creation failed: {error}"))?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(FILE_SHARE_ALL)
            .open(&path)
            .map_err(|error| format!("control file open failed: {error}"))?;
        let size = size_of::<ControlBlock>() as u64;
        if file.metadata().map_err(|e| e.to_string())?.len() < size {
            file.set_len(size)
                .map_err(|error| format!("control file resize failed: {error}"))?;
        }
        let mut view = unsafe {
            MmapOptions::new()
                .len(size_of::<ControlBlock>())
                .map_mut(&file)
                .map_err(|error| format!("control mapping failed: {error}"))?
        };
        let control = unsafe { &mut *view.as_mut_ptr().cast::<ControlBlock>() };
        if control.magic != CONTROL_MAGIC || control.abi_version != CONTROL_ABI {
            control.magic = CONTROL_MAGIC;
            control.abi_version = CONTROL_ABI;
            control.boost_percent = AtomicI32::new(100);
            control.processing_mode_state = AtomicU32::new(0);
            control.processed_blocks = AtomicI64::new(0);
            control.mask_percent = AtomicU32::new(0);
            control.sound_3d_params = AtomicU32::new(0);
            control.stage_params = AtomicU32::new(0);
            control.stage_bands = AtomicU32::new(0);
            control.sound_3d_ext = AtomicU32::new(0);
            control.custom_profile_lo = AtomicU32::new(0);
            control.custom_profile_hi = AtomicU32::new(0);
            control.stage_band_elevs = AtomicU32::new(0);
            control.hrtf_profile = AtomicU32::new(0);
            control.audiophile_params = AtomicU32::new(0);
            control.clipped_samples = AtomicU64::new(0);
            control.output_peak_bits = AtomicU32::new(0.0_f32.to_bits());
            control.sample_rate_hz = AtomicU32::new(0);
            control.channel_layout = AtomicU32::new(0);
            control.reserved_v8 = AtomicU32::new(0);
            control.audiophile_telemetry = AtomicU64::new(0);
            view.flush()
                .map_err(|error| format!("control mapping flush failed: {error}"))?;
        }
        Ok(Self { view })
    }

    fn control(&self) -> &ControlBlock {
        unsafe { &*self.view.as_ptr().cast::<ControlBlock>() }
    }

    fn settings(&self) -> (u32, u32) {
        let control = self.control();
        let boost = control
            .boost_percent
            .load(Ordering::Acquire)
            .clamp(0, i32::from(volume_boss_dsp::MAX_BOOST_PERCENT)) as u32;
        let packed_eq = control.processing_mode_state.load(Ordering::Acquire);
        (boost, packed_eq)
    }

    fn sound_3d_params(&self) -> u32 {
        self.control().sound_3d_params.load(Ordering::Acquire)
    }

    fn sound_3d_ext(&self) -> u32 {
        self.control().sound_3d_ext.load(Ordering::Acquire)
    }

    fn stage_params(&self) -> u32 {
        self.control().stage_params.load(Ordering::Acquire)
    }

    fn stage_bands(&self) -> u32 {
        self.control().stage_bands.load(Ordering::Acquire)
    }

    fn stage_band_elevs(&self) -> u32 {
        self.control().stage_band_elevs.load(Ordering::Acquire)
    }

    fn custom_profile(&self) -> (u32, u32) {
        let c = self.control();
        (
            c.custom_profile_lo.load(Ordering::Acquire),
            c.custom_profile_hi.load(Ordering::Acquire),
        )
    }

    fn mask_percent(&self) -> u32 {
        self.control().mask_percent.load(Ordering::Acquire).min(100)
    }

    fn hrtf_profile(&self) -> u32 {
        self.control().hrtf_profile.load(Ordering::Acquire)
    }

    fn audiophile_params(&self) -> u32 {
        self.control().audiophile_params.load(Ordering::Acquire)
    }

    fn record_audiophile_telemetry(&self, packed: u64) {
        self.control()
            .audiophile_telemetry
            .store(packed, Ordering::Release);
    }

    fn mark_processed(&self) {
        self.control()
            .processed_blocks
            .fetch_add(1, Ordering::Relaxed);
    }

    fn set_route_format(
        &self,
        sample_rate_hz: u32,
        capture_channels: usize,
        render_channels: usize,
    ) {
        let capture = capture_channels.min(u16::MAX as usize) as u32;
        let render = render_channels.min(u16::MAX as usize) as u32;
        let control = self.control();
        control
            .sample_rate_hz
            .store(sample_rate_hz, Ordering::Release);
        control
            .channel_layout
            .store(capture | (render << 16), Ordering::Release);
        control.clipped_samples.store(0, Ordering::Release);
        control
            .output_peak_bits
            .store(0.0_f32.to_bits(), Ordering::Release);
    }

    fn record_telemetry(&self, peak: f32, clipped_samples: u32) {
        let clean_peak = if peak.is_finite() { peak.max(0.0) } else { 0.0 };
        let control = self.control();
        control
            .output_peak_bits
            .fetch_max(clean_peak.to_bits(), Ordering::Release);
        control
            .clipped_samples
            .fetch_add(u64::from(clipped_samples), Ordering::Relaxed);
    }
}

fn control_file_path() -> Result<PathBuf, String> {
    let root =
        std::env::var_os("PROGRAMDATA").ok_or_else(|| "PROGRAMDATA is not defined".to_owned())?;
    Ok(PathBuf::from(root)
        .join("Volume Tools")
        .join("control.v3.bin"))
}

fn physical_endpoint_file_path() -> Result<PathBuf, String> {
    let root =
        std::env::var_os("PROGRAMDATA").ok_or_else(|| "PROGRAMDATA is not defined".to_owned())?;
    Ok(PathBuf::from(root)
        .join("Volume Tools")
        .join("physical-endpoint.txt"))
}

fn remember_physical_endpoint(endpoint_id: &str) {
    if let Ok(enumerator) = DeviceEnumerator::new()
        && let Ok(dev) = enumerator.get_device(endpoint_id)
    {
        let name = dev.get_friendlyname().unwrap_or_default();
        if virtual_or_reserved(endpoint_id, &name) {
            return;
        }
    }
    if let Ok(path) = physical_endpoint_file_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, endpoint_id);
    }
}

pub fn is_voice_profile(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "hands-free",
        "hands free",
        "handsfree",
        "ag audio",
        "hfp",
        "eller serbest",
        "hands‑free",
        "hands–free",
        "ağ geçidi ses",
    ]
    .iter()
    .any(|marker| name.contains(marker))
}

// A display name can exclude a device from physical playback, never authorize capture.
fn reserved_virtual_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    name.contains("volume tools")
        || name.contains("virtual audio device (wdm) - tablet sample")
        || name.contains("sysvad")
}

pub fn is_third_party_virtual_endpoint(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    name.contains("fxsound")
        || name.contains("voicemeeter")
        || name.contains("vb-audio")
        || name.contains("virtual audio cable")
        || name.contains("cable input")
        || name.contains("cable output")
        || name.contains("steam streaming")
        || name.contains("nvidia broadcast")
        || name.contains("steelseries sonar")
        || name.contains("sonar - ")
        || name.contains("wave link")
        || name.contains("obs virtual")
        || name.contains("virtual cable")
        || name.contains("virtual speaker")
        || name.contains("droidcam")
        || name.contains("epoccam")
        || name.contains("iriun")
}

pub fn is_any_virtual_endpoint(name: &str) -> bool {
    reserved_virtual_name(name) || is_third_party_virtual_endpoint(name)
}

pub(super) fn virtual_or_reserved(id: &str, name: &str) -> bool {
    is_any_virtual_endpoint(name) || driver::endpoint(id) != Adapter::Other
}

#[allow(dead_code)]
pub fn is_virtual_endpoint(name: &str) -> bool {
    is_any_virtual_endpoint(name)
}

pub fn is_bluetooth_or_headphone(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("bluetooth")
        || n.contains("headphone")
        || n.contains("headset")
        || n.contains("earphone")
        || n.contains("kulak")
        || n.contains("auricular")
        || n.contains("casque")
        || n.contains("kopfhörer")
        || n.contains("cuffie")
        || n.contains("jack")
        || n.contains("airpod")
        || n.contains("buds")
        || n.contains("wireless")
        || n.contains("bt ")
        || n.contains("-bt")
        || n.contains("bt-")
        || n.contains("se-mj561")
        || n.contains("momentum")
        || n.contains("sennheiser")
        || n.contains("sony")
        || n.contains("wh-")
        || n.contains("wf-")
        || n.contains("bose")
        || n.contains("jbl")
        || n.contains("bohm")
        || n.contains("tronsmart")
}

fn active_physical_endpoint(
    enumerator: &DeviceEnumerator,
    preferred_id: Option<&str>,
) -> Result<String, String> {
    let devices = crate::outputs::discover(enumerator)?;
    if let Some(selected)=crate::outputs::chosen()
        && devices.iter().any(|(id,_)|id==&selected) {
        return Ok(selected);
    }
    let default_id = enumerator
        .get_default_device_for_role(Direction::Render, Role::Multimedia)
        .ok()
        .and_then(|d| d.get_id().ok());
    crate::outputs::choose(&devices, default_id.as_deref(), preferred_id)
        .ok_or_else(|| "no active physical render endpoint was found".to_owned())
}

static ROUTE_RUNNING: AtomicBool = AtomicBool::new(false);

pub fn route_running() -> bool { ROUTE_RUNNING.load(Ordering::Acquire) }

fn find_virtual_device(enumerator: &DeviceEnumerator) -> Result<Device, String> {
    let configured = std::env::var("VOLUME_TOOLS_VIRTUAL_ENDPOINT_ID").ok();
    let collection = enumerator
        .get_device_collection(Direction::Render)
        .map_err(|error| format!("render enumeration failed: {error}"))?;
    let mut legacy = None;
    for device in (&collection).into_iter().flatten() {
        let Ok(id) = device.get_id() else { continue };
        if configured.as_ref().is_some_and(|wanted| wanted != &id) {
            continue;
        }
        match driver::endpoint(&id) {
            Adapter::Native => return Ok(device),
            Adapter::Legacy if legacy.is_none() => legacy = Some(device),
            _ => {}
        }
    }
    legacy.ok_or_else(|| {
        driver::refresh_problem();
        driver::route_diagnostic()
    })
}

pub(crate) fn virtual_endpoint_id() -> Result<String, String> {
    let _com = ComGuard::enter()?;
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    find_virtual_device(&enumerator)?
        .get_id()
        .map_err(|error| error.to_string())
}

pub fn dubbing_capture_endpoint_id(default_id: &str) -> Result<String, String> {
    let _com = ComGuard::enter()?;
    if let Some(id)=crate::outputs::routed_output_id() {return Ok(id);}
    if virtual_endpoint_id().ok().as_deref() == Some(default_id) {
        auto_physical_endpoint_id()
    } else {
        Ok(default_id.to_owned())
    }
}

pub fn auto_physical_endpoint_id() -> Result<String, String> {
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    let remembered = physical_endpoint_file_path()
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    active_physical_endpoint(&enumerator, remembered.as_deref())
}

const STARTUP_FADE_FRAMES: usize = SAMPLE_RATE as usize / 100;

fn fade_in_output_with_total(
    samples: &mut [f32],
    remaining: &mut usize,
    total: usize,
    channels: usize,
) {
    let total = total.max(1);
    let ch = channels.max(1);
    for frame in samples.chunks_exact_mut(ch).take(*remaining) {
        let gain = (total.saturating_sub(*remaining)) as f32 / total as f32;
        for sample in frame {
            *sample *= gain;
        }
        *remaining -= 1;
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn fade_in_output(samples: &mut [f32], remaining: &mut usize) {
    fade_in_output_with_total(samples, remaining, STARTUP_FADE_FRAMES, CHANNELS as usize);
}

// Process loopback may deliver e.g. one 20 ms packet per two 10 ms render
// ticks. Use the actual packet size for the pause detector, not the number
// of packets a delayed thread happened to collect in a single batch.
struct StreamTiming {
    target: usize,
    minimum: usize,
    grace: Duration,
}

// Limit temporary storage to one bounded processing batch and the largest
// software queue retained by queue_target. WASAPI packets are indivisible.
fn route_capacity(rate: usize, period: usize, prime: usize, capture_buffer: usize) -> (usize, usize) {
    let batch = (rate / 6).max(capture_buffer.min(rate));
    let reserve = 2 * period.max(prime);
    (batch, batch + reserve + 4 * period + 1)
}

impl StreamTiming {
    fn new(rate: usize, period: usize, packet: usize, prime: usize, tail: usize) -> Self {
        let guard = (rate / 300).max(1);
        let interval = period.max(packet.min(prime));
        let target = prime.max(2 * interval);
        Self {
            target,
            // The render client cannot play the held tail until we release it.
            minimum: (target / 2).max(interval + 2 * guard + tail),
            grace: Duration::from_secs_f64((interval + guard) as f64 / rate as f64),
        }
    }
}

// USB, Bluetooth and the virtual endpoint can use independent clocks.
// Correct slow capture only when the buffered audio falls below the
// playback floor. Stretch a short tail by one frame, preserving
// its endpoints and keeping the same interpolation for every channel.
fn restore_clock_reserve(
    queue: &mut VecDeque<u8>,
    channels: usize,
    padding: usize,
    minimum_frames: usize,
) -> bool {
    let stride = channels.max(1) * 4;
    let frames = queue.len() / stride;
    const WINDOW: usize = 96;
    if frames < WINDOW || padding + frames >= minimum_frames || channels == 0 {
        return false;
    }
    let offset = (frames - WINDOW) * stride;
    queue.resize(queue.len() + stride, 0);
    let tail = &mut queue.make_contiguous()[offset..];
    for frame in (1..=WINDOW).rev() {
        let t = frame as f32 / WINDOW as f32;
        let blend = t * t * (3.0 - 2.0 * t);
        for channel in 0..channels {
            let i = frame * stride + channel * 4;
            let a = f32::from_le_bytes(tail[i - stride..i - stride + 4].try_into().unwrap());
            let b = f32::from_le_bytes(tail[i..i + 4].try_into().unwrap());
            tail[i..i + 4].copy_from_slice(&(a * blend + b * (1.0 - blend)).to_le_bytes());
        }
    }
    true
}

// Leave two device periods of scheduling tolerance. Correct slow drift
// by one frame per capture batch, and crossfade over a severe backlog.
fn queue_target(queued: usize, padding: usize, reserve: usize, period: usize) -> usize {
    let total = queued + padding;
    if total > reserve + 4 * period {
        (reserve + period).saturating_sub(padding).max(period).min(queued)
    } else if total > reserve + 2 * period && queued > 96 {
        queued - 1
    } else {
        queued
    }
}

fn trim_render_queue_smoothly(
    render_queue: &mut VecDeque<u8>,
    target_bytes: usize,
    render_channels: usize,
) {
    let bpf = (render_channels.max(1)) * 4;
    let target_bytes = (target_bytes / bpf) * bpf;
    if render_queue.len() <= target_bytes {
        return;
    }
    let excess_bytes = ((render_queue.len() - target_bytes) / bpf) * bpf;
    if excess_bytes == 0 {
        return;
    }
    let crossfade_frames = 64.min(target_bytes / bpf);
    if crossfade_frames > 0 {
        let slice = render_queue.make_contiguous();
        // The destination overlaps the source when dropping a single frame.
        // Walk backwards so every blend reads the original, unmodified PCM.
        for frame_idx in (0..crossfade_frames).rev() {
            let t = frame_idx as f32 / crossfade_frames.saturating_sub(1).max(1) as f32;
            let t = t * t * (3.0 - 2.0 * t);
            let head_off = frame_idx * bpf;
            let tail_off = excess_bytes + frame_idx * bpf;
            for ch in 0..render_channels.max(1) {
                let h = f32::from_le_bytes(
                    slice[head_off + ch * 4..head_off + ch * 4 + 4]
                        .try_into()
                        .unwrap(),
                );
                let tl = f32::from_le_bytes(
                    slice[tail_off + ch * 4..tail_off + ch * 4 + 4]
                        .try_into()
                        .unwrap(),
                );
                let blended = h * (1.0 - t) + tl * t;
                slice[tail_off + ch * 4..tail_off + ch * 4 + 4]
                    .copy_from_slice(&blended.to_le_bytes());
            }
        }
    }
    render_queue.drain(..excess_bytes);
}

// A capture boundary reaches the render queue *after* DSP lookahead. Preserve
// offsets which land in a later block, including a split exactly at its start.
struct CaptureBoundaries {
    offsets: Vec<usize>,
    carried: usize,
    silent: bool,
}

impl CaptureBoundaries {
    fn new(rate: usize) -> Self {
        Self {
            offsets: Vec::with_capacity(rate / 6 + rate / 100 + 1),
            carried: 0,
            silent: false,
        }
    }

    fn packet(&mut self, offset: usize, discontinuous: bool, silent: bool) {
        if discontinuous || silent != self.silent {
            self.offsets.push(offset);
        }
        self.silent = silent;
    }

    fn reset(&mut self) {
        self.offsets.clear();
        self.carried = 0;
        self.silent = false;
    }

    // The previous lookahead was discarded when the mode changed. Fade
    // its queued output to zero at the packet boundary. When entering
    // Clean, resume at the first audible frame after the new lookahead.
    fn change_latency(&mut self, delay: usize) {
        self.offsets.drain(..self.carried);
        self.carried = 0;
        if self.offsets.first() != Some(&0) {
            self.offsets.insert(0, 0);
        }
        if delay != 0 {
            self.offsets.insert(0, 0);
            self.carried = 1;
        }
    }

    fn bridge(
        &mut self,
        edges: &mut PacketEdges,
        queue: &mut VecDeque<u8>,
        channels: usize,
        old_bytes: usize,
        delay: usize,
    ) {
        for offset in &mut self.offsets[self.carried..] {
            *offset += delay;
        }
        edges.bridge_capture_gaps(queue, channels, old_bytes, &self.offsets);
        let frames = (queue.len() - old_bytes) / (channels * 4);
        self.offsets.retain_mut(|offset| {
            if *offset < frames {
                return false;
            }
            *offset -= frames;
            true
        });
        self.carried = self.offsets.len();
    }
}

// Keep a short tail inside the existing queue until another packet arrives.
// Only bridge a real gap to zero. Continuous PCM passes through bit-for-bit,
// with no envelope follower or signal-dependent gain.
struct PacketEdges {
    width: usize,
    resume: usize,
    capture_resume: usize,
}

impl PacketEdges {
    fn new(rate: usize) -> Self {
        Self { width: (rate / 1000).max(2), resume: 0, capture_resume: 0 }
    }

    // WASAPI already owns the preceding audio. Keep only the next millisecond
    // of the software queue, taper it, then make it immediately writable even
    // if no new capture packet arrives to release the usual held tail.
    fn mute(&mut self, queue: &mut VecDeque<u8>, channels: usize) {
        let stride = channels * 4;
        queue.truncate(self.width * stride);
        if !queue.is_empty() {
            let count = self.prepare(queue, channels, self.width, true);
            queue.resize((count + self.width) * stride, 0);
        }
    }

    // A WASAPI data discontinuity can occur *inside* a batch even when the render
    // queue is full. Bridge both sides at the exact frame without dropping audio.
    fn bridge_capture_gaps(
        &mut self,
        queue: &mut VecDeque<u8>,
        channels: usize,
        old_bytes: usize,
        gaps: &[usize],
    ) {
        if gaps.is_empty() && self.capture_resume == 0 {
            return;
        }
        let stride = channels * 4;
        let start = old_bytes / stride;
        let frames = queue.len() / stride;
        let data = queue.make_contiguous();
        let mut fade = |i: usize, distance: usize| {
            let t = distance as f32 / (self.width - 1) as f32;
            let gain = t * t * (3.0 - 2.0 * t);
            for b in data[i * stride..(i + 1) * stride].as_chunks_mut::<4>().0 {
                *b = (f32::from_le_bytes(*b) * gain).to_le_bytes();
            }
        };
        for i in 0..self.capture_resume.min(frames - start) {
            fade(start + i, self.width - self.capture_resume + i);
        }
        self.capture_resume = self.capture_resume.saturating_sub(frames - start);
        for &offset in gaps {
            let split = start + offset;
            if split >= frames {
                continue;
            }
            for i in 0..self.width.min(split) {
                fade(split - 1 - i, i);
            }
            let n = self.width.min(frames - split);
            for i in 0..n {
                fade(split + i, i);
            }
            self.capture_resume = self.width - n;
        }
    }

    fn prepare(
        &mut self,
        queue: &mut VecDeque<u8>,
        channels: usize,
        available: usize,
        draining: bool,
    ) -> usize {
        let stride = channels.max(1) * 4;
        let queued = queue.len() / stride;
        let ending = draining && queued <= available;
        let count = if ending { queued } else { queued.saturating_sub(self.width).min(available) };
        if count == 0 || (!ending && self.resume == 0) {
            return count;
        }

        let data = queue.make_contiguous();
        let tail = count.min(self.width);
        let smooth = |step: usize, total: usize| {
            let t = step as f32 / total.saturating_sub(1).max(1) as f32;
            t * t * (3.0 - 2.0 * t)
        };
        let mut scale = |frame: usize, gain: f32| {
            for bytes in data[frame * stride..(frame + 1) * stride].chunks_exact_mut(4) {
                let sample = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                bytes.copy_from_slice(&(sample * gain).to_le_bytes());
            }
        };
        for i in 0..count.min(self.resume) {
            scale(i, smooth(self.width - self.resume + i, self.width));
        }
        self.resume = self.resume.saturating_sub(count);
        if ending {
            for i in 0..tail {
                scale(count - 1 - i, smooth(i, tail));
            }
            self.resume = self.width;
        }
        count
    }
}

fn fold_stereo_to_mono(samples: &mut Vec<f32>) {
    let frames = samples.len() / 2;
    for i in 0..frames {
        samples[i] = (samples[i * 2] + samples[i * 2 + 1]) * 0.5;
    }
    samples.truncate(frames);
}

// Windows speaker order: do not duplicate FL into center, LFE or unused channels.
fn remap_output(src: &[f32], input: usize, dst: &mut Vec<f32>, output: usize) {
    dst.clear();
    for frame in src.chunks_exact(input) {
        if output == 1 {
            dst.push((frame[0] + frame[1]) * 0.5);
            continue;
        }
        let start = dst.len();
        dst.resize(start + output, 0.0);
        let out = &mut dst[start..];
        let common = input.min(output);
        out[..common].copy_from_slice(&frame[..common]);
        match (input, output) {
            (6, 8) => {
                out[4..6].fill(0.0);
                out[6..8].copy_from_slice(&frame[4..6]);
            }
            (8, 6) => {
                out[4] = (frame[4] + frame[6]) * 0.5;
                out[5] = (frame[5] + frame[7]) * 0.5;
            }
            _ => {}
        }
    }
}

// PCM elevation is derived from the speaker bed. It never moves FC or LFE.
// The equal-power split applies a coefficient of at most one to each output.
fn height_target(height: u8) -> f32 {
    f32::from(height.min(100)) * std::f32::consts::FRAC_PI_2 / 100.
}

fn remap_heights(
    src: &[f32], input: usize, dst: &mut Vec<f32>, mask: u32,
    height: u8, angle: &mut f32, rate: f32,
) {
    let bed = if mask == HEIGHT_714 { 8 } else { 6 };
    let channels = mask.count_ones() as usize;
    // Slew by at most a quarter turn in 15 ms. Use a common angle for the
    // entire speaker bed and keep steady-state processing free of per-frame trig.
    let target = height_target(height);
    let step = std::f32::consts::FRAC_PI_2 / (rate * 0.015).max(1.);
    let (mut up, mut down) = angle.sin_cos();
    dst.clear();
    for f in src.chunks_exact(input) {
        if *angle != target {
            let delta = target - *angle;
            *angle = if delta.abs() <= step { target } else { *angle + step.copysign(delta) };
            (up, down) = angle.sin_cos();
        }
        let start = dst.len();
        dst.resize(start + channels, 0.);
        let out = &mut dst[start..];
        out[..input.min(bed)].copy_from_slice(&f[..input.min(bed)]);
        if input == 8 && bed == 6 {
            for i in 4..6 { out[i] = (f[i]+f[i+2])*0.5; }
        } else if input == 6 && bed == 8 {
            out[4..6].fill(0.);
            out[6..8].copy_from_slice(&f[4..6]);
        }
        for i in 0..channels-bed {
            let rear = i>=2 || mask & !0xfff == TOP_BACK;
            let source = if rear && input > 2 {
                (if bed == 8 && input == 6 { 6 } else { 4 }) + i%2
            } else { i%2 };
            // With stereo, split the raised share equally across both pairs.
            let both = input==2 && bed==8;
            if both && i>=2 { out[bed+i] = out[bed+i-2]; continue; }
            out[bed+i] = out[source] * up * if both {std::f32::consts::FRAC_1_SQRT_2} else {1.};
            out[source] *= down;
        }
    }
}

// Send a whole interleaved block to the WASAPI queue in one bulk copy.
fn enqueue_pcm(queue: &mut VecDeque<u8>, samples: &[f32]) {
    #[cfg(target_endian = "little")]
    {
        // SAFETY: f32 has no padding. This read-only byte view borrows initialized
        // samples only for the duration of the copy, and u8 requires alignment 1.
        let bytes = unsafe {
            std::slice::from_raw_parts(samples.as_ptr().cast::<u8>(), std::mem::size_of_val(samples))
        };
        queue.extend(bytes);
    }
    #[cfg(target_endian = "big")]
    queue.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
}

#[allow(clippy::too_many_arguments)]
fn process_capture_bytes(
    capture_queue: &mut VecDeque<u8>,
    render_queue: &mut VecDeque<u8>,
    samples: &mut Vec<f32>,
    render_samples: &mut Vec<f32>,
    expanded_7_1_scratch: &mut Vec<f32>,
    dsp: &mut RouterDsp,
    control: &SharedControl,
    fade_frames: &mut usize,
    total_fade_frames: usize,
    capture_channels: usize,
    render_channels: usize,
    render_mask: u32,
    listening: crate::Listening,
    meter: &mut crate::meter::RouteMeter,
    settings: (u32, u32),
    queue_ms: f32,
) {
    let cap_bpf = capture_channels.max(1) * 4;
    let byte_count = capture_queue.len() / cap_bpf * cap_bpf;
    if byte_count == 0 {
        return;
    }
    samples.clear();
    samples.extend(
        capture_queue.make_contiguous()[..byte_count]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk)),
    );
    capture_queue.drain(..byte_count);
    let (boost, requested_processing) = settings;
    let input_peak = crate::meter::peak(samples);
    let packed_eq = live_processing_state(requested_processing);
    if packed_eq & volume_boss_dsp::SOUND_3D_FLAG_ENABLED != 0 {
        meter.capture_direction(samples,capture_channels);
    } else {meter.capture_direction(&[],0);}
    dsp.update(boost, packed_eq);
    dsp.set_live_route_mode(true);
    dsp.set_3d_params(live_safe_3d_params(control.sound_3d_params()));
    dsp.set_3d_ext(control.sound_3d_ext());
    let (clo, chi) = control.custom_profile();
    dsp.set_custom_3d_profile(clo, chi);
    // Apply the user's 3D Stage/Black Box placement to the actual live 8-channel route. These
    // values are atomically published by the UI, so moving the stage cannot tear an audio frame.
    // The live-safe 3D params above keep the room/reverb/motion path fixed and user-controlled.
    dsp.set_stage_params(control.stage_params());
    dsp.set_stage_bands(control.stage_bands());
    dsp.set_stage_band_elevs(control.stage_band_elevs());
    dsp.set_dubbing_percent(control.mask_percent());
    dsp.set_hrtf_profile(control.hrtf_profile());
    dsp.set_audiophile_params(studio_params(control.audiophile_params()));

    let personal = if packed_eq & volume_boss_dsp::SOUND_3D_FLAG_ENABLED != 0 {
        listening
    } else { crate::Listening::default() };
    if boost > 0 {
        dsp.prepare_listening(samples, capture_channels, personal);
    }

    let mut output_peak = 0.0_f32;
    let mut clipped_samples = 0_u32;

    if boost == 0 {
        let frames = samples.len() / capture_channels.max(1);
        render_samples.resize(frames * render_channels, 0.0);
        render_samples.fill(0.0);
    } else if capture_channels == 8 && render_channels <= 2 {
        let report = dsp.process_7_1_to_stereo(samples, render_samples);
        output_peak = report.peak;
        clipped_samples = report.clipped_samples;
        if report.status == 0 {
            fade_in_output_with_total(render_samples, fade_frames, total_fade_frames, 2);
        } else {
            render_samples.fill(0.0);
        }
    } else if render_channels <= 2 && (capture_channels == 6 || (capture_channels == 2 &&
        (packed_eq & volume_boss_dsp::SOUND_3D_FLAG_ENABLED != 0 || dsp.spatial_fade_active()))) {
        // Expand 5.1 [FL, FR, FC, LFE, SL, SR] into 7.1 [FL, FR, FC, LFE, 0, 0, SL, SR]
        let frames = samples.len() / capture_channels;
        expanded_7_1_scratch.clear();
        debug_assert!(expanded_7_1_scratch.capacity() >= frames * 8);
        // Route native stereo through the same HRTF as FL/FR in a surround container.
        for f in samples.chunks_exact(capture_channels) {
            let frame = if capture_channels==2 { [f[0],f[1],0.,0.,0.,0.,0.,0.] }
                else { [f[0], f[1], f[2], f[3], 0.0, 0.0, f[4], f[5]] };
            expanded_7_1_scratch.extend_from_slice(&frame);
        }
        let report = dsp.process_expanded_to_stereo(
            expanded_7_1_scratch, render_samples, capture_channels == 2,
        );
        output_peak = report.peak;
        clipped_samples = report.clipped_samples;
        if report.status == 0 {
            fade_in_output_with_total(render_samples, fade_frames, total_fade_frames, 2);
        } else {
            render_samples.fill(0.0);
        }
    } else {
        let report = dsp.process_interleaved(samples, capture_channels as u32);
        output_peak = report.peak;
        clipped_samples = report.clipped_samples;
        if report.status == 0 {
            fade_in_output_with_total(samples, fade_frames, total_fade_frames, capture_channels);
        } else {
            samples.fill(0.0);
        }
        if capture_channels == render_channels && render_mask & !0xfff == 0 {
            if render_channels == 2 {
                dsp.dialogue.balance(samples, personal);
                output_peak = crate::meter::peak(samples);
            }
            meter.record(samples, render_channels, [input_peak, dsp.mix_peak, dsp.tone_peak], dsp, queue_ms);
            enqueue_pcm(render_queue, samples);
            control.record_telemetry(output_peak, clipped_samples);
            control.record_audiophile_telemetry(dsp.audiophile_telemetry_packed());
            control.mark_processed();
            return;
        }
        if render_mask & !0xfff != 0 {
            if packed_eq & volume_boss_dsp::SOUND_3D_FLAG_ENABLED == 0 {
                dsp.height_angle = 0.;
            }
            remap_heights(
                samples, capture_channels, render_samples, render_mask, personal.height_pct,
                &mut dsp.height_angle, dsp.rate,
            );
            output_peak = crate::meter::peak(render_samples);
        } else {
            remap_output(samples, capture_channels, render_samples, render_channels);
        }
    }
    if boost != 0 && render_channels == 1 && render_samples.len() == 2 * (samples.len()/capture_channels) {
        // The surround fold-down above already included center, LFE and sides.
        fold_stereo_to_mono(render_samples);
    }

    if boost > 0 && render_channels == 2 {
        dsp.dialogue.balance(render_samples, personal);
        output_peak = crate::meter::peak(render_samples);
    }
    let stages = if boost == 0 { [0.; 3] } else { [input_peak, dsp.mix_peak, dsp.tone_peak] };
    meter.record(render_samples, render_channels, stages, dsp, queue_ms);
    enqueue_pcm(render_queue, render_samples);
    control.record_telemetry(output_peak, clipped_samples);
    control.record_audiophile_telemetry(dsp.audiophile_telemetry_packed());
    control.mark_processed();
}

fn selected_virtual_output(enumerator: &DeviceEnumerator) -> Result<Option<String>, String> {
    let device = enumerator
        .get_default_device_for_role(Direction::Render, Role::Multimedia)
        .map_err(|error| error.to_string())?;
    let id = device.get_id().map_err(|error| error.to_string())?;
    let selected = matches!(driver::endpoint(&id), Adapter::Native | Adapter::Legacy)
        && std::env::var("VOLUME_TOOLS_VIRTUAL_ENDPOINT_ID").map_or(true, |wanted| wanted == id);
    Ok(selected.then_some(id))
}

// Use the original shared Windows device path. No app effects are
// required for it. Keep RAW as a compatibility fallback or explicit override.
fn prefer_raw_override(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on"))
}

fn should_prefer_raw_apo(_control: &SharedControl) -> bool {
    static RAW: OnceLock<bool> = OnceLock::new();
    *RAW.get_or_init(|| prefer_raw_override(std::env::var("VOLUME_TOOLS_RAW_APO").ok().as_deref()))
}

fn render_client_attempt_order(prefer_raw_apo: bool) -> Vec<(bool, bool)> {
    if prefer_raw_apo {
        // Request fewer driver effects where possible. Windows shared mixing
        // and hardware protection remain outside the application.
        vec![(true, false), (true, true), (false, false), (false, true)]
    } else {
        vec![(false, false), (false, true), (true, false), (true, true)]
    }
}

pub(super) fn open_physical_render_client(
    physical_device: &wasapi::Device,
    render_format: &WaveFormat,
    render_period: i64,
    prefer_raw_apo: bool,
) -> Result<(AudioClient, bool), String> {
    let mut last_error = None;
    for (raw_mode, autoconvert) in render_client_attempt_order(prefer_raw_apo) {
        let mut audio = physical_device
            .get_iaudioclient()
            .map_err(|error| format!("physical render client failed: {error}"))?;
        if raw_mode {
            let props = wasapi::AudioClientProperties::new()
                .set_category(wasapi::StreamCategory::Media)
                .set_option(wasapi::StreamOption::Raw);
            if audio.set_properties(props).is_err() {
                continue;
            }
        }
        match audio.initialize_client(
            render_format,
            Direction::Render,
            StreamMode::EventsShared {
                autoconvert,
                buffer_duration_hns: render_period,
            },
            None,
        ) {
            Ok(()) => {
                // Opt out only for the actual playback session. Do not set
                // endpoint volume or change Windows communications settings.
                if let Ok(session) = audio.get_audiosessioncontrol() {
                    let _ = session.set_ducking_preference(true);
                }
                return Ok((audio, raw_mode));
            }
            Err(error) => {
                last_error = Some(error.to_string());
            }
        }
    }
    Err(format!(
        "physical output initialization failed: {}",
        last_error.unwrap_or_else(|| "unsupported format".to_owned())
    ))
}

fn run_live_route_until_switch(
    virtual_id: &str,
    physical_endpoint_id: &str,
    auto_output: bool,
    stop_event: &RouterStopEvent,
) -> Result<(), String> {
    log_router("Route setup: entering live route.");
    let _com = ComGuard::enter()?;
    // Never override a physical device's master volume, mute or app mixer settings.
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    if virtual_id == physical_endpoint_id {
        return Err("Select a physical output for playback.".into());
    }
    let physical_device = enumerator
        .get_device(physical_endpoint_id)
        .map_err(|error| format!("Physical output is unavailable: {error}"))?;
    let name = physical_device
        .get_friendlyname()
        .map_err(|error| error.to_string())?;
    if virtual_or_reserved(physical_endpoint_id, &name) {
        return Err("Select a physical output for playback.".into());
    }

    let virtual_device = enumerator
        .get_device(virtual_id)
        .map_err(|error| format!("Virtual output is unavailable: {error}"))?;
    log_router("Route setup: endpoint handles opened.");
    let (candidate_rates, negotiated_capture_channels, negotiated_render_channels, requested_mask, mix) =
        negotiate_highest_audio_quality(&virtual_device, &physical_device);
    let excluded_process = std::env::var("VOLUME_TOOLS_EXCLUDE_PROCESS_ID")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|id| *id != 0)
        .unwrap_or_else(std::process::id);

    let control = SharedControl::open_or_create()?;
    let initial_prefer_raw = should_prefer_raw_apo(&control);
    let native = native_latency();
    let mut chosen_route = None;
    let mut last_rate_error = None;
    let period = physical_device
        .get_iaudioclient()
        .and_then(|c| c.get_device_period())
        .map_or(100_000, |p| p.0);
    let render_period = period.max(buffer_hns(native));
    let multichannel = negotiated_capture_channels != 2 || negotiated_render_channels != 2;
    for (rate, allow_fallback) in route_attempts(&candidate_rates, multichannel) {
        let mut try_capture_channels = negotiated_capture_channels;
        let cap_fmt = WaveFormat::new(
            32,
            32,
            SampleType::Float,
            rate as usize,
            try_capture_channels,
            channel_mask_for_channels(try_capture_channels),
        );
        let opened = match open_loopback_capture_client(
            &enumerator,
            Some(&virtual_device),
            excluded_process,
            &cap_fmt,
        ) {
            Ok(ok) => ok,
            Err(err) if allow_fallback && try_capture_channels != 2 => {
                try_capture_channels = 2;
                let fallback_fmt =
                    WaveFormat::new(32, 32, SampleType::Float, rate as usize, 2, None);
                match open_loopback_capture_client(
                    &enumerator,
                    Some(&virtual_device),
                    excluded_process,
                    &fallback_fmt,
                ) {
                    Ok(ok) => ok,
                    Err(e2) => {
                        last_rate_error = Some(format!("{rate} Hz capture: {e2} ({err})"));
                        continue;
                    }
                }
            }
            Err(err) => {
                last_rate_error = Some(format!("{rate} Hz capture: {err}"));
                continue;
            }
        };

        let mut render_channels = negotiated_render_channels;
        let mut render_mask = requested_mask;
        let render_format = WaveFormat::new(
            32,
            32,
            SampleType::Float,
            rate as usize,
            render_channels,
            Some(render_mask),
        );
        let render_attempt = open_physical_render_client(
            &physical_device,
            &render_format,
            render_period,
            initial_prefer_raw,
        )
        .or_else(|err| {
            if allow_fallback && render_channels != 2 {
                render_channels = 2;
                render_mask = super::CHANNEL_MASK_STEREO;
                let stereo =
                    WaveFormat::new(32, 32, SampleType::Float, rate as usize, 2, Some(render_mask));
                open_physical_render_client(
                    &physical_device,
                    &stereo,
                    render_period,
                    initial_prefer_raw,
                )
                .map_err(|e2| format!("{e2} ({err})"))
            } else {
                Err(err)
            }
        });
        match render_attempt {
            Ok((audio, raw_mode)) => {
                chosen_route = Some((
                    rate,
                    try_capture_channels,
                    render_channels,
                    render_mask,
                    opened,
                    audio,
                    raw_mode,
                ));
                break;
            }
            Err(err) => {
                last_rate_error = Some(format!("{rate} Hz render: {err}"));
                continue;
            }
        }
    }

    let (
        sample_rate,
        capture_channels,
        render_channels,
        render_mask,
        opened,
        render_audio,
        raw_apo_bypass,
    ) = chosen_route.ok_or_else(|| {
        last_rate_error.unwrap_or_else(|| "no compatible capture/render audio format".to_owned())
    })?;
    let route_format = crate::outputs::RouteFormat::from_mix(mix.as_ref(), render_mask);
    log_router(&format!(
        "Route setup: {sample_rate} Hz, {capture_channels}ch -> {render_channels}ch, mask={render_mask:#x}, raw_apo_bypass={raw_apo_bypass}, stereo fallback={}.",
        route_format.fallback
    ));
    let capture_audio = opened.client;
    let capture_has_events = opened.has_events;
    let capture_bytes_per_frame = capture_channels * 4;
    let render_bytes_per_frame = render_channels * 4;

    // Restore the thread's scheduling class on every route exit.
    use windows::Win32::System::Threading::{
        AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
    };
    struct AudioScheduler(HANDLE);
    impl Drop for AudioScheduler {
        fn drop(&mut self) {
            let _ = unsafe { AvRevertMmThreadCharacteristics(self.0) };
        }
    }
    let mut task_index = 0;
    let _scheduler = unsafe {
        AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut task_index)
            .or_else(|_| AvSetMmThreadCharacteristicsW(windows::core::w!("Audio"), &mut task_index))
    }
    .ok()
    .map(AudioScheduler);

    let capture_event = if capture_has_events {
        capture_audio.set_get_eventhandle().ok()
    } else {
        None
    };
    let render_event = render_audio.set_get_eventhandle().map_err(|e| e.to_string())?;
    let capture_client = capture_audio.get_audiocaptureclient().map_err(|e| e.to_string())?;
    let render_client = render_audio.get_audiorenderclient().map_err(|e| e.to_string())?;
    control.set_route_format(sample_rate, capture_channels, render_channels);
    let (boost, requested_processing) = control.settings();
    let packed_eq = live_processing_state(requested_processing);
    let mut output_was_active = boost > 0;
    let mut dsp = RouterDsp::new(sample_rate as f32, boost, false);
    dsp.start_studio();
    dsp.update(boost, packed_eq);
    dsp.set_live_route_mode(true);
    dsp.set_3d_params(live_safe_3d_params(control.sound_3d_params()));
    dsp.set_3d_ext(control.sound_3d_ext());
    let (clo, chi) = control.custom_profile();
    dsp.set_custom_3d_profile(clo, chi);
    // Keep the same Black Box placement active after route negotiation/restart.
    dsp.set_stage_params(control.stage_params());
    dsp.set_stage_bands(control.stage_bands());
    dsp.set_stage_band_elevs(control.stage_band_elevs());
    dsp.set_dubbing_percent(control.mask_percent());
    dsp.set_hrtf_profile(control.hrtf_profile());
    dsp.set_audiophile_params(studio_params(control.audiophile_params()));
    let render_buffer_frames = render_audio.get_buffer_size().map_err(|e| e.to_string())? as usize;
    let render_period_frames = ((period.max(0) as usize * sample_rate as usize)
        / 10_000_000)
        .max(sample_rate as usize / 100);
    let prime_ms = if native { 20 } else { 40 };
    let prime_frames = sample_rate as usize * prime_ms / 1000;
    let (batch, queue) = route_capacity(
        sample_rate as usize, render_period_frames, prime_frames,
        capture_audio.get_buffer_size().unwrap_or(0) as usize,
    );
    let mut capture_queue = VecDeque::with_capacity(batch * capture_bytes_per_frame);
    let mut render_queue = VecDeque::with_capacity(queue * render_bytes_per_frame);
    let mut samples = Vec::with_capacity(batch * capture_channels);
    let mut render_samples = Vec::with_capacity(batch * render_channels.max(2));
    let mut expanded_7_1_scratch = Vec::with_capacity(
        if render_channels <= 2 && matches!(capture_channels, 2 | 6) { batch * 8 } else { 0 }
    );
    let silence = vec![0u8; render_period_frames * render_bytes_per_frame];
    let write_silence = |frames: usize| {
        render_client
            .write_to_device(&silence[..frames * render_bytes_per_frame], None)
            .map_err(|error| format!("physical silence write failed: {error}"))
    };
    // Device enumeration may block. Finish it before starting either clock.
    let mut previous_physical_ids: std::collections::HashSet<String> =
        crate::outputs::discover(&enumerator)?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
    write_silence(render_period_frames.min(render_buffer_frames))?;
    render_audio.start_stream().map_err(|error| format!("physical output start failed: {error}"))?;
    capture_audio
        .start_stream()
        .map_err(|error| format!("application loopback start failed: {error}"))?;
    log_router(&format!(
        "Active routing loop started ({sample_rate} Hz, {capture_channels}ch -> {render_channels}ch, event_capture={capture_has_events}): {virtual_id} -> {physical_endpoint_id}",
    ));
    remember_physical_endpoint(physical_endpoint_id);
    if auto_output {
        set_default_render_endpoint(virtual_id)?;
    }

    // Publish live status only after both clients and default routing succeeded.
    struct LiveGuard;
    impl Drop for LiveGuard {
        fn drop(&mut self) { ROUTE_RUNNING.store(false,Ordering::Release); }
    }
    ROUTE_RUNNING.store(true,Ordering::Release);
    let _live=LiveGuard;
    // Enumerate on a separate thread so device changes cannot block audio processing.
    let route_changed = std::sync::Arc::new(AtomicBool::new(false));
    let monitor_stopped = std::sync::Arc::new(AtomicBool::new(false));
    let changed = route_changed.clone();
    let stopped = monitor_stopped.clone();
    let current_virtual = virtual_id.to_owned();
    let current_physical = physical_endpoint_id.to_owned();
    let monitor = std::thread::Builder::new()
        .name("router-device-monitor".into())
        .spawn(move || {
            let mut monitor_route = || -> Result<(), String> {
                let _com = ComGuard::enter()?;
                let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
                let mut last_level = None;
                let mut last_inventory = None;
                let mut devices = Vec::new();
                while !stopped.load(Ordering::Acquire) {
                    if !auto_output {
                        if selected_virtual_output(&enumerator)?.as_deref() != Some(&current_virtual)
                        {
                            break;
                        }
                    } else {
                        if let Ok(cur_default) =
                            enumerator.get_default_device_for_role(Direction::Render, Role::Multimedia)
                            && let Ok(cur_default_id) = cur_default.get_id()
                            && !cur_default_id.is_empty()
                            && cur_default_id != current_virtual
                        {
                            let cur_name = cur_default.get_friendlyname().unwrap_or_default();
                            if !virtual_or_reserved(&cur_default_id, &cur_name) && cur_default_id != current_physical {
                                // Windows may promote the speakers on disconnect.
                                // speakers. Preserve a missing manual choice for replug.
                                if let Some(preferred) = crate::outputs::chosen()
                                    && crate::outputs::discover(&enumerator).is_ok_and(|now|
                                        now.iter().any(|(id,_)|id == &preferred))
                                {
                                    crate::outputs::choose_output(&cur_default_id);
                                }
                                log_router(&format!(
                                    "Physical output switched to '{cur_name}' ({cur_default_id}); forcing Volume Tools and updating route."
                                ));
                                remember_physical_endpoint(&cur_default_id);
                                break;
                            }
                            let _ = set_default_render_endpoint(&current_virtual);
                        }

                        // Reuse the inventory until Windows reports a change.
                        // Keep a slow watchdog for devices with missing notifications.
                        let rescan = crate::outputs::take_output_change()
                            || last_inventory.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(2));
                        if rescan {
                            devices = crate::outputs::discover(&enumerator)?;
                            last_inventory = Some(Instant::now());
                        }
                        let refresh = last_level.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(1))
                            && crate::outputs::take_level_request();
                        if !rescan && !refresh {
                            std::thread::park_timeout(Duration::from_millis(500));
                            continue;
                        }
                        if refresh { last_level = Some(Instant::now()); }
                        if let Some(id) = crate::outputs::publish(
                            &current_physical, &devices, refresh, raw_apo_bypass, route_format,
                        ) {
                            remember_physical_endpoint(&id);
                            break;
                        }
                        if !devices.iter().any(|(id,_)| id == &current_physical) {
                            break;
                        }
                        if rescan {
                            if let Some(id)=crate::outputs::next_output(&devices,&current_physical,
                                crate::outputs::chosen().as_deref(),&previous_physical_ids) {
                                log_router("Switching to connected physical output.");
                                remember_physical_endpoint(&id);
                                break;
                            }
                            previous_physical_ids.clear();
                            previous_physical_ids.extend(devices.iter().map(|(id,_)|id.clone()));
                        }
                    }
                    // Default switch detection stays responsive without opening
                    // every device and its volume control on every tick.
                    std::thread::park_timeout(Duration::from_millis(500));
                }
                Ok(())
            };
            if let Err(error) = monitor_route() {
                log_router(&format!("Output monitor: {error}"));
            }
            crate::outputs::clear();
            changed.store(true, Ordering::Release);
        })
        .map_err(|error| format!("Output monitor failed to start: {error}"))?;
    struct MonitorGuard(
        std::sync::Arc<AtomicBool>,
        Option<std::thread::JoinHandle<()>>,
    );
    impl Drop for MonitorGuard {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
            if let Some(thread) = self.1.take() {
                thread.thread().unpark();
                let _ = thread.join();
            }
        }
    }
    let _monitor = MonitorGuard(monitor_stopped, Some(monitor));

    let total_fade_frames = (sample_rate as usize / 100).max(1);
    log_router(&format!("WASAPI native={native} ring={} frames prime={prime_frames} frames MMCSS={}", render_buffer_frames, _scheduler.is_some()));
    let guard_frames = (sample_rate as usize / 300).max(1);
    let wait_handles = [
        render_event.as_handle(),
        capture_event.as_ref().map_or(render_event.as_handle(), |e| e.as_handle()),
    ];
    let mut fade_frames = total_fade_frames;
    let mut primed = false;
    let mut prime_since = None;
    let mut last_pcm = Instant::now();
    let mut pending_lookahead = 0;
    let mut edges = PacketEdges::new(sample_rate as usize);
    let mut boundaries = CaptureBoundaries::new(sample_rate as usize);
    let tail_frames = edges.width;
    let timing_for_packet = |frames| {
        StreamTiming::new(sample_rate as usize, render_period_frames, frames, prime_frames, tail_frames)
    };
    let mut timing = timing_for_packet(0);
    let mut route_meter = crate::meter::RouteMeter::open();

    loop {
        if stop_event.is_signaled() || route_changed.load(Ordering::Acquire) || native_latency() != native {
            return Ok(());
        }
        let want_raw_apo = should_prefer_raw_apo(&control);
        if want_raw_apo != initial_prefer_raw {
            log_router(&format!(
                "Raw APO preference changed ({initial_prefer_raw} -> {want_raw_apo}); re-initializing route."
            ));
            return Ok(());
        }
        // Wake on either clock. Loopback endpoints without capture events
        // still need a short polling interval between render notifications.
        let mut wait_ms = match (capture_event.is_some(), native) {
            (true, true) => 6,
            (true, false) => 10,
            (false, true) => 2,
            (false, false) => 5,
        };
        // The next render event may arrive *after* the held tail was due.
        if primed && let Some(left) = timing.grace.checked_sub(last_pcm.elapsed()) {
            wait_ms = wait_ms.min(left.as_millis() as u32 + 1);
        }
        if capture_event.is_some() {
            let wait = unsafe {
                windows::Win32::System::Threading::WaitForMultipleObjects(
                    &wait_handles, false, wait_ms,
                )
            };
            if wait == windows::Win32::Foundation::WAIT_FAILED {
                return Err(format!("Audio wait failed: {}", std::io::Error::last_os_error()));
            }
        } else {
            let _ = render_event.wait_for_event(wait_ms);
        }
        let settings = control.settings();
        let current_boost = settings.0;
        let output_active = current_boost > 0;
        if output_active != output_was_active {
            pending_lookahead = 0;
            if !output_active && primed {
                edges.mute(&mut render_queue, render_channels);
            } else {
                render_queue.clear();
            }
            edges = PacketEdges::new(sample_rate as usize);
            boundaries.reset();
            dsp.clear_pending_output();
            fade_frames = total_fade_frames;
            primed = !render_queue.is_empty();
            prime_since = None;
            last_pcm = Instant::now();
        }
        output_was_active = output_active;
        let mut discontinuities = 0;
        let mut longest_packet = 0;
        // Bound work on the high-priority thread if the machine falls behind.
        // Leave any remaining packets in WASAPI and service playback first.
        while capture_queue.len() < (sample_rate as usize / 6) * capture_bytes_per_frame {
            let next = capture_client.get_next_packet_size()
                .map_err(|error| error.to_string())?.unwrap_or(0) as usize;
            if next == 0 || (!capture_queue.is_empty()
                && capture_queue.len() / capture_bytes_per_frame + next > batch)
            {
                break;
            }
            if next > batch {
                // A loopback client may omit GetBufferSize. Never split or drop
                // its first oversized packet, even on an unusual device.
                if render_channels <= 2 && matches!(capture_channels, 2 | 6) {
                    expanded_7_1_scratch.clear();
                    expanded_7_1_scratch.reserve(next * 8);
                }
            }
            let offset = capture_queue.len();
            let info = capture_client
                .read_from_device_to_deque(&mut capture_queue)
                .map_err(|error| format!("application loopback read failed: {error}"))?;
            if capture_queue.len() == offset {
                break;
            }
            longest_packet = longest_packet.max((capture_queue.len() - offset) / capture_bytes_per_frame);
            discontinuities += usize::from(info.flags.data_discontinuity);
            if output_active {
                boundaries.packet(
                    offset / capture_bytes_per_frame,
                    info.flags.data_discontinuity,
                    info.flags.silent,
                );
            }
        }
        route_meter.begin(current_boost as u16, discontinuities);
        let received_pcm = capture_queue.len() >= capture_bytes_per_frame;
        let old_delay = dsp.output_latency_frames();
        if received_pcm {
            last_pcm = Instant::now();
            timing = timing_for_packet(longest_packet);
        } else if pending_lookahead != 0 && primed
            && last_pcm.elapsed() >= timing.grace
            && render_queue.len() <= render_buffer_frames * render_bytes_per_frame
        {
            // A source can stop delivering packets without a final silent
            // buffer. Release delayed PCM once, without extending the pause
            // deadline, feeding synthetic silence back or reviving a mute.
            capture_queue.resize(pending_lookahead * capture_bytes_per_frame, 0);
            pending_lookahead = 0;
        }
        let processed = !capture_queue.is_empty();
        let old_bytes = render_queue.len();
        process_capture_bytes(
            &mut capture_queue,
            &mut render_queue,
            &mut samples,
            &mut render_samples,
            &mut expanded_7_1_scratch,
            &mut dsp,
            &control,
            &mut fade_frames,
            total_fade_frames,
            capture_channels,
            render_channels,
            render_mask,
            crate::Listening::current(),
            &mut route_meter,
            settings,
            (old_bytes / render_bytes_per_frame) as f32 * 1000.0 / sample_rate as f32,
        );
        let clean_batch = boundaries.offsets.is_empty() && old_delay == dsp.output_latency_frames();
        if output_active && processed {
            let mut delay = dsp.output_latency_frames();
            if received_pcm {
                pending_lookahead = delay;
            }
            if (capture_channels == 2 || render_channels <= 2) && dsp.audiophile.is_enabled() {
                delay += dsp.last_audiophile_report.latency_frames;
            }
            if old_delay != dsp.output_latency_frames() {
                edges.capture_resume = 0;
                boundaries.change_latency(delay);
            }
            boundaries.bridge(&mut edges, &mut render_queue, render_channels, old_bytes, delay);
        }
        let current_padding = render_audio
            .get_current_padding()
            .map_err(|error| error.to_string())? as usize;
        let available_space = render_buffer_frames.saturating_sub(current_padding);

        if received_pcm {
            // Correct the total delay before sending any stale audio to the endpoint.
            let queued = render_queue.len() / render_bytes_per_frame;
            let target = queue_target(queued, current_padding, timing.target, render_period_frames);
            if target < queued {
                trim_render_queue_smoothly(&mut render_queue, target * render_bytes_per_frame, render_channels);
            }
        }
        if primed && received_pcm && clean_batch && output_active {
            restore_clock_reserve(&mut render_queue, render_channels, current_padding, timing.minimum);
        }
        if !primed {
            let queued_frames = render_queue.len() / render_bytes_per_frame;
            // Short UI sounds may never fill a complete cushion.
            let short_sound_ready = queued_frames > 0
                && prime_since.get_or_insert_with(Instant::now).elapsed()
                    >= Duration::from_millis(prime_ms as u64);
            if queued_frames >= timing.target || short_sound_ready {
                prime_since = None;
                primed = true;
            } else {
                if current_padding < render_period_frames && available_space > 0 {
                    write_silence(available_space.min(render_period_frames - current_padding))?;
                }
                continue;
            }
        }

        if available_space > 0 {
            // A device consuming complete periods can skip straight from
            // one period of padding to zero. Submit the fade *before* then.
            let drain_tail = !received_pcm && pending_lookahead == 0
                && current_padding <= render_period_frames + guard_frames
                && last_pcm.elapsed() >= timing.grace;
            let frames_to_write = edges.prepare(
                &mut render_queue,
                render_channels,
                available_space,
                drain_tail,
            );
            if frames_to_write > 0 {
                render_client
                    .write_to_device_from_deque(frames_to_write, &mut render_queue, None)
                    .map_err(|error| format!("physical output write failed: {error}"))?;
                if render_queue.is_empty() {
                    // A completed fade has spent the reserve. Even a brief
                    // pause must restart with enough audio for the next tick,
                    // and no delayed output from the previous stream.
                    pending_lookahead = 0;
                    primed = false;
                    prime_since = None;
                    fade_frames = total_fade_frames;
                    edges = PacketEdges::new(sample_rate as usize);
                    boundaries.reset();
                    dsp.clear_pending_output();
                }
            }
        }

    }
}

pub fn run_live_route(physical_endpoint_id: &str) -> Result<(), String> {
    let stopping = AtomicBool::new(false);
    let stop_event = RouterStopEvent::create(&stopping)?;
    let _com = ComGuard::enter()?;
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    let id = selected_virtual_output(&enumerator)?
        .ok_or("Select Volume Tools as the output in Windows Sound settings.")?;
    run_live_route_until_switch(&id, physical_endpoint_id, false, &stop_event)
}

pub struct RouterInstance(windows::Win32::Foundation::HANDLE);

impl RouterInstance {
    pub fn acquire() -> Result<Option<Self>, String> {
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::w;

        let handle = unsafe { CreateMutexW(None, false, w!("Local\\VolumeTools.Router.v1")) }
            .map_err(|error| format!("router instance lock failed: {error}"))?;
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(handle);
            }
            Ok(None)
        } else {
            Ok(Some(Self(handle)))
        }
    }
}

impl Drop for RouterInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn log_router(msg: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(r"C:\ProgramData\Volume Tools\engine_log.txt")
    {
        use std::io::Write;
        let _ = writeln!(f, "[ROUTER] {msg}");
    }
}

pub fn run_live_route_auto() -> Result<(), String> {
    run_live_route_auto_until(&AtomicBool::new(false))
}

pub fn run_live_route_auto_until(stopping: &AtomicBool) -> Result<(), String> {
    log_router("run_live_route_auto started");
    let Some(_instance) = RouterInstance::acquire()? else {
        log_router("Another router instance is already running; skipping redundant run.");
        return Ok(());
    };
    let _com = ComGuard::enter()?;
    let stop_event = RouterStopEvent::create(stopping)?;
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    let mut last_error = String::new();
    let mut retry_ms = 200;
    let mut buffer_fallback = false;
    while !stop_event.is_signaled() {
        let route = || -> Result<(), String> {
            if last_error.is_empty() { log_router("Route setup: resolving endpoints."); }
            let virtual_dev = find_virtual_device(&enumerator)?;
            let virtual_id = virtual_dev.get_id().map_err(|error| error.to_string())?;
            // If the previous device is busy or fails to open, leave the
            // output selector usable even without a running monitor thread.
            if !last_error.is_empty() {
                let devices = crate::outputs::discover(&enumerator)?;
                let _ = crate::outputs::publish("", &devices, false, false, Default::default());
            }
            let output = auto_physical_endpoint_id()?;
            remember_physical_endpoint(&output);
            // Publish the virtual default only once both streams have started.
            run_live_route_until_switch(&virtual_id, &output, true, &stop_event)?;
            Ok(())
        };
        let result = route();
        if result.as_ref().is_err_and(|e| {
            e == &last_error && (e.contains(" Hz capture:") || e.contains(" Hz render:"))
        }) && native_latency()
            && crate::outputs::discover(&enumerator).is_ok_and(|devices| !devices.is_empty())
            && find_virtual_device(&enumerator).is_ok()
        {
            log_router("Native route failed twice, retrying with stable buffering.");
            set_native_latency(false);
            buffer_fallback = true;
        }
        if result.is_err()
            && selected_virtual_output(&enumerator)
                .ok()
                .flatten()
                .is_some()
        {
            // Keep Windows audio usable while a disconnected or busy device recovers.
            let _ = restore_physical_default();
        }
        match result {
            Err(error) if error != last_error => {
                log_router(&format!("Waiting for audio output: {error}"));
                last_error = error;
                retry_ms = 200;
            }
            Ok(()) => {
                // A device switch gets a fresh attempt at the low-latency route.
                if buffer_fallback {
                    set_native_latency(true);
                    buffer_fallback = false;
                }
                last_error.clear();
                retry_ms = 200;
            }
            Err(_) => retry_ms = (retry_ms * 2).min(2_000),
        }
        if !stop_event.is_signaled() {
            stop_event.wait_stop(Duration::from_millis(retry_ms));
        }
    }
    crate::outputs::clear();
    let _ = restore_physical_default();
    Ok(())
}

/// Restores Windows' default audio output to the active physical speaker or headphones
/// if Volume Tools is currently selected as the default endpoint.
pub fn restore_physical_default() -> Result<(), String> {
    let _com = ComGuard::enter()?;
    let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
    if selected_virtual_output(&enumerator)?.is_some() {
        let physical_id = auto_physical_endpoint_id()?;
        set_default_render_endpoint(&physical_id)?;
    }
    Ok(())
}

#[cfg(test)]
mod endpoint_tests {
    use super::{
        is_voice_profile, live_processing_state, live_safe_3d_params,
    };


    #[test]
    fn live_route_preserves_explicit_eq_and_3d() {
        let requested =
            volume_boss_dsp::EQ_FLAG_ENABLED | volume_boss_dsp::SOUND_3D_FLAG_ENABLED | 0x01_2345;
        assert_eq!(live_processing_state(requested), requested);
        assert_eq!(
            live_processing_state(volume_boss_dsp::EQ_FLAG_ENABLED),
            volume_boss_dsp::EQ_FLAG_ENABLED
        );
    }

    #[test]
    fn live_3d_params_keep_hrtf_mode_and_remove_hidden_stage_only_bypass() {
        let requested = volume_boss_dsp::pack_sound_3d_params_ex(12, 80, 55, 3);
        let safe = live_safe_3d_params(requested);
        assert_eq!(
            volume_boss_dsp::unpack_sound_3d_params_ex(safe),
            (12, 80, 55, 3)
        );
    }

    #[test]
    fn movement_without_a_room_keeps_the_selected_path() {
        let motion = volume_boss_dsp::ROOM_OFF | 3;
        let packed = volume_boss_dsp::pack_sound_3d_params_ex(7, 65, 85, motion);
        let safe = live_safe_3d_params(packed);
        assert_eq!(volume_boss_dsp::unpack_sound_3d_params_ex(safe), (0,0,85,motion));
    }

    #[test]
    fn live_3d_params_keep_mode_motion_off_dry() {
        let requested = volume_boss_dsp::pack_sound_3d_params_ex(12, 80, 55, 0x80);
        let safe = live_safe_3d_params(requested);
        assert_eq!(
            volume_boss_dsp::unpack_sound_3d_params_ex(safe),
            (12, 0, 55, 0x80)
        );
    }

    #[test]
    fn live_3d_params_preserve_default_room_without_hidden_preset() {
        let safe = live_safe_3d_params(0);
        assert_eq!(
            volume_boss_dsp::unpack_sound_3d_params_ex(safe),
            (0, 0, 0, 0)
        );
    }

    #[test]
    fn bluetooth_call_profiles_are_not_selected_as_music_outputs() {
        for name in [
            "Headset (Brand Hands-Free AG Audio)",
            "Headset Hands Free",
            "Bluetooth HFP",
            "Kulaklık (Eller Serbest)",
        ] {
            assert!(is_voice_profile(name), "{name}");
        }
        assert!(!is_voice_profile("Headphones (Brand Stereo)"));
        assert!(!is_voice_profile("Speakers (USB Audio)"));
    }

    #[test]
    fn external_layouts_do_not_misroute_center_and_lfe() {
        for (n,m) in [(1,4),(2,3),(6,0x60f),(8,0x63f),(8,0x560f),(8,0x2803f),(12,super::HEIGHT_714)] {
            assert_eq!(super::render_layout(n,m), (n,m));
        }
        for (n,m) in [(8,0),(8,0xff),(12,0),(4,0x33),(12,0x63f),(8,super::HEIGHT_714)] {
            assert_eq!(super::render_layout(n,m), (2,3));
        }
    }

    #[test]
    fn raised_beds_preserve_dialogue_bass_and_channel_order() {
        let mut dst=vec![];
        let src=[0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8];
        let settled = |src: &[f32], n, dst: &mut Vec<f32>, mask, height| {
            let mut angle = super::height_target(height);
            super::remap_heights(src, n, dst, mask, height, &mut angle, 48_000.);
        };
        settled(&src,8,&mut dst,0x560f,0);
        assert_eq!(dst.len(),8);
        assert_eq!(&dst[..4],&src[..4]);
        assert!((dst[4]-0.6).abs()<1e-6 && dst[6..]==[0.;2]);
        settled(&src,8,&mut dst,super::HEIGHT_714,50);
        assert_eq!(dst.len(),12);
        assert_eq!(&dst[2..4],&src[2..4]);
        assert_eq!(&dst[6..8],&src[6..8]);
        for (i,j) in [(0,8),(1,9),(4,10),(5,11)] {
            assert!((dst[i].hypot(dst[j])-src[i]).abs()<1e-6 && dst[j]>0.);
        }
        settled(&src[..2],2,&mut dst,super::HEIGHT_714,100);
        assert!(dst[2..8].iter().all(|v| *v==0.));
        assert!((dst[8].hypot(dst[10])-0.1).abs()<1e-6);
        settled(&src[..6],6,&mut dst,0x2860f,100);
        assert_eq!(&dst[6..],&src[4..6]);
    }

    #[test]
    fn height_slider_ramps_per_frame_without_energy_jumps() {
        for rate in [48_000, 96_000] {
            let src = [0.25, 0., 0.15, 0.05, 0., 0., 0., 0.].repeat(rate / 50);
            let render = |packet| {
                let mut angle = 0.;
                let mut pcm = Vec::new();
                let mut block = Vec::new();
                for target in [100, 0] {
                    for frames in src.chunks(packet * 8) {
                        super::remap_heights(
                            frames, 8, &mut block, super::HEIGHT_714, target, &mut angle, rate as f32,
                        );
                        pcm.extend_from_slice(&block);
                    }
                    assert_eq!(angle, super::height_target(target));
                }
                pcm
            };
            let pcm = render(37usize);
            assert_eq!(pcm, render(rate / 50));
            let mut prev = [0.25f32, 0.];
            for f in pcm.chunks_exact(12) {
                assert_eq!(&f[2..4], &src[2..4]);
                assert!((f[0].hypot(f[8]) - 0.25).abs() < 1e-6);
                assert!((f[0] - prev[0]).abs() < 0.001 && (f[8] - prev[1]).abs() < 0.001);
                prev = [f[0], f[8]];
            }
        }
    }

    #[test]
    fn mono_and_surround_external_outputs_keep_their_channel_layout() {
        let mut out = Vec::new();
        super::remap_output(&[0.0, 0.8, 0.4, -0.4], 2, &mut out, 1);
        assert_eq!(out, [0.4, 0.0]);
        super::remap_output(&[0.3, 0.2], 2, &mut out, 6);
        assert_eq!(out, [0.3, 0.2, 0.0, 0.0, 0.0, 0.0]);
        super::remap_output(&[0.0, 0.0, 0.0, 0.0, 0.2, 0.3], 6, &mut out, 8);
        assert_eq!(out, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2, 0.3]);
        super::fold_stereo_to_mono(&mut out);
        assert_eq!(out, [0.0, 0.0, 0.0, 0.25]);
    }

    #[test]
    fn reconnect_fades_both_channels_across_packets() {
        let mut remaining = super::STARTUP_FADE_FRAMES;
        let mut first = [1.0; 8];
        super::fade_in_output(&mut first, &mut remaining);
        assert_eq!(first[0], 0.0);
        assert_eq!(first[0], first[1]);
        let mut rest = vec![1.0; 2 * super::STARTUP_FADE_FRAMES];
        super::fade_in_output(&mut rest, &mut remaining);
        assert!(rest[0] > first[6]);
        assert!(rest.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(remaining, 0);
        assert_eq!(rest.last(), Some(&1.0));
    }

    #[test]
    fn capture_rejects_an_empty_process_id() {
        assert!(super::ApplicationAudioCapture::open_for_process(0, true).is_err());
    }

    #[test]
    fn reconnect_only_restores_explicit_clean_mode() {
        for mode in 0..3 {
            assert_eq!(
                super::studio_params((mode << 30) | 0x101),
                volume_boss_dsp::BOOST_OUTPUT_MODE_RAW << 30 | 0x101
            );
        }
        assert_eq!(super::studio_params((3 << 30) | 0x101), (3 << 30) | 0x101);
        let mut dsp = super::RouterDsp::new(48_000., 100, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(super::studio_params(3 << 30));
        let delay = dsp.output_latency_frames();
        assert!(delay > 0);
        let mut final_packet = vec![0.; 960];
        final_packet[958] = 0.2;
        dsp.process_interleaved(&mut final_packet, 2);
        assert!(final_packet.iter().all(|&s| s == 0.));
        let mut tail = vec![0.; delay * 2];
        dsp.process_interleaved(&mut tail, 2);
        assert!(tail[delay * 2 - 2] > 0.1);
        dsp.set_audiophile_params(super::studio_params(1 << 30));
        assert_eq!(dsp.output_latency_frames(), 0);
    }

    #[test]
    fn raw_route_only_dips_the_bed_on_dubbing_commands() {
        let mut dsp = super::RouterDsp::new(48_000., 400, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(super::studio_params(1 << 30));
        // Opposite polarities avoid the separate center speech filter.
        let mut pcm = [0.; 960];
        for (percent, packets, db) in [(0, 2, 0.), (100, 20, -12.), (50, 100, -6.), (0, 100, 0.)] {
            for _ in 0..packets {
                dsp.set_dubbing_percent(percent);
                for frame in pcm.chunks_exact_mut(2) {
                    frame.copy_from_slice(&[0.05, -0.05]);
                }
                dsp.process_interleaved(&mut pcm, 2);
                assert!(pcm.chunks_exact(2).all(|f| f[0] == -f[1]));
            }
            let measured = 20. * (pcm[958] / 0.2).log10();
            assert!((measured - db).abs() < 0.001, "{percent}: {measured}");
            assert_eq!(dsp.reduction_db(), 0.);
        }
        dsp.clear_pending_output();
        dsp.set_dubbing_percent(0);
        pcm.fill(0.05);
        dsp.process_interleaved(&mut pcm, 2);
        assert!(pcm[0] > 0. && pcm[0] < 0.001 && pcm[958] > pcm[0]);
    }

    #[test]
    fn route_storage_covers_backlog_without_a_full_second_of_scratch() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let period = rate / 100;
            for prime in [2 * period, 4 * period] {
                let (batch, queue) = super::route_capacity(rate, period, prime, 8 * period);
                let max = super::StreamTiming::new(rate, period, prime, prime, rate / 1000);
                assert_eq!(batch, rate / 6);
                assert!(queue >= batch + max.target + 4 * period + 1);
                assert!(queue < rate / 3);
            }
            assert_eq!(super::route_capacity(rate, period, period, rate / 4).0, rate / 4);
        }
    }

    #[test]
    fn clean_toggle_bridges_old_tail_and_delayed_head_across_packets() {
        for delay in [0usize, 60, 108] {
            let mut edges = super::PacketEdges::new(48_000);
            let mut gaps = super::CaptureBoundaries::new(48_000);
            let mut q = std::collections::VecDeque::from(0.25f32.to_le_bytes().repeat(128));
            gaps.change_latency(delay);
            for _ in 0..24 {
                let old = q.len();
                q.extend(0.25f32.to_le_bytes().repeat(8));
                gaps.bridge(&mut edges, &mut q, 1, old, delay);
            }
            let pcm: Vec<_> = q.make_contiguous().as_chunks::<4>().0.iter()
                .map(|v| f32::from_le_bytes(*v)).collect();
            assert_eq!(pcm[127], 0.);
            assert_eq!(pcm[128 + delay], 0.);
            assert_eq!(pcm[128 + delay + 48], 0.25);
            assert!(gaps.offsets.is_empty());
        }
    }

    #[test]
    fn latency_tracks_hardware_padding_and_packet_edges_stay_continuous() {
        for rate in [44100, 48000, 96000, 192000] {
            let period = rate / 100;
            let reserve = rate * 12 / 1000;
            assert_eq!(super::queue_target(period, period, reserve, period), period);
            assert_eq!(super::queue_target(3*period, period, reserve, period), 3*period-1);
            assert_eq!(super::queue_target(7*period, period, reserve, period), reserve);
            for channels in [2, 8] {
                let mut edges = super::PacketEdges::new(rate);
                let stride = 4*channels;
                let mut q = std::collections::VecDeque::from(0.25f32.to_le_bytes().repeat(period*channels));
                let n = edges.prepare(&mut q, channels, period, false);
                assert_eq!(q.make_contiguous(), 0.25f32.to_le_bytes().repeat(period*channels));
                q.drain(..n*stride);
                assert_eq!(edges.prepare(&mut q, channels, period, true), rate/1000);
                assert!(q.make_contiguous().ends_with(&vec![0; stride]));
                q.clear();
                q.extend(0.25f32.to_le_bytes().repeat(period*channels));
                edges.prepare(&mut q, channels, period, false);
                assert!(q.make_contiguous().starts_with(&vec![0; stride]));
                assert!(q.make_contiguous().ends_with(&0.25f32.to_le_bytes()));
            }
        }
    }

    #[test]
    fn pause_deadline_accounts_for_the_capture_period_and_held_tail() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let period = rate / 100;
            let tail = rate / 1000;
            for packet in [period / 2, period, 2 * period] {
                let timing = super::StreamTiming::new(rate, period, packet, period * 2, tail);
                let deadline = timing.grace.as_secs_f64() * rate as f64;
                assert_eq!(timing.target, 2 * period.max(packet));
                assert!(deadline > period.max(packet) as f64);
                assert!(deadline < (timing.minimum - tail) as f64);
                assert!(timing.minimum < timing.target);
            }
        }
    }

    #[test]
    fn slow_capture_clock_keeps_reserve_and_preserves_stereo() {
        use std::collections::VecDeque;
        let mut queue = VecDeque::with_capacity(4096 * 8);
        let mut padded = 3120usize;
        let mut corrections = 0;
        // 240 simulated seconds at a 208 ppm clock mismatch.
        for tick in 0..24000 {
            padded = padded.checked_sub(480).expect("audible underrun");
            let n = 480 - usize::from(tick % 10 == 0);
            queue.resize(n * 8, 0);
            if super::restore_clock_reserve(&mut queue, 2, padded, 1560) {
                corrections += 1;
                for pair in queue.make_contiguous().chunks_exact(8).rev().take(97) {
                    let a = f32::from_le_bytes(pair[..4].try_into().unwrap());
                    let b = f32::from_le_bytes(pair[4..].try_into().unwrap());
                    assert_eq!(a, -b);
                }
            }
            padded += queue.len() / 8;
            queue.clear();
        }
        assert_eq!(corrections, 840);
        assert_eq!(padded, 1560);
        // Simulate additional scheduling loss and test recovery at the boundary.
        for i in 0..480 {
            super::enqueue_pcm(&mut queue, &[i as f32, -(i as f32)]);
        }
        assert!(super::restore_clock_reserve(&mut queue, 2, 1079, 1560));
        assert_eq!(queue.len(), 481 * 8);
        let mut last = -1.;
        for pair in queue.make_contiguous().chunks_exact(8) {
            let a = f32::from_le_bytes(pair[..4].try_into().unwrap());
            let b = f32::from_le_bytes(pair[4..].try_into().unwrap());
            assert_eq!(a, -b);
            assert!(a > last && a - last <= 1.001);
            last = a;
        }
        assert_eq!(last, 479.);
    }

    #[test]
    fn one_frame_clock_trim_never_blends_already_modified_samples() {
        let mut bytes: std::collections::VecDeque<_> = (0..96)
            .flat_map(|i| [i as f32, -(i as f32)])
            .flat_map(f32::to_le_bytes).collect();
        super::trim_render_queue_smoothly(&mut bytes, 95 * 8, 2);
        let pcm = bytes.make_contiguous();
        for (i, frame) in pcm.chunks_exact(8).enumerate() {
            let left = f32::from_le_bytes(frame[..4].try_into().unwrap());
            let right = f32::from_le_bytes(frame[4..].try_into().unwrap());
            let t = (i as f32 / 63.0).min(1.0);
            let target = i as f32 + t * t * (3.0 - 2.0 * t);
            assert!((left - target).abs() < 0.00001, "frame {i}: {left} != {target}");
            assert_eq!(left, -right);
        }
    }

    #[test]
    fn batch_enqueue_preserves_bytes_across_queue_wrap() {
        let mut queue = std::collections::VecDeque::with_capacity(32);
        queue.extend([9u8; 30]);
        queue.drain(..28);
        let pcm = [0.0_f32, -0.0, 0.125, -1.0, 316.23, -0.125];
        super::enqueue_pcm(&mut queue, &[]);
        super::enqueue_pcm(&mut queue, &pcm);
        let expected: Vec<_> = [9u8, 9].into_iter().chain(pcm.into_iter().flat_map(f32::to_le_bytes)).collect();
        assert_eq!(queue.make_contiguous(), &expected[..]);
    }

    #[test]
    fn delayed_discontinuities_fade_at_the_actual_output_step() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let mut master = crate::master::Master::new(rate as f64);
            let delay = master.latency_frames();
            let mut edges = super::PacketEdges::new(rate);
            let mut boundaries = super::CaptureBoundaries::new(rate);
            let mut queue = std::collections::VecDeque::new();
            let mut output = Vec::new();
            let steady = rate / 100;
            // The marker must cross two buffers and land at the beginning
            // of the third. Feed the real limiter and release all but 1 ms.
            for (count, level, gap) in [
                (steady, 0.25, false),
                (delay - 1, -0.25, true),
                (1, -0.25, false),
                (3, -0.25, false),
                (steady, -0.25, false),
            ] {
                boundaries.packet(0, gap, false);
                let mut pcm = vec![level; count * 2];
                let mut gain = crate::master::Gain { current: 1., target: 1., extended_from: None };
                master.process(&mut pcm, 2, &mut gain, false, 0.);
                let old_bytes = queue.len();
                super::enqueue_pcm(&mut queue, &pcm);
                boundaries.bridge(&mut edges, &mut queue, 2, old_bytes, delay);
                let n = edges.prepare(&mut queue, 2, steady * 2, false);
                output.extend(queue.drain(..n * 8));
            }
            assert!(boundaries.offsets.is_empty());
            let split = steady + delay;
            let read = |i: usize| f32::from_le_bytes(output[i * 8..i * 8 + 4].try_into().unwrap());
            assert_eq!(read(split - edges.width), 0.25);
            assert_eq!(read(split - 1), 0.);
            assert_eq!(read(split), 0.);
            assert_eq!(read(split + edges.width), -0.25);
            assert!((split - edges.width..split + edges.width)
                .all(|i| (read(i + 1) - read(i)).abs() < 0.01));
        }
    }

    #[test]
    fn silent_packets_only_mark_transitions_and_do_not_duplicate_discontinuities() {
        let mut boundaries = super::CaptureBoundaries::new(48_000);
        boundaries.packet(0, false, false);
        boundaries.packet(480, false, true);
        boundaries.packet(960, false, true);
        boundaries.packet(1440, true, false);
        assert_eq!(boundaries.offsets, [480, 1440]);
        boundaries.reset();
        boundaries.packet(0, false, false);
        assert!(boundaries.offsets.is_empty());
    }

    #[test]
    fn mute_releases_only_the_next_millisecond_with_a_linked_fade() {
        for channels in [1, 2, 6, 8, 12] {
            let mut edges = super::PacketEdges::new(48_000);
            let mut queue = std::collections::VecDeque::new();
            super::enqueue_pcm(&mut queue, &vec![0.5; 48 * channels]);
            super::enqueue_pcm(&mut queue, &vec![-0.5; 480 * channels]);
            edges.mute(&mut queue, channels);
            let mut next = super::PacketEdges::new(48_000);
            assert_eq!(next.prepare(&mut queue, channels, 480, false), 48);
            let data = queue.make_contiguous();
            let mut prev = 0.5;
            for (index, frame) in data.chunks_exact(4 * channels).enumerate() {
                let level = f32::from_le_bytes(frame[..4].try_into().unwrap());
                assert!(level <= prev && prev - level < 0.017);
                assert!(frame.chunks_exact(4).all(|channel| channel == level.to_le_bytes()));
                if index >= 47 {
                    assert_eq!(level, 0.);
                }
                prev = level;
            }
        }
    }

    #[test]
    fn flagged_capture_gap_inside_batch_and_across_packets_keeps_frame_count() {
        for channels in [1, 2, 6, 8] {
            let mut edges = super::PacketEdges::new(48_000);
            let stride = channels * 4;
            let mut queue = std::collections::VecDeque::new();
            let samples = |n: usize, level: f32| (0..n * channels).flat_map(move |_| level.to_le_bytes());
            queue.extend(samples(120, 0.8));
            queue.extend(samples(12, -0.8));
            edges.bridge_capture_gaps(&mut queue, channels, 70 * stride, &[50]);
            let old = queue.len();
            queue.extend(samples(100, -0.8));
            edges.bridge_capture_gaps(&mut queue, channels, old, &[]);
            assert_eq!(queue.len(), 232 * stride);
            let data = queue.make_contiguous();
            for ch in 0..channels {
                let read = |i: usize| {
                    let off = i * stride + ch * 4;
                    f32::from_le_bytes(data[off..off+4].try_into().unwrap())
                };
                assert_eq!(read(72), 0.8);
                assert_eq!(read(119), 0.0);
                assert_eq!(read(120), 0.0);
                assert_eq!(read(167), -0.8);
                assert!((1..232).all(|i| (read(i) - read(i-1)).abs() < 0.03));
            }
        }
    }

    #[test]
    fn packet_gaps_join_at_zero_without_changing_continuous_gain() {
        for rate in [44100, 48000, 96000] {
            for ch in [1, 2, 6, 8] {
                let mut edges = super::PacketEdges::new(rate);
                let mut queue = std::collections::VecDeque::new();
                let steady = (0..rate/100*ch).flat_map(|_| 3.1623_f32.to_le_bytes()).collect::<Vec<_>>();
                for _ in 0..50 {
                    queue.extend(steady.iter().copied());
                    let n = edges.prepare(&mut queue, ch, rate, false);
                    let output = queue.drain(..n*ch*4).collect::<Vec<_>>();
                    assert_eq!(output, steady[..output.len()]);
                    assert_eq!(queue.len(), edges.width*ch*4);
                }
                let n = edges.prepare(&mut queue, ch, rate, true);
                assert_eq!(n, edges.width);
                let pcm = queue.make_contiguous();
                assert_eq!(f32::from_le_bytes(pcm[..4].try_into().unwrap()), 3.1623);
                assert!(pcm[pcm.len()-ch*4..].iter().all(|&b| b == 0));
                queue.clear();
                queue.extend(steady.iter().copied());
                let n = edges.prepare(&mut queue, ch, rate, false);
                let pcm = queue.make_contiguous();
                assert!(pcm[..ch*4].iter().all(|&b| b == 0));
                assert_eq!(pcm[edges.width*ch*4..n*ch*4], steady[edges.width*ch*4..n*ch*4]);
            }
        }
    }

    #[test]
    fn smooth_trim_reduces_excess_without_step_discontinuity() {
        let mut queue = std::collections::VecDeque::new();
        for _ in 0..400 {
            queue.extend(0.5_f32.to_le_bytes());
            queue.extend((-0.5_f32).to_le_bytes());
        }
        super::trim_render_queue_smoothly(&mut queue, 100 * super::BYTES_PER_FRAME, 2);
        assert_eq!(queue.len(), 100 * super::BYTES_PER_FRAME);
        let first_l = f32::from_le_bytes(queue.make_contiguous()[0..4].try_into().unwrap());
        assert!((first_l - 0.5).abs() < 1e-5);
    }

    #[test]
    fn route_requires_our_own_virtual_output() {
        for name in ["Speakers (Volume Tools)", "Speakers (Other SysVAD)", "CABLE Input (VB-Audio Virtual Cable)"] {
            assert!(super::is_any_virtual_endpoint(name));
        }
        assert!(!super::is_any_virtual_endpoint("Speakers (Realtek)"));
    }

    #[test]
    fn default_output_prefers_shared_with_raw_fallback() {
        assert!(!super::prefer_raw_override(None));
        for value in [Some(""), Some("off"), Some("0")] {
            let order = super::render_client_attempt_order(super::prefer_raw_override(value));
            assert_eq!(order[0], (false, false));
        }
        assert!(super::prefer_raw_override(Some(" ON ")));
    }

    #[test]
    fn shared_and_raw_renderers_each_have_format_fallbacks() {
        assert_eq!(size_of::<super::ControlBlock>(), 96);
        assert_eq!(std::mem::align_of::<super::ControlBlock>(), 8);
        let default_order = super::render_client_attempt_order(false);
        assert_eq!(
            default_order,
            [(false, false), (false, true), (true, false), (true, true)]
        );
        let raw_order = super::render_client_attempt_order(true);
        assert_eq!(
            raw_order,
            [(true, false), (true, true), (false, false), (false, true)]
        );
    }

    #[test]
    #[ignore = "probes live physical speaker endpoint for WASAPI RAW bypass"]
    fn physical_render_client_opens_with_raw_apo_bypass() {
        let _com = super::ComGuard::enter().unwrap();
        let enumerator = super::DeviceEnumerator::new().unwrap();
        let physical_id = super::auto_physical_endpoint_id().unwrap();
        let device = enumerator.get_device(&physical_id).unwrap();
        let name = device.get_friendlyname().unwrap_or_default();
        let fmt = super::WaveFormat::new(32, 32, super::SampleType::Float, 48_000, 2, Some(0x3));
        let (_client, raw_mode) =
            super::open_physical_render_client(&device, &fmt, 400_000, true).unwrap();
        eprintln!("device={name} ({physical_id}) raw_apo_bypass={raw_mode}");
    }

    #[test]
    fn native_and_stable_buffer_durations() {
        assert_eq!(super::buffer_hns(true),200_000);
        assert_eq!(super::buffer_hns(false),800_000);
    }

    #[test]
    fn candidate_quality_rates_preserve_the_live_mix_before_upsampling() {
        assert_eq!(
            super::candidate_quality_rates(192_000, 48_000, 48_000),
            vec![48_000, 192_000, 176_400, 96_000, 88_200, 44_100]
        );
        assert_eq!(
            super::candidate_quality_rates(96_000, 48_000, 48_000),
            vec![48_000, 96_000, 88_200, 44_100]
        );
        assert_eq!(
            super::candidate_quality_rates(48_000, 48_000, 48_000),
            vec![48_000, 44_100]
        );
    }

    #[test]
    fn both_live_mix_rates_precede_stereo_fallback() {
        let rates = super::candidate_quality_rates(96_000, 44_100, 48_000);
        let attempts = super::route_attempts(&rates, true).collect::<Vec<_>>();
        assert_eq!(&attempts[..3], &[(48_000, false), (44_100, false), (48_000, true)]);
        assert_eq!(super::route_attempts(&rates, false).count(), rates.len());
    }

    #[test]
    #[ignore = "probes the live native-mix format on physical and virtual endpoints"]
    fn probe_native_mix_audio_formats() {
        let _com = super::ComGuard::enter().unwrap();
        let enumerator = super::DeviceEnumerator::new().unwrap();
        let phys_id = super::auto_physical_endpoint_id().unwrap();
        let phys_dev = enumerator.get_device(&phys_id).unwrap();
        let virt_dev = super::find_virtual_device(&enumerator).unwrap();
        let (rates, cap_ch, ren_ch, mask, _) =
            super::negotiate_highest_audio_quality(&virt_dev, &phys_dev);
        let rate = rates[0];
        let cap_fmt = super::WaveFormat::new(
            32,
            32,
            super::SampleType::Float,
            rate as usize,
            cap_ch,
            super::channel_mask_for_channels(cap_ch),
        );
        let ren_fmt = super::WaveFormat::new(
            32,
            32,
            super::SampleType::Float,
            rate as usize,
            ren_ch,
            Some(mask),
        );
        let cap = super::open_loopback_capture_client(
            &enumerator,
            Some(&virt_dev),
            std::process::id(),
            &cap_fmt,
        )
        .unwrap();
        let (ren, raw_mode) =
            super::open_physical_render_client(&phys_dev, &ren_fmt, super::buffer_hns(true), false).unwrap();
        let _cap_evt = if cap.has_events {
            cap.client.set_get_eventhandle().ok()
        } else {
            None
        };
        let _ren_evt = ren.set_get_eventhandle().unwrap();
        eprintln!("Actual render ring: {} frames, {:.2} ms", ren.get_buffer_size().unwrap(), ren.get_buffer_size().unwrap() as f32*1000./rate as f32);
        cap.client.start_stream().unwrap();
        ren.start_stream().unwrap();
        cap.client.stop_stream().unwrap();
        ren.stop_stream().unwrap();
        eprintln!(
            "NEGOTIATED: rates={rates:?} active={rate}Hz {cap_ch}ch->{ren_ch}ch raw_apo_bypass={raw_mode}"
        );
        assert_eq!(
            rate, 48_000,
            "Expected the 48 kHz virtual live mix without transparent upsampling"
        );
    }
}
