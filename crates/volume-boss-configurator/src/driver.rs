use std::io;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
use windows::core::{BOOL, GUID, PCWSTR, w};

const HARDWARE_ID: &str = r"Root\AllTools_VolumeToolsAudio";
const DEVICE_NAME: &str = "Volume Tools";
const REVIEWED_INF: &[u8] = include_bytes!("../../../driver/package/VolumeToolsAudio.inf");
const MEDIA_CLASS: GUID = GUID::from_u128(0x4d36e96c_e325_11ce_bfc1_08002be10318);

struct DeviceSet(HDEVINFO);
impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

fn device_data() -> SP_DEVINFO_DATA {
    SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    }
}

fn owns_hardware_id(bytes: &[u8]) -> bool {
    let words: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    words
        .split(|word| *word == 0)
        .next()
        .is_some_and(|id| String::from_utf16_lossy(id).eq_ignore_ascii_case(HARDWARE_ID))
}

fn string_property(dev: u32, key: &DEVPROPKEY) -> Option<String> {
    let mut data = [0u16; 512];
    let mut bytes = std::mem::size_of_val(&data) as u32;
    let mut kind = DEVPROP_TYPE_EMPTY;
    // SAFETY: the buffer is aligned and CM receives its capacity in bytes.
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            dev,
            key,
            &mut kind,
            Some(data.as_mut_ptr().cast()),
            &mut bytes,
            0,
        )
    };
    if result != CR_SUCCESS || kind != DEVPROP_TYPE_STRING || bytes % 2 != 0 {
        return None;
    }
    let raw = data.get(..bytes as usize / 2)?.strip_suffix(&[0])?;
    String::from_utf16(raw).ok()
}

fn published_inf_name(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower
        .strip_prefix("oem")
        .and_then(|name| name.strip_suffix(".inf"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
}

fn set_friendly_name(set: HDEVINFO, data: &mut SP_DEVINFO_DATA) -> windows::core::Result<()> {
    let value: Vec<u8> = DEVICE_NAME
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    unsafe { SetupDiSetDeviceRegistryPropertyW(set, data, SPDRP_FRIENDLYNAME, Some(&value)) }
}

fn existing_devices(
    flags: SETUP_DI_GET_CLASS_DEVS_FLAGS,
) -> windows::core::Result<(DeviceSet, Vec<SP_DEVINFO_DATA>)> {
    let set = DeviceSet(unsafe {
        SetupDiGetClassDevsW(Some(&MEDIA_CLASS), PCWSTR::null(), None, flags)?
    });
    let mut devices = Vec::new();
    for index in 0.. {
        let mut data = device_data();
        if let Err(error) = unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut data) } {
            if error.code() == ERROR_NO_MORE_ITEMS.to_hresult() {
                break;
            }
            return Err(error);
        }
        let mut buffer = vec![0u8; 4096];
        let mut used = 0;
        if unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                set.0,
                &data,
                SPDRP_HARDWAREID,
                None,
                Some(&mut buffer),
                Some(&mut used),
            )
        }
        .is_ok()
            && owns_hardware_id(&buffer[..(used as usize).min(buffer.len())])
        {
            devices.push(data);
        }
    }
    Ok((set, devices))
}

fn device_start_problem(data: &SP_DEVINFO_DATA) -> io::Result<Option<CM_PROB>> {
    let mut status = CM_DEVNODE_STATUS_FLAGS::default();
    let mut problem = CM_PROB::default();
    let result = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0) };
    if result != CR_SUCCESS {
        return Err(io::Error::other(format!(
            "could not read virtual driver status (CONFIGRET {:#x})",
            result.0
        )));
    }
    Ok((!status.contains(DN_STARTED) || status.contains(DN_HAS_PROBLEM)).then_some(problem))
}

fn verify_device_started(set: HDEVINFO, data: &mut SP_DEVINFO_DATA) -> io::Result<bool> {
    let mut problem = device_start_problem(data)?;
    if problem == Some(CM_PROB_FAILED_START) {
        // A recently removed adapter can still hold the sample driver's single instance.
        std::thread::sleep(std::time::Duration::from_millis(500));
        let restart = unsafe { SetupDiRestartDevices(set, data) };
        problem = device_start_problem(data)?;
        if problem == Some(CM_PROB_FAILED_START) {
            restart.map_err(io::Error::other)?;
        }
    }
    match problem {
        None => Ok(false),
        Some(CM_PROB_NEED_RESTART) => Ok(true),
        Some(problem) => Err(io::Error::other(format!(
            "Windows did not start the virtual audio driver (device problem {:#x})",
            problem.0
        ))),
    }
}

pub fn install(inf: &Path) -> io::Result<bool> {
    if !inf.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "virtual driver INF is missing",
        ));
    }
    let inf = std::path::absolute(inf)?;
    if !inf
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("VolumeToolsAudio.inf"))
        || std::fs::read(&inf)? != REVIEWED_INF
        || !inf.with_extension("cat").is_file()
        || !inf.with_extension("sys").is_file()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unrecognized or incomplete Volume Tools driver package",
        ));
    }
    let hardware = windows::core::HSTRING::from(HARDWARE_ID);
    let inf_wide: Vec<u16> = inf.as_os_str().encode_wide().chain([0]).collect();
    let (existing, devices) = existing_devices(DIGCF_PRESENT).map_err(io::Error::other)?;
    let mut created = None;
    if devices.is_empty() {
        let set = DeviceSet(
            unsafe { SetupDiCreateDeviceInfoList(Some(&MEDIA_CLASS), None) }
                .map_err(io::Error::other)?,
        );
        let mut data = device_data();
        unsafe {
            SetupDiCreateDeviceInfoW(
                set.0,
                w!("Media"),
                &MEDIA_CLASS,
                w!("Volume Tools Virtual Output"),
                None,
                DICD_GENERATE_ID,
                Some(&mut data),
            )
            .map_err(io::Error::other)?;
            let ids: Vec<u8> = HARDWARE_ID
                .encode_utf16()
                .chain([0, 0])
                .flat_map(u16::to_le_bytes)
                .collect();
            SetupDiSetDeviceRegistryPropertyW(set.0, &mut data, SPDRP_HARDWAREID, Some(&ids))
                .map_err(io::Error::other)?;
            set_friendly_name(set.0, &mut data).map_err(io::Error::other)?;
            SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set.0, Some(&data))
                .map_err(io::Error::other)?;
        }
        created = Some((set, data));
    }
    let mut reboot = BOOL::default();
    let result = unsafe {
        UpdateDriverForPlugAndPlayDevicesW(
            None,
            &hardware,
            PCWSTR(inf_wide.as_ptr()),
            INSTALLFLAG_NONINTERACTIVE,
            Some(&mut reboot),
        )
    };
    if let Err(error) = result {
        // Roll back only the node this call created; retain an existing installation.
        if let Some((set, data)) = &created {
            unsafe {
                let _ = SetupDiCallClassInstaller(DIF_REMOVE, set.0, Some(data));
            }
        }
        return Err(io::Error::other(format!(
            "virtual driver installation failed: {error}"
        )));
    }
    let (renamed_set, mut renamed_devices) =
        existing_devices(DIGCF_PRESENT).map_err(io::Error::other)?;
    let mut needs_reboot = reboot.as_bool();
    if renamed_devices.is_empty() && !needs_reboot {
        return Err(io::Error::other(
            "Windows did not expose the installed virtual audio device",
        ));
    }
    for data in &mut renamed_devices {
        set_friendly_name(renamed_set.0, data).map_err(io::Error::other)?;
        if !reboot.as_bool() {
            needs_reboot |= verify_device_started(renamed_set.0, data)?;
        }
    }
    drop(existing);
    Ok(needs_reboot)
}

pub fn remove_devices() -> io::Result<()> {
    let (set, devices) =
        existing_devices(SETUP_DI_GET_CLASS_DEVS_FLAGS(0)).map_err(io::Error::other)?;
    let mut packages = std::collections::BTreeSet::new();
    for data in devices {
        let dev = data.DevInst;
        if !string_property(dev, &DEVPKEY_Device_DriverProvider)
            .is_some_and(|v| v.eq_ignore_ascii_case("All Tools"))
            || !string_property(dev, &DEVPKEY_Device_Service)
                .is_some_and(|v| v.eq_ignore_ascii_case("VolumeToolsAudio"))
        {
            continue;
        }
        // Collect only the package bound to this verified node, never parse a
        // localized listing of unrelated devices or force-remove an in-use INF.
        if let Some(name) = string_property(dev, &DEVPKEY_Device_DriverInfPath)
            .filter(|name| published_inf_name(name))
        {
            packages.insert(name.to_ascii_lowercase());
        }
        unsafe { SetupDiCallClassInstaller(DIF_REMOVE, set.0, Some(&data)) }
            .map_err(io::Error::other)?;
    }
    for name in packages {
        let status = std::process::Command::new("pnputil.exe")
            .args(["/delete-driver", &name])
            .status()?;
        if !status.success() && status.code() != Some(3010) {
            return Err(io::Error::other(format!(
                "Windows retained driver package {name}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn driver_identity_requires_an_exact_multisz_entry() {
        let encoded = |s: &str| {
            s.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>()
        };
        assert!(owns_hardware_id(&encoded(
            "ROOT\\ALLTOOLS_VOLUMETOOLSAUDIO\0other\0\0"
        )));
        assert!(!owns_hardware_id(&encoded(
            "Root\\sysvad_ComponentizedAudioSample\0\0"
        )));
        assert!(!owns_hardware_id(&encoded("HDAUDIO\\Realtek\0\0")));
        assert!(!owns_hardware_id(&[]));
        assert!(!owns_hardware_id(&encoded(
            "other\0Root\\AllTools_VolumeToolsAudio\0\0"
        )));
    }

    #[test]
    fn only_published_inf_basenames_can_be_removed() {
        assert!(published_inf_name("OEM48.INF"));
        for invalid in [
            "oem.inf",
            "../oem7.inf",
            "oem9.inf /force",
            "componentizedaudiosample.inf",
        ] {
            assert!(!published_inf_name(invalid));
        }
    }

    #[test]
    fn reviewed_package_matches_driver_identity() {
        let words: Vec<_> = REVIEWED_INF
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        let inf = String::from_utf16(&words).unwrap();
        assert!(
            inf.lines()
                .any(|s| s == format!("%Device%=VolumeTools,{HARDWARE_ID}"))
        );
        assert!(inf.contains("AddService=VolumeToolsAudio,"));
        assert!(inf.contains("CatalogFile=VolumeToolsAudio.cat"));
        assert!(!inf.contains("sysvad_ComponentizedAudioSample"));
    }
}
