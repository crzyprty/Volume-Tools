//! Use Windows text shaping for scripts requiring joining, reordering or
//! contextual glyphs. Leave logical text unchanged for translation and export.
use eframe::egui;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::core::w;

pub(super) fn show(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    bold: bool,
    color: egui::Color32,
) -> bool {
    if !text.chars().any(|c|matches!(c as u32, 0x0590..=0x109f | 0x1780..=0x18af | 0x1a00..=0x1cff | 0xa800..=0xaaff | 0xfb1d..=0xfeff | 0x10000..=0x1ffff)) {return false;}
    let scale = ui.ctx().pixels_per_point();
    let width = (ui.available_width() * scale).floor() as i32;
    let px = (size.max(11.) * scale).ceil() as i32;
    let key = egui::Id::new(("dub-script", text, width, px, bold));
    let cached = ui
        .ctx()
        .data_mut(|d| d.get_temp::<egui::TextureHandle>(key));
    let texture = if let Some(texture) = cached {
        texture
    } else {
        let Some(img) = raster(text, width, px, bold) else {
            return false;
        };
        let texture = ui
            .ctx()
            .load_texture("dub-script", img, egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| {
            let order = d.get_temp_mut_or_default::<std::collections::VecDeque<egui::Id>>(
                egui::Id::new("dub-script-keys"),
            );
            order.push_back(key);
            if order.len() > 96
                && let Some(old) = order.pop_front()
            {
                d.remove::<egui::TextureHandle>(old);
            }
            d.insert_temp(key, texture.clone());
        });
        texture
    };
    let (rect, _) = ui.allocate_exact_size(texture.size_vec2() / scale, egui::Sense::hover());
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        color,
    );
    true
}

fn raster(text: &str, width: i32, px: i32, bold: bool) -> Option<egui::ColorImage> {
    if !(32..=2048).contains(&width) || !(6..=128).contains(&px) || text.len() > 16384 {
        return None;
    }
    let mut wide: Vec<_> = text.encode_utf16().collect();
    let family = if text.chars().any(|c| matches!(c as u32, 0x900..=0xdff)) {
        w!("Nirmala UI")
    } else if text
        .chars()
        .any(|c| matches!(c as u32,0xe00..=0xeff|0x1780..=0x17ff))
    {
        w!("Leelawadee UI")
    } else {
        w!("Segoe UI")
    };
    let flags = DT_WORDBREAK
        | DT_NOPREFIX
        | DT_EDITCONTROL
        | if super::dubbing::is_rtl_text(text) {
            DT_RTLREADING | DT_RIGHT
        } else {
            DT_LEFT
        };
    // The private memory DC owns no window handles. Delete it before its selected objects.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = CreateFontW(
            -px,
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            family,
        );
        if font.is_invalid() {
            let _ = DeleteDC(dc);
            return None;
        }
        SelectObject(dc, font.into());
        let mut rect = RECT {
            right: width,
            ..Default::default()
        };
        let height = DrawTextW(dc, &mut wide, &mut rect, flags | DT_CALCRECT);
        let mut bitmap = None;
        let image = (|| {
            if !(1..=2048).contains(&height) || rect.right - rect.left > width + 1 {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            bitmap = Some(bmp);
            if bits.is_null() {
                return None;
            }
            let n = (width * height) as usize;
            std::ptr::write_bytes(bits.cast::<u8>(), 0, n * 4);
            SelectObject(dc, bmp.into());
            SetTextColor(dc, COLORREF(0xffffff));
            SetBkColor(dc, COLORREF(0));
            rect = RECT {
                right: width,
                bottom: height,
                ..Default::default()
            };
            if DrawTextW(dc, &mut wide, &mut rect, flags) == 0 {
                return None;
            }
            let _ = GdiFlush();
            let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), n * 4);
            let colors = pixels
                .chunks_exact(4)
                .map(|p| egui::Color32::from_white_alpha(p[1]))
                .collect();
            Some(egui::ColorImage::new(
                [width as usize, height as usize],
                colors,
            ))
        })();
        let _ = DeleteDC(dc);
        let _ = DeleteObject(font.into());
        if let Some(bmp) = bitmap {
            let _ = DeleteObject(bmp.into());
        }
        image
    }
}

#[test]
fn native_complex_text_lines_are_nonempty() {
    for text in [
        "\u{645}\u{631}\u{62d}\u{628}\u{627} 123",
        "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947}",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
    ] {
        let img = raster(text, 200, 18, false).unwrap();
        assert!(img.pixels.iter().any(|p| p.a() > 0));
        assert!(img.pixels.iter().any(|p| p.a() == 0));
    }
}
