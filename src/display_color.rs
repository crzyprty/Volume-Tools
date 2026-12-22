use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Foundation::{GetLastError, HMODULE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayMonitors, GetDC, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, ReleaseDC,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{BOOL, PCSTR, PCWSTR, s, w};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

const PREF_SUBKEY: &str = r"Software\Volume Tools";
const PREF_VALUE: &str = "DisplayVivid";
const PREF_INTENSITY: &str = "DisplayVividIntensity";
const PREF_INTENSITY_LIMIT: &str = "DisplayVividIntensityLimit";
const PREF_EINK_CONTRAST: &str = "DisplayEInkContrast";
const PREF_PROFILE_ID: &str = "DisplayProfileId";
const PREF_SELECTED_PROFILE: &str = "DisplaySelectedProfile";
const PREF_IS_OLED: &str = "DisplayProfileOled";
pub const INTENSITY_PRESETS: [i32; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];
pub const INTENSITY_SCROLL_STEP: i32 = 10;
const MIN_INTENSITY: i32 = -100;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorProfileDef {
    pub id: usize,
    pub name: &'static str,
    pub desc: &'static str,
    pub sat: f32,
    pub contrast: f32,
    pub wb: (f32, f32, f32),
    pub offset: f32,
    pub custom_matrix: Option<[[f32; 5]; 5]>,
}

const fn color_profile(
    id: usize,
    name: &'static str,
    desc: &'static str,
    sat: f32,
    contrast: f32,
    wb: (f32, f32, f32),
    offset: f32,
) -> ColorProfileDef {
    ColorProfileDef {
        id,
        name,
        desc,
        sat,
        contrast,
        wb,
        offset,
        custom_matrix: None,
    }
}

pub const COLOR_PROFILES: [ColorProfileDef; 51] = [
    ColorProfileDef {
        id: 0,
        name: "Off (Default)",
        desc: "Windows standard colors (filters off)",
        sat: 1.0,
        contrast: 1.0,
        wb: (1.0, 1.0, 1.0),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 1,
        name: "Vivid Boost",
        desc: "Balanced punchy color saturation (+35%)",
        sat: 1.35,
        contrast: 1.02,
        wb: (1.0, 1.0, 1.0),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 2,
        name: "Ultra Vivid",
        desc: "Maximum color saturation for games and anime (+60%)",
        sat: 1.60,
        contrast: 1.04,
        wb: (1.0, 1.0, 1.0),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 3,
        name: "Cinema Warm",
        desc: "D65 Hollywood warm cinema curve with rich skin tones",
        sat: 1.25,
        contrast: 1.05,
        wb: (1.04, 1.01, 0.94),
        offset: -0.01,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 4,
        name: "Technicolor Film",
        desc: "Classic Hollywood film look with rich emeralds and golden reds",
        sat: 1.30,
        contrast: 1.06,
        wb: (1.05, 1.03, 0.96),
        offset: -0.01,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 5,
        name: "Cyberpunk Neon",
        desc: "Enhanced electric cyans, blues, and neon magentas",
        sat: 1.45,
        contrast: 1.06,
        wb: (1.02, 0.96, 1.08),
        offset: -0.01,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 6,
        name: "Gaming FPS Pro",
        desc: "High clarity, shadow visibility boost for competitive games",
        sat: 1.30,
        contrast: 1.02,
        wb: (1.01, 1.01, 1.02),
        offset: 0.02,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 7,
        name: "Gaming RPG Vivid",
        desc: "Lush fantasy greens, vibrant effects and deep sky blues",
        sat: 1.45,
        contrast: 1.05,
        wb: (1.01, 1.04, 1.02),
        offset: -0.01,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 8,
        name: "Anime Dynamic",
        desc: "Crisp whites, pop primaries, clean cel-shaded colors",
        sat: 1.50,
        contrast: 1.03,
        wb: (1.01, 1.01, 1.01),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 9,
        name: "Sports Stadium",
        desc: "Enhanced field turf green and punchy jersey contrast",
        sat: 1.40,
        contrast: 1.04,
        wb: (0.98, 1.06, 1.00),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 10,
        name: "HDR Super Bright",
        desc: "Expanded dynamic range look, bright vivid specular highlights",
        sat: 1.35,
        contrast: 1.08,
        wb: (1.01, 1.01, 1.02),
        offset: -0.01,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 11,
        name: "Deep Contrast",
        desc: "Deep blacks, crisp edges and high dynamic depth",
        sat: 1.20,
        contrast: 1.12,
        wb: (1.00, 1.00, 1.00),
        offset: -0.02,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 12,
        name: "Nature & Forest",
        desc: "Enhanced foliage greens, flora and warm natural earth tones",
        sat: 1.35,
        contrast: 1.03,
        wb: (0.97, 1.08, 0.97),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 13,
        name: "Ocean & Sky",
        desc: "Deep turquoise, aquatic blues and clean open skies",
        sat: 1.35,
        contrast: 1.04,
        wb: (0.95, 1.02, 1.08),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 14,
        name: "Sunset Warmth",
        desc: "Golden hour sunset glow, warm amber and soothing tones",
        sat: 1.30,
        contrast: 1.03,
        wb: (1.08, 1.01, 0.90),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 15,
        name: "Midnight Dark",
        desc: "Low blue-light eye comfort profile for late-night viewing",
        sat: 1.10,
        contrast: 0.98,
        wb: (1.06, 0.98, 0.85),
        offset: -0.01,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 16,
        name: "Cold Ice",
        desc: "Crisp cool Nordic blue tint with razor-sharp clean highlights",
        sat: 1.25,
        contrast: 1.03,
        wb: (0.94, 0.98, 1.07),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 17,
        name: "Black & Gold",
        desc: "Deep inky blacks with rich warm gold and bronze highlights",
        sat: 1.20,
        contrast: 1.10,
        wb: (1.07, 1.02, 0.88),
        offset: -0.02,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 18,
        name: "Digital Vibrance",
        desc: "Nvidia Digital Vibrance style high-intensity esports pop",
        sat: 1.50,
        contrast: 1.00,
        wb: (1.00, 1.00, 1.00),
        offset: 0.0,
        custom_matrix: None,
    },
    ColorProfileDef {
        id: 19,
        name: "Color Blind (Red-Green)",
        desc: "Daltonization assist: separates red & green overlapping spectra",
        sat: 1.30,
        contrast: 1.05,
        wb: (1.0, 1.0, 1.0),
        offset: 0.0,
        custom_matrix: Some([
            [0.85, 0.25, 0.00, 0.0, 0.0],
            [0.10, 0.95, 0.00, 0.0, 0.0],
            [0.00, 0.15, 0.90, 0.0, 0.0],
            [0.00, 0.00, 0.00, 1.0, 0.0],
            [0.00, 0.00, 0.00, 0.0, 1.0],
        ]),
    },
    ColorProfileDef {
        id: 20,
        name: "Color Blind (Blue-Yellow)",
        desc: "Daltonization assist: separates blue & yellow overlapping spectra",
        sat: 1.30,
        contrast: 1.05,
        wb: (1.0, 1.0, 1.0),
        offset: 0.0,
        custom_matrix: Some([
            [1.00, 0.05, 0.00, 0.0, 0.0],
            [0.00, 0.90, 0.15, 0.0, 0.0],
            [0.00, 0.30, 0.75, 0.0, 0.0],
            [0.00, 0.00, 0.00, 1.0, 0.0],
            [0.00, 0.00, 0.00, 0.0, 1.0],
        ]),
    },
    color_profile(
        21,
        "Neutral Contrast",
        "Adds contrast with a neutral white balance",
        1.00,
        1.08,
        (1.00, 1.00, 1.00),
        -0.01,
    ),
    color_profile(
        22,
        "Soft Contrast",
        "Softens contrast and reduces color intensity",
        0.92,
        0.92,
        (1.00, 1.00, 1.00),
        0.03,
    ),
    color_profile(
        23,
        "Pastel",
        "Soft pastel colors with brighter shadows",
        0.75,
        0.95,
        (1.01, 1.00, 1.03),
        0.03,
    ),
    color_profile(
        24,
        "Muted Color",
        "Reduces saturation with a neutral tint",
        0.62,
        1.00,
        (1.00, 1.00, 1.00),
        0.00,
    ),
    color_profile(
        25,
        "Warm Paper",
        "Warm white balance with softer text contrast",
        0.82,
        0.96,
        (1.06, 1.02, 0.84),
        0.01,
    ),
    color_profile(
        26,
        "Cool Paper",
        "Cool white balance with softer text contrast",
        0.87,
        0.94,
        (0.96, 1.01, 1.06),
        0.02,
    ),
    color_profile(
        27,
        "Amber Reading",
        "Strong amber tint with reduced blue",
        0.72,
        0.98,
        (1.10, 1.00, 0.68),
        0.00,
    ),
    color_profile(
        28,
        "Soft Night",
        "Dims colors with a gentle warm tint",
        0.82,
        0.88,
        (1.05, 0.96, 0.80),
        0.01,
    ),
    color_profile(
        29,
        "Grayscale",
        "Converts every color to neutral grayscale",
        0.00,
        1.00,
        (1.00, 1.00, 1.00),
        0.00,
    ),
    color_profile(
        30,
        "High Contrast B&W",
        "Grayscale with darker blacks and brighter highlights",
        0.00,
        1.23,
        (1.00, 1.00, 1.00),
        -0.08,
    ),
    color_profile(
        31,
        "Soft B&W",
        "Grayscale with lifted shadows",
        0.00,
        0.88,
        (1.00, 1.00, 1.00),
        0.05,
    ),
    color_profile(
        32,
        "Sepia",
        "Vintage brown-toned grayscale",
        0.00,
        1.00,
        (1.12, 0.97, 0.76),
        0.01,
    ),
    color_profile(
        33,
        "Cyanotype",
        "Cool monochrome with a distinct blue tint",
        0.00,
        1.03,
        (0.74, 0.96, 1.15),
        0.00,
    ),
    color_profile(
        34,
        "Silver Screen",
        "Low saturation and deep shadows for films",
        0.28,
        1.13,
        (0.99, 1.01, 1.04),
        -0.03,
    ),
    color_profile(
        35,
        "Cinema Neutral",
        "Moderate film contrast with neutral whites",
        1.10,
        1.09,
        (1.00, 1.00, 1.00),
        -0.02,
    ),
    color_profile(
        36,
        "Cinema Cool",
        "Cool highlights and deep film shadows",
        1.12,
        1.09,
        (0.95, 1.00, 1.07),
        -0.02,
    ),
    color_profile(
        37,
        "Faded Film",
        "Lifted blacks and muted warm colors",
        0.78,
        0.91,
        (1.05, 1.00, 0.92),
        0.05,
    ),
    color_profile(
        38,
        "Classic Slide Film",
        "Bold saturation and crisp film contrast",
        1.49,
        1.09,
        (1.02, 1.01, 0.97),
        -0.02,
    ),
    color_profile(
        39,
        "Teal Night",
        "Boosts blue and green in dark scenes",
        1.23,
        1.04,
        (0.91, 1.05, 1.08),
        -0.01,
    ),
    color_profile(
        40,
        "Rose Tint",
        "Adds a soft pink tint to bright colors",
        0.94,
        0.99,
        (1.09, 0.97, 1.02),
        0.01,
    ),
    color_profile(
        41,
        "Lavender",
        "Adds a cool violet tint with soft contrast",
        0.91,
        0.95,
        (1.04, 0.95, 1.10),
        0.02,
    ),
    color_profile(
        42,
        "Emerald",
        "Emphasizes green with deep natural tones",
        1.30,
        1.07,
        (0.94, 1.11, 0.95),
        -0.01,
    ),
    color_profile(
        43,
        "Desert Sand",
        "Warm earthy colors with subdued blues",
        1.03,
        1.04,
        (1.09, 1.02, 0.87),
        0.00,
    ),
    color_profile(
        44,
        "Tropical Water",
        "Rich turquoise and bright saturated blues",
        1.46,
        1.03,
        (0.91, 1.07, 1.10),
        0.00,
    ),
    color_profile(
        45,
        "Overcast",
        "Cooler, subdued colors with soft highlights",
        0.82,
        0.97,
        (0.96, 1.00, 1.05),
        0.01,
    ),
    color_profile(
        46,
        "Autumn Leaves",
        "Deep reds and warm foliage with stronger contrast",
        1.30,
        1.09,
        (1.12, 1.02, 0.91),
        -0.02,
    ),
    color_profile(
        47,
        "Snow Day",
        "Brightens cool whites and gently reduces saturation",
        0.85,
        1.05,
        (0.96, 1.01, 1.08),
        0.02,
    ),
    color_profile(
        48,
        "Shadow Lift",
        "Makes dark areas easier to see",
        1.08,
        0.94,
        (1.00, 1.00, 1.00),
        0.07,
    ),
    color_profile(
        49,
        "Arcade Color",
        "Saturated colors with a small boost to brightness",
        1.59,
        1.03,
        (1.02, 0.99, 1.01),
        0.02,
    ),
    color_profile(
        50,
        "Deep Space",
        "Deep shadows with a cool blue bias",
        1.16,
        1.17,
        (0.92, 0.98, 1.10),
        -0.04,
    ),
];

pub fn build_profile_matrix(
    sat: f32,
    contrast: f32,
    wb_r: f32,
    wb_g: f32,
    wb_b: f32,
    offset_rgb: f32,
) -> MagColorEffect {
    const LUM_R: f32 = 0.2126;
    const LUM_G: f32 = 0.7152;
    const LUM_B: f32 = 0.0722;

    let col = |target_row: usize, wb: f32| -> [f32; 3] {
        let base_r = LUM_R * (1.0 - sat) + if target_row == 0 { sat } else { 0.0 };
        let base_g = LUM_G * (1.0 - sat) + if target_row == 1 { sat } else { 0.0 };
        let base_b = LUM_B * (1.0 - sat) + if target_row == 2 { sat } else { 0.0 };
        let s = contrast * wb;
        [base_r * s, base_g * s, base_b * s]
    };

    let c0 = col(0, wb_r);
    let c1 = col(1, wb_g);
    let c2 = col(2, wb_b);

    MagColorEffect {
        transform: [
            [c0[0], c1[0], c2[0], 0.0, 0.0],
            [c0[1], c1[1], c2[1], 0.0, 0.0],
            [c0[2], c1[2], c2[2], 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0, 0.0],
            [offset_rgb, offset_rgb, offset_rgb, 0.0, 1.0],
        ],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayColorMode {
    Off = 0,
    Normal = 1,
    OledVivid = 2,
    EInk = 3,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagColorEffect {
    pub transform: [[f32; 5]; 5],
}

impl MagColorEffect {
    pub const fn identity() -> Self {
        Self {
            transform: [
                [1.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
}

fn normalize_intensity_limit(percent: i32) -> i32 {
    ((percent.clamp(100, 900) + 50) / 100) * 100
}

fn read_intensity(percent: u32, saved_limit: Option<u32>) -> (i32, i32) {
    let percent = (percent as i32).clamp(MIN_INTENSITY, 900);
    let default_limit = ((percent.max(100) + 99) / 100) * 100;
    let limit = saved_limit
        .and_then(|value| i32::try_from(value).ok())
        .map_or(default_limit, normalize_intensity_limit);
    (percent.min(limit), limit)
}

fn profile_color_effect(profile: &ColorProfileDef, percent: i32) -> MagColorEffect {
    if percent < 0 {
        return oled_vivid_matrix_with_intensity(percent);
    }
    let mut effect = profile.custom_matrix.map_or_else(
        || {
            build_profile_matrix(
                profile.sat,
                profile.contrast,
                profile.wb.0,
                profile.wb.1,
                profile.wb.2,
                profile.offset,
            )
        },
        |transform| MagColorEffect { transform },
    );
    let scale = percent.clamp(0, 900) as f32 / 100.0;
    if scale != 1.0 {
        let identity = MagColorEffect::identity().transform;
        for (row, neutral_row) in effect.transform.iter_mut().zip(identity) {
            for (channel, neutral) in row.iter_mut().zip(neutral_row) {
                *channel = neutral + (*channel - neutral) * scale;
            }
        }
    }
    effect
}

/// Builds a restrained color matrix that keeps skin tones and game highlights intact.
/// Default 100% intensity maintains base saturation SAT_R: 1.30, SAT_G: 1.40, SAT_B: 1.40.
#[allow(dead_code)]
pub fn oled_vivid_matrix() -> MagColorEffect {
    oled_vivid_matrix_with_intensity(100)
}

/// Allows user to freely scale OLED saturation up or down using the mouse scroll wheel.
/// Range -500% to +500%, adjusts in ±10% increments.
/// Equal scaling across all channels, strictly zero brightness or contrast change (preserving Windows native brightness).
pub fn oled_vivid_matrix_with_intensity(intensity: i32) -> MagColorEffect {
    const LUM_R: f32 = 0.2126;
    const LUM_G: f32 = 0.7152;
    const LUM_B: f32 = 0.0722;

    let clamped = intensity.clamp(-100, 100);

    // At intensity = 0: sat = 1.0 (neutral 100% original color)
    // At intensity = +100: sat = 1.50 (+50% saturation, vivid OLED)
    // At intensity = -100: sat = 0.0 (monochrome desaturation, pure black and white)
    let sat = if clamped >= 0 {
        1.0 + 0.50 * (clamped as f32 / 100.0)
    } else {
        (1.0 + 1.00 * (clamped as f32 / 100.0)).max(0.0)
    };

    // Zero contrast or luminance gain, zero black offset: brightness strictly untouched
    let contrast_gain = 1.0;
    let black_offset = 0.0;

    // Neutral 1:1 white balance across all channels
    const WB_R: f32 = 1.0;
    const WB_G: f32 = 1.0;
    const WB_B: f32 = 1.0;

    let col = |sat_val: f32, target_row: usize, wb: f32| -> [f32; 3] {
        let base_r = LUM_R * (1.0 - sat_val) + if target_row == 0 { sat_val } else { 0.0 };
        let base_g = LUM_G * (1.0 - sat_val) + if target_row == 1 { sat_val } else { 0.0 };
        let base_b = LUM_B * (1.0 - sat_val) + if target_row == 2 { sat_val } else { 0.0 };
        let s = contrast_gain * wb;
        [base_r * s, base_g * s, base_b * s]
    };

    let c0 = col(sat, 0, WB_R);
    let c1 = col(sat, 1, WB_G);
    let c2 = col(sat, 2, WB_B);

    MagColorEffect {
        transform: [
            [c0[0], c1[0], c2[0], 0.0, 0.0],
            [c0[1], c1[1], c2[1], 0.0, 0.0],
            [c0[2], c1[2], c2[2], 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0, 0.0],
            [black_offset, black_offset, black_offset, 0.0, 1.0],
        ],
    }
}

/// E-Ink / Paper tablet color matrix.
/// Strictly zero brightness or contrast change (preserving Windows native brightness).
/// Adjusts saturation: 0% = pure black and white monochrome (0-color ink), higher % restores subtle saturation.
pub fn eink_reading_matrix(saturation_percent: u32) -> MagColorEffect {
    const LUM_R: f32 = 0.2126;
    const LUM_G: f32 = 0.7152;
    const LUM_B: f32 = 0.0722;

    let sat = (saturation_percent as f32 / 100.0).clamp(0.0, 2.0);

    let col = |sat_val: f32, target_row: usize| -> [f32; 3] {
        let base_r = LUM_R * (1.0 - sat_val) + if target_row == 0 { sat_val } else { 0.0 };
        let base_g = LUM_G * (1.0 - sat_val) + if target_row == 1 { sat_val } else { 0.0 };
        let base_b = LUM_B * (1.0 - sat_val) + if target_row == 2 { sat_val } else { 0.0 };
        [base_r, base_g, base_b]
    };

    let c0 = col(sat, 0);
    let c1 = col(sat, 1);
    let c2 = col(sat, 2);

    MagColorEffect {
        transform: [
            [c0[0], c1[0], c2[0], 0.0, 0.0],
            [c0[1], c1[1], c2[1], 0.0, 0.0],
            [c0[2], c1[2], c2[2], 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 1.0],
        ],
    }
}

/// Evaluates the non-linear dehaze S-curve + shadow gamma toe in `[0.0, 1.0]`.
/// Strips milky LCD fog while keeping shadows open, deep inky OLED blacks, and highlights crisp.
pub fn dehaze_transfer(x: f32) -> f32 {
    const TOE_GAMMA: f32 = 1.05;
    const S_STRENGTH: f32 = 0.22;

    let t = x.clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    let blended = (1.0 - S_STRENGTH) * t + S_STRENGTH * smooth;
    blended.clamp(0.0, 1.0).powf(TOE_GAMMA)
}

/// Builds a default linear 1:1 identity gamma ramp [0..65535].
pub fn identity_gamma_ramp() -> [u16; 768] {
    let mut ramp = [0u16; 768];
    for i in 0..256 {
        let value = ((i as u32 * 65535) / 255) as u16;
        ramp[i] = value;
        ramp[256 + i] = value;
        ramp[512 + i] = value;
    }
    ramp
}

/// Builds a Windows 256-entry RGB `SetDeviceGammaRamp` table using `dehaze_transfer`.
pub fn oled_dehaze_gamma_ramp() -> [u16; 768] {
    let mut ramp = [0u16; 768];
    for i in 0..256 {
        let y = dehaze_transfer(i as f32 / 255.0);
        let value = (y * 65535.0).round().clamp(0.0, 65535.0) as u16;
        ramp[i] = value;
        ramp[256 + i] = value;
        ramp[512 + i] = value;
    }
    ramp
}

/// E-Ink / Paper tablet reading gamma curve that softens peak LED white glare (like reflective e-paper)
/// while keeping ink text razor-sharp without crushing shadow detail.
#[allow(dead_code)]
pub fn eink_paper_gamma_ramp() -> [u16; 768] {
    let mut ramp = [0u16; 768];
    for i in 0..256 {
        let x = i as f32 / 255.0;
        let y = x.powf(0.98) * 0.95;
        let value = (y * 65535.0).round().clamp(0.0, 65535.0) as u16;
        ramp[i] = value;
        ramp[256 + i] = value;
        ramp[512 + i] = value;
    }
    ramp
}

type MagInitializeFn = unsafe extern "system" fn() -> BOOL;
type MagUninitializeFn = unsafe extern "system" fn() -> BOOL;
type MagSetFullscreenColorEffectFn = unsafe extern "system" fn(*const MagColorEffect) -> BOOL;
type GetDeviceGammaRampFn = unsafe extern "system" fn(HDC, *mut c_void) -> BOOL;
type SetDeviceGammaRampFn = unsafe extern "system" fn(HDC, *const c_void) -> BOOL;

struct MagApi {
    _module: HMODULE,
    initialize: MagInitializeFn,
    uninitialize: MagUninitializeFn,
    set_fullscreen_color_effect: MagSetFullscreenColorEffectFn,
}

unsafe impl Send for MagApi {}
unsafe impl Sync for MagApi {}

struct GdiGammaApi {
    _module: HMODULE,
    get_ramp: GetDeviceGammaRampFn,
    set_ramp: SetDeviceGammaRampFn,
}

unsafe impl Send for GdiGammaApi {}
unsafe impl Sync for GdiGammaApi {}

static MAG_API: OnceLock<Result<MagApi, String>> = OnceLock::new();
static GDI_GAMMA_API: OnceLock<Result<GdiGammaApi, String>> = OnceLock::new();

fn resolve_proc<T>(module: HMODULE, symbol: PCSTR) -> Result<T, String> {
    let address = unsafe { GetProcAddress(module, symbol) }.ok_or_else(|| {
        format!("Display API symbol unavailable: {:?}", unsafe {
            GetLastError()
        })
    })?;
    Ok(unsafe { std::mem::transmute_copy::<*const c_void, T>(&(address as *const c_void)) })
}

fn load_mag_api() -> Result<&'static MagApi, String> {
    MAG_API
        .get_or_init(|| {
            let module = unsafe { LoadLibraryW(w!("Magnification.dll")) }
                .map_err(|error| format!("Could not load Windows Magnification.dll: {error}"))?;
            Ok(MagApi {
                _module: module,
                initialize: resolve_proc(module, s!("MagInitialize"))?,
                uninitialize: resolve_proc(module, s!("MagUninitialize"))?,
                set_fullscreen_color_effect: resolve_proc(
                    module,
                    s!("MagSetFullscreenColorEffect"),
                )?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn load_gdi_gamma_api() -> Result<&'static GdiGammaApi, String> {
    GDI_GAMMA_API
        .get_or_init(|| {
            let module = unsafe { LoadLibraryW(w!("gdi32.dll")) }
                .map_err(|error| format!("Could not load Windows gdi32.dll: {error}"))?;
            Ok(GdiGammaApi {
                _module: module,
                get_ramp: resolve_proc(module, s!("GetDeviceGammaRamp"))?,
                set_ramp: resolve_proc(module, s!("SetDeviceGammaRamp"))?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

unsafe extern "system" fn collect_monitor_proc(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let devices = unsafe { &mut *(data.0 as *mut Vec<[u16; 32]>) };
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    if unsafe {
        GetMonitorInfoW(
            monitor,
            &mut info as *mut MONITORINFOEXW as *mut MONITORINFO,
        )
    }
    .as_bool()
        && info.szDevice[0] != 0
    {
        devices.push(info.szDevice);
    }
    BOOL(1)
}

fn enumerate_monitor_devices() -> Vec<[u16; 32]> {
    let mut devices = Vec::new();
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor_proc),
            LPARAM(&mut devices as *mut Vec<[u16; 32]> as isize),
        )
    };
    if devices.is_empty() {
        devices.push([0u16; 32]);
    }
    devices
}

fn with_display_dc<T>(device: &[u16; 32], f: impl FnOnce(HDC) -> T) -> Option<T> {
    if device[0] != 0 {
        let hdc = unsafe { CreateDCW(w!("DISPLAY"), PCWSTR(device.as_ptr()), None, None) };
        if !hdc.is_invalid() {
            let result = f(hdc);
            unsafe {
                let _ = DeleteDC(hdc);
            }
            return Some(result);
        }
    }
    let hdc = unsafe { GetDC(None) };
    if hdc.is_invalid() {
        return None;
    }
    let result = f(hdc);
    unsafe {
        let _ = ReleaseDC(None, hdc);
    }
    Some(result)
}

pub fn load_persisted_settings() -> (DisplayColorMode, i32, i32, u32, usize, usize, bool) {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(PREF_SUBKEY, KEY_READ);
    match key {
        Ok(k) => {
            let m = k.get_value::<u32, _>(PREF_VALUE).unwrap_or(0);
            let mode = match m {
                1 => DisplayColorMode::Normal,
                2 => DisplayColorMode::OledVivid,
                3 => DisplayColorMode::EInk,
                _ => DisplayColorMode::Off,
            };
            let raw_int = k.get_value::<u32, _>(PREF_INTENSITY).unwrap_or(100);
            let (intensity, limit) =
                read_intensity(raw_int, k.get_value(PREF_INTENSITY_LIMIT).ok());
            let eink_contrast = k
                .get_value::<u32, _>(PREF_EINK_CONTRAST)
                .unwrap_or(0)
                .clamp(0, 200);
            let prof_id = k.get_value::<u32, _>(PREF_PROFILE_ID).unwrap_or(0) as usize;
            let sel_id = k
                .get_value::<u32, _>(PREF_SELECTED_PROFILE)
                .unwrap_or(if prof_id > 0 { prof_id as u32 } else { 1 })
                as usize;
            let is_oled = k.get_value::<u32, _>(PREF_IS_OLED).unwrap_or(
                if mode == DisplayColorMode::OledVivid {
                    1
                } else {
                    0
                },
            ) != 0;
            let effective_selected = sel_id.clamp(1, COLOR_PROFILES.len() - 1);
            let effective_active = if mode != DisplayColorMode::Off {
                if prof_id > 0 {
                    prof_id.min(COLOR_PROFILES.len() - 1)
                } else {
                    effective_selected
                }
            } else {
                0
            };
            (
                mode,
                intensity,
                limit,
                eink_contrast,
                effective_active,
                effective_selected,
                is_oled,
            )
        }
        Err(_) => (DisplayColorMode::Off, 100, 100, 0, 0, 1, false),
    }
}

#[allow(dead_code)]
pub fn is_persisted_enabled() -> bool {
    let (mode, _, _, _, _, _, _) = load_persisted_settings();
    mode != DisplayColorMode::Off
}

fn save_persisted_settings(
    mode: DisplayColorMode,
    intensity: i32,
    limit: i32,
    eink_contrast: u32,
) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(PREF_SUBKEY)
        .map_err(|error| format!("Could not save display color setting: {error}"))?;
    key.set_value(PREF_VALUE, &(mode as u32))
        .map_err(|error| format!("Could not write display color setting: {error}"))?;
    let raw_int = intensity as u32;
    key.set_value(PREF_INTENSITY, &raw_int)
        .map_err(|error| format!("Could not write display vivid intensity: {error}"))?;
    key.set_value(PREF_INTENSITY_LIMIT, &(limit as u32))
        .map_err(|error| format!("Could not save the display intensity limit: {error}"))?;
    key.set_value(PREF_EINK_CONTRAST, &eink_contrast)
        .map_err(|error| format!("Could not write display e-ink contrast: {error}"))?;
    Ok(())
}

fn save_persisted_profile(selected_id: u32, is_oled: bool) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(PREF_SUBKEY)
        .map_err(|error| format!("Could not save display profile: {error}"))?;
    if selected_id > 0 {
        let _ = key.set_value(PREF_SELECTED_PROFILE, &selected_id);
    }
    key.set_value(PREF_PROFILE_ID, &selected_id)
        .map_err(|error| format!("Could not write display profile id: {error}"))?;
    let oled_val: u32 = if is_oled { 1 } else { 0 };
    key.set_value(PREF_IS_OLED, &oled_val)
        .map_err(|error| format!("Could not write display profile oled flag: {error}"))?;
    Ok(())
}

pub struct DisplayColorController {
    initialized: bool,
    mode: DisplayColorMode,
    vivid_intensity: i32,
    intensity_limit: i32,
    eink_contrast: u32,
    active_profile: usize,
    selected_profile: usize,
    is_oled: bool,
    saved_ramps: Vec<([u16; 32], [u16; 768])>,
    error: Option<String>,
}

impl DisplayColorController {
    pub fn new_from_persisted() -> Self {
        let (
            mode,
            vivid_intensity,
            intensity_limit,
            eink_contrast,
            active_profile,
            selected_profile,
            is_oled,
        ) = load_persisted_settings();
        let mut controller = Self {
            initialized: false,
            mode: DisplayColorMode::Off,
            vivid_intensity,
            intensity_limit,
            eink_contrast,
            active_profile: 0,
            selected_profile,
            is_oled,
            saved_ramps: Vec::new(),
            error: None,
        };
        if mode != DisplayColorMode::Off && mode != DisplayColorMode::EInk && active_profile > 0 {
            if let Err(error) = controller.set_profile(active_profile, is_oled) {
                controller.error = Some(error);
            }
        } else if mode != DisplayColorMode::Off
            && let Err(error) = controller.apply_mode(mode)
        {
            controller.error = Some(error);
        }
        controller
    }

    pub fn is_enabled(&self) -> bool {
        self.mode != DisplayColorMode::Off
    }

    pub fn active_profile(&self) -> usize {
        self.active_profile
    }

    pub fn selected_profile(&self) -> usize {
        self.selected_profile.clamp(1, COLOR_PROFILES.len() - 1)
    }

    pub fn is_oled(&self) -> bool {
        self.is_oled
    }

    pub fn set_profile(&mut self, profile_id: usize, is_oled: bool) -> Result<(), String> {
        let profile_id = profile_id.min(COLOR_PROFILES.len() - 1);
        if profile_id == 0 {
            self.shutdown();
            self.active_profile = 0;
            self.is_oled = is_oled;
            self.error = None;
            let _ = save_persisted_profile(0, is_oled);
            let _ = save_persisted_settings(
                DisplayColorMode::Off,
                self.vivid_intensity,
                self.intensity_limit,
                self.eink_contrast,
            );
            return Ok(());
        }

        let api = load_mag_api()?;
        if !self.initialized {
            let init_ok = unsafe { (api.initialize)() }.as_bool();
            if !init_ok {
                return Err(format!(
                    "Could not initialize Windows display color filter ({:?}).",
                    unsafe { GetLastError() }
                ));
            }
            self.initialized = true;
        }

        let prof = &COLOR_PROFILES[profile_id];
        let effect = profile_color_effect(prof, self.vivid_intensity);
        let applied = unsafe { (api.set_fullscreen_color_effect)(&effect) }.as_bool();
        if !applied {
            return Err(format!(
                "Could not apply display profile {}: ({:?}).",
                prof.name,
                unsafe { GetLastError() }
            ));
        }

        if is_oled {
            self.apply_dehaze_gamma();
            self.mode = DisplayColorMode::OledVivid;
        } else {
            self.restore_gamma();
            self.mode = DisplayColorMode::Normal;
        }

        self.selected_profile = profile_id;
        self.active_profile = profile_id;
        self.is_oled = is_oled;
        self.error = None;
        let _ = save_persisted_profile(profile_id as u32, is_oled);
        let _ = save_persisted_settings(
            self.mode,
            self.vivid_intensity,
            self.intensity_limit,
            self.eink_contrast,
        );
        Ok(())
    }

    #[allow(dead_code)]
    pub fn mode(&self) -> DisplayColorMode {
        self.mode
    }

    pub fn vivid_intensity(&self) -> i32 {
        self.vivid_intensity
    }

    pub fn intensity_limit(&self) -> i32 {
        self.intensity_limit
    }

    #[allow(dead_code)]
    pub fn eink_contrast(&self) -> u32 {
        self.eink_contrast
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    #[allow(dead_code)]
    pub fn set_enabled(&mut self, enabled: bool) -> Result<bool, String> {
        let target = if enabled {
            if self.is_oled {
                DisplayColorMode::OledVivid
            } else {
                DisplayColorMode::Normal
            }
        } else {
            DisplayColorMode::Off
        };
        self.set_mode(target)?;
        Ok(self.is_enabled())
    }

    pub fn set_mode(&mut self, target: DisplayColorMode) -> Result<DisplayColorMode, String> {
        match target {
            DisplayColorMode::Off => {
                self.shutdown();
                self.active_profile = 0;
                let _ = save_persisted_profile(0, self.is_oled);
            }
            DisplayColorMode::Normal => {
                let pid = self.selected_profile.clamp(1, COLOR_PROFILES.len() - 1);
                self.set_profile(pid, false)?;
            }
            DisplayColorMode::OledVivid => {
                let pid = self.selected_profile.clamp(1, COLOR_PROFILES.len() - 1);
                self.set_profile(pid, true)?;
            }
            DisplayColorMode::EInk => {
                self.apply_mode(target)?;
            }
        }
        let _ = save_persisted_settings(
            self.mode,
            self.vivid_intensity,
            self.intensity_limit,
            self.eink_contrast,
        );
        Ok(self.mode)
    }

    #[allow(dead_code)]
    pub fn toggle_oled(&mut self) -> Result<DisplayColorMode, String> {
        let next = if self.mode == DisplayColorMode::OledVivid {
            DisplayColorMode::Off
        } else {
            DisplayColorMode::OledVivid
        };
        self.set_mode(next)
    }

    #[allow(dead_code)]
    pub fn toggle_eink(&mut self) -> Result<DisplayColorMode, String> {
        let next = if self.mode == DisplayColorMode::EInk {
            DisplayColorMode::Off
        } else {
            DisplayColorMode::EInk
        };
        self.set_mode(next)
    }

    pub fn adjust_intensity(&mut self, delta: i32) -> Result<i32, String> {
        self.update_intensity(
            self.vivid_intensity.saturating_add(delta),
            self.intensity_limit,
        )
    }

    pub fn set_intensity_limit(&mut self, limit: i32) -> Result<i32, String> {
        self.update_intensity(self.vivid_intensity, normalize_intensity_limit(limit))
    }

    fn update_intensity(&mut self, percent: i32, limit: i32) -> Result<i32, String> {
        let (previous, old_limit) = (self.vivid_intensity, self.intensity_limit);
        let percent = percent.clamp(MIN_INTENSITY, limit);
        if percent == previous && limit == old_limit {
            return Ok(percent);
        }
        self.vivid_intensity = percent;
        self.intensity_limit = limit;
        if percent != previous
            && matches!(
                self.mode,
                DisplayColorMode::Normal | DisplayColorMode::OledVivid
            )
            && let Err(error) = self.set_profile(self.active_profile, self.is_oled)
        {
            self.vivid_intensity = previous;
            self.intensity_limit = old_limit;
            return Err(error);
        }
        save_persisted_settings(self.mode, percent, limit, self.eink_contrast)?;
        Ok(self.vivid_intensity)
    }

    fn capture_original_gamma_if_needed(&mut self, gdi: &GdiGammaApi) {
        let dehaze_ramp = oled_dehaze_gamma_ramp();
        for device in enumerate_monitor_devices() {
            if self
                .saved_ramps
                .iter()
                .any(|(existing, _)| existing == &device)
            {
                continue;
            }
            let captured = with_display_dc(&device, |hdc| {
                let mut orig = [0u16; 768];
                let ok = unsafe { (gdi.get_ramp)(hdc, orig.as_mut_ptr().cast()) }.as_bool();
                if ok { Some(orig) } else { None }
            })
            .flatten();
            if let Some(mut orig) = captured {
                let is_already_dehazed = orig
                    .iter()
                    .zip(dehaze_ramp.iter())
                    .all(|(&a, &b)| (a as i32 - b as i32).abs() <= 64);
                if is_already_dehazed {
                    orig = identity_gamma_ramp();
                }
                self.saved_ramps.push((device, orig));
            }
        }
    }

    #[allow(dead_code)]
    fn apply_dehaze_gamma(&mut self) {
        let Ok(gdi) = load_gdi_gamma_api() else {
            return;
        };
        self.capture_original_gamma_if_needed(gdi);
        let dehaze_ramp = oled_dehaze_gamma_ramp();
        for (device, _) in &self.saved_ramps {
            let _ = with_display_dc(device, |hdc| unsafe {
                let _ = (gdi.set_ramp)(hdc, dehaze_ramp.as_ptr().cast());
            });
        }
    }

    #[allow(dead_code)]
    fn apply_eink_gamma(&mut self) {
        let Ok(gdi) = load_gdi_gamma_api() else {
            return;
        };
        self.capture_original_gamma_if_needed(gdi);
        let paper_ramp = eink_paper_gamma_ramp();
        for (device, _) in &self.saved_ramps {
            let _ = with_display_dc(device, |hdc| unsafe {
                let _ = (gdi.set_ramp)(hdc, paper_ramp.as_ptr().cast());
            });
        }
    }

    fn restore_gamma(&mut self) {
        if self.saved_ramps.is_empty() {
            return;
        }
        if let Ok(gdi) = load_gdi_gamma_api() {
            for (device, orig) in &self.saved_ramps {
                let _ = with_display_dc(device, |hdc| unsafe {
                    let _ = (gdi.set_ramp)(hdc, orig.as_ptr().cast());
                });
            }
        }
    }

    pub fn shutdown(&mut self) {
        self.restore_gamma();
        self.saved_ramps.clear();
        if self.initialized {
            if let Ok(api) = load_mag_api() {
                let identity = MagColorEffect::identity();
                unsafe {
                    let _ = (api.set_fullscreen_color_effect)(&identity);
                    let _ = (api.uninitialize)();
                }
            }
            self.initialized = false;
            self.mode = DisplayColorMode::Off;
        }
    }

    fn apply_mode(&mut self, target: DisplayColorMode) -> Result<(), String> {
        let api = load_mag_api()?;
        match target {
            DisplayColorMode::Off => {
                self.shutdown();
                self.error = None;
                Ok(())
            }
            DisplayColorMode::Normal => {
                if !self.initialized {
                    let init_ok = unsafe { (api.initialize)() }.as_bool();
                    if !init_ok {
                        return Err(format!(
                            "Could not initialize Windows display color filter ({:?}).",
                            unsafe { GetLastError() }
                        ));
                    }
                    self.initialized = true;
                }
                let effect = oled_vivid_matrix_with_intensity(self.vivid_intensity);
                let applied = unsafe { (api.set_fullscreen_color_effect)(&effect) }.as_bool();
                if !applied {
                    return Err(format!(
                        "Could not apply Normal display profile ({:?}).",
                        unsafe { GetLastError() }
                    ));
                }
                self.restore_gamma();
                self.mode = DisplayColorMode::Normal;
                self.error = None;
                Ok(())
            }
            DisplayColorMode::OledVivid => {
                if !self.initialized {
                    let init_ok = unsafe { (api.initialize)() }.as_bool();
                    if !init_ok {
                        return Err(format!(
                            "Could not initialize Windows display color filter ({:?}).",
                            unsafe { GetLastError() }
                        ));
                    }
                    self.initialized = true;
                }
                let effect = oled_vivid_matrix_with_intensity(self.vivid_intensity);
                let applied = unsafe { (api.set_fullscreen_color_effect)(&effect) }.as_bool();
                if !applied {
                    return Err(format!(
                        "Could not apply OLED vivid display profile ({:?}).",
                        unsafe { GetLastError() }
                    ));
                }
                // Apply hardware dehaze gamma curve for inky deep OLED blacks and LCD fog removal
                self.apply_dehaze_gamma();
                self.mode = DisplayColorMode::OledVivid;
                self.error = None;
                Ok(())
            }
            DisplayColorMode::EInk => {
                if !self.initialized {
                    let init_ok = unsafe { (api.initialize)() }.as_bool();
                    if !init_ok {
                        return Err(format!(
                            "Could not initialize Windows display color filter ({:?}).",
                            unsafe { GetLastError() }
                        ));
                    }
                    self.initialized = true;
                }
                let effect = eink_reading_matrix(self.eink_contrast);
                let applied = unsafe { (api.set_fullscreen_color_effect)(&effect) }.as_bool();
                if !applied {
                    return Err(format!(
                        "Could not apply E-Ink reading display profile ({:?}).",
                        unsafe { GetLastError() }
                    ));
                }
                // Strictly keep native brightness/gamma
                self.restore_gamma();
                self.mode = DisplayColorMode::EInk;
                self.error = None;
                Ok(())
            }
        }
    }
}

impl Drop for DisplayColorController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intensity_presets_scale_the_active_profile() {
        let profile = &COLOR_PROFILES[1];
        let baseline = profile_color_effect(profile, 100).transform;
        let amplified = profile_color_effect(profile, 900).transform;
        let stepped = profile_color_effect(profile, 110).transform;
        let identity = MagColorEffect::identity().transform;
        assert_eq!(profile_color_effect(profile, 0).transform, identity);
        assert_eq!(
            profile_color_effect(profile, -100),
            oled_vivid_matrix_with_intensity(-100)
        );
        for row in 0..5 {
            for column in 0..5 {
                let base = baseline[row][column] - identity[row][column];
                let expected = identity[row][column] + 9.0 * base;
                assert!((amplified[row][column] - expected).abs() < 0.0001);
                assert!(
                    (stepped[row][column] - (identity[row][column] + 1.1 * base)).abs() < 0.0001
                );
            }
        }
    }

    #[test]
    fn display_profiles_offer_fifty_distinct_selectable_transforms() {
        let profiles = &COLOR_PROFILES[1..];
        assert_eq!(profiles.len(), 50);
        for (index, profile) in profiles.iter().enumerate() {
            assert_eq!(profile.id, index + 1);
            let transform = profile_color_effect(profile, 100).transform;
            assert!(transform.iter().flatten().all(|value| value.is_finite()));
            assert!(profiles[..index].iter().all(|previous| {
                profile.name != previous.name
                    && transform != profile_color_effect(previous, 100).transform
            }));
        }
    }

    #[test]
    fn intensity_limit_preserves_older_settings_and_caps_new_values() {
        assert_eq!(read_intensity(300, None), (300, 300));
        assert_eq!(read_intensity(110, None), (110, 200));
        assert_eq!(read_intensity(90, Some(300)), (90, 300));
        assert_eq!(read_intensity(310, Some(200)), (200, 200));
        assert_eq!(read_intensity(0, Some(100)), (0, 100));
        assert_eq!(read_intensity(-100_i32 as u32, Some(100)), (-100, 100));
        assert_eq!(read_intensity(-110_i32 as u32, None), (-100, 100));
    }

    fn apply_matrix(effect: &MagColorEffect, rgb: [f32; 3]) -> [f32; 3] {
        let m = &effect.transform;
        let out = |col: usize| {
            (rgb[0] * m[0][col] + rgb[1] * m[1][col] + rgb[2] * m[2][col] + m[4][col])
                .clamp(0.0, 1.0)
        };
        [out(0), out(1), out(2)]
    }

    #[allow(dead_code)]
    fn apply_combined(effect: &MagColorEffect, rgb: [f32; 3]) -> [f32; 3] {
        let linear = apply_matrix(effect, rgb);
        [
            dehaze_transfer(linear[0]),
            dehaze_transfer(linear[1]),
            dehaze_transfer(linear[2]),
        ]
    }

    #[test]
    fn oled_vivid_matrix_keeps_crisp_cool_neutral_white_and_grays() {
        let m = oled_vivid_matrix();
        let white = apply_matrix(&m, [1.0, 1.0, 1.0]);
        assert!(
            (white[0] - 1.0).abs() < 1e-5
                && (white[1] - 1.0).abs() < 1e-5
                && (white[2] - 1.0).abs() < 1e-5
        );

        let gray = apply_matrix(&m, [0.5, 0.5, 0.5]);
        assert!(
            (gray[0] - 0.5).abs() < 1e-5
                && (gray[1] - 0.5).abs() < 1e-5
                && (gray[2] - 0.5).abs() < 1e-5
        );
    }

    #[test]
    fn oled_vivid_boosts_saturation_while_preserving_luminance() {
        let m = oled_vivid_matrix();

        // Grayscale values remain completely unchanged
        for val in [0.015, 0.15, 0.5, 0.75] {
            let gray = apply_matrix(&m, [val, val, val]);
            assert!(
                (gray[0] - val).abs() < 1e-4
                    && (gray[1] - val).abs() < 1e-4
                    && (gray[2] - val).abs() < 1e-4
            );
        }

        // Colored scenes gain vivid equal saturation without clipping
        let game_red = apply_matrix(&m, [0.82, 0.26, 0.20]);
        assert!(game_red[0] > 0.82 && game_red[1] < 0.26 && game_red[2] < 0.20);

        let green = apply_matrix(&m, [0.22, 0.65, 0.18]);
        assert!(green[1] - green[0] > 0.65 - 0.22);

        let blue = apply_matrix(&m, [0.22, 0.38, 0.72]);
        assert!(blue[2] - blue[0] > 0.72 - 0.22);
    }

    #[test]
    fn oled_dehaze_gamma_ramp_is_monotonic_and_clears_shadow_fog() {
        let ramp = oled_dehaze_gamma_ramp();
        assert_eq!(ramp[0], 0);
        assert_eq!(ramp[255], 65535);
        for channel in 0..3 {
            let offset = channel * 256;
            for i in 1..256 {
                assert!(ramp[offset + i] >= ramp[offset + i - 1]);
            }
            // Shadow LUT bends down vs linear while upper highlights remain crisp.
            assert!(ramp[offset + 38] < 38 * 257);
            assert!(ramp[offset + 204] > 204 * 257);
        }
    }

    #[test]
    fn identity_matrix_leaves_all_samples_unchanged() {
        let id = MagColorEffect::identity();
        let sample = [0.27, 0.63, 0.81];
        let out = apply_matrix(&id, sample);
        assert!((out[0] - sample[0]).abs() < 1e-6);
        assert!((out[1] - sample[1]).abs() < 1e-6);
        assert!((out[2] - sample[2]).abs() < 1e-6);
    }

    #[test]
    fn eink_reading_matrix_converts_colors_to_pure_zero_color_monochrome() {
        let eink = eink_reading_matrix(0);

        // Pure red, green, blue should all output 0-color grayscale (R = G = B)
        let r_out = apply_matrix(&eink, [1.0, 0.0, 0.0]);
        let g_out = apply_matrix(&eink, [0.0, 1.0, 0.0]);
        let b_out = apply_matrix(&eink, [0.0, 0.0, 1.0]);

        for out in [r_out, g_out, b_out] {
            assert!(
                (out[0] - out[1]).abs() < 1e-5 && (out[1] - out[2]).abs() < 1e-5,
                "E-ink must have strictly 0 color: {:?}",
                out
            );
        }

        // White has strictly 0 brightness loss (native brightness 1.0 intact)
        let white = apply_matrix(&eink, [1.0, 1.0, 1.0]);
        assert!(
            (white[0] - 1.0).abs() < 1e-5
                && (white[1] - 1.0).abs() < 1e-5
                && (white[2] - 1.0).abs() < 1e-5
        );
    }

    #[test]
    fn oled_vivid_matrix_with_intensity_scales_monotonically() {
        let m_neg = oled_vivid_matrix_with_intensity(-50);
        let m0 = oled_vivid_matrix_with_intensity(0);
        let m100 = oled_vivid_matrix_with_intensity(100);

        let sample = [0.22, 0.65, 0.18];
        let out_neg = apply_matrix(&m_neg, sample);
        let out0 = apply_matrix(&m0, sample);
        let out100 = apply_matrix(&m100, sample);

        // Green channel saturation grows with intensity monotonically from -50 to 0 to 100
        assert!(out100[1] >= out0[1] && out0[1] >= out_neg[1]);
    }
}
