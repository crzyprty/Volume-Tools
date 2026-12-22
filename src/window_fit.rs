//! Borderless Windows viewport. Work area and SetWindowPos are in physical pixels.
use super::{APP_BASE_HEIGHT_PX, APP_BASE_WIDTH};
use eframe::egui;
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::WindowsAndMessaging::{
        GetWindowRect, IsIconic, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    },
};

struct Fit {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    zoom: f32,
}

fn layout(work: RECT, current: RECT, native: f32) -> Option<Fit> {
    let w = work.right - work.left;
    let h = work.bottom - work.top;
    if w < 1 || h < 1 || !native.is_finite() || native <= 0. {
        return None;
    }
    let pad = 8.min(w / 20).min(h / 20);
    let max_width = w - 2 * pad;
    let max_height = h - 2 * pad;
    // Use Windows' preferred scale whenever it fits. On very short displays
    // scroll the cards instead of shrinking the text indefinitely.
    let scale = native
        .min(max_width as f32 / APP_BASE_WIDTH)
        .min((max_height as f32 / APP_BASE_HEIGHT_PX).max(0.75));
    let width = ((APP_BASE_WIDTH * scale).ceil() as i32).clamp(1, max_width);
    let height = ((APP_BASE_HEIGHT_PX * scale).ceil() as i32).clamp(1, max_height);
    Some(Fit {
        left: current
            .left
            .clamp(work.left + pad, work.right - pad - width),
        top: current
            .top
            .clamp(work.top + pad, work.bottom - pad - height),
        width,
        height,
        zoom: scale / native,
    })
}

pub(super) fn apply(ctx: &egui::Context, hwnd: HWND) {
    if hwnd.0.is_null()
        || ctx.input(|i| i.pointer.primary_down())
        || unsafe { IsIconic(hwnd) }.as_bool()
    {
        return;
    }
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut rect = RECT::default();
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool()
        || unsafe { GetWindowRect(hwnd, &mut rect) }.is_err()
    {
        return;
    }
    let native = ctx
        .native_pixels_per_point()
        .unwrap_or_else(|| ctx.pixels_per_point() / ctx.zoom_factor());
    let Some(fit) = layout(info.rcWork, rect, native) else {
        return;
    };
    if (ctx.zoom_factor() - fit.zoom).abs() > 0.00001 {
        ctx.set_zoom_factor(fit.zoom);
    }
    if (
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ) != (fit.left, fit.top, fit.width, fit.height)
    {
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                fit.left,
                fit.top,
                fit.width,
                fit.height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits_dpi_taskbar_and_multiple_monitors() {
        for (w, h) in [
            (320, 480),
            (600, 800),
            (800, 600),
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (1980, 1080),
            (2560, 1440),
            (3840, 2160),
        ] {
            for dpi in [1., 1.25, 1.5, 1.75, 2., 2.5, 3.] {
                for (x, y) in [(0, 0), (-w, -100), (1920, 120)] {
                    for (l, t, r, b) in [(0, 0, 0, 48), (72, 0, 0, 0), (0, 56, 0, 0), (0, 0, 80, 0)]
                    {
                        let work = RECT {
                            left: x + l,
                            top: y + t,
                            right: x + w - r,
                            bottom: y + h - b,
                        };
                        let current = RECT {
                            left: x + w - 20,
                            top: y - 500,
                            ..Default::default()
                        };
                        let f = layout(work, current, dpi).unwrap();
                        assert!(f.left >= work.left && f.top >= work.top);
                        assert!(f.left + f.width <= work.right && f.top + f.height <= work.bottom);
                        assert!(f.width as f32 / (dpi * f.zoom) >= APP_BASE_WIDTH - 0.01);
                        if h >= 768 {
                            assert!(f.height as f32 / (dpi * f.zoom) >= APP_BASE_HEIGHT_PX - 0.01);
                        }
                        assert!(f.zoom > 0. && f.zoom <= 1.);
                    }
                }
            }
        }
    }

    #[test]
    fn restores_windows_scale_and_position_when_space_returns() {
        let current = RECT {
            left: 120,
            top: 90,
            ..Default::default()
        };
        let small = layout(
            RECT {
                right: 1920,
                bottom: 1020,
                ..Default::default()
            },
            current,
            1.5,
        )
        .unwrap();
        assert!(small.zoom < 1.);
        let big = layout(
            RECT {
                right: 3840,
                bottom: 2080,
                ..Default::default()
            },
            current,
            1.5,
        )
        .unwrap();
        assert_eq!(
            (big.left, big.top, big.width, big.height, big.zoom),
            (120, 90, 720, 1320, 1.)
        );
    }

    #[test]
    fn oversized_native_popup_moves_inside_real_work_area() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
        use windows::core::w;
        // No visibility flag. Exercise Win32 sizing without changing the user's desktop.
        unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Volume Tools fit test"),
                WS_POPUP,
                -120,
                -80,
                2800,
                2200,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let ctx = egui::Context::default();
            let mut input = egui::RawInput::default();
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(1.5);
            let _ = ctx.run(input, |ctx| apply(ctx, hwnd));
            let mut rect = RECT::default();
            let result = GetWindowRect(hwnd, &mut rect);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let found =
                GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
            DestroyWindow(hwnd).unwrap();
            result.unwrap();
            assert!(found.as_bool());
            let work = info.rcWork;
            eprintln!(
                "work {}x{}, fitted {}x{} at ({},{})",
                work.right - work.left,
                work.bottom - work.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                rect.left,
                rect.top
            );
            assert!(
                rect.left >= work.left
                    && rect.top >= work.top
                    && rect.right <= work.right
                    && rect.bottom <= work.bottom
            );
            assert!(rect.right > rect.left && rect.bottom > rect.top);
        }
    }
}
