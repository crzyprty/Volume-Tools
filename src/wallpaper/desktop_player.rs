use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_COLOR, CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Controller2,
        ICoreWebView2EnvironmentOptions,
    },
};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, w};

const HOST_CLASS_NAME: PCWSTR = w!("VolumeToolsWallpaperHost");
const WEBVIEW_BROWSER_ARGS: &str = concat!(
    "--autoplay-policy=no-user-gesture-required ",
    "--disk-cache-size=1 ",
    "--media-cache-size=1"
);
static HOST_CLASS_REGISTERED: OnceLock<()> = OnceLock::new();

struct TemporaryWebViewProfile {
    path: PathBuf,
}

impl TemporaryWebViewProfile {
    fn create() -> Result<Self, String> {
        let temp = std::env::temp_dir();
        // Older builds reused this folder indefinitely, so streamed wallpapers accumulated in
        // Chromium's persistent media cache. It is exclusively owned by Volume Tools.
        let _ = std::fs::remove_dir_all(temp.join("volume-tools-webview"));
        let path = temp.join(format!(
            "volume-tools-webview-{}-{:016x}",
            std::process::id(),
            rand::random::<u64>()
        ));
        std::fs::create_dir_all(&path).map_err(|error| {
            format!("Could not create the temporary wallpaper profile: {error}")
        })?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TemporaryWebViewProfile {
    fn drop(&mut self) {
        let temp = std::env::temp_dir();
        let owned = self.path.parent() == Some(temp.as_path())
            && self
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("volume-tools-webview-"));
        if !owned {
            return;
        }
        for _ in 0..4 {
            match std::fs::remove_dir_all(&self.path) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => thread::sleep(Duration::from_millis(50)),
            }
        }
    }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn ensure_host_class_registered() {
    HOST_CLASS_REGISTERED.get_or_init(|| unsafe {
        let hmodule = GetModuleHandleW(None).ok().map(Into::into);
        let bg_brush = CreateSolidBrush(COLORREF(0x0010_0505));
        let wc = WNDCLASSW {
            lpfnWndProc: Some(host_wnd_proc),
            hInstance: hmodule.unwrap_or_default(),
            hbrBackground: bg_brush,
            lpszClassName: HOST_CLASS_NAME,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
    });
}

pub(super) struct DesktopPlayer {
    hwnd: isize,
    thread_id: u32,
    thread: JoinHandle<()>,
}

impl DesktopPlayer {
    pub(super) fn open(parent: HWND, url: String) -> Result<Self, String> {
        let parent = parent.0 as isize;
        let (ready, result) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let thread_cancelled = Arc::clone(&cancelled);
        let thread = thread::Builder::new()
            .name("wallpaper-player".into())
            .spawn(move || {
                if let Err(error) = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() } {
                    let _ = ready.send(Err(error.to_string()));
                    return;
                }
                if let Err(error) = run(HWND(parent as _), &url, &ready, &thread_cancelled) {
                    let _ = ready.send(Err(error));
                }
                unsafe { CoUninitialize() };
            })
            .map_err(|error| error.to_string())?;
        let startup = result.recv_timeout(Duration::from_secs(15));
        let (hwnd, thread_id) = match startup {
            Ok(Ok(player)) => player,
            Ok(Err(error)) => {
                cancelled.store(true, Ordering::Release);
                let _ = thread.join();
                return Err(error);
            }
            Err(error) => {
                // WebView2 can finish after the caller has timed out. Mark the detached startup as
                // cancelled so it destroys its host instead of leaving a hidden desktop window.
                cancelled.store(true, Ordering::Release);
                return Err(format!("Could not start the desktop player: {error}"));
            }
        };
        Ok(Self {
            hwnd,
            thread_id,
            thread,
        })
    }

    pub(super) fn is_running(&self) -> bool {
        !self.thread.is_finished() && unsafe { IsWindow(Some(self.hwnd())).as_bool() }
    }

    pub(super) fn hwnd(&self) -> HWND {
        HWND(self.hwnd as _)
    }

    pub(super) fn close(self) {
        if !self.thread.is_finished() {
            let hwnd = self.hwnd();
            let posted = unsafe { IsWindow(Some(hwnd)).as_bool() }
                && unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok();
            if !posted {
                let _ =
                    unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            }
        }
        let _ = self.thread.join();
    }
}

fn run(
    parent: HWND,
    url: &str,
    ready: &Sender<Result<(isize, u32), String>>,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let profile = TemporaryWebViewProfile::create()?;
    let mut bounds = RECT::default();
    unsafe { GetClientRect(parent, &mut bounds) }.map_err(|error| error.to_string())?;
    if bounds.right == 0 || bounds.bottom == 0 {
        return Err("The desktop layer has no drawable area".into());
    }
    ensure_host_class_registered();
    let hmodule = unsafe { GetModuleHandleW(None) }.ok().map(Into::into);
    let host = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
            HOST_CLASS_NAME,
            PCWSTR::null(),
            WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            0,
            0,
            bounds.right,
            bounds.bottom,
            Some(parent),
            None,
            hmodule,
            None,
        )
    }
    .map_err(|error| error.to_string())?;
    let result = play(host, bounds, url, profile.path(), ready, cancelled);
    if unsafe { IsWindow(Some(host)).as_bool() } {
        let _ = unsafe { DestroyWindow(host) };
    }
    result
}

fn play(
    host: HWND,
    bounds: RECT,
    url: &str,
    profile: &Path,
    ready: &Sender<Result<(isize, u32), String>>,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let profile = HSTRING::from(profile.as_os_str());
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(WEBVIEW_BROWSER_ARGS.into());
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let (send_environment, environment) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &profile, &options, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |result, value| {
            let _ = send_environment.send(result.map(|()| value));
            Ok(())
        }),
    )
    .map_err(|error| format!("Could not initialize Microsoft Edge WebView2: {error}"))?;
    let environment = environment
        .recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("Could not initialize Microsoft Edge WebView2: {error}"))?
        .ok_or("Microsoft Edge WebView2 returned no environment")?;

    let (send_controller, controller) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            environment
                .CreateCoreWebView2Controller(host, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |result, value| {
            let _ = send_controller.send(result.map(|()| value));
            Ok(())
        }),
    )
    .map_err(|error| error.to_string())?;
    let controller = controller
        .recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?
        .ok_or("Microsoft Edge WebView2 returned no controller")?;

    if cancelled.load(Ordering::Acquire) {
        let _ = unsafe { controller.Close() };
        return Ok(());
    }

    unsafe {
        if let Ok(controller2) = controller.cast::<ICoreWebView2Controller2>() {
            let _ = controller2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: 5,
                G: 5,
                B: 16,
            });
        }
        controller
            .SetBounds(bounds)
            .map_err(|error| error.to_string())?;
        let webview = controller
            .CoreWebView2()
            .map_err(|error| error.to_string())?;
        if let Ok(settings) = webview.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(false);
            let _ = settings.SetAreDevToolsEnabled(false);
            let _ = settings.SetIsZoomControlEnabled(false);
            let _ = settings.SetIsBuiltInErrorPageEnabled(false);
            let _ = settings.SetAreDefaultScriptDialogsEnabled(false);
            if let Ok(settings2) =
                settings
                    .cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3>()
            {
                let _ = settings2.SetAreBrowserAcceleratorKeysEnabled(false);
            }
        }
        webview
            .Navigate(&HSTRING::from(url))
            .map_err(|error| error.to_string())?;
        SetWindowPos(
            host,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .map_err(|error| error.to_string())?;
        controller
            .SetIsVisible(true)
            .map_err(|error| error.to_string())?;
        if !cancelled.load(Ordering::Acquire)
            && ready
                .send(Ok((host.0 as isize, GetCurrentThreadId())))
                .is_ok()
        {
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        let _ = controller.Close();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_webview_profile_is_temporary_and_cache_limited() {
        assert!(WEBVIEW_BROWSER_ARGS.contains("--disk-cache-size=1"));
        assert!(WEBVIEW_BROWSER_ARGS.contains("--media-cache-size=1"));

        let profile = TemporaryWebViewProfile::create().unwrap();
        let path = profile.path().to_owned();
        std::fs::write(path.join("probe"), b"temporary").unwrap();
        drop(profile);
        assert!(!path.exists());
    }
}
