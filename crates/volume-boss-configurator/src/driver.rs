use std::io;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
use windows::core::{BOOL, GUID, PCWSTR, w};
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};

const HARDWARE_ID: &str = r"Root\sysvad_ComponentizedAudioSample";
const DEVICE_NAME: &str = "Volume Tools";
const ENDPOINT_NAME_PROPERTY: &str = "{b3f8fa53-0004-438e-9003-51a46e139bfc},6";
const LEGACY_ENDPOINT_NAME: &str = "Virtual Audio Device (WDM) - Tablet Sample";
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
        .any(|part| String::from_utf16_lossy(part).eq_ignore_ascii_case(HARDWARE_ID))
}

fn set_friendly_name(set: HDEVINFO, data: &mut SP_DEVINFO_DATA) -> windows::core::Result<()> {
    let value: Vec<u8> = DEVICE_NAME
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    unsafe { SetupDiSetDeviceRegistryPropertyW(set, data, SPDRP_FRIENDLYNAME, Some(&value)) }
}

fn rename_audio_endpoints() -> io::Result<usize> {
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    let render = machine.open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render",
        KEY_READ,
    )?;
    let mut renamed = 0;
    for endpoint in render.enum_keys().flatten() {
        let path = format!(r"{endpoint}\Properties");
        let Ok(properties) = render.open_subkey_with_flags(path, KEY_READ | KEY_SET_VALUE) else {
            continue;
        };
        let current = properties
            .get_value::<String, _>(ENDPOINT_NAME_PROPERTY)
            .unwrap_or_default();
        if current.eq_ignore_ascii_case(LEGACY_ENDPOINT_NAME)
            || current.eq_ignore_ascii_case(DEVICE_NAME)
        {
            properties.set_value(ENDPOINT_NAME_PROPERTY, &DEVICE_NAME)?;
            let _ = properties.set_value("{a45c254e-df1c-4efd-8020-67d146a850e0},2", &"Speakers");
            let _ = properties.set_value(
                "{a45c254e-df1c-4efd-8020-67d146a850e0},14",
                &"Speakers (Volume Tools)",
            );
            renamed += 1;
        }
    }
    Ok(renamed)
}

fn disable_test_tone_generator() {
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    let subkeys = [
        r"SYSTEM\CurrentControlSet\Services\sysvad_componentizedaudiosample",
        r"SYSTEM\CurrentControlSet\Services\sysvad_componentizedaudiosample\Parameters",
    ];
    for subkey in subkeys {
        if let Ok((key, _)) = machine.create_subkey(subkey) {
            let _ = key.set_value("DisableToneGenerator", &1u32);
        }
    }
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
            w!("Root\\sysvad_ComponentizedAudioSample"),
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
    disable_test_tone_generator();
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
    if needs_reboot {
        return Ok(true);
    }
    // The signed sample driver owns its endpoint string. Override only the exact
    // legacy endpoint property after installation, without modifying the signed INF/CAT.
    for _ in 0..10 {
        if rename_audio_endpoints().unwrap_or(0) > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    drop(existing);
    Ok(false)
}

pub fn remove_devices() -> io::Result<()> {
    let (set, devices) =
        existing_devices(SETUP_DI_GET_CLASS_DEVS_FLAGS(0)).map_err(io::Error::other)?;
    for data in devices {
        unsafe { SetupDiCallClassInstaller(DIF_REMOVE, set.0, Some(&data)) }
            .map_err(io::Error::other)?;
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
            "other\0ROOT\\SYSVAD_COMPONENTIZEDAUDIOSAMPLE\0\0"
        )));
        assert!(!owns_hardware_id(&encoded(
            "Root\\sysvad_ComponentizedAudioSample_Other\0\0"
        )));
        assert!(!owns_hardware_id(&encoded("HDAUDIO\\Realtek\0\0")));
        assert!(!owns_hardware_id(&[]));
    }
}
