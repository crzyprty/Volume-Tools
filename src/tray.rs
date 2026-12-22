use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIN_SELECT, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, FindWindowW, GWLP_USERDATA, GetCursorPos,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON,
    IsIconic, IsWindowVisible, LR_DEFAULTCOLOR, LoadImageW, MF_SEPARATOR, MF_STRING, PostMessageW,
    RegisterClassW, RegisterWindowMessageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON,
    SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNA, SendMessageW, SetForegroundWindow, SetMenuDefaultItem,
    SetWindowLongPtrW, ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenuEx, UnregisterClassW, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_ENDSESSION,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCDESTROY, WM_NULL, WM_QUERYENDSESSION, WM_RBUTTONUP,
    WM_SETICON, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};

use crate::engine_control;
use crate::engines;

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
const TRAY_CLASS_NAME: PCWSTR = w!("VolumeToolsTrayClass");
const OPEN_WINDOW_MSG_NAME: PCWSTR = w!("VolumeTools.Open.v1");
const TRAY_ICON_ID: u32 = 1;
const IDM_OPEN: u32 = 1001;
const IDM_EXIT: u32 = 1002;
const ICO_BYTES: &[u8] = include_bytes!("../assets/icons/windows/VolumeTools.ico");

static WINDOW_VISIBLE: AtomicBool = AtomicBool::new(true);

pub fn is_window_visible() -> bool {
    WINDOW_VISIBLE.load(Ordering::Acquire)
}

pub fn set_window_visible(visible: bool) {
    WINDOW_VISIBLE.store(visible, Ordering::Release);
}

struct TrayState {
    main_hwnd: HWND,
    context: egui::Context,
    exit_requested: Arc<AtomicBool>,
    tray_hwnd: Cell<HWND>,
    hicon: HICON,
    taskbar_created_msg: u32,
    open_app_msg: u32,
    menu_open: Cell<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExitReason {
    User,
    SystemShutdown,
}

impl TrayState {
    fn open_window(&self) {
        set_window_visible(true);
        restore_and_focus_hwnd(self.main_hwnd);
        self.context
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
        self.context
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        self.context.request_repaint();
    }

    fn exit_app(&self, reason: ExitReason) {
        crate::trace_ui_event(match reason {
            ExitReason::User => "tray_exit_user",
            ExitReason::SystemShutdown => "tray_exit_shutdown",
        });
        self.exit_requested.store(true, Ordering::Release);
        set_window_visible(true);
        let mut engine = engine_control::EngineControl::default();
        let _ = engine.set_boost(100);
        // Windows is already tearing down the process environment during
        // WM_ENDSESSION. Starting helper executables there can fail with
        // 0xc0000142. The running router watches this process handle and
        // restores the physical endpoint after its owner exits.
        if reason == ExitReason::User {
            engines::AUDIO_ENGINE.stop_and_restore_default();
            engines::SystemEngineManager::stop_wallpaper_runtime();
        }
        remove_notify_icon(self.tray_hwnd.get());
        self.context
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        self.context.request_repaint();
        close_hwnd(self.main_hwnd);
    }
}

pub struct TrayController {
    hmodule: HMODULE,
    tray_hwnd: HWND,
    main_hwnd: HWND,
    hicon: HICON,
    small_window_icon: Option<HICON>,
    big_window_icon: Option<HICON>,
}

impl TrayController {
    pub fn new(
        main_hwnd: HWND,
        context: egui::Context,
        exit_requested: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let hmodule = unsafe { GetModuleHandleW(None) }
            .map_err(|error| format!("failed to query module handle: {error}"))?;
        let small_cx = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let small_cy = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);
        let hicon = load_app_icon(hmodule, small_cx, small_cy)
            .ok_or_else(|| "failed to load Volume Tools tray icon".to_owned())?;

        let (small_window_icon, big_window_icon) = set_window_icons(main_hwnd, hmodule);

        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hmodule.into(),
            lpszClassName: TRAY_CLASS_NAME,
            ..Default::default()
        };
        unsafe { RegisterClassW(&wc) };

        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let open_app_msg = unsafe { RegisterWindowMessageW(OPEN_WINDOW_MSG_NAME) };
        let state = Rc::new(TrayState {
            main_hwnd,
            context,
            exit_requested,
            tray_hwnd: Cell::new(HWND::default()),
            hicon,
            taskbar_created_msg,
            open_app_msg,
            menu_open: Cell::new(false),
        });

        let tray_hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                TRAY_CLASS_NAME,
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
        }
        .map_err(|error| {
            destroy_opt_icon(small_window_icon);
            destroy_opt_icon(big_window_icon);
            destroy_opt_icon(Some(hicon));
            unsafe {
                let _ = UnregisterClassW(TRAY_CLASS_NAME, Some(hmodule.into()));
            }
            format!("failed to create tray helper window: {error}")
        })?;

        state.tray_hwnd.set(tray_hwnd);
        let raw_state = Rc::into_raw(state);
        unsafe { SetWindowLongPtrW(tray_hwnd, GWLP_USERDATA, raw_state as isize) };

        add_notify_icon(tray_hwnd, hicon);
        Ok(Self {
            hmodule,
            tray_hwnd,
            main_hwnd,
            hicon,
            small_window_icon,
            big_window_icon,
        })
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        remove_notify_icon(self.tray_hwnd);
        if !self.tray_hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.tray_hwnd);
            }
        }
        unsafe {
            let _ = UnregisterClassW(TRAY_CLASS_NAME, Some(self.hmodule.into()));
        }
        if !self.main_hwnd.0.is_null() {
            unsafe {
                let _ = SendMessageW(
                    self.main_hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(0)),
                );
                let _ = SendMessageW(
                    self.main_hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(0)),
                );
            }
        }
        destroy_opt_icon(self.small_window_icon);
        destroy_opt_icon(self.big_window_icon);
        destroy_opt_icon(Some(self.hicon));
    }
}

pub fn notify_existing_tray_open() -> bool {
    let Ok(hwnd) = (unsafe { FindWindowW(TRAY_CLASS_NAME, PCWSTR::null()) }) else {
        return false;
    };
    if hwnd.0.is_null() {
        return false;
    }
    let msg = unsafe { RegisterWindowMessageW(OPEN_WINDOW_MSG_NAME) };
    if msg == 0 {
        return false;
    }
    unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0)).is_ok() }
}

pub fn notify_existing_tray_exit() -> bool {
    let Ok(hwnd) = (unsafe { FindWindowW(TRAY_CLASS_NAME, PCWSTR::null()) }) else {
        return false;
    };
    if hwnd.0.is_null() {
        return false;
    }
    unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() }
}

fn destroy_opt_icon(icon: Option<HICON>) {
    if let Some(hicon) = icon
        && !hicon.0.is_null()
    {
        unsafe {
            let _ = DestroyIcon(hicon);
        }
    }
}

pub fn restore_and_focus_hwnd(window: HWND) {
    set_window_visible(true);
    if window.0.is_null() {
        return;
    }
    unsafe {
        let command = if IsIconic(window).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(window, command);
        let _ = SetForegroundWindow(window);
    }
}

pub fn hide_hwnd(window: HWND) {
    set_window_visible(false);
    if window.0.is_null() {
        return;
    }
    unsafe {
        let _ = ShowWindow(window, SW_HIDE);
    }
}

pub fn cursor_inside_hwnd_rect(window: HWND, button: egui::Rect, pixels_per_point: f32) -> bool {
    if window.0.is_null() {
        return false;
    }
    let mut cursor = POINT::default();
    let mut rect = windows::Win32::Foundation::RECT::default();
    if unsafe { GetCursorPos(&mut cursor) }.is_err()
        || unsafe { GetWindowRect(window, &mut rect) }.is_err()
    {
        return false;
    }
    point_inside_button(cursor, rect, button, pixels_per_point)
}

fn point_inside_button(
    cursor: POINT,
    window_rect: windows::Win32::Foundation::RECT,
    button: egui::Rect,
    pixels_per_point: f32,
) -> bool {
    let rect = window_rect;
    let left = rect.left + (button.left() * pixels_per_point).round() as i32;
    let top = rect.top + (button.top() * pixels_per_point).round() as i32;
    let right = rect.left + (button.right() * pixels_per_point).round() as i32;
    let bottom = rect.top + (button.bottom() * pixels_per_point).round() as i32;
    cursor.x >= left && cursor.x < right && cursor.y >= top && cursor.y < bottom
}

pub fn close_hwnd(window: HWND) {
    if window.0.is_null() {
        return;
    }
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            let _ = ShowWindow(window, SW_SHOWNA);
        }
        let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

fn set_window_icons(main_hwnd: HWND, hmodule: HMODULE) -> (Option<HICON>, Option<HICON>) {
    if main_hwnd.0.is_null() {
        return (None, None);
    }
    let small_cx = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let small_cy = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);
    let big_cx = unsafe { GetSystemMetrics(SM_CXICON) }.max(32);
    let big_cy = unsafe { GetSystemMetrics(SM_CYICON) }.max(32);

    let small = load_app_icon(hmodule, small_cx, small_cy);
    if let Some(small_icon) = small {
        unsafe {
            let _ = SendMessageW(
                main_hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small_icon.0 as isize)),
            );
        }
    }
    let big = load_app_icon(hmodule, big_cx, big_cy);
    if let Some(big_icon) = big {
        unsafe {
            let _ = SendMessageW(
                main_hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big_icon.0 as isize)),
            );
        }
    }
    (small, big)
}

fn load_app_icon(hmodule: HMODULE, width: i32, height: i32) -> Option<HICON> {
    // Win32 MAKEINTRESOURCEW(1) passes integer resource ID #1 in the low word.
    let resource_id = PCWSTR(std::ptr::without_provenance::<u16>(1));
    if let Ok(handle) = unsafe {
        LoadImageW(
            Some(hmodule.into()),
            resource_id,
            IMAGE_ICON,
            width,
            height,
            LR_DEFAULTCOLOR,
        )
    } {
        return Some(HICON(handle.0));
    }
    icon_from_embedded_ico(width, height)
}

fn icon_from_embedded_ico(target_width: i32, target_height: i32) -> Option<HICON> {
    if ICO_BYTES.len() < 6 || ICO_BYTES[0..4] != [0, 0, 1, 0] {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([ICO_BYTES[4], ICO_BYTES[5]]));
    let dir_end = count
        .checked_mul(16)
        .and_then(|bytes| 6_usize.checked_add(bytes))?;
    if count == 0 || ICO_BYTES.len() < dir_end {
        return None;
    }

    let mut best_slice = None;
    let mut best_score = i32::MAX;
    for index in 0..count {
        let entry = &ICO_BYTES[6 + index * 16..6 + (index + 1) * 16];
        let w = if entry[0] == 0 {
            256
        } else {
            i32::from(entry[0])
        };
        let h = if entry[1] == 0 {
            256
        } else {
            i32::from(entry[1])
        };
        let bytes_in_res = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let Some(end) = offset.checked_add(bytes_in_res) else {
            continue;
        };
        if bytes_in_res == 0 || offset < dir_end || end > ICO_BYTES.len() {
            continue;
        }
        let score = (w - target_width).abs() + (h - target_height).abs();
        if score < best_score {
            best_score = score;
            best_slice = Some(&ICO_BYTES[offset..end]);
        }
    }

    let slice = best_slice?;
    unsafe {
        CreateIconFromResourceEx(
            slice,
            true,
            0x0003_0000,
            target_width,
            target_height,
            LR_DEFAULTCOLOR,
        )
    }
    .ok()
}

fn build_notify_icon_data(hwnd: HWND, hicon: HICON) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: hicon,
        ..Default::default()
    };
    let tooltip: Vec<u16> = "Volume Tools".encode_utf16().collect();
    let copy_len = tooltip.len().min(nid.szTip.len().saturating_sub(1));
    nid.szTip[..copy_len].copy_from_slice(&tooltip[..copy_len]);
    nid
}

fn add_notify_icon(hwnd: HWND, hicon: HICON) {
    if hwnd.0.is_null() {
        return;
    }
    let nid = build_notify_icon_data(hwnd, hicon);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_notify_icon(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const TrayState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    // Clone one Rc reference for the duration of this message dispatch so `WM_NCDESTROY`
    // freeing `GWLP_USERDATA` inside a nested modal loop never creates a dangling reference.
    unsafe { Rc::increment_strong_count(ptr) };
    let state = unsafe { Rc::from_raw(ptr) };

    if msg == WM_NCDESTROY {
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
        unsafe { drop(Rc::from_raw(ptr)) };
        return LRESULT(0);
    }

    if msg == WM_CLOSE {
        crate::trace_ui_event("tray_wm_close");
        state.exit_app(ExitReason::User);
        return LRESULT(0);
    }

    if msg == WM_QUERYENDSESSION {
        return LRESULT(1);
    }

    if msg == WM_ENDSESSION {
        crate::trace_ui_event("tray_wm_endsession");
        if wparam.0 != 0 {
            state.exit_app(ExitReason::SystemShutdown);
        }
        return LRESULT(0);
    }

    if state.open_app_msg != 0 && msg == state.open_app_msg {
        state.open_window();
        return LRESULT(0);
    }

    if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
        remove_notify_icon(hwnd);
        add_notify_icon(hwnd, state.hicon);
        return LRESULT(0);
    }

    if msg == WM_TRAY_CALLBACK {
        let event_msg = (lparam.0 as u32) & 0xFFFF;
        match event_msg {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT | NIN_KEYSELECT => {
                state.open_window();
                return LRESULT(0);
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                show_context_menu(hwnd, &state);
                return LRESULT(0);
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn show_context_menu(hwnd: HWND, state: &TrayState) {
    if state.menu_open.replace(true) {
        return;
    }
    struct MenuGuard<'a>(&'a Cell<bool>);
    impl Drop for MenuGuard<'_> {
        fn drop(&mut self) {
            self.0.set(false);
        }
    }
    let _guard = MenuGuard(&state.menu_open);

    let mut cursor = POINT::default();
    if unsafe { GetCursorPos(&mut cursor) }.is_err() {
        return;
    }
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };
    unsafe {
        let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN as usize, w!("Open"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT as usize, w!("Exit"));
        let _ = SetMenuDefaultItem(menu, IDM_OPEN, 0);
        let _ = SetForegroundWindow(hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN).0,
            cursor.x,
            cursor.y,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match selected.0 as u32 {
            IDM_OPEN => state.open_window(),
            IDM_EXIT => state.exit_app(ExitReason::User),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_click_cannot_hit_title_close_button() {
        let window = windows::Win32::Foundation::RECT {
            left: 40,
            top: 271,
            right: 520,
            bottom: 1119,
        };
        let button = egui::Rect::from_min_max(egui::pos2(440.0, 8.0), egui::pos2(470.0, 38.0));
        assert!(point_inside_button(
            POINT { x: 495, y: 294 },
            window,
            button,
            1.0,
        ));
        assert!(!point_inside_button(
            POINT { x: 436, y: 1180 },
            window,
            button,
            1.0,
        ));
    }
}
