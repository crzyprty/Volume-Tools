use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::collections::VecDeque;

#[cfg(target_os = "windows")]
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::PROPERTYKEY;
#[cfg(target_os = "windows")]
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
#[cfg(target_os = "windows")]
use windows::Win32::Media::Audio::{
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole, eMultimedia, eRender,
};
#[cfg(target_os = "windows")]
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
#[cfg(target_os = "windows")]
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
#[cfg(target_os = "windows")]
use windows::Win32::System::Variant::{VT_LPWSTR, VT_UI4};
#[cfg(target_os = "windows")]
use windows::core::{GUID, HSTRING};

pub const CALIBRATION_TEST_CAP_PERCENT: u16 = 800;
const CALIBRATION_BASE_AMP: f32 = 0.125; // -18 dBFS at 100% -> 1.0 (0 dBFS) at 800%
const CALIBRATION_TONE_HZ: f32 = 997.0;
const CALIBRATION_STEPS: [u16; 12] = [100, 140, 180, 225, 275, 330, 400, 475, 550, 630, 715, 800];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeakerDeviceClass {
    LaptopOrInternalSpeaker,
    DesktopOrAnalogSpeaker,
    UsbSpeaker,
    BluetoothSpeaker,
    Headphones,
    HdmiDisplay,
    Unknown,
}

impl SpeakerDeviceClass {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::LaptopOrInternalSpeaker => "Internal / Integrated Speaker",
            Self::DesktopOrAnalogSpeaker => "External / Analog Speaker",
            Self::UsbSpeaker => "USB Audio Speaker",
            Self::BluetoothSpeaker => "Bluetooth Speaker",
            Self::Headphones => "Headphones / Headset",
            Self::HdmiDisplay => "HDMI / Display Speaker",
            Self::Unknown => "Audio Output",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerHardwareInfo {
    pub endpoint_id: String,
    pub friendly_name: String,
    pub bus_kind: String,
    pub usb_vid_pid: Option<(u16, u16)>,
    pub form_factor_code: u32,
    pub form_factor_label: String,
    pub device_class: SpeakerDeviceClass,
    pub driver_min_db: f32,
    pub driver_max_db: f32,
    pub driver_step_db: f32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub estimated_safe_max_percent: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationStopReason {
    AcousticSaturation,
    HarmonicDistortion,
    ReachedTestCap,
}

impl CalibrationStopReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::AcousticSaturation => "Acoustic saturation / driver limiter reached",
            Self::HarmonicDistortion => "Harmonic distortion threshold reached",
            Self::ReachedTestCap => "Clean up to 800% test ceiling",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationProgress {
    pub step_index: usize,
    pub total_steps: usize,
    pub current_percent: u16,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerCalibrationResult {
    pub endpoint_id: String,
    pub friendly_name: String,
    pub clean_max_percent: u16,
    pub stop_reason: CalibrationStopReason,
    pub baseline_thd_percent: f32,
    pub peak_thd_percent: f32,
    pub snr_db: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToneSpectrumMetrics {
    pub rms: f32,
    pub fund_mag: f32,
    pub thd_ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibratedStepSample {
    pub boost_percent: u16,
    pub fund_db: f32,
    pub thd_ratio: f32,
}

pub fn parse_usb_vid_pid(instance_id: &str) -> Option<(u16, u16)> {
    let upper = instance_id.to_ascii_uppercase();
    let vid_pos = upper.find("VID_")?;
    let vid_hex = upper.get(vid_pos + 4..vid_pos + 8)?;
    let pid_pos = upper.find("PID_")?;
    let pid_hex = upper.get(pid_pos + 4..pid_pos + 8)?;
    let vid = u16::from_str_radix(vid_hex, 16).ok()?;
    let pid = u16::from_str_radix(pid_hex, 16).ok()?;
    Some((vid, pid))
}

pub fn form_factor_label(code: u32) -> &'static str {
    match code {
        0 => "Network Audio",
        1 => "Speakers",
        2 => "Line Out",
        3 => "Headphones",
        4 => "Microphone",
        5 => "Headset",
        6 => "Handset",
        7 => "Digital Passthrough",
        8 => "S/PDIF",
        9 => "HDMI / Display",
        _ => "Unknown",
    }
}

pub fn classify_device(
    form_factor_code: u32,
    enumerator_name: &str,
    instance_id: &str,
    friendly_name: &str,
) -> (SpeakerDeviceClass, &'static str) {
    let enum_u = enumerator_name.to_ascii_uppercase();
    let inst_u = instance_id.to_ascii_uppercase();
    let name_u = friendly_name.to_ascii_uppercase();

    let is_bt = enum_u.contains("BTH")
        || inst_u.contains("BTHENUM")
        || inst_u.contains("BTHHFENUM")
        || inst_u.contains("BTHLE")
        || name_u.contains("BLUETOOTH")
        || name_u.contains("HANDS-FREE");
    let is_usb = enum_u.contains("USB") || inst_u.contains("USB\\VID_");
    let is_hdmi = form_factor_code == 9
        || form_factor_code == 8
        || form_factor_code == 7
        || enum_u.contains("DISPLAY")
        || inst_u.contains("HDAUDIO")
            && (name_u.contains("NVIDIA")
                || name_u.contains("HDMI")
                || name_u.contains("DISPLAYPORT"));

    let bus_kind = if is_bt {
        "Bluetooth"
    } else if is_usb {
        "USB"
    } else if is_hdmi {
        "HDMI / Display"
    } else if enum_u.contains("HDAUDIO")
        || enum_u.contains("INTELAUDIO")
        || inst_u.contains("HDAUDIO")
        || inst_u.contains("INTELAUDIO")
    {
        "Internal / Analog"
    } else {
        "System Audio"
    };

    if form_factor_code == 3 || form_factor_code == 5 || form_factor_code == 6 {
        return (SpeakerDeviceClass::Headphones, bus_kind);
    }
    if is_bt {
        return (SpeakerDeviceClass::BluetoothSpeaker, bus_kind);
    }
    if is_hdmi {
        return (SpeakerDeviceClass::HdmiDisplay, bus_kind);
    }
    if is_usb {
        return (SpeakerDeviceClass::UsbSpeaker, bus_kind);
    }
    if form_factor_code == 2 {
        return (SpeakerDeviceClass::DesktopOrAnalogSpeaker, bus_kind);
    }
    if form_factor_code == 1 {
        if bus_kind == "Internal / Analog" {
            return (SpeakerDeviceClass::LaptopOrInternalSpeaker, bus_kind);
        }
        return (SpeakerDeviceClass::DesktopOrAnalogSpeaker, bus_kind);
    }

    (SpeakerDeviceClass::Unknown, bus_kind)
}

pub fn estimate_safe_max_percent(class: SpeakerDeviceClass, driver_max_db: f32) -> u16 {
    let base: f32 = match class {
        SpeakerDeviceClass::LaptopOrInternalSpeaker => 300.0,
        SpeakerDeviceClass::DesktopOrAnalogSpeaker => 500.0,
        SpeakerDeviceClass::UsbSpeaker => 500.0,
        SpeakerDeviceClass::BluetoothSpeaker => 400.0,
        SpeakerDeviceClass::Headphones => 300.0,
        SpeakerDeviceClass::HdmiDisplay => 450.0,
        SpeakerDeviceClass::Unknown => 400.0,
    };

    // If the Windows endpoint driver already exposes positive hardware gain above 0 dB,
    // scale down the software boost estimate proportionally so we don't double-drive it.
    let driver_factor = if driver_max_db.is_finite() && driver_max_db > 0.5 {
        10.0_f32.powf(-driver_max_db.min(18.0) / 20.0)
    } else {
        1.0
    };
    let scaled = (base * driver_factor).round() as u16;
    let snapped = ((scaled + 12) / 25) * 25;
    snapped.clamp(150, CALIBRATION_TEST_CAP_PERCENT)
}

pub fn goertzel_magnitude(samples: &[f32], sample_rate: f32, target_hz: f32) -> f32 {
    if samples.len() < 8 || sample_rate <= 0.0 || target_hz <= 0.0 {
        return 0.0;
    }
    let n = samples.len();
    let omega = 2.0 * std::f64::consts::PI * f64::from(target_hz) / f64::from(sample_rate);
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f64;
    let mut s_prev2 = 0.0_f64;
    let denom = (n.saturating_sub(1)).max(1) as f64;
    let mut window_sum = 0.0_f64;

    for (i, &sample) in samples.iter().enumerate() {
        let w = 0.5 * (1.0 - (2.0 * std::f64::consts::PI * i as f64 / denom).cos());
        window_sum += w;
        let x = if sample.is_finite() {
            f64::from(sample) * w
        } else {
            0.0
        };
        let s = x + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }

    let power = s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2;
    let norm = window_sum.max(1.0) * 0.5;
    (power.max(0.0).sqrt() / norm) as f32
}

pub fn analyze_calibration_window(samples: &[f32], sample_rate: f32) -> ToneSpectrumMetrics {
    if samples.is_empty() || sample_rate <= 0.0 {
        return ToneSpectrumMetrics::default();
    }
    let energy: f64 = samples
        .iter()
        .map(|&s| {
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            v * v
        })
        .sum();
    let rms = (energy / samples.len() as f64).sqrt() as f32;

    let f1 = goertzel_magnitude(samples, sample_rate, CALIBRATION_TONE_HZ);
    let f2 = goertzel_magnitude(samples, sample_rate, CALIBRATION_TONE_HZ * 2.0);
    let f3 = goertzel_magnitude(samples, sample_rate, CALIBRATION_TONE_HZ * 3.0);
    let f4 = goertzel_magnitude(samples, sample_rate, CALIBRATION_TONE_HZ * 4.0);

    let thd_ratio = if f1 > 1.0e-6 {
        ((f2 * f2 + f3 * f3 + f4 * f4).sqrt() / f1).clamp(0.0, 10.0)
    } else {
        0.0
    };

    ToneSpectrumMetrics {
        rms,
        fund_mag: f1,
        thd_ratio,
    }
}

pub fn evaluate_step_limit(
    prev: Option<&CalibratedStepSample>,
    current: &CalibratedStepSample,
    baseline_thd: f32,
) -> Option<CalibrationStopReason> {
    if current.thd_ratio >= 0.15
        || (baseline_thd > 0.0 && current.thd_ratio > (baseline_thd * 2.4).max(0.08))
    {
        return Some(CalibrationStopReason::HarmonicDistortion);
    }

    if let Some(prev_step) = prev
        && prev_step.boost_percent > 0
        && current.boost_percent > prev_step.boost_percent
    {
        let expected_delta_db =
            20.0 * (f32::from(current.boost_percent) / f32::from(prev_step.boost_percent)).log10();
        let actual_delta_db = current.fund_db - prev_step.fund_db;
        if expected_delta_db >= 1.5 && actual_delta_db < expected_delta_db * 0.42 {
            return Some(CalibrationStopReason::AcousticSaturation);
        }
    }

    None
}

#[cfg(target_os = "windows")]
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

#[cfg(target_os = "windows")]
const PKEY_DEVICE_ENUMERATOR_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 24,
};

#[cfg(target_os = "windows")]
const PKEY_DEVICE_INSTANCE_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x78c34fc8_104a_4aca_9ea4_524d52996e57),
    pid: 256,
};

#[cfg(target_os = "windows")]
const PKEY_AUDIO_ENDPOINT_FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 0,
};

#[cfg(target_os = "windows")]
fn read_prop_string(
    store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore,
    key: &PROPERTYKEY,
) -> Option<String> {
    let mut prop: PROPVARIANT = unsafe { store.GetValue(key).ok()? };
    let out = unsafe {
        if prop.Anonymous.Anonymous.vt == VT_LPWSTR
            && !prop.Anonymous.Anonymous.Anonymous.pwszVal.is_null()
        {
            prop.Anonymous.Anonymous.Anonymous.pwszVal.to_string().ok()
        } else {
            None
        }
    };
    unsafe {
        let _ = PropVariantClear(&mut prop);
    }
    out.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

#[cfg(target_os = "windows")]
fn read_prop_u32(
    store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore,
    key: &PROPERTYKEY,
) -> Option<u32> {
    let mut prop: PROPVARIANT = unsafe { store.GetValue(key).ok()? };
    let out = unsafe {
        if prop.Anonymous.Anonymous.vt == VT_UI4 {
            Some(prop.Anonymous.Anonymous.Anonymous.ulVal)
        } else {
            None
        }
    };
    unsafe {
        let _ = PropVariantClear(&mut prop);
    }
    out
}

#[cfg(target_os = "windows")]
fn resolve_physical_endpoint_id(enumerator: &IMMDeviceEnumerator) -> Result<String, String> {
    if let Ok(phys) = crate::live::auto_physical_endpoint_id() {
        return Ok(phys);
    }
    let device = unsafe {
        enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .or_else(|_| enumerator.GetDefaultAudioEndpoint(eRender, eConsole))
            .map_err(|error| format!("Could not locate default output device: {error}"))?
    };
    let raw = unsafe {
        device
            .GetId()
            .map_err(|error| format!("Could not read output device ID: {error}"))?
    };
    let id = unsafe { raw.to_string() }
        .map_err(|error| format!("Could not decode output device ID: {error}"))?;
    unsafe {
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast()));
    }
    Ok(id)
}

#[cfg(target_os = "windows")]
pub fn probe_active_physical_speaker() -> Result<SpeakerHardwareInfo, String> {
    let _com = crate::live::ComGuard::enter()?;
    let enumerator: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|error| format!("Could not create audio enumerator: {error}"))?
    };
    let endpoint_id = resolve_physical_endpoint_id(&enumerator)?;
    let endpoint_hstring = HSTRING::from(endpoint_id.as_str());
    let mm_device: IMMDevice = unsafe {
        enumerator
            .GetDevice(&endpoint_hstring)
            .map_err(|error| format!("Could not open physical speaker device: {error}"))?
    };

    let store = unsafe {
        mm_device
            .OpenPropertyStore(STGM_READ)
            .map_err(|error| format!("Could not open speaker properties: {error}"))?
    };

    let friendly_name = read_prop_string(&store, &PKEY_DEVICE_FRIENDLY_NAME)
        .unwrap_or_else(|| "Windows Audio Output".to_owned());
    let enumerator_name =
        read_prop_string(&store, &PKEY_DEVICE_ENUMERATOR_NAME).unwrap_or_default();
    let instance_id = read_prop_string(&store, &PKEY_DEVICE_INSTANCE_ID).unwrap_or_default();
    let form_factor_code = read_prop_u32(&store, &PKEY_AUDIO_ENDPOINT_FORM_FACTOR).unwrap_or(10);

    let (mut driver_min_db, mut driver_max_db, mut driver_step_db) = (-65.0_f32, 0.0_f32, 0.5_f32);
    if let Ok(ep_vol) = unsafe { mm_device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
        let _ = unsafe {
            ep_vol.GetVolumeRange(&mut driver_min_db, &mut driver_max_db, &mut driver_step_db)
        };
    }

    let wasapi_enum = DeviceEnumerator::new().map_err(|e| e.to_string())?;
    let wasapi_dev = wasapi_enum
        .get_device(&endpoint_id)
        .map_err(|e| e.to_string())?;
    let (sample_rate_hz, channels) = wasapi_dev
        .get_iaudioclient()
        .and_then(|c| c.get_mixformat())
        .map(|fmt| (fmt.get_samplespersec(), fmt.get_nchannels()))
        .unwrap_or((48_000, 2));

    let usb_vid_pid = parse_usb_vid_pid(&instance_id);
    let (device_class, bus_kind) = classify_device(
        form_factor_code,
        &enumerator_name,
        &instance_id,
        &friendly_name,
    );
    let estimated_safe_max_percent = estimate_safe_max_percent(device_class, driver_max_db);

    Ok(SpeakerHardwareInfo {
        endpoint_id,
        friendly_name,
        bus_kind: bus_kind.to_owned(),
        usb_vid_pid,
        form_factor_code,
        form_factor_label: form_factor_label(form_factor_code).to_owned(),
        device_class,
        driver_min_db,
        driver_max_db,
        driver_step_db,
        sample_rate_hz,
        channels,
        estimated_safe_max_percent,
    })
}

#[cfg(not(target_os = "windows"))]
pub fn probe_active_physical_speaker() -> Result<SpeakerHardwareInfo, String> {
    Err("Speaker probing is only supported on Windows".to_owned())
}

#[cfg(target_os = "windows")]
fn append_sine_step(
    queue: &mut VecDeque<u8>,
    phase: &mut f64,
    sample_rate: u32,
    channels: usize,
    amplitude: f32,
    duration_ms: u64,
    fade_ms: u64,
) {
    let total_frames = ((u64::from(sample_rate) * duration_ms) / 1000).max(1) as usize;
    let fade_frames = (((u64::from(sample_rate) * fade_ms) / 1000) as usize).min(total_frames / 2);
    let phase_inc =
        2.0 * std::f64::consts::PI * f64::from(CALIBRATION_TONE_HZ) / f64::from(sample_rate);

    for i in 0..total_frames {
        let env = if fade_frames > 0 && i < fade_frames {
            0.5 * (1.0 - (std::f64::consts::PI * i as f64 / fade_frames as f64).cos())
        } else if fade_frames > 0 && i >= total_frames - fade_frames {
            let rem = total_frames - 1 - i;
            0.5 * (1.0 - (std::f64::consts::PI * rem as f64 / fade_frames as f64).cos())
        } else {
            1.0
        };
        let sample = ((*phase).sin() * f64::from(amplitude) * env) as f32;
        *phase += phase_inc;
        if *phase > 2.0 * std::f64::consts::PI {
            *phase -= 2.0 * std::f64::consts::PI;
        }
        let bytes = sample.to_le_bytes();
        for _ in 0..channels {
            queue.extend(bytes);
        }
    }
}

#[cfg(target_os = "windows")]
fn append_silence(queue: &mut VecDeque<u8>, sample_rate: u32, channels: usize, duration_ms: u64) {
    let frames = ((u64::from(sample_rate) * duration_ms) / 1000) as usize;
    let total_bytes = frames * channels * 4;
    queue.resize(queue.len() + total_bytes, 0);
}

#[cfg(target_os = "windows")]
fn drain_capture_mono(
    capture: &wasapi::AudioCaptureClient,
    cap_bytes: &mut VecDeque<u8>,
    cap_channels: usize,
    out_mono: &mut Vec<f32>,
) -> Result<(), String> {
    while capture
        .get_next_packet_size()
        .map_err(|e| format!("Microphone read error: {e}"))?
        .unwrap_or(0)
        > 0
    {
        capture
            .read_from_device_to_deque(cap_bytes)
            .map_err(|e| format!("Microphone capture error: {e}"))?;
    }
    let frame_bytes = cap_channels * 4;
    while cap_bytes.len() >= frame_bytes {
        let mut sum = 0.0_f32;
        for _ in 0..cap_channels {
            let b = [
                cap_bytes.pop_front().unwrap_or(0),
                cap_bytes.pop_front().unwrap_or(0),
                cap_bytes.pop_front().unwrap_or(0),
                cap_bytes.pop_front().unwrap_or(0),
            ];
            let s = f32::from_le_bytes(b);
            if s.is_finite() {
                sum += s;
            }
        }
        out_mono.push(sum / cap_channels as f32);
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn run_speaker_calibration<F>(
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<SpeakerCalibrationResult, String>
where
    F: FnMut(CalibrationProgress),
{
    let _com = crate::live::ComGuard::enter()?;
    let hw = probe_active_physical_speaker()?;
    if hw.device_class == SpeakerDeviceClass::Headphones {
        return Err(
            "Calibration requires open speakers + microphone (headphone output detected)."
                .to_owned(),
        );
    }

    let mm_enum: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("Audio enumerator failed: {e}"))?
    };

    // Ensure physical render device is audible enough to test cleanly.
    let render_hstr = HSTRING::from(hw.endpoint_id.as_str());
    let mm_render = unsafe {
        mm_enum
            .GetDevice(&render_hstr)
            .map_err(|e| format!("Speaker device unavailable: {e}"))?
    };
    if let Ok(ep_vol) = unsafe { mm_render.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
        let muted = unsafe { ep_vol.GetMute() }
            .map(|m| m.as_bool())
            .unwrap_or(false);
        let scalar = unsafe { ep_vol.GetMasterVolumeLevelScalar() }.unwrap_or(1.0);
        if muted || scalar < 0.20 {
            return Err("Physical speaker is muted or below 20% Windows volume.".to_owned());
        }
    }

    // Check default microphone availability & mute state.
    let mm_cap = unsafe {
        mm_enum
            .GetDefaultAudioEndpoint(eCapture, eMultimedia)
            .or_else(|_| mm_enum.GetDefaultAudioEndpoint(eCapture, eConsole))
            .map_err(|_| "No microphone found. Using hardware + DSP estimate.".to_owned())?
    };
    if let Ok(cap_vol) = unsafe { mm_cap.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
        && unsafe { cap_vol.GetMute() }.is_ok_and(|m| m.as_bool())
    {
        return Err("Default microphone is muted. Unmute mic to calibrate.".to_owned());
    }

    let wasapi_enum = DeviceEnumerator::new().map_err(|e| e.to_string())?;
    let render_dev = wasapi_enum
        .get_device(&hw.endpoint_id)
        .map_err(|e| format!("Speaker open failed: {e}"))?;
    let cap_dev = wasapi_enum
        .get_default_device(Direction::Capture)
        .map_err(|_| "No microphone device available.".to_owned())?;

    let mut render_client_audio = render_dev
        .get_iaudioclient()
        .map_err(|e| format!("Speaker audio client failed: {e}"))?;
    let render_mix = render_client_audio
        .get_mixformat()
        .map_err(|e| format!("Speaker format query failed: {e}"))?;
    let render_sr = render_mix.get_samplespersec().max(8_000);
    let render_ch = (render_mix.get_nchannels() as usize).clamp(1, 8);
    let render_fmt = WaveFormat::new(
        32,
        32,
        SampleType::Float,
        render_sr as usize,
        render_ch,
        None,
    );
    render_client_audio
        .initialize_client(
            &render_fmt,
            Direction::Render,
            StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 400_000,
            },
            None,
        )
        .map_err(|e| format!("Speaker stream init failed: {e}"))?;
    let render_event = render_client_audio
        .set_get_eventhandle()
        .map_err(|e| format!("Speaker event handle failed: {e}"))?;
    let render_writer = render_client_audio
        .get_audiorenderclient()
        .map_err(|e| format!("Speaker render writer failed: {e}"))?;
    let render_buf_frames = render_client_audio.get_buffer_size().unwrap_or(1920) as usize;

    let mut cap_client_audio = cap_dev
        .get_iaudioclient()
        .map_err(|e| format!("Microphone audio client failed: {e}"))?;
    let cap_mix = cap_client_audio
        .get_mixformat()
        .map_err(|e| format!("Microphone format query failed: {e}"))?;
    let cap_sr = cap_mix.get_samplespersec().max(8_000);
    let cap_ch = (cap_mix.get_nchannels() as usize).clamp(1, 8);
    let cap_fmt = WaveFormat::new(32, 32, SampleType::Float, cap_sr as usize, cap_ch, None);
    cap_client_audio
        .initialize_client(
            &cap_fmt,
            Direction::Capture,
            StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 200_000,
            },
            None,
        )
        .map_err(|e| format!("Microphone stream init failed: {e}"))?;
    let _cap_event = cap_client_audio
        .set_get_eventhandle()
        .map_err(|e| format!("Microphone event handle failed: {e}"))?;
    let cap_capture = cap_client_audio
        .get_audiocaptureclient()
        .map_err(|e| format!("Microphone capture handle failed: {e}"))?;

    render_client_audio
        .start_stream()
        .map_err(|e| format!("Could not start speaker stream: {e}"))?;
    cap_client_audio
        .start_stream()
        .map_err(|e| format!("Could not start microphone stream: {e}"))?;

    let result = (|| -> Result<SpeakerCalibrationResult, String> {
        let mut render_queue: VecDeque<u8> = VecDeque::new();
        let mut cap_bytes: VecDeque<u8> = VecDeque::new();
        let mut mono_buf: Vec<f32> = Vec::with_capacity(cap_sr as usize);
        let mut phase = 0.0_f64;

        let pump_io = |render_queue: &mut VecDeque<u8>,
                       cap_bytes: &mut VecDeque<u8>,
                       mono_buf: &mut Vec<f32>,
                       duration: Duration|
         -> Result<(), String> {
            let deadline = Instant::now() + duration;
            while Instant::now() < deadline {
                if cancel_flag.load(Ordering::Acquire) {
                    return Err("Calibration cancelled.".to_owned());
                }
                let _ = render_event.wait_for_event(15);
                let padding = render_client_audio.get_current_padding().unwrap_or(0) as usize;
                let avail = render_buf_frames.saturating_sub(padding);
                let frame_bytes = render_ch * 4;
                if avail > 0 {
                    let queued_frames = render_queue.len() / frame_bytes;
                    let write_frames = avail.min(queued_frames);
                    if write_frames > 0 {
                        render_writer
                            .write_to_device_from_deque(write_frames, render_queue, None)
                            .map_err(|e| format!("Speaker playback error: {e}"))?;
                    } else if render_queue.is_empty() {
                        // Keep stream fed with silence between phases
                        let pad_frames = avail.min(256);
                        let mut silence = VecDeque::from(vec![0_u8; pad_frames * frame_bytes]);
                        let _ = render_writer.write_to_device_from_deque(
                            pad_frames,
                            &mut silence,
                            None,
                        );
                    }
                }
                drain_capture_mono(&cap_capture, cap_bytes, cap_ch, mono_buf)?;
            }
            Ok(())
        };

        // Phase 0: Ambient noise floor (450 ms)
        on_progress(CalibrationProgress {
            step_index: 0,
            total_steps: CALIBRATION_STEPS.len(),
            current_percent: 0,
            message: "Measuring room noise floor...".to_owned(),
        });
        append_silence(&mut render_queue, render_sr, render_ch, 450);
        pump_io(
            &mut render_queue,
            &mut cap_bytes,
            &mut mono_buf,
            Duration::from_millis(450),
        )?;
        let ambient_metrics = analyze_calibration_window(&mono_buf, cap_sr as f32);
        let ambient_1k_db = 20.0 * ambient_metrics.fund_mag.max(1.0e-7).log10();

        let mut prev_step: Option<CalibratedStepSample> = None;
        let mut baseline_thd: Option<f32> = None;
        let mut peak_thd = 0.0_f32;
        let mut first_snr_db = 0.0_f32;
        let mut stop_reason = CalibrationStopReason::ReachedTestCap;
        let mut clean_max_percent = CALIBRATION_TEST_CAP_PERCENT;

        for (idx, &step_pct) in CALIBRATION_STEPS.iter().enumerate() {
            if cancel_flag.load(Ordering::Acquire) {
                return Err("Calibration cancelled.".to_owned());
            }
            on_progress(CalibrationProgress {
                step_index: idx + 1,
                total_steps: CALIBRATION_STEPS.len(),
                current_percent: step_pct,
                message: format!("Testing {step_pct}%..."),
            });

            render_queue.clear();
            mono_buf.clear();
            cap_bytes.clear();

            let amp = (CALIBRATION_BASE_AMP * (f32::from(step_pct) / 100.0)).min(1.0);
            append_sine_step(
                &mut render_queue,
                &mut phase,
                render_sr,
                render_ch,
                amp,
                380,
                20,
            );
            append_silence(&mut render_queue, render_sr, render_ch, 60);

            // Wait 140 ms for acoustic settling + buffer latency, discard early samples.
            pump_io(
                &mut render_queue,
                &mut cap_bytes,
                &mut mono_buf,
                Duration::from_millis(140),
            )?;
            mono_buf.clear();
            // Capture 220 ms steady-state tone window.
            pump_io(
                &mut render_queue,
                &mut cap_bytes,
                &mut mono_buf,
                Duration::from_millis(220),
            )?;

            let metrics = analyze_calibration_window(&mono_buf, cap_sr as f32);
            let fund_db = 20.0 * metrics.fund_mag.max(1.0e-7).log10();
            let snr_db = fund_db - ambient_1k_db;
            if idx == 0 {
                first_snr_db = snr_db;
            }
            if idx == 1 && first_snr_db < 6.0 && snr_db < 6.0 {
                return Err(
                    "Speaker tone not heard by mic (headphones on or mic too quiet).".to_owned(),
                );
            }

            if baseline_thd.is_none() && snr_db >= 6.0 {
                baseline_thd = Some(metrics.thd_ratio.max(0.01));
            }
            peak_thd = peak_thd.max(metrics.thd_ratio);

            let current = CalibratedStepSample {
                boost_percent: step_pct,
                fund_db,
                thd_ratio: metrics.thd_ratio,
            };

            if let Some(reason) =
                evaluate_step_limit(prev_step.as_ref(), &current, baseline_thd.unwrap_or(0.02))
            {
                stop_reason = reason;
                clean_max_percent = prev_step.map_or(100, |p| p.boost_percent);
                break;
            }

            prev_step = Some(current);
            // Brief quiet gap
            pump_io(
                &mut render_queue,
                &mut cap_bytes,
                &mut mono_buf,
                Duration::from_millis(70),
            )?;
        }

        Ok(SpeakerCalibrationResult {
            endpoint_id: hw.endpoint_id,
            friendly_name: hw.friendly_name,
            clean_max_percent,
            stop_reason,
            baseline_thd_percent: baseline_thd.unwrap_or(0.0) * 100.0,
            peak_thd_percent: peak_thd * 100.0,
            snr_db: first_snr_db,
        })
    })();

    let _ = render_client_audio.stop_stream();
    let _ = cap_client_audio.stop_stream();
    result
}

#[cfg(not(target_os = "windows"))]
pub fn run_speaker_calibration<F>(
    _cancel_flag: &AtomicBool,
    _on_progress: F,
) -> Result<SpeakerCalibrationResult, String>
where
    F: FnMut(CalibrationProgress),
{
    Err("Calibration is only supported on Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usb_vid_pid_from_instance_id() {
        assert_eq!(
            parse_usb_vid_pid(r"SWD\MMDEVAPI\{0.0.0.00000000}.{1234}"),
            None
        );
        assert_eq!(
            parse_usb_vid_pid(r"USB\VID_046D&PID_0A89&MI_00\7&123456&0&0000"),
            Some((0x046D, 0x0A89))
        );
    }

    #[test]
    fn classifies_speaker_buses_and_scales_by_driver_max_db() {
        let (cls, bus) = classify_device(
            1,
            "HDAUDIO",
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0287",
            "Speakers (Realtek(R) Audio)",
        );
        assert_eq!(cls, SpeakerDeviceClass::LaptopOrInternalSpeaker);
        assert_eq!(bus, "Internal / Analog");
        assert_eq!(estimate_safe_max_percent(cls, 0.0), 300);
        // +6 dB driver headroom (~2x) reduces software boost estimate proportionally
        assert_eq!(estimate_safe_max_percent(cls, 6.0), 150);

        let (bt_cls, bt_bus) = classify_device(
            1,
            "BTHENUM",
            r"BTHENUM\{0000110b-0000-1000-8000-00805f9b34fb}",
            "JBL Flip 6 Stereo",
        );
        assert_eq!(bt_cls, SpeakerDeviceClass::BluetoothSpeaker);
        assert_eq!(bt_bus, "Bluetooth");
        assert_eq!(estimate_safe_max_percent(bt_cls, 0.0), 400);
    }

    #[test]
    fn goertzel_separates_clean_sine_from_harmonic_distortion() {
        let sr = 48_000.0_f32;
        let n = 9600;
        let clean: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                0.5 * (2.0 * std::f32::consts::PI * CALIBRATION_TONE_HZ * t).sin()
            })
            .collect();
        let clean_m = analyze_calibration_window(&clean, sr);
        assert!(clean_m.fund_mag > 0.45);
        assert!(clean_m.thd_ratio < 0.01);

        let distorted: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                0.5 * (2.0 * std::f32::consts::PI * CALIBRATION_TONE_HZ * t).sin()
                    + 0.12 * (2.0 * std::f32::consts::PI * CALIBRATION_TONE_HZ * 2.0 * t).sin()
                    + 0.08 * (2.0 * std::f32::consts::PI * CALIBRATION_TONE_HZ * 3.0 * t).sin()
            })
            .collect();
        let dist_m = analyze_calibration_window(&distorted, sr);
        assert!(dist_m.thd_ratio > 0.20);
    }

    #[test]
    fn detects_acoustic_saturation_and_harmonic_distortion() {
        let s1 = CalibratedStepSample {
            boost_percent: 200,
            fund_db: -20.0,
            thd_ratio: 0.02,
        };
        let s2_linear = CalibratedStepSample {
            boost_percent: 275,
            fund_db: -17.3,
            thd_ratio: 0.022,
        };
        assert_eq!(evaluate_step_limit(Some(&s1), &s2_linear, 0.02), None);

        // Gain doubled (+6 dB), mic only gained +0.8 dB -> saturation
        let s3_saturated = CalibratedStepSample {
            boost_percent: 550,
            fund_db: -16.5,
            thd_ratio: 0.03,
        };
        assert_eq!(
            evaluate_step_limit(Some(&s2_linear), &s3_saturated, 0.02),
            Some(CalibrationStopReason::AcousticSaturation)
        );

        // THD spikes to 12%
        let s3_distorted = CalibratedStepSample {
            boost_percent: 400,
            fund_db: -14.2,
            thd_ratio: 0.12,
        };
        assert_eq!(
            evaluate_step_limit(Some(&s2_linear), &s3_distorted, 0.02),
            Some(CalibrationStopReason::HarmonicDistortion)
        );
    }
}
