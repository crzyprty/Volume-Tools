#[cfg(not(windows))]
compile_error!("volume-tools-configurator only supports Windows");

#[cfg(windows)]
mod driver;

#[cfg(windows)]
mod windows_configurator {
    use std::collections::HashMap;
    use std::env;
    use std::ffi::OsStr;
    use std::fs;
    use std::io::Read;
    use std::io::{self, ErrorKind};
    use std::iter;
    use std::mem::transmute;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::OnceLock;

    use std::net::IpAddr;

    use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::{
        ConvertInterfaceLuidToGuid, DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1,
        DNS_SETTING_IPV6, DNS_SETTING_NAMESERVER, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
        GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK,
        IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::AF_INET6;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{BOOL, GUID, PWSTR, s, w};
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};

    #[link(name = "dnsapi")]
    unsafe extern "system" {
        fn DnsFlushResolverCache() -> BOOL;
    }

    const PREV_DNS_BACKUP_ROOT: &str = r"SOFTWARE\Volume Boss\DnsBackup";
    const DNS_BACKUP_ROOT: &str = r"SOFTWARE\Volume Tools\DnsBackup";
    const TCPIP_INTERFACES: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
    const TCPIP6_INTERFACES: &str =
        r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces";
    const FILTER_DNS_IPV4: &str = "94.140.14.14,94.140.15.15";
    const FILTER_DNS_IPV6: &str = "2a10:50c0::ad1:ff,2a10:50c0::ad2:ff";
    const CLOUDFLARE_DNS_IPV4: &str = "1.1.1.1,1.0.0.1";
    const CLOUDFLARE_DNS_IPV6: &str = "2606:4700:4700::1111,2606:4700:4700::1001";
    const CONTROL_MAGIC: u32 = 0x5642_4F53;
    const CONTROL_ABI: u32 = 8;
    const CONTROL_FILE_SIZE: usize = 96;

    pub fn run() -> Result<(), String> {
        let mut arguments = env::args_os().skip(1);
        let command = arguments
            .next()
            .and_then(|value| value.into_string().ok())
            .ok_or_else(|| {
                "usage: conf --install | --uninstall | --diagnose | --dns-adguard | --dns-cloudflare | --dns-off"
                    .to_owned()
            })?;

        match command.as_str() {
            "--install" | "install" => {
                let explicit_inf = arguments.next().map(PathBuf::from).filter(|p| p.is_file());
                let exe_inf = env::current_exe()
                    .map_err(|error| error.to_string())?
                    .with_file_name("driver")
                    .join("ComponentizedAudioSample.inf");
                let pf_inf = PathBuf::from(
                    r"C:\Program Files\Volume Tools\driver\ComponentizedAudioSample.inf",
                );
                let local_inf = env::var_os("LOCALAPPDATA").map(|root| {
                    PathBuf::from(root)
                        .join("Volume Tools")
                        .join("driver")
                        .join("ComponentizedAudioSample.inf")
                });
                let inf = explicit_inf
                    .or_else(|| exe_inf.is_file().then_some(exe_inf.clone()))
                    .or_else(|| pf_inf.is_file().then_some(pf_inf))
                    .or_else(|| local_inf.filter(|p| p.is_file()))
                    .unwrap_or(exe_inf);
                let result = crate::driver::install(&inf);
                if let Ok(root) = program_data_root() {
                    let directory = root.join("Volume Tools");
                    let _ = fs::create_dir_all(&directory);
                    let _ = fs::write(directory.join("driver-install.log"), format!("{result:?}"));
                }
                if result.map_err(|error| error.to_string())? {
                    std::process::exit(3010);
                }
                Ok(())
            }
            "--uninstall" | "uninstall" => {
                uninstall().map_err(|error| format!("restore failed: {error}"))
            }
            "--diagnose" | "diagnose" | "--status" | "status" => {
                diagnose().map_err(|error| format!("diagnostics failed: {error}"))
            }
            "--dns-on" | "dns-on" | "--dns-adguard" | "dns-adguard" => {
                set_filtered_dns(DnsProvider::AdGuard)
                    .map_err(|error| format!("AdGuard DNS filter could not be enabled: {error}"))
            }
            "--dns-cloudflare" | "dns-cloudflare" => set_filtered_dns(DnsProvider::Cloudflare)
                .map_err(|error| format!("Cloudflare DNS could not be enabled: {error}")),
            "--dns-off" | "dns-off" => set_filtered_dns(DnsProvider::Off)
                .map_err(|error| format!("DNS could not be disabled: {error}")),
            "--help" | "-h" => {
                println!(
                    "Volume Tools Configurator (conf)\nUsage:\n  conf --install\n  conf --uninstall\n  conf --diagnose\n  conf --dns-adguard\n  conf --dns-cloudflare\n  conf --dns-off"
                );
                Ok(())
            }
            _ => Err(format!("unknown command: {command}")),
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum DnsProvider {
        Off,
        AdGuard,
        Cloudflare,
    }

    #[derive(Clone, Copy)]
    struct ActiveAdapter {
        guid: GUID,
        ipv6_enabled: bool,
    }

    fn is_managed_dns_v4(servers: &str) -> bool {
        dns_matches(servers, FILTER_DNS_IPV4) || dns_matches(servers, CLOUDFLARE_DNS_IPV4)
    }

    fn is_managed_dns_v6(servers: &str) -> bool {
        dns_matches(servers, FILTER_DNS_IPV6) || dns_matches(servers, CLOUDFLARE_DNS_IPV6)
    }

    fn sanitize_dns_backup_v4(current: &str) -> String {
        if is_managed_dns_v4(current) {
            String::new()
        } else {
            current.to_owned()
        }
    }

    fn sanitize_dns_backup_v6(current: &str) -> String {
        if is_managed_dns_v6(current) {
            String::new()
        } else {
            current.to_owned()
        }
    }

    fn set_filtered_dns(provider: DnsProvider) -> io::Result<()> {
        match provider {
            DnsProvider::Off => disable_filtered_dns()?,
            DnsProvider::AdGuard => enable_filtered_dns(FILTER_DNS_IPV4, FILTER_DNS_IPV6)?,
            DnsProvider::Cloudflare => {
                enable_filtered_dns(CLOUDFLARE_DNS_IPV4, CLOUDFLARE_DNS_IPV6)?
            }
        }
        unsafe {
            let _ = DnsFlushResolverCache();
        }
        Ok(())
    }

    fn enable_filtered_dns(v4_servers: &str, v6_servers: &str) -> io::Result<()> {
        let adapters = active_internet_adapters()?;
        if adapters.is_empty() {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "no active internet adapter was found",
            ));
        }

        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        let _ = migrate_registry_branch(&machine, PREV_DNS_BACKUP_ROOT, DNS_BACKUP_ROOT);
        let (backups, _) = machine.create_subkey(DNS_BACKUP_ROOT)?;
        let mut changed: Vec<(ActiveAdapter, String, bool)> = Vec::new();

        for adapter in adapters {
            let backup_name = format!("{:?}", adapter.guid);
            let existed_before = backups.open_subkey(&backup_name).is_ok();
            let (backup, _) = backups.create_subkey(&backup_name)?;

            if let Err(error) = ensure_v4_backup(&backup, adapter.guid) {
                if !existed_before {
                    let _ = delete_tree_if_present(&backups, &backup_name);
                }
                rollback_dns_changes(&backups, &changed);
                return Err(error);
            }
            if adapter.ipv6_enabled
                && backup
                    .get_value::<u32, _>("OriginalNameServerV6Present")
                    .unwrap_or(0)
                    == 0
                && let Ok(current_v6) = read_dns_servers(adapter.guid, true)
            {
                let stored_v6 = sanitize_dns_backup_v6(&current_v6);
                let _ = backup.set_value("OriginalNameServerV6", &stored_v6);
                let _ = backup.set_value("OriginalNameServerV6Present", &1_u32);
            }

            if let Err(error) = write_dns_servers(adapter.guid, false, v4_servers) {
                if !existed_before {
                    let _ = delete_tree_if_present(&backups, &backup_name);
                }
                rollback_dns_changes(&backups, &changed);
                return Err(error);
            }
            if adapter.ipv6_enabled
                && let Err(error) = write_dns_servers(adapter.guid, true, v6_servers)
                && !is_ipv6_unsupported(&error)
            {
                let _ = restore_adapter_from_backup(&backups, adapter.guid, false);
                if !existed_before {
                    let _ = delete_tree_if_present(&backups, &backup_name);
                }
                rollback_dns_changes(&backups, &changed);
                return Err(error);
            }
            changed.push((adapter, backup_name, existed_before));
        }
        Ok(())
    }

    fn disable_filtered_dns() -> io::Result<()> {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        let _ = migrate_registry_branch(&machine, PREV_DNS_BACKUP_ROOT, DNS_BACKUP_ROOT);
        let backups =
            match machine.open_subkey_with_flags(DNS_BACKUP_ROOT, KEY_READ | KEY_SET_VALUE) {
                Ok(key) => Some(key),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(error) => return Err(error),
            };

        let mut targets: Vec<(GUID, Option<String>)> = Vec::new();
        if let Some(backups_key) = &backups {
            for name in backups_key.enum_keys().filter_map(Result::ok) {
                if let Some(guid) = parse_guid(&name) {
                    targets.push((guid, Some(name)));
                }
            }
        }
        for adapter in active_internet_adapters()? {
            if !targets.iter().any(|(guid, _)| *guid == adapter.guid) {
                targets.push((adapter.guid, None));
            }
        }

        let mut saved_v4 = HashMap::<String, String>::new();
        let mut saved_v6 = HashMap::<String, String>::new();

        for (guid, backup_name) in targets {
            let (orig_v4, orig_v6) = match (&backups, &backup_name) {
                (Some(backups_key), Some(name)) => match backups_key.open_subkey(name) {
                    Ok(backup) => (
                        backup
                            .get_value::<String, _>("OriginalNameServer")
                            .ok()
                            .map(|value| sanitize_dns_backup_v4(&value))
                            .unwrap_or_default(),
                        backup
                            .get_value::<String, _>("OriginalNameServerV6")
                            .ok()
                            .map(|value| sanitize_dns_backup_v6(&value))
                            .unwrap_or_default(),
                    ),
                    Err(_) => (String::new(), String::new()),
                },
                _ => (String::new(), String::new()),
            };

            let guid_key = format!("{guid:?}").to_ascii_lowercase();
            if !orig_v4.is_empty() {
                saved_v4.insert(guid_key.clone(), orig_v4.clone());
            }
            if !orig_v6.is_empty() {
                saved_v6.insert(guid_key, orig_v6.clone());
            }

            match read_dns_servers(guid, false) {
                Ok(current_v4) if is_managed_dns_v4(&current_v4) => {
                    if let Err(error) = write_dns_servers(guid, false, &orig_v4)
                        && !is_adapter_missing(&error)
                    {
                        return Err(error);
                    }
                }
                Ok(_) => {}
                Err(error) if is_adapter_missing(&error) => {}
                Err(error) => return Err(error),
            }

            match read_dns_servers(guid, true) {
                Ok(current_v6) if is_managed_dns_v6(&current_v6) => {
                    if let Err(error) = write_dns_servers(guid, true, &orig_v6)
                        && !is_ipv6_unsupported(&error)
                    {
                        return Err(error);
                    }
                }
                Ok(_) => {}
                Err(error) if is_ipv6_unsupported(&error) => {}
                Err(_) => {}
            }

            if let (Some(backups_key), Some(name)) = (&backups, backup_name) {
                delete_tree_if_present(backups_key, &name)?;
            }
        }

        clear_stale_interface_dns(&machine, TCPIP_INTERFACES, false, &saved_v4);
        clear_stale_interface_dns(&machine, TCPIP6_INTERFACES, true, &saved_v6);
        if backups
            .as_ref()
            .is_some_and(|key| key.enum_keys().next().is_none())
        {
            drop(backups);
            let _ = delete_tree_if_present(&machine, DNS_BACKUP_ROOT);
        }
        Ok(())
    }

    fn ensure_v4_backup(backup: &RegKey, guid: GUID) -> io::Result<()> {
        let existing = backup.get_value::<String, _>("OriginalNameServer").ok();
        match existing {
            Some(saved) if !is_managed_dns_v4(&saved) => Ok(()),
            _ => {
                let current = read_dns_servers(guid, false)?;
                backup.set_value("OriginalNameServer", &sanitize_dns_backup_v4(&current))
            }
        }
    }

    fn rollback_dns_changes(backups: &RegKey, changed: &[(ActiveAdapter, String, bool)]) {
        for (adapter, backup_name, existed_before) in changed.iter().rev() {
            let _ = restore_adapter_from_backup(backups, adapter.guid, adapter.ipv6_enabled);
            if !*existed_before {
                let _ = delete_tree_if_present(backups, backup_name);
            }
        }
    }

    fn restore_adapter_from_backup(
        backups: &RegKey,
        guid: GUID,
        restore_v6: bool,
    ) -> io::Result<()> {
        let backup_name = format!("{guid:?}");
        let saved = backups.open_subkey(backup_name)?;
        if let Ok(original) = saved.get_value::<String, _>("OriginalNameServer") {
            let clean = sanitize_dns_backup_v4(&original);
            let _ = write_dns_servers(guid, false, &clean);
        }
        if restore_v6 && let Ok(original_v6) = saved.get_value::<String, _>("OriginalNameServerV6")
        {
            let clean_v6 = sanitize_dns_backup_v6(&original_v6);
            let _ = write_dns_servers(guid, true, &clean_v6);
        }
        Ok(())
    }

    fn clear_stale_interface_dns(
        machine: &RegKey,
        path: &str,
        is_v6: bool,
        saved_originals: &HashMap<String, String>,
    ) {
        let Ok(interfaces) = machine.open_subkey_with_flags(path, KEY_READ) else {
            return;
        };
        for name in interfaces.enum_keys().filter_map(Result::ok) {
            let Ok(iface) = interfaces.open_subkey_with_flags(&name, KEY_READ | KEY_SET_VALUE)
            else {
                continue;
            };
            let matches = iface
                .get_value::<String, _>("NameServer")
                .is_ok_and(|servers| {
                    if is_v6 {
                        is_managed_dns_v6(&servers)
                    } else {
                        is_managed_dns_v4(&servers)
                    }
                });
            if matches {
                let replacement = saved_originals
                    .get(&name.to_ascii_lowercase())
                    .map(String::as_str)
                    .unwrap_or("");
                let _ = iface.set_value("NameServer", &replacement);
            }
        }
    }

    fn is_ipv6_unsupported(error: &io::Error) -> bool {
        // ERROR_FILE_NOT_FOUND (2), ERROR_NOT_FOUND (1168), ERROR_IPV6_NOT_IMPLEMENTED (23003).
        matches!(error.raw_os_error(), Some(2 | 1168 | 23003))
    }

    fn is_adapter_missing(error: &io::Error) -> bool {
        matches!(error.raw_os_error(), Some(2 | 1168))
    }

    fn parse_guid(text: &str) -> Option<GUID> {
        let trimmed = text.trim().strip_prefix('{').unwrap_or(text.trim());
        let trimmed = trimmed.strip_suffix('}').unwrap_or(trimmed);
        let mut parts = trimmed.split('-');
        let p1 = parts.next().filter(|s| s.len() == 8)?;
        let p2 = parts.next().filter(|s| s.len() == 4)?;
        let p3 = parts.next().filter(|s| s.len() == 4)?;
        let p4 = parts.next().filter(|s| s.len() == 4)?;
        let p5 = parts.next().filter(|s| s.len() == 12)?;
        if parts.next().is_some() {
            return None;
        }
        let d1 = u32::from_str_radix(p1, 16).ok()?;
        let d2 = u16::from_str_radix(p2, 16).ok()?;
        let d3 = u16::from_str_radix(p3, 16).ok()?;
        let tail = format!("{p4}{p5}");
        let mut d4 = [0_u8; 8];
        for (index, slot) in d4.iter_mut().enumerate() {
            *slot = u8::from_str_radix(&tail[index * 2..index * 2 + 2], 16).ok()?;
        }
        Some(GUID::from_values(d1, d2, d3, d4))
    }

    fn has_ipv6_gateway(adapter: &IP_ADAPTER_ADDRESSES_LH) -> bool {
        let mut gateway = adapter.FirstGatewayAddress;
        while !gateway.is_null() {
            let entry = unsafe { &*gateway };
            let sockaddr = entry.Address.lpSockaddr;
            if !sockaddr.is_null() && unsafe { (*sockaddr).sa_family } == AF_INET6 {
                return true;
            }
            gateway = entry.Next;
        }
        false
    }

    fn active_internet_adapters() -> io::Result<Vec<ActiveAdapter>> {
        let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
        let mut size = 0_u32;
        let first = unsafe { GetAdaptersAddresses(0, flags, None, None, &mut size) };
        if first == NO_ERROR.0 {
            return Ok(Vec::new());
        }
        if first != ERROR_BUFFER_OVERFLOW.0 {
            return Err(io::Error::from_raw_os_error(first as i32));
        }

        let mut buffer = Vec::<u64>::new();
        for _ in 0..4 {
            let qwords = (size as usize).div_ceil(std::mem::size_of::<u64>()).max(1);
            buffer.resize(qwords, 0);
            let first_adapter = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            let result =
                unsafe { GetAdaptersAddresses(0, flags, None, Some(first_adapter), &mut size) };
            if result == NO_ERROR.0 {
                let mut adapters = Vec::new();
                let mut current = first_adapter.cast_const();
                while !current.is_null() {
                    let adapter = unsafe { &*current };
                    if adapter.OperStatus == IfOperStatusUp
                        && adapter.IfType != IF_TYPE_SOFTWARE_LOOPBACK
                        && !adapter.FirstGatewayAddress.is_null()
                    {
                        let mut guid = GUID::zeroed();
                        let converted =
                            unsafe { ConvertInterfaceLuidToGuid(&adapter.Luid, &mut guid) };
                        if converted == NO_ERROR {
                            adapters.push(ActiveAdapter {
                                guid,
                                ipv6_enabled: adapter.Ipv6IfIndex != 0 && has_ipv6_gateway(adapter),
                            });
                        }
                    }
                    current = adapter.Next;
                }
                return Ok(adapters);
            }
            if result != ERROR_BUFFER_OVERFLOW.0 {
                return Err(io::Error::from_raw_os_error(result as i32));
            }
        }
        Err(io::Error::from_raw_os_error(ERROR_BUFFER_OVERFLOW.0 as i32))
    }

    type FarProcFn = unsafe extern "system" fn() -> isize;
    type GetInterfaceDnsSettingsFn =
        unsafe extern "system" fn(GUID, *mut DNS_INTERFACE_SETTINGS) -> u32;
    type SetInterfaceDnsSettingsFn =
        unsafe extern "system" fn(GUID, *const DNS_INTERFACE_SETTINGS) -> u32;
    type FreeInterfaceDnsSettingsFn = unsafe extern "system" fn(*mut DNS_INTERFACE_SETTINGS);

    struct DnsSettingsApi {
        get: GetInterfaceDnsSettingsFn,
        set: SetInterfaceDnsSettingsFn,
        free: FreeInterfaceDnsSettingsFn,
    }

    fn dns_settings_api() -> io::Result<&'static DnsSettingsApi> {
        static API: OnceLock<Option<DnsSettingsApi>> = OnceLock::new();
        API.get_or_init(|| unsafe {
            // Resolve dynamically so builds earlier than Windows 10 2004 (19041) do not fail at startup.
            let module = LoadLibraryW(w!("iphlpapi.dll")).ok()?;
            let get_proc = GetProcAddress(module, s!("GetInterfaceDnsSettings"))?;
            let set_proc = GetProcAddress(module, s!("SetInterfaceDnsSettings"))?;
            let free_proc = GetProcAddress(module, s!("FreeInterfaceDnsSettings"))?;
            Some(DnsSettingsApi {
                get: transmute::<FarProcFn, GetInterfaceDnsSettingsFn>(get_proc),
                set: transmute::<FarProcFn, SetInterfaceDnsSettingsFn>(set_proc),
                free: transmute::<FarProcFn, FreeInterfaceDnsSettingsFn>(free_proc),
            })
        })
        .as_ref()
        .ok_or_else(|| {
            io::Error::new(
                ErrorKind::Unsupported,
                "Filtered DNS requires Windows 10 Version 2004 (build 19041) or newer",
            )
        })
    }

    fn read_dns_servers(guid: GUID, ipv6: bool) -> io::Result<String> {
        let api = dns_settings_api()?;
        let mut settings = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            Flags: if ipv6 { u64::from(DNS_SETTING_IPV6) } else { 0 },
            ..Default::default()
        };
        let result = unsafe { (api.get)(guid, &mut settings) };
        if result != NO_ERROR.0 {
            return Err(io::Error::from_raw_os_error(result as i32));
        }

        let value = if settings.NameServer.0.is_null() {
            String::new()
        } else {
            unsafe { settings.NameServer.to_string() }.unwrap_or_default()
        };
        unsafe { (api.free)(&mut settings) };
        Ok(value)
    }

    fn write_dns_servers(guid: GUID, ipv6: bool, servers: &str) -> io::Result<()> {
        let api = dns_settings_api()?;
        let mut wide: Vec<u16> = OsStr::new(servers)
            .encode_wide()
            .chain(iter::once(0))
            .collect();
        let flags =
            u64::from(DNS_SETTING_NAMESERVER) | if ipv6 { u64::from(DNS_SETTING_IPV6) } else { 0 };
        let settings = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            Flags: flags,
            NameServer: PWSTR(wide.as_mut_ptr()),
            ..Default::default()
        };
        let result = unsafe { (api.set)(guid, &settings) };
        if result == NO_ERROR.0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(result as i32))
        }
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

    fn migrate_registry_branch(machine: &RegKey, src_path: &str, dst_path: &str) -> io::Result<()> {
        let Ok(src_root) = machine.open_subkey_with_flags(src_path, KEY_READ) else {
            return Ok(());
        };
        let (dst_root, _) = machine.create_subkey(dst_path)?;
        for subkey_name in src_root.enum_keys().filter_map(Result::ok) {
            let Ok(src_child) = src_root.open_subkey_with_flags(&subkey_name, KEY_READ) else {
                continue;
            };
            let (dst_child, _) = dst_root.create_subkey(&subkey_name)?;
            for (value_name, value) in src_child.enum_values().filter_map(Result::ok) {
                if dst_child.get_raw_value(&value_name).is_err() {
                    let _ = dst_child.set_raw_value(&value_name, &value);
                }
            }
        }
        drop(src_root);
        let _ = delete_tree_if_present(machine, src_path);
        Ok(())
    }

    fn uninstall() -> io::Result<()> {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        if machine.open_subkey(DNS_BACKUP_ROOT).is_ok()
            || machine.open_subkey(PREV_DNS_BACKUP_ROOT).is_ok()
        {
            let _ = set_filtered_dns(DnsProvider::Off);
        }
        let control_path = control_file_path()?;
        uninstall_virtual_audio_driver()?;
        remove_control_file_and_dir(&control_path);
        Ok(())
    }

    fn driver_packages_from_pnputil(output: &str) -> Vec<String> {
        let mut current = None::<String>;
        let mut matches = Vec::new();
        for line in output.lines() {
            for token in line.split_whitespace() {
                let candidate =
                    token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.');
                let lower = candidate.to_ascii_lowercase();
                if lower.len() > 7
                    && lower.starts_with("oem")
                    && lower.ends_with(".inf")
                    && lower[3..lower.len() - 4]
                        .chars()
                        .all(|ch| ch.is_ascii_digit())
                {
                    current = Some(lower);
                }
            }
            if line
                .to_ascii_lowercase()
                .contains("componentizedaudiosample.inf")
                && let Some(package) = current.take()
                && !matches.contains(&package)
            {
                matches.push(package);
            }
        }
        matches
    }

    fn uninstall_virtual_audio_driver() -> io::Result<()> {
        crate::driver::remove_devices()?;
        let output = Command::new("pnputil.exe")
            .args(["/enum-drivers", "/class", "Media"])
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other(
                "could not enumerate audio driver packages",
            ));
        }
        let listing = String::from_utf8_lossy(&output.stdout);
        for package in driver_packages_from_pnputil(&listing) {
            let status = Command::new("pnputil.exe")
                .args(["/delete-driver", &package, "/uninstall", "/force"])
                .status()?;
            if !status.success() && status.code() != Some(3010) {
                return Err(io::Error::other(format!(
                    "could not remove Volume Tools virtual audio driver {package}"
                )));
            }
        }
        Ok(())
    }

    fn program_data_root() -> io::Result<PathBuf> {
        env::var_os("PROGRAMDATA")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "PROGRAMDATA is not defined"))
    }

    fn control_file_path() -> io::Result<PathBuf> {
        Ok(program_data_root()?
            .join("Volume Tools")
            .join("control.v3.bin"))
    }

    fn remove_control_file_and_dir(path: &Path) {
        let _ = fs::remove_file(path);
        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir(parent);
        }
    }

    fn diagnose() -> io::Result<()> {
        let mut bytes = [0_u8; CONTROL_FILE_SIZE];
        match fs::File::open(control_file_path()?).and_then(|mut file| file.read_exact(&mut bytes))
        {
            Ok(()) => {
                let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap_or_default());
                let abi = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or_default());
                let boost = i32::from_le_bytes(bytes[8..12].try_into().unwrap_or_default());
                let blocks = i64::from_le_bytes(bytes[16..24].try_into().unwrap_or_default());
                let clipped = u64::from_le_bytes(bytes[64..72].try_into().unwrap_or_default());
                let peak = f32::from_bits(u32::from_le_bytes(
                    bytes[72..76].try_into().unwrap_or_default(),
                ));
                let sample_rate = u32::from_le_bytes(bytes[76..80].try_into().unwrap_or_default());
                println!(
                    "Router control: valid={} abi={abi} boost={boost}% sample_rate={sample_rate}Hz peak={peak:.3} clipped={clipped} processed_blocks={blocks}",
                    magic == CONTROL_MAGIC && abi == CONTROL_ABI
                );
            }
            Err(error) => println!("Router control: unavailable ({error})"),
        }
        Ok(())
    }

    fn delete_tree_if_present(key: &RegKey, path: &str) -> io::Result<()> {
        match key.delete_subkey_all(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parse_guid_handles_braced_and_plain_formats() {
            let expected = GUID::from_values(
                0xBE7B_40CC,
                0x4902,
                0x4A00,
                [0xAD, 0x90, 0x20, 0xA9, 0xA3, 0x20, 0x14, 0x14],
            );
            assert_eq!(
                parse_guid("BE7B40CC-4902-4A00-AD90-20A9A3201414"),
                Some(expected)
            );
            assert_eq!(
                parse_guid("{be7b40cc-4902-4a00-ad90-20a9a3201414}"),
                Some(expected)
            );
            assert_eq!(parse_guid("not-a-guid"), None);
        }

        #[test]
        fn dns_matches_and_backup_sanitization_handle_ipv4_and_ipv6() {
            assert!(dns_matches("94.140.14.14; 94.140.15.15", FILTER_DNS_IPV4));
            assert!(dns_matches(
                "2A10:50C0:0:0::AD1:FF 2a10:50c0::ad2:ff",
                FILTER_DNS_IPV6
            ));
            assert_eq!(sanitize_dns_backup_v4("94.140.14.14, 94.140.15.15"), "");
            assert_eq!(sanitize_dns_backup_v4("8.8.8.8,8.8.4.4"), "8.8.8.8,8.8.4.4");
            assert_eq!(sanitize_dns_backup_v4("1.1.1.1,1.0.0.1"), "");
        }

        #[test]
        fn virtual_audio_driver_package_is_found_in_localized_pnputil_output() {
            let listing = "Yayimlanan Ad: oem26.inf\nOrijinal Ad: componentizedaudiosample.inf\n\nPublished Name: oem72.inf\nOriginal Name: hdx.inf";
            assert_eq!(driver_packages_from_pnputil(listing), ["oem26.inf"]);
        }

        #[test]
        fn dynamic_dns_api_resolves_without_static_import() {
            let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
            let build = machine
                .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
                .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0);
            if build >= 19041 {
                assert!(dns_settings_api().is_ok());
            } else {
                let _ = dns_settings_api();
            }
        }
        #[test]
        fn control_abi_matches_router_v8_layout() {
            assert_eq!(CONTROL_ABI, 8);
            assert_eq!(CONTROL_FILE_SIZE, 96);
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = windows_configurator::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
