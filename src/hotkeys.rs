use std::mem::size_of;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

use crate::MAX_VOLUME_PERCENT;
use windows::Win32::Foundation::{
    COLORREF, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER,
    BLENDFUNCTION, BeginPaint, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint,
    FF_SWISS, FW_BOLD, GetDC, GetDeviceCaps, GetMonitorInfoW, GetTextExtentPoint32W, HDC, HGDIOBJ,
    LOGPIXELSX, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    TextOutW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowLongPtrW, HWND_TOPMOST,
    KBDLLHOOKSTRUCT, KillTimer, MSG, PostMessageW, PostThreadMessageW, RegisterClassW,
    SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, ShowWindow, SystemParametersInfoW,
    TranslateMessage, ULW_ALPHA, UnhookWindowsHookEx, UnregisterClassW, UpdateLayeredWindow,
    WH_KEYBOARD_LL, WM_APP, WM_ERASEBKGND, WM_HOTKEY, WM_KEYDOWN, WM_MOUSEACTIVATE, WM_NCDESTROY,
    WM_PAINT, WM_QUIT, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_OVERLAPPED, WS_POPUP,
};
use windows::core::{PCWSTR, w};

const OSD_HIDE_TIMER_ID: usize = 1;
const OSD_DURATION_MS: u32 = 1400;
const WM_OSD_SHOW: u32 = WM_APP + 10;
const WM_OSD_HIDE: u32 = WM_APP + 11;
const WM_VOLUME_KEY_CAPTURE: u32 = WM_APP + 12;
const HOTKEY_CLASS_NAME: PCWSTR = w!("VolumeToolsHotkeyClass");
const OSD_CLASS_NAME: PCWSTR = w!("VolumeToolsOsdClass");
pub const WM_DUBBING_HOTKEY_ID: i32 = 101;
const WM_VOLUME_DOWN_HOTKEY_ID: i32 = 102;
const WM_VOLUME_UP_HOTKEY_ID: i32 = 103;
const VK_VOLUME_DOWN: u32 = 0xAE;
const VK_VOLUME_UP: u32 = 0xAF;

// The callback runs on the installing thread. A restarted controller must
// never keep dispatching into an earlier worker's queue.
thread_local! {
    static LL_HOOK_SHARED: std::cell::OnceCell<Arc<SharedVolumeState>> = const { std::cell::OnceCell::new() };
}

pub struct SharedVolumeState {
    pub endpoint_ready: AtomicBool,
    pub muted: AtomicBool,
    pub volume_percent: AtomicU16,
    pub command_seq: AtomicU64,
    volume_key_delta: AtomicI32,
    volume_keys_enabled: AtomicBool,
    osd_hwnd_raw: AtomicUsize,
    wake_cb: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl SharedVolumeState {
    pub fn new(endpoint_ready: bool, muted: bool, volume_percent: u16) -> Self {
        Self {
            endpoint_ready: AtomicBool::new(endpoint_ready),
            muted: AtomicBool::new(muted),
            volume_percent: AtomicU16::new(volume_percent.min(MAX_VOLUME_PERCENT)),
            command_seq: AtomicU64::new(0),
            volume_key_delta: AtomicI32::new(0),
            volume_keys_enabled: AtomicBool::new(false),
            osd_hwnd_raw: AtomicUsize::new(0),
            wake_cb: OnceLock::new(),
        }
    }

    pub fn set_wake_callback(&self, cb: impl Fn() + Send + Sync + 'static) {
        let _ = self.wake_cb.set(Box::new(cb));
    }

    pub fn next_seq(&self) -> u64 {
        self.command_seq.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub fn current_seq(&self) -> u64 {
        self.command_seq.load(Ordering::Acquire)
    }

    fn handle_volume_key(&self, vk: u32) -> bool {
        if !self.volume_keys_enabled.load(Ordering::Acquire) {
            return false;
        }
        let delta = match vk {
            VK_VOLUME_UP => 1,
            VK_VOLUME_DOWN => -1,
            _ => return false,
        };
        self.queue_volume_key(delta);
        true
    }

    fn queue_volume_key(&self, delta: i32) {
        self.volume_key_delta.fetch_add(delta, Ordering::AcqRel);
        if let Some(cb) = self.wake_cb.get() {
            cb();
        }
    }

    pub fn take_volume_key_delta(&self) -> i32 {
        let delta = self.volume_key_delta.swap(0, Ordering::AcqRel);
        if self.volume_keys_enabled.load(Ordering::Acquire) { delta } else { 0 }
    }

    pub fn clear_volume_key_delta(&self) {
        self.volume_key_delta.store(0, Ordering::Release);
    }

    pub fn set_volume_key_capture(&self, enabled: bool) {
        self.volume_keys_enabled.store(enabled, Ordering::Release);
        if !enabled {
            self.clear_volume_key_delta();
        }
    }

    pub fn set_endpoint_state(&self, ready: bool, muted: bool, volume_percent: u16) {
        let was_ready = self.endpoint_ready.swap(ready, Ordering::AcqRel);
        let was_muted = self.muted.swap(muted, Ordering::AcqRel);
        let volume_percent = volume_percent.min(MAX_VOLUME_PERCENT);
        let previous = self.volume_percent.swap(volume_percent, Ordering::AcqRel);
        if was_ready && ready && (previous != volume_percent || was_muted != muted) {
            let raw = self.osd_hwnd_raw.load(Ordering::Acquire);
            if raw != 0 {
                let wp = if muted {
                    0xFFFF
                } else {
                    usize::from(volume_percent)
                };
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(raw as *mut _)),
                        WM_OSD_SHOW,
                        WPARAM(wp),
                        LPARAM(0),
                    );
                }
            }
        }
    }

    pub fn hide_osd(&self) {
        let raw = self.osd_hwnd_raw.load(Ordering::Acquire);
        if raw != 0 {
            let hwnd = HWND(raw as *mut _);
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_OSD_HIDE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

struct HotkeyRuntime {
    shared: Arc<SharedVolumeState>,
}

unsafe extern "system" fn low_level_keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && (wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN) {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if matches!(kb.vkCode, VK_VOLUME_UP | VK_VOLUME_DOWN)
            && LL_HOOK_SHARED
                .with(|slot| slot.get().is_some_and(|s| s.handle_volume_key(kb.vkCode)))
        {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub struct HotkeyController {
    shared: Arc<SharedVolumeState>,
    thread_id: u32,
    helper_hwnd: isize,
    worker: Option<JoinHandle<()>>,
}

impl HotkeyController {
    pub fn start(
        shared: Arc<SharedVolumeState>,
        capture_volume_keys: bool,
    ) -> Result<Self, String> {
        let (init_tx, init_rx) = std::sync::mpsc::channel::<Result<(u32, isize, isize), String>>();
        let shared_for_thread = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("volume-tools-hotkeys".to_owned())
            .spawn(move || {
                run_hotkey_thread(init_tx, shared_for_thread, capture_volume_keys);
            })
            .map_err(|error| format!("failed to spawn hotkey thread: {error}"))?;

        match init_rx.recv() {
            Ok(Ok((thread_id, osd_raw, helper_hwnd))) => {
                shared
                    .osd_hwnd_raw
                    .store(osd_raw as usize, Ordering::Release);
                Ok(Self {
                    shared,
                    thread_id,
                    helper_hwnd,
                    worker: Some(worker),
                })
            }
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(_) => {
                let _ = worker.join();
                Err("hotkey thread exited unexpectedly during initialization".to_owned())
            }
        }
    }

    pub fn hide_osd(&self) {
        self.shared.hide_osd();
    }

    pub fn set_volume_key_capture(&self, enabled: bool) {
        self.shared.set_volume_key_capture(enabled);
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.helper_hwnd as *mut _)),
                WM_VOLUME_KEY_CAPTURE,
                WPARAM(if enabled { 1 } else { 0 }),
                LPARAM(0),
            );
        }
    }
}

impl Drop for HotkeyController {
    fn drop(&mut self) {
        self.shared.osd_hwnd_raw.store(0, Ordering::Release);
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_hotkey_thread(
    init_tx: std::sync::mpsc::Sender<Result<(u32, isize, isize), String>>,
    shared: Arc<SharedVolumeState>,
    capture_volume_keys: bool,
) {
    let hmodule = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => module,
        Err(error) => {
            let _ = init_tx.send(Err(format!("failed to query module handle: {error}")));
            return;
        }
    };

    register_helper_classes(hmodule);

    let osd_state = Box::into_raw(Box::new(OsdState {
        volume_percent: 100,
        is_muted: false,
    }));
    let osd_hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
            OSD_CLASS_NAME,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            200,
            200,
            None,
            None,
            Some(hmodule.into()),
            None,
        )
    } {
        Ok(hwnd) => {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, osd_state as isize);
            }
            hwnd
        }
        Err(error) => {
            unsafe { drop(Box::from_raw(osd_state)) };
            unregister_helper_classes(hmodule);
            let _ = init_tx.send(Err(format!("failed to create volume OSD window: {error}")));
            return;
        }
    };

    let helper_hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            HOTKEY_CLASS_NAME,
            PCWSTR::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hmodule.into()),
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(error) => {
            unsafe {
                let _ = DestroyWindow(osd_hwnd);
            }
            unregister_helper_classes(hmodule);
            let _ = init_tx.send(Err(format!(
                "failed to create hotkey helper window: {error}"
            )));
            return;
        }
    };

    shared.set_volume_key_capture(capture_volume_keys);
    LL_HOOK_SHARED.with(|slot| {
        let _ = slot.set(Arc::clone(&shared));
    });
    // A global low-level hook puts every keystroke in the same message
    // queue as GDI overlay drawing. Prefer just the two system hotkeys.
    let mut ll_hook = None;
    let mut configure_keys = |enabled| {
        if let Some(hook) = ll_hook.take() {
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }
        // The controller has already set the current policy. An old queued
        // registration message must not re-enable keys after Volume is off.
        if set_volume_hotkeys(helper_hwnd, enabled) {
            return true;
        }
        // Some OEM utilities reserve one of the keys. Only then use the
        // existing fallback. Disable partial registrations to avoid repeats.
        set_volume_hotkeys(helper_hwnd, false);
        ll_hook = unsafe {
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), Some(hmodule.into()), 0)
        }.ok();
        ll_hook.is_some()
    };
    if !configure_keys(capture_volume_keys) {
        unsafe {
            let _ = DestroyWindow(helper_hwnd);
            let _ = DestroyWindow(osd_hwnd);
        }
        unregister_helper_classes(hmodule);
        let _ = init_tx.send(Err("Windows volume keys could not be registered".into()));
        return;
    }
    let runtime = Rc::new(HotkeyRuntime {
        shared: Arc::clone(&shared),
    });
    let raw_runtime_ptr = Rc::into_raw(Rc::clone(&runtime));
    unsafe {
        SetWindowLongPtrW(helper_hwnd, GWLP_USERDATA, raw_runtime_ptr as isize);
    }

    let thread_id = unsafe { GetCurrentThreadId() };
    let _ = init_tx.send(Ok((thread_id, osd_hwnd.0 as isize, helper_hwnd.0 as isize)));

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        if msg.hwnd == helper_hwnd && msg.message == WM_VOLUME_KEY_CAPTURE {
            let _ = configure_keys(msg.wParam.0 != 0);
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if let Some(hook) = ll_hook {
        unsafe {
            let _ = UnhookWindowsHookEx(hook);
        }
    }

    unsafe {
        let _ = DestroyWindow(helper_hwnd);
        let _ = DestroyWindow(osd_hwnd);
    }
    unregister_helper_classes(hmodule);
}

fn register_helper_classes(hmodule: HMODULE) {
    let hotkey_class = WNDCLASSW {
        lpfnWndProc: Some(hotkey_wnd_proc),
        hInstance: hmodule.into(),
        lpszClassName: HOTKEY_CLASS_NAME,
        ..Default::default()
    };
    let osd_class = WNDCLASSW {
        lpfnWndProc: Some(osd_wnd_proc),
        hInstance: hmodule.into(),
        lpszClassName: OSD_CLASS_NAME,
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&hotkey_class);
        RegisterClassW(&osd_class);
    }
}

fn unregister_helper_classes(hmodule: HMODULE) {
    unsafe {
        let _ = UnregisterClassW(HOTKEY_CLASS_NAME, Some(hmodule.into()));
        let _ = UnregisterClassW(OSD_CLASS_NAME, Some(hmodule.into()));
    }
}

fn set_volume_hotkeys(hwnd: HWND, enabled: bool) -> bool {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), WM_VOLUME_DOWN_HOTKEY_ID);
        let _ = UnregisterHotKey(Some(hwnd), WM_VOLUME_UP_HOTKEY_ID);
        if !enabled {
            return true;
        }
        let down = RegisterHotKey(
            Some(hwnd),
            WM_VOLUME_DOWN_HOTKEY_ID,
            HOT_KEY_MODIFIERS(0),
            VK_VOLUME_DOWN,
        );
        let up = RegisterHotKey(
            Some(hwnd),
            WM_VOLUME_UP_HOTKEY_ID,
            HOT_KEY_MODIFIERS(0),
            VK_VOLUME_UP,
        );
        down.is_ok() && up.is_ok()
    }
}

unsafe extern "system" fn hotkey_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const HotkeyRuntime;
    if msg == WM_NCDESTROY {
        let _ = unsafe { UnregisterHotKey(Some(hwnd), WM_DUBBING_HOTKEY_ID) };
        set_volume_hotkeys(hwnd, false);
        if !ptr.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Rc::from_raw(ptr));
            }
        }
        return LRESULT(0);
    }

    if msg == WM_HOTKEY && !ptr.is_null() {
        let vk = match wparam.0 as i32 {
            WM_VOLUME_DOWN_HOTKEY_ID => VK_VOLUME_DOWN,
            WM_VOLUME_UP_HOTKEY_ID => VK_VOLUME_UP,
            _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        };
        unsafe { &*ptr }.shared.handle_volume_key(vk);
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

struct OsdState {
    volume_percent: u16,
    is_muted: bool,
}

unsafe extern "system" fn osd_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut OsdState;

    if msg == WM_NCDESTROY {
        if !ptr.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
        }
        return LRESULT(0);
    }

    if msg == WM_MOUSEACTIVATE {
        return LRESULT(3); // MA_NOACTIVATE
    }

    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }

    if msg == WM_OSD_SHOW {
        // A slider drag can generate many updates per frame. Render the
        // newest pending level only, without delaying other input.
        use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW};
        let mut wparam = wparam;
        let mut next = MSG::default();
        for _ in 0..64 {
            if !unsafe { PeekMessageW(&mut next, Some(hwnd), WM_OSD_SHOW, WM_OSD_SHOW, PM_REMOVE) }.as_bool() {
                break;
            }
            wparam = next.wParam;
        }
        let is_muted = wparam.0 == 0xFFFF;
        let volume_percent = if is_muted {
            0
        } else {
            (wparam.0 as u16).min(MAX_VOLUME_PERCENT)
        };
        if let Some(state) = unsafe { ptr.as_mut() } {
            state.volume_percent = volume_percent;
            state.is_muted = is_muted;
        }
        render_and_update_hd_osd(hwnd, volume_percent, is_muted);
        unsafe {
            let _ = SetTimer(Some(hwnd), OSD_HIDE_TIMER_ID, OSD_DURATION_MS, None);
        }
        return LRESULT(0);
    }

    if msg == WM_OSD_HIDE || (msg == WM_TIMER && wparam.0 == OSD_HIDE_TIMER_ID) {
        unsafe {
            let _ = KillTimer(Some(hwnd), OSD_HIDE_TIMER_ID);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return LRESULT(0);
    }

    if msg == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let _ = unsafe { BeginPaint(hwnd, &mut ps) };
        unsafe {
            let _ = EndPaint(hwnd, &ps);
        }
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn osd_dpi_scale(hwnd: HWND) -> f32 {
    let hdc = unsafe { GetDC(Some(hwnd)) };
    if hdc.0.is_null() {
        return 1.0;
    }
    let dpi = unsafe { GetDeviceCaps(Some(hdc), LOGPIXELSX) };
    unsafe {
        let _ = ReleaseDC(Some(hwnd), hdc);
    }
    if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
}

fn compute_osd_bounds(work_area: RECT, scale: f32) -> (i32, i32, i32, i32) {
    let size = (80.0 * scale).round() as i32;
    let width = size.min(work_area.right - work_area.left).max(1);
    let height = size.min(work_area.bottom - work_area.top).max(1);
    let x = (work_area.right - width).max(work_area.left);
    let y = work_area.top;
    (x, y, width, height)
}

fn draw_anti_aliased_osd(pixels: &mut [u32], width: i32, height: i32) {
    let w_f = width as f32;
    let h_f = height as f32;
    // Top-right corner right triangle:
    // Vertices at (0, 0) top-left, (width, 0) top-right, (width, height) bottom-right.
    // Hypotenuse connects (0, 0) to (width, height).
    // A point (px, py) is inside if (h_f * px - w_f * py) >= 0.
    let inv_hypot = 1.0 / w_f.hypot(h_f);
    for y in 0..height {
        let py = y as f32 + 0.5;
        let row_start = (y * width) as usize;
        for x in 0..width {
            let px = x as f32 + 0.5;
            let dist = (h_f * px - w_f * py) * inv_hypot;
            let coverage = (dist + 0.5).clamp(0.0, 1.0);
            if coverage > 0.0 {
                // Pitch obsidian black (RGB 0,0,0) with anti-aliased alpha
                let alpha = (coverage * 252.0).round().clamp(0.0, 255.0) as u32;
                pixels[row_start + x as usize] = alpha << 24;
            }
        }
    }
}

fn draw_gold_indicator_dot(pixels: &mut [u32], width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    let sx = width as f32 / 80.0;
    let sy = height as f32 / 80.0;
    let center_x = 68.0;
    let center_y = 13.0;
    let radius = 8.5;

    for y in 0..height {
        let ny = (y as f32 + 0.5) / sy;
        let row = (y * width) as usize;
        for x in 0..width {
            let nx = (x as f32 + 0.5) / sx;
            let distance = (nx - center_x).hypot(ny - center_y);
            let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
            if coverage > 0.0 {
                let old = pixels[row + x as usize];
                let old_alpha = (old >> 24) & 0xFF;
                let dot_alpha = (coverage * 255.0).round() as u32;
                let out_alpha = old_alpha.max(dot_alpha);
                let red = (coverage * 255.0).round() as u32;
                let green = (coverage * 200.0).round() as u32;
                let blue = (coverage * 14.0).round() as u32;
                pixels[row + x as usize] = (out_alpha << 24) | (red << 16) | (green << 8) | blue;
            }
        }
    }
}

fn draw_anti_aliased_text(
    pixels: &mut [u32],
    dc: HDC,
    width: i32,
    height: i32,
    scale: f32,
    volume_percent: u16,
    is_muted: bool,
) {
    let font_size = (15.0 * scale).round() as i32;
    // Escapement = 3150 tenths of a degree (315 degrees: sloping downwards to the right parallel to diagonal)
    let angle = 3150;
    let font = unsafe {
        CreateFontW(
            -font_size,
            0,
            angle,
            angle,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            w!("Segoe UI"),
        )
    };
    if font.0.is_null() {
        return;
    }

    // Draw grayscale anti-aliased glyph coverage in white so we can composite smooth
    // premultiplied gold RGB(255, 200, 14) over the black corner triangle without fringes.
    let text_color = COLORREF(0x00FF_FFFF);

    let label = if is_muted {
        "MUTE".to_string()
    } else {
        volume_percent.to_string()
    };
    let text: Vec<u16> = label.encode_utf16().collect();

    unsafe {
        let old_font = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, text_color);

        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text, &mut sz);

        // Center ribbon along diagonal:
        let cx = width as f32 * 0.735;
        let cy = height as f32 * 0.265;
        let half_diag = (sz.cx as f32 * 0.5) * (1.0 / std::f32::consts::SQRT_2);
        let tx = (cx - half_diag).round() as i32;
        let ty = (cy - half_diag).round() as i32;

        let _ = TextOutW(dc, tx, ty, &text);

        SelectObject(dc, old_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }

    // Composite smooth anti-aliased gold RGB(255, 200, 14) over the black triangle pixels.
    let total_pixels = (width * height) as usize;
    for pixel in pixels.iter_mut().take(total_pixels) {
        let val = *pixel;
        let rgb = val & 0x00FF_FFFF;
        if rgb > 0 {
            let r = (val >> 16) & 0xFF;
            let g = (val >> 8) & 0xFF;
            let b = val & 0xFF;
            let lum = ((r + g + b) / 3).min(255);
            let cov = lum as f32 / 255.0;
            let old_alpha = (val >> 24) & 0xFF;
            let out_alpha = old_alpha.max(lum);
            let out_r = (cov * 255.0).round() as u32;
            let out_g = (cov * 200.0).round() as u32;
            let out_b = (cov * 14.0).round() as u32;
            *pixel = (out_alpha << 24) | (out_r << 16) | (out_g << 8) | out_b;
        }
    }
}

fn render_and_update_hd_osd(hwnd: HWND, volume_percent: u16, is_muted: bool) {
    let scale = osd_dpi_scale(hwnd);
    let mut work_area = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    unsafe {
        let fg = GetForegroundWindow();
        let mut hmon = if !fg.0.is_null() {
            MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)
        } else {
            windows::Win32::Graphics::Gdi::HMONITOR::default()
        };
        if hmon.0.is_null() {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            }
        }
        let mut got_monitor = false;
        if !hmon.0.is_null() {
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                work_area = mi.rcWork;
                got_monitor = true;
            }
        }
        if !got_monitor {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut work_area as *mut RECT).cast()),
                Default::default(),
            );
        }
    }
    let (x, y, width, height) = compute_osd_bounds(work_area, scale);

    let screen_dc = unsafe { GetDC(None) };
    if screen_dc.0.is_null() {
        return;
    }
    let mem_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
    if mem_dc.0.is_null() {
        unsafe {
            let _ = ReleaseDC(None, screen_dc);
        }
        return;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let dib =
        unsafe { CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0) };

    let Ok(dib) = dib else {
        unsafe {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
        }
        return;
    };

    if bits_ptr.is_null() {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
        }
        return;
    }

    let old_bmp = unsafe { SelectObject(mem_dc, HGDIOBJ(dib.0)) };

    let pixel_count = (width * height) as usize;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u32>(), pixel_count) };
    pixels.fill(0);

    // 1. Draw smooth anti-aliased corner triangle (black with alpha, rgb == 0)
    draw_anti_aliased_osd(pixels, width, height);

    // 2. Draw crisp anti-aliased rotated typography while rgb == 0 everywhere else
    draw_anti_aliased_text(
        pixels,
        mem_dc,
        width,
        height,
        scale,
        volume_percent,
        is_muted,
    );

    // 3. Draw the HD gold function indicator dot in the corner
    draw_gold_indicator_dot(pixels, width, height);

    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let pt_dst = POINT { x, y };
    let sz_dst = SIZE {
        cx: width,
        cy: height,
    };
    let pt_src = POINT { x: 0, y: 0 };

    unsafe {
        let _ = UpdateLayeredWindow(
            hwnd,
            Some(screen_dc),
            Some(&pt_dst),
            Some(&sz_dst),
            Some(mem_dc),
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_key_repeats_wake_worker_and_disabled_capture_passes_through() {
        let state = SharedVolumeState::new(true, false, 98);
        let (tx, rx) = std::sync::mpsc::channel();
        state.set_wake_callback(move || tx.send(()).unwrap());
        assert!(!state.handle_volume_key(VK_VOLUME_UP));
        state.set_volume_key_capture(true);
        assert!(!state.handle_volume_key(0xBB)); // ordinary plus
        assert!(state.handle_volume_key(VK_VOLUME_UP));
        assert!(state.handle_volume_key(VK_VOLUME_UP));
        assert_eq!(state.take_volume_key_delta(), 2);
        assert!(state.handle_volume_key(VK_VOLUME_DOWN));
        assert_eq!(state.take_volume_key_delta(), -1);
        assert_eq!(rx.try_iter().count(), 3);
        assert!(state.handle_volume_key(VK_VOLUME_UP));
        state.set_volume_key_capture(false);
        assert!(!state.handle_volume_key(VK_VOLUME_DOWN));
        assert_eq!(state.take_volume_key_delta(), 0);
        // A callback that began before the switch may finish after it.
        state.queue_volume_key(1);
        assert_eq!(state.take_volume_key_delta(), 0);
    }

    #[test]
    #[ignore = "opens a temporary hidden Windows hotkey window"]
    fn windows_volume_hotkeys_reach_a_restarted_worker() {
        for _ in 0..20 {
            let state = Arc::new(SharedVolumeState::new(true, false, 98));
            let (tx, rx) = std::sync::mpsc::channel();
            state.set_wake_callback(move || {
                let _ = tx.send(());
            });
            let controller = HotkeyController::start(state.clone(), true).unwrap();
            for (id, delta) in [(WM_VOLUME_UP_HOTKEY_ID, 1), (WM_VOLUME_DOWN_HOTKEY_ID, -1)] {
                unsafe {
                    PostMessageW(
                        Some(HWND(controller.helper_hwnd as *mut _)),
                        WM_HOTKEY,
                        WPARAM(id as usize),
                        LPARAM(0),
                    )
                    .unwrap();
                }
                rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
                assert_eq!(state.take_volume_key_delta(), delta);
            }
        }
    }

    #[test]
    fn osd_position_is_at_the_top_right() {
        let work_area = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1140,
        };
        for scale in [1.0_f32, 1.25, 1.5] {
            let (x, y, width, height) = compute_osd_bounds(work_area, scale);
            assert!(x >= work_area.left);
            assert!(y >= work_area.top);
            assert_eq!(x + width, work_area.right);
            assert_eq!(y, work_area.top);
            assert_eq!(width, height);
            assert_eq!(width, (80.0 * scale).round() as i32);
        }
    }

    #[test]
    fn osd_draws_large_round_gold_indicator_dot() {
        let mut pixels = vec![0_u32; 80 * 80];
        draw_gold_indicator_dot(&mut pixels, 80, 80);
        // 32-bit BI_RGB DIB pixels are 0xAARRGGBB: gold RGB(255, 200, 14) = 0xFFFF_C80E.
        let solid_gold = pixels.iter().filter(|&&pixel| pixel == 0xFFFF_C80E).count();
        assert!(
            solid_gold > 150,
            "gold indicator dot is too small: {solid_gold}"
        );
        assert_eq!(pixels[13 * 80 + 68], 0xFFFF_C80E);
        assert_eq!(pixels[30 * 80 + 68], 0);
    }
}
