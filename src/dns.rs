use std::mem::{size_of, transmute};
use std::net::IpAddr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_BUFFER_OVERFLOW, HWND, NO_ERROR, RPC_E_CHANGED_MODE, WAIT_OBJECT_0,
};
use windows::Win32::NetworkManagement::IpHelper::{
    ConvertInterfaceLuidToGuid, DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1,
    DNS_SETTING_IPV6, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{GUID, PCWSTR, s, w};

pub const FILTER_DNS_IPV4: &str = "94.140.14.14,94.140.15.15";
pub const FILTER_DNS_IPV6: &str = "2a10:50c0::ad1:ff,2a10:50c0::ad2:ff";
pub const CLOUDFLARE_DNS_IPV4: &str = "1.1.1.1,1.0.0.1";
pub const CLOUDFLARE_DNS_IPV6: &str = "2606:4700:4700::1111,2606:4700:4700::1001";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DnsMode {
    #[default]
    Off,
    AdGuard,
    Cloudflare,
}

struct ComApartment {
    uninitialize: bool,
}

impl ComApartment {
    fn enter() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        if hr == RPC_E_CHANGED_MODE {
            return Ok(Self {
                uninitialize: false,
            });
        }
        hr.ok()
            .map(|()| Self { uninitialize: true })
            .map_err(|error| format!("Could not initialize COM for DNS helper: {error}"))
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.uninitialize {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn current_mode() -> DnsMode {
    let Ok(guids) = active_internet_adapter_guids() else {
        return DnsMode::Off;
    };
    if guids.is_empty() {
        return DnsMode::Off;
    }
    let all_adguard = guids.iter().all(|&guid| {
        let v4 = read_dns_servers(guid, false)
            .is_some_and(|servers| dns_matches(&servers, FILTER_DNS_IPV4));
        let v6 = read_dns_servers(guid, true)
            .map(|servers| servers.is_empty() || dns_matches(&servers, FILTER_DNS_IPV6))
            .unwrap_or(true);
        v4 && v6
    });
    if all_adguard {
        return DnsMode::AdGuard;
    }
    let all_cf = guids.iter().all(|&guid| {
        let v4 = read_dns_servers(guid, false)
            .is_some_and(|servers| dns_matches(&servers, CLOUDFLARE_DNS_IPV4));
        let v6 = read_dns_servers(guid, true)
            .map(|servers| servers.is_empty() || dns_matches(&servers, CLOUDFLARE_DNS_IPV6))
            .unwrap_or(true);
        v4 && v6
    });
    if all_cf {
        return DnsMode::Cloudflare;
    }
    DnsMode::Off
}

#[allow(dead_code)]
pub fn is_enabled() -> bool {
    current_mode() != DnsMode::Off
}

pub fn set_mode(mode: DnsMode, owner_hwnd: isize) -> Result<DnsMode, String> {
    let helper = helper_path()?;
    let helper_wide = wide(helper.as_os_str());
    let parameter_wide = wide(match mode {
        DnsMode::Off => "--dns-off",
        DnsMode::AdGuard => "--dns-adguard",
        DnsMode::Cloudflare => "--dns-cloudflare",
    });
    let _com = ComApartment::enter()?;
    let mut execution = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        hwnd: HWND(owner_hwnd as *mut _),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(helper_wide.as_ptr()),
        lpParameters: PCWSTR(parameter_wide.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let launch_res = unsafe { ShellExecuteExW(&mut execution) };
    if let Err(error) = launch_res {
        let code = error.code().0 as u32;
        // 0x800704C7 is HRESULT for ERROR_CANCELLED (user clicked Cancel or No on UAC prompt)
        if code == 0x800704C7 || code == 1223 {
            return Ok(current_mode());
        }
        return Err("Administrator permission required to change DNS settings.".to_owned());
    }
    if execution.hProcess.is_invalid() {
        return Err("DNS helper process did not start.".to_owned());
    }
    let wait = unsafe { WaitForSingleObject(execution.hProcess, INFINITE) };
    let mut exit_code = 1_u32;
    let result = unsafe { GetExitCodeProcess(execution.hProcess, &mut exit_code) };
    unsafe {
        let _ = CloseHandle(execution.hProcess);
    }
    if wait != WAIT_OBJECT_0 {
        return Err("DNS helper process timed out.".to_owned());
    }
    if result.is_err() {
        return Err("Could not verify DNS helper exit code.".to_owned());
    }
    if exit_code != 0 {
        return Err(format!("DNS helper failed (exit code {exit_code})."));
    }
    let actual = current_mode();
    if actual != mode {
        return Err("Adapter DNS settings could not be updated.".to_owned());
    }
    Ok(actual)
}

#[allow(dead_code)]
pub fn set_enabled(enabled: bool, owner_hwnd: isize) -> Result<bool, String> {
    let target = if enabled {
        DnsMode::AdGuard
    } else {
        DnsMode::Off
    };
    set_mode(target, owner_hwnd).map(|m| m != DnsMode::Off)
}

fn active_internet_adapter_guids() -> Result<Vec<GUID>, u32> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut size = 0_u32;
    let mut words = Vec::<u64>::new();
    let mut populated = false;
    for _ in 0..4 {
        let first = unsafe { GetAdaptersAddresses(0, flags, None, None, &mut size) };
        if first == NO_ERROR.0 || size == 0 {
            return Ok(Vec::new());
        }
        if first != ERROR_BUFFER_OVERFLOW.0 {
            return Err(first);
        }

        let word_len = (size as usize).div_ceil(std::mem::size_of::<u64>()).max(1);
        words.resize(word_len, 0);
        let mut allocated_bytes =
            u32::try_from(word_len * std::mem::size_of::<u64>()).unwrap_or(u32::MAX);
        let ptr = words.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let result =
            unsafe { GetAdaptersAddresses(0, flags, None, Some(ptr), &mut allocated_bytes) };
        if result == NO_ERROR.0 {
            populated = true;
            break;
        }
        if result != ERROR_BUFFER_OVERFLOW.0 {
            return Err(result);
        }
        size = allocated_bytes;
    }
    if !populated {
        return Err(ERROR_BUFFER_OVERFLOW.0);
    }

    let first_adapter = words.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();

    let mut adapters = Vec::new();
    let mut current = first_adapter;
    while !current.is_null() {
        let adapter = unsafe { &*current };
        if adapter.OperStatus == IfOperStatusUp
            && adapter.IfType != IF_TYPE_SOFTWARE_LOOPBACK
            && !adapter.FirstGatewayAddress.is_null()
        {
            let mut guid = GUID::zeroed();
            if unsafe { ConvertInterfaceLuidToGuid(&adapter.Luid, &mut guid) } == NO_ERROR {
                adapters.push(guid);
            }
        }
        current = adapter.Next;
    }
    Ok(adapters)
}

type FarProcFn = unsafe extern "system" fn() -> isize;
type GetInterfaceDnsSettingsFn =
    unsafe extern "system" fn(GUID, *mut DNS_INTERFACE_SETTINGS) -> u32;
type FreeInterfaceDnsSettingsFn = unsafe extern "system" fn(*mut DNS_INTERFACE_SETTINGS);

struct DnsSettingsApi {
    get: GetInterfaceDnsSettingsFn,
    free: FreeInterfaceDnsSettingsFn,
}

fn dns_settings_api() -> Option<&'static DnsSettingsApi> {
    static API: OnceLock<Option<DnsSettingsApi>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        // Resolve dynamically so Windows 10 builds earlier than 2004 (19041) still launch cleanly.
        let module = LoadLibraryW(w!("iphlpapi.dll")).ok()?;
        let get_proc = GetProcAddress(module, s!("GetInterfaceDnsSettings"))?;
        let free_proc = GetProcAddress(module, s!("FreeInterfaceDnsSettings"))?;
        Some(DnsSettingsApi {
            get: transmute::<FarProcFn, GetInterfaceDnsSettingsFn>(get_proc),
            free: transmute::<FarProcFn, FreeInterfaceDnsSettingsFn>(free_proc),
        })
    })
    .as_ref()
}

fn read_dns_servers(guid: GUID, ipv6: bool) -> Option<String> {
    let api = dns_settings_api()?;
    let mut settings = DNS_INTERFACE_SETTINGS {
        Version: DNS_INTERFACE_SETTINGS_VERSION1,
        Flags: if ipv6 { u64::from(DNS_SETTING_IPV6) } else { 0 },
        ..Default::default()
    };
    if unsafe { (api.get)(guid, &mut settings) } != NO_ERROR.0 {
        return None;
    }
    let value = if settings.NameServer.0.is_null() {
        String::new()
    } else {
        unsafe { settings.NameServer.to_string() }.unwrap_or_default()
    };
    unsafe { (api.free)(&mut settings) };
    Some(value)
}

fn helper_path() -> Result<PathBuf, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("Could not locate executable: {error}"))?;
    let folder = executable
        .parent()
        .ok_or_else(|| "Install directory not found".to_owned())?;
    find_helper(folder)
        .ok_or_else(|| format!("Configurator binary not found in {}.", folder.display()))
}

fn find_helper(folder: &Path) -> Option<PathBuf> {
    [
        "conf.exe",
        "VolumeToolsConfigurator.exe",
        "volume-tools-configurator.exe",
    ]
    .into_iter()
    .map(|name| folder.join(name))
    .find(|path| path.is_file())
}

fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}

#[derive(Debug, PartialEq, Eq)]
enum DnsToken {
    Ip(IpAddr),
    Raw(String),
}

fn parse_dns_tokens(servers: &str) -> Vec<DnsToken> {
    servers
        .split([',', ';', ' ', '\t', '\r', '\n'])
        .filter(|part| !part.is_empty())
        .map(|part| match part.parse::<IpAddr>() {
            Ok(ip) => DnsToken::Ip(ip),
            Err(_) => DnsToken::Raw(part.to_ascii_lowercase()),
        })
        .collect()
}

fn dns_matches(left: &str, right: &str) -> bool {
    parse_dns_tokens(left) == parse_dns_tokens(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_lookup_accepts_cargo_output_and_prefers_installed_name() {
        let folder =
            std::env::temp_dir().join(format!("volume-tools-helper-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let cargo = folder.join("volume-tools-configurator.exe");
        std::fs::write(&cargo, []).unwrap();
        assert_eq!(find_helper(&folder), Some(cargo));
        let installed = folder.join("conf.exe");
        std::fs::write(&installed, []).unwrap();
        assert_eq!(find_helper(&folder), Some(installed));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(find_helper(&folder), None);
    }

    #[test]
    fn dns_matches_normalizes_separators_and_ipv6_format() {
        assert!(dns_matches("94.140.14.14; 94.140.15.15", FILTER_DNS_IPV4));
        assert!(dns_matches(
            "2A10:50C0:0:0::AD1:FF, 2a10:50c0::ad2:ff",
            FILTER_DNS_IPV6
        ));
        assert!(!dns_matches("", FILTER_DNS_IPV4));
    }

    #[test]
    fn dynamic_dns_api_lookup_works_on_win10_2004_or_newer() {
        let machine = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);
        let build = machine
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        if build >= 19041 {
            assert!(dns_settings_api().is_some());
            let _ = is_enabled();
        } else {
            let _ = dns_settings_api();
        }
    }
}
