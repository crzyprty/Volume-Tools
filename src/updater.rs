use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_CANCELLED, GetLastError};
use windows::Win32::Foundation::{CloseHandle, HWND, RPC_E_CHANGED_MODE};
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALGORITHM, BCryptCloseAlgorithmProvider,
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
    BCryptOpenAlgorithmProvider,
};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_UPDATE_URL: &str =
    "https://api.github.com/repos/crzyprty/Volume-Tools/releases/latest";

const UPDATE_OVERRIDE_KEY: &str = r"Software\Volume Tools";
const UPDATE_OVERRIDE_VALUE: &str = "UpdateUrl";
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
const MAX_INSTALLER_BYTES: usize = 128 * 1024 * 1024;
const MIN_INSTALLER_BYTES: usize = if cfg!(test) { 2 } else { 256 * 1024 };

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub download_url: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    UpToDate,
    Unpublished,
    ManagedByStore,
    UpdateAvailable(ReleaseInfo),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    is_stable: bool,
}

impl SemVer {
    fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().trim_start_matches(['v', 'V']);
        if trimmed.is_empty() {
            return None;
        }
        let (core, pre) = match trimmed.split_once(['-', '+']) {
            Some((left, right)) => {
                let is_stable = trimmed.split_once('-').is_none();
                let _ = right;
                (left, !is_stable)
            }
            None => (trimmed, false),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
        let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            is_stable: !pre,
        })
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (SemVer::parse(current), SemVer::parse(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn is_packaged_msix() -> bool {
    let mut length = 0_u32;
    let code = unsafe { GetCurrentPackageFullName(&mut length, None) };
    code != APPMODEL_ERROR_NO_PACKAGE
}

pub fn configured_update_url() -> String {
    let custom = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(UPDATE_OVERRIDE_KEY)
        .and_then(|key| key.get_value::<String, _>(UPDATE_OVERRIDE_VALUE))
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    match custom {
        Some(url) if parse_http_url(&url, cfg!(test)).is_ok() => url,
        _ => DEFAULT_UPDATE_URL.to_owned(),
    }
}

pub fn check_for_update() -> Result<CheckOutcome, String> {
    if is_packaged_msix() {
        return Ok(CheckOutcome::ManagedByStore);
    }
    let url = configured_update_url();
    check_for_update_at(&url, CURRENT_VERSION)
}

pub fn check_for_update_at(feed_url: &str, current_version: &str) -> Result<CheckOutcome, String> {
    let response = match http_get_bytes(feed_url, MAX_MANIFEST_BYTES, 15_000)? {
        HttpResponse::NotFound => return Ok(CheckOutcome::Unpublished),
        HttpResponse::Ok(bytes) => bytes,
    };
    let text = String::from_utf8(response)
        .map_err(|_| "Update manifest was not valid UTF-8.".to_owned())?;
    let Some(release) = parse_release_info(&text)? else {
        return Ok(CheckOutcome::Unpublished);
    };
    if is_newer_version(current_version, &release.version) {
        Ok(CheckOutcome::UpdateAvailable(release))
    } else {
        Ok(CheckOutcome::UpToDate)
    }
}

pub fn download_installer(release: &ReleaseInfo) -> Result<PathBuf, String> {
    parse_http_url(&release.download_url, cfg!(test))?;
    let temp_dir = std::env::temp_dir();
    let safe_version = sanitize_filename_component(&release.version);
    let part_path = temp_dir.join(format!("VolumeTools-Update-{safe_version}.exe.part"));
    let final_path = temp_dir.join(format!("VolumeTools-Setup-{safe_version}.exe"));

    let _ = fs::remove_file(&part_path);
    let _ = fs::remove_file(&final_path);

    let result = (|| -> Result<PathBuf, String> {
        let mut part_file = File::create(&part_path)
            .map_err(|error| format!("Could not create temp update file: {error}"))?;
        let downloaded = http_download_to_writer(
            &release.download_url,
            &mut part_file,
            MAX_INSTALLER_BYTES,
            120_000,
        )?;
        part_file
            .flush()
            .map_err(|error| format!("Could not flush update installer: {error}"))?;
        drop(part_file);

        if downloaded < MIN_INSTALLER_BYTES {
            return Err("Downloaded update package is unexpectedly small.".to_owned());
        }
        verify_pe_header(&part_path)?;
        if let Some(expected_sha256) = &release.sha256 {
            let actual_sha256 = file_sha256_hex(&part_path)?;
            if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
                return Err("Update checksum verification failed.".to_owned());
            }
        }
        fs::rename(&part_path, &final_path)
            .map_err(|error| format!("Could not finalize update file: {error}"))?;
        Ok(final_path.clone())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&part_path);
        let _ = fs::remove_file(&final_path);
    }
    result
}

pub fn launch_silent_installer(installer_path: &Path, owner_hwnd: isize) -> Result<(), String> {
    let installer_wide = wide(installer_path.as_os_str());
    let params_wide =
        wide("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /AUTOUPDATE=1");
    let _com = ComApartment::enter()?;
    let mut execution = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        hwnd: HWND(owner_hwnd as *mut _),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(installer_wide.as_ptr()),
        lpParameters: PCWSTR(params_wide.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    if let Err(error) = unsafe { ShellExecuteExW(&mut execution) } {
        let last = unsafe { GetLastError() };
        if last == ERROR_CANCELLED {
            return Err("Update installation cancelled (UAC).".to_owned());
        }
        return Err(format!("Could not start update installer: {error}"));
    }
    if !execution.hProcess.is_invalid() {
        unsafe {
            let _ = CloseHandle(execution.hProcess);
        }
    }
    Ok(())
}

fn verify_pe_header(path: &Path) -> Result<(), String> {
    let mut file = File::open(path)
        .map_err(|error| format!("Could not inspect downloaded installer: {error}"))?;
    let mut magic = [0_u8; 2];
    file.read_exact(&mut magic)
        .map_err(|_| "Downloaded file is not a valid Windows executable.".to_owned())?;
    if &magic != b"MZ" {
        return Err("Downloaded file is not a valid Windows installer.".to_owned());
    }
    Ok(())
}

fn sanitize_filename_component(input: &str) -> String {
    let clean: String = input
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "latest".to_owned()
    } else {
        clean
    }
}

struct ParsedUrl<'a> {
    is_https: bool,
    host: &'a str,
    port: u16,
    path_and_query: String,
}

fn parse_http_url(raw: &str, allow_loopback_http: bool) -> Result<ParsedUrl<'_>, String> {
    let trimmed = raw.trim();
    let (is_https, rest) = if let Some(after) = trimmed.strip_prefix("https://") {
        (true, after)
    } else if allow_loopback_http && let Some(after) = trimmed.strip_prefix("http://") {
        (false, after)
    } else {
        return Err("Update URL must use HTTPS.".to_owned());
    };

    let (authority, path_part) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err("Update URL host is invalid.".to_owned());
    }
    let (host, port) = if let Some((h, p)) = authority.rsplit_once(':') {
        if !h.is_empty() && !h.contains(']') && p.chars().all(|c| c.is_ascii_digit()) {
            let parsed = p
                .parse::<u16>()
                .map_err(|_| "Update URL port is invalid.".to_owned())?;
            (h, parsed)
        } else {
            (authority, if is_https { 443 } else { 80 })
        }
    } else {
        (authority, if is_https { 443 } else { 80 })
    };

    if !is_https && !matches!(host, "127.0.0.1" | "localhost") {
        return Err("Plain HTTP update URLs are forbidden.".to_owned());
    }

    let path_without_fragment = path_part.split('#').next().unwrap_or("/");
    let path_and_query = if path_without_fragment.starts_with('/') {
        path_without_fragment.to_owned()
    } else if path_without_fragment.is_empty() {
        "/".to_owned()
    } else {
        format!("/{path_without_fragment}")
    };

    Ok(ParsedUrl {
        is_https,
        host,
        port,
        path_and_query,
    })
}

enum HttpResponse {
    Ok(Vec<u8>),
    NotFound,
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn open_http_request(
    url: &str,
    receive_timeout_ms: i32,
) -> Result<(WinHttpHandle, WinHttpHandle, WinHttpHandle), String> {
    let parsed = parse_http_url(url, cfg!(test))?;
    let user_agent = wide(format!("VolumeTools/{CURRENT_VERSION}"));
    let session = WinHttpHandle(unsafe {
        WinHttpOpen(
            PCWSTR(user_agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    });
    if session.0.is_null() {
        return Err(format!("Could not open HTTP session ({:?}).", unsafe {
            GetLastError()
        }));
    }

    let host_wide = wide(parsed.host);
    let connection = WinHttpHandle(unsafe {
        WinHttpConnect(session.0, PCWSTR(host_wide.as_ptr()), parsed.port, 0)
    });
    if connection.0.is_null() {
        return Err("Could not connect to update server.".to_owned());
    }

    let verb = wide("GET");
    let path_wide = wide(&parsed.path_and_query);
    let flags = if parsed.is_https {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };
    let request = WinHttpHandle(unsafe {
        WinHttpOpenRequest(
            connection.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        )
    });
    if request.0.is_null() {
        return Err("Could not create update HTTP request.".to_owned());
    }

    unsafe {
        let _ = WinHttpSetTimeouts(request.0, 5_000, 5_000, 10_000, receive_timeout_ms);
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy.to_ne_bytes()),
        );
    }

    let headers = wide("Accept: application/vnd.github+json\r\n");
    unsafe {
        WinHttpSendRequest(
            request.0,
            Some(headers[..headers.len() - 1].as_ref()),
            None,
            0,
            0,
            0,
        )
    }
    .map_err(|error| format!("Could not reach update server: {error}"))?;

    unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }
        .map_err(|error| format!("No response from update server: {error}"))?;

    Ok((session, connection, request))
}

fn query_status_code(request: *mut c_void) -> Result<u32, String> {
    let mut status = 0_u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .map_err(|error| format!("Could not read update HTTP status: {error}"))?;
    Ok(status)
}

fn read_response_loop(
    request: *mut c_void,
    max_bytes: usize,
    mut on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<usize, String> {
    let mut total = 0_usize;
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let mut available = 0_u32;
        unsafe { WinHttpQueryDataAvailable(request, &mut available) }
            .map_err(|error| format!("Failed reading update stream: {error}"))?;
        if available == 0 {
            break;
        }
        let to_read = (available as usize).min(buffer.len());
        let mut read = 0_u32;
        unsafe {
            WinHttpReadData(
                request,
                buffer.as_mut_ptr().cast(),
                to_read as u32,
                &mut read,
            )
        }
        .map_err(|error| format!("Failed downloading update data: {error}"))?;
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as usize);
        if total > max_bytes {
            return Err("Update payload exceeded safety size limit.".to_owned());
        }
        on_chunk(&buffer[..read as usize])?;
    }
    Ok(total)
}

fn http_get_bytes(url: &str, max_bytes: usize, timeout_ms: i32) -> Result<HttpResponse, String> {
    let (_session, _conn, request) = open_http_request(url, timeout_ms)?;
    let status = query_status_code(request.0)?;
    if status == 404 {
        return Ok(HttpResponse::NotFound);
    }
    if !(200..300).contains(&status) {
        return Err(format!("Update server returned HTTP {status}."));
    }
    let mut out = Vec::new();
    read_response_loop(request.0, max_bytes, |chunk| {
        out.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(HttpResponse::Ok(out))
}

fn http_download_to_writer(
    url: &str,
    writer: &mut impl Write,
    max_bytes: usize,
    timeout_ms: i32,
) -> Result<usize, String> {
    let (_session, _conn, request) = open_http_request(url, timeout_ms)?;
    let status = query_status_code(request.0)?;
    if !(200..300).contains(&status) {
        return Err(format!("Update download returned HTTP {status}."));
    }
    read_response_loop(request.0, max_bytes, |chunk| {
        writer
            .write_all(chunk)
            .map_err(|error| format!("Failed writing update installer: {error}"))
    })
}

fn file_sha256_hex(path: &Path) -> Result<String, String> {
    struct AlgGuard(BCRYPT_ALG_HANDLE);
    impl Drop for AlgGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = BCryptCloseAlgorithmProvider(self.0, 0);
                }
            }
        }
    }
    struct HashGuard(BCRYPT_HASH_HANDLE);
    impl Drop for HashGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = BCryptDestroyHash(self.0);
                }
            }
        }
    }

    let mut alg_handle = BCRYPT_ALG_HANDLE::default();
    unsafe {
        BCryptOpenAlgorithmProvider(
            &mut alg_handle,
            BCRYPT_SHA256_ALGORITHM,
            PCWSTR::null(),
            Default::default(),
        )
    }
    .ok()
    .map_err(|error| format!("Could not initialize SHA-256 provider: {error}"))?;
    let _alg = AlgGuard(alg_handle);

    let mut hash_handle = BCRYPT_HASH_HANDLE::default();
    unsafe { BCryptCreateHash(alg_handle, &mut hash_handle, None, None, 0) }
        .ok()
        .map_err(|error| format!("Could not initialize SHA-256 hasher: {error}"))?;
    let _hash = HashGuard(hash_handle);

    let mut file =
        File::open(path).map_err(|error| format!("Could not open file for checksum: {error}"))?;
    let mut buf = [0_u8; 16 * 1024];
    loop {
        let count = file
            .read(&mut buf)
            .map_err(|error| format!("Failed reading update file for checksum: {error}"))?;
        if count == 0 {
            break;
        }
        unsafe { BCryptHashData(hash_handle, &buf[..count], 0) }
            .ok()
            .map_err(|error| format!("Could not hash update data: {error}"))?;
    }

    let mut digest = [0_u8; 32];
    unsafe { BCryptFinishHash(hash_handle, &mut digest, 0) }
        .ok()
        .map_err(|error| format!("Could not finalize SHA-256 digest: {error}"))?;

    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Ok(hex)
}

pub fn parse_release_info(json_text: &str) -> Result<Option<ReleaseInfo>, String> {
    let value = json::parse(json_text)?;
    match value {
        json::Value::Array(items) => {
            for item in items {
                if let Some(release) = extract_release(&item)? {
                    return Ok(Some(release));
                }
            }
            Ok(None)
        }
        other => extract_release(&other),
    }
}

fn extract_release(value: &json::Value) -> Result<Option<ReleaseInfo>, String> {
    if value.field_bool("draft") == Some(true) || value.field_bool("prerelease") == Some(true) {
        return Ok(None);
    }

    // Support both flat manifest {"version","url","sha256"} and GitHub Releases API JSON.
    if let Some(version) = value.field_str("version")
        && let Some(url) = value.field_str("url")
    {
        if SemVer::parse(version).is_none() {
            return Err("Update manifest contained an invalid version.".to_owned());
        }
        parse_http_url(url, cfg!(test))?;
        let sha256 = value.field_str("sha256").and_then(normalize_sha256);
        return Ok(Some(ReleaseInfo {
            version: version.trim().to_owned(),
            download_url: url.trim().to_owned(),
            sha256,
        }));
    }

    let Some(tag) = value
        .field_str("tag_name")
        .or_else(|| value.field_str("name"))
    else {
        return Ok(None);
    };
    if SemVer::parse(tag).is_none() {
        return Ok(None);
    }

    let Some(assets) = value.field_array("assets") else {
        return Ok(None);
    };
    let Some((download_url, sha256)) = select_installer_asset(assets) else {
        return Ok(None);
    };
    parse_http_url(download_url, cfg!(test))?;
    Ok(Some(ReleaseInfo {
        version: tag.trim().to_owned(),
        download_url: download_url.trim().to_owned(),
        sha256,
    }))
}

fn select_installer_asset(assets: &[json::Value]) -> Option<(&str, Option<String>)> {
    let mut best: Option<(i32, &str, Option<String>)> = None;
    for asset in assets {
        let Some(name) = asset.field_str("name") else {
            continue;
        };
        let Some(url) = asset.field_str("browser_download_url") else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".exe") {
            continue;
        }
        let mut score = 10_i32;
        if lower.contains("setup") || lower.contains("installer") {
            score += 20;
        }
        if lower.contains("volumetools") || lower.contains("volume-tools") {
            score += 10;
        }
        if lower.contains("arm64") {
            score -= 25;
        }
        let sha256 = asset
            .field_str("digest")
            .or_else(|| asset.field_str("sha256"))
            .and_then(normalize_sha256);
        if best
            .as_ref()
            .is_none_or(|(best_score, _, _)| score > *best_score)
        {
            best = Some((score, url, sha256));
        }
    }
    best.map(|(_, url, sha)| (url, sha))
}

fn normalize_sha256(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix("sha256:").unwrap_or(trimmed).trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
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
            .map_err(|error| format!("Could not initialize COM for updater: {error}"))
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.uninitialize {
            unsafe { CoUninitialize() };
        }
    }
}

fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    value
        .as_ref()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

use crate::json;

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn semver_ordering_handles_prefixes_and_prereleases() {
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0-test", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0-rc1"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
    }

    #[test]
    fn github_release_json_selects_setup_exe_and_sha256() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "checksums.txt",
                    "browser_download_url": "https://example.com/checksums.txt"
                },
                {
                    "name": "VolumeTools-Portable.zip",
                    "browser_download_url": "https://example.com/portable.zip"
                },
                {
                    "name": "VolumeTools-Setup-0.2.0.exe",
                    "browser_download_url": "https://github.com/crzyprty/Volume-Tools-Releases/releases/download/v0.2.0/VolumeTools-Setup-0.2.0.exe",
                    "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                }
            ]
        }"#;
        let parsed = parse_release_info(json).unwrap().unwrap();
        assert_eq!(parsed.version, "v0.2.0");
        assert!(parsed.download_url.ends_with("VolumeTools-Setup-0.2.0.exe"));
        assert_eq!(
            parsed.sha256.as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
    }

    #[test]
    fn prerelease_and_draft_releases_are_skipped() {
        let json = r#"[
            {
                "tag_name": "v0.3.0-beta",
                "draft": false,
                "prerelease": true,
                "assets": [{ "name": "VolumeTools-Setup.exe", "browser_download_url": "https://example.com/beta.exe" }]
            },
            {
                "tag_name": "v0.2.1",
                "draft": false,
                "prerelease": false,
                "assets": [{ "name": "VolumeTools-Setup.exe", "browser_download_url": "https://example.com/stable.exe" }]
            }
        ]"#;
        let parsed = parse_release_info(json).unwrap().unwrap();
        assert_eq!(parsed.version, "v0.2.1");
        assert_eq!(parsed.download_url, "https://example.com/stable.exe");
    }

    #[test]
    fn non_https_remote_urls_are_rejected() {
        assert!(parse_http_url("http://evil.example.com/setup.exe", true).is_err());
        assert!(parse_http_url("https://github.com/crzyprty/Volume-Tools-Releases", false).is_ok());
    }

    #[test]
    fn loopback_end_to_end_check_download_and_sha256_verification() {
        let payload = b"MZ_FAKE_INNO_INSTALLER_PAYLOAD";
        let temp_seed = std::env::temp_dir().join("vt_seed_payload.bin");
        fs::write(&temp_seed, payload).unwrap();
        let expected_sha = file_sha256_hex(&temp_seed).unwrap();
        let _ = fs::remove_file(&temp_seed);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req_buf = [0_u8; 2048];
                let n = std::io::Read::read(&mut stream, &mut req_buf).unwrap();
                let req = String::from_utf8_lossy(&req_buf[..n]);
                if req.starts_with("GET /manifest ") {
                    let body = format!(
                        r#"{{"version":"9.9.9","url":"http://127.0.0.1:{port}/VolumeTools-Setup.exe","sha256":"{expected_sha}"}}"#
                    );
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    stream.write_all(header.as_bytes()).unwrap();
                    stream.write_all(body.as_bytes()).unwrap();
                } else if req.starts_with("GET /VolumeTools-Setup.exe ") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    );
                    stream.write_all(header.as_bytes()).unwrap();
                    stream.write_all(payload).unwrap();
                }
            }
        });

        let feed_url = format!("http://127.0.0.1:{port}/manifest");
        let outcome = check_for_update_at(&feed_url, CURRENT_VERSION).unwrap();
        let CheckOutcome::UpdateAvailable(release) = outcome else {
            panic!("expected UpdateAvailable, got {outcome:?}");
        };
        let downloaded = download_installer(&release).unwrap();
        assert_eq!(fs::read(&downloaded).unwrap(), payload);
        let _ = fs::remove_file(&downloaded);
        server.join().unwrap();
    }
}
