#[cfg(windows)]
use volume_tools_router::SpeakerHardwareInfo;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalibratedDeviceProfile {
    pub clean_max_percent: u16,
    pub stop_reason: String,
    pub friendly_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeakerCeilingSummary {
    pub clean_max_percent: u16,
    pub live_headroom_max: Option<u16>,
    pub is_calibrated: bool,
    pub source_badge: &'static str,
    pub is_exceeded: bool,
    pub is_live_clipping: bool,
}

pub fn sanitize_endpoint_key(endpoint_id: &str) -> String {
    let cleaned: String = endpoint_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '{' | '}' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "default".to_owned()
    } else {
        cleaned.chars().take(180).collect()
    }
}

#[cfg(windows)]
pub fn read_system_model() -> Option<String> {
    let hklm = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);
    let bios = hklm.open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS").ok()?;
    let mfg: String = bios
        .get_value::<String, _>("SystemManufacturer")
        .unwrap_or_default()
        .trim()
        .to_owned();
    let prod: String = bios
        .get_value::<String, _>("SystemProductName")
        .unwrap_or_default()
        .trim()
        .to_owned();

    let combined = match (mfg.is_empty(), prod.is_empty()) {
        (true, true) => return None,
        (false, true) => mfg,
        (true, false) => prod,
        (false, false) => {
            if prod
                .to_ascii_lowercase()
                .starts_with(&mfg.to_ascii_lowercase())
            {
                prod
            } else {
                format!("{mfg} {prod}")
            }
        }
    };
    let lower = combined.to_ascii_lowercase();
    if lower.contains("to be filled") || lower.contains("default string") {
        None
    } else {
        Some(combined)
    }
}

#[cfg(not(windows))]
pub fn read_system_model() -> Option<String> {
    None
}

#[cfg(windows)]
pub fn load_device_profile(endpoint_id: &str) -> Option<CalibratedDeviceProfile> {
    if endpoint_id.trim().is_empty() {
        return None;
    }
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let path = format!(
        r"Software\Volume Tools\DeviceProfiles\{}",
        sanitize_endpoint_key(endpoint_id)
    );
    let key = user.open_subkey(&path).ok()?;
    let raw_max = key.get_value::<u32, _>("CalibratedMaxPercent").ok()?;
    let clean_max_percent = u16::try_from(raw_max).ok()?.clamp(100, 1000);
    let stop_reason = key
        .get_value::<String, _>("CalibratedReason")
        .unwrap_or_else(|_| "Calibrated".to_owned());
    let friendly_name = key
        .get_value::<String, _>("FriendlyName")
        .unwrap_or_default();
    Some(CalibratedDeviceProfile {
        clean_max_percent,
        stop_reason,
        friendly_name,
    })
}

#[cfg(not(windows))]
pub fn load_device_profile(_endpoint_id: &str) -> Option<CalibratedDeviceProfile> {
    None
}

#[cfg(windows)]
pub fn save_device_profile(
    endpoint_id: &str,
    profile: &CalibratedDeviceProfile,
) -> std::io::Result<()> {
    if endpoint_id.trim().is_empty() {
        return Ok(());
    }
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let path = format!(
        r"Software\Volume Tools\DeviceProfiles\{}",
        sanitize_endpoint_key(endpoint_id)
    );
    let (key, _) = user.create_subkey(&path)?;
    key.set_value(
        "CalibratedMaxPercent",
        &u32::from(profile.clean_max_percent),
    )?;
    key.set_value("CalibratedReason", &profile.stop_reason)?;
    key.set_value("FriendlyName", &profile.friendly_name)?;
    Ok(())
}

#[cfg(not(windows))]
pub fn save_device_profile(
    _endpoint_id: &str,
    _profile: &CalibratedDeviceProfile,
) -> std::io::Result<()> {
    Ok(())
}

#[cfg(windows)]
#[allow(dead_code)]
pub fn clear_device_profile(endpoint_id: &str) -> std::io::Result<()> {
    if endpoint_id.trim().is_empty() {
        return Ok(());
    }
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let path = format!(
        r"Software\Volume Tools\DeviceProfiles\{}",
        sanitize_endpoint_key(endpoint_id)
    );
    let _ = user.delete_subkey_all(&path);
    Ok(())
}

#[cfg(not(windows))]
pub fn clear_device_profile(_endpoint_id: &str) -> std::io::Result<()> {
    Ok(())
}

pub fn update_live_headroom(
    prev_smoothed: Option<u16>,
    current_boost_percent: u16,
    output_peak: f32,
) -> Option<u16> {
    if current_boost_percent < 50 || !output_peak.is_finite() || output_peak <= 0.02 {
        return prev_smoothed;
    }
    let gain = f32::from(current_boost_percent) / 100.0;
    let in_peak = (output_peak / gain).max(0.001);
    let raw_digital_max = ((100.0 / in_peak).floor() as u16).clamp(100, 1000);
    let snapped_raw = ((raw_digital_max + 12) / 25) * 25;
    let snapped_raw = snapped_raw.clamp(100, 1000);

    let next = match prev_smoothed {
        None => snapped_raw,
        Some(prev) => {
            if output_peak > 1.0 && snapped_raw < prev {
                // Fast reaction when signal actually clips
                ((f32::from(prev) * 0.4 + f32::from(snapped_raw) * 0.6).round() as u16)
                    .clamp(100, 1000)
            } else if snapped_raw < prev {
                ((f32::from(prev) * 0.65 + f32::from(snapped_raw) * 0.35).round() as u16)
                    .clamp(100, 1000)
            } else {
                ((f32::from(prev) * 0.85 + f32::from(snapped_raw) * 0.15).round() as u16)
                    .clamp(100, 1000)
            }
        }
    };
    Some((((next + 12) / 25) * 25).clamp(100, 1000))
}

#[cfg(windows)]
pub fn compute_ceiling_summary(
    hw: Option<&SpeakerHardwareInfo>,
    calibrated: Option<&CalibratedDeviceProfile>,
    live_headroom_max: Option<u16>,
    current_volume: u16,
    output_peak: f32,
) -> SpeakerCeilingSummary {
    let (clean_max_percent, is_calibrated, source_badge) = if let Some(cal) = calibrated {
        (cal.clean_max_percent, true, "Calibrated")
    } else if let Some(info) = hw {
        (info.estimated_safe_max_percent, false, "Hardware Est.")
    } else {
        (400, false, "Default Est.")
    };

    SpeakerCeilingSummary {
        clean_max_percent,
        live_headroom_max,
        is_calibrated,
        source_badge,
        is_exceeded: current_volume > clean_max_percent,
        is_live_clipping: output_peak.is_finite() && output_peak > 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_endpoint_ids_for_registry_subkey() {
        assert_eq!(
            sanitize_endpoint_key(r"{0.0.0.00000000}.{abc-123}\foo/bar"),
            "{0.0.0.00000000}.{abc-123}_foo_bar"
        );
        assert_eq!(sanitize_endpoint_key(""), "default");
    }

    #[test]
    fn live_headroom_drops_when_signal_clips_above_unity() {
        // At 400% boost with output_peak = 2.0 -> input peak is 0.5 -> clean max is 200%.
        let h1 = update_live_headroom(None, 400, 2.0);
        assert_eq!(h1, Some(200));

        // At 200% boost with output_peak = 0.5 -> input peak is 0.25 -> raw clean max is 400%.
        let h2 = update_live_headroom(h1, 200, 0.5);
        assert!(h2.unwrap() >= 200 && h2.unwrap() <= 400);
    }
}
