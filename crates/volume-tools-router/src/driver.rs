//! Read-only PnP checks. Run on discovery threads, never in a render callback.
use std::sync::atomic::{AtomicU32, Ordering};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{HSTRING, w};

const HARDWARE: &str = r"Root\AllTools_VolumeToolsAudio";
const SERVICE: &str = "VolumeToolsAudio";
const LEGACY_HARDWARE: &str = r"Root\sysvad_ComponentizedAudioSample";
const LEGACY_SERVICE: &str = "sysvad_componentizedaudiosample";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Adapter {
    Native,
    Legacy,
    OtherVirtual,
    Other,
}

fn classify(hardware: &str, service: &str, provider: &str) -> Adapter {
    let ours = provider.eq_ignore_ascii_case("All Tools");
    let native = hardware.eq_ignore_ascii_case(HARDWARE);
    let legacy = hardware.eq_ignore_ascii_case(LEGACY_HARDWARE);
    if ours && native && service.eq_ignore_ascii_case(SERVICE) {
        Adapter::Native
    } else if ours && legacy && service.eq_ignore_ascii_case(LEGACY_SERVICE) {
        Adapter::Legacy
    } else if native
        || legacy
        || service.eq_ignore_ascii_case(SERVICE)
        || service.eq_ignore_ascii_case(LEGACY_SERVICE)
    {
        Adapter::OtherVirtual
    } else {
        Adapter::Other
    }
}

fn node(id: &str) -> Option<u32> {
    let mut dev = 0;
    // SAFETY: CM only writes one DEVINST. The instance string lives through the call.
    let result =
        unsafe { CM_Locate_DevNodeW(&mut dev, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) };
    (result == CR_SUCCESS).then_some(dev)
}

fn property(dev: u32, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut bytes = size_of_val(&text) as u32;
    let mut kind = DEVPROP_TYPE_EMPTY;
    // SAFETY: aligned buffer, size in bytes. Oversized or missing properties fail closed.
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            dev,
            key,
            &mut kind,
            Some(text.as_mut_ptr().cast()),
            &mut bytes,
            0,
        )
    };
    if result != CR_SUCCESS || kind != expected || bytes % 2 != 0 {
        return None;
    }
    // Only the primary hardware ID is accepted, never a compatible ID.
    let value = text.get(..bytes as usize / 2)?.split(|&c| c == 0).next()?;
    String::from_utf16(value).ok()
}

fn adapter(dev: u32) -> Adapter {
    let service = property(dev, &DEVPKEY_Device_Service, DEVPROP_TYPE_STRING).unwrap_or_default();
    let hardware =
        property(dev, &DEVPKEY_Device_HardwareIds, DEVPROP_TYPE_STRING_LIST).unwrap_or_default();
    let provider =
        property(dev, &DEVPKEY_Device_DriverProvider, DEVPROP_TYPE_STRING).unwrap_or_default();
    classify(&hardware, &service, &provider)
}

pub(super) fn endpoint(id: &str) -> Adapter {
    // Windows Core Audio endpoints are software devices parented by the adapter.
    let Some(child) = node(&format!(r"SWD\MMDEVAPI\{id}")) else {
        return Adapter::Other;
    };
    let mut parent = 0;
    // SAFETY: parent points at a valid output DEVINST.
    if unsafe { CM_Get_Parent(&mut parent, child, 0) } == CR_SUCCESS {
        adapter(parent)
    } else {
        Adapter::Other
    }
}

const UNKNOWN: u32 = u32::MAX;
const MISSING: u32 = u32::MAX - 1;
static PROBLEM: AtomicU32 = AtomicU32::new(UNKNOWN);

fn read_problem() -> Option<u32> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut len = 0;
    // SAFETY: query the list length first, then let CM bound the write to the supplied slice.
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, w!("ROOT"), flags) } != CR_SUCCESS {
        return None;
    }
    let mut ids = vec![0u16; len as usize];
    if unsafe { CM_Get_Device_ID_ListW(w!("ROOT"), &mut ids, flags) } != CR_SUCCESS {
        return None;
    }
    let mut legacy = MISSING;
    for raw in ids.split(|&c| c == 0).filter(|s| !s.is_empty()) {
        let Some(dev) = node(&String::from_utf16_lossy(raw)) else {
            continue;
        };
        let kind = adapter(dev);
        if !matches!(kind, Adapter::Native | Adapter::Legacy) {
            continue;
        }
        let mut status = CM_DEVNODE_STATUS_FLAGS::default();
        let mut problem = CM_PROB::default();
        // SAFETY: both outputs are valid, independent local values.
        if unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, dev, 0) } != CR_SUCCESS {
            continue;
        }
        if kind == Adapter::Native {
            return Some(problem.0);
        }
        legacy = problem.0;
    }
    Some(legacy)
}

pub(super) fn refresh_problem() {
    PROBLEM.store(read_problem().unwrap_or(UNKNOWN), Ordering::Relaxed);
}

fn explain(code: u32) -> String {
    match code {
        UNKNOWN => "Audio route inactive".to_owned(),
        MISSING => "Volume Tools driver missing".to_owned(),
        0 => "Volume Tools output unavailable".to_owned(),
        52 => "Driver signature blocked (Code 52)".to_owned(),
        n => format!("Driver unavailable (Code {n})"),
    }
}

pub fn route_diagnostic() -> String {
    explain(PROBLEM.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_identity_requires_matching_hardware_service_and_provider() {
        assert_eq!(classify(HARDWARE, SERVICE, "All Tools"), Adapter::Native);
        assert_eq!(
            classify(LEGACY_HARDWARE, LEGACY_SERVICE, "ALL TOOLS"),
            Adapter::Legacy
        );
        assert_eq!(
            classify(LEGACY_HARDWARE, LEGACY_SERVICE, "Microsoft"),
            Adapter::OtherVirtual
        );
        assert_eq!(
            classify(HARDWARE, LEGACY_SERVICE, "All Tools"),
            Adapter::OtherVirtual
        );
        assert_eq!(
            classify("Speakers (Volume Tools)", SERVICE, "All Tools"),
            Adapter::OtherVirtual
        );
        assert_eq!(classify(HARDWARE, SERVICE, ""), Adapter::OtherVirtual);
        assert_eq!(
            classify("Other SysVAD", "Other", "All Tools"),
            Adapter::Other
        );
    }

    #[test]
    fn missing_driver_is_distinct_from_signature_failure() {
        assert!(explain(52).contains("Code 52"));
        assert!(explain(MISSING).contains("missing"));
        assert_ne!(explain(0), explain(52));
    }
}
