//! Output discovery and volume diagnostics, called on the device monitor thread only.
use super::live::{is_any_virtual_endpoint, is_bluetooth_or_headphone, is_voice_profile};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use wasapi::{DeviceEnumerator, Direction};
use windows::Win32::Media::Audio::{
    Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::HSTRING;

#[derive(Debug, Clone, Default)]
pub struct Outputs {
    pub devices: Vec<(String, String)>,
    pub active: String,
    pub raw: bool,
    pub level: Option<Level>,
    /// Format opened by the router. The endpoint mix below can differ.
    pub active_mask: u32,
    pub fallback: bool,
    pub mix_rate: u32,
    pub mix_bits: u16,
    pub mix_float: bool,
    pub device_format: Option<crate::DeviceFormat>,
}

// Captured once during negotiation. Never call the driver to refresh this
// on the audio thread or infer hardware/codec resolution from the PCM mix.
#[derive(Clone, Copy, Default)]
pub(super) struct RouteFormat {
    pub active_mask: u32,
    pub fallback: bool,
    pub mix_rate: u32,
    pub mix_bits: u16,
    pub mix_float: bool,
}

impl RouteFormat {
    pub fn from_mix(mix: Option<&wasapi::WaveFormat>, active_mask: u32) -> Self {
        let Some(mix) = mix else {
            return Self { active_mask, ..Self::default() };
        };
        let bits = mix.get_bitspersample();
        let kind = mix.get_subformat().ok();
        let mix_bits = match (kind, mix.get_validbitspersample()) {
            (None, _) => 0,
            (_, valid) if valid > 0 && valid <= bits => valid,
            _ => bits,
        };
        Self {
            active_mask,
            fallback: active_mask == crate::CHANNEL_MASK_STEREO
                && (mix.get_nchannels() != 2
                    || !matches!(mix.get_dwchannelmask(), 0 | crate::CHANNEL_MASK_STEREO)),
            mix_rate: mix.get_samplespersec(),
            mix_bits,
            mix_float: kind == Some(wasapi::SampleType::Float),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Level {
    pub hardware: bool,
    pub muted: bool,
    pub current: f32,
    pub min: f32,
    pub max: f32,
}

static VIEW: Mutex<Option<Outputs>> = Mutex::new(None);
static REQUEST: Mutex<Option<String>> = Mutex::new(None);
// Keep the selected endpoint across a short disconnect. Its Windows ID is
// validated against each new inventory before it can be opened.
static CHOSEN: Mutex<Option<String>> = Mutex::new(None);

pub(super) fn choose_output(id: &str) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.to_owned());
}
pub(super) fn chosen() -> Option<String> {
    CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn routed_output_id() -> Option<String> {
    VIEW.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|view| view.active.clone())
        .filter(|id| !id.is_empty())
}

// Windows device callbacks can arrive in bursts. Mark the cache dirty
// without enumerating devices in a COM callback or on the audio thread.
static DEVICES_CHANGED: AtomicBool = AtomicBool::new(true);
static LEVEL_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn notify_output_change() {
    DEVICES_CHANGED.store(true, Ordering::Release);
}

pub(super) fn take_output_change() -> bool {
    DEVICES_CHANGED.swap(false, Ordering::AcqRel)
}

pub(super) fn take_level_request() -> bool {
    LEVEL_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn output_snapshot() -> Outputs {
    LEVEL_REQUESTED.store(true, Ordering::Release);
    VIEW.lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

pub fn select_output(id: &str) {
    *REQUEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.to_owned());
    notify_output_change();
}

pub(super) fn clear() {
    *VIEW.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn level_for(id: &str) -> windows::core::Result<Level> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = en.GetDevice(&HSTRING::from(id))?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
        volume.GetVolumeRange(&mut min, &mut max, &mut step)?;
        Ok(Level {
            hardware: volume.QueryHardwareSupport()? & 1 != 0,
            current: volume.GetMasterVolumeLevel()?,
            muted: volume.GetMute()?.as_bool(),
            min,
            max,
        })
    }
}

pub(super) fn physical_outputs(
    devices: impl IntoIterator<Item = (String, String)>,
) -> Vec<(String, String)> {
    let mut available: Vec<_> = devices
        .into_iter()
        .filter(|(id, name)| {
            !id.is_empty() && !name.trim().is_empty() && !is_any_virtual_endpoint(name)
        })
        .collect();
    // Never hide a usable Bluetooth headset just because laptop speakers exist.
    // Low-bandwidth voice profiles stay selectable but rank last for auto-routing.
    available.sort_by_key(|(_, name)| is_voice_profile(name));
    available
}

pub(super) fn discover(en: &DeviceEnumerator) -> Result<Vec<(String, String)>, String> {
    let devices = en
        .get_device_collection(Direction::Render)
        .map_err(|e| e.to_string())?;
    Ok(physical_outputs(devices.into_iter().flatten().filter_map(
        |d| {
            let id = d.get_id().ok()?;
            let name = d.get_friendlyname().ok()?;
            (!super::live::virtual_or_reserved(&id, &name)).then_some((id, name))
        },
    )))
}

pub(super) fn choose(
    devices: &[(String, String)],
    default: Option<&str>,
    preferred: Option<&str>,
) -> Option<String> {
    let find = |id: &str| devices.iter().find(|(x, _)| x == id);
    let music = |item: &&(String, String)| !is_voice_profile(&item.1);
    default
        .and_then(find)
        .filter(music)
        .or_else(|| preferred.and_then(find).filter(music))
        .or_else(|| {
            devices
                .iter()
                .filter(music)
                .find(|(_, n)| is_bluetooth_or_headphone(n))
        })
        .or_else(|| devices.iter().find(music))
        .or_else(|| default.and_then(find))
        .or_else(|| devices.first())
        .map(|(id, _)| id.clone())
}

pub(super) fn next_output(
    devices: &[(String, String)],
    current: &str,
    explicit: Option<&str>,
    previous: &std::collections::HashSet<String>,
) -> Option<String> {
    if let Some(id) = explicit
        && devices.iter().any(|(x, _)| x == id)
    {
        return (id != current).then(|| id.to_string());
    }
    // Compare with the last scan rather than the route-start inventory:
    // replugging the same jack or BT device presents the same Windows ID.
    devices
        .iter()
        .filter(|(id, name)| id != current && !previous.contains(id) && !is_voice_profile(name))
        .min_by_key(|(_, name)| !is_bluetooth_or_headphone(name))
        .map(|(id, _)| id.clone())
}

pub(super) fn publish(
    active: &str,
    devices: &[(String, String)],
    refresh_level: bool,
    raw: bool,
    format: RouteFormat,
) -> Option<String> {
    // Cache even an unavailable property until this route reopens. Read
    // device properties outside VIEW so a slow driver cannot stall the UI.
    let previous = VIEW.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|old| !active.is_empty() && old.active == active)
        .map(|old| (old.device_format, old.level.clone()));
    let (device_format, mut level) = previous.unwrap_or_else(|| {
        let format = if active.is_empty() { None } else { crate::device_format::read(active) };
        (format, None)
    });
    if refresh_level {
        level = level_for(active).ok();
    }
    *VIEW.lock().unwrap_or_else(|e| e.into_inner()) = Some(Outputs {
        active: active.to_owned(),
        devices: devices.to_vec(),
        level,
        raw,
        active_mask: format.active_mask,
        fallback: format.fallback,
        mix_rate: format.mix_rate,
        mix_bits: format.mix_bits,
        mix_float: format.mix_float,
        device_format,
    });
    let requested = REQUEST.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    if !devices.iter().any(|(dev, _)| dev == &requested) {
        return None;
    }
    choose_output(&requested);
    (requested != active).then_some(requested)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stream_mask_and_mix_resolution_are_independent() {
        use wasapi::{SampleType, WaveFormat};
        let mix = WaveFormat::new(32, 24, SampleType::Int, 48_000, 8, Some(crate::CHANNEL_MASK_5_1_2));
        let surround = RouteFormat::from_mix(Some(&mix), crate::CHANNEL_MASK_5_1_2);
        assert_eq!((surround.mix_rate, surround.mix_bits), (48_000, 24));
        assert!(!surround.mix_float && !surround.fallback);
        let stereo = RouteFormat::from_mix(Some(&mix), crate::CHANNEL_MASK_STEREO);
        assert!(stereo.fallback);
        assert_eq!(stereo.active_mask, 3);
        let float = WaveFormat::new(32, 32, SampleType::Float, 44_100, 2, Some(3));
        let stereo = RouteFormat::from_mix(Some(&float), 3);
        assert_eq!((stereo.mix_rate, stereo.mix_bits), (44_100, 32));
        assert!(stereo.mix_float && !stereo.fallback);
        let unknown = RouteFormat::from_mix(None, 3);
        assert_eq!((unknown.mix_rate, unknown.mix_bits), (0, 0));
    }
    #[test]
    fn wired_usb_and_bluetooth_follow_selection_and_unplug() {
        let mut devices = physical_outputs(
            [
                ("v", "Volume Tools"),
                ("jack", "Kulaklık (Realtek)"),
                ("bt", "Headphones (Bluetooth Stereo)"),
                ("call", "Bluetooth Hands-Free AG Audio"),
                ("dac", "Speakers (USB DAC)"),
                ("tv", "HDMI Audio"),
            ]
            .map(|(id, name)| (id.to_owned(), name.to_owned())),
        );
        assert_eq!(devices.len(), 5);
        assert_eq!(devices.last().unwrap().0, "call");
        assert_eq!(
            choose(&devices, Some("v"), Some("dac")).as_deref(),
            Some("dac")
        );
        assert_eq!(
            choose(&devices, Some("bt"), Some("dac")).as_deref(),
            Some("bt")
        );
        assert_eq!(
            choose(&devices, Some("tv"), Some("jack")).as_deref(),
            Some("tv")
        );
        devices.retain(|(id, _)| id != "bt");
        assert_eq!(
            choose(&devices, Some("v"), Some("bt")).as_deref(),
            Some("jack")
        );
        assert_eq!(choose(&[], None, None), None);
    }
    #[test]
    fn twenty_reconnections_preserve_explicit_output_and_fallback() {
        for name in [
            "Headphones (Bluetooth Stereo)",
            "USB DAC",
            "Kulaklık (Realtek)",
            "HDMI Audio",
        ] {
            let mut devices = vec![("internal".to_owned(), "Speakers".to_owned())];
            for i in 0..20 {
                let id = format!("external-{i}");
                devices.push((id.clone(), name.to_owned()));
                assert_eq!(
                    choose(&devices, Some("virtual"), Some(&id)),
                    Some(id.clone())
                );
                devices.pop();
                assert_eq!(
                    choose(&devices, Some("virtual"), Some(&id)).as_deref(),
                    Some("internal")
                );
            }
        }
    }

    #[test]
    fn device_arrival_manual_selection_and_replug() {
        let sp = ("sp".into(), "Speakers".into());
        let mut previous = std::collections::HashSet::from(["sp".to_string()]);
        let both = physical_outputs([
            sp,
            ("call".into(), "Bluetooth Hands-Free AG Audio".into()),
            ("bt".into(), "Headphones Stereo".into()),
        ]);
        assert_eq!(
            next_output(&both, "sp", None, &previous).as_deref(),
            Some("bt")
        );
        assert_eq!(next_output(&both, "sp", Some("sp"), &previous), None);
        assert_eq!(
            next_output(&both, "sp", Some("call"), &previous).as_deref(),
            Some("call")
        );
        previous.insert("bt".into());
        assert_eq!(next_output(&both, "sp", None, &previous), None);
        previous.remove("bt");
        assert_eq!(
            next_output(&both, "sp", None, &previous).as_deref(),
            Some("bt")
        );
        assert_eq!(
            next_output(&both, "sp", Some("bt"), &previous).as_deref(),
            Some("bt")
        );
    }
    #[test]
    fn voice_is_a_fallback_only_until_music_profile_connects() {
        let call = ("call".to_string(), "Kulaklık (Eller Serbest)".to_string());
        let mut d = physical_outputs([call]);
        assert_eq!(choose(&d, None, None).as_deref(), Some("call"));
        d.push(("music".into(), "Bluetooth Stereo".into()));
        assert_eq!(
            choose(&physical_outputs(d), Some("call"), None).as_deref(),
            Some("music")
        );
    }
}
