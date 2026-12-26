#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod display_color;
#[cfg(windows)]
mod dns;
#[cfg(windows)]
mod dubbing;
mod languages;
#[cfg(windows)]
mod engine_control;
#[cfg(windows)]
mod engines;
#[cfg(windows)]
mod hotkeys;
pub(crate) mod json;
#[cfg(windows)]
mod router_runtime;
#[cfg(windows)]
mod listening_panel;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod tray;
#[cfg(all(windows, not(feature = "store")))]
mod updater;
mod wallpaper;

#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
#[cfg(windows)]
use std::thread;
#[cfg(windows)]
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

static WALLPAPER_TEXTURE_ID: OnceLock<egui::TextureId> = OnceLock::new();

const GOLD: Color32 = Color32::from_rgb(232, 198, 55);
const GOLD_BRIGHT: Color32 = Color32::from_rgb(255, 211, 52);
const BACKGROUND: Color32 = Color32::from_rgb(7, 8, 10);
const CARD: Color32 = Color32::from_rgb(15, 17, 21);
const BORDER: Color32 = Color32::from_rgb(37, 40, 47);
const OLED_BORDER: Color32 = Color32::from_rgb(35, 35, 35);
const MUTED: Color32 = Color32::from_rgb(143, 148, 158);
const WARNING: Color32 = GOLD_BRIGHT;
const APP_NAME: &str = "Volume Tools";
const APP_BASE_HEIGHT_PX: f32 = 880.0;
const APP_BASE_WIDTH: f32 = APP_CARD_WIDTH + 40.0;
const APP_CARD_WIDTH: f32 = 440.0;
fn control_preview_size(inner_width: f32) -> Vec2 {
    // Keep room for both language selectors and the two sliders.
    Vec2::new(
        (inner_width - 192.0).clamp(1.0, 220.0),
        CONTROL_PREVIEW_HEIGHT,
    )
}
const CONTROL_PREVIEW_HEIGHT: f32 = 118.0;
const PRESETS: [u16; 6] = [100, 200, 400, 600, 800, 1000];
const EQ_SAVE_SLOT_COUNT: usize = 9;
const EQ_TOP_PRESETS: [(&str, [f32; volume_boss_dsp::EQ_BAND_COUNT]); 5] = [
    ("Bass", [9.0, 6.0, 2.0, 0.0, 1.0, 2.0]),
    ("Vocal", [2.0, 1.0, 0.0, 4.0, 4.0, 3.0]),
    ("Rock", [4.0, 2.0, -1.0, 2.0, 3.0, 5.0]),
    ("Pop", [3.0, 2.0, 0.0, 2.0, 3.0, 2.0]),
    ("Game", [4.0, 2.0, -2.0, 3.0, 4.0, 5.0]),
];
const EQ_BOTTOM_PRESETS: [(&str, [f32; volume_boss_dsp::EQ_BAND_COUNT]); 6] = [
    ("Movie", [5.0, 3.0, -1.0, 3.0, 4.0, 3.0]),
    ("Jazz", [3.0, 2.0, 3.0, 1.0, 3.0, 4.0]),
    ("Dance", [6.0, 5.0, 0.0, 1.0, 4.0, 5.0]),
    ("Classic", [1.0, 2.0, 0.0, 1.0, 3.0, 4.0]),
    ("Night", [-3.0, -1.0, 2.0, 4.0, 2.0, -1.0]),
    ("Metal", [5.0, 3.0, -3.0, -1.0, 4.0, 5.0]),
];
const MAX_VOLUME_PERCENT: u16 = 1000;
pub const EASTER_EGG_MAX_VOLUME_PERCENT: u16 = MAX_VOLUME_PERCENT;
const DEFAULT_VOLUME_PERCENT: u16 = 100;
const INITIAL_PREVIEW_VOLUME_PERCENT: u16 = DEFAULT_VOLUME_PERCENT;
#[cfg(windows)]
const VOLUME_PERCENT_VALUE: &str = "LinearGainVolumePercent";
#[allow(dead_code)]
const FAQ_HTML: &str = include_str!("../assets/faq.html");

#[cfg(windows)]
fn load_app_switch(name: &str, default: bool) -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Volume Tools")
        .and_then(|settings| settings.get_value::<u32, _>(name))
        .map_or(default, |value| value != 0)
}

#[cfg(windows)]
fn load_audiophile_settings(enabled: bool) -> engine_control::AudiophileControlSettings {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Volume Tools")
        .ok();
    let amount = |name: &str, default: u32| {
        key.as_ref()
            .and_then(|k| k.get_value::<u32, _>(name).ok())
            .unwrap_or(default)
            .min(100) as u8
    };
    let mut settings = engine_control::AudiophileControlSettings {
        neural_mode: 0,
        vocal_clarity_pct: amount("StudioVoice", 28),
        transient_pct: amount("StudioDetail", 22),
        bwe_pct: amount("StudioAir", 20),
        ..Default::default()
    };
    settings.set_live_output(enabled, load_clean_output());
    settings
}

#[cfg(windows)]
fn load_clean_output() -> bool {
    setting_values::read(CLEAN_OUTPUT_VALUE).unwrap_or(1) != 0
}

#[cfg(windows)]
fn load_saved_volume(default: u16) -> u16 {
    if let Some(value) = setting_values::read(VOLUME_PERCENT_VALUE) {
        return value.min(u32::from(MAX_VOLUME_PERCENT)) as u16;
    }
    // Old presets may have relied on peak protection. Only restore a boost
    // after it has been explicitly selected on the linear path.
    let legacy = ["ProtectedGainVolumePercent", "FixedGainVolumePercent", "VolumePercent"]
        .into_iter()
        .find_map(setting_values::read);
    let Some(value) = legacy else { return default };
    let migrated = value.min(100);
    setting_values::write(VOLUME_PERCENT_VALUE, migrated);
    migrated as u16
}

#[cfg(all(windows, not(test)))]
enum RegWriteOp {
    SetU32(&'static str, u32),
}

#[cfg(all(windows, not(test)))]
fn queue_reg_u32(name: &'static str, value: u32) {
    use std::collections::HashMap;
    use std::sync::OnceLock;

    static REG_TX: OnceLock<Sender<RegWriteOp>> = OnceLock::new();
    let tx = REG_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<RegWriteOp>();
        let _ = thread::Builder::new()
            .name("vt-reg-writer".to_owned())
            .spawn(move || {
                let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
                let mut cached_key = user.create_subkey(r"Software\Volume Tools").ok().map(|(k, _)| k);
                let mut last_written: HashMap<&'static str, u32> = HashMap::new();
                while let Ok(first) = rx.recv() {
                    let mut batch: Vec<(&'static str, u32)> = Vec::with_capacity(8);
                    for op in std::iter::once(first).chain(rx.try_iter()) {
                        match op {
                            RegWriteOp::SetU32(k, v) => {
                                if let Some(existing) = batch.iter_mut().find(|(ek, _)| *ek == k) {
                                    existing.1 = v;
                                } else {
                                    batch.push((k, v));
                                }
                            }
                        }
                    }
                    if cached_key.is_none() {
                        cached_key = user.create_subkey(r"Software\Volume Tools").ok().map(|(k, _)| k);
                    }
                    if let Some(ref key) = cached_key {
                        for (k, v) in batch {
                            if last_written.get(k).copied() != Some(v)
                                && key.set_value(k, &v).is_ok()
                            {
                                last_written.insert(k, v);
                            }
                        }
                    }
                }
            });
        tx
    });
    let _ = tx.send(RegWriteOp::SetU32(name, value));
}

#[cfg(windows)]
mod setting_values;
#[cfg(windows)]
mod studio_slots;

#[cfg(all(windows, test))]
fn queue_reg_u32(name: &'static str, value: u32) {
    setting_values::write(name, value);
}

#[cfg(windows)]
fn save_volume_setting(volume_percent: u16) -> std::io::Result<()> {
    queue_reg_u32(VOLUME_PERCENT_VALUE, u32::from(volume_percent));
    Ok(())
}

#[cfg(windows)]
fn open_privacy_policy(context: &egui::Context) {
    let path = std::env::temp_dir().join("VolumeTools_Privacy.html");
    if std::fs::write(&path, include_str!("../assets/privacy.html")).is_ok() {
        let url = format!("file:///{}", path.to_string_lossy().replace('\\', "/"));
        context.open_url(egui::OpenUrl::same_tab(url));
    }
}

#[cfg(windows)]
fn save_app_switch(name: &str, enabled: bool) -> std::io::Result<()> {
    let (settings, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Volume Tools")?;
    settings.set_value(name, &u32::from(enabled))
}

fn app_checkbox(ui: &mut egui::Ui, checkbox: egui::Checkbox<'_>) -> egui::Response {
    ui.scope(|ui| {
        let style = ui.style_mut();
        style.spacing.icon_width = 14.0;
        style.spacing.icon_width_inner = 8.0;
        style.spacing.icon_spacing = 6.0;
        style.spacing.interact_size.y = 16.0;
        let widgets = &mut style.visuals.widgets;
        widgets.inactive.expansion = 0.0;
        widgets.hovered.expansion = 0.0;
        widgets.active.expansion = 0.0;
        ui.add(checkbox)
    })
    .inner
}

#[cfg(windows)]
fn feature_switch(ui: &mut egui::Ui, name: &str, mut enabled: bool) -> egui::Response {
    let color = if enabled {
        GOLD_BRIGHT
    } else {
        Color32::from_rgb(185, 190, 200)
    };
    app_checkbox(
        ui,
        egui::Checkbox::new(&mut enabled, RichText::new(name).size(11.5).color(color)),
    )
}

#[cfg(windows)]
const DISPLAY_DUBBING_CARD_HEIGHT: f32 = 240.0;
#[cfg(windows)]
const WALLPAPER_SETTINGS_CARD_HEIGHT: f32 = 240.0;
#[cfg(windows)]
const AMP_SETTINGS_CARD_HEIGHT: f32 = 200.0;

#[cfg(windows)]
const AMP_TOOLTIP: &str = "Apply a tone curve and restore stereo audio. Clean output works independently of Amp.";

#[cfg(windows)]
fn allow_clean_switch(clean: bool, requested: u16, routed_gain: u16) -> bool {
    // A delayed gain update must not expose the old high level on a switch to RAW.
    !clean || (requested <= 100 && routed_gain <= 100)
}

#[cfg(windows)]
fn format_resolution(rate: u32, bits: u16, float: bool) -> String {
    if rate == 0 || bits == 0 {
        return "Unavailable".into();
    }
    let encoding = if float { "float" } else { "PCM" };
    format!("{bits}-bit {encoding} · {} kHz", rate as f64 / 1000.0)
}

#[cfg(windows)]
fn renderer_text(input: u16, output: u16, mask: u32, spatial: bool) -> &'static str {
    use volume_tools_router::{CHANNEL_MASK_7_1, CHANNEL_MASK_7_1_4};
    if !spatial {
        return if input > output { "Downmix" } else { "PCM" };
    }
    match (input, output, mask) {
        (_, 1, _) => "3D → mono",
        (_, 2, _) => "3D HRTF",
        (2, 6, _) | (2, 8, CHANNEL_MASK_7_1) => "Stereo · Front pair",
        (_, 6, _) => "3D · 5.1",
        (_, 8, CHANNEL_MASK_7_1) => "3D · 7.1",
        (_, 8, m) if m.count_ones() == 8 && m & !0xfff != 0 => "3D · 5.1.2",
        (_, 12, CHANNEL_MASK_7_1_4) => "3D · 7.1.4",
        _ => "3D",
    }
}

#[cfg(windows)]
fn amp_meter_text(volume: u16, peak: f32, true_peak: f32) -> String {
    let highest = peak.max(true_peak);
    if let Some(recommended) = suggested_volume(volume, highest) {
        let unit = if true_peak > peak { "dBTP" } else { "dBFS" };
        format!("OVER {:+.1} {unit} · try {recommended}%", 20.0 * highest.log10())
    } else if peak <= 0.000_001 {
        "Silence".to_owned()
    } else {
        format!("Peak {:+.1} dBFS", 20.0 * peak.log10())
    }
}

#[cfg(windows)]
fn render_amp_settings_body(
    ui: &mut egui::Ui,
    telemetry: engine_control::DirectDriveTelemetry,
    volume_percent: u16,
    amp_enabled: &mut bool,
    clean: &mut bool,
) {
    let outputs = volume_tools_router::output_snapshot();
    let connected = volume_tools_router::route_running() && !outputs.active.is_empty() && telemetry.sample_rate_hz > 0;
    let device = outputs.devices.iter().find(|(id,_)| id == &outputs.active)
        .map(|(_, name)| name.as_str()).unwrap_or("Waiting for output");
    let format = if connected {
        format!("{:.1} kHz · 32-bit float · {} in → {} out{}",
            telemetry.sample_rate_hz as f64 / 1000.,
            telemetry.capture_channels, telemetry.render_channels,
            if outputs.fallback { " · fallback" } else { "" })
    } else if !volume_tools_router::route_running() {
        volume_tools_router::route_diagnostic()
    } else { "Waiting for audio".to_owned() };
    let renderer = if !connected {
        "Idle".to_owned()
    } else {
        let processing = renderer_text(
            telemetry.capture_channels, telemetry.render_channels,
            outputs.active_mask, telemetry.sound_3d_active,
        );
        let api = if outputs.raw { "WASAPI RAW" } else { "WASAPI shared" };
        format!("{processing} · {api}")
    };
    let level_text = match &outputs.level {
        Some(l) if l.muted => "Muted".to_owned(),
        Some(l) => format!("{} {:+.1} dB · max {:+.1} dB",
            if l.hardware { "Hardware" } else { "Windows" }, l.current, l.max),
        None => "Unavailable".to_owned(),
    };
    let overloaded = connected && telemetry.peak.max(telemetry.meter.true_peak) > 1.0;
    let peak_text = if connected && telemetry.meter.samples > 0 {
        amp_meter_text(volume_percent, telemetry.peak, telemetry.meter.true_peak)
    } else {
        "Waiting for audio".to_owned()
    };
    let current = if connected {
        telemetry.boost_hundredths
    } else {
        display_boost_percent(volume_percent)
    };
    let shown_gain = volume_tools_router::requested_gain(current, false);
    let gain_text = if shown_gain <= 0.0 {
        "Muted".to_owned()
    } else {
        let status = if connected { "" } else { "Pending " };
        format!("{status}{shown_gain:.2}×  ·  {:+.1} dB digital", 20.0 * shown_gain.log10())
    };
    let mode = if !*amp_enabled { "Direct" }
        else if connected && telemetry.capture_channels > 2 && telemetry.render_channels > 2 { "Tone only" }
        else { "Restoration" };
    let signal_text = if !connected || telemetry.meter.samples == 0 || telemetry.meter.protected != *clean {
        let target = if *clean { "Clean" } else { "RAW" };
        format!("Pending · {mode} · {target}")
    } else if telemetry.meter.protected {
        format!("{mode} · Clean · {:.1} dB reduction", telemetry.meter.reduction_db)
    } else {
        format!("{mode} · RAW · Linear gain")
    };
    let allow_switch = allow_clean_switch(*clean, volume_percent, if connected { current } else { 0 });

    ui.spacing_mut().item_spacing.y = 0.5;
    ui.spacing_mut().interact_size.y = 14.0;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Amp").size(12.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let sw = feature_switch(ui, "Enable", *amp_enabled).on_hover_text(AMP_TOOLTIP);
            if sw.clicked() || sw.changed() {
                *amp_enabled = !*amp_enabled;
            }
            ui.add_enabled_ui(allow_switch, |ui| {
                let sw = feature_switch(ui, "Clean output", *clean)
                    .on_hover_text("Limit peaks on all channels. Turning this off selects RAW gain, which can clip.")
                    .on_disabled_hover_text("Lower volume to 100% or less before switching to RAW.");
                if allow_switch && sw.clicked() {
                    *clean = !*clean;
                }
            });
            if !allow_switch {
                ui.label(RichText::new("For RAW, lower to 100%").size(10.0).color(MUTED));
            }
        });
    });
    ui.add(egui::Separator::default().spacing(1.5));
    let remaining_h = ui.available_height().max(0.0);
    let rows = 8.0;
    let grid_spacing_y = 3.0;
    let est_grid_h = rows * 14.0 + (rows - 1.0) * grid_spacing_y;
    let grid_top_pad = ((remaining_h - est_grid_h) * 0.5).max(2.0);
    ui.add_space(grid_top_pad);
    egui::Grid::new("direct_drive_status")
        .num_columns(2)
        .spacing(Vec2::new(12.0, grid_spacing_y))
        .show(ui, |ui| {
            ui.label(RichText::new("Output").size(10.5).color(MUTED));
            ui.add_enabled_ui(!outputs.devices.is_empty(), |ui| {
                egui::ComboBox::from_id_salt("physical_output")
                    .selected_text(RichText::new(device).size(11.0).color(GOLD_BRIGHT))
                    .width(240.0).truncate().height(220.0)
                    .show_ui(ui, |ui| {
                        for (id, name) in &outputs.devices {
                            if ui.selectable_label(id == &outputs.active, name).clicked() {
                                volume_tools_router::select_output(id);
                                ui.close();
                            }
                        }
                    }).response.on_hover_text(device);
            });
            ui.end_row();

            ui.label(RichText::new("Level").size(10.5).color(MUTED));
            let level = ui.label(RichText::new(level_text).size(10.5).color(Color32::WHITE));
            if let Some(l) = &outputs.level {
                level.on_hover_text(format!("Driver range {:+.2} to {:+.2} dB", l.min, l.max));
            }
            ui.end_row();

            ui.label(RichText::new("Target").size(10.5).color(MUTED));
            ui.label(
                RichText::new(gain_text)
                    .size(11.0)
                    .strong()
                    .color(GOLD_BRIGHT),
            ).on_hover_text("Requested digital gain. At 1000% the target is 316.23× (+50 dB). Clean output can reduce it to control peaks.");
            ui.end_row();

            ui.label(RichText::new("Signal").size(10.5).color(MUTED));
            ui.label(RichText::new(signal_text).size(10.5).color(Color32::WHITE));
            ui.end_row();

            let mix = if connected {
                format_resolution(outputs.mix_rate, outputs.mix_bits, outputs.mix_float)
            } else { "Unavailable".into() };
            let (source, resolution) = match outputs.device_format.filter(|_| connected) {
                Some(f) => ("Device", format_resolution(f.rate, f.bits, f.float)),
                None => ("Windows mix", mix.clone()),
            };
            ui.label(RichText::new(source).size(10.5).color(MUTED));
            ui.label(RichText::new(resolution).size(10.5).color(Color32::WHITE))
                .on_hover_text(format!("Windows mix · {mix}\nWindows reports the endpoint format. The recording, Bluetooth codec and DAC may use different formats."));
            ui.end_row();

            ui.label(RichText::new("Route").size(10.5).color(MUTED));
            ui.label(RichText::new(format).size(10.5).color(Color32::WHITE))
                .on_hover_text(if connected {
                    format!("Processing · {} Hz · 32-bit float PCM · output mask {:#x}{}",
                        telemetry.sample_rate_hz, outputs.active_mask,
                        if outputs.fallback { "\nUsing stereo because the requested layout was unavailable." } else { "" })
                } else { "Waiting for route".into() });
            ui.end_row();

            ui.label(RichText::new("Renderer").size(10.5).color(MUTED));
            ui.label(RichText::new(renderer).size(10.5).color(Color32::WHITE));
            ui.end_row();

            ui.label(RichText::new("Meter").size(10.5).color(MUTED));
            let meter_label = ui.label(
                RichText::new(peak_text)
                    .size(10.5)
                    .color(if overloaded { WARNING } else { Color32::WHITE }),
            );
            let r = telemetry.meter;
        if r.samples > 0 && connected {
                meter_label.on_hover_ui(|ui| {
                    let db = |x: f32| if x > 0.0 { format!("{:+.1}", 20.0 * x.log10()) } else { "−∞".into() };
                    ui.label("Route output · Overloads held for 5 s");
                    ui.label(format!("First stage over full scale   {}", r.first_over()));
                    ui.label(format!("Input {}   Mix / EQ {}   Amp {} dBFS", db(r.input), db(r.mix), db(r.tone)));
                    ui.label(format!("Output {} dBFS   True peak ≈ {} dBTP", db(r.output), db(r.true_peak)));
                    let rms = (r.energy / r.samples as f64).sqrt() as f32;
                    ui.label(format!("RMS {} dBFS", db(rms)));
                    ui.label(format!("Over range   {} / {} ({:.2}%)", r.over, r.samples, 100.0 * r.over as f64 / r.samples as f64));
                    ui.label(format!("Queue {:.1} ms   Capture gaps on route {}", r.queue_ms, r.gaps));
                });
            }
            ui.end_row();
        });

}

#[cfg(windows)]
fn render_speech_models(
    ui: &mut egui::Ui,
    choices: &mut dubbing::models::Choices,
    smart: &mut dubbing::models::SmartMatch,
    source_tag: &str,
    target: &str,
    provider: impl FnOnce(&mut egui::Ui),
) {
    use dubbing::models::{self, Asr, Mt, Voice};
    fn pick<T: Copy + PartialEq, const N: usize>(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut T,
        catalog: &[(T, &str, &str)],
        picks: [T; N],
        issue: impl Fn(T) -> Option<String>,
    ) {
        // An earlier saved choice remains active until the user replaces it.
        // Keep its label separate from the selectable options.
        let title = catalog.iter().find(|row| row.0 == *value).unwrap();
        let mut tooltip = format!("{}\n{}", title.1, title.2);
        if !picks.contains(value) {
            tooltip.push_str("\nSaved selection outside the current language list.");
        }
        if label == "Speech" {
            let active = models::active();
            if !active.is_empty() {
                tooltip.push_str(&format!("\nRunning   {active}"));
            }
        }
        ui.label(RichText::new(label).size(11.5).color(MUTED));
        egui::ComboBox::from_id_salt(("local-model", label))
            .selected_text(RichText::new(title.1).size(11.5))
            .width(ui.available_width())
            .height(300.)
            .truncate()
            .show_ui(ui, |ui| {
                ui.set_width(248.);
                let mut rows = picks.map(|key| (key, issue(key)));
                rows.sort_by_key(|(_, reason)| reason.is_some());
                let compatible = rows.iter().take_while(|(_, reason)| reason.is_none()).count();
                if compatible < N {
                    ui.label(RichText::new(format!("{compatible} of {N} compatible with selected languages"))
                        .size(10.5).color(MUTED));
                }
                for (key, reason) in rows {
                    let &(_, name, details) = catalog.iter().find(|row| row.0 == key).unwrap();
                    let mut text = egui::text::LayoutJob::default();
                    text.append(
                        name,
                        0.,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(11.5),
                            color: if key == *value {
                                GOLD_BRIGHT
                            } else {
                                egui::Color32::WHITE
                            },
                            ..Default::default()
                        },
                    );
                    text.append(
                        &format!("\n{details}"),
                        0.,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(10.5),
                            color: egui::Color32::from_gray(183),
                            ..Default::default()
                        },
                    );
                    let row = ui.add_enabled(reason.is_none(), egui::Button::selectable(key == *value, text));
                    if let Some(reason) = reason {
                        row.on_disabled_hover_text(reason);
                    } else if row.clicked() {
                        *value = key;
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(tooltip);
    }
    ui.spacing_mut().item_spacing = Vec2::new(12., 2.);
    let source = TARGET_LANGUAGES.iter().find(|row| row.0 == source_tag).map(|row| row.0);
    if source.is_none() && choices.asr.needs_source() {
        choices.asr = Asr::Small;
        smart.apply(choices, source, target);
    }
    let before = *choices;
    ui.columns(2, |cols| {
        cols[0].label(RichText::new("Provider").size(11.5).color(MUTED));
        provider(&mut cols[0]);
        pick(&mut cols[1], "Speech", &mut choices.asr, Asr::MENU, Asr::picks_for(source),
            |asr| models::Choices { asr, ..before }.validate_speech(source).err());
    });
    if choices.asr != before.asr {
        smart.apply(choices, source, target);
    }
    let matched = *choices;
    ui.add_space(3.);
    ui.columns(2, |cols| {
        pick(&mut cols[0], "Translate", &mut choices.mt, Mt::MENU, Mt::PICKS,
            |mt| mt.validate_languages(source, target).err());
        pick(&mut cols[1], "Voice", &mut choices.voice, Voice::MENU, Voice::picks_for(target),
            |voice| models::Choices { voice, ..matched }.validate_voice(target).err());
    });
    smart.keep_mt |= matched.mt != choices.mt;
    smart.keep_voice |= matched.voice != choices.voice;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        let toggled = ui.checkbox(&mut smart.enabled, RichText::new("Smart Match").size(11.5))
            .on_hover_text("Match translation and voice when speech or languages change. Turn off and on to reset manual choices.")
            .changed();
        if toggled && smart.enabled {
            *smart = Default::default();
            smart.apply(choices, source, target);
        }
        if smart.enabled && (smart.keep_mt || smart.keep_voice) {
            let fixed = match (smart.keep_mt, smart.keep_voice) {
                (true,true) => "Both fixed",
                (true,false) => "Translate fixed",
                _ => "Voice fixed",
            };
            ui.label(RichText::new(fixed).color(MUTED).size(11.));
        }
        if let Some(url) = choices.mt.access_page() {
            ui.hyperlink_to("Model access", url).on_hover_text("Accept the model terms, then set HF_TOKEN before starting Volume Tools.");
        }
    });
}

#[cfg(windows)]
fn paste_menu(field: &egui::Response, value: &mut String) {
    field.context_menu(|ui| {
        if ui.button("Paste").clicked() {
            if let Some(text) = wallpaper::get_clipboard_text() {
                *value = text;
                field.request_focus();
            }
            ui.close();
        }
    });
}

#[cfg(windows)]
fn render_dubbing_settings_body(
    ui: &mut egui::Ui,
    settings: &mut dubbing::TranslationSettings,
    model_list: &mut TranslationModelList,
    status: &mut Option<String>,
    source: &mut String,
    target: &mut String,
) {
    use dubbing::TranslationProvider as Provider;

    fn provider_label(provider: Provider) -> String {
        let label = provider.label();
        if provider.requires_api_key() {
            format!("{label} *")
        } else {
            label.to_owned()
        }
    }

    fn field(ui: &mut egui::Ui, value: &mut String, hint: &str, secret: bool) -> bool {
        let edit = ui.add_sized(
            [260.0_f32.min(ui.available_width()), 20.0],
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .password(secret),
        );
        paste_menu(&edit, value);
        edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
    }

    let previous = settings.provider;
    let provider_picker = |ui:&mut egui::Ui, selected: &mut Provider| {
        egui::ComboBox::from_id_salt("dubbing_translation_service")
            .selected_text(RichText::new(provider_label(*selected)).size(11.5).color(GOLD_BRIGHT))
            .width(ui.available_width().min(260.)).height(300.).truncate().show_ui(ui, |ui| {
                for provider in Provider::SERVICES {
                    ui.selectable_value(selected, provider, provider_label(provider));
                }
            });
    };
    if previous == Provider::Local {
        let before = settings.local;
        let old_smart = settings.smart;
        let previous_source = source.clone();
        render_speech_models(ui, &mut settings.local, &mut settings.smart, source, target, |ui| {
            provider_picker(ui, &mut settings.provider);
        });
        if previous != settings.provider || before != settings.local || old_smart != settings.smart || previous_source != *source {
            *status = None;
        }
        if previous != settings.provider {
            ui.ctx().request_repaint();
            return;
        }
        ui.add_space(5.);
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 24.),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let spoken = (source != SOURCE_LANGUAGE_AUTO).then_some(source.as_str());
                let issue = settings.local.validate(spoken, target).err();
                let save = egui::Button::new(
                    RichText::new("Save")
                        .size(11.5)
                        .strong()
                        .color(Color32::from_rgb(24, 20, 8)),
                )
                .fill(GOLD)
                .corner_radius(5.)
                .min_size(Vec2::new(86., 24.));
                if ui.add_enabled(issue.is_none(), save).clicked() {
                    *status = Some(match dubbing::save_translation_settings(settings) {
                        Ok(()) => "Saved".to_owned(),
                        Err(error) => error,
                    });
                }
                let progress = dubbing::models::status();
                let busy = dubbing::models::busy();
                if busy {
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
                let message = match issue.as_deref().or(status.as_deref()) {
                    Some(error) if !error.is_empty() && error != "Saved" => error,
                    _ if busy
                        || progress.starts_with("Model check failed")
                        || progress.contains("paused") =>
                    {
                        &progress
                    }
                    _ => status.as_deref().unwrap_or_default(),
                };
                if !message.is_empty() {
                    let color = if message == "Saved" {
                        MUTED
                    } else {
                        GOLD_BRIGHT
                    };
                    ui.add(
                        egui::Label::new(RichText::new(message).size(11.).color(color)).truncate(),
                    )
                    .on_hover_text(message);
                }
            },
        );
        return;
    }
    ui.spacing_mut().item_spacing = Vec2::new(12., 2.);
    let caption = |ui: &mut egui::Ui, text: &str| {
        ui.label(RichText::new(text).size(11.5).color(MUTED));
    };
    let mut save_on_enter = false;
    let mut can_save = true;
    ui.columns(2, |cols| {
        caption(&mut cols[0], "Provider");
        provider_picker(&mut cols[0], &mut settings.provider);
        let ui = &mut cols[1];
        if previous != settings.provider { return; }
        if previous == Provider::Custom {
            let old = settings.custom_endpoint.clone();
            caption(ui, "Chat API URL");
            save_on_enter = field(ui, &mut settings.custom_endpoint, "Chat API URL", false);
            if old.trim() != settings.custom_endpoint.trim() {
                if dubbing::custom_endpoint_origin(&old) != dubbing::custom_endpoint_origin(&settings.custom_endpoint) {
                    settings.custom_api_key.clear();
                }
                settings.custom_model.clear();
            }
            return;
        }
        let (key, label) = match settings.provider {
            Provider::AiStudio => (&mut settings.gemini_api_key, "API key"),
            Provider::DeepL => (&mut settings.deepl_api_key, "API key"),
            Provider::Microsoft => (&mut settings.microsoft_api_key, "API key"),
            provider => {
                let Some(chat) = settings.chat_settings_mut(provider) else { return };
                (&mut chat.api_key, if provider == Provider::HuggingFace { "HF token" } else { "API key" })
            }
        };
        caption(ui, label);
        save_on_enter = field(ui, key, label, true);
    });
    if previous != settings.provider {
        *status = None;
        ui.ctx().request_repaint();
        return;
    }
    ui.add_space(3.);
    ui.columns(2, |cols| {
        let [left, right] = cols else { unreachable!() };
        let mut model = |ui: &mut egui::Ui, request, value: &mut String, hint| {
            caption(ui, "Model");
            can_save = model_list.show(ui, request, hint, value);
        };
        let hint = "Enter API key to list models";
        match settings.provider {
            Provider::AiStudio => {
                let key = settings.gemini_api_key.trim();
                let request = (!key.is_empty()).then(|| dubbing::ModelListRequest::Google {
                    key: key.to_owned(),
                });
                model(left, request, &mut settings.gemini_model, hint);
                caption(right, "Google AI Studio");
                if right.add_sized([right.available_width(), 22.], egui::Button::new(
                    RichText::new("API website").size(11.5))).clicked() {
                    right.ctx().open_url(egui::OpenUrl::new_tab("https://aistudio.google.com/apikey"));
                }
            }
            Provider::Microsoft => {
                caption(left, "Azure region");
                save_on_enter |= field(left, &mut settings.microsoft_region, "Region (if required)", false);
            }
            Provider::Custom => {
                caption(left, "API key (optional)");
                save_on_enter |= field(left, &mut settings.custom_api_key, "API key", true);
                let endpoint = settings.custom_endpoint.trim();
                let request = (!endpoint.is_empty()).then(|| dubbing::ModelListRequest::Custom {
                    endpoint: endpoint.to_owned(),
                    key: settings.custom_api_key.trim().to_owned(),
                });
                model(right, request, &mut settings.custom_model, "Enter endpoint to list models");
            }
            provider => {
                if let Some(chat) = settings.chat_settings_mut(provider) {
                    let key = chat.api_key.trim();
                    let request = (!key.is_empty()).then(|| dubbing::ModelListRequest::Chat {
                        provider,
                        key: key.to_owned(),
                    });
                    model(left, request, &mut chat.model, hint);
                    if provider == Provider::HuggingFace {
                        caption(right, "Inference Providers permission");
                        right.hyperlink_to("Create token", "https://huggingface.co/settings/tokens");
                    }
                }
            }
        }
    });
    ui.add_space(5.);
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 24.),
        egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let save = egui::Button::new(RichText::new("Save").size(11.5).strong()
            .color(Color32::from_rgb(24, 20, 8))).fill(GOLD).corner_radius(5.)
            .min_size(Vec2::new(86., 24.));
        let save_clicked = ui.add_enabled(can_save, save).clicked();
        if save_clicked || (can_save && save_on_enter) {
            *status = Some(match dubbing::save_translation_settings(settings) {
                Ok(()) if settings.provider == Provider::Local => String::new(),
                Ok(()) => "Saved".to_string(),
                Err(error) => error,
            });
        }
        if let Some(msg) = status.as_deref().filter(|msg| !msg.is_empty()) {
            let color = if msg == "Saved" { MUTED } else { WARNING };
            ui.add(egui::Label::new(RichText::new(msg).size(11.0).color(color)).truncate())
                .on_hover_text(msg);
        }
    });
}

fn dubbing_voice_selector(
    ui: &mut egui::Ui,
    width: f32,
    oled: bool,
    mode: &mut dubbing::VoiceMode,
) -> bool {
    use dubbing::VoiceMode;

    let previous = *mode;
    let label = match previous {
        VoiceMode::Auto => "Voice: Auto",
        VoiceMode::Female => "Voice: Female",
        VoiceMode::Male => "Voice: Male",
    };
    ui.scope(|ui| {
        compact_control_visuals(ui, oled);
        ui.spacing_mut().interact_size.y = 22.0;
        ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(38, 36, 26);
        ui.visuals_mut().selection.stroke = Stroke::new(1.0_f32, GOLD);
        egui::ComboBox::from_id_salt("live_dubbing_voice_mode")
            .selected_text(RichText::new(label).size(9.5).color(GOLD_BRIGHT))
            .width(width - 2.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(mode, VoiceMode::Auto, "Auto");
                ui.selectable_value(mode, VoiceMode::Female, "Female");
                ui.selectable_value(mode, VoiceMode::Male, "Male");
            })
            .response
            .on_hover_text("Voice: Auto, Female, or Male");
    });
    *mode != previous
}

#[allow(dead_code)]
fn open_faq_in_browser(ctx: &egui::Context) {
    let target = std::env::temp_dir().join("VolumeTools_FAQ.html");
    if std::fs::write(&target, FAQ_HTML).is_ok() {
        let path_str = target.to_string_lossy().replace('\\', "/");
        ctx.open_url(egui::OpenUrl::same_tab(format!("file:///{path_str}")));
    }
}

#[cfg(windows)]
fn pick_media_files(
    owner: windows::Win32::Foundation::HWND,
) -> Option<Vec<std::path::PathBuf>> {
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use windows::Win32::UI::Controls::Dialogs::*;
    use windows::core::{PWSTR, w};

    let mut files = vec![0_u16; 65_536];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFile: PWSTR(files.as_mut_ptr()),
        nMaxFile: files.len() as u32,
        lpstrTitle: w!("Select wallpaper files"),
        lpstrFilter: w!("Images, videos and URL shortcuts\0*.jpg;*.jpeg;*.jfif;*.png;*.webp;*.bmp;*.avif;*.gif;*.mp4;*.webm;*.m4v;*.url\0"),
        nFilterIndex: 1,
        Flags: OFN_EXPLORER
            | OFN_ALLOWMULTISELECT
            | OFN_FILEMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_NODEREFERENCELINKS,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let mut items = files
        .split(|&unit| unit == 0)
        .take_while(|item| !item.is_empty())
        .map(std::ffi::OsString::from_wide);
    let first = PathBuf::from(items.next()?);
    let mut paths: Vec<_> = items.map(|name| first.join(name)).collect();
    if paths.is_empty() {
        paths.push(first);
    }
    Some(paths)
}

#[cfg(windows)]
mod window_fit;

#[cfg(windows)]
fn prompt_save_file(
    default_name: &str,
    filter: &str,
    default_ext: &str,
) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Controls::Dialogs::*;
    use windows::core::PCWSTR;

    let mut file_buf = [0u16; 1024];
    let def_name_w: Vec<u16> = std::ffi::OsStr::new(default_name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let copy_len = def_name_w.len().min(file_buf.len() - 1);
    file_buf[..copy_len].copy_from_slice(&def_name_w[..copy_len]);

    let filter_w: Vec<u16> = filter
        .encode_utf16()
        .map(|b| if b == b'|' as u16 { 0 } else { b })
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();

    let def_ext_w: Vec<u16> = std::ffi::OsStr::new(default_ext)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: Default::default(),
        hInstance: Default::default(),
        lpstrFilter: PCWSTR(filter_w.as_ptr()),
        lpstrCustomFilter: windows::core::PWSTR::null(),
        nMaxCustFilter: 0,
        nFilterIndex: 1,
        lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrFileTitle: windows::core::PWSTR::null(),
        nMaxFileTitle: 0,
        lpstrInitialDir: PCWSTR::null(),
        lpstrTitle: windows::core::w!("Save Live Dubbing Transcript As..."),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
        nFileOffset: 0,
        nFileExtension: 0,
        lpstrDefExt: PCWSTR(def_ext_w.as_ptr()),
        lCustData: Default::default(),
        lpfnHook: None,
        lpTemplateName: PCWSTR::null(),
        pvReserved: std::ptr::null_mut(),
        dwReserved: 0,
        FlagsEx: OPEN_FILENAME_FLAGS_EX(0),
    };

    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok.as_bool() {
        let len = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        let path_str = String::from_utf16_lossy(&file_buf[..len]);
        Some(std::path::PathBuf::from(path_str))
    } else {
        None
    }
}

#[cfg(windows)]
fn save_transcript_action(fmt: &str) {
    let history = dubbing::get_dubbing_history();
    let (filter, default_ext, default_name) = match fmt {
        "pdf" => (
            "PDF Document (*.pdf)|*.pdf|All Files (*.*)|*.*",
            "pdf",
            "VolumeTools_Transcript.pdf",
        ),
        "rtf" => (
            "Office Word Document (*.rtf)|*.rtf|All Files (*.*)|*.*",
            "rtf",
            "VolumeTools_Transcript.rtf",
        ),
        "html" => (
            "Web HTML Document (*.html)|*.html|All Files (*.*)|*.*",
            "html",
            "VolumeTools_Transcript.html",
        ),
        _ => (
            "Text Document (*.txt)|*.txt|All Files (*.*)|*.*",
            "txt",
            "VolumeTools_Transcript.txt",
        ),
    };

    if let Some(target_path) = prompt_save_file(default_name, filter, default_ext) {
        let ext = target_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or(default_ext)
            .to_ascii_lowercase();

        match ext.as_str() {
            "pdf" => {
                let bytes = dubbing::format_as_pdf(&history);
                let _ = std::fs::write(&target_path, bytes);
            }
            "rtf" | "doc" => {
                let content = dubbing::format_as_rtf(&history);
                let _ = std::fs::write(&target_path, content);
            }
            "html" | "htm" => {
                let content = dubbing::format_as_html(&history);
                let _ = std::fs::write(&target_path, content);
            }
            _ => {
                let content = dubbing::format_as_txt(&history);
                let _ = std::fs::write(&target_path, content);
            }
        }
    }
}

#[cfg(not(windows))]
fn save_transcript_action(_fmt: &str) {}

#[cfg(windows)]
pub(crate) fn trace_ui_event(event: &str) {
    use std::io::Write;
    if std::env::var_os("VOLUME_TOOLS_TRACE_UI").is_none() {
        return;
    }
    let path = std::env::temp_dir().join("volume-tools-ui-trace.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{} {event}", std::process::id());
    }
}

fn main() -> eframe::Result {
    #[cfg(windows)]
    if std::env::args_os().any(|arg| arg == "--prepare-dubbing-models") {
        match dubbing::models::sync_all() {
            Ok((whisper, silero)) => {
                log_resource_sync(&format!(
                    "models(setup): ready ({}, {}) {}",
                    whisper.display(),
                    silero.display(),
                    dubbing::models::status()
                ));
                return Ok(());
            }
            Err(error) => {
                log_resource_sync(&format!("models(setup): failed: {error}"));
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(windows)]
    if std::env::args_os().any(|arg| arg == "--exit") {
        let _ = tray::notify_existing_tray_exit();
        return Ok(());
    }

    #[cfg(windows)]
    let Some(_single_instance) = SingleInstance::acquire() else {
        return Ok(());
    };

    #[cfg(windows)]
    {
        // Never play through a stale effect chain while the UI is loading.
        engine_control::EngineControl::reset_session();
        if audio_router_required(
            load_app_switch("EngineEnabled", true),
            load_dubbing_setting(),
        ) {
            engines::AUDIO_ENGINE.start();
        }
    }

    let icon_source =
        image::load_from_memory(include_bytes!("../assets/icons/windows/StoreLogo.png"))
            .expect("the Volume Tools window icon should be a valid PNG")
            .into_rgba8();
    let icon_image = image::imageops::resize(
        &icon_source,
        256,
        256,
        image::imageops::FilterType::Lanczos3,
    );
    let (width, height) = icon_image.dimensions();
    let window_icon = egui::IconData {
        rgba: icon_image.into_raw(),
        width,
        height,
    };

    let options = eframe::NativeOptions {
        renderer: if std::env::args_os().any(|arg| arg == "--opengl") {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([APP_BASE_WIDTH, APP_BASE_HEIGHT_PX])
            .with_resizable(false)
            .with_decorations(false)
            .with_icon(Arc::new(window_icon)),
        // Smooth diagonal icon strokes on the default renderer.
        multisampling: if std::env::args_os().any(|arg| arg == "--opengl") { 0 } else { 4 },
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|creation_context| Ok(Box::new(VolumeToolsApp::new(creation_context)))),
    )
}

#[cfg(windows)]
struct SingleInstance(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl SingleInstance {
    fn acquire() -> Option<Self> {
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::w;

        let handle =
            unsafe { CreateMutexW(None, false, w!("Local\\VolumeTools.SingleInstance.v1")) };
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let handle = handle.ok()?;
        if already_exists {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
                    windows::Win32::UI::WindowsAndMessaging::ASFW_ANY,
                );
            }
            let mut activated = tray::notify_existing_tray_open();
            if !activated {
                for _ in 0..6 {
                    if tray::notify_existing_tray_open() {
                        activated = true;
                        break;
                    }
                    if let Some(window) = find_main_window(false) {
                        tray::restore_and_focus_hwnd(window);
                        activated = true;
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
            }
            if !activated && let Some(window) = find_main_window(false) {
                tray::restore_and_focus_hwnd(window);
                activated = true;
            }
            if activated {
                unsafe {
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                }
                return None;
            }
            // Neither tray window nor main window exists! Stale handle from orphan child.
            Some(Self(handle))
        } else {
            Some(Self(handle))
        }
    }
}

#[cfg(any(windows, test))]
fn is_app_main_window_identity(title: &str, class_name: &str) -> bool {
    let title_matches = title.trim() == APP_NAME;
    let excluded_class = class_name.eq_ignore_ascii_case("CabinetWClass")
        || class_name.eq_ignore_ascii_case("ExploreWClass")
        || class_name.eq_ignore_ascii_case("tray_icon_app")
        || class_name.eq_ignore_ascii_case("VolumeToolsTrayClass");
    title_matches && !excluded_class
}

#[cfg(any(windows, test))]
fn is_matching_executable_name(candidate: &str, current: Option<&str>) -> bool {
    let candidate_lower = candidate.to_ascii_lowercase();
    if current.is_some_and(|name| candidate_lower == name.to_ascii_lowercase()) {
        return true;
    }
    matches!(
        candidate_lower.as_str(),
        "volume-tools.exe" | "volumetools.exe"
    )
}

#[cfg(windows)]
fn process_matches_current_exe(pid: u32) -> Option<bool> {
    use std::path::Path;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let query_result = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    unsafe {
        let _ = CloseHandle(process);
    }
    query_result.ok()?;

    let candidate_path = String::from_utf16_lossy(&buffer[..len as usize]);
    let candidate_name = Path::new(&candidate_path)
        .file_name()
        .and_then(|name| name.to_str())?;
    let current_exe = std::env::current_exe().ok();
    let current_name = current_exe
        .as_deref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str());

    Some(is_matching_executable_name(candidate_name, current_name))
}

#[cfg(windows)]
fn find_main_window(own_process_only: bool) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
    };
    use windows::core::BOOL;

    struct SearchState {
        own_process_only: bool,
        current_pid: u32,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = unsafe { &mut *(lparam.0 as *mut SearchState) };
        let mut window_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) };
        if state.own_process_only && window_pid != state.current_pid {
            return BOOL(1);
        }

        let mut title_buf = [0u16; 256];
        let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
        if title_len <= 0 {
            return BOOL(1);
        }

        let mut class_buf = [0u16; 256];
        let class_len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
        let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
        let class_name = if class_len > 0 {
            String::from_utf16_lossy(&class_buf[..class_len as usize])
        } else {
            String::new()
        };

        if !is_app_main_window_identity(&title, &class_name) {
            return BOOL(1);
        }

        if !state.own_process_only && process_matches_current_exe(window_pid) != Some(true) {
            return BOOL(1);
        }

        state.found = Some(hwnd);
        BOOL(0)
    }

    let mut state = SearchState {
        own_process_only,
        current_pid: unsafe { GetCurrentProcessId() },
        found: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_window),
            LPARAM(&mut state as *mut SearchState as isize),
        );
    }
    state.found
}

#[cfg(windows)]
impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn ui_bold_font_family() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

#[cfg(target_os = "windows")]
fn load_first_available_font(
    fonts: &mut egui::FontDefinitions,
    fonts_dir: &std::path::Path,
    name: &str,
    candidates: &[&str],
) -> bool {
    for file in candidates {
        if let Ok(data) = std::fs::read(fonts_dir.join(file)) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(data)));
            return true;
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn push_font_to_families(
    fonts: &mut egui::FontDefinitions,
    bold_chain: &mut Vec<String>,
    name: String,
) {
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push(name.clone());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push(name.clone());
    bold_chain.push(name);
}

#[cfg(target_os = "windows")]
static EXTENDED_FONTS_LOADED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "windows")]
fn install_ui_font_inner(context: &egui::Context, include_extended_scripts: bool) {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(windows_directory) = std::env::var_os("WINDIR") {
        let fonts_dir = std::path::PathBuf::from(windows_directory).join("Fonts");
        if load_first_available_font(
            &mut fonts,
            &fonts_dir,
            "VolumeTools-SegoeUI",
            &["SegUIVar.ttf", "segoeui.ttf"],
        ) {
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "VolumeTools-SegoeUI".to_owned());
        }
        let mut bold_chain = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        // Prefer dedicated bold segoeuib.ttf instead of duplicating multi-MB SegUIVar.ttf in RAM.
        if load_first_available_font(
            &mut fonts,
            &fonts_dir,
            "VolumeTools-SegoeUI-Bold",
            &["segoeuib.ttf", "segoeui.ttf", "SegUIVar.ttf"],
        ) {
            bold_chain.insert(0, "VolumeTools-SegoeUI-Bold".to_owned());
        }

        let core_fallbacks: &[(&str, &[&str])] = &[
            ("VolumeTools-SegoeUISymbol", &["seguisym.ttf"]),
            ("VolumeTools-Emoji", &["seguiemj.ttf"]),
        ];
        for &(font_id, candidates) in core_fallbacks {
            if load_first_available_font(&mut fonts, &fonts_dir, font_id, candidates) {
                push_font_to_families(&mut fonts, &mut bold_chain, font_id.to_owned());
            }
        }

        if include_extended_scripts {
            // Extended international script chain loaded lazily when Live Dubbing is active (or in tests).
            let extended_fallbacks: &[(&str, &[&str])] = &[
                ("VolumeTools-Tahoma", &["tahoma.ttf"]),
                ("VolumeTools-Arial", &["arial.ttf"]),
                ("VolumeTools-Leelawadee", &["LeelawUI.ttf", "leelawad.ttf"]),
                ("VolumeTools-Nirmala", &["Nirmala.ttc", "Nirmala.ttf"]),
                ("VolumeTools-Sylfaen", &["sylfaen.ttf"]),
                ("VolumeTools-Ebrima", &["ebrima.ttf"]),
                ("VolumeTools-Gadugi", &["gadugi.ttf"]),
                ("VolumeTools-Myanmar", &["mmrtext.ttf"]),
                ("VolumeTools-Tibetan", &["himalaya.ttf"]),
                ("VolumeTools-Javanese", &["javatext.ttf"]),
                ("VolumeTools-Mongolian", &["monbaiti.ttf"]),
                (
                    "VolumeTools-Japanese",
                    &["msgothic.ttc", "YuGothR.ttc", "meiryo.ttc"],
                ),
                ("VolumeTools-Chinese", &["msyh.ttc", "simsun.ttc"]),
                (
                    "VolumeTools-TraditionalChinese",
                    &["msjh.ttc", "mingliub.ttc"],
                ),
                ("VolumeTools-Malgun", &["malgun.ttf"]),
                ("VolumeTools-SimSunExt", &["SimsunExtG.ttf", "simsunb.ttf"]),
                ("VolumeTools-CambriaMath", &["cambria.ttc", "l_10646.ttf"]),
                ("VolumeTools-SansSerifCollection", &["SansSerifCollection.ttf"]),
                ("VolumeTools-Thaana", &["mvboli.ttf"]),
                ("VolumeTools-PhagsPa", &["phagspa.ttf"]),
                ("VolumeTools-TaiLe", &["taile.ttf", "ntailu.ttf"]),
                ("VolumeTools-Historic", &["seguihis.ttf"]),
            ];
            for &(font_id, candidates) in extended_fallbacks {
                if load_first_available_font(&mut fonts, &fonts_dir, font_id, candidates) {
                    push_font_to_families(&mut fonts, &mut bold_chain, font_id.to_owned());
                }
            }
            EXTENDED_FONTS_LOADED.store(true, Ordering::Release);
        }
        fonts.families.insert(ui_bold_font_family(), bold_chain);
    } else {
        let proportional = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts.families.insert(ui_bold_font_family(), proportional);
    }
    context.set_fonts(fonts);
}

#[cfg(target_os = "windows")]
fn install_ui_font(context: &egui::Context) {
    EXTENDED_FONTS_LOADED.store(false, Ordering::Release);
    install_ui_font_inner(context, false);
}

#[cfg(target_os = "windows")]
fn ensure_extended_ui_fonts(context: &egui::Context) {
    if !EXTENDED_FONTS_LOADED.swap(true, Ordering::AcqRel) {
        install_ui_font_inner(context, true);
    }
}

#[cfg(not(target_os = "windows"))]
fn install_ui_font(context: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let proportional = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(ui_bold_font_family(), proportional);
    context.set_fonts(fonts);
}

fn theme_colors(oled_mode: bool) -> (Color32, Color32, Color32) {
    if oled_mode {
        (Color32::BLACK, Color32::BLACK, OLED_BORDER)
    } else {
        (BACKGROUND, CARD, BORDER)
    }
}

fn compact_control_visuals(ui: &mut egui::Ui, oled: bool) {
    let (background, _, border) = theme_colors(oled);
    let widgets = &mut ui.visuals_mut().widgets;
    for (widget, stroke) in [
        (&mut widgets.inactive, border),
        (&mut widgets.hovered, GOLD_BRIGHT),
        (&mut widgets.active, GOLD),
        (&mut widgets.open, GOLD),
    ] {
        widget.corner_radius = egui::CornerRadius::same(6);
        widget.bg_fill = background;
        widget.bg_stroke = Stroke::new(1.0_f32, stroke);
    }
}

#[cfg(windows)]
fn centered_settings_combo(
    ui: &mut egui::Ui,
    combo: egui::ComboBox,
    width: f32,
    entries: impl FnOnce(&mut egui::Ui),
) {
    let available = ui.available_width();
    let width = width.min(available);
    ui.horizontal(|ui| {
        ui.add_space((available - width) / 2.0);
        combo.width(width).height(300.0).show_ui(ui, entries);
    });
}

fn apply_visual_theme(context: &egui::Context, oled_mode: bool) {
    let (background, card, border) = theme_colors(oled_mode);
    context.set_visuals(egui::Visuals::dark());
    context.style_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = background;
        visuals.window_fill = card;
        visuals.extreme_bg_color = if oled_mode {
            Color32::BLACK
        } else {
            Color32::from_rgb(12, 14, 17)
        };
        visuals.faint_bg_color = if oled_mode {
            Color32::BLACK
        } else {
            Color32::from_rgb(20, 22, 26)
        };
        visuals.selection.bg_fill = Color32::from_rgb(38, 36, 26);
        visuals.selection.stroke = Stroke::new(1.0_f32, GOLD);
        visuals.widgets.inactive.bg_fill = card;
        visuals.widgets.inactive.weak_bg_fill = card;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(29, 31, 35);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
        visuals.widgets.active.bg_fill = Color32::from_rgb(40, 37, 27);
        style.spacing.item_spacing = Vec2::new(10.0, 10.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        style.spacing.icon_width = 14.0_f32;
        style.spacing.icon_width_inner = 8.0_f32;
        style.spacing.icon_spacing = 6.0_f32;
        style.spacing.interact_size.y = 16.0_f32;
    });
    context.tessellation_options_mut(|options| {
        options.feathering = true;
        options.prerasterized_discs = true;
        options.round_text_to_pixels = true;
        options.round_rects_to_pixels = true;
        options.round_line_segments_to_pixels = true;
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MainTab {
    Volume,
    LiveDubbing,
}

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum WallpaperIntervalUnit {
    Minute,
    Hour,
    Day,
    Week,
}

#[cfg(windows)]
impl WallpaperIntervalUnit {
    const ALL: [Self; 4] = [Self::Minute, Self::Hour, Self::Day, Self::Week];

    fn label(self) -> &'static str {
        match self {
            Self::Minute => "Minutes",
            Self::Hour => "Hours",
            Self::Day => "Days",
            Self::Week => "Weeks",
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Minute => " min",
            Self::Hour => " hr",
            Self::Day => " d",
            Self::Week => " wk",
        }
    }

    fn factor_mins(self) -> u32 {
        match self {
            Self::Minute => 1,
            Self::Hour => 60,
            Self::Day => 1440,
            Self::Week => 10080,
        }
    }

    fn from_mins(minutes: u32) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|unit| {
                minutes >= unit.factor_mins() && minutes.is_multiple_of(unit.factor_mins())
            })
            .unwrap_or(Self::Minute)
    }
}

#[cfg(windows)]
#[derive(Default)]
struct TranslationModelList {
    request: Option<dubbing::ModelListRequest>,
    refresh_at: Option<Instant>,
    pending: Option<Receiver<Result<Vec<String>, dubbing::ModelListError>>>,
    result: Option<Result<Vec<String>, dubbing::ModelListError>>,
}

#[cfg(windows)]
impl TranslationModelList {
    fn poll(&mut self, ctx: &egui::Context, request: Option<dubbing::ModelListRequest>) {
        use dubbing::ModelListError::Failed;

        if self.request != request {
            self.request = request;
            self.result = None;
            self.refresh_at = self
                .request
                .as_ref()
                .map(|_| Instant::now() + Duration::from_millis(650));
        }

        if let Some(pending) = &self.pending {
            let result = match pending.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err(Failed("Could not load models".to_string()))
                }
            };
            self.pending = None;
            if self.refresh_at.is_none() && self.request.is_some() {
                self.result = Some(result);
            }
        }

        let Some(refresh_at) = self.refresh_at else {
            return;
        };
        if let Some(wait) = refresh_at.checked_duration_since(Instant::now()) {
            ctx.request_repaint_after(wait);
            return;
        }
        self.refresh_at = None;
        let Some(request) = self.request.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        match thread::Builder::new()
            .name("translation_model_list".to_string())
            .spawn(move || {
                let _ = tx.send(request.fetch());
                ctx.request_repaint();
            }) {
            Ok(_) => self.pending = Some(rx),
            Err(_) => self.result = Some(Err(Failed("Could not start loading models".to_string()))),
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        request: Option<dubbing::ModelListRequest>,
        empty_label: &str,
        model: &mut String,
    ) -> bool {
        use dubbing::ModelListError;

        let google = matches!(&request, Some(dubbing::ModelListRequest::Google { .. }));
        self.poll(ui.ctx(), request);
        match &self.result {
            Some(Ok(models)) => {
                if google && let Some(id) = model.trim().strip_prefix("models/") {
                    *model = id.to_string();
                }
                if !models.is_empty() && !models.contains(model) {
                    let preferred = models
                        .iter()
                        .find(|m| m.contains("flash"))
                        .or_else(|| models.first());
                    if let Some(first) = preferred {
                        *model = first.clone();
                    }
                }
                let title = if model.trim().is_empty() {
                    "Select model"
                } else {
                    model.as_str()
                };
                centered_settings_combo(
                    ui,
                    egui::ComboBox::from_id_salt("dubbing_models")
                        .selected_text(title)
                        .truncate(),
                    260.0,
                    |ui| {
                        for option in models {
                            ui.selectable_value(model, option.clone(), option);
                        }
                    },
                );
                !model.trim().is_empty()
            }
            Some(Err(error)) => {
                let message = match error {
                    ModelListError::Unsupported => "Model listing unavailable; enter model ID",
                    ModelListError::Failed(message) => message.as_str(),
                };
                ui.add(
                    egui::Label::new(RichText::new(message).size(10.5).color(WARNING)).truncate(),
                )
                .on_hover_text(message);
                ui.horizontal(|ui| {
                    let row_width = 260.0_f32.min(ui.available_width());
                    let retry_w = 50.0;
                    let gap = ui.spacing().item_spacing.x;
                    ui.add_space(((ui.available_width() - row_width) / 2.0).max(0.0));
                    let edit = ui.add_sized(
                        [(row_width - retry_w - gap).max(80.0), 20.0],
                        egui::TextEdit::singleline(model).hint_text("Model ID"),
                    );
                    paste_menu(&edit, model);
                    if ui
                        .add_sized([retry_w, 20.0], egui::Button::new("Retry"))
                        .clicked()
                    {
                        self.result = None;
                        self.refresh_at = Some(Instant::now());
                        ui.ctx().request_repaint();
                    }
                });
                !model.trim().is_empty()
            }
            None => {
                let hint = if self.request.is_none() {
                    empty_label
                } else {
                    "Loading models (or type model ID)"
                };
                let edit = ui.add_sized(
                    [260.0_f32.min(ui.available_width()), 20.0],
                    egui::TextEdit::singleline(model).hint_text(hint),
                );
                paste_menu(&edit, model);
                !model.trim().is_empty() || self.request.is_none()
            }
        }
    }
}

mod stage;
#[cfg(all(windows,test))]
mod spatial_tests;
#[cfg(windows)]
mod script_line;

const BRAND_PNG: &[u8] = include_bytes!("../assets/icons/windows/StoreLogo.png");
const WALLPAPER_PNG: &[u8] = include_bytes!("../assets/icons/windows/wallpaper_roll_128.png");

fn icon_pixels(points: f32, scale: f32) -> usize {
    (points * scale).round().max(1.) as usize
}

fn title_texture(bytes: &[u8], side: usize) -> egui::ColorImage {
    let source = image::load_from_memory(bytes).expect("bundled title icon").into_rgba8();
    let scaled = image::imageops::resize(
        &source, side as u32, side as u32, image::imageops::FilterType::Lanczos3,
    );
    egui::ColorImage::from_rgba_unmultiplied([side, side], scaled.as_raw())
}

fn icon_bounds(painter: &egui::Painter, center: egui::Pos2, points: f32) -> egui::Rect {
    use egui::emath::GuiRounding;
    let scale = painter.ctx().pixels_per_point();
    let size = Vec2::splat(icon_pixels(points, scale) as f32 / scale);
    egui::Rect::from_min_size((center - size * 0.5).round_to_pixels(scale), size)
}

#[test]
fn title_icons_use_native_pixel_sizes() {
    for scale in [1., 1.25, 1.5, 2.] {
        for (bytes, points) in [(BRAND_PNG, 26.), (WALLPAPER_PNG, 18.)] {
            let side = icon_pixels(points, scale);
            let icon = title_texture(bytes, side);
            assert_eq!(icon.size, [side, side]);
            assert!(icon.pixels.iter().any(|pixel| pixel.a() > 128));
        }
    }
}

struct VolumeToolsApp {
    stage: stage::Stage,
    last_stage_params: u32,
    last_stage_bands: u32,
    last_stage_band_elevs: u32,
    volume_percent: u16,
    volume_card_enabled: bool,
    #[cfg(windows)]
    amp_enabled: bool,
    saved_boost_volume: u16,
    oled_mode: bool,
    launch_on_startup: bool,
    #[cfg(windows)]
    routing_enabled: bool,
    #[cfg(all(windows, not(feature = "store")))]
    automatic_updates_enabled: bool,
    #[cfg(all(windows,not(feature="store")))]
    last_update_check: Instant,
    #[allow(dead_code)]
    startup_error: Option<String>,
    #[cfg(windows)]
    dns_mode: dns::DnsMode,
    #[cfg(windows)]
    dns_updating: bool,
    #[cfg(windows)]
    dns_error: Option<String>,
    #[cfg(windows)]
    dns_tx: Sender<Result<dns::DnsMode, String>>,
    #[cfg(windows)]
    dns_rx: Receiver<Result<dns::DnsMode, String>>,
    volume_input: String,
    volume_input_invalid: bool,
    volume_input_focused: bool,
    #[cfg(windows)]
    shared_volume: Arc<hotkeys::SharedVolumeState>,
    #[cfg(windows)]
    latest_sent_seq: u64,
    #[cfg(windows)]
    audio_event_tx: Sender<WorkerEvent>,
    #[cfg(windows)]
    audio_rx: Receiver<AudioStatus>,
    #[cfg(windows)]
    audio_worker: Option<thread::JoinHandle<()>>,
    #[cfg(windows)]
    audio_error: Option<String>,
    #[cfg(windows)]
    direct_drive_control: engine_control::EngineControl,
    #[cfg(windows)]
    direct_drive_telemetry: Option<engine_control::DirectDriveTelemetry>,
    #[cfg(windows)]
    direct_drive_last_refresh: Instant,
    #[cfg(windows)]
    overload_history: OverloadHistory,
    #[cfg(windows)]
    audiophile_settings: engine_control::AudiophileControlSettings,
    eq_enabled: bool,
    eq_bands: [f32; volume_boss_dsp::EQ_BAND_COUNT],
    sound_3d_enabled: bool,
    sound_3d_processing_enabled: bool,
    sound_3d_mode: usize,
    sound_3d_motion: usize,
    sound_3d_reverb_percent: u32,
    sound_3d_intensity_percent: u32,
    sound_3d_room_percent: u32,
    sound_3d_elevation_code: u8,
    sound_3d_custom_profile: volume_boss_dsp::Sound3dModeProfile,
    sound_3d_custom_room_percent: u32,
    sound_3d_custom_elev_code: u8,
    sound_3d_hrtf_profile: usize,
    sound_3d_studio_open: bool,
    studio_save_status: Option<bool>,
    #[cfg(windows)]
    listening_panel: listening_panel::Panel,
    sound_3d_studio_copy_idx: usize,
    user_slots: [Option<[f32; volume_boss_dsp::EQ_BAND_COUNT]>; EQ_SAVE_SLOT_COUNT],
    active_slot: Option<usize>,
    target_language: String,
    source_language: String,
    dubbing_active: bool,
    history_limit: usize,
    #[allow(dead_code)]
    active_tab: MainTab,
    #[allow(dead_code)]
    mask_percent: u32,
    speech_speed_percent: u32,
    voice_mode: dubbing::VoiceMode,
    #[cfg(windows)]
    #[allow(dead_code)]
    translation_settings: dubbing::TranslationSettings,
    #[cfg(windows)]
    translator_settings_open: bool,
    #[cfg(windows)]
    #[allow(dead_code)]
    translator_settings_status: Option<String>,
    #[cfg(windows)]
    translation_model_list: TranslationModelList,
    #[cfg(windows)]
    hotkey_controller: Option<hotkeys::HotkeyController>,
    #[cfg(windows)]
    #[allow(dead_code)]
    hotkey_error: Option<String>,
    #[cfg(windows)]
    sys_poll_rx: Receiver<(dns::DnsMode, Option<bool>)>,
    #[cfg(windows)]
    last_fit_check: Option<Instant>,
    #[cfg(all(windows, not(feature = "store")))]
    update_phase: UpdatePhase,
    #[cfg(all(windows, not(feature = "store")))]
    update_tx: Sender<UpdateWorkerEvent>,
    #[cfg(all(windows, not(feature = "store")))]
    update_rx: Receiver<UpdateWorkerEvent>,
    #[cfg(windows)]
    system_engine: engines::SystemEngineManager,
    #[cfg(windows)]
    wallpaper_interval_units: [WallpaperIntervalUnit; 2],
    live_url_input: String,
    api_input: String,
    #[allow(dead_code)]
    live_url_downloading: Arc<AtomicBool>,
    #[cfg(windows)]
    display_color_error: Option<String>,
    #[cfg(windows)]
    main_hwnd: windows::Win32::Foundation::HWND,
    #[cfg(windows)]
    _tray: tray::TrayController,
    #[cfg(windows)]
    exit_requested: Arc<AtomicBool>,
    brand_icon: egui::TextureHandle,
    wallpaper_icon: egui::TextureHandle,
}

#[cfg(windows)]
#[derive(Debug, Clone)]
#[allow(dead_code)]
enum UpdatePhase {
    Disabled,
    Checking {
        auto_install: bool,
        manual: bool,
    },
    #[cfg(all(windows, not(feature = "store")))]
    Available(updater::ReleaseInfo),
    Downloading(String),
    Installing(String),
    UpToDate {
        at: Instant,
        manual: bool,
    },
    Unpublished {
        at: Instant,
        manual: bool,
    },
    ManagedByStore,
    Error {
        message: String,
        manual: bool,
        at: Instant,
    },
}

#[cfg(all(windows, not(feature = "store")))]
enum UpdateWorkerEvent {
    Checked {
        manual: bool,
        auto_install: bool,
        result: Result<updater::CheckOutcome, String>,
    },
    InstallFinished {
        version: String,
        result: Result<(), String>,
    },
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum VolumeRequest {
    Set(u16),
    Toggle { restore: Option<u16> },
    Keys { base: u16, delta: i32 },
}

#[cfg(windows)]
impl VolumeRequest {
    // Keep a pending DSP request separate from a write to the Windows endpoint.
    // Switching the feature on or off must never move the device slider or unmute it.
    fn resolve(self, virtual_output: bool, raw: u16, muted: bool) -> (u16, Option<u16>) {
        let actual = effective_system_volume(raw, muted);
        let target = match self {
            Self::Toggle { restore } => {
                let selected = restore
                    .filter(|&v| virtual_output && actual == 100 && v > 100)
                    .unwrap_or(actual);
                return (selected, None);
            }
            Self::Keys { base, delta } if virtual_output => {
                volume_from_key_delta(if muted { 0 } else { base }, delta)
            }
            Self::Keys { delta, .. } => volume_from_key_delta(actual, delta).min(100),
            Self::Set(value) => value,
        };
        (target, (virtual_output || target <= 100).then_some(target.min(100)))
    }
}

#[cfg(windows)]
enum AudioCommand {
    SetVolume { seq: u64, request: VolumeRequest },
    Shutdown,
}

#[cfg(windows)]
enum WorkerEvent {
    UserCommand(AudioCommand),
    EqCommand(u32),
    Sound3dParamsCommand(u32),
    Sound3dExtCommand(u32),
    Sound3dCustomProfileCommand(u32, u32),
    HrtfProfileCommand(u32),
    StageParamsCommand(u32),
    StageBandsCommand(u32),
    StageBandElevsCommand(u32),
    AudiophileParamsCommand(u32),
    SystemNotify { scalar_percent: u16, muted: bool },
    EndpointReset { default_changed: bool },
    Wake,
}

#[cfg(windows)]
struct AudioStatus {
    seq: u64,
    volume_percent: Option<u16>,
    error: Option<String>,
}

impl VolumeToolsApp {
    fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        let context = &creation_context.egui_ctx;
        install_ui_font(context);
        apply_visual_theme(context, false);

        let scale = context.pixels_per_point();
        let brand_icon = context.load_texture(
            "volume-tools-brand", title_texture(BRAND_PNG, icon_pixels(26., scale)),
            egui::TextureOptions::LINEAR,
        );
        let wallpaper_icon = context.load_texture(
            "volume-tools-wallpaper-roll", title_texture(WALLPAPER_PNG, icon_pixels(18., scale)),
            egui::TextureOptions::LINEAR,
        );
        let _ = WALLPAPER_TEXTURE_ID.set(wallpaper_icon.id());

        #[cfg(windows)]
        let main_hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};

            creation_context
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(win32) => {
                        Some(windows::Win32::Foundation::HWND(win32.hwnd.get() as *mut _))
                    }
                    _ => None,
                })
                .or_else(|| find_main_window(true))
                .unwrap_or_default()
        };
        #[cfg(windows)]
        let exit_requested = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        let tray = tray::TrayController::new(main_hwnd, context.clone(), exit_requested.clone())
            .expect("the Volume Tools tray icon should be created");

        #[cfg(windows)]
        let _ = UI_CONTEXT.set(context.clone());

        #[cfg(windows)]
        let (
            system_initial_volume,
            initial_muted,
            initial_endpoint_id,
            has_adopted_device,
            initial_audio_error,
        ) = match audio::SystemAudio::new() {
            Ok(system_audio) => {
                let endpoint_id = system_audio.endpoint_id().to_owned();
                match system_audio.state() {
                    Ok((raw, muted)) => (
                        effective_system_volume(raw, muted),
                        muted,
                        Some(endpoint_id),
                        true,
                        None,
                    ),
                    Err(error) => (
                        INITIAL_PREVIEW_VOLUME_PERCENT,
                        false,
                        Some(endpoint_id),
                        false,
                        Some(error),
                    ),
                }
            }
            Err(error) => (
                INITIAL_PREVIEW_VOLUME_PERCENT,
                false,
                None,
                false,
                Some(error),
            ),
        };
        #[cfg(windows)]
        let routing_enabled = load_app_switch("EngineEnabled", true);
        #[cfg(windows)]
        let volume_card_enabled = load_app_switch("VolumeFeatureEnabled", true);
        #[cfg(windows)]
        let initial_volume = if !has_adopted_device || system_initial_volume == 0
            || !routing_enabled || !volume_card_enabled
        {
            system_initial_volume
        } else {
            let saved = load_saved_volume(system_initial_volume);
            // A physical default can be a temporary handoff. Keep the requested
            // boost if the virtual endpoint exists or the inventory is unavailable.
            if saved > 100 && volume_tools_router::enumerate_render_endpoints()
                .is_ok_and(|devices| !devices.iter().any(|d| d.is_virtual))
            {
                system_initial_volume
            } else {
                saved
            }
        };
        #[cfg(not(windows))]
        let initial_volume = INITIAL_PREVIEW_VOLUME_PERCENT;
        #[cfg(windows)]
        let amp_enabled = load_app_switch(AMP_ENABLED_VALUE, false);
        #[cfg(windows)]
        let audiophile_settings = load_audiophile_settings(amp_enabled);
        #[cfg(windows)]
        let shared_volume = Arc::new(hotkeys::SharedVolumeState::new(
            has_adopted_device,
            initial_muted,
            system_initial_volume,
        ));
        #[cfg(windows)]
        let (audio_event_tx, audio_rx, audio_worker) = spawn_audio_worker(
            context.clone(),
            Arc::clone(&shared_volume),
            initial_volume,
            audiophile_settings,
            initial_muted,
            initial_endpoint_id,
            has_adopted_device,
            initial_audio_error.clone(),
        );
        #[cfg(windows)]
        {
            let wake_tx = audio_event_tx.clone();
            shared_volume.set_wake_callback(move || {
                let _ = wake_tx.send(WorkerEvent::Wake);
            });
        }
        #[cfg(windows)]
        let (hotkey_controller, hotkey_error) = {
            match hotkeys::HotkeyController::start(
                Arc::clone(&shared_volume),
                routing_enabled && volume_card_enabled,
            ) {
                Ok(controller) => (Some(controller), None),
                Err(error) => (None, Some(error)),
            }
        };
        #[cfg(windows)]
        let (dns_tx, dns_rx) = mpsc::channel();
        #[cfg(windows)]
        #[cfg(windows)]
        let dubbing_active = load_dubbing_setting();
        #[cfg(windows)]
        let system_engine = engines::SystemEngineManager::new();
        #[cfg(windows)]
        spawn_startup_prefetch(
            audio_router_required(routing_enabled, dubbing_active),
            dubbing_active,
            system_engine.wallpaper.is_enabled(),
        );
        #[cfg(windows)]
        if dubbing_active {
            ensure_extended_ui_fonts(context);
        }
        #[cfg(windows)]
        let sys_poll_rx = spawn_system_status_poller(Arc::clone(&exit_requested));
        #[cfg(all(windows, not(feature = "store")))]
        let (update_tx, update_rx) = mpsc::channel();
        #[cfg(all(windows, not(feature = "store")))]
        let automatic_updates_enabled = load_app_switch("AutomaticUpdates", true);
        #[cfg(all(windows, not(feature = "store")))]
        let initial_update_phase = if updater::is_packaged_msix() {
            UpdatePhase::ManagedByStore
        } else if automatic_updates_enabled {
            spawn_update_check(context.clone(), update_tx.clone(), false, true);
            UpdatePhase::Checking {
                auto_install: true,
                manual: false,
            }
        } else {
            UpdatePhase::Disabled
        };

        #[cfg(windows)]
        let oled_mode = false;
        #[cfg(windows)]
        let display_color_error = system_engine.display.error().map(ToOwned::to_owned);
        #[cfg(not(windows))]
        let oled_mode = false;
        if oled_mode {
            apply_visual_theme(context, true);
        }

        let (eq_enabled, eq_bands) = load_eq_settings();
        let sound_3d_enabled = load_sound_3d_setting();
        #[cfg(windows)]
        let sound_3d_processing_enabled = load_app_switch(SOUND_3D_PROCESSING_ENABLED_VALUE, false);
        #[cfg(not(windows))]
        let sound_3d_processing_enabled = false;
        let (studio_base, sound_3d_mode, studio) = studio_selection(load_sound_3d_mode());
        let sound_3d_motion = load_sound_3d_motion();
        let sound_3d_reverb = load_sound_3d_reverb_percent();
        let sound_3d_intensity = load_sound_3d_intensity_percent();
        let sound_3d_room = load_sound_3d_room_percent();
        let sound_3d_elev_code = load_sound_3d_elevation_code();
        let (sound_3d_custom_profile, sound_3d_custom_room, sound_3d_custom_elev_code) =
            studio;
        let sound_3d_hrtf_profile = load_sound_3d_hrtf_profile();
        let mut stage = stage::Stage::load();
        if sound_3d_hrtf_profile == BASE_3D_PROFILE {
            stage.suspend_auto_profile();
        }
        let stage_params = stage.packed_stage_params(sound_3d_enabled);
        let stage_bands = stage.packed_stage_bands(sound_3d_enabled);
        let stage_band_elevs = stage.packed_stage_band_elevs(sound_3d_enabled);
        #[cfg(windows)]
        {
            let _ = audio_event_tx.send(WorkerEvent::EqCommand(volume_boss_dsp::pack_eq_state_3d(
                eq_enabled,
                sound_3d_enabled,
                &eq_bands,
            )));
            let _ = audio_event_tx.send(WorkerEvent::Sound3dParamsCommand(
                spatial_controls(sound_3d_processing_enabled, sound_3d_mode,
                    sound_3d_reverb, sound_3d_intensity, sound_3d_motion),
            ));
            let _ = audio_event_tx.send(WorkerEvent::Sound3dExtCommand(
                volume_boss_dsp::pack_sound_3d_ext(
                    sound_3d_room as u8,
                    volume_boss_dsp::decode_elevation_opt(sound_3d_elev_code),
                    sound_3d_custom_room as u8,
                    volume_boss_dsp::decode_elevation_opt(sound_3d_custom_elev_code),
                ),
            ));
            let (clo, chi) = volume_boss_dsp::pack_custom_3d_profile(sound_3d_custom_profile);
            let _ = audio_event_tx.send(WorkerEvent::Sound3dCustomProfileCommand(clo, chi));
            let _ = audio_event_tx.send(WorkerEvent::HrtfProfileCommand(
                sound_3d_hrtf_profile as u32,
            ));
            let _ = audio_event_tx.send(WorkerEvent::StageParamsCommand(stage_params));
            let _ = audio_event_tx.send(WorkerEvent::StageBandsCommand(stage_bands));
            let _ = audio_event_tx.send(WorkerEvent::StageBandElevsCommand(stage_band_elevs));
        }

        #[cfg(windows)]
        if dubbing_active {
            engines::DUB_ENGINE.set_active(true);
        }

        #[cfg(windows)]
        let wallpaper_interval_units = [false, true].map(|live| {
            WallpaperIntervalUnit::from_mins(system_engine.wallpaper.wallpaper_interval_mins(live))
        });
        let initial_api = system_engine.wallpaper.pixabay_api_key();
        Self {
            volume_percent: initial_volume,
            #[cfg(windows)]
            volume_card_enabled,
            #[cfg(not(windows))]
            volume_card_enabled: true,
            #[cfg(windows)]
            amp_enabled,
            saved_boost_volume: initial_volume,
            oled_mode,
            launch_on_startup: startup::is_enabled().unwrap_or(true),
            #[cfg(windows)]
            routing_enabled,
            #[cfg(all(windows, not(feature = "store")))]
            automatic_updates_enabled,
            #[cfg(all(windows,not(feature="store")))]
            last_update_check: Instant::now(),
            startup_error: None,
            #[cfg(windows)]
            dns_mode: dns::current_mode(),
            #[cfg(windows)]
            dns_updating: false,
            #[cfg(windows)]
            dns_error: None,
            #[cfg(windows)]
            dns_tx,
            #[cfg(windows)]
            dns_rx,
            volume_input: initial_volume.to_string(),
            volume_input_invalid: false,
            volume_input_focused: false,
            #[cfg(windows)]
            shared_volume,
            #[cfg(windows)]
            latest_sent_seq: 0,
            #[cfg(windows)]
            audio_event_tx,
            #[cfg(windows)]
            audio_rx,
            #[cfg(windows)]
            audio_worker: Some(audio_worker),
            #[cfg(windows)]
            audio_error: initial_audio_error,
            #[cfg(windows)]
            direct_drive_control: engine_control::EngineControl::default(),
            #[cfg(windows)]
            direct_drive_telemetry: None,
            #[cfg(windows)]
            direct_drive_last_refresh: Instant::now() - Duration::from_secs(1),
            #[cfg(windows)]
            overload_history: OverloadHistory::default(),
            #[cfg(windows)]
            audiophile_settings,
            eq_enabled,
            eq_bands,
            sound_3d_enabled,
            sound_3d_processing_enabled,
            sound_3d_mode,
            sound_3d_motion,
            sound_3d_reverb_percent: sound_3d_reverb,
            sound_3d_intensity_percent: sound_3d_intensity,
            sound_3d_room_percent: sound_3d_room,
            sound_3d_elevation_code: sound_3d_elev_code,
            sound_3d_custom_profile,
            sound_3d_custom_room_percent: sound_3d_custom_room,
            sound_3d_custom_elev_code,
            sound_3d_hrtf_profile,
            sound_3d_studio_open: false,
            studio_save_status: None,
            #[cfg(windows)]
            listening_panel: listening_panel::Panel::load(),
            sound_3d_studio_copy_idx: studio_base,
            stage,
            last_stage_params: stage_params,
            last_stage_bands: stage_bands,
            last_stage_band_elevs: stage_band_elevs,
            user_slots: load_user_slots(),
            active_slot: load_active_user_slot(),
            target_language: load_target_language(),
            source_language: load_source_language(),
            dubbing_active,
            history_limit: 24,
            active_tab: MainTab::Volume,
            mask_percent: {
                #[cfg(windows)]
                {
                    dubbing::get_mask_percent()
                }
                #[cfg(not(windows))]
                {
                    0
                }
            },
            speech_speed_percent: {
                #[cfg(windows)]
                {
                    dubbing::get_speech_speed_percent()
                }
                #[cfg(not(windows))]
                {
                    0
                }
            },
            voice_mode: {
                #[cfg(windows)]
                {
                    dubbing::get_voice_mode()
                }
                #[cfg(not(windows))]
                {
                    dubbing::VoiceMode::Auto
                }
            },
            #[cfg(windows)]
            translation_settings: dubbing::get_translation_settings(),
            #[cfg(windows)]
            translator_settings_open: std::env::var_os("VOLUME_TOOLS_SETTINGS").is_some()
                || std::env::args_os().any(|a| a == "--settings"),
            #[cfg(windows)]
            translator_settings_status: None,
            #[cfg(windows)]
            translation_model_list: TranslationModelList::default(),
            #[cfg(windows)]
            hotkey_controller,
            #[cfg(windows)]
            hotkey_error,
            #[cfg(windows)]
            sys_poll_rx,
            #[cfg(windows)]
            last_fit_check: None,
            #[cfg(all(windows, not(feature = "store")))]
            update_phase: initial_update_phase,
            #[cfg(all(windows, not(feature = "store")))]
            update_tx,
            #[cfg(all(windows, not(feature = "store")))]
            update_rx,
            #[cfg(windows)]
            system_engine,
            #[cfg(windows)]
            wallpaper_interval_units,
            live_url_input: String::new(),
            api_input: initial_api,
            live_url_downloading: Arc::new(AtomicBool::new(false)),
            #[cfg(windows)]
            display_color_error,
            #[cfg(windows)]
            main_hwnd,
            #[cfg(windows)]
            _tray: tray,
            #[cfg(windows)]
            exit_requested,
            brand_icon,
            wallpaper_icon,
        }
    }

    fn hide_to_tray(&self, context: &egui::Context) {
        #[cfg(windows)]
        {
            trace_ui_event("hide_to_tray");
            tray::set_window_visible(false);
        }
        context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        #[cfg(windows)]
        {
            let hwnd = if !self.main_hwnd.0.is_null() {
                Some(self.main_hwnd)
            } else {
                find_main_window(true)
            };
            if let Some(window) = hwnd {
                tray::hide_hwnd(window);
            }
        }
    }

    fn set_volume(&mut self, volume_percent: u16) {
        // Losing focus on the numeric editor can coincide with disabling Volume.
        if !self.volume_card_enabled {
            return;
        }
        let volume_percent = volume_percent.min(EASTER_EGG_MAX_VOLUME_PERCENT);
        #[cfg(windows)]
        if volume_percent > 100 && !self.routing_enabled {
            self.set_routing_enabled(true);
        }
        self.volume_percent = volume_percent;
        self.volume_input = volume_percent.to_string();
        self.volume_input_invalid = false;
        #[cfg(windows)]
        {
            let _ = save_volume_setting(volume_percent);
            if volume_percent < 100
                && let Some(controller) = &self.hotkey_controller
            {
                controller.hide_osd();
            }
            self.queue_volume_request(VolumeRequest::Set(volume_percent));
        }
    }

    #[cfg(windows)]
    fn queue_volume_request(&mut self, request: VolumeRequest) {
        let seq = self.shared_volume.next_seq();
        self.latest_sent_seq = seq;
        let _ = self.audio_event_tx.send(WorkerEvent::UserCommand(
            AudioCommand::SetVolume { seq, request },
        ));
    }

    fn apply_eq(&self) {
        save_eq_settings(self.eq_enabled, &self.eq_bands);
        let packed = volume_boss_dsp::pack_eq_state_3d(
            self.eq_enabled,
            self.sound_3d_enabled,
            &self.eq_bands,
        );
        #[cfg(windows)]
        let _ = self.audio_event_tx.send(WorkerEvent::EqCommand(packed));
    }

    #[cfg(windows)]
    fn set_routing_enabled(&mut self, enabled: bool) {
        if save_app_switch("EngineEnabled", enabled).is_ok() {
            self.routing_enabled = enabled;
            if let Some(controller) = &self.hotkey_controller {
                controller.set_volume_key_capture(enabled && self.volume_card_enabled);
            }
            if enabled {
                engines::AUDIO_ENGINE.start();

            } else {
                engines::AUDIO_ENGINE.stop_and_restore_default();
            }
        }
    }

    fn activate_3d_selection(&mut self, needs_room: bool) {
        #[cfg(windows)]
        if !self.routing_enabled {
            self.set_routing_enabled(true);
            if !self.routing_enabled {
                return;
            }
        }
        if !self.sound_3d_enabled {
            self.sound_3d_enabled = true;
            save_sound_3d_setting(true);
        }
        if needs_room && !self.sound_3d_processing_enabled {
            self.sound_3d_processing_enabled = true;
            #[cfg(windows)]
            let _ = save_app_switch(SOUND_3D_PROCESSING_ENABLED_VALUE, true);
        }
        self.apply_eq();
        self.apply_3d_params();
        self.apply_3d_ext();
        self.apply_stage_params();
        self.apply_hrtf_profile();
    }

    fn apply_3d_params(&self) {
        let packed = spatial_controls(
            self.sound_3d_processing_enabled,
            self.sound_3d_mode,
            self.sound_3d_reverb_percent,
            self.sound_3d_intensity_percent,
            self.sound_3d_motion,
        );
        #[cfg(windows)]
        let _ = self
            .audio_event_tx
            .send(WorkerEvent::Sound3dParamsCommand(packed));
    }

    fn apply_3d_ext(&self) {
        let packed = volume_boss_dsp::pack_sound_3d_ext(
            self.sound_3d_room_percent as u8,
            volume_boss_dsp::decode_elevation_opt(self.sound_3d_elevation_code),
            self.sound_3d_custom_room_percent as u8,
            volume_boss_dsp::decode_elevation_opt(self.sound_3d_custom_elev_code),
        );
        #[cfg(windows)]
        let _ = self
            .audio_event_tx
            .send(WorkerEvent::Sound3dExtCommand(packed));
    }

    fn apply_custom_3d_profile(&self) {
        let (lo, hi) = volume_boss_dsp::pack_custom_3d_profile(self.sound_3d_custom_profile);
        #[cfg(windows)]
        let _ = self
            .audio_event_tx
            .send(WorkerEvent::Sound3dCustomProfileCommand(lo, hi));
    }

    fn apply_hrtf_profile(&self) {
        #[cfg(windows)]
        let _ = self.audio_event_tx.send(WorkerEvent::HrtfProfileCommand(
            self.sound_3d_hrtf_profile as u32,
        ));
    }

    fn apply_stage_params(&mut self) {
        let packed = self.stage.packed_stage_params(self.sound_3d_enabled);
        let packed_bands = self.stage.packed_stage_bands(self.sound_3d_enabled);
        let packed_elevs = self.stage.packed_stage_band_elevs(self.sound_3d_enabled);
        self.last_stage_params = packed;
        self.last_stage_bands = packed_bands;
        self.last_stage_band_elevs = packed_elevs;
        #[cfg(windows)]
        {
            let _ = self
                .audio_event_tx
                .send(WorkerEvent::StageParamsCommand(packed));
            let _ = self
                .audio_event_tx
                .send(WorkerEvent::StageBandsCommand(packed_bands));
            let _ = self
                .audio_event_tx
                .send(WorkerEvent::StageBandElevsCommand(packed_elevs));
        }
    }

    fn set_eq_bands(&mut self, bands: [f32; volume_boss_dsp::EQ_BAND_COUNT]) {
        self.eq_bands = bands;
        self.apply_eq();
    }

    fn apply_eq_preset(&mut self, bands: [f32; volume_boss_dsp::EQ_BAND_COUNT]) {
        self.active_slot = None;
        save_active_user_slot(None);
        self.set_eq_bands(bands);
    }

    fn reset_equalizer(&mut self) {
        let flat = [0.0; volume_boss_dsp::EQ_BAND_COUNT];
        if let Some(slot_idx) = self.active_slot {
            if slot_idx < EQ_SAVE_SLOT_COUNT {
                self.user_slots[slot_idx] = Some(flat);
                save_user_slot(slot_idx, &flat);
                save_active_user_slot(Some(slot_idx));
            }
        } else {
            save_active_user_slot(None);
        }
        self.set_eq_bands(flat);
    }

    fn save_current_eq_to_slot(&mut self, slot_idx: usize) {
        if slot_idx >= EQ_SAVE_SLOT_COUNT {
            return;
        }
        self.user_slots[slot_idx] = Some(self.eq_bands);
        save_user_slot(slot_idx, &self.eq_bands);
        self.active_slot = Some(slot_idx);
        save_active_user_slot(Some(slot_idx));
    }

    #[cfg(windows)]
    fn apply_worker_volume(&mut self, volume_percent: u16) {
        self.volume_percent = volume_percent;
        if !self.volume_input_focused {
            self.volume_input = volume_percent.to_string();
            self.volume_input_invalid = false;
        }
    }

    fn commit_volume_input(&mut self) {
        if let Some(value) = parse_volume_input(&self.volume_input) {
            self.set_volume(value);
        } else {
            self.volume_input = self.volume_percent.to_string();
            self.volume_input_invalid = true;
        }
    }

    #[cfg(windows)]
    fn drain_audio_updates(&mut self) {
        while let Ok(status) = self.audio_rx.try_recv() {
            if status.seq >= self.latest_sent_seq {
                self.audio_error = status.error;
                self.latest_sent_seq = status.seq;
                if let Some(volume) = status.volume_percent {
                    self.apply_worker_volume(volume);
                }
            }
        }
    }

    #[cfg(windows)]
    fn set_amp_enabled(&mut self, enabled: bool) {
        if save_app_switch(AMP_ENABLED_VALUE, enabled).is_err() {
            return;
        }
        self.amp_enabled = enabled;
        self.apply_audiophile_settings(self.audiophile_settings.clean_output());
    }

    #[cfg(windows)]
    fn apply_audiophile_settings(&mut self, clean: bool) {
        self.audiophile_settings.set_live_output(self.amp_enabled, clean);
        let _ = self
            .audio_event_tx
            .send(WorkerEvent::AudiophileParamsCommand(
                self.audiophile_settings.pack(),
            ));
    }

    #[cfg(windows)]
    fn refresh_direct_drive_telemetry(&mut self) {
        let ms = if self.sound_3d_enabled { 30 } else { 200 };
        if self.direct_drive_last_refresh.elapsed() < Duration::from_millis(ms) {
            return;
        }
        self.direct_drive_last_refresh = Instant::now();
        if let Some(mut telemetry) = self.direct_drive_control.direct_drive_telemetry() {
            let live = telemetry.meter;
            telemetry.meter = self.overload_history.update(
                self.direct_drive_last_refresh, self.volume_percent, telemetry.meter,
            );
            // A held overload or a gain mismatch must not freeze the live stage.
            telemetry.meter.motion = live.motion;
            telemetry.meter.stereo_peaks = live.stereo_peaks;
            telemetry.meter.source_energy = live.source_energy;
            telemetry.peak = telemetry.meter.output;
            self.direct_drive_telemetry = Some(telemetry);
        } else {
            self.overload_history = OverloadHistory::default();
            self.direct_drive_telemetry = None;
        }
    }

    fn show_title_bar(&mut self, context: &egui::Context, ui: &mut egui::Ui) {
        // Rebuild only when moving between different display scales.
        for (texture, bytes, points) in [
            (&mut self.brand_icon, BRAND_PNG, 26.),
            (&mut self.wallpaper_icon, WALLPAPER_PNG, 18.),
        ] {
            let side = icon_pixels(points, context.pixels_per_point());
            if texture.size()[0] != side {
                texture.set(title_texture(bytes, side), egui::TextureOptions::LINEAR);
            }
        }
        let row_rect = ui.available_rect_before_wrap();
        let mut title_right = row_rect.left();
        let mut buttons_left = row_rect.right();

        ui.horizontal(|ui| {
            let (icon_area, icon_resp) =
                ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
            ui.painter().image(
                self.brand_icon.id(),
                icon_bounds(ui.painter(), icon_area.center(), 26.),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            #[cfg(windows)]
            if icon_resp.clicked() && self.routing_enabled {
                engines::AUDIO_ENGINE.start();
            }

            ui.add_space(2.0);
            let title = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(
                        RichText::new("VOLUME TOOLS")
                            .size(12.5)
                            .strong()
                            .color(Color32::from_rgb(241, 242, 245)),
                    );
                    #[cfg(windows)]
                    if ui
                        .add(
                            egui::Label::new(
                                RichText::new("Privacy Policy").size(9.0).color(GOLD),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_text("Open the privacy policy")
                        .clicked()
                    {
                        open_privacy_policy(context);
                    }
                })
                .response;
            title_right = title.rect.right();
            ui.add_space(2.0);

            buttons_left = ui
                .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_space(6.0);
                    let close_button = title_bar_button(ui, TitleBarIcon::Close, "Hide", false);
                    #[cfg(windows)]
                    let close_clicked = close_button.clicked()
                        && tray::cursor_inside_hwnd_rect(
                            self.main_hwnd,
                            close_button.rect,
                            context.pixels_per_point(),
                        );
                    #[cfg(not(windows))]
                    let close_clicked = close_button.clicked();
                    if close_clicked {
                        self.hide_to_tray(context);
                    }
                    #[cfg(windows)]
                    {
                        if title_bar_button(
                            ui,
                            TitleBarIcon::Settings,
                            "Settings",
                            self.translator_settings_open,
                        )
                        .clicked()
                        {
                            self.translator_settings_open = !self.translator_settings_open;
                            if self.translator_settings_open {
                                self.sound_3d_studio_open = false;
                            }
                        }
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = title_bar_button(ui, TitleBarIcon::Settings, "Settings", false);
                    }
                    #[cfg(windows)]
                    {
                        let eye_active = self.system_engine.display.is_enabled();
                        let is_oled = self.system_engine.display.is_oled();
                        let active_pid = if eye_active {
                            self.system_engine.display.active_profile()
                        } else {
                            self.system_engine.display.selected_profile()
                        };
                        let prof_name = display_color::COLOR_PROFILES.get(active_pid).map(|p| p.name).unwrap_or("Preset");
                        let intensity = self.system_engine.display.vivid_intensity();
                        let limit = self.system_engine.display.intensity_limit();

                        let eye_tooltip = if let Some(error) = &self.display_color_error {
                            format!("Display Error: {error}")
                        } else if eye_active {
                            let mode_lbl = if is_oled { "HDR" } else { "Normal" };
                            format!("Display: {prof_name} ({mode_lbl})\n• Click: Normal\n• Right Click: HDR\n• Scroll: Intensity {intensity}% (limit {limit}%)")
                        } else {
                            format!("Display: Off ({prof_name})\n• Click: Normal\n• Right Click: HDR\n• Scroll: Intensity {intensity}% (limit {limit}%)")
                        };

                        let response = title_bar_button_with_color(
                            ui,
                            TitleBarIcon::Eye,
                            &eye_tooltip,
                            eye_active,
                            if eye_active { Some(GOLD) } else { None },
                        );

                        // Scroll to adjust saturation.
                        if response.hovered() {
                            let scroll_delta = ui.input(|i| {
                                let mut scroll = 0.0;
                                for event in &i.events {
                                    if let egui::Event::MouseWheel { delta, .. } = event {
                                        scroll += delta.y;
                                    }
                                }
                                scroll
                            });
                            if scroll_delta.abs() > 0.1 {
                                let step = display_color::INTENSITY_SCROLL_STEP;
                                let delta = if scroll_delta > 0.0 { step } else { -step };
                                self.adjust_display_color_intensity(context, delta);
                            }
                        }

                        // Left click selects Normal.
                        if response.clicked() {
                            self.display_color_error = if eye_active && !is_oled {
                                self.system_engine.display.set_enabled(false).err()
                            } else {
                                let pid = self.system_engine.display.selected_profile();
                                self.system_engine.display.set_profile(pid, false).err()
                            };
                            context.request_repaint();
                        }
                        // Right click selects HDR.
                        else if response.secondary_clicked() {
                            self.display_color_error = if eye_active && is_oled {
                                self.system_engine.display.set_enabled(false).err()
                            } else {
                                let pid = self.system_engine.display.selected_profile();
                                self.system_engine.display.set_profile(pid, true).err()
                            };
                            context.request_repaint();
                        }
                    }
                    #[cfg(not(windows))]
                    title_bar_icon(ui, TitleBarIcon::Eye, "HDR Display");

                    // Flower placed to the left of Eye
                    #[cfg(windows)]
                    let _wall_btn = {
                        let is_enabled = self.system_engine.wallpaper.is_enabled();
                        let is_live = self.system_engine.wallpaper.is_live_mode();
                        let wall_active = is_enabled;

                        // Color matches Eye: Gold on both Left-Click and Right-Click
                        let wall_color = if is_enabled {
                            Some(GOLD)
                        } else {
                            None
                        };

                        let visual_active = wall_active;

                        let tooltip = if !is_enabled {
                            "Wallpaper: Off\n• Left Click: Live Video\n• Right Click: 4K Slideshow"
                        } else if is_live {
                            "Live Wallpaper: On\n• Left Click: Off\n• Right Click: 4K Slideshow"
                        } else {
                            "4K Wallpaper: On\n• Left Click: Live Video\n• Right Click: Off"
                        };
                        let tooltip = format!("{tooltip}\n• Scroll Up: Next\n• Scroll Down: Previous");

                        let response = title_bar_button_with_color(
                            ui,
                            TitleBarIcon::Wallpaper,
                            &tooltip,
                            visual_active,
                            wall_color,
                        );

                        if response.clicked() {
                            if is_enabled && is_live {
                                self.system_engine.wallpaper.set_enabled(false);
                                self.system_engine.wallpaper.set_live_mode(false);
                            } else {
                                spawn_wallpaper_categories_sync();
                                self.system_engine.wallpaper.set_live_mode(true);
                                self.system_engine.wallpaper.set_enabled(true);
                            }
                            context.request_repaint();
                        } else if response.secondary_clicked() {
                            if is_enabled && !is_live {
                                self.system_engine.wallpaper.set_enabled(false);
                            } else {
                                spawn_wallpaper_categories_sync();
                                self.system_engine.wallpaper.set_live_mode(false);
                                self.system_engine.wallpaper.set_enabled(true);
                            }
                            context.request_repaint();
                        } else if response.hovered() {
                            let scroll = ui.input(|input| input.raw_scroll_delta.y);
                            if scroll > 0.0 {
                                self.system_engine.wallpaper.next_wallpaper(is_live);
                            } else if scroll < 0.0 {
                                self.system_engine.wallpaper.previous_wallpaper(is_live);
                            }
                        }

                        response
                    };
                    #[cfg(not(windows))]
                    let _wall_btn =
                        title_bar_button(ui, TitleBarIcon::Wallpaper, "Wallpaper", false);

                    #[cfg(windows)]
                    {
                        let ads_tooltip = if let Some(error) = &self.dns_error {
                            format!("Ad Blocker error: {error}")
                        } else if self.dns_updating {
                            "Applying Ad Blocker...".to_owned()
                        } else {
                            let status = match self.dns_mode {
                                dns::DnsMode::AdGuard => "ADS (On)",
                                dns::DnsMode::Cloudflare => "DNS (On)",
                                dns::DnsMode::Off => "Off",
                            };
                            format!("{status}\n• Left: ADS\n• Right: DNS")
                        };
                        let is_active = self.dns_mode != dns::DnsMode::Off || self.dns_updating;
                        let response = title_bar_button_with_color(
                            ui,
                            TitleBarIcon::Bypass,
                            &ads_tooltip,
                            is_active,
                            if is_active { Some(GOLD) } else { None },
                        );
                        if response.clicked() {
                            let target = if self.dns_mode == dns::DnsMode::AdGuard {
                                dns::DnsMode::Off
                            } else {
                                dns::DnsMode::AdGuard
                            };
                            self.set_dns_mode(context, target);
                        } else if response.secondary_clicked() {
                            let target = if self.dns_mode == dns::DnsMode::Cloudflare {
                                dns::DnsMode::Off
                            } else {
                                dns::DnsMode::Cloudflare
                            };
                            self.set_dns_mode(context, target);
                        }
                    }
                    #[cfg(not(windows))]
                    title_bar_icon(ui, TitleBarIcon::Bypass, "ADS Filter");

                    #[cfg(windows)]
                    {
                        let button = title_bar_button(ui, TitleBarIcon::Monitor, "Click to change taskbar icon size. Right-click to toggle accent color.", false);
                        let result = if button.clicked() {
                            Some(taskbar::toggle_size())
                        } else if button.secondary_clicked() {
                            Some(taskbar::toggle_accent())
                        } else { None };
                        let result_id = button.id.with("taskbar_result");
                        if let Some(result) = result {
                            context.data_mut(|data| data.insert_temp(result_id, result.err()));
                        }
                        if let Some(error) = context.data_mut(|data| data.get_temp::<Option<String>>(result_id)).flatten() {
                            button.on_hover_text(error);
                        }
                    }
                    #[cfg(not(windows))]
                    let _mon_btn =
                        title_bar_button(ui, TitleBarIcon::Monitor, "Taskbar icon size", false);

                    // Star placed on the far left
                    let star_btn = title_bar_button(
                        ui,
                        TitleBarIcon::Star,
                        "Rate Volume Tools",
                        false,
                    );
                    if star_btn.clicked() {
                        ui.ctx().open_url(egui::OpenUrl::same_tab("ms-windows-store://review/?PFN=VolumeTools"));
                    }

                    star_btn.rect.left()
                })
                .inner;
        });
    }

    #[cfg(windows)]
    fn owner_hwnd_raw(&self) -> isize {
        if !self.main_hwnd.0.is_null() {
            self.main_hwnd.0 as isize
        } else {
            find_main_window(true).map_or(0, |hwnd| hwnd.0 as isize)
        }
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    fn set_display_mode(&mut self, context: &egui::Context, mode: display_color::DisplayColorMode) {
        match self.system_engine.display.set_mode(mode) {
            Ok(_applied) => {
                self.display_color_error = None;
                context.request_repaint();
            }
            Err(error) => {
                self.display_color_error = Some(error);
            }
        }
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    fn toggle_oled_display(&mut self, context: &egui::Context) {
        match self.system_engine.display.toggle_oled() {
            Ok(_mode) => {
                self.display_color_error = None;
                context.request_repaint();
            }
            Err(error) => {
                self.display_color_error = Some(error);
            }
        }
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    fn toggle_eink_display(&mut self, context: &egui::Context) {
        match self.system_engine.display.toggle_eink() {
            Ok(_mode) => {
                self.display_color_error = None;
                context.request_repaint();
            }
            Err(error) => {
                self.display_color_error = Some(error);
            }
        }
    }

    #[cfg(windows)]
    fn adjust_display_color_intensity(&mut self, context: &egui::Context, delta: i32) {
        match self.system_engine.display.adjust_intensity(delta) {
            Ok(_) => {
                self.display_color_error = None;
                context.request_repaint();
            }
            Err(error) => {
                self.display_color_error = Some(error);
            }
        }
    }

    #[cfg(windows)]
    fn set_dns_mode(&mut self, context: &egui::Context, mode: dns::DnsMode) {
        if self.dns_updating {
            return;
        }
        self.dns_updating = true;
        self.dns_error = None;
        let owner_hwnd = self.owner_hwnd_raw();
        let sender = self.dns_tx.clone();
        let context = context.clone();
        thread::spawn(move || {
            let result = dns::set_mode(mode, owner_hwnd);
            if sender.send(result).is_ok() {
                context.request_repaint();
            }
        });
    }

    #[cfg(all(windows, not(feature = "store")))]
    #[allow(dead_code)]
    fn reset_button_visuals(&self) -> (String, bool, bool, bool) {
        match &self.update_phase {
            UpdatePhase::Available(release) => (
                format!("Update available: v{} (click to install)", release.version),
                true,
                true,
                false,
            ),
            UpdatePhase::Checking { manual, .. } => (
                if *manual {
                    "Checking for updates...".to_owned()
                } else {
                    "Reset".to_owned()
                },
                *manual,
                false,
                false,
            ),
            UpdatePhase::Downloading(version) => (
                format!("Downloading update {version}..."),
                true,
                false,
                false,
            ),
            UpdatePhase::Installing(version) => (
                format!("Installing update {version}..."),
                true,
                false,
                false,
            ),
            UpdatePhase::ManagedByStore => ("Reset".to_owned(), false, false, false),
            _ => ("Reset".to_owned(), false, false, false),
        }
    }

    #[allow(dead_code)]
    #[cfg(all(windows, feature = "store"))]
    #[allow(dead_code)]
    fn reset_button_visuals(&self) -> (String, bool, bool, bool) {
        ("Reset".to_owned(), false, false, false)
    }

    #[cfg(all(windows, not(feature = "store")))]
    #[allow(dead_code)]
    fn trigger_update_action(&mut self, context: &egui::Context) {
        match self.update_phase.clone() {
            UpdatePhase::Available(release) => {
                self.start_update_install(context, release);
            }
            UpdatePhase::Checking { .. } => {
                // Upgrade an in-flight background check so clicking Reset proceeds with auto-install.
                self.update_phase = UpdatePhase::Checking {
                    auto_install: true,
                    manual: true,
                };
            }
            UpdatePhase::Downloading(_)
            | UpdatePhase::Installing(_)
            | UpdatePhase::Disabled
            | UpdatePhase::ManagedByStore => {}
            UpdatePhase::UpToDate { .. }
            | UpdatePhase::Unpublished { .. }
            | UpdatePhase::Error { .. } => {
                self.update_phase = UpdatePhase::Checking {
                    auto_install: true,
                    manual: true,
                };
                spawn_update_check(context.clone(), self.update_tx.clone(), true, true);
            }
        }
    }

    #[cfg(all(windows, not(feature = "store")))]
    fn start_update_install(&mut self, context: &egui::Context, release: updater::ReleaseInfo) {
        let version = release.version.clone();
        self.update_phase = UpdatePhase::Downloading(version.clone());
        let owner_hwnd = self.owner_hwnd_raw();
        let sender = self.update_tx.clone();
        let context = context.clone();
        thread::spawn(move || {
            let result = updater::download_installer(&release)
                .and_then(|path| updater::launch_silent_installer(&path, owner_hwnd));
            if sender
                .send(UpdateWorkerEvent::InstallFinished { version, result })
                .is_ok()
            {
                context.request_repaint();
            }
        });
    }

    #[cfg(all(windows, not(feature = "store")))]
    fn drain_update_events(&mut self, context: &egui::Context) {
        while let Ok(event) = self.update_rx.try_recv() {
            match event {
                UpdateWorkerEvent::Checked {
                    manual,
                    auto_install,
                    result,
                } => {
                    if !self.automatic_updates_enabled {
                        continue;
                    }
                    let (phase_auto, phase_manual) = match self.update_phase {
                        UpdatePhase::Checking {
                            auto_install,
                            manual,
                        } => (auto_install, manual),
                        _ => (false, false),
                    };
                    let manual = manual || phase_manual;
                    let auto_install = auto_install || phase_auto;
                    match result {
                        Ok(updater::CheckOutcome::UpdateAvailable(release)) => {
                            if auto_install {
                                self.start_update_install(context, release);
                            } else {
                                self.update_phase = UpdatePhase::Available(release);
                            }
                        }
                        Ok(updater::CheckOutcome::UpToDate) => {
                            self.update_phase = UpdatePhase::UpToDate {
                                at: Instant::now(),
                                manual,
                            };
                        }
                        Ok(updater::CheckOutcome::Unpublished) => {
                            self.update_phase = UpdatePhase::Unpublished {
                                at: Instant::now(),
                                manual,
                            };
                        }
                        Ok(updater::CheckOutcome::ManagedByStore) => {
                            self.update_phase = UpdatePhase::ManagedByStore;
                        }
                        Err(message) => {
                            self.update_phase = UpdatePhase::Error {
                                message,
                                manual,
                                at: Instant::now(),
                            };
                        }
                    }
                }
                UpdateWorkerEvent::InstallFinished { version, result } => match result {
                    Ok(()) => self.update_phase = UpdatePhase::Installing(version),
                    Err(message) => {
                        self.update_phase = UpdatePhase::Error {
                            message,
                            manual: true,
                            at: Instant::now(),
                        };
                    }
                },
            }
        }
    }

    fn toggle_live_dubbing(&mut self) {
        self.history_limit = 24;
        self.dubbing_active = !self.dubbing_active;
        save_dubbing_setting(self.dubbing_active);
        #[cfg(windows)]
        {
            if self.dubbing_active {
                spawn_dubbing_models_sync();
            }
            engines::DUB_ENGINE.set_active(self.dubbing_active);
        }
        if self.dubbing_active {
            self.active_tab = MainTab::LiveDubbing;
        }
    }

    #[allow(dead_code)]
    fn show_tabs(&mut self, ui: &mut egui::Ui) {
        let tab_width = (ui.available_width() - 8.0) / 2.0;
        let oled = self.oled_mode;
        ui.horizontal(|ui| {
            // Volume Tab
            let vol_active = self.active_tab == MainTab::Volume;
            let vol_btn = egui::Button::new(
                RichText::new("Volume & Equalizer")
                    .size(12.5)
                    .strong()
                    .color(if vol_active { GOLD_BRIGHT } else { MUTED }),
            )
            .min_size(Vec2::new(tab_width, 34.0))
            .fill(if vol_active {
                theme_colors(oled).1
            } else {
                Color32::from_rgb(11, 12, 16)
            })
            .stroke(Stroke::new(
                if vol_active { 1.5_f32 } else { 1.0_f32 },
                if vol_active {
                    GOLD
                } else {
                    theme_colors(oled).2
                },
            ))
            .corner_radius(egui::CornerRadius::same(10));

            if ui.add(vol_btn).clicked() {
                self.active_tab = MainTab::Volume;
            }

            // Live Dubbing Tab
            let dub_selected = self.active_tab == MainTab::LiveDubbing;
            let dub_dot = if self.dubbing_active { " ●" } else { "" };
            let dub_text_color = if self.dubbing_active {
                Color32::from_rgb(76, 217, 100)
            } else if dub_selected {
                GOLD_BRIGHT
            } else {
                MUTED
            };

            let dub_label = format!("Dubbing{dub_dot}");
            let dub_btn = egui::Button::new(
                RichText::new(dub_label)
                    .size(12.5)
                    .strong()
                    .color(dub_text_color),
            )
            .min_size(Vec2::new(tab_width, 34.0))
            .fill(if dub_selected {
                theme_colors(oled).1
            } else {
                Color32::from_rgb(11, 12, 16)
            })
            .stroke(Stroke::new(
                if self.dubbing_active || dub_selected {
                    1.5_f32
                } else {
                    1.0_f32
                },
                if self.dubbing_active {
                    Color32::from_rgb(76, 217, 100)
                } else if dub_selected {
                    GOLD
                } else {
                    theme_colors(oled).2
                },
            ))
            .corner_radius(egui::CornerRadius::same(10));

            if ui.add(dub_btn).clicked() {
                self.active_tab = MainTab::LiveDubbing;
            }
        });
    }

    fn show_live_dubbing_card(&mut self, ui: &mut egui::Ui, card_width: f32) {
        #[cfg(windows)]
        let (live_state, more_history) = dubbing::live_preview(self.history_limit);
        #[cfg(not(windows))]
        let more_history = false;
        #[cfg(not(windows))]
        let live_state = LiveDubbingState::default();

        let oled = self.oled_mode;
        let inner_w = card_width - 28.0;
        let preview_size = control_preview_size(inner_w);
        let row_height = CONTROL_PREVIEW_HEIGHT;

        egui::Frame::new()
            .fill(theme_colors(oled).1)
            .stroke(Stroke::new(
                1.0_f32,
                if self.dubbing_active {
                    theme_colors(oled).2
                } else {
                    theme_colors(oled).2.gamma_multiply(0.6)
                },
            ))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 6))
            .show(ui, |ui| {
                if !self.dubbing_active {
                    ui.disable();
                }
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_width(inner_w);
                ui.set_min_height(row_height);
                ui.set_max_height(row_height);
                let gap = 8.0_f32;
                let left_w = preview_size.x;
                let right_w = inner_w - left_w - gap;

                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, row_height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.spacing_mut().interact_size.y = 22.0;
                        ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);

                        let indicator_color = if self.dubbing_active {
                            Color32::from_rgb(76, 217, 100)
                        } else {
                            MUTED
                        };

                        let timer_str = if self.dubbing_active {
                            if let Some(st) = live_state.start_time {
                                let dur = st.elapsed().as_secs();
                                format!("{:02}:{:02}", dur / 60, dur % 60)
                            } else {
                                "00:00".to_string()
                            }
                        } else {
                            "00:00".to_string()
                        };

                        let error = live_state.error.as_deref();
                        let status = match (self.dubbing_active, error) {
                            (_, Some(_)) => "Error",
                            (false, None) => "Stopped",
                            (true, None) if live_state.state.is_empty() => "Active",
                            (true, None) => &live_state.state,
                        };

                        // Column 1: Live Status & Transcription unified in a single window
                        let (box_rect, _) = ui.allocate_exact_size(
                            preview_size,
                            egui::Sense::hover(),
                        );
                        ui.painter().rect(
                            box_rect,
                            egui::CornerRadius::same(6),
                            theme_colors(oled).0,
                            Stroke::new(1.0_f32, theme_colors(oled).2),
                            egui::StrokeKind::Inside,
                        );
                        let mut box_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt("dubbing_box")
                                .max_rect(box_rect.shrink2(Vec2::new(8.0, 4.0)))
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        box_ui.set_clip_rect(ui.clip_rect().intersect(box_rect));
                        if !self.dubbing_active {
                            box_ui.disable();
                        }

                        let inner_box_w = box_rect.width() - 16.0;
                        box_ui.allocate_ui_with_layout(
                            Vec2::new(inner_box_w, 20.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.menu_button(
                                                RichText::new("Save").size(9.0).strong().color(GOLD),
                                                |ui| {
                                                    ui.set_min_width(140.0);
                                                    for (label, format) in [
                                                        ("📄 Plain Text (.txt)", "txt"),
                                                        ("📕 PDF Document (.pdf)", "pdf"),
                                                        ("📝 Word Document (.rtf)", "rtf"),
                                                        ("🌐 Web Document (.html)", "html"),
                                                    ] {
                                                        if ui.button(label).clicked() {
                                                            save_transcript_action(format);
                                                            ui.close();
                                                        }
                                                    }
                                                },
                                            );
                                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                ui.label(RichText::new("●").size(8.0).color(indicator_color));
                                                ui.label(RichText::new(&timer_str).size(10.5).strong()
                                                    .color(if self.dubbing_active { GOLD_BRIGHT } else { MUTED }));
                                                ui.add(egui::Label::new(
                                                    RichText::new(status).size(10.0).strong().color(if error.is_some() {
                                                        WARNING
                                                    } else if self.dubbing_active {
                                                        Color32::from_rgb(220, 224, 235)
                                                    } else {
                                                        MUTED
                                                    }),
                                                ).truncate()).on_hover_text(error.unwrap_or(status));
                                            });
                                        });

                                        ui.add_space(2.0);

                                        // Live text transcription & translation inside the same window
                                        let avail_h = (box_rect.bottom() - 4.0 - box_ui.cursor().top()).max(20.0);
                                        egui::ScrollArea::vertical()
                                            .id_salt("dubbing_live_text")
                                            .auto_shrink([false, false])
                                            .min_scrolled_height(avail_h)
                                            .max_height(avail_h)
                                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                                            .stick_to_bottom(true)
                                            .show(&mut box_ui, |ui| {
                                                if let Some(error) = error {
                                                    ui.add(egui::Label::new(
                                                        RichText::new(error).size(10.0).color(WARNING),
                                                    ).wrap());
                                                }
                                                if more_history && ui.small_button("Show previous lines").clicked() {
                                                    self.history_limit = (self.history_limit + 24).min(1000);
                                                }
                                                for (heard, translated) in &live_state.history {
                                                    show_dubbing_lines(ui, heard, translated);
                                                    ui.add_space(2.0);
                                                }
                                                if live_state.history.is_empty() || live_state.translated.is_empty() {
                                                    show_dubbing_lines(ui, &live_state.heard, &live_state.translated);
                                                }
                                                if error.is_none() && live_state.history.is_empty() && live_state.heard.is_empty() {
                                                    let hint = if self.dubbing_active {
                                                        "Listening for speech…"
                                                    } else {
                                                        "Turn on Dubbing to start."
                                                    };
                                                    ui.add(egui::Label::new(
                                                        RichText::new(hint).size(9.5).color(MUTED),
                                                    ).wrap());
                                                }
                                            });

                        // Column 2: Controls & Sliders on the right side
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, row_height),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let sliders_w = 78.0_f32;
                                let controls_w = (right_w - sliders_w - 6.0).max(70.0);

                                // Sub-column A: Target language and voice mode selectors, centered and equal width.
                                ui.allocate_ui_with_layout(
                                    Vec2::new(controls_w, row_height),
                                    egui::Layout::top_down(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(controls_w);
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        let selector_h = 22.0_f32;
                                        let gap_y = 8.0_f32;
                                        let top_pad = ((row_height
                                            - (selector_h * 3.0 + gap_y * 2.0))
                                            * 0.5)
                                            .max(0.0);
                                        ui.add_space(top_pad);

                                        let mut current_source = self.source_language.clone();
                                        let (source_display, source_full) = TARGET_LANGUAGES
                                            .iter()
                                            .find(|(code, _, _)| *code == current_source)
                                            .map(|(_, display_name, full)| (*display_name, *full))
                                            .unwrap_or(("Auto", "Auto-detect spoken language"));
                                        ui.scope(|ui| {
                                            compact_control_visuals(ui, oled);
                                            ui.spacing_mut().interact_size.y = selector_h;
                                            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
                                            ui.visuals_mut().selection.bg_fill =
                                                Color32::from_rgb(38, 36, 26);
                                            ui.visuals_mut().selection.stroke =
                                                Stroke::new(1.0_f32, GOLD);

                                            egui::ComboBox::from_id_salt("live_dubbing_source_lang")
                                                .selected_text(
                                                    RichText::new(source_display)
                                                        .size(9.5)
                                                        .color(GOLD_BRIGHT),
                                                )
                                                .width(controls_w - 2.0)
                                                .height(260.0)
                                                .show_ui(ui, |ui| {
                                                    if ui
                                                        .selectable_label(
                                                            current_source == SOURCE_LANGUAGE_AUTO,
                                                            "Auto",
                                                        )
                                                        .on_hover_text("Auto-detect spoken language")
                                                        .clicked()
                                                    {
                                                        current_source = SOURCE_LANGUAGE_AUTO.to_owned();
                                                    }
                                                    for (code, display_name, full_country) in TARGET_LANGUAGES {
                                                        let lbl = ui
                                                            .selectable_label(current_source == code, display_name)
                                                            .on_hover_text(full_country);
                                                        if lbl.clicked() {
                                                            current_source = code.to_string();
                                                        }
                                                    }
                                                })
                                                .response
                                                .on_hover_text(format!(
                                                    "Source (Spoken) Language: {source_full}"
                                                ));
                                        });
                                        if current_source != self.source_language {
                                            self.source_language = current_source;
                                            #[cfg(windows)]
                                            {
                                                save_source_language(&self.source_language);
                                                let cfg = &mut self.translation_settings;
                                                if cfg.provider == dubbing::TranslationProvider::Local {
                                                    let src = (self.source_language != SOURCE_LANGUAGE_AUTO).then_some(self.source_language.as_str());
                                                    cfg.smart.apply(&mut cfg.local, src, &self.target_language);
                                                }
                                                self.translator_settings_status = None;
                                            }
                                        }

                                        ui.add_space(gap_y);

                                        let mut current_lang = self.target_language.clone();
                                        let (selected_display, selected_full) = TARGET_LANGUAGES
                                            .iter()
                                            .find(|(code, _, _)| *code == current_lang)
                                            .map(|(_, display_name, full)| (*display_name, *full))
                                            .unwrap_or(("English", "English • United States"));

                                        ui.scope(|ui| {
                                            compact_control_visuals(ui, oled);
                                            ui.spacing_mut().interact_size.y = selector_h;
                                            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
                                            ui.visuals_mut().selection.bg_fill =
                                                Color32::from_rgb(38, 36, 26);
                                            ui.visuals_mut().selection.stroke =
                                                Stroke::new(1.0_f32, GOLD);

                                            egui::ComboBox::from_id_salt("live_dubbing_target_lang")
                                                .selected_text(
                                                    RichText::new(selected_display)
                                                        .size(9.5)
                                                        .color(GOLD_BRIGHT),
                                                )
                                                .width(controls_w - 2.0)
                                                .height(260.0)
                                                .show_ui(ui, |ui| {
                                                    for (code, display_name, full_country) in TARGET_LANGUAGES {
                                                        let lbl = ui
                                                            .selectable_label(current_lang == code, display_name)
                                                            .on_hover_text(full_country);
                                                        if lbl.clicked() {
                                                            current_lang = code.to_string();
                                                        }
                                                    }
                                                })
                                                .response
                                                .on_hover_text(format!(
                                                    "Target Dubbing Language: {selected_full}"
                                                ));
                                        });

                                        if current_lang != self.target_language {
                                            self.target_language = current_lang;
                                            #[cfg(windows)]
                                            {
                                                save_target_language(&self.target_language);
                                                let cfg = &mut self.translation_settings;
                                                if cfg.provider == dubbing::TranslationProvider::Local {
                                                    let src = (self.source_language != SOURCE_LANGUAGE_AUTO).then_some(self.source_language.as_str());
                                                    cfg.smart.apply(&mut cfg.local, src, &self.target_language);
                                                }
                                                self.translator_settings_status = None;
                                            }
                                        }

                                        ui.add_space(gap_y);

                                        if dubbing_voice_selector(ui, controls_w, oled, &mut self.voice_mode) {
                                            #[cfg(windows)]
                                            dubbing::save_voice_mode(self.voice_mode);
                                        }
                                    },
                                );

                                // Sub-column B: Sliders (Original sound ducking & Speed)
                                ui.allocate_ui_with_layout(
                                    Vec2::new(sliders_w, row_height),
                                    egui::Layout::top_down(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(10.0);
                                        ui.columns(2, |columns| {
                                            columns[0].vertical_centered(|ui| {
                                                ui.spacing_mut().item_spacing.y = 0.0;
                                                if show_vertical_slider(
                                                    ui,
                                                    &mut self.mask_percent,
                                                    "Duck",
                                                    VerticalSliderKind::Percent100,
                                                    Some("Duck lowers the original audio during dubbed speech. Auto uses 100%. Double-click for Auto."),
                                                ) {
                                                    #[cfg(windows)]
                                                    dubbing::save_mask_percent(self.mask_percent);
                                                }
                                            });
                                            columns[1].vertical_centered(|ui| {
                                                ui.spacing_mut().item_spacing.y = 0.0;
                                                if show_vertical_slider(
                                                    ui,
                                                    &mut self.speech_speed_percent,
                                                    "Speed",
                                                    VerticalSliderKind::Speed,
                                                    Some("Set speech speed from 0.75× to 2.00×. Auto speeds up to 1.28× when speech falls behind. Double-click for Auto."),
                                                ) {
                                                    #[cfg(windows)]
                                                    dubbing::save_speech_speed_percent(self.speech_speed_percent);
                                                }
                                            });
                                        });
                                    },
                                );
                            },
                        );
                    },
                );
            });
    }

    #[cfg(windows)]
    fn render_general_settings(&mut self, ui: &mut egui::Ui) {
        ui.columns(4, |columns| {
            columns[0].vertical_centered(|ui| {
                let sw = feature_switch(ui, "Startup", self.launch_on_startup);
                if sw.clicked() || sw.changed() {
                    let enabled = !self.launch_on_startup;
                    if startup::set_enabled(enabled).is_ok() {
                        self.launch_on_startup = enabled;
                    }
                }
            });
            columns[1].vertical_centered(|ui| {
                let sw = feature_switch(ui, "Engine", self.routing_enabled)
                    .on_hover_text("Use the Volume Tools audio engine and virtual output");
                if sw.clicked() || sw.changed() {
                    self.set_routing_enabled(!self.routing_enabled);
                }
            });
            columns[2].vertical_centered(|ui| {
                let sw = feature_switch(ui, "Amp", self.amp_enabled).on_hover_text(AMP_TOOLTIP);
                if sw.clicked() || sw.changed() {
                    self.set_amp_enabled(!self.amp_enabled);
                }
            });
            columns[3].vertical_centered(|ui| {
                #[cfg(not(feature = "store"))]
                if matches!(self.update_phase, UpdatePhase::ManagedByStore) {
                    ui.add_enabled(false, egui::Button::new("Update · Store"));
                } else if feature_switch(ui, "Update", self.automatic_updates_enabled)
                    .on_hover_text(
                        "Update the app and download the listed dubbing models and saved selections (several GB)",
                    )
                    .clicked()
                {
                    let enabled = !self.automatic_updates_enabled;
                    if save_app_switch("AutomaticUpdates", enabled).is_ok() {
                        self.automatic_updates_enabled = enabled;
                        self.last_update_check = Instant::now();
                        dubbing::models::pause(!enabled);
                        self.update_phase = if enabled {
                            spawn_resource_sync(self.routing_enabled, true);
                            spawn_update_check(
                                ui.ctx().clone(),
                                self.update_tx.clone(),
                                false,
                                true,
                            );
                            UpdatePhase::Checking {
                                auto_install: true,
                                manual: false,
                            }
                        } else {
                            UpdatePhase::Disabled
                        };
                    }
                }
                #[cfg(feature = "store")]
                ui.add_enabled(false, egui::Button::new("Update · Store"));
            });
        });
    }

    #[cfg(windows)]
    fn render_feature_switches(&mut self, ui: &mut egui::Ui) {
        ui.columns(4, |columns| {
            columns[0].vertical_centered(|ui| {
                let sw = feature_switch(ui, "Volume", self.volume_card_enabled);
                if sw.clicked() || sw.changed() {
                    let enabled = !self.volume_card_enabled;
                    if save_app_switch("VolumeFeatureEnabled", enabled).is_ok() {
                        self.volume_card_enabled = enabled;
                        if enabled && !self.routing_enabled {
                            self.set_routing_enabled(true);
                        } else if let Some(controller) = &self.hotkey_controller {
                            controller.set_volume_key_capture(self.routing_enabled && enabled);
                        }
                        if !enabled {
                            self.saved_boost_volume = self.volume_percent;
                            self.queue_volume_request(VolumeRequest::Toggle { restore: None });
                        } else if self.saved_boost_volume > 100 && self.volume_percent >= 100 {
                            self.queue_volume_request(VolumeRequest::Toggle {
                                restore: Some(self.saved_boost_volume),
                            });
                        }
                    }
                }
            });
            columns[1].vertical_centered(|ui| {
                let spatial_active = self.routing_enabled && self.sound_3d_enabled;
                let spatial = feature_switch(ui, "3D Sound", spatial_active)
                    .on_hover_text("Toggle spatial processing while keeping your stage, room, motion and headphone profile.");
                if spatial.clicked() || spatial.changed() {
                    if spatial_active {
                        self.sound_3d_enabled = false;
                        save_sound_3d_setting(false);
                        self.apply_eq();
                        self.apply_stage_params();
                    } else {
                        self.activate_3d_selection(false);
                        self.apply_custom_3d_profile();
                    }
                }
            });
            columns[2].vertical_centered(|ui| {
                let sw = feature_switch(ui, "Dubbing", self.dubbing_active);
                if sw.clicked() || sw.changed() {
                    self.toggle_live_dubbing();
                }
            });
            columns[3].vertical_centered(|ui| {
                let sw = feature_switch(ui, "Equalizer", self.eq_enabled);
                if sw.clicked() || sw.changed() {
                    self.eq_enabled = !self.eq_enabled;
                    self.apply_eq();
                }
            });
        });
    }

    #[cfg(windows)]
    fn render_display_settings(&mut self, ui: &mut egui::Ui) {
        let active_profile = self.system_engine.display.active_profile();
        let is_enabled = self.system_engine.display.is_enabled();
        let is_oled = self.system_engine.display.is_oled();
        let context = ui.ctx().clone();

        ui.add_space(1.0);
        let column_width=(ui.available_width()-2.*ui.spacing().item_spacing.x)/3.;
        ui.columns(3, |columns| {
            for (index, oled, label) in [(0, false, "Normal"), (2, true, "HDR")] {
                columns[index].vertical_centered(|ui| {
                    let active = is_enabled && is_oled == oled;
                    let selected_profile = if active { active_profile } else { 1 };
                    let title = display_color::COLOR_PROFILES
                        .get(selected_profile)
                        .map_or("Vivid Boost", |profile| profile.name);
                    ui.label(RichText::new(label).size(11.5).strong().color(MUTED));
                    centered_settings_combo(
                        ui,
                        egui::ComboBox::from_id_salt(("settings_display_profile", oled))
                            .truncate()
                            .selected_text(RichText::new(title).size(11.0).color(if active {
                                GOLD_BRIGHT
                            } else {
                                Color32::WHITE
                            })),
                        column_width,
                        |ui| {
                            for profile in display_color::COLOR_PROFILES
                                .iter()
                                .filter(|profile| profile.id != 0)
                            {
                                if ui
                                    .selectable_label(selected_profile == profile.id, profile.name)
                                    .on_hover_text(profile.desc)
                                    .clicked()
                                {
                                    self.display_color_error = self
                                        .system_engine
                                        .display
                                        .set_profile(profile.id, oled)
                                        .err();
                                }
                            }
                        },
                    );
                });
            }
            let intensity = columns[1].vertical_centered(|ui| {
                ui.label(
                    RichText::new("Intensity limit")
                        .size(11.5)
                        .strong()
                        .color(MUTED),
                );
                let previous = self.system_engine.display.intensity_limit();
                let mut selected = previous;
                centered_settings_combo(
                    ui,
                    egui::ComboBox::from_id_salt("settings_display_intensity")
                        .selected_text(format!("{selected}%")),
                    column_width,
                    |ui| {
                        for percent in display_color::INTENSITY_PRESETS {
                            ui.selectable_value(&mut selected, percent, format!("{percent}%"));
                        }
                    },
                );
                if selected != previous {
                    self.display_color_error = self
                        .system_engine
                        .display
                        .set_intensity_limit(selected)
                        .err();
                    ui.ctx().request_repaint();
                }
            });
            if intensity.response.contains_pointer() {
                let wheel = context.input_mut(|input| {
                    let wheel = input.raw_scroll_delta.y;
                    if wheel.abs() > 0.1 {
                        input.smooth_scroll_delta.y = 0.0;
                    }
                    wheel
                });
                if wheel.abs() > 0.1 {
                    let step = display_color::INTENSITY_SCROLL_STEP;
                    self.adjust_display_color_intensity(
                        &context,
                        if wheel > 0.0 { step } else { -step },
                    );
                }
            }
        });
    }

    #[cfg(windows)]
    fn render_wallpaper_settings(&mut self, ui: &mut egui::Ui) {
        fn add_field(
            ui: &mut egui::Ui,
            value: &mut String,
            hint: &str,
            secret: bool,
            focus: bool,
        ) -> bool {
            ui.horizontal(|ui| {
                let button_width = 42.0;
                let field_width = ui.available_width() - button_width - ui.spacing().item_spacing.x;
                let field = ui.add_sized(
                    [field_width, 22.0],
                    egui::TextEdit::singleline(value)
                        .hint_text(hint)
                        .password(secret)
                        .desired_width(field_width),
                );
                if focus {
                    field.request_focus();
                }
                paste_menu(&field, value);
                ui.add_sized([button_width, 22.0], egui::Button::new("Add"))
                    .clicked()
                    || (field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
            })
            .inner
        }

        fn media_time(seconds: f64) -> String {
            let total = seconds.max(0.0).round() as u64;
            let hours = total / 3600;
            let minutes = (total % 3600) / 60;
            let seconds = total % 60;
            if hours > 0 {
                format!("{hours}:{minutes:02}:{seconds:02}")
            } else {
                format!("{minutes}:{seconds:02}")
            }
        }

        ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.5);
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Wallpaper").size(12.0).strong());
        });

        let controller = &self.system_engine.wallpaper;
        let panel_width = ui.available_width() - ui.spacing().item_spacing.x;
        let left_width = (panel_width * 0.44).round();
        let right_width = panel_width - left_width;
        let column_layout = egui::Layout::top_down(egui::Align::Min);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(left_width, 0.0), column_layout, |ui| {
                ui.columns(2, |columns| {
                    for (column, live) in columns.iter_mut().zip([true, false]) {
                        column.vertical_centered(|ui| {
                            let active = controller.is_enabled() && controller.is_live_mode() == live;
                            let name = if live { "Live" } else { "Static" };
                            if ui.add_sized(
                                [ui.available_width(), 24.0],
                                egui::Button::selectable(active, RichText::new(name).strong()),
                            ).clicked() {
                                if active {
                                    controller.set_enabled(false);
                                } else {
                                    controller.set_live_mode(live);
                                    if !live {
                                        controller.set_enabled(true);
                                    }
                                }
                            }
                        });
                    }
                });

                let live = controller.is_live_mode();
                let provider = if live {
                    controller.live_provider()
                } else {
                    controller.static_provider()
                };
                let provider_name = wallpaper::wallpaper_provider_name(live, provider);
                let width = ui.available_width();
                ui.add_space(5.0);
                egui::ComboBox::from_id_salt(("wallpaper_provider", live))
                    .selected_text(provider_name)
                    .truncate()
                    .width(width)
                    .show_ui(ui, |ui| {
                        for choice in wallpaper::wallpaper_menu(live) {
                            let id = choice.id();
                            if ui.selectable_label(provider == id, choice.label(live)).clicked() {
                                if let Err(error) = controller.set_provider(live, id) {
                                    controller.set_error(error);
                                }
                            }
                        }
                    });

                ui.add_space(4.0);
                let category = controller.category(live);
                let provider = if live {
                    controller.live_provider()
                } else {
                    controller.static_provider()
                };
                let categories = wallpaper::wallpaper_category_choices(live, provider, ui.ctx());
                let category_name = categories
                    .iter()
                    .find(|(id, _)| *id == category)
                    .map_or_else(
                        || wallpaper::wallpaper_category_name(live, provider, category),
                        |(_, name)| name.as_str(),
                    );
                egui::ComboBox::from_id_salt(("wallpaper_category", live))
                    .selected_text(category_name)
                    .truncate()
                    .width(width)
                    .height(280.0)
                    .show_ui(ui, |ui| {
                        for (id, name) in categories {
                            if ui.selectable_label(category == id, name).clicked()
                                && let Err(error) = controller.set_category(live, id)
                            {
                                controller.set_error(error);
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.label(RichText::new("PLAYBACK").size(9.0).strong().color(MUTED));
                ui.horizontal(|ui| {
                    let loop_active = if live { controller.live_repeat() } else { controller.static_loop() };
                    let button_width = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
                    let size = [button_width, 24.0];
                    if ui.add_sized(size, egui::Button::new("Back")).clicked() {
                        controller.previous_wallpaper(live);
                    }
                    let loop_label = if live { "Repeat" } else { "Rotate" };
                    if ui.add_sized(size, egui::Button::selectable(loop_active, loop_label)).clicked() {
                        if live {
                            controller.set_live_repeat(!loop_active);
                        } else {
                            controller.set_static_loop(!loop_active);
                        }
                    }
                    if ui.add_sized(size, egui::Button::new("Next")).clicked() {
                        controller.next_wallpaper(live);
                    }
                });
                if live && controller.is_enabled() {
                    let status = controller.get_status();
                    let duration = status.playback_duration_secs.max(0.0);
                    let mut position = status
                        .playback_position_secs
                        .clamp(0.0, duration.max(0.001));
                    let timeline = ui.add_enabled(
                        status.playback_seekable,
                        egui::Slider::new(&mut position, 0.0..=duration.max(0.001))
                            .show_value(false)
                            .text(""),
                    );
                    if timeline.changed() && status.playback_seekable {
                        controller.seek_live_playback(position);
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(media_time(status.playback_position_secs))
                                .size(9.0)
                                .color(MUTED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(media_time(duration)).size(9.0).color(MUTED));
                            let state = if status.playback_seekable {
                                if status.playback_paused { "Paused" } else { "Playing" }
                            } else {
                                "Waiting for video"
                            };
                            ui.label(RichText::new(state).size(9.0).color(MUTED));
                        });
                    });
                    request_repaint_after_if_visible(ui.ctx(), Duration::from_millis(500));
                }
            });

            ui.allocate_ui_with_layout(Vec2::new(right_width, 0.0), column_layout, |ui| {
                ui.label(RichText::new("MEDIA & TIMING").size(9.0).strong().color(MUTED));
                if add_field(ui, &mut self.live_url_input, "Image, video or live URL", false, false) {
                    match controller.apply_media_url(&self.live_url_input) {
                        Ok(()) => self.live_url_input.clear(),
                        Err(error) => controller.set_error(error),
                    }
                }
                if add_field(ui, &mut self.api_input, "API key", true, false) {
                    match controller.set_pixabay_api_key(&self.api_input) {
                        Ok(()) => controller.set_error("API key saved".to_string()),
                        Err(error) => controller.set_error(error),
                    }
                }

                ui.horizontal_top(|ui| {
                    let sliders_width = 122.0;
                    let buttons_width = ui.available_width() - sliders_width - ui.spacing().item_spacing.x;
                    ui.allocate_ui_with_layout(Vec2::new(buttons_width, 0.0), column_layout, |ui| {
                        ui.set_min_width(buttons_width);
                        let previous_layout = controller.layout();
                        let mut layout = previous_layout;
                        egui::ComboBox::from_id_salt("wallpaper_layout")
                            .selected_text(layout.label())
                            .width(buttons_width)
                            .show_ui(ui, |ui| {
                                for option in wallpaper::WallpaperLayout::ALL {
                                    ui.selectable_value(&mut layout, option, option.label());
                                }
                            });
                        if layout != previous_layout
                            && let Err(error) = controller.set_layout(layout)
                        {
                            controller.set_error(error);
                        }
                        let live = controller.is_live_mode();
                        let provider = if live { controller.live_provider() } else { controller.static_provider() };
                        let category = controller.category(live) as usize;
                        let sort = controller.wallpaper_sort();
                        egui::ComboBox::from_id_salt("wallpaper_sort")
                            .selected_text(sort.label())
                            .truncate()
                            .width(buttons_width)
                            .show_ui(ui, |ui| {
                                for option in wallpaper::WallpaperSort::ALL {
                                    let supported = option.supported(live, provider, category);
                                    if ui.add_enabled(supported, egui::Button::selectable(sort == option, option.label()))
                                        .on_disabled_hover_text("Unavailable from this source").clicked()
                                        && let Err(error) = controller.set_wallpaper_sort(option)
                                    {
                                        controller.set_error(error);
                                    }
                                }
                            });
                        ui.horizontal(|ui| {
                            if ui.button("Play").clicked()
                                && let Some(files) = pick_media_files(find_main_window(true).unwrap_or_default())
                            {
                                match controller.set_selected_files(files) {
                                    Ok(()) => controller.play_selected_files(),
                                    Err(error) => controller.set_error(error),
                                }
                            }
                            if ui.button("Folder").clicked() {
                                let _ = std::process::Command::new("explorer")
                                    .arg(wallpaper::get_app_data_dir()).spawn();
                            }
                        });

                        if controller.selected_file_count() > 0 {
                            ui.menu_button("Playlist", |ui| {
                                egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                                    for (index, path) in controller.selected_files().iter().enumerate() {
                                        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                                        ui.label(format!("{}. {name}", index + 1));
                                    }
                                });
                            });
                        }
                    });

                    ui.allocate_ui_with_layout(
                        Vec2::new(sliders_width, 0.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            let live = controller.is_live_mode();
                            let unit = &mut self.wallpaper_interval_units[usize::from(live)];
                            let previous_unit = *unit;
                            let mut duration = controller.wallpaper_interval_mins(live) / previous_unit.factor_mins();
                            let time_tip = if live {
                                "Advance when the video ends or this time is reached. Set to 0 to use the video end only."
                            } else {
                                "Time between static wallpapers. Set to 0 to stop cycling."
                            };
                            let mut volume = controller.live_volume();
                            let time_changed = ui.columns(2, |columns| {
                                let time_changed = columns[0].vertical_centered(|ui| {
                                    show_vertical_slider(
                                        ui,
                                        &mut duration,
                                        "Time",
                                        VerticalSliderKind::Duration(previous_unit.suffix()),
                                        Some(time_tip),
                                    )
                                }).inner;
                                columns[1].vertical_centered(|ui| {
                                    if show_vertical_slider(ui, &mut volume, "Volume", VerticalSliderKind::Volume, Some("Live wallpaper volume.")) {
                                        controller.set_live_volume(volume);
                                    }
                                });
                                time_changed
                            });

                            egui::ComboBox::from_id_salt(("settings_wallpaper_unit", live))
                                .selected_text(unit.label())
                                .width(sliders_width)
                                .show_ui(ui, |ui| {
                                    for option in WallpaperIntervalUnit::ALL {
                                        ui.selectable_value(unit, option, option.label());
                                    }
                                });
                            if time_changed || previous_unit != *unit {
                                controller.set_wallpaper_interval_mins(live, duration.min(100) * unit.factor_mins());
                            }
                        },
                    );
                });
            });
        });

        if let Some(message) = controller.get_status().error {
            ui.add(egui::Label::new(RichText::new(&message).size(11.0).color(WARNING)).truncate())
                .on_hover_text(message);
        }
    }

    #[cfg(windows)]
    fn render_dubbing_settings(&mut self, ui: &mut egui::Ui) {
        render_dubbing_settings_body(
            ui,
            &mut self.translation_settings,
            &mut self.translation_model_list,
            &mut self.translator_settings_status,
            &mut self.source_language,
            &mut self.target_language,
        );
    }

    #[cfg(windows)]
    fn render_display_dubbing_settings(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Display & Dubbing").size(12.0).strong());
            ui.label(RichText::new("BETA").size(10.0).strong().color(GOLD_BRIGHT));
        });
        self.render_display_settings(ui);
        ui.add(egui::Separator::default().spacing(8.0));
        self.render_dubbing_settings(ui);
    }

    #[cfg(windows)]
    fn render_direct_drive_settings(&mut self, ui: &mut egui::Ui) {
        let mut amp_enabled = self.amp_enabled;
        let mut clean = self.audiophile_settings.clean_output();
        render_amp_settings_body(
            ui,
            self.direct_drive_telemetry.unwrap_or_default(),
            self.volume_percent,
            &mut amp_enabled,
            &mut clean,
        );
        if amp_enabled != self.amp_enabled {
            self.set_amp_enabled(amp_enabled);
        }
        if clean != self.audiophile_settings.clean_output()
            && save_app_switch(CLEAN_OUTPUT_VALUE, clean).is_ok()
        {
            self.overload_history = OverloadHistory::default();
            self.apply_audiophile_settings(clean);
        }
    }

    #[cfg(windows)]
    fn show_settings_cards(&mut self, ui: &mut egui::Ui, card_width: f32) {
        ui.scope(|ui| {
            for (height, render) in [
                (
                    40.0,
                    Self::render_general_settings as fn(&mut Self, &mut egui::Ui),
                ),
                (
                    DISPLAY_DUBBING_CARD_HEIGHT,
                    Self::render_display_dubbing_settings,
                ),
                (
                    WALLPAPER_SETTINGS_CARD_HEIGHT,
                    Self::render_wallpaper_settings,
                ),
                (AMP_SETTINGS_CARD_HEIGHT, Self::render_direct_drive_settings),
            ] {
                ui.vertical_centered(|ui| {
                    ui.scope(|ui| {
                        if height > 40.0 {
                            compact_control_visuals(ui, self.oled_mode);
                        }
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
                        self.show_fixed_card(ui, card_width, height, render);
                    });
                });
                ui.add_space(4.0);
            }
        });
    }

    #[cfg(windows)]
    fn show_fixed_card(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        height: f32,
        render: fn(&mut Self, &mut egui::Ui),
    ) {
        let card_w = APP_CARD_WIDTH.min(width);
        let inner_width = (card_w - 30.0).max(1.0);
        let inner_height = (height - 16.0).max(1.0);
        egui::Frame::new()
            .fill(theme_colors(self.oled_mode).1)
            .stroke(Stroke::new(1.0_f32, theme_colors(self.oled_mode).2))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 7))
            .show(ui, |ui| {
                ui.set_min_width(inner_width);
                ui.set_max_width(inner_width);
                ui.set_width(inner_width);
                ui.set_min_height(inner_height);
                ui.set_max_height(inner_height);
                render(self, ui);
            });
    }

    fn show_volume_card(&mut self, ui: &mut egui::Ui, card_width: f32) {
        let inner_w = card_width - 28.0;
        egui::Frame::new()
            .fill(theme_colors(self.oled_mode).1)
            .stroke(Stroke::new(
                1.0_f32,
                if self.volume_card_enabled {
                    theme_colors(self.oled_mode).2
                } else {
                    theme_colors(self.oled_mode).2.gamma_multiply(0.6)
                },
            ))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                if !self.volume_card_enabled {
                    ui.disable();
                }
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_width(inner_w);
                ui.set_min_height(176.0);
                ui.set_max_height(176.0);

                let row_width = ui.available_width();
                ui.allocate_ui_with_layout(
                    Vec2::new(row_width, 92.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let row_rect = ui.max_rect();

                        // Keep the percent sign on the left.
                        ui.label(RichText::new("%").size(24.0).strong().color(GOLD));
                        ui.add_space(2.0);

                        let value = ui
                            .allocate_ui_with_layout(
                                Vec2::new(116.0, 92.0),
                                egui::Layout::top_down(egui::Align::Center),
                                |ui| {
                                    ui.add_space(18.0);
                                    ui.add_sized(
                                        [116.0, 56.0],
                                        egui::TextEdit::singleline(&mut self.volume_input)
                                            .horizontal_align(egui::Align::Center)
                                            .font(egui::FontId::proportional(54.0))
                                            .margin(egui::Margin::ZERO)
                                            .char_limit(4)
                                            .text_color(if self.volume_input_invalid {
                                                WARNING
                                            } else {
                                                GOLD_BRIGHT
                                            })
                                            .background_color(Color32::TRANSPARENT)
                                            .frame(false),
                                    )
                                },
                            )
                            .inner;

                        self.volume_input_focused = value.has_focus();
                        if value.changed() {
                            self.volume_input_invalid = false;
                        }

                        let (enter_pressed, escape_pressed) = ui.input(|events| {
                            (
                                events.key_pressed(egui::Key::Enter),
                                events.key_pressed(egui::Key::Escape),
                            )
                        });
                        // Apply only a committed value, never intermediate keystrokes.
                        if value.has_focus() && escape_pressed {
                            self.volume_input = self.volume_percent.to_string();
                            self.volume_input_invalid = false;
                            value.surrender_focus();
                        } else if value.has_focus() && enter_pressed {
                            self.commit_volume_input();
                            value.surrender_focus();
                        } else if value.lost_focus() {
                            self.commit_volume_input();
                        }

                        let warning_rect = warning_box_rect(row_rect, value.rect.right());
                        #[cfg(windows)]
                        let pending = (self.volume_percent > 100
                            && (!volume_tools_router::route_running() || self.audio_error.is_some()))
                            .then(|| {
                                let reason = if !volume_tools_router::route_running() {
                                    volume_tools_router::route_diagnostic()
                                } else {
                                    "Waiting for audio controls".to_owned()
                                };
                                let level = self.shared_volume.volume_percent.load(Ordering::Acquire);
                                let actual = if !self.shared_volume.endpoint_ready.load(Ordering::Acquire) {
                                    "No Windows output".to_owned()
                                } else if self.shared_volume.muted.load(Ordering::Acquire) {
                                    "Windows muted".to_owned()
                                } else if level <= 100 {
                                    format!("Windows {level}%")
                                } else {
                                    "Waiting for Windows".to_owned()
                                };
                                (reason, format!("Requested {}%  ·  {actual}", self.volume_percent))
                            });
                        #[cfg(not(windows))]
                        let pending = None;
                        show_volume_notice(ui, warning_rect, pending);
                    },
                );

                ui.add_space(10.0);
                self.show_volume_slider(ui);
                ui.add_space(16.0);

                // Merged Presets Row
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let preset_count = PRESETS.len() as f32;
                    let preset_width =
                        (ui.available_width() - 8.0 * (preset_count - 1.0)) / preset_count;
                    let selected_preset = PRESETS
                        .iter()
                        .rposition(|preset| *preset == self.volume_percent);
                    for (index, preset) in PRESETS.into_iter().enumerate() {
                        let selected = Some(index) == selected_preset;
                        let button = egui::Button::new(
                            RichText::new(format!("{preset}%"))
                                .size(11.0)
                                .strong()
                                .color(if selected {
                                    Color32::from_rgb(24, 20, 8)
                                } else {
                                    Color32::from_rgb(220, 222, 226)
                                }),
                        )
                        .fill(if selected {
                            GOLD
                        } else {
                            theme_colors(self.oled_mode).0
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if selected {
                                GOLD_BRIGHT
                            } else {
                                theme_colors(self.oled_mode).2
                            },
                        ))
                        .corner_radius(egui::CornerRadius::same(7));

                        if ui.add_sized([preset_width, 30.0], button).clicked() {
                            self.set_volume(preset);
                        }
                    }
                });
            });
    }

    fn select_motion(&mut self, index: usize) {
        self.sound_3d_motion = index;
        save_sound_3d_motion(index);
        self.apply_3d_params();
    }

    fn show_sound_3d_card(&mut self, ui: &mut egui::Ui, card_width: f32) {
        let oled = self.oled_mode;
        let inner_w = card_width - 28.0;
        // Match the Live Dubbing card so both main feature cards align exactly.
        let preview_size = control_preview_size(inner_w);
        let row_height = CONTROL_PREVIEW_HEIGHT;
        let card_height = row_height;

        egui::Frame::new()
            .fill(theme_colors(oled).1)
            .stroke(Stroke::new(
                1.0_f32,
                if self.sound_3d_enabled {
                    theme_colors(oled).2
                } else {
                    theme_colors(oled).2.gamma_multiply(0.6)
                },
            ))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 6))
            .show(ui, |ui| {
                if !self.sound_3d_enabled {
                    ui.disable();
                }
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_width(inner_w);
                ui.set_min_height(card_height);
                ui.set_max_height(card_height);
                let gap = 8.0_f32;
                let left_w = preview_size.x;
                let right_w = inner_w - left_w - gap;

                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, row_height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        let mode_title = SOUND_3D_MODES
                            .get(self.sound_3d_studio_copy_idx)
                            .map(|(name, _)| *name)
                            .unwrap_or("Balanced");

                        let motion_title = SPATIAL_MOTION_MODES
                            .get(self.sound_3d_motion)
                            .map(|(name, _)| *name)
                            .unwrap_or("Off");

                        let (stage_rect, _) = ui.allocate_exact_size(
                            preview_size,
                            egui::Sense::hover(),
                        );
                        ui.painter().rect(
                            stage_rect,
                            egui::CornerRadius::same(6),
                            theme_colors(oled).0,
                            Stroke::new(1.0_f32, theme_colors(oled).2),
                            egui::StrokeKind::Inside,
                        );
                        let map_rect = stage_rect.shrink2(Vec2::new(8.0, 4.0));
                        let live_route = self.spatial_route_active();
                        #[cfg(windows)]
                        if live_route {
                            let signal = self.direct_drive_telemetry.filter(|t| t.render_channels > 1);
                            stage::draw_direction(ui, map_rect, signal.map(|t| t.meter), self.sound_3d_motion);
                        }
                        let mut stage_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt("sound_stage")
                                .max_rect(map_rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        stage_ui.set_clip_rect(ui.clip_rect().intersect(stage_rect));
                        self.stage.editor(&mut stage_ui, self.sound_3d_enabled, live_route);

                        // Match the Save action in the dubbing preview without moving the map.
                        let mut conf = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt("stage_conf")
                                .max_rect(egui::Rect::from_min_size(
                                    stage_rect.right_top() + Vec2::new(-44., 4.),
                                    Vec2::new(36., 20.),
                                ))
                                .layout(egui::Layout::right_to_left(egui::Align::Center)),
                        );
                        conf.spacing_mut().button_padding = Vec2::new(4., 2.);
                        conf.spacing_mut().interact_size.y = 22.;
                        if conf.button(RichText::new("Conf").size(9.).strong().color(GOLD))
                            .clicked()
                        {
                            self.studio_save_status = None;
                            self.sound_3d_studio_open = true;
                        }

                        // Column 2: 3D Stage, Mode & Motion Dropdowns & 2 Sliders
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, row_height),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let sliders_w = 78.0_f32;
                                let controls_w = (right_w - sliders_w - 6.0).max(70.0);
                                let motion_active = self.sound_3d_enabled;

                                // Sub-column A: Stage/Profile, Mode, and Motion Dropdowns (matched to Dubbing)
                                ui.allocate_ui_with_layout(
                                    Vec2::new(controls_w, row_height),
                                    egui::Layout::top_down(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(controls_w);
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        let selector_h = 22.0_f32;
                                        let gap_y = 8.0_f32;
                                        let top_pad = ((row_height
                                            - (selector_h * 3.0 + gap_y * 2.0))
                                            * 0.5)
                                            .max(0.0);
                                        ui.add_space(top_pad);

                                        // 1. 3D Stage / Profile / Channels Dropdown
                                        ui.scope(|ui| {
                                            compact_control_visuals(ui, oled);
                                            ui.spacing_mut().interact_size.y = selector_h;
                                            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
                                            ui.visuals_mut().selection.bg_fill =
                                                Color32::from_rgb(38, 36, 26);
                                            ui.visuals_mut().selection.stroke =
                                                Stroke::new(1.0_f32, GOLD);

                                            if self.stage.profile_channel_selector(
                                                ui,
                                                self.sound_3d_enabled,
                                                controls_w - 2.0,
                                                &mut self.sound_3d_hrtf_profile,
                                            ) {
                                                #[cfg(windows)]
                                                save_sound_3d_hrtf_profile(
                                                    self.sound_3d_hrtf_profile,
                                                );
                                                self.apply_hrtf_profile();
                                                self.apply_stage_params();
                                            }
                                        });

                                        ui.add_space(gap_y);

                                        // 2. Mode Dropdown Selector (with Off inside list)
                                        ui.scope(|ui| {
                                            compact_control_visuals(ui, oled);
                                            ui.spacing_mut().interact_size.y = selector_h;
                                            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
                                            ui.visuals_mut().selection.bg_fill =
                                                Color32::from_rgb(38, 36, 26);
                                            ui.visuals_mut().selection.stroke =
                                                Stroke::new(1.0_f32, GOLD);

                                            let selected_mode_label =
                                                if self.sound_3d_processing_enabled {
                                                    mode_title
                                                } else {
                                                    "Off"
                                                };
                                            let selected_mode_color = if !self.sound_3d_enabled {
                                                MUTED
                                            } else if self.sound_3d_processing_enabled {
                                                GOLD_BRIGHT
                                            } else {
                                                Color32::from_rgb(200, 205, 215)
                                            };

                                            egui::ComboBox::from_id_salt("sound_3d_mode_combo")
                                                .selected_text(
                                                    RichText::new(selected_mode_label)
                                                        .size(9.5)
                                                        .color(selected_mode_color),
                                                )
                                                .truncate()
                                                .width(controls_w - 2.0)
                                                .height(320.0)
                                                .show_ui(ui, |ui| {
                                                    if ui
                                                        .selectable_label(
                                                            !self.sound_3d_processing_enabled,
                                                            "Off",
                                                        )
                                                        .on_hover_text("Disable room and reverb. 3D, width and motion stay independent.")
                                                        .clicked()
                                                    {
                                                        if self.sound_3d_processing_enabled {
                                                            self.sound_3d_processing_enabled =
                                                                false;
                                                            #[cfg(windows)]
                                                            let _ = save_app_switch(
                                                                SOUND_3D_PROCESSING_ENABLED_VALUE,
                                                                false,
                                                            );
                                                            self.apply_3d_params();
                                                        }
                                                        ui.close();
                                                    }

                                                    for i in volume_boss_dsp::ROOM_MENU {
                                                        let (name, desc) = &SOUND_3D_MODES[i];
                                                        let is_sel =
                                                            self.sound_3d_processing_enabled
                                                                && self.sound_3d_studio_copy_idx == i;
                                                        if ui
                                                            .selectable_label(is_sel, *name)
                                                            .on_hover_text(*desc)
                                                            .clicked()
                                                        {
                                                            self.select_studio_preset(i, false);
                                                            ui.close();
                                                        }
                                                    }
                                                })
                                                .response
                                                .on_hover_text(format!(
                                                    "3D Mode: {selected_mode_label}"
                                                ));
                                        });

                                        ui.add_space(gap_y);

                                        // 3. Motion Dropdown Selector
                                        ui.scope(|ui| {
                                            compact_control_visuals(ui, oled);
                                            ui.spacing_mut().interact_size.y = selector_h;
                                            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
                                            ui.visuals_mut().selection.bg_fill =
                                                Color32::from_rgb(38, 36, 26);
                                            ui.visuals_mut().selection.stroke =
                                                Stroke::new(1.0_f32, GOLD);

                                            let motion_color = if !motion_active {
                                                MUTED
                                            } else if self.sound_3d_motion > 0 {
                                                GOLD_BRIGHT
                                            } else {
                                                Color32::from_rgb(200, 205, 215)
                                            };

                                            egui::ComboBox::from_id_salt("sound_3d_motion_combo")
                                                .selected_text(
                                                    RichText::new(motion_title)
                                                        .size(9.5)
                                                        .color(motion_color),
                                                )
                                                .truncate()
                                                .width(controls_w - 2.0)
                                                .height(300.0)
                                                .show_ui(ui, |ui| {
                                                    for i in std::iter::once(0).chain(volume_boss_dsp::MOTION_MENU) {
                                                        let (name,desc) = &SPATIAL_MOTION_MODES[i];
                                                        let is_sel = self.sound_3d_motion == i;
                                                        if ui
                                                            .selectable_label(is_sel, *name)
                                                            .on_hover_text(*desc)
                                                            .clicked()
                                                        {
                                                            ui.close();
                                                            self.select_motion(i);
                                                        }
                                                    }
                                                })
                                                .response
                                                .on_hover_text(format!(
                                                    "3D Motion: {motion_title}"
                                                ));
                                        });
                                    },
                                );

                                // Sub-column B: 2 Sliders (Reverb & 3D)
                                ui.allocate_ui_with_layout(
                                    Vec2::new(sliders_w, row_height),
                                    egui::Layout::top_down(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(6.0);
                                        ui.columns(2, |columns| {
                                            columns[0].vertical_centered(|ui| {
                                                ui.spacing_mut().item_spacing.y = 0.0;
                                                if !self.sound_3d_processing_enabled {
                                                    ui.disable();
                                                }
                                                if show_vertical_slider(
                                                    ui,
                                                    &mut self.sound_3d_reverb_percent,
                                                    "Reverb",
                                                    VerticalSliderKind::Percent100,
                                                    Some("3D Reverb intensity: Auto (profile-based) or 1%–100%. Double-click for Auto."),
                                                ) {
                                                    #[cfg(windows)]
                                                    save_sound_3d_reverb_percent(self.sound_3d_reverb_percent);
                                                    self.apply_3d_params();
                                                }
                                            });
                                            columns[1].vertical_centered(|ui| {
                                                ui.spacing_mut().item_spacing.y = 0.0;
                                                if show_vertical_slider(
                                                    ui,
                                                    &mut self.sound_3d_intensity_percent,
                                                    "3D",
                                                    VerticalSliderKind::Percent100,
                                                    Some("3D Spatial Width: Auto (profile-based) or 1%–100%. Double-click for Auto."),
                                                ) {
                                                    #[cfg(windows)]
                                                    save_sound_3d_intensity_percent(self.sound_3d_intensity_percent);
                                                    self.apply_3d_params();
                                                }
                                            });
                                        });
                                    },
                                );
                            },
                        );
                    },
                );

            });
    }

    fn select_studio_preset(&mut self, mode: usize, reset: bool) {
        let (_, engine_mode, (profile, room, elevation)) = if reset {
            (mode, mode, studio_factory(mode))
        } else {
            studio_selection(mode)
        };
        self.studio_save_status = None;
        self.sound_3d_studio_copy_idx = mode;
        self.sound_3d_mode = engine_mode;
        self.sound_3d_custom_profile = profile;
        self.sound_3d_custom_room_percent = room;
        self.sound_3d_custom_elev_code = elevation;
        self.sound_3d_room_percent = 0;
        self.sound_3d_elevation_code = 0;
        save_sound_3d_room_percent(0);
        save_sound_3d_elevation_code(0);
        save_sound_3d_mode(mode);
        self.apply_custom_3d_profile();
        self.activate_3d_selection(true);
    }

    fn spatial_route_active(&self) -> bool {
        #[cfg(windows)]
        {
            self.sound_3d_enabled && self.routing_enabled && volume_tools_router::route_running()
                && self.direct_drive_telemetry.is_some_and(|t| t.sound_3d_active)
        }
        #[cfg(not(windows))]
        { false }
    }

    fn show_sound_3d_studio(&mut self, ui: &mut egui::Ui, card_width: f32) {
        let oled = self.oled_mode;
        let inner_w = APP_CARD_WIDTH.min(card_width) - 30.0;
        let card_bg = theme_colors(oled).1;
        let card_border = theme_colors(oled).2;
        let input_bg = theme_colors(oled).0;

        let activate_custom = |app: &mut Self| {
            let custom_idx = volume_boss_dsp::SOUND_3D_CUSTOM_MODE as usize;
            if app.sound_3d_mode != custom_idx {
                app.sound_3d_mode = custom_idx;
                app.apply_3d_params();
            }
            if !app.sound_3d_enabled || !app.sound_3d_processing_enabled {
                app.activate_3d_selection(true);
            }
        };

        // 440 x 40 including the frame stroke and both margins.
        egui::Frame::new()
            .fill(card_bg)
            .stroke(Stroke::new(1.0_f32, card_border))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 7))
            .show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_height(24.);
                ui.spacing_mut().button_padding = Vec2::new(6., 2.);
                ui.spacing_mut().interact_size.y = 24.;
                ui.horizontal(|ui| {
                    let back_btn = egui::Button::new(
                        RichText::new("← Back")
                            .size(10.5)
                            .strong()
                            .color(GOLD_BRIGHT),
                    )
                    .fill(input_bg)
                    .stroke(Stroke::new(1.0_f32, card_border))
                    .corner_radius(egui::CornerRadius::same(6));
                    if ui.add_sized([62.0, 24.0], back_btn).clicked() {
                        self.sound_3d_studio_open = false;
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("3D CUSTOM STUDIO")
                            .size(11.5)
                            .strong()
                            .color(Color32::from_rgb(235, 238, 245)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let action_size = [66., 24.];
                        let label = match self.studio_save_status {
                            Some(true) => "Saved",
                            Some(false) => "Retry",
                            None => "Save",
                        };
                        let save = egui::Button::new(RichText::new(label).size(10.5).strong()
                            .color(Color32::from_rgb(24, 20, 8))).fill(GOLD).corner_radius(5.);
                        if ui.add_sized(action_size, save).clicked() {
                            let mode = self.sound_3d_studio_copy_idx;
                            let saved = save_studio_slot(mode, (
                                self.sound_3d_custom_profile,
                                self.sound_3d_custom_room_percent,
                                self.sound_3d_custom_elev_code,
                            ));
                            self.studio_save_status = Some(saved);
                            if saved {
                                save_sound_3d_mode(mode);
                            }
                            self.apply_custom_3d_profile();
                            self.apply_3d_ext();
                            activate_custom(self);
                        }

                        let reset_btn =
                            egui::Button::new(RichText::new("Reset").size(10.5).strong().color(MUTED))
                                .fill(input_bg)
                                .stroke(Stroke::new(1.0_f32, card_border))
                                .corner_radius(egui::CornerRadius::same(6));
                        if ui
                            .add_sized(action_size, reset_btn)
                            .on_hover_text("Restore the selected preset")
                            .clicked()
                        {
                            self.select_studio_preset(self.sound_3d_studio_copy_idx, true);
                        }
                    });
                });
            });

        ui.add_space(4.0);

        // 2. Main 8-Parameter + Defaults Custom Profile Card
        egui::Frame::new()
            .fill(card_bg)
            .stroke(Stroke::new(1.0_f32, card_border))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);

                // Clone Preset Bar
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Load Base Preset:").size(10.5).color(MUTED));
                    let preset_name = SOUND_3D_MODES
                        .get(self.sound_3d_studio_copy_idx)
                        .map(|(n, _)| *n)
                        .unwrap_or("Balanced");
                    ui.scope(|ui| {
                        compact_control_visuals(ui, oled);
                        egui::ComboBox::from_id_salt("studio_copy_preset_combo")
                            .selected_text(RichText::new(preset_name).size(10.5).color(GOLD_BRIGHT))
                            .width(150.0)
                            .height(300.0)
                            .show_ui(ui, |ui| {
                                for i in volume_boss_dsp::ROOM_MENU {
                                    let (name,desc) = &SOUND_3D_MODES[i];
                                    if ui
                                        .selectable_label(self.sound_3d_studio_copy_idx == i, *name)
                                        .on_hover_text(*desc)
                                        .clicked()
                                    {
                                        self.select_studio_preset(i, false);
                                    }
                                }
                            });
                    });
                });

                ui.add_space(6.0);
                let mut profile_dirty = false;
                let mut ext_dirty = false;
                let (default_p, default_room, default_z) = studio_defaults(self.sound_3d_studio_copy_idx);

                type ProfileAccessor = fn(&mut volume_boss_dsp::Sound3dModeProfile) -> &mut f32;
                type StudioParamSpec<'a> = (&'a str, f32, f32, f32, &'a str, ProfileAccessor);
                let params: [StudioParamSpec<'_>; 8] = [
                    (
                        "Stereo Width",
                        0.50,
                        2.20,
                        default_p.side_expansion,
                        "Mid/Side lateral expansion multiplier",
                        |p| &mut p.side_expansion,
                    ),
                    (
                        "Reverb Wet",
                        0.00,
                        0.65,
                        default_p.wet_gain,
                        "Concert-hall wet reverberation mix",
                        |p| &mut p.wet_gain,
                    ),
                    (
                        "Reverb Decay",
                        0.30,
                        0.96,
                        default_p.reverb_feedback,
                        "RT60 tail decay feedback",
                        |p| &mut p.reverb_feedback,
                    ),
                    (
                        "HF Damping",
                        0.05,
                        0.85,
                        default_p.reverb_damp,
                        "Acoustic wall high-frequency absorption",
                        |p| &mut p.reverb_damp,
                    ),
                    (
                        "Sub-Bass",
                        0.60,
                        1.80,
                        default_p.sub_bass_gain,
                        "Mono-locked sub-bass (<120 Hz) gain",
                        |p| &mut p.sub_bass_gain,
                    ),
                    (
                        "Vocal Focus",
                        0.70,
                        1.60,
                        default_p.vocal_focus_gain,
                        "Phantom center voice clarity gain",
                        |p| &mut p.vocal_focus_gain,
                    ),
                    (
                        "ITD Cross",
                        0.02,
                        0.40,
                        default_p.cross_bleed,
                        "Binaural head-shadowed ear crossfeed",
                        |p| &mut p.cross_bleed,
                    ),
                    (
                        "Early Refl",
                        0.00,
                        0.50,
                        default_p.early_refl_gain,
                        "4-tap torso & hall early reflection gain",
                        |p| &mut p.early_refl_gain,
                    ),
                ];

                ui.spacing_mut().item_spacing.y = 4.0;
                for (idx, (label, min, max, reset_v, tip, accessor)) in
                    params.into_iter().enumerate()
                {
                    let field = accessor(&mut self.sound_3d_custom_profile);
                    let cur = *field;
                    let readout = match idx {
                        1 | 3 | 6 | 7 => format!("{}%", (cur * 100.0).round() as i32),
                        2 => format!("{:.2}", cur),
                        _ => format!("{:.2}x", cur),
                    };
                    if show_studio_horizontal_slider(
                        ui, inner_w, field, min, max, reset_v, label, &readout, false, tip,
                    ) {
                        profile_dirty = true;
                    }
                }

                ui.add_space(4.0);
                let mut room_f = self.sound_3d_custom_room_percent.clamp(1, 100) as f32;
                let room_scale =
                    volume_boss_dsp::room_percent_to_scale(self.sound_3d_custom_room_percent as u8);
                let room_readout = format!("{:.2}x", room_scale);
                if show_studio_horizontal_slider(
                    ui,
                    inner_w,
                    &mut room_f,
                    1.0,
                    100.0,
                    default_room as f32,
                    "Default Room",
                    &room_readout,
                    false,
                    "Custom Profile hall size (0.35x–3.50x)",
                ) {
                    self.sound_3d_custom_room_percent = room_f.round().clamp(1.0, 100.0) as u32;
                    if self.sound_3d_room_percent != 0 {
                        self.sound_3d_room_percent = 0;
                        #[cfg(windows)]
                        save_sound_3d_room_percent(0);
                    }
                    ext_dirty = true;
                }

                let cur_z = volume_boss_dsp::decode_elevation_opt(self.sound_3d_custom_elev_code)
                    .unwrap_or(0) as f32;
                let mut z_f = cur_z;
                let z_readout = if z_f > 0.5 {
                    format!("+{}%", z_f.round() as i32)
                } else {
                    format!("{}%", z_f.round() as i32)
                };
                if show_studio_horizontal_slider(
                    ui,
                    inner_w,
                    &mut z_f,
                    -100.0,
                    100.0,
                    default_z as f32,
                    "Default Elev Z",
                    &z_readout,
                    true,
                    "Custom Profile vertical HRTF height Z (-100% floor .. +100% overhead)",
                ) {
                    let pct = z_f.round().clamp(-100.0, 100.0) as i8;
                    self.sound_3d_custom_elev_code =
                        volume_boss_dsp::encode_elevation_opt(if pct == 0 {
                            None
                        } else {
                            Some(pct)
                        });
                    if self.sound_3d_elevation_code != 0 {
                        self.sound_3d_elevation_code = 0;
                        #[cfg(windows)]
                        save_sound_3d_elevation_code(0);
                    }
                    ext_dirty = true;
                }

                if profile_dirty || ext_dirty {
                    self.studio_save_status = None;
                    activate_custom(self);
                    if profile_dirty {
                        self.apply_custom_3d_profile();
                    }
                    if ext_dirty {
                        self.apply_3d_ext();
                    }
                }
            });

        ui.add_space(4.0);

        // 3. Acoustic Telemetry & Live 4-Band Monitor Card
        egui::Frame::new()
            .fill(card_bg)
            .stroke(Stroke::new(1.0_f32, card_border))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);

                let active_prof =
                    if self.sound_3d_mode == volume_boss_dsp::SOUND_3D_CUSTOM_MODE as usize {
                        self.sound_3d_custom_profile
                    } else {
                        volume_boss_dsp::get_sound_3d_mode_profile(self.sound_3d_mode as u8)
                    };
                let (def_room, def_elev) =
                    if self.sound_3d_mode == volume_boss_dsp::SOUND_3D_CUSTOM_MODE as usize {
                        (
                            volume_boss_dsp::room_percent_to_scale(
                                self.sound_3d_custom_room_percent as u8,
                            ),
                            volume_boss_dsp::decode_elevation_opt(self.sound_3d_custom_elev_code)
                                .unwrap_or(0) as f32
                                / 100.0,
                        )
                    } else {
                        volume_boss_dsp::get_sound_3d_mode_defaults(self.sound_3d_mode as u8)
                    };
                let eff_room = if self.sound_3d_room_percent == 0 {
                    def_room
                } else {
                    volume_boss_dsp::room_percent_to_scale(self.sound_3d_room_percent as u8)
                };
                let eff_elev = volume_boss_dsp::decode_elevation_opt(self.sound_3d_elevation_code)
                    .map_or(def_elev, |v| v as f32 / 100.0);
                let rt60_est = (0.35 + active_prof.reverb_feedback * 1.45) * eff_room.sqrt();
                let deg_elev = (eff_elev * 90.0).round() as i32;

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SPATIAL SETTINGS")
                            .size(10.0)
                            .strong()
                            .color(GOLD_BRIGHT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mname = SOUND_3D_MODES
                            .get(self.sound_3d_studio_copy_idx)
                            .map(|(n, _)| *n)
                            .unwrap_or("Balanced");
                        let mname = if self.sound_3d_processing_enabled { mname } else { "Room off" };
                        ui.label(RichText::new(mname).size(10.0).strong().color(MUTED));
                    });
                });
                ui.add_space(4.0);
                ui.columns(4, |cols| {
                    let metric = |col: &mut egui::Ui, k: &str, v: String| {
                        col.vertical_centered(|ui| {
                            ui.label(RichText::new(k).size(9.0).color(MUTED));
                            ui.label(
                                RichText::new(v)
                                    .size(10.5)
                                    .strong()
                                    .color(Color32::from_rgb(230, 234, 240)),
                            );
                        });
                    };
                    metric(
                        &mut cols[0],
                        "Width set",
                        if self.sound_3d_intensity_percent == 0 { "Auto".into() }
                        else { format!("{}%", self.sound_3d_intensity_percent) },
                    );
                    let room = self.sound_3d_processing_enabled;
                    metric(&mut cols[1], "Room", if room { format!("{eff_room:.2}x") } else { "Off".into() });
                    metric(&mut cols[2], "Elev Z", format!("{deg_elev:+}°"));
                    metric(&mut cols[3], "RT60 Est", if room { format!("{rt60_est:.2}s") } else { "—".into() });
                });

                let live_route = self.spatial_route_active();
                if let Some((live, live_e)) = self.stage.monitor_bands(live_route) {
                    ui.add_space(6.0);
                    let fmt_band = |name: &str, c: Option<(f32, f32)>, ez: Option<f32>| -> String {
                        match c {
                            Some((x, y)) => {
                                format!("{name}: X{:+.1} Y{:+.1} Z{:+.1}", x, y, ez.unwrap_or(0.0))
                            }
                            None => format!("{name}: —"),
                        }
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(fmt_band("Bass", live.bass, live_e.bass))
                                .size(9.2)
                                .color(Color32::from_rgb(255, 165, 65)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(fmt_band("Vocal", live.vocal, live_e.vocal))
                                .size(9.2)
                                .color(GOLD),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(fmt_band("Inst", live.inst, live_e.inst))
                                .size(9.2)
                                .color(Color32::from_rgb(100, 210, 255)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(fmt_band("Air", live.air, live_e.air))
                                .size(9.2)
                                .color(Color32::from_rgb(185, 145, 255)),
                        );
                    });
                }
                #[cfg(windows)]
                {
                    ui.add_space(6.0);
                    self.listening_panel.show(
                        ui,
                        self.sound_3d_enabled,
                        live_route,
                        self.sound_3d_processing_enabled,
                    );
                }
            });
    }

    fn show_volume_slider(&mut self, ui: &mut egui::Ui) {
        let previous_value = self.volume_percent;
        let (slider_rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 22.0),
            egui::Sense::click_and_drag(),
        );

        if response.clicked() || response.dragged() {
            response.request_focus();
            if let Some(pointer_position) = response.interact_pointer_pos() {
                let track = volume_slider_track(slider_rect);
                self.volume_percent = volume_from_x(pointer_position.x, track);
            }
        }

        if response.has_focus() {
            let keyboard_value = ui.input(|input| {
                let current = self.volume_percent;
                if input.key_pressed(egui::Key::Home) {
                    Some(0)
                } else if input.key_pressed(egui::Key::End) {
                    Some(MAX_VOLUME_PERCENT)
                } else if input.key_pressed(egui::Key::ArrowRight)
                    || input.key_pressed(egui::Key::ArrowUp)
                {
                    let step = if input.modifiers.shift {
                        100
                    } else if current < 100 {
                        5
                    } else {
                        25
                    };
                    Some((current + step).min(MAX_VOLUME_PERCENT))
                } else if input.key_pressed(egui::Key::ArrowLeft)
                    || input.key_pressed(egui::Key::ArrowDown)
                {
                    let step = if input.modifiers.shift {
                        100
                    } else if current <= 100 {
                        5
                    } else {
                        25
                    };
                    Some(current.saturating_sub(step))
                } else {
                    None
                }
            });
            if let Some(value) = keyboard_value {
                self.volume_percent = value;
            }
        }

        if self.volume_percent != previous_value {
            self.set_volume(self.volume_percent);
        }

        let painter = ui.painter();
        let track = volume_slider_track(slider_rect);
        let center_y = track.center().y;
        let value_x = volume_to_x(self.volume_percent, track);
        let track_height = 8.0;
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(track.left(), center_y - track_height / 2.0),
                egui::pos2(track.right(), center_y + track_height / 2.0),
            ),
            egui::CornerRadius::same(4),
            Color32::from_rgb(37, 40, 47),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(track.left(), center_y - track_height / 2.0),
                egui::pos2(value_x, center_y + track_height / 2.0),
            ),
            egui::CornerRadius::same(4),
            GOLD,
        );
        let thumb_radius = 8.0;
        let thumb_center = egui::pos2(value_x, center_y);

        // 100% Unity notch tick mark
        let unity_x = volume_to_x(100, track);
        painter.line_segment(
            [
                egui::pos2(unity_x, center_y - track_height / 2.0 - 1.5),
                egui::pos2(unity_x, center_y + track_height / 2.0 + 1.5),
            ],
            Stroke::new(1.5_f32, Color32::from_rgb(180, 185, 195)),
        );

        painter.circle_filled(thumb_center, thumb_radius, GOLD_BRIGHT);
        painter.circle_stroke(
            thumb_center,
            thumb_radius,
            Stroke::new(1.0_f32, Color32::from_rgb(255, 255, 255)),
        );
    }

    fn show_eq_preset_button(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        preset_bands: [f32; volume_boss_dsp::EQ_BAND_COUNT],
    ) {
        let is_active = self.eq_enabled
            && self.active_slot.is_none()
            && preset_bands
                .iter()
                .zip(self.eq_bands.iter())
                .all(|(a, b)| (a - b).abs() < 0.1);

        let fill = if is_active {
            GOLD
        } else {
            theme_colors(self.oled_mode).0
        };
        let text_color = if !self.eq_enabled {
            Color32::from_rgb(110, 115, 125)
        } else if is_active {
            Color32::from_rgb(24, 20, 8)
        } else {
            Color32::from_rgb(215, 218, 226)
        };
        let stroke = if is_active {
            Stroke::new(1.0_f32, GOLD_BRIGHT)
        } else {
            Stroke::new(1.0_f32, theme_colors(self.oled_mode).2)
        };

        let btn = egui::Button::new(RichText::new(name).size(10.5).strong().color(text_color))
            .corner_radius(egui::CornerRadius::same(6))
            .fill(fill)
            .stroke(stroke);

        let col_w = ui.available_width();
        if ui.add_sized([col_w, 23.0], btn).clicked() {
            self.apply_eq_preset(preset_bands);
        }
    }

    fn show_equalizer(&mut self, ui: &mut egui::Ui, card_width: f32) {
        let inner_w = card_width - 28.0;
        const BAND_NAMES: [&str; volume_boss_dsp::EQ_BAND_COUNT] =
            ["60Hz", "150Hz", "400Hz", "1kHz", "3kHz", "10kHz"];
        let mut save_popup_open = false;

        let frame_resp = egui::Frame::new()
            .fill(theme_colors(self.oled_mode).1)
            .stroke(Stroke::new(
                1.0_f32,
                if self.eq_enabled {
                    theme_colors(self.oled_mode).2
                } else {
                    theme_colors(self.oled_mode).2.gamma_multiply(0.6)
                },
            ))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding = Vec2::new(4.0, 3.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_width(inner_w);
                ui.set_min_height(176.0);
                ui.set_max_height(176.0);
                if !self.eq_enabled {
                    ui.disable();
                }

                // Row 1: Save 1..9 dropdown list + 5 top EQ presets
                ui.columns(volume_boss_dsp::EQ_BAND_COUNT, |columns| {
                    columns[0].vertical_centered(|ui| {
                        let col_w = ui.available_width();
                        let active_slot = self.active_slot.filter(|&idx| idx < EQ_SAVE_SLOT_COUNT);
                        let slot_active = self.eq_enabled && active_slot.is_some();
                        let label = match active_slot {
                            Some(idx) => format!("Save {}", idx + 1),
                            None => "Save".to_string(),
                        };
                        let fill = if slot_active {
                            GOLD
                        } else {
                            theme_colors(self.oled_mode).0
                        };
                        let text_color = if !self.eq_enabled {
                            Color32::from_rgb(110, 115, 125)
                        } else if slot_active {
                            Color32::from_rgb(24, 20, 8)
                        } else {
                            Color32::from_rgb(215, 218, 226)
                        };
                        let stroke = if slot_active {
                            Stroke::new(1.0_f32, GOLD_BRIGHT)
                        } else {
                            Stroke::new(1.0_f32, theme_colors(self.oled_mode).2)
                        };

                        let btn = egui::Button::new(
                            RichText::new(label).size(10.5).strong().color(text_color),
                        )
                        .corner_radius(egui::CornerRadius::same(6))
                        .fill(fill)
                        .stroke(stroke);

                        let btn_resp = ui
                            .add_sized([col_w, 23.0], btn)
                            .on_hover_text("Save 1-9 • Right-click EQ box to reset");

                        let cx = btn_resp.rect.right() - 7.5;
                        let cy = btn_resp.rect.center().y;
                        ui.painter().add(egui::Shape::convex_polygon(
                            vec![
                                egui::pos2(cx - 2.5, cy - 1.5),
                                egui::pos2(cx + 2.5, cy - 1.5),
                                egui::pos2(cx, cy + 2.0),
                            ],
                            text_color,
                            Stroke::NONE,
                        ));

                        egui::Popup::menu(&btn_resp)
                            .id(egui::Id::new("eq_save_slot_selector"))
                            .width(col_w.max(96.0))
                            .gap(2.0)
                            .show(|ui| {
                                save_popup_open = true;
                                for i in 0..EQ_SAVE_SLOT_COUNT {
                                    let is_selected = self.active_slot == Some(i);
                                    let resp = ui.selectable_label(
                                        is_selected,
                                        RichText::new(format!("Save {}", i + 1))
                                            .color(Color32::from_rgb(235, 238, 245)),
                                    );
                                    if resp.clicked() {
                                        if let Some(bands) = self.user_slots[i] {
                                            self.active_slot = Some(i);
                                            save_active_user_slot(Some(i));
                                            self.set_eq_bands(bands);
                                        } else {
                                            self.save_current_eq_to_slot(i);
                                        }
                                        ui.close();
                                    } else if resp.secondary_clicked() {
                                        self.save_current_eq_to_slot(i);
                                        ui.close();
                                    }
                                }
                            });
                    });

                    for (idx, (name, preset_bands)) in EQ_TOP_PRESETS.iter().enumerate() {
                        columns[idx + 1].vertical_centered(|ui| {
                            self.show_eq_preset_button(ui, name, *preset_bands);
                        });
                    }
                });

                ui.add_space(6.0);

                // Row 2: 6 Band Sliders across the 6 identical columns
                let mut changed = false;
                ui.columns(volume_boss_dsp::EQ_BAND_COUNT, |columns| {
                    for (i, col) in columns
                        .iter_mut()
                        .take(volume_boss_dsp::EQ_BAND_COUNT)
                        .enumerate()
                    {
                        if show_eq_slider(col, &mut self.eq_bands[i], BAND_NAMES[i]) {
                            changed = true;
                        }
                    }
                });

                if changed {
                    self.apply_eq();
                    if let Some(slot_idx) = self.active_slot {
                        self.save_current_eq_to_slot(slot_idx);
                    }
                }

                ui.add_space(6.0);

                // Row 3: 6 Sound EQ Modes (Movie, Jazz, Dance, Classic, Night, Live)
                ui.columns(volume_boss_dsp::EQ_BAND_COUNT, |columns| {
                    for (i, (name, preset_bands)) in EQ_BOTTOM_PRESETS.iter().enumerate() {
                        columns[i].vertical_centered(|ui| {
                            self.show_eq_preset_button(ui, name, *preset_bands);
                        });
                    }
                });
            });

        let eq_rect = frame_resp.response.rect;
        if !save_popup_open
            && self.eq_enabled
            && ui.rect_contains_pointer(eq_rect)
            && ui.input(|i| i.pointer.secondary_clicked())
        {
            self.reset_equalizer();
        }
    }
}

#[allow(dead_code)]
fn show_ducking_slider(ui: &mut egui::Ui, percent: &mut u32) -> bool {
    let mut changed = false;
    let track_height = 6.0_f32;
    let desired_size = Vec2::new(ui.available_width(), 24.0_f32);
    let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click_and_drag());

    let min_val = 0_u32;
    let max_val = 100_u32;

    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let t = ((pos.x - (rect.left() + 8.0)) / (rect.width() - 16.0)).clamp(0.0_f32, 1.0_f32);
        let new_val = (min_val as f32 + t * (max_val - min_val) as f32).round() as u32;
        if new_val != *percent {
            *percent = new_val.clamp(min_val, max_val);
            changed = true;
        }
    }

    let painter = ui.painter();
    let center_y = rect.center().y;
    let track_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 8.0, center_y - track_height / 2.0),
        egui::pos2(rect.right() - 8.0, center_y + track_height / 2.0),
    );

    // Dark track background
    painter.rect_filled(
        track_rect,
        egui::CornerRadius::same(3),
        Color32::from_rgb(26, 28, 34),
    );

    // Active track fill (DubMog glowing emerald teal)
    let t = ((*percent - min_val) as f32 / (max_val - min_val) as f32).clamp(0.0_f32, 1.0_f32);
    let fill_x = track_rect.left() + t * track_rect.width();
    if fill_x > track_rect.left() {
        painter.rect_filled(
            egui::Rect::from_min_max(track_rect.min, egui::pos2(fill_x, track_rect.max.y)),
            egui::CornerRadius::same(3),
            Color32::from_rgb(46, 213, 162),
        );
    }

    // Circular knob thumb
    let thumb_center = egui::pos2(fill_x, center_y);
    let thumb_radius = 7.5_f32;

    painter.circle_stroke(
        thumb_center,
        thumb_radius + 1.0_f32,
        Stroke::new(1.5_f32, Color32::from_rgb(30, 180, 135)),
    );
    painter.circle_filled(thumb_center, thumb_radius, Color32::from_rgb(46, 213, 162));
    painter.circle_filled(thumb_center, 2.5_f32, Color32::WHITE);

    changed
}

#[allow(dead_code)]
fn show_inactive_bar(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    ui.add(
        egui::Label::new(RichText::new("—").size(9.5).strong().color(MUTED))
            .wrap_mode(egui::TextWrapMode::Extend),
    );
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 44.0), egui::Sense::hover());
    let track_x = rect.center().x;
    let track = egui::Rect::from_min_max(
        egui::pos2(track_x - 2.5, rect.top() + 4.0),
        egui::pos2(track_x + 2.5, rect.bottom() - 4.0),
    );
    ui.painter().rect_filled(
        track,
        egui::CornerRadius::same(2),
        Color32::from_rgb(24, 26, 32),
    );
    ui.add_space(2.0);
    ui.label(RichText::new("—").size(10.0).color(MUTED));
}

#[allow(clippy::too_many_arguments)]
fn paint_horizontal_bar(
    ui: &mut egui::Ui,
    track: egui::Rect,
    norm: f32,
    bipolar: bool,
    active_gold: bool,
    hovered_or_dragged: bool,
) {
    let painter = ui.painter();
    painter.rect_filled(
        track,
        egui::CornerRadius::same(2),
        Color32::from_rgb(24, 26, 32),
    );
    if bipolar {
        let mid_x = track.center().x;
        let val_x = track.left() + norm * track.width();
        let (l, r) = if val_x >= mid_x {
            (mid_x, val_x)
        } else {
            (val_x, mid_x)
        };
        if (r - l) > 0.5 && active_gold {
            painter.rect_filled(
                egui::Rect::from_min_max(egui::pos2(l, track.top()), egui::pos2(r, track.bottom())),
                egui::CornerRadius::same(2),
                Color32::from_rgb(110, 225, 255),
            );
        }
        painter.line_segment(
            [
                egui::pos2(mid_x, track.top() - 1.0),
                egui::pos2(mid_x, track.bottom() + 1.0),
            ],
            Stroke::new(1.0_f32, Color32::from_rgb(120, 125, 138)),
        );
    } else if active_gold && norm > 0.01 {
        let fill_x = track.left() + norm * track.width();
        painter.rect_filled(
            egui::Rect::from_min_max(track.min, egui::pos2(fill_x, track.max.y)),
            egui::CornerRadius::same(2),
            GOLD,
        );
    }
    let thumb_x = track.left() + norm * track.width();
    let thumb =
        egui::Rect::from_center_size(egui::pos2(thumb_x, track.center().y), Vec2::new(7.0, 12.0));
    painter.rect_filled(
        thumb,
        egui::CornerRadius::same(2),
        Color32::from_rgb(228, 232, 238),
    );
    if hovered_or_dragged {
        painter.rect_stroke(
            thumb.expand(1.0),
            egui::CornerRadius::same(3),
            Stroke::new(1.0_f32, GOLD_BRIGHT),
            egui::StrokeKind::Outside,
        );
    }
}

type StudioProfile = (volume_boss_dsp::Sound3dModeProfile, u32, u8);

fn studio_factory(mode: usize) -> StudioProfile {
    let (profile, room, elevation) = studio_defaults(mode);
    (profile, room, volume_boss_dsp::encode_elevation_opt(Some(elevation)))
}

// Only the DSP needs the custom mode ID. Both menus retain the base preset.
fn studio_selection(mode: usize) -> (usize, usize, StudioProfile) {
    #[cfg(windows)]
    {
        let custom = volume_boss_dsp::SOUND_3D_CUSTOM_MODE as usize;
        let legacy_base = setting_values::read("StudioBasePreset")
            .map(|v| v as usize)
            .filter(|v| volume_boss_dsp::ROOM_MENU.contains(v))
            .unwrap_or(0);
        let base = if mode == custom { legacy_base } else { mode };
        if let Some(profile) = studio_slots::studio_slot(base) {
            return (base, custom, profile);
        }
        if base == legacy_base && setting_values::read(SOUND_3D_CUSTOM_LO_VALUE).is_some() {
            return (base, custom, load_sound_3d_custom_profile());
        }
        return (base, base, studio_factory(base));
    }
    #[cfg(not(windows))]
    (mode, mode, studio_factory(mode))
}

fn save_studio_slot(mode: usize, profile: StudioProfile) -> bool {
    #[cfg(windows)]
    return studio_slots::save_studio_slot(mode, profile).is_ok();
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
#[test]
fn studio_save_survives_switch_and_reload() {
    let mut balanced = studio_factory(0);
    balanced.0.side_expansion = 2.01;
    balanced.0.wet_gain = 0.36;
    balanced.1 = 72;
    balanced.2 = volume_boss_dsp::encode_elevation_opt(Some(-32));
    assert!(save_studio_slot(0, balanced));
    assert_eq!(studio_selection(2).1, 2);
    let other = studio_factory(2);
    assert!(save_studio_slot(2, other));
    assert_ne!(studio_factory(0), balanced);
    save_sound_3d_mode(0);
    assert_eq!(studio_selection(load_sound_3d_mode()), (0, 27, balanced));
    assert_eq!(studio_selection(2), (2, 27, other));
}

fn studio_defaults(mode: usize) -> (volume_boss_dsp::Sound3dModeProfile, u32, i8) {
    use volume_boss_dsp::{ROOM_SCALE_MIN, ROOM_SCALE_MAX};
    let (scale, elevation) = volume_boss_dsp::get_sound_3d_mode_defaults(mode as u8);
    let room = if scale <= 1. {
        1. + 49. * (scale - ROOM_SCALE_MIN) / (1. - ROOM_SCALE_MIN)
    } else {
        50. + 50. * (scale - 1.) / (ROOM_SCALE_MAX - 1.)
    };
    (volume_boss_dsp::get_sound_3d_mode_profile(mode as u8),
        room.round().clamp(1., 100.) as u32, (elevation * 100.).round() as i8)
}

#[test]
fn studio_reset_preserves_every_room_preset() {
    for mode in volume_boss_dsp::ROOM_MENU {
        let (profile, room, elevation) = studio_defaults(mode);
        let (scale, height) = volume_boss_dsp::get_sound_3d_mode_defaults(mode as u8);
        assert!((volume_boss_dsp::room_percent_to_scale(room as u8) - scale).abs() <= 0.0251);
        assert_eq!(elevation, (height * 100.).round() as i8);
        assert_eq!(profile.wet_gain, volume_boss_dsp::get_sound_3d_mode_profile(mode as u8).wet_gain);
    }
}

#[allow(clippy::too_many_arguments)]
fn show_studio_horizontal_slider(
    ui: &mut egui::Ui,
    total_w: f32,
    value: &mut f32,
    min: f32,
    max: f32,
    reset_val: f32,
    label: &str,
    readout: &str,
    bipolar: bool,
    tooltip: &str,
) -> bool {
    let mut changed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(total_w, 22.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_sized(
                [88.0, 18.0],
                egui::Label::new(
                    RichText::new(label)
                        .size(10.0)
                        .color(Color32::from_rgb(220, 224, 232)),
                )
                .truncate(),
            );
            let val_w = 50.0_f32;
            let bar_w = (ui.available_width() - val_w - 6.0).max(80.0);
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(bar_w, 20.0), egui::Sense::click_and_drag());
            let track = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 4.0, rect.center().y - 2.5),
                egui::pos2(rect.right() - 4.0, rect.center().y + 2.5),
            );
            if (response.clicked() || response.dragged())
                && let Some(pos) = response.interact_pointer_pos()
            {
                let t = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
                let next = min + t * (max - min);
                if (next - *value).abs() > 1e-4 {
                    *value = next;
                    changed = true;
                }
            }
            if response.double_clicked() && (*value - reset_val).abs() > 1e-4 {
                *value = reset_val;
                changed = true;
            }
            if response.hovered() {
                let wheel = ui.input(|i| i.raw_scroll_delta.y);
                if wheel.abs() > 0.1 {
                    let step = (max - min) * 0.05 * if wheel > 0.0 { 1.0 } else { -1.0 };
                    let next = (*value + step).clamp(min, max);
                    if (next - *value).abs() > 1e-4 {
                        *value = next;
                        changed = true;
                    }
                }
            }
            let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);
            paint_horizontal_bar(
                ui,
                track,
                norm,
                bipolar,
                true,
                response.hovered() || response.dragged(),
            );
            ui.add_sized(
                [val_w, 18.0],
                egui::Label::new(
                    RichText::new(readout)
                        .size(10.0)
                        .strong()
                        .color(if bipolar {
                            Color32::from_rgb(110, 225, 255)
                        } else {
                            GOLD_BRIGHT
                        }),
                )
                .truncate(),
            );
            response.on_hover_text(tooltip);
        },
    );
    changed
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum VerticalSliderKind {
    Percent100,
    Percent200,
    Speed,
    Volume,
    Duration(&'static str),
}

fn show_dubbing_lines(ui: &mut egui::Ui, heard: &str, translated: &str) {
    #[cfg(windows)]
    let render_script_line = |ui: &mut egui::Ui, raw: &str, size: f32, strong: bool, color: Option<Color32>| {
        if script_line::show(ui, raw, size, strong, color.unwrap_or_else(||ui.visuals().text_color())) { return; }
        let shaped = dubbing::shape_for_visual_display(raw);
        let mut rich = RichText::new(shaped).size(size);
        if strong {
            rich = rich.strong();
        }
        if let Some(c) = color {
            rich = rich.color(c);
        }
        if dubbing::is_rtl_text(raw) {
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                ui.add(egui::Label::new(rich).wrap());
            });
        } else {
            ui.add(egui::Label::new(rich).wrap());
        }
    };
    #[cfg(not(windows))]
    let render_script_line = |ui: &mut egui::Ui, raw: &str, size: f32, strong: bool, color: Option<Color32>| {
        let mut rich = RichText::new(raw).size(size);
        if strong {
            rich = rich.strong();
        }
        if let Some(c) = color {
            rich = rich.color(c);
        }
        ui.add(egui::Label::new(rich).wrap());
    };

    if !heard.trim().is_empty() {
        render_script_line(ui, heard, 9.5, false, None);
    }
    if !translated.trim().is_empty() {
        render_script_line(ui, translated, 10.0, true, Some(GOLD_BRIGHT));
    }
}

fn show_vertical_slider(
    ui: &mut egui::Ui,
    value: &mut u32,
    label: &str,
    kind: VerticalSliderKind,
    tooltip: Option<&str>,
) -> bool {
    let enabled = ui.is_enabled();
    let mut changed = false;
    ui.add_space(2.0);
    ui.add(
        egui::Label::new(RichText::new(label).size(9.5).strong().color(if enabled {
            Color32::from_rgb(220, 224, 230)
        } else {
            MUTED
        }))
        .wrap_mode(egui::TextWrapMode::Extend),
    );
    ui.add_space(2.0);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(26.0, 44.0),
        if enabled {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled
        && (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let t = (1.0 - (pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        let new_value = match kind {
            VerticalSliderKind::Volume | VerticalSliderKind::Duration(_) => {
                (t * 100.0).round() as u32
            }
            VerticalSliderKind::Percent100 => {
                if t <= 0.08 {
                    0
                } else {
                    let manual = ((t - 0.08) / 0.92).clamp(0.0, 1.0);
                    (1.0 + manual * 99.0).round() as u32
                }
            }
            VerticalSliderKind::Speed => {
                if t <= 0.08 {
                    0
                } else {
                    let manual = ((t - 0.08) / 0.92).clamp(0.0, 1.0);
                    (75.0 + manual * 125.0).round() as u32
                }
            }
            VerticalSliderKind::Percent200 => {
                if t <= 0.08 {
                    0
                } else {
                    let manual = ((t - 0.08) / 0.92).clamp(0.0, 1.0);
                    (25.0 + manual * 175.0).round() as u32
                }
            }
        };
        if *value != new_value {
            *value = new_value;
            changed = true;
        }
    }
    if enabled && response.double_clicked() {
        let reset_val = 0;
        if *value != reset_val {
            *value = reset_val;
            changed = true;
        }
    }
    if enabled && response.hovered() {
        let scroll = ui.input(|input| input.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let step = if scroll > 0.0 { 5 } else { -5 };
            let next = match kind {
                VerticalSliderKind::Volume | VerticalSliderKind::Duration(_) => {
                    (*value as i32 + step).clamp(0, 100) as u32
                }
                VerticalSliderKind::Speed => {
                    if *value == 0 && scroll > 0.0 {
                        100
                    } else if *value <= 75 && scroll < 0.0 {
                        0
                    } else {
                        (*value as i32 + step).clamp(75, 200) as u32
                    }
                }
                VerticalSliderKind::Percent200 => {
                    if *value == 0 && scroll > 0.0 {
                        100
                    } else if *value <= 25 && scroll < 0.0 {
                        0
                    } else {
                        (*value as i32 + step).clamp(25, 200) as u32
                    }
                }
                VerticalSliderKind::Percent100 => {
                    if *value == 0 && scroll > 0.0 {
                        10
                    } else if *value <= 5 && scroll < 0.0 {
                        0
                    } else {
                        (*value as i32 + step).clamp(0, 100) as u32
                    }
                }
            };
            if *value != next {
                *value = next;
                changed = true;
            }
        }
    }

    let track_x = rect.center().x;
    let track = egui::Rect::from_min_max(
        egui::pos2(track_x - 2.5, rect.top() + 4.0),
        egui::pos2(track_x + 2.5, rect.bottom() - 4.0),
    );
    let t = match kind {
        VerticalSliderKind::Volume | VerticalSliderKind::Duration(_) => {
            (*value as f32 / 100.0).clamp(0.0, 1.0)
        }
        VerticalSliderKind::Percent100 => {
            if *value == 0 {
                0.0
            } else {
                0.08 + ((*value as f32 - 1.0) / 99.0).clamp(0.0, 1.0) * 0.92
            }
        }
        VerticalSliderKind::Speed => {
            if *value == 0 {
                0.0
            } else {
                0.08 + ((*value as f32 - 75.0) / 125.0).clamp(0.0, 1.0) * 0.92
            }
        }
        VerticalSliderKind::Percent200 => {
            if *value == 0 {
                0.0
            } else {
                0.08 + ((*value as f32 - 25.0) / 175.0).clamp(0.0, 1.0) * 0.92
            }
        }
    };
    let thumb_y = track.bottom() - t * track.height();
    let painter = ui.painter();
    painter.rect_filled(
        track,
        egui::CornerRadius::same(2),
        Color32::from_rgb(24, 26, 32),
    );
    if *value != 0 {
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(track.left(), thumb_y), track.right_bottom()),
            egui::CornerRadius::same(2),
            GOLD,
        );
    }
    let thumb = egui::Rect::from_center_size(egui::pos2(track_x, thumb_y), Vec2::new(19.0, 8.0));
    painter.rect_filled(
        thumb,
        egui::CornerRadius::same(3),
        Color32::from_rgb(225, 228, 233),
    );
    if response.hovered() || response.dragged() {
        painter.rect_stroke(
            thumb.expand(1.5),
            egui::CornerRadius::same(4),
            Stroke::new(1.0_f32, GOLD_BRIGHT),
            egui::StrokeKind::Outside,
        );
    }
    ui.add_space(2.0);
    let display = match kind {
        VerticalSliderKind::Volume => format!("{value}%"),
        VerticalSliderKind::Duration(suffix) => format!("{value}{suffix}"),
        VerticalSliderKind::Percent100 => {
            if *value == 0 {
                "Auto".to_owned()
            } else {
                format!("{value}%")
            }
        }
        VerticalSliderKind::Speed => {
            if *value == 0 {
                "Auto".to_owned()
            } else {
                format!("{:.2}x", *value as f32 / 100.0)
            }
        }
        VerticalSliderKind::Percent200 => {
            if *value == 0 {
                "Auto".to_owned()
            } else {
                format!("{value}%")
            }
        }
    };
    let label_color = if *value == 0 { GOLD_BRIGHT } else { MUTED };
    ui.label(RichText::new(display).size(10.0).color(label_color));
    if let Some(tip) = tooltip {
        response.on_hover_text(tip);
    } else if kind == VerticalSliderKind::Speed {
        response.on_hover_text("Speed: Auto or 0.75x–2.00x");
    } else if kind == VerticalSliderKind::Percent200 {
        response.on_hover_text("Volume: Auto or 25%–200%");
    } else {
        response.on_hover_text("Intensity: 1%–100%");
    }
    changed
}

#[allow(dead_code)]
fn show_dubbing_vertical_slider(
    ui: &mut egui::Ui,
    value: &mut u32,
    label: &str,
    speed: bool,
) -> bool {
    show_vertical_slider(
        ui,
        value,
        label,
        if speed {
            VerticalSliderKind::Speed
        } else {
            VerticalSliderKind::Percent100
        },
        None,
    )
}

fn show_eq_slider(ui: &mut egui::Ui, value: &mut f32, band_name: &str) -> bool {
    let mut changed = false;
    let enabled = ui.is_enabled();

    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // 1. Frequency Label
        let label_color = if enabled {
            Color32::from_rgb(220, 224, 230)
        } else {
            Color32::from_rgb(110, 115, 125)
        };
        ui.label(
            RichText::new(band_name)
                .size(10.5)
                .strong()
                .color(label_color),
        );
        ui.add_space(2.0);

        // 2. HD Studio Vertical Slider
        let slider_w = 26.0_f32;
        let slider_h = 90.0_f32;
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(slider_w, slider_h),
            if enabled {
                egui::Sense::click_and_drag()
            } else {
                egui::Sense::hover()
            },
        );

        if enabled && (response.clicked() || response.dragged()) {
            response.request_focus();
            if let Some(pos) = response.interact_pointer_pos() {
                let t = 1.0 - ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                let new_val = (-12.0 + t * 24.0).round();
                if (*value - new_val).abs() > 0.01 {
                    *value = new_val;
                    changed = true;
                }
            }
        }

        if enabled && response.double_clicked() {
            *value = 0.0;
            changed = true;
        }

        if enabled && response.has_focus() {
            ui.input(|input| {
                if input.key_pressed(egui::Key::ArrowUp) || input.key_pressed(egui::Key::ArrowRight)
                {
                    *value = (*value + 1.0).min(12.0);
                    changed = true;
                } else if input.key_pressed(egui::Key::ArrowDown)
                    || input.key_pressed(egui::Key::ArrowLeft)
                {
                    *value = (*value - 1.0).max(-12.0);
                    changed = true;
                } else if input.key_pressed(egui::Key::Home) {
                    *value = 0.0;
                    changed = true;
                }
            });
        }

        // Draw HD Custom Visuals
        let painter = ui.painter();
        let track_width = 5.0_f32;
        let track_x = rect.center().x;
        let track_top = rect.top() + 4.0;
        let track_bottom = rect.bottom() - 4.0;
        let track_rect = egui::Rect::from_min_max(
            egui::pos2(track_x - track_width / 2.0, track_top),
            egui::pos2(track_x + track_width / 2.0, track_bottom),
        );
        let zero_y = track_rect.center().y;

        // Background track: deep dark pill
        painter.rect_filled(
            track_rect,
            egui::CornerRadius::same(2),
            if enabled {
                Color32::from_rgb(24, 26, 32)
            } else {
                Color32::from_rgb(18, 19, 23)
            },
        );

        // Center 0 dB reference notch tick
        painter.hline(
            (track_x - 6.0)..=(track_x + 6.0),
            zero_y,
            Stroke::new(
                1.0_f32,
                if enabled {
                    Color32::from_rgb(75, 80, 92)
                } else {
                    Color32::from_rgb(45, 48, 55)
                },
            ),
        );

        // Calculate thumb y position
        let norm = ((*value + 12.0) / 24.0).clamp(0.0, 1.0);
        let thumb_y = track_rect.bottom() - norm * track_rect.height();

        // Active fill from zero_y to thumb_y
        if enabled && (*value).abs() > 0.05 {
            let fill_color = if *value > 0.0 {
                GOLD
            } else {
                Color32::from_rgb(180, 150, 45)
            };
            let (top_y, bot_y) = if *value > 0.0 {
                (thumb_y, zero_y)
            } else {
                (zero_y, thumb_y)
            };
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(track_x - track_width / 2.0, top_y),
                    egui::pos2(track_x + track_width / 2.0, bot_y),
                ),
                egui::CornerRadius::same(1),
                fill_color,
            );
        }

        // Thumb handle: sleek studio pill
        let handle_rect =
            egui::Rect::from_center_size(egui::pos2(track_x, thumb_y), Vec2::new(18.0, 9.0));

        let handle_fill = if !enabled {
            Color32::from_rgb(90, 94, 102)
        } else if response.has_focus() {
            GOLD_BRIGHT
        } else if response.hovered() {
            Color32::from_rgb(250, 252, 255)
        } else {
            Color32::from_rgb(225, 228, 235)
        };

        painter.rect(
            handle_rect,
            egui::CornerRadius::same(3),
            handle_fill,
            Stroke::new(1.0_f32, Color32::from_rgb(12, 14, 18)),
            egui::StrokeKind::Inside,
        );

        if enabled && response.has_focus() {
            painter.rect_stroke(
                handle_rect.expand(1.5),
                egui::CornerRadius::same(4),
                Stroke::new(1.0_f32, GOLD),
                egui::StrokeKind::Outside,
            );
        }

        ui.add_space(2.0);

        // 3. Centered dB Readout
        let val_str = if *value > 0.0 {
            format!("+{} dB", value.round() as i32)
        } else {
            format!("{} dB", value.round() as i32)
        };
        let val_color = if !enabled {
            Color32::from_rgb(90, 94, 102)
        } else if value.abs() > 0.05 {
            GOLD
        } else {
            MUTED
        };
        ui.label(RichText::new(val_str).size(10.0).color(val_color));

        if !enabled {
            response.on_hover_text("Equalizer: Disabled");
        }
    });

    changed
}

impl eframe::App for VolumeToolsApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let was_playing = self.stage.playing();
        if !context.style().visuals.dark_mode {
            apply_visual_theme(context, self.oled_mode);
        }

        #[cfg(windows)]
        if self.exit_requested.load(Ordering::Acquire) {
            trace_ui_event("exit_requested");
            self.system_engine.shutdown();
            context.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        } else if context.input(|input| input.viewport().close_requested()) {
            trace_ui_event("close_requested");
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_to_tray(context);
        }

        #[cfg(all(windows, not(feature = "store")))]
        {
            self.drain_update_events(context);
            if self.automatic_updates_enabled && self.last_update_check.elapsed() >= Duration::from_secs(6*3600)
                && matches!(self.update_phase,UpdatePhase::UpToDate{..}|UpdatePhase::Unpublished{..}|UpdatePhase::Error{..})
            {
                self.last_update_check = Instant::now();
                self.update_phase=UpdatePhase::Checking{auto_install:true,manual:false};
                spawn_update_check(context.clone(),self.update_tx.clone(),false,true);
            }
        }
        #[cfg(windows)]
        while let Ok(result) = self.dns_rx.try_recv() {
            self.dns_updating = false;
            match result {
                Ok(mode) => {
                    self.dns_mode = mode;
                    self.dns_error = None;
                }
                Err(error) => {
                    self.dns_mode = dns::current_mode();
                    self.dns_error = Some(error);
                }
            }
        }

        let toggle_dubbing_hotkey = context.input(|input| {
            input.modifiers.ctrl && input.modifiers.shift && input.key_pressed(egui::Key::D)
        });
        if toggle_dubbing_hotkey {
            self.toggle_live_dubbing();
        }

        #[cfg(windows)]
        if !tray::is_window_visible() {
            self.drain_audio_updates();
            return;
        }

        #[cfg(windows)]
        {
            self.dubbing_active = is_dubbing_active();
            if self.dubbing_active {
                ensure_extended_ui_fonts(context);
            }
            if audio_router_required(self.routing_enabled, self.dubbing_active) {
                self.refresh_direct_drive_telemetry();
            } else {
                self.direct_drive_telemetry = None;
                self.overload_history = OverloadHistory::default();
            }
            if self.routing_enabled {
                // The main stage also displays the live input and renderer state.
                let interval = if self.sound_3d_enabled && !self.translator_settings_open {
                    Duration::from_millis(33)
                } else if self.translator_settings_open {
                    Duration::from_millis(200)
                } else {
                    Duration::from_millis(1000)
                };
                request_repaint_after_if_visible(context, interval);
            }
        }

        if self.dubbing_active {
            request_repaint_after_if_visible(context, Duration::from_millis(200));
        }

        #[cfg(windows)]
        {
            // Recheck even when all meters are idle and Windows moves the taskbar.
            let interval = Duration::from_millis(350);
            if self.last_fit_check.is_none_or(|t| t.elapsed() >= interval) {
                self.last_fit_check = Some(Instant::now());
                window_fit::apply(context, self.main_hwnd);
            }
            request_repaint_after_if_visible(context, interval);
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme_colors(self.oled_mode).0)
                    .inner_margin(egui::Margin {
                        left: 20,
                        right: 20,
                        top: 14,
                        bottom: 14,
                    }),
            )
            .show(context, |ui| {
                // Keep the four primary rounded cards on one shared width. Some
                // controls (notably dubbing and EQ) have large intrinsic sizes,
                // so cap the scroll area's content instead of letting them widen it.
                let content_width = ui.available_width();

                // Top-Right Corner Drag Grip
                let win_rect = ui.ctx().content_rect();
                let top_right = win_rect.right_top();
                let corner_size = 22.0_f32;
                let corner_drag = ui.interact(
                    egui::Rect::from_min_max(
                        egui::pos2(top_right.x - corner_size, top_right.y),
                        egui::pos2(top_right.x, top_right.y + corner_size),
                    ),
                    ui.id().with("window_top_right_corner_drag"),
                    egui::Sense::drag(),
                );
                if corner_drag.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                if corner_drag.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    context.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                let is_corner_active = corner_drag.hovered() || corner_drag.dragged();
                let corner_color = if is_corner_active { GOLD_BRIGHT } else { GOLD };
                let p_left = egui::pos2(top_right.x - corner_size, top_right.y);
                let p_down = egui::pos2(top_right.x, top_right.y + corner_size);
                let painter = ui.painter();
                painter.add(egui::Shape::convex_polygon(
                    vec![p_left, top_right, p_down],
                    corner_color,
                    Stroke::NONE,
                ));
                let stroke_grip = Stroke::new(1.3_f32, Color32::from_rgb(22, 24, 30));
                painter.line_segment(
                    [
                        egui::pos2(top_right.x - 13.0, top_right.y + 4.0),
                        egui::pos2(top_right.x - 4.0, top_right.y + 13.0),
                    ],
                    stroke_grip,
                );
                painter.line_segment(
                    [
                        egui::pos2(top_right.x - 8.0, top_right.y + 3.0),
                        egui::pos2(top_right.x - 3.0, top_right.y + 8.0),
                    ],
                    stroke_grip,
                );

                let title_bar = egui::Frame::new().inner_margin(egui::Margin {
                    left: 0,
                    right: 0,
                    top: 0,
                    bottom: 4,
                });
                title_bar.show(ui, |ui| self.show_title_bar(context, ui));
                ui.add(egui::Separator::default().spacing(1.0));

                let card_width = APP_CARD_WIDTH.min(content_width);

                #[cfg(windows)]
                let settings_open = self.translator_settings_open;
                #[cfg(not(windows))]
                let settings_open = false;
                let studio_open = self.sound_3d_studio_open && !settings_open;
                // Keep the title bar reachable and preserve a separate scroll offset per page.
                use egui::scroll_area::ScrollSource;
                egui::ScrollArea::vertical()
                    .id_salt(("app-body", settings_open, studio_open))
                    .auto_shrink([false,false])
                    .scroll_source(ScrollSource::SCROLL_BAR | ScrollSource::MOUSE_WHEEL)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(6.0);
                            #[cfg(windows)]
                            if settings_open {
                                self.show_settings_cards(ui, card_width);
                                return;
                            }
                            if studio_open {
                                self.show_sound_3d_studio(ui, card_width);
                            } else {
                                #[cfg(windows)]
                                self.show_fixed_card(ui, card_width, 40.0, Self::render_feature_switches);
                                ui.add_space(4.0);
                                self.show_volume_card(ui, card_width);
                                ui.add_space(4.0);
                                self.show_sound_3d_card(ui, card_width);
                                ui.add_space(4.0);
                                self.show_live_dubbing_card(ui, card_width);
                                ui.add_space(4.0);
                                self.show_equalizer(ui, card_width);
                            }
                            ui.add_space(4.0);
                        });
                    });
            });

        self.stage.update(self.sound_3d_enabled);
        let next_stage_params = self.stage.packed_stage_params(self.sound_3d_enabled);
        let next_stage_bands = self.stage.packed_stage_bands(self.sound_3d_enabled);
        let next_stage_band_elevs = self.stage.packed_stage_band_elevs(self.sound_3d_enabled);
        if was_playing != self.stage.playing()
            || next_stage_params != self.last_stage_params
            || next_stage_bands != self.last_stage_bands
            || next_stage_band_elevs != self.last_stage_band_elevs
        {
            self.apply_eq();
            if next_stage_params != self.last_stage_params
                || next_stage_bands != self.last_stage_bands
                || next_stage_band_elevs != self.last_stage_band_elevs
            {
                self.apply_stage_params();
            }
        }

        #[cfg(windows)]
        {
            self.drain_audio_updates();
            while let Ok((polled_dns, polled_startup)) = self.sys_poll_rx.try_recv() {
                if !self.dns_updating {
                    self.dns_mode = polled_dns;
                }
                if let Some(enabled) = polled_startup {
                    self.launch_on_startup = enabled;
                }
            }

        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        #[cfg(windows)]
        {
            trace_ui_event("on_exit");
            engines::DUB_ENGINE.set_active(false);
        }
        self.shutdown_audio_worker();
    }
}

impl Drop for VolumeToolsApp {
    fn drop(&mut self) {
        #[cfg(windows)]
        self.system_engine.shutdown();
        self.shutdown_audio_worker();
    }
}

impl VolumeToolsApp {
    fn shutdown_audio_worker(&mut self) {
        #[cfg(windows)]
        {
            if let Some(handle) = self.audio_worker.take() {
                engines::AUDIO_ENGINE.stop_and_restore_default();
                self.hotkey_controller.take();
                let _ = self
                    .audio_event_tx
                    .send(WorkerEvent::UserCommand(AudioCommand::Shutdown));
                let _ = handle.join();
            }
        }
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn spawn_audio_worker(
    context: egui::Context,
    shared_volume: Arc<hotkeys::SharedVolumeState>,
    initial_volume: u16,
    initial_settings: engine_control::AudiophileControlSettings,
    initial_muted: bool,
    initial_endpoint_id: Option<String>,
    has_adopted_device: bool,
    initial_error: Option<String>,
) -> (
    Sender<WorkerEvent>,
    Receiver<AudioStatus>,
    thread::JoinHandle<()>,
) {
    let (event_tx, event_rx) = mpsc::channel();
    let (status_tx, status_rx) = mpsc::channel();
    let worker_tx = event_tx.clone();
    let handle = thread::spawn(move || {
        run_audio_worker(
            context,
            shared_volume,
            worker_tx,
            event_rx,
            status_tx,
            initial_volume,
            initial_settings,
            initial_muted,
            initial_endpoint_id,
            has_adopted_device,
            initial_error,
        );
    });
    (event_tx, status_rx, handle)
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn run_audio_worker(
    context: egui::Context,
    shared_volume: Arc<hotkeys::SharedVolumeState>,
    notify_tx: Sender<WorkerEvent>,
    event_rx: Receiver<WorkerEvent>,
    status_tx: Sender<AudioStatus>,
    initial_volume: u16,
    initial_settings: engine_control::AudiophileControlSettings,
    mut last_muted: bool,
    initial_endpoint_id: Option<String>,
    mut has_adopted_device: bool,
    initial_error: Option<String>,
) {
    const POLL_INTERVAL: Duration = Duration::from_millis(500);

    struct StatusReporter<'a> {
        context: &'a egui::Context,
        status_tx: &'a Sender<AudioStatus>,
        last_error: Option<String>,
    }

    impl StatusReporter<'_> {
        fn send(&mut self, seq: u64, volume_percent: Option<u16>, error: Option<String>) {
            self.last_error = error.clone();
            if self
                .status_tx
                .send(AudioStatus {
                    seq,
                    volume_percent,
                    error,
                })
                .is_ok()
            {
                request_repaint_if_visible(self.context);
            }
        }

        fn send_error_if_changed(&mut self, seq: u64, error: String) {
            if self.last_error.as_deref() != Some(error.as_str()) {
                self.send(seq, None, Some(error));
            }
        }

        fn sync_error(&mut self, seq: u64, error: Option<String>) {
            if error != self.last_error {
                self.send(seq, None, error);
            }
        }
    }

    fn detach_endpoint(
        callback_reg: &mut Option<audio::VolumeCallbackRegistration>,
        system_audio: &mut Option<audio::SystemAudio>,
    ) {
        drop(callback_reg.take());
        drop(system_audio.take());
    }

    fn attach_endpoint(
        notify_tx: &Sender<WorkerEvent>,
        callback_reg: &mut Option<audio::VolumeCallbackRegistration>,
        system_audio: &mut Option<audio::SystemAudio>,
    ) -> Result<(), String> {
        detach_endpoint(callback_reg, system_audio);
        let audio = audio::SystemAudio::new()?;
        let tx = notify_tx.clone();
        if let Ok(reg) = audio.register_volume_callback(move |scalar_percent, muted| {
            let _ = tx.send(WorkerEvent::SystemNotify {
                scalar_percent,
                muted,
            });
        }) {
            *callback_reg = Some(reg);
        }
        *system_audio = Some(audio);
        Ok(())
    }

    let _com_mta = audio::ComMtaGuard::enter();
    let endpoint_notify_tx = notify_tx.clone();
    let _endpoint_notify_reg = audio::register_endpoint_notifications(move |default_changed| {
        volume_tools_router::notify_output_change();
        // Classify the new endpoint in the worker before touching gain. The router itself makes
        // the Volume Tools virtual endpoint the default; treating that hand-off like a physical
        // device switch briefly forced unity gain and could permanently collapse 1000% to 100%.
        let _ = endpoint_notify_tx.send(WorkerEvent::EndpointReset { default_changed });
    })
    .ok();
    let mut engine_control = engine_control::EngineControl::default();
    // A forced shutdown during dialogue can leave a speech mask in the
    // shared file. It must not attenuate the next ordinary playback session.
    if !load_dubbing_setting() {
        let _ = engine_control.set_mask_percent(0);
    }
    // Publish the output mode before restoring a saved boost, including when
    // the settings card is never opened.
    let initial_params = initial_settings.pack();
    let mut cached_audiophile = Some(initial_params);
    let mut audiophile_dirty = engine_control.set_audiophile_params(initial_params).is_err();
    if !audiophile_dirty {
        let _ = engine_control.set_boost(display_boost_percent(initial_volume));
    }
    let mut system_audio: Option<audio::SystemAudio> = None;
    let mut callback_reg: Option<audio::VolumeCallbackRegistration> = None;
    let _ = attach_endpoint(&notify_tx, &mut callback_reg, &mut system_audio);

    let mut desired_volume: u16 = initial_volume;
    let mut current_endpoint_id: Option<String> = initial_endpoint_id.clone();
    if let Some(ref ep_id) = initial_endpoint_id {
        ensure_endpoint_registered(ep_id);
    }
    let mut reporter = StatusReporter {
        context: &context,
        status_tx: &status_tx,
        last_error: initial_error,
    };
    let mut cached_eq: Option<u32> = None;
    let mut eq_dirty = false;
    let mut cached_3d_params: Option<u32> = None;
    let mut p3d_dirty = false;
    let mut cached_3d_ext: Option<u32> = None;
    let mut p3d_ext_dirty = false;
    let mut cached_custom_profile: Option<(u32, u32)> = None;
    let mut custom_dirty = false;
    let mut cached_stage_params: Option<u32> = None;
    let mut sp_dirty = false;
    let mut cached_stage_bands: Option<u32> = None;
    let mut sb_dirty = false;
    let mut cached_stage_elevs: Option<u32> = None;
    let mut se_dirty = false;
    let mut cached_hrtf_profile: Option<u32> = None;
    let mut hrtf_dirty = false;
    loop {
        let mut pending_command: Option<(u64, VolumeRequest)> = None;
        let mut pending_notify: Option<(u16, bool)> = None;
        let mut pending_endpoint_reset: Option<bool> = None;
        let first_event = match event_rx.recv_timeout(POLL_INTERVAL) {
            Ok(event) => Some(event),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                detach_endpoint(&mut callback_reg, &mut system_audio);
                let _ = engine_control.set_boost(100);
                return;
            }
        };

        // Keep servicing audio commands even during a device notification storm.
        for event in first_event.into_iter().chain(event_rx.try_iter()).take(128) {
            match event {
                WorkerEvent::UserCommand(AudioCommand::Shutdown) => {
                    detach_endpoint(&mut callback_reg, &mut system_audio);
                    let _ = engine_control.set_boost(100);
                    return;
                }
                WorkerEvent::EqCommand(packed_eq) => {
                    cached_eq = Some(packed_eq);
                    eq_dirty = true;
                }
                WorkerEvent::Sound3dParamsCommand(packed_3d) => {
                    cached_3d_params = Some(packed_3d);
                    p3d_dirty = true;
                }
                WorkerEvent::Sound3dExtCommand(packed_ext) => {
                    cached_3d_ext = Some(packed_ext);
                    p3d_ext_dirty = true;
                }
                WorkerEvent::Sound3dCustomProfileCommand(lo, hi) => {
                    cached_custom_profile = Some((lo, hi));
                    custom_dirty = true;
                }
                WorkerEvent::HrtfProfileCommand(profile_id) => {
                    cached_hrtf_profile = Some(profile_id);
                    hrtf_dirty = true;
                }
                WorkerEvent::StageParamsCommand(packed_stage) => {
                    cached_stage_params = Some(packed_stage);
                    sp_dirty = true;
                }
                WorkerEvent::StageBandsCommand(packed_bands) => {
                    cached_stage_bands = Some(packed_bands);
                    sb_dirty = true;
                }
                WorkerEvent::StageBandElevsCommand(packed_elevs) => {
                    cached_stage_elevs = Some(packed_elevs);
                    se_dirty = true;
                }
                WorkerEvent::AudiophileParamsCommand(packed) => {
                    cached_audiophile = Some(packed);
                    audiophile_dirty = true;
                }
                WorkerEvent::UserCommand(AudioCommand::SetVolume { seq, request }) => {
                    if pending_command.is_none_or(|(prev_seq, _)| seq >= prev_seq) {
                        pending_command = Some((seq, request));
                    }
                }
                WorkerEvent::SystemNotify {
                    scalar_percent,
                    muted,
                } => {
                    pending_notify = Some((scalar_percent, muted));
                }
                WorkerEvent::EndpointReset { default_changed } => {
                    pending_notify = None;
                    pending_endpoint_reset =
                        Some(pending_endpoint_reset.unwrap_or(false) || default_changed);
                }
                WorkerEvent::Wake => {}
            }
        }

        // Above 100% the virtual endpoint is intentionally pinned at unity, so Windows cannot
        // report a volume-up key through its scalar callback. The hotkey thread queues the actual
        // key direction; consume it here through the same serialized command path as UI changes.
        let volume_key_delta = shared_volume.take_volume_key_delta();
        if volume_key_delta != 0
            && !matches!(pending_command, Some((_, VolumeRequest::Toggle { restore: None })))
        {
            // The default may have changed in this batch. Apply keys only after
            // reattaching below, so a stale virtual level cannot raise a new device.
            let base = match pending_command {
                Some((_, VolumeRequest::Set(value))) => value,
                Some((_, VolumeRequest::Toggle { restore: Some(value) })) => value,
                _ => desired_volume,
            };
            pending_command = Some((shared_volume.next_seq(), VolumeRequest::Keys {
                base,
                delta: volume_key_delta,
            }));
        }

        // A router default-device notification can arrive in the same batch as a slider click.
        // The user command already revalidates/re-attaches the endpoint, so let it win instead of
        // silently dropping (for example) a 1000% request and reporting the endpoint's raw 100%.
        if pending_command.is_some() {
            pending_endpoint_reset = None;
            pending_notify = None;
        }

        fn flush_cached<T: Copy, E>(
            dirty: &mut bool,
            cached: Option<T>,
            send: impl FnOnce(T) -> std::result::Result<(), E>,
        ) {
            if *dirty
                && let Some(v) = cached
                && send(v).is_ok()
            {
                *dirty = false;
            }
        }
        flush_cached(&mut eq_dirty, cached_eq, |v| engine_control.set_eq(v));
        flush_cached(&mut p3d_dirty, cached_3d_params, |v| {
            engine_control.set_3d_params(v)
        });
        flush_cached(&mut p3d_ext_dirty, cached_3d_ext, |v| {
            engine_control.set_3d_ext(v)
        });
        flush_cached(&mut custom_dirty, cached_custom_profile, |(lo, hi)| {
            engine_control.set_custom_3d_profile(lo, hi)
        });
        flush_cached(&mut sp_dirty, cached_stage_params, |v| {
            engine_control.set_stage_params(v)
        });
        flush_cached(&mut sb_dirty, cached_stage_bands, |v| {
            engine_control.set_stage_bands(v)
        });
        flush_cached(&mut se_dirty, cached_stage_elevs, |v| {
            engine_control.set_stage_band_elevs(v)
        });
        flush_cached(&mut hrtf_dirty, cached_hrtf_profile, |v| {
            engine_control.set_hrtf_profile(v)
        });
        flush_cached(&mut audiophile_dirty, cached_audiophile, |v| {
            engine_control.set_audiophile_params(v)
        });

        if let Some(default_changed) = pending_endpoint_reset {
            if default_changed && desired_volume > 100 {
                shared_volume.hide_osd();
            }

            let still_current = system_audio
                .as_ref()
                .is_some_and(|audio| audio.is_default_endpoint_current().unwrap_or(false));
            if (system_audio.is_none() || !still_current)
                && let Err(error) =
                    attach_endpoint(&notify_tx, &mut callback_reg, &mut system_audio)
            {
                if current_endpoint_id.is_some() || has_adopted_device || desired_volume > 100 {
                    // A missing endpoint is not a volume command. Keep the
                    // request while silencing the unavailable route.
                    current_endpoint_id = None;
                    shared_volume.set_endpoint_state(false, last_muted, desired_volume);
                    let _ = engine_control.set_boost(0);
                    let seq = shared_volume.next_seq();
                    reporter.send(seq, Some(desired_volume), Some(error));
                } else {
                    reporter.send_error_if_changed(shared_volume.current_seq(), error);
                }
                continue;
            }

            if system_audio.is_some() {
                let state_result = system_audio
                    .as_ref()
                    .ok_or_else(|| "could not find the default audio output".to_owned())
                    .and_then(|audio| audio.state())
                    .or_else(|_| {
                        attach_endpoint(&notify_tx, &mut callback_reg, &mut system_audio)?;
                        system_audio
                            .as_ref()
                            .ok_or_else(|| "could not find the default audio output".to_owned())?
                            .state()
                    });
                match state_result {
                    Ok((raw_vol, muted)) => {
                        let Some(audio) = system_audio.as_ref() else {
                            continue;
                        };
                        let audio_id = audio.endpoint_id();
                        let endpoint_changed = current_endpoint_id.as_deref() != Some(audio_id);
                        if endpoint_changed {
                            ensure_endpoint_registered(audio_id);
                        }
                        let virtual_endpoint = audio.is_virtual_output();
                        if (default_changed || endpoint_changed) && !virtual_endpoint {
                            engine_control::EngineControl::force_unity_boost();
                        }
                        current_endpoint_id = Some(audio_id.to_owned());
                        has_adopted_device = true;
                        let target = device_switch_volume(
                            desired_volume,
                            default_changed || endpoint_changed,
                            virtual_endpoint,
                            raw_vol,
                            muted,
                        );
                        if let Some(next_vol) = target {
                            let changed = next_vol != desired_volume
                                || muted != last_muted
                                || endpoint_changed;
                            desired_volume = next_vol;
                            let _ = engine_control.set_boost(display_boost_percent(next_vol));
                            let error = mirror_virtual_level(audio, virtual_endpoint, next_vol, raw_vol, muted);
                            last_muted = muted;
                            let shown = if virtual_endpoint {
                                next_vol
                            } else {
                                effective_system_volume(raw_vol, muted)
                            };
                            shared_volume.set_endpoint_state(true, muted, shown);
                            if changed || reporter.last_error != error {
                                let seq = shared_volume.next_seq();
                                reporter.send(seq, Some(next_vol), error);
                            }
                        } else if reporter.last_error.is_some() {
                            reporter.sync_error(shared_volume.current_seq(), None);
                        }
                    }
                    Err(error) => {
                        current_endpoint_id = None;
                        detach_endpoint(&mut callback_reg, &mut system_audio);
                        shared_volume.set_endpoint_state(false, last_muted, desired_volume);
                        let _ = engine_control.set_boost(0);
                        reporter.send_error_if_changed(shared_volume.current_seq(), error);
                    }
                }
            }
            continue;
        }

        if let Some((seq, request)) = pending_command {
            desired_volume = match request {
                VolumeRequest::Set(value) => value,
                VolumeRequest::Toggle { .. } => desired_volume.min(100),
                VolumeRequest::Keys { .. } => desired_volume,
            };
            has_adopted_device = true;

            let still_current = system_audio
                .as_ref()
                .is_some_and(|audio| audio.is_default_endpoint_current().unwrap_or(false));
            if !still_current
                && let Err(error) =
                    attach_endpoint(&notify_tx, &mut callback_reg, &mut system_audio)
            {
                current_endpoint_id = None;
                shared_volume.set_endpoint_state(false, last_muted, desired_volume);
                let _ = engine_control.set_boost(0);
                reporter.send(seq, Some(desired_volume), Some(error));
                continue;
            }

            let Some(audio) = system_audio.as_ref() else {
                continue;
            };
            current_endpoint_id = Some(audio.endpoint_id().to_owned());

            let route_active = audio.is_virtual_output();
            let (raw_vol, muted) = match audio.state() {
                Ok(state) => state,
                Err(error) => {
                    shared_volume.set_endpoint_state(false, last_muted, desired_volume);
                    let _ = engine_control.set_boost(0);
                    reporter.send(seq, Some(desired_volume), Some(error));
                    continue;
                }
            };
            let (volume_percent, write_endpoint) = request.resolve(route_active, raw_vol, muted);
            desired_volume = volume_percent;
            // Publish the requested gain before checking whether the virtual endpoint has finished
            // becoming the default. Endpoint hand-off is asynchronous: rejecting a 1000% click
            // during that short window used to read the physical device's 100% and permanently
            // collapse the UI/DSP gain back to unity. The physical endpoint remains capped at
            // 100%; the >100% value is harmless until the live router consumes it.
            let boost_result = engine_control.set_boost(display_boost_percent(volume_percent));
            if volume_percent > 100 && !route_active {
                last_muted = muted;
                shared_volume.set_endpoint_state(true, muted, effective_system_volume(raw_vol, muted));
                reporter.send(
                    seq,
                    Some(volume_percent),
                    Some(BOOST_ROUTE_ERROR.to_owned()),
                );
                continue;
            }
            let boost_error = if route_active { boost_result.err() } else { None };
            if volume_percent > 100 && boost_error.is_some() {
                // Keep the requested value visible while the engine/control mapping is coming up.
                // A later endpoint notification or route start will retry the same gain; do not
                // replace it with the physical endpoint's unrelated 0..100% scalar.
                last_muted = muted;
                shared_volume.set_endpoint_state(true, muted, effective_system_volume(raw_vol, muted));
                reporter.send(seq, Some(volume_percent), boost_error);
                continue;
            }

            // Application-loopback capture is upstream of the virtual endpoint's Windows
            // volume, so the endpoint never attenuates the routed audio; the DSP applies the
            // complete 0..N% curve. Mirror the requested level onto the endpoint so the Windows
            // flyout shows the same number and Fn keys step from it (boost pins at 100).
            if let Some(endpoint_percent) = write_endpoint
                && let Err(error) = audio.set_volume_percent(endpoint_percent)
            {
                let (raw, muted) = audio.state().unwrap_or((raw_vol, muted));
                // Even when Windows refuses a mute, keep the virtual DSP silent.
                let actual = if route_active && volume_percent == 0 {
                    0
                } else {
                    effective_system_volume(raw, muted)
                };
                desired_volume = actual;
                last_muted = muted;
                let _ = engine_control.set_boost(actual);
                shared_volume.set_endpoint_state(true, muted, actual);
                let _ = save_volume_setting(actual);
                reporter.send(seq, Some(actual), Some(error));
                continue;
            }
            if !matches!(request, VolumeRequest::Set(_)) {
                let _ = save_volume_setting(volume_percent);
            }
            last_muted = if write_endpoint.is_some() { volume_percent == 0 } else { muted };
            shared_volume.set_endpoint_state(true, last_muted, volume_percent);
            reporter.send(seq, Some(volume_percent), boost_error);
            continue;
        }

        // Verify the active default endpoint (fast COM check on cached enumerator).
        let still_current = system_audio
            .as_ref()
            .is_some_and(|audio| audio.is_default_endpoint_current().unwrap_or(false));
        if !still_current {
            if desired_volume > 100 {
                shared_volume.hide_osd();
            }
            if let Err(error) = attach_endpoint(&notify_tx, &mut callback_reg, &mut system_audio) {
                if current_endpoint_id.is_some() || has_adopted_device {
                    // A missing endpoint is not a volume command. Keep the
                    // request while silencing the unavailable route.
                    current_endpoint_id = None;
                    shared_volume.set_endpoint_state(false, last_muted, desired_volume);
                    let _ = engine_control.set_boost(0);

                }
                reporter.send_error_if_changed(shared_volume.current_seq(), error);
                continue;
            }

            if let Some(audio) = system_audio.as_ref() {
                match audio.state() {
                    Ok((raw_vol, muted)) => {
                        has_adopted_device = true;
                        let audio_id = audio.endpoint_id();
                        let endpoint_changed = current_endpoint_id.as_deref() != Some(audio_id);
                        if endpoint_changed {
                            ensure_endpoint_registered(audio_id);
                        }
                        let virtual_endpoint = audio.is_virtual_output();
                        if !virtual_endpoint {
                            engine_control::EngineControl::force_unity_boost();
                        }
                        let adopted = device_switch_volume(
                            desired_volume,
                            true,
                            virtual_endpoint,
                            raw_vol,
                            muted,
                        )
                        .unwrap_or_else(|| effective_system_volume(raw_vol, muted));
                        current_endpoint_id = Some(audio_id.to_owned());
                        desired_volume = adopted;
                        last_muted = muted;
                        let _ = engine_control.set_boost(display_boost_percent(adopted));
                        let error = mirror_virtual_level(audio, virtual_endpoint, adopted, raw_vol, muted);
                        let shown = if virtual_endpoint {
                            adopted
                        } else {
                            effective_system_volume(raw_vol, muted)
                        };
                        shared_volume.set_endpoint_state(true, muted, shown);
                        let seq = shared_volume.next_seq();
                        reporter.send(seq, Some(adopted), error);
                    }
                    Err(error) => {
                        reporter.send_error_if_changed(shared_volume.current_seq(), error);
                    }
                }
            }
            continue;
        }

        let Some(audio) = system_audio.as_ref() else {
            continue;
        };

        let system_notified = pending_notify.is_some();
        let (raw_vol, muted) = match pending_notify {
            // A delayed callback can describe the previous output or a value
            // superseded by a key press. Only adopt the current endpoint state.
            Some(state) => audio.state().unwrap_or(state),
            None => match audio.state() {
                Ok(state) => state,
                Err(error) => {
                    reporter.send_error_if_changed(shared_volume.current_seq(), error);
                    continue;
                }
            },
        };

        let virtual_endpoint = audio.is_virtual_output();

        if virtual_endpoint && !system_notified && !muted {
            // On startup adopt the displayed value as the DSP gain, then mirror it onto the
            // endpoint (boost pins at 100) so the Windows slider and Fn keys start from the
            // user's actual level instead of a stale value.
            if let Err(error) = engine_control.set_boost(display_boost_percent(desired_volume)) {
                reporter.send_error_if_changed(shared_volume.current_seq(), error);
                continue;
            }
            if let Some(error) = mirror_virtual_level(audio, true, desired_volume, raw_vol, muted) {
                reporter.send_error_if_changed(shared_volume.current_seq(), error);
                continue;
            }
            if desired_volume > 0 && raw_vol != desired_volume.min(100) {
                continue;
            }
        }

        let system_effective = effective_system_volume(raw_vol, muted);
        if !virtual_endpoint && desired_volume > 100 {
            // A pending boost must not hide later changes in Windows' mixer.
            shared_volume.set_endpoint_state(true, muted, system_effective);
        }
        let external = external_volume_change(
            desired_volume,
            system_effective,
            virtual_endpoint,
            system_notified,
        );
        if external.is_some() || muted != last_muted {
            let next_volume = if muted {
                0
            } else {
                external.unwrap_or(system_effective)
            };
            desired_volume = next_volume;
            last_muted = muted;
            let _ = engine_control.set_boost(display_boost_percent(next_volume));
            shared_volume.set_endpoint_state(true, muted, next_volume);
            let error = mirror_virtual_level(audio, virtual_endpoint, next_volume, raw_vol, muted);
            let seq = shared_volume.next_seq();
            reporter.send(seq, Some(next_volume), error);
        } else if reporter.last_error.is_some()
            && (virtual_endpoint || reporter.last_error.as_deref() != Some(BOOST_ROUTE_ERROR))
        {
            reporter.sync_error(shared_volume.current_seq(), None);
        }
    }
}

#[cfg(windows)]
fn mirror_virtual_level(
    audio: &audio::SystemAudio,
    virtual_endpoint: bool,
    requested: u16,
    raw: u16,
    muted: bool,
) -> Option<String> {
    let level = requested.min(100);
    if virtual_endpoint && !muted && level > 0 && raw != level {
        audio.mirror_volume_percent(level).err()
    } else {
        None
    }
}

#[cfg(any(windows, test))]
fn effective_system_volume(system_percent: u16, muted: bool) -> u16 {
    if muted { 0 } else { system_percent.min(100) }
}

#[cfg(windows)]
const BOOST_ROUTE_ERROR: &str =
    "System audio inactive. Volume Tools output unavailable.";

#[cfg(windows)]
// Effects now require explicit opt-in, including on upgrade. Keep the
// old keys and saved bands, rooms and positions intact for the user.
const AMP_ENABLED_VALUE: &str = "OptInAmp";
#[cfg(windows)]
const CLEAN_OUTPUT_VALUE: &str = "CleanOutput";
#[cfg(windows)]
const EQ_ENABLED_VALUE: &str = "OptInEqualizer";
#[cfg(windows)]
const EQ_BANDS_VALUE: &str = "EqualizerBands";
#[cfg(windows)]
const SOUND_3D_ENABLED_VALUE: &str = "OptInSound3D";
#[cfg(windows)]
const SOUND_3D_PROCESSING_ENABLED_VALUE: &str = "Sound3DRoomEnabledV2";
#[cfg(windows)]
const SOUND_3D_MODE_VALUE: &str = "Sound3DMode";

#[cfg(windows)]
fn load_eq_settings() -> (bool, [f32; volume_boss_dsp::EQ_BAND_COUNT]) {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(key) = user.open_subkey(r"Software\Volume Tools") else {
        return (false, [0.0; volume_boss_dsp::EQ_BAND_COUNT]);
    };
    let enabled = key
        .get_value::<u32, _>(EQ_ENABLED_VALUE)
        .map(|v| v != 0)
        .unwrap_or(false);
    let packed = key.get_value::<u32, _>(EQ_BANDS_VALUE).unwrap_or_else(|_| {
        volume_boss_dsp::pack_eq_state(false, &[0.0; volume_boss_dsp::EQ_BAND_COUNT])
    });
    let (_, bands) = volume_boss_dsp::unpack_eq_state(packed);
    (enabled, bands)
}

#[cfg(not(windows))]
fn load_eq_settings() -> (bool, [f32; volume_boss_dsp::EQ_BAND_COUNT]) {
    (false, [0.0; volume_boss_dsp::EQ_BAND_COUNT])
}

#[cfg(windows)]
fn save_eq_settings(enabled: bool, bands: &[f32; volume_boss_dsp::EQ_BAND_COUNT]) {
    let packed = volume_boss_dsp::pack_eq_state(enabled, bands);
    queue_reg_u32(EQ_ENABLED_VALUE, u32::from(enabled));
    queue_reg_u32(EQ_BANDS_VALUE, packed);
}

#[cfg(not(windows))]
fn save_eq_settings(_enabled: bool, _bands: &[f32; volume_boss_dsp::EQ_BAND_COUNT]) {}

#[cfg(windows)]
fn load_user_slots() -> [Option<[f32; volume_boss_dsp::EQ_BAND_COUNT]>; EQ_SAVE_SLOT_COUNT] {
    let mut slots = [None; EQ_SAVE_SLOT_COUNT];
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok(key) = user.open_subkey(r"Software\Volume Tools") {
        for (i, slot) in slots.iter_mut().enumerate() {
            let val_name = format!("UserSlot{}", i + 1);
            if let Ok(packed) = key.get_value::<u32, _>(&val_name) {
                let (_, bands) = volume_boss_dsp::unpack_eq_state(packed);
                *slot = Some(bands);
            }
        }
    }
    slots
}

#[cfg(not(windows))]
fn load_user_slots() -> [Option<[f32; volume_boss_dsp::EQ_BAND_COUNT]>; EQ_SAVE_SLOT_COUNT] {
    [None; EQ_SAVE_SLOT_COUNT]
}

#[cfg(windows)]
fn save_user_slot(slot_idx: usize, bands: &[f32; volume_boss_dsp::EQ_BAND_COUNT]) {
    if slot_idx >= EQ_SAVE_SLOT_COUNT {
        return;
    }
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((key, _)) = user.create_subkey(r"Software\Volume Tools") {
        let val_name = format!("UserSlot{}", slot_idx + 1);
        let packed = volume_boss_dsp::pack_eq_state(true, bands);
        let _ = key.set_value(&val_name, &packed);
    }
}

#[cfg(not(windows))]
fn save_user_slot(_slot_idx: usize, _bands: &[f32; volume_boss_dsp::EQ_BAND_COUNT]) {}

#[cfg(windows)]
#[allow(dead_code)]
fn clear_user_slot(slot_idx: usize) {
    if slot_idx >= EQ_SAVE_SLOT_COUNT {
        return;
    }
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok(key) =
        user.open_subkey_with_flags(r"Software\Volume Tools", winreg::enums::KEY_SET_VALUE)
    {
        let val_name = format!("UserSlot{}", slot_idx + 1);
        let _ = key.delete_value(&val_name);
    }
}

#[cfg(not(windows))]
fn clear_user_slot(_slot_idx: usize) {}

#[cfg(windows)]
fn load_active_user_slot() -> Option<usize> {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(key) = user.open_subkey(r"Software\Volume Tools") else {
        return None;
    };
    key.get_value::<u32, _>("ActiveUserSlot")
        .ok()
        .and_then(|v| {
            let idx = v as usize;
            (idx < EQ_SAVE_SLOT_COUNT).then_some(idx)
        })
}

#[cfg(not(windows))]
fn load_active_user_slot() -> Option<usize> {
    None
}

#[cfg(windows)]
fn save_active_user_slot(slot_idx: Option<usize>) {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((key, _)) = user.create_subkey(r"Software\Volume Tools") {
        match slot_idx {
            Some(idx) => {
                let _ = key.set_value("ActiveUserSlot", &(idx as u32));
            }
            None => {
                let _ = key.delete_value("ActiveUserSlot");
            }
        }
    }
}

#[cfg(not(windows))]
fn save_active_user_slot(_slot_idx: Option<usize>) {}

#[cfg(windows)]
fn load_sound_3d_setting() -> bool {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(key) = user.open_subkey(r"Software\Volume Tools") else {
        return false;
    };
    key.get_value::<u32, _>(SOUND_3D_ENABLED_VALUE)
        .map(|v| v != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn load_sound_3d_setting() -> bool {
    false
}

#[cfg(windows)]
fn save_sound_3d_setting(enabled: bool) {
    queue_reg_u32(SOUND_3D_ENABLED_VALUE, u32::from(enabled));
}

#[cfg(not(windows))]
fn save_sound_3d_setting(_enabled: bool) {}

const BASE_3D_PROFILE: usize = volume_boss_dsp::HrtfProfile::Base as usize;

fn spatial_controls(room: bool, mode: usize, reverb: u32, width: u32, motion: usize) -> u32 {
    let (mode, reverb, motion) = if room {
        (mode as u8, reverb as u8, motion as u8)
    } else {
        (0, 0, volume_boss_dsp::ROOM_OFF | motion as u8)
    };
    volume_boss_dsp::pack_sound_3d_params_ex(mode, reverb, width as u8, motion)
}

pub const SPATIAL_MOTION_MODES: [(&str, &str); 21] = [
    ("Off", "Anchored center soundstage"),
    ("8D Orbit Slow", "Smooth 12s 360° circular orbit"),
    ("8D Orbit Fast", "Fast 6s 360° circular orbit"),
    ("Ping-Pong L-R", "Dynamic left-to-right bounce"),
    ("Sine Wave Pan", "Smooth pendulum sine pan"),
    ("Spiral 3D", "Expanding & contracting orbit"),
    ("Front Sweep", "Wide acoustic front-stage sweep"),
    ("Rear Arc Sweep", "Dynamic sweep behind head"),
    ("Vortex Swirl", "Accelerating rotating sound vortex"),
    ("Floating Drift", "Subtle acoustic hovering & drift"),
    ("8D Helical (XYZ)", "Full 3D horizontal + vertical Z helix"),
    ("Figure-8 Infinity", "Lissajous infinity stage figure-eight"),
    ("Overhead Halo", "Elevated halo crown hovering above head"),
    ("Breathing Dome", "Organic expanding overhead sonic dome"),
    ("Reverse Orbit", "Counterclockwise horizontal orbit"),
    ("Vertical Loop", "Front-to-back loop with a high and low pass"),
    ("Clover", "Three lobes with changing depth and elevation"),
    ("Flyby", "Wide fast sweep through the front plane"),
    ("Tilted Ring", "Slow diagonal circle with changing height"),
    ("Depth Pulse", "Front-to-back travel with a narrow double sway"),
    ("Double Helix", "Two revolutions per vertical cycle"),
];

#[cfg(windows)]
const SOUND_3D_MOTION_VALUE: &str = "Sound3DMotionV2";

#[cfg(windows)]
fn load_sound_3d_motion() -> usize {
    setting_values::read(SOUND_3D_MOTION_VALUE)
        .map(|v| v as usize).filter(|v| volume_boss_dsp::MOTION_MENU.contains(v))
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn load_sound_3d_motion() -> usize {
    0
}

#[cfg(windows)]
fn save_sound_3d_motion(mode: usize) {
    queue_reg_u32(SOUND_3D_MOTION_VALUE, mode as u32);
}

#[cfg(not(windows))]
fn save_sound_3d_motion(_mode: usize) {}

pub const SOUND_3D_MODES: [(&str, &str); 28] = [
    ("Balanced", "Balanced stereo soundstage"),
    ("Height", "Virtual elevation"),
    ("Club", "Punchy bass & dance acoustics"),
    ("Concert", "Wide concert hall reflections"),
    ("Gaming 360°", "Pinpoint binaural audio for games"),
    ("Cinema", "Wide film soundstage and deep bass"),
    ("Studio Pro", "Clean studio monitor reference"),
    ("Stadium", "Expansive open-air arena width"),
    ("Cathedral", "Lush, celestial reverberant decay"),
    ("Jazz Lounge", "Warm acoustic stage & clean bass"),
    ("Vocal Center", "Centered vocals with airy sides"),
    ("Surround 7.1", "Virtual 7.1 discrete channels"),
    ("Binaural 8D", "Dynamic 360° holographic sound"),
    ("Night Mode", "Quiet night listening & clear dialogue"),
    ("Bass Extreme", "Deep sub-bass harmonic boost"),
    ("Open World", "Spacious open-world game audio"),
    ("Lo-Fi Room", "Cozy vintage tape warmth"),
    ("Live Opera", "Grand hall with soaring clarity"),
    ("Cyberpunk", "Futuristic synthwave soundscape"),
    ("ASMR Micro", "Close-mic intimate micro-detail"),
    ("Audiophile", "Pure high-resolution natural air"),
    ("Festival EDM", "Punchy 85 Hz bass & wide festival synths"),
    ("Hip-Hop / 10D", "Deep 808 sub slam & enveloping hall"),
    ("Acoustic Room", "Intimate wood hall for guitar & vocal"),
    ("Symphonic Hall", "Grand golden orchestral concert hall"),
    ("Podcast Voice", "Crisp broadcast vocal focus & tight room"),
    ("Thriller Dark", "Tense surround ambience & deep sub rumble"),
    ("Custom Profile", "User-tuned custom DSP acoustic profile"),
];

#[cfg(windows)]
fn load_sound_3d_mode() -> usize {
    setting_values::read(SOUND_3D_MODE_VALUE)
        .map(|v| v as usize).filter(|&v| volume_boss_dsp::ROOM_MENU.contains(&v) || v == volume_boss_dsp::SOUND_3D_CUSTOM_MODE as usize)
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn load_sound_3d_mode() -> usize {
    0
}

#[cfg(windows)]
fn save_sound_3d_mode(mode: usize) {
    queue_reg_u32(SOUND_3D_MODE_VALUE, mode as u32);
}

#[cfg(not(windows))]
fn save_sound_3d_mode(_mode: usize) {}

#[cfg(windows)]
const SOUND_3D_REVERB_VALUE: &str = "Sound3DReverb";
#[cfg(windows)]
const SOUND_3D_INTENSITY_VALUE: &str = "Sound3DIntensity";
#[cfg(windows)]
const SOUND_3D_ROOM_VALUE: &str = "Sound3DRoomSize";
#[cfg(windows)]
const SOUND_3D_ELEVATION_VALUE: &str = "Sound3DElevation";
#[cfg(windows)]
const SOUND_3D_CUSTOM_LO_VALUE: &str = "Sound3DCustomLo";
#[cfg(windows)]
const SOUND_3D_CUSTOM_HI_VALUE: &str = "Sound3DCustomHi";
#[cfg(windows)]
const SOUND_3D_CUSTOM_ROOM_VALUE: &str = "Sound3DCustomRoom";
#[cfg(windows)]
const SOUND_3D_CUSTOM_ELEV_VALUE: &str = "Sound3DCustomElev";
#[cfg(windows)]
const SOUND_3D_HRTF_VALUE: &str = "Sound3DHrtfProfileV2";

#[cfg(windows)]
fn load_sound_3d_hrtf_profile() -> usize {
    setting_values::read(SOUND_3D_HRTF_VALUE)
        .map(|v| v as usize).filter(|v| volume_boss_dsp::PROFILE_MENU.contains(v))
        .unwrap_or(BASE_3D_PROFILE)
}

#[cfg(not(windows))]
fn load_sound_3d_hrtf_profile() -> usize {
    BASE_3D_PROFILE
}

#[cfg(windows)]
fn save_sound_3d_hrtf_profile(profile_id: usize) {
    let clamped = profile_id.min(volume_boss_dsp::HRTF_PROFILE_COUNT - 1) as u32;
    queue_reg_u32(SOUND_3D_HRTF_VALUE, clamped);
}

#[cfg(not(windows))]
fn save_sound_3d_hrtf_profile(_profile_id: usize) {}

#[cfg(windows)]
fn load_sound_3d_reverb_percent() -> u32 {
    setting_values::read(SOUND_3D_REVERB_VALUE)
        .map(|v| v.min(100))
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn load_sound_3d_reverb_percent() -> u32 {
    0
}

#[cfg(windows)]
fn save_sound_3d_reverb_percent(percent: u32) {
    queue_reg_u32(SOUND_3D_REVERB_VALUE, percent.min(100));
}

#[cfg(not(windows))]
fn save_sound_3d_reverb_percent(_percent: u32) {}

#[cfg(windows)]
fn load_sound_3d_intensity_percent() -> u32 {
    setting_values::read(SOUND_3D_INTENSITY_VALUE)
        .map(|v| v.min(100))
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn load_sound_3d_intensity_percent() -> u32 {
    0
}

#[cfg(windows)]
fn save_sound_3d_intensity_percent(percent: u32) {
    queue_reg_u32(SOUND_3D_INTENSITY_VALUE, percent.min(100));
}

#[cfg(not(windows))]
fn save_sound_3d_intensity_percent(_percent: u32) {}

#[cfg(windows)]
fn load_sound_3d_room_percent() -> u32 {
    setting_values::read(SOUND_3D_ROOM_VALUE)
        .map(|v| v.min(100))
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn load_sound_3d_room_percent() -> u32 {
    0
}

#[cfg(windows)]
fn save_sound_3d_room_percent(percent: u32) {
    queue_reg_u32(SOUND_3D_ROOM_VALUE, percent.min(100));
}

#[cfg(not(windows))]
fn save_sound_3d_room_percent(_percent: u32) {}

#[cfg(windows)]
fn load_sound_3d_elevation_code() -> u8 {
    setting_values::read(SOUND_3D_ELEVATION_VALUE)
        .map(|v| v.min(201) as u8)
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn load_sound_3d_elevation_code() -> u8 {
    0
}

#[cfg(windows)]
fn save_sound_3d_elevation_code(code: u8) {
    queue_reg_u32(SOUND_3D_ELEVATION_VALUE, u32::from(code.min(201)));
}

#[cfg(not(windows))]
fn save_sound_3d_elevation_code(_code: u8) {}

#[cfg(windows)]
fn load_sound_3d_custom_profile() -> (volume_boss_dsp::Sound3dModeProfile, u32, u8) {
    let Some(lo) = setting_values::read(SOUND_3D_CUSTOM_LO_VALUE) else {
        return (volume_boss_dsp::get_sound_3d_mode_profile(0), 50, 0);
    };
    let hi = setting_values::read(SOUND_3D_CUSTOM_HI_VALUE)
        .unwrap_or(0);
    let room = setting_values::read(SOUND_3D_CUSTOM_ROOM_VALUE)
        .map(|v| v.clamp(1, 100))
        .unwrap_or(50);
    let elev = setting_values::read(SOUND_3D_CUSTOM_ELEV_VALUE)
        .map(|v| v.min(201) as u8)
        .unwrap_or(0);
    (
        volume_boss_dsp::unpack_custom_3d_profile(lo, hi),
        room,
        elev,
    )
}

#[cfg(not(windows))]
fn load_sound_3d_custom_profile() -> (volume_boss_dsp::Sound3dModeProfile, u32, u8) {
    (volume_boss_dsp::get_sound_3d_mode_profile(0), 50, 0)
}

#[cfg(all(windows, test))]
fn save_sound_3d_custom_profile(
    profile: volume_boss_dsp::Sound3dModeProfile,
    room_percent: u32,
    elev_code: u8,
) {
    let (lo, hi) = volume_boss_dsp::pack_custom_3d_profile(profile);
    queue_reg_u32(SOUND_3D_CUSTOM_LO_VALUE, lo);
    queue_reg_u32(SOUND_3D_CUSTOM_HI_VALUE, hi);
    queue_reg_u32(SOUND_3D_CUSTOM_ROOM_VALUE, room_percent.clamp(1, 100));
    queue_reg_u32(SOUND_3D_CUSTOM_ELEV_VALUE, u32::from(elev_code.min(201)));
}

#[cfg(not(windows))]
fn save_sound_3d_custom_profile(
    _profile: volume_boss_dsp::Sound3dModeProfile,
    _room_percent: u32,
    _elev_code: u8,
) {
}

pub use languages::TARGET_LANGUAGES;

#[cfg(windows)]
const TARGET_LANGUAGE_VALUE: &str = "TargetLanguage";

#[cfg(windows)]
fn load_target_language() -> String {
    dubbing::target_locale()
}

#[cfg(not(windows))]
fn load_target_language() -> String {
    "en-US".to_owned()
}

#[cfg(windows)]
fn save_target_language(lang: &str) {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((key, _)) = user.create_subkey(r"Software\Volume Tools") {
        if key.set_value(TARGET_LANGUAGE_VALUE, &lang).is_ok() {
            dubbing::route_changed();
        }
    }
}

#[cfg(not(windows))]
fn save_target_language(_lang: &str) {}

use languages::{SOURCE_LANGUAGE_AUTO, SOURCE_LANGUAGE_VALUE};

#[cfg(windows)]
fn load_source_language() -> String {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    user.open_subkey(r"Software\Volume Tools")
        .ok()
        .and_then(|key| key.get_value::<String, _>(SOURCE_LANGUAGE_VALUE).ok())
        .filter(|val| TARGET_LANGUAGES.iter().any(|(code, _, _)| code == val))
        .unwrap_or_else(|| SOURCE_LANGUAGE_AUTO.to_owned())
}

#[cfg(not(windows))]
fn load_source_language() -> String {
    SOURCE_LANGUAGE_AUTO.to_owned()
}

#[cfg(windows)]
fn save_source_language(lang: &str) {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((key, _)) = user.create_subkey(r"Software\Volume Tools") {
        if key.set_value(SOURCE_LANGUAGE_VALUE, &lang).is_ok() {
            dubbing::route_changed();
        }
    }
}

#[cfg(windows)]
const DUBBING_ENABLED_VALUE: &str = "OptInDubbing";

#[cfg(windows)]
fn load_dubbing_setting() -> bool {
    setting_values::read(DUBBING_ENABLED_VALUE)
        .map(|v| v != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn load_dubbing_setting() -> bool {
    false
}

#[cfg(windows)]
fn save_dubbing_setting(enabled: bool) {
    setting_values::write(DUBBING_ENABLED_VALUE, u32::from(enabled));
}

#[cfg(not(windows))]
fn save_dubbing_setting(_enabled: bool) {}

#[cfg(windows)]
static UI_CONTEXT: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

#[cfg(windows)]
pub fn is_dubbing_active() -> bool {
    engines::DUB_ENGINE.is_active()
}

#[cfg(not(windows))]
pub fn is_dubbing_active() -> bool {
    false
}

pub(crate) fn request_repaint_if_visible(context: &egui::Context) {
    #[cfg(windows)]
    if !tray::is_window_visible() {
        return;
    }
    context.request_repaint();
}

pub(crate) fn request_repaint_after_if_visible(context: &egui::Context, duration: Duration) {
    #[cfg(windows)]
    if !tray::is_window_visible() {
        return;
    }
    context.request_repaint_after(duration);
}

#[cfg(windows)]
#[allow(dead_code)]
pub fn toggle_global_dubbing() {
    let current = is_dubbing_active();
    let next = !current;
    save_dubbing_setting(next);
    if next {
        spawn_dubbing_models_sync();
    }
    engines::DUB_ENGINE.set_active(next);
    if let Some(ctx) = UI_CONTEXT.get() {
        request_repaint_if_visible(ctx);
    }
}

#[cfg(not(windows))]
pub fn toggle_global_dubbing() {}

#[cfg(not(windows))]
#[derive(Default)]
struct LiveDubbingState {
    state: String,
    start_time: Option<Instant>,
    error: Option<String>,
    heard: String,
    translated: String,
    history: Vec<(String, String)>,
}

#[cfg(windows)]
fn volume_from_key_delta(requested: u16, delta: i32) -> u16 {
    const WINDOWS_KEY_STEP: u32 = 2;
    const BOOST_KEY_STEP: u32 = 25;
    let requested = u32::from(requested.min(MAX_VOLUME_PERCENT));
    let steps = delta.unsigned_abs().min(u32::from(MAX_VOLUME_PERCENT));
    if steps == 0 {
        return requested as u16;
    }

    let next = if delta > 0 {
        if requested < 100 {
            let to_unity = (100 - requested).div_ceil(WINDOWS_KEY_STEP);
            if steps < to_unity {
                requested + steps * WINDOWS_KEY_STEP
            } else {
                100 + (steps - to_unity) * BOOST_KEY_STEP
            }
        } else {
            requested + steps * BOOST_KEY_STEP
        }
    } else if requested > 100 {
        let to_unity = (requested - 100).div_ceil(BOOST_KEY_STEP);
        if steps < to_unity {
            requested.saturating_sub(steps * BOOST_KEY_STEP)
        } else {
            100_u32.saturating_sub((steps - to_unity) * WINDOWS_KEY_STEP)
        }
    } else {
        requested.saturating_sub(steps * WINDOWS_KEY_STEP)
    };

    next.min(u32::from(MAX_VOLUME_PERCENT)) as u16
}

#[cfg(windows)]
fn external_volume_change(
    requested: u16,
    system: u16,
    virtual_endpoint: bool,
    system_notified: bool,
) -> Option<u16> {
    // Windows moves its slider 2 points per volume key press. Below 100% the endpoint mirrors
    // the app value, so each press is a constant 2-point step. In the boost range the endpoint
    // is pinned at 100: every 2-point drop removes a constant 25% of boost, and any drop that
    // exceeds the remaining boost continues below 100% at 2 points per step.
    const WINDOWS_KEY_STEP: u16 = 2;
    const BOOST_KEY_STEP: u16 = 25;
    if system == 0 {
        return (requested != 0).then_some(0);
    }
    if requested > 100 {
        // A physical endpoint's 0..100 scalar (startup, no route) must never collapse a
        // saved boost; only a real Windows key/slider change on the virtual route counts.
        if !(virtual_endpoint && system_notified) || system >= 100 {
            return None;
        }
        let steps = (100 - system).div_ceil(WINDOWS_KEY_STEP);
        let boost_steps = (requested - 100).div_ceil(BOOST_KEY_STEP);
        return Some(if steps <= boost_steps {
            requested.saturating_sub(BOOST_KEY_STEP * steps).max(100)
        } else {
            100_u16.saturating_sub(WINDOWS_KEY_STEP * (steps - boost_steps))
        });
    }
    if virtual_endpoint && !system_notified {
        // Polling the mirrored endpoint is not a user change; the worker re-syncs it instead.
        return None;
    }
    (system != requested).then_some(system)
}

#[cfg(any(windows, test))]
fn audio_router_required(engine_enabled: bool, _dubbing_enabled: bool) -> bool {
    // Windows process capture runs independently of the effects engine.
    engine_enabled
}

fn ensure_endpoint_registered(_audio_id: &str) {
    // The Rust router follows endpoint
    // changes without editing Windows MMDevice effect registrations.
}

#[cfg(any(windows, test))]
fn device_switch_volume(
    previous_desired: u16,
    default_changed: bool,
    virtual_endpoint: bool,
    endpoint_volume: u16,
    endpoint_muted: bool,
) -> Option<u16> {
    let safe_system = effective_system_volume(endpoint_volume, endpoint_muted);
    // Keep a saved >100% boost during the short virtual-route handoff even when the endpoint
    // probe has not reported the virtual device yet. The boost is consumed only by the router;
    // the physical endpoint remains at its safe 0..100% Windows scalar until that route is live.
    if default_changed && !endpoint_muted && (virtual_endpoint || previous_desired > 100) {
        Some(previous_desired)
    } else if default_changed {
        Some(safe_system)
    } else {
        None
    }
}

#[cfg(windows)]
static STARTUP_PREFETCH_STARTED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn log_resource_sync(message: &str) {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let root = std::path::PathBuf::from(local).join("Volume Tools");
    let logs_dir = root.join("logs");
    if std::fs::create_dir_all(&logs_dir).is_ok() {
        let log_path = logs_dir.join("resource-sync.log");
        let legacy_log = root.join("resource-sync.log");
        if legacy_log.is_file() && !log_path.exists() {
            let _ = std::fs::rename(&legacy_log, &log_path);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            use std::io::Write as _;
            let _ = writeln!(file, "{message}");
        }
    }
}

#[cfg(windows)]
static MODELS_PREFETCH_STARTED: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static WALLPAPER_PREFETCH_STARTED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn spawn_dubbing_models_sync() {
    dubbing::models::sync_background();
    if dubbing::get_translation_settings().provider == dubbing::TranslationProvider::Local {
        return;
    }
    if (is_dubbing_active() || load_dubbing_setting()) && !MODELS_PREFETCH_STARTED.swap(true,Ordering::AcqRel) {
        thread::spawn(||{
            if let Err(e)=dubbing::warm_tts_catalog(){
                log_resource_sync(&format!("Voice catalog skipped: {e}"));
                MODELS_PREFETCH_STARTED.store(false,Ordering::Release);
            }
        });
    }
}

#[cfg(windows)]
fn spawn_wallpaper_categories_sync() {
    if WALLPAPER_PREFETCH_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    thread::Builder::new()
        .name("resource-sync-wallpaper".to_owned())
        .spawn(|| {
            wallpaper::prefetch_platform_categories();
        })
        .ok();
}

#[cfg(windows)]
fn spawn_resource_sync(_routing_required: bool, _force_driver_retry: bool) {
    spawn_dubbing_models_sync();
}

#[cfg(windows)]
fn spawn_startup_prefetch(routing_required: bool, dubbing_active: bool, wallpaper_active: bool) {
    if STARTUP_PREFETCH_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if routing_required { engines::AUDIO_ENGINE.start(); }
    if dubbing_active || dubbing::models::enabled() {
        spawn_dubbing_models_sync();
    }
    if wallpaper_active {
        spawn_wallpaper_categories_sync();
    }
}

#[cfg(windows)]
fn spawn_system_status_poller(
    exit_requested: Arc<AtomicBool>,
) -> Receiver<(dns::DnsMode, Option<bool>)> {
    let (tx, rx) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("vt-sys-status-poller".to_owned())
        .spawn(move || {
            let mut last_check=Instant::now();
            loop {
                thread::sleep(Duration::from_secs(30));
                if exit_requested.load(Ordering::Acquire) {
                    break;
                }
                let delay=if dubbing::models::status().starts_with("Model check failed"){300}else{6*3600};
                if last_check.elapsed()>=Duration::from_secs(delay) && dubbing::models::enabled(){
                    last_check=Instant::now();
                    spawn_dubbing_models_sync();
                }
                if !tray::is_window_visible() {
                    continue;
                }
                let dns_state = dns::current_mode();
                let startup_state = startup::is_enabled().ok();
                if tx.send((dns_state, startup_state)).is_err() {
                    break;
                }
            }
        });
    rx
}

#[cfg(all(windows, not(feature = "store")))]
fn spawn_update_check(
    context: egui::Context,
    sender: Sender<UpdateWorkerEvent>,
    manual: bool,
    auto_install: bool,
) {
    thread::spawn(move || {
        let retry_delays: &[u64] = if manual { &[0] } else { &[0, 15, 30] };
        let mut result = Err("Update check did not run.".to_owned());
        for &delay_secs in retry_delays {
            if delay_secs > 0 {
                thread::sleep(Duration::from_secs(delay_secs));
            }
            if !load_app_switch("AutomaticUpdates",true){return;}
            result = updater::check_for_update();
            if result.is_ok() {
                break;
            }
        }
        if sender
            .send(UpdateWorkerEvent::Checked {
                manual,
                auto_install,
                result,
            })
            .is_ok()
        {
            request_repaint_if_visible(&context);
        }
    });
}

#[allow(dead_code)]
fn warning_box_rect(row_rect: egui::Rect, percent_right: f32) -> egui::Rect {
    let right = row_rect.right().max(row_rect.left());
    let min_left = row_rect.left() + 148.0;
    let max_left = right - 216.0;
    let left = if min_left <= max_left {
        (percent_right + 16.0).clamp(min_left, max_left)
    } else {
        row_rect.left()
    };
    let height = (row_rect.height() - 4.0).max(80.0);
    let top = row_rect.center().y - height * 0.5;
    egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, top + height))
}

#[allow(dead_code)]
fn warning_box_rect_sized(row_rect: egui::Rect, left: f32, width: f32) -> egui::Rect {
    let height = (row_rect.height() - 4.0).max(80.0);
    let top = row_rect.center().y - height * 0.5;
    let right = row_rect.right().max(row_rect.left());
    let width = width.max(0.0).min(right - row_rect.left());
    let clamped_left = left.clamp(row_rect.left(), right - width);
    let clamped_right = clamped_left + width;
    egui::Rect::from_min_max(
        egui::pos2(clamped_left, top),
        egui::pos2(clamped_right, top + height),
    )
}

// UI only. Keep the loudest recent overload from this gain and stream.
#[cfg(windows)]
#[derive(Default)]
struct OverloadHistory {
    generation: u64,
    peaks: std::collections::VecDeque<(Instant, volume_tools_router::MeterReading)>,
}

#[cfg(windows)]
impl OverloadHistory {
    fn update(&mut self, now: Instant, volume: u16, block: volume_tools_router::MeterReading)
        -> volume_tools_router::MeterReading
    {
        let gain = display_boost_percent(volume);
        if gain == 0 || (block.samples != 0 && block.gain != gain) {
            self.peaks.clear();
            return Default::default();
        }
        if block.samples != 0 && (self.generation != block.generation
            || self.peaks.front().is_some_and(|(_, r)| r.protected != block.protected))
        {
            self.peaks.clear();
            self.generation = block.generation;
        }
        while self.peaks.front().is_some_and(|(at, r)| {
            r.gain != gain || now.duration_since(*at) >= Duration::from_secs(5)
        }) {
            self.peaks.pop_front();
        }
        // Newer equal or higher peaks outlive every weaker entry behind them.
        // Retain the winning block's own diagnostics, including its true peak.
        let peak = block.output.max(block.true_peak);
        if block.samples > 0 && peak > 1.0 {
            while self.peaks.back().is_some_and(|(_, r)| r.output.max(r.true_peak) <= peak) {
                self.peaks.pop_back();
            }
            self.peaks.push_back((now, block));
        }
        self.peaks.front().map_or(block, |(_, r)| *r)
    }
}

const HEARING_WARNING: [&str; 3] = [
    "Volumes above 100% can damage speakers,",
    "headphones, or hearing. Use at your own",
    "risk; no liability is accepted.",
];

fn show_volume_notice(ui: &egui::Ui, rect: egui::Rect, pending: Option<(String, String)>) {
    let (title, lines) = match pending.as_ref() {
        Some((reason, levels)) => (
            "BOOST INACTIVE",
            [reason.as_str(), levels.as_str(), "Keep device volume low before retrying."],
        ),
        None => ("DANGER", HEARING_WARNING),
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        egui::CornerRadius::same(8),
        Color32::from_rgb(29, 29, 24),
        Stroke::new(1.0_f32, GOLD.gamma_multiply(0.5)),
        egui::StrokeKind::Inside,
    );
    let center = |y| egui::pos2(rect.center().x, rect.top() + rect.height() * y);
    painter.text(
        center(0.14),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::new(11.0, ui_bold_font_family()),
        GOLD_BRIGHT,
    );
    let width = (rect.width() - 16.0).max(1.0);
    let color = Color32::from_rgb(237, 237, 237);
    for size in [10.5_f32, 10.0, 9.5, 9.0, 8.5, 8.0] {
        let lines = lines.map(|line| {
            painter.layout_no_wrap(line.to_owned(), egui::FontId::proportional(size), color)
        });
        if size > 8.0 && lines.iter().any(|line| line.size().x > width) {
            continue;
        }
        for (index, line) in lines.into_iter().enumerate() {
            let pos = center(0.435 + 0.165 * index as f32) - line.size() * 0.5;
            painter.galley(pos, line, color);
        }
        break;
    }
}

#[derive(Clone, Copy)]
enum TitleBarIcon {
    Wallpaper,
    Star,
    #[allow(dead_code)]
    Language,
    Monitor,
    Bypass,
    Eye,
    Settings,
    #[allow(dead_code)]
    Reset,
    Close,
}

#[allow(dead_code)]
fn title_bar_drag_grip(ui: &mut egui::Ui, context: &egui::Context) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(18.0, 26.0), egui::Sense::drag());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        context.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    let painter = ui.painter();
    if response.hovered() || response.dragged() {
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(4),
            Color32::from_rgb(37, 40, 47),
        );
    }
    let stroke_color = if response.hovered() || response.dragged() {
        GOLD_BRIGHT
    } else {
        GOLD.gamma_multiply(0.85)
    };
    let stroke = Stroke::new(1.5_f32, stroke_color);

    // 3 diagonal parallel grip lines matching the user's sketch (\ direction)
    let center = rect.center();
    for &k in &[-4.0_f32, 0.0, 4.0] {
        let p1 = egui::pos2(center.x - 4.5 + k, center.y - 4.5 - k);
        let p2 = egui::pos2(center.x + 4.5 + k, center.y + 4.5 - k);
        painter.line_segment([p1, p2], stroke);
    }
    response.on_hover_text("Drag to move window")
}

fn title_bar_button(
    ui: &mut egui::Ui,
    icon: TitleBarIcon,
    description: &str,
    active: bool,
) -> egui::Response {
    title_bar_button_ex(ui, icon, description, active, false, 0.0)
}

#[cfg(any(windows, test))]
fn title_bar_button_with_color(
    ui: &mut egui::Ui,
    icon: TitleBarIcon,
    description: &str,
    active: bool,
    active_color: Option<Color32>,
) -> egui::Response {
    let (rect, response) = ui
        .push_id(icon as usize, |ui| {
            ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click_and_drag())
        })
        .inner;
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(5),
            Color32::from_rgb(37, 40, 47),
        );
    }
    paint_title_bar_icon_with_color(
        ui.painter(),
        rect,
        icon,
        title_bar_highlight(icon, active, response.hovered()),
        false,
        0.0,
        1.0,
        active_color,
    );
    response.on_hover_text(description)
}

#[cfg(any(windows, test))]
fn title_bar_button_ex(
    ui: &mut egui::Ui,
    icon: TitleBarIcon,
    description: &str,
    active: bool,
    show_badge: bool,
    spin_angle: f32,
) -> egui::Response {
    let (rect, response) = ui
        .push_id(icon as usize, |ui| {
            ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click_and_drag())
        })
        .inner;
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(5),
            Color32::from_rgb(37, 40, 47),
        );
    }
    let pulse_alpha = if show_badge {
        request_repaint_after_if_visible(ui.ctx(), Duration::from_millis(50));
        let time = ui.input(|i| i.time as f32);
        0.20 + 0.80 * ((time * 4.0).sin().abs())
    } else {
        1.0
    };
    paint_title_bar_icon_with_options(
        ui.painter(),
        rect,
        icon,
        title_bar_highlight(icon, active, response.hovered()),
        show_badge,
        spin_angle,
        pulse_alpha,
    );
    response.on_hover_text(description)
}

fn title_bar_highlight(icon: TitleBarIcon, active: bool, hovered: bool) -> bool {
    match icon {
        // Toggle colors indicate state, not pointer position.
        TitleBarIcon::Monitor
        | TitleBarIcon::Bypass
        | TitleBarIcon::Eye
        | TitleBarIcon::Language
        | TitleBarIcon::Wallpaper => active,
        TitleBarIcon::Star | TitleBarIcon::Settings | TitleBarIcon::Reset | TitleBarIcon::Close => {
            active || hovered
        }
    }
}

#[cfg(not(windows))]
fn title_bar_icon(ui: &mut egui::Ui, icon: TitleBarIcon, description: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::hover());
    paint_title_bar_icon_with_options(ui.painter(), rect, icon, false, false, 0.0, 1.0);
    if description.is_empty() {
        response
    } else {
        response.on_hover_text(description)
    }
}

fn volume_slider_track(slider_rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(slider_rect.left(), slider_rect.center().y),
        egui::pos2(slider_rect.right(), slider_rect.center().y),
    )
}

fn volume_to_x(volume_percent: u16, track: egui::Rect) -> f32 {
    let clamped = volume_percent.min(MAX_VOLUME_PERCENT);
    track.left() + track.width() * (clamped as f32 / f32::from(MAX_VOLUME_PERCENT))
}

fn volume_from_x(x: f32, track: egui::Rect) -> u16 {
    let proportion = ((x - track.left()) / track.width()).clamp(0.0, 1.0);
    let raw = (proportion * f32::from(MAX_VOLUME_PERCENT)).round() as u16;
    if raw <= 100 {
        raw
    } else {
        // Raise boost in 25% steps.
        let snapped = ((raw + 12) / 25) * 25;
        snapped.min(MAX_VOLUME_PERCENT)
    }
}

fn parse_volume_input(input: &str) -> Option<u16> {
    let value = input.trim().parse::<u16>().ok()?;
    (value <= EASTER_EGG_MAX_VOLUME_PERCENT).then_some(value)
}

// The same requested gain (hundredths of unity) drives Clean and RAW.
// Peak reduction is applied in the DSP without modifying the stored request.
fn display_boost_percent(display_percent: u16) -> u16 {
    let value = display_percent.min(MAX_VOLUME_PERCENT);
    if value <= 100 {
        return value;
    }
    let db = 50.0 * f64::from(value - 100) / f64::from(MAX_VOLUME_PERCENT - 100);
    (100.0 * 10.0_f64.powf(db / 20.0)).round() as u16
}

// An overload suggestion never changes the selected volume.
fn suggested_volume(value: u16, peak: f32) -> Option<u16> {
    if !peak.is_finite() || peak <= 1.0 || value == 0 {
        return None;
    }
    let target = f32::from(display_boost_percent(value)) * 0.89 / peak;
    let (mut lo, mut hi) = (0, value.min(MAX_VOLUME_PERCENT));
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if f32::from(display_boost_percent(mid)) <= target {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Some(lo)
}

#[allow(dead_code)]
fn paint_warning_icon(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    let top = egui::pos2(rect.center().x, rect.top() + 1.0);
    let left = egui::pos2(rect.left() + 1.0, rect.bottom() - 1.0);
    let right = egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![top, left, right],
        Color32::TRANSPARENT,
        Stroke::new(1.2_f32, color),
    ));
    ui.painter().line_segment(
        [
            egui::pos2(rect.center().x, rect.top() + 4.5),
            egui::pos2(rect.center().x, rect.center().y + 1.0),
        ],
        Stroke::new(1.3_f32, color),
    );
    ui.painter()
        .circle_filled(egui::pos2(rect.center().x, rect.bottom() - 3.5), 0.8, color);
}

#[allow(dead_code)]
fn show_about_tooltip(response: egui::Response) {
    response.on_hover_ui(|ui| {
        ui.set_max_width(360.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("VOLUME TOOLS")
                    .size(13.0)
                    .strong()
                    .color(GOLD_BRIGHT),
            );
            ui.label(
                RichText::new("Audio boost • 3D sound • Live dubbing • Equalizer")
                    .size(10.5)
                    .color(Color32::from_rgb(205, 209, 218)),
            );
            ui.add_space(4.0);
            ui.add_space(5.0);
            ui.label(RichText::new("QUICK GUIDE").size(10.5).strong().color(GOLD));
        });
        ui.add_space(2.0);
        for line in [
            "• Volume: Drag the slider or choose a preset from 100% to 1000%.",
            "• 3D Sound: Adds a wider, immersive spatial soundstage.",
            "• Dubbing: Real-time speech translation and live subtitles (built-in Auto translation).",
            "• Equalizer: Turn it on to use presets or adjust the six frequency bands.",
            "• Startup: Starts Volume Tools automatically with Windows.",
        ] {
            ui.add(egui::Label::new(RichText::new(line).size(10.0).color(MUTED)).wrap());
        }
        ui.add_space(5.0);
        ui.add_space(4.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Wallpaper folder")
                    .size(10.0)
                    .strong()
                    .color(GOLD),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(r"%LOCALAPPDATA%\Volume Tools\wallpapers")
                        .size(10.0)
                        .color(MUTED),
                )
                .wrap(),
            );
        });
    });
}

#[cfg(test)]
fn rotate_vec2(offset: Vec2, angle: f32) -> Vec2 {
    if angle == 0.0 {
        return offset;
    }
    let (sin, cos) = angle.sin_cos();
    Vec2::new(
        offset.x * cos - offset.y * sin,
        offset.x * sin + offset.y * cos,
    )
}

fn paint_title_bar_icon_with_options(
    painter: &egui::Painter,
    button: egui::Rect,
    icon: TitleBarIcon,
    hovered: bool,
    show_badge: bool,
    spin_angle: f32,
    pulse_alpha: f32,
) {
    paint_title_bar_icon_with_color(
        painter,
        button,
        icon,
        hovered,
        show_badge,
        spin_angle,
        pulse_alpha,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_title_bar_icon_with_color(
    painter: &egui::Painter,
    button: egui::Rect,
    icon: TitleBarIcon,
    hovered: bool,
    show_badge: bool,
    spin_angle: f32,
    pulse_alpha: f32,
    active_color: Option<Color32>,
) {
    let color = if show_badge {
        GOLD_BRIGHT.gamma_multiply(pulse_alpha)
    } else if hovered {
        active_color.unwrap_or(GOLD_BRIGHT)
    } else {
        Color32::from_rgb(184, 188, 197)
    };
    let center = button.center();
    let stroke = Stroke::new(1.5_f32, color);

    match icon {
        TitleBarIcon::Star => {
            let star_stroke = Stroke::new(1.3_f32, color);
            let r_outer = 7.0_f32;
            let r_inner = 3.2_f32;
            let mut points = Vec::with_capacity(10);
            for i in 0..10 {
                let angle =
                    -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::PI / 5.0);
                let r = if i % 2 == 0 { r_outer } else { r_inner };
                points.push(center + Vec2::new(r * angle.cos(), r * angle.sin()));
            }
            for i in 0..10 {
                let next = (i + 1) % 10;
                painter.line_segment([points[i], points[next]], star_stroke);
            }
        }
        TitleBarIcon::Wallpaper => {
            if let Some(&texture_id) = WALLPAPER_TEXTURE_ID.get() {
                let icon_rect = icon_bounds(painter, center, 18.);
                painter.image(
                    texture_id,
                    icon_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    color,
                );
            }
        }
        TitleBarIcon::Language => {
            let lang_stroke = Stroke::new(1.4_f32, color);

            // 1. "文" character (top-left)
            // Top vertical dot
            painter.line_segment(
                [
                    center + Vec2::new(-4.2, -8.0),
                    center + Vec2::new(-4.2, -5.5),
                ],
                lang_stroke,
            );
            // Horizontal top bar
            painter.line_segment(
                [
                    center + Vec2::new(-8.5, -5.5),
                    center + Vec2::new(0.0, -5.5),
                ],
                lang_stroke,
            );
            // Left curving stroke
            painter.line_segment(
                [
                    center + Vec2::new(-4.2, -5.5),
                    center + Vec2::new(-8.0, 1.0),
                ],
                lang_stroke,
            );
            // Right diagonal stroke
            painter.line_segment(
                [
                    center + Vec2::new(-6.2, -3.0),
                    center + Vec2::new(-0.5, 1.0),
                ],
                lang_stroke,
            );

            // 2. "A" character (bottom-right)
            let a_top = center + Vec2::new(4.5, -3.0);
            let a_left = center + Vec2::new(0.5, 8.0);
            let a_right = center + Vec2::new(8.5, 8.0);
            // Left leg
            painter.line_segment([a_top, a_left], lang_stroke);
            // Right leg
            painter.line_segment([a_top, a_right], lang_stroke);
            // Crossbar
            painter.line_segment(
                [center + Vec2::new(2.3, 4.0), center + Vec2::new(6.7, 4.0)],
                lang_stroke,
            );
        }
        TitleBarIcon::Monitor => {
            let screen_center = center + Vec2::new(0.0, -1.5);
            let screen = egui::Rect::from_center_size(screen_center, Vec2::new(17.0, 11.0));
            painter.rect_stroke(
                screen,
                egui::CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    screen_center + Vec2::new(0.0, 5.5),
                    screen_center + Vec2::new(0.0, 9.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    screen_center + Vec2::new(-5.5, 9.0),
                    screen_center + Vec2::new(5.5, 9.0),
                ],
                stroke,
            );
        }
        TitleBarIcon::Bypass => {
            painter.circle_stroke(center, 7.5, stroke);
            painter.line_segment(
                [center + Vec2::new(-5.3, 5.3), center + Vec2::new(5.3, -5.3)],
                stroke,
            );
        }
        TitleBarIcon::Eye => {
            let eye_stroke = Stroke::new(1.3_f32, color);
            let left = center + Vec2::new(-8.0, 0.0);
            let right = center + Vec2::new(8.0, 0.0);

            // Clean, balanced eye eyelid contour matching the other top bar icons
            let mut eye_points = Vec::with_capacity(22);
            const SEGMENTS: usize = 10;
            for i in 0..=SEGMENTS {
                let t = i as f32 / SEGMENTS as f32;
                let u = 1.0 - t;
                let pt = egui::pos2(
                    u * u * left.x + 2.0 * u * t * center.x + t * t * right.x,
                    u * u * left.y + 2.0 * u * t * (center.y - 10.5) + t * t * right.y,
                );
                eye_points.push(pt);
            }
            for i in 1..=SEGMENTS {
                let t = i as f32 / SEGMENTS as f32;
                let u = 1.0 - t;
                let pt = egui::pos2(
                    u * u * right.x + 2.0 * u * t * center.x + t * t * left.x,
                    u * u * right.y + 2.0 * u * t * (center.y + 10.5) + t * t * left.y,
                );
                eye_points.push(pt);
            }

            // Outline of the eye
            painter.add(egui::Shape::closed_line(eye_points, eye_stroke));

            // Simple pupil dot
            painter.circle_filled(center, 2.3_f32, color);
        }
        TitleBarIcon::Settings => {
            let r = 6.5_f32;
            let start_a = -0.35 * std::f32::consts::PI + spin_angle;
            let end_a = 1.35 * std::f32::consts::PI + spin_angle;
            let steps = 24;
            let mut points = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = start_a + t * (end_a - start_a);
                points.push(center + Vec2::new(r * a.cos(), r * a.sin()));
            }
            painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, color)));

            let tip_a = end_a;
            let tip_pos = center + Vec2::new(r * tip_a.cos(), r * tip_a.sin());
            let tangent = Vec2::new(-tip_a.sin(), tip_a.cos());
            let normal = Vec2::new(tip_a.cos(), tip_a.sin());

            let p_tip = tip_pos + tangent * 2.8;
            let p_left = tip_pos - tangent * 1.8 + normal * 2.2;
            let p_right = tip_pos - tangent * 1.8 - normal * 2.2;

            painter.add(egui::Shape::convex_polygon(
                vec![p_tip, p_left, p_right],
                color,
                Stroke::NONE,
            ));
        }
        TitleBarIcon::Reset => {
            let r = 6.5_f32;
            let start_a = -0.35 * std::f32::consts::PI;
            let end_a = 1.35 * std::f32::consts::PI;
            let steps = 24;
            let mut points = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = start_a + t * (end_a - start_a) + spin_angle;
                points.push(center + Vec2::new(r * a.cos(), r * a.sin()));
            }
            painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, color)));

            let tip_a = end_a + spin_angle;
            let tip_pos = center + Vec2::new(r * tip_a.cos(), r * tip_a.sin());
            let tangent = Vec2::new(-tip_a.sin(), tip_a.cos());
            let normal = Vec2::new(tip_a.cos(), tip_a.sin());

            let p_tip = tip_pos + tangent * 2.8;
            let p_left = tip_pos - tangent * 1.8 + normal * 2.2;
            let p_right = tip_pos - tangent * 1.8 - normal * 2.2;

            painter.add(egui::Shape::convex_polygon(
                vec![p_tip, p_left, p_right],
                color,
                Stroke::NONE,
            ));
            if show_badge {
                let badge_color = GOLD_BRIGHT.gamma_multiply(pulse_alpha);
                let badge_r = 2.5 + 1.2 * pulse_alpha;
                painter.circle_filled(center + Vec2::new(8.5, -8.5), badge_r, badge_color);
            }
        }
        TitleBarIcon::Close => {
            let s = 7.5_f32;
            painter.line_segment(
                [center + Vec2::new(-s, -s), center + Vec2::new(s, s)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(s, -s), center + Vec2::new(-s, s)],
                stroke,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dubbing_voice_dropdown_selects_each_mode() {
        use super::{dubbing::VoiceMode, dubbing_voice_selector, egui};
        use egui::{Event, Modifiers, PointerButton};

        let context = egui::Context::default();
        let mut mode = VoiceMode::Auto;
        let frame = |mode: &mut VoiceMode, events| {
            context.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            dubbing_voice_selector(ui, 105.0, false, mode);
                        });
                    });
                },
            )
        };
        let label_position = |output: &egui::FullOutput, label: &str| -> egui::Pos2 {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + text.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Could not find {label}"))
        };
        let click = |mode: &mut VoiceMode, pos| {
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(mode, vec![Event::PointerMoved(pos), button(true)]);
            frame(mode, vec![button(false)]);
            frame(mode, vec![])
        };

        for (current, next, expected) in [
            ("Voice: Auto", "Female", VoiceMode::Female),
            ("Voice: Female", "Male", VoiceMode::Male),
            ("Voice: Male", "Auto", VoiceMode::Auto),
        ] {
            let closed = frame(&mut mode, vec![]);
            let open = click(&mut mode, label_position(&closed, current));
            click(&mut mode, label_position(&open, next));
            assert_eq!(mode, expected);
        }
    }

    use super::*;

    #[cfg(windows)]
    #[test]
    fn external_volume_changes_are_respected_without_losing_boost() {
        // Physical endpoint / polling: never collapse a saved boost.
        assert_eq!(external_volume_change(50, 25, false, false), Some(25));
        assert_eq!(external_volume_change(400, 100, false, false), None);
        assert_eq!(external_volume_change(1000, 40, false, false), None);
        assert_eq!(external_volume_change(1000, 100, false, false), None);
        assert_eq!(external_volume_change(400, 70, false, false), None);
        assert_eq!(external_volume_change(400, 0, false, false), Some(0));
        assert_eq!(external_volume_change(0, 0, false, false), None);
        // Mirrored endpoint polling is not a user change.
        assert_eq!(external_volume_change(50, 100, true, false), None);
        assert_eq!(external_volume_change(50, 48, true, false), None);
        // Below 100%: Windows slider == app value, Fn = constant 2-point steps.
        assert_eq!(external_volume_change(50, 48, true, true), Some(48));
        assert_eq!(external_volume_change(5, 7, true, true), Some(7));
        assert_eq!(external_volume_change(98, 100, true, true), Some(100));
        assert_eq!(external_volume_change(50, 50, true, true), None);
        // Boost: every Fn-down press removes a constant 25%, independent of level.
        assert_eq!(external_volume_change(1000, 98, true, true), Some(975));
        assert_eq!(external_volume_change(200, 98, true, true), Some(175));
        assert_eq!(external_volume_change(125, 98, true, true), Some(100));
        assert_eq!(external_volume_change(110, 98, true, true), Some(100));
        assert_eq!(external_volume_change(400, 100, true, true), None);
        // A large drag spends the remaining boost, then continues at 2 points per step.
        assert_eq!(external_volume_change(150, 90, true, true), Some(94));
        assert_eq!(external_volume_change(1000, 2, true, true), Some(74));
        assert_eq!(external_volume_change(125, 1, true, true), Some(2));
    }

    #[cfg(windows)]
    #[test]
    fn volume_toggle_never_writes_to_a_physical_endpoint_or_unmutes() {
        let off = VolumeRequest::Toggle { restore: None };
        let on = VolumeRequest::Toggle { restore: Some(800) };
        for toggle in [off, on] {
            for raw in [0, 23, 99, 100] {
                assert_eq!(toggle.resolve(false, raw, false), (raw, None));
                assert_eq!(toggle.resolve(false, raw, true), (0, None));
                assert_eq!(toggle.resolve(true, raw, true), (0, None));
            }
        }
        assert_eq!(off.resolve(true, 100, false), (100, None));
        assert_eq!(on.resolve(true, 100, false), (800, None));
        assert_eq!(on.resolve(true, 37, false), (37, None));
    }

    #[cfg(windows)]
    #[test]
    fn pending_boost_and_keys_follow_the_current_output() {
        let pending = VolumeRequest::Set(800);
        assert_eq!(pending.resolve(false, 22, false), (800, None));
        assert_eq!(pending.resolve(false, 22, true), (800, None));
        assert_eq!(pending.resolve(true, 22, false), (800, Some(100)));
        let down = VolumeRequest::Keys { base: 800, delta: -1 };
        let up = VolumeRequest::Keys { base: 800, delta: 1 };
        assert_eq!(down.resolve(true, 100, false), (775, Some(100)));
        assert_eq!(down.resolve(false, 22, false), (20, Some(20)));
        assert_eq!(up.resolve(false, 22, false), (24, Some(24)));
        assert_eq!(up.resolve(false, 100, false), (100, Some(100)));
        assert_eq!(up.resolve(false, 100, true), (2, Some(2)));
        assert_eq!(up.resolve(true, 100, true), (2, Some(2)));
    }

    #[cfg(windows)]
    #[test]
    fn volume_keys_cross_unity_and_step_boost_both_directions() {
        assert_eq!(volume_from_key_delta(98, 2), 125);
        assert_eq!(volume_from_key_delta(125, -2), 98);
        assert_eq!(volume_from_key_delta(0, i32::MAX), 1000);
        assert_eq!(volume_from_key_delta(1000, i32::MIN), 0);
        assert_eq!(volume_from_key_delta(98, 1), 100);
        assert_eq!(volume_from_key_delta(100, 1), 125);
        assert_eq!(volume_from_key_delta(200, 1), 225);
        assert_eq!(volume_from_key_delta(200, -1), 175);
        assert_eq!(volume_from_key_delta(125, -1), 100);
        assert_eq!(volume_from_key_delta(100, -1), 98);
        assert_eq!(volume_from_key_delta(2, -2), 0);
        assert_eq!(volume_from_key_delta(1000, 1), 1000);
    }

    #[test]
    fn switching_to_virtual_output_preserves_user_volume_below_unity() {
        assert_eq!(device_switch_volume(40, true, true, 100, false), Some(40));
        assert_eq!(device_switch_volume(0, true, true, 100, false), Some(0));
        assert_eq!(device_switch_volume(400, true, true, 100, false), Some(400));
        assert_eq!(device_switch_volume(40, true, false, 100, false), Some(100));
        assert_eq!(
            device_switch_volume(1000, true, false, 40, false),
            Some(1000)
        );
    }

    #[test]
    fn dubbing_never_forces_a_change_in_playback_routing() {
        assert!(!audio_router_required(false, false));
        assert!(audio_router_required(true, false));
        assert!(!audio_router_required(false, true));
        assert!(audio_router_required(true, true));
    }

    #[cfg(windows)]
    #[test]
    fn boost_requires_the_virtual_output_to_be_the_active_default() {
        let endpoints = [
            volume_tools_router::AudioEndpoint {
                id: "physical".to_owned(),
                is_default: true,
                is_virtual: false,
            },
            volume_tools_router::AudioEndpoint {
                id: "virtual".to_owned(),
                is_default: false,
                is_virtual: true,
            },
        ];
        assert!(!audio::boost_endpoint_is_active(&endpoints, "physical"));
        assert!(audio::boost_endpoint_is_active(&endpoints, "virtual"));
        assert!(!audio::boost_endpoint_is_active(&endpoints[..1], "physical"));
    }

    #[test]
    fn toggle_hover_never_looks_like_an_enabled_setting() {
        for icon in [
            TitleBarIcon::Monitor,
            TitleBarIcon::Bypass,
            TitleBarIcon::Eye,
            TitleBarIcon::Language,
            TitleBarIcon::Wallpaper,
        ] {
            for hovered in [false, true] {
                assert!(!title_bar_highlight(icon, false, hovered));
                assert!(title_bar_highlight(icon, true, hovered));
            }
        }
    }

    #[test]
    fn volume_starts_at_the_safe_default_until_synced() {
        assert_eq!(INITIAL_PREVIEW_VOLUME_PERCENT, 100);
    }

    #[test]
    fn presets_stay_within_the_supported_volume_range() {
        assert_eq!(PRESETS, [100, 200, 400, 600, 800, 1000]);
        assert!(PRESETS.iter().all(|preset| *preset <= MAX_VOLUME_PERCENT));
    }

    #[test]
    fn oled_theme_uses_true_black_surfaces() {
        let (background, card, _) = theme_colors(true);

        assert_eq!(background, Color32::BLACK);
        assert_eq!(card, Color32::BLACK);
        assert_eq!(theme_colors(false), (BACKGROUND, CARD, BORDER));
    }

    #[test]
    fn slider_maps_its_track_endpoints_and_clamps_pointer_positions() {
        let track = egui::Rect::from_min_max(egui::pos2(10.0, 0.0), egui::pos2(110.0, 0.0));

        assert_eq!(volume_from_x(10.0, track), 0);
        assert_eq!(volume_from_x(60.0, track), 500);
        assert_eq!(volume_from_x(110.0, track), 1000);
        assert_eq!(volume_from_x(-20.0, track), 0);
        assert_eq!(volume_from_x(140.0, track), 1000);
    }

    #[test]
    fn manual_volume_input_accepts_values_between_zero_and_max() {
        assert_eq!(parse_volume_input("0"), Some(0));
        assert_eq!(parse_volume_input("400"), Some(400));
        assert_eq!(parse_volume_input(" 250 "), Some(250));
        assert_eq!(parse_volume_input("1000"), Some(1000));
        assert_eq!(parse_volume_input("5000"), None);
    }

    #[cfg(windows)]
    #[test]
    fn muted_system_audio_reports_zero_effective_volume() {
        assert_eq!(effective_system_volume(65, false), 65);
        assert_eq!(effective_system_volume(65, true), 0);
        assert_eq!(effective_system_volume(140, false), 100);
    }

    #[test]
    fn device_plug_unplug_preserves_boost_during_the_safe_route_handoff() {
        // The physical endpoint stays at its safe 0..100% scalar while the router preserves
        // the requested boost for the virtual route.
        assert_eq!(
            device_switch_volume(800, true, false, 100, false),
            Some(800)
        );
        // A non-muted endpoint change must not silently erase the requested boost.
        assert_eq!(device_switch_volume(800, true, false, 40, false), Some(800));
        // Switching to a muted endpoint reports 0%.
        assert_eq!(device_switch_volume(800, true, false, 100, true), Some(0));
        // External render device plug/unplug without default switch keeps boost intact.
        assert_eq!(device_switch_volume(600, false, false, 100, false), None);
        // External render plug/unplug below 100% without default switch keeps current level untouched.
        assert_eq!(device_switch_volume(45, false, false, 45, false), None);
    }

    #[test]
    fn router_default_handoff_preserves_requested_boost() {
        assert_eq!(
            device_switch_volume(1000, true, true, 100, false),
            Some(1000)
        );
        assert_eq!(device_switch_volume(400, true, true, 98, false), Some(400));
        assert_eq!(device_switch_volume(1000, true, true, 100, true), Some(0));
    }

    #[test]
    fn manual_volume_input_rejects_invalid_and_out_of_range_values() {
        assert_eq!(parse_volume_input(""), None);
        assert_eq!(parse_volume_input("abc"), None);
        assert_eq!(parse_volume_input("5001"), None);
        assert_eq!(parse_volume_input("10000"), None);
        assert_eq!(parse_volume_input("-1"), None);
    }

    #[test]
    fn dsp_amp_maps_the_display_scale_to_fifty_db_at_maximum() {
        for (slider, expected) in [
            (0, 0), (10, 10), (40, 40), (100, 100), (200, 190), (400, 681),
            (600, 2448), (1000, 31_623), (2000, 31_623), (5000, 31_623), (6000, 31_623),
        ] {
            assert_eq!(display_boost_percent(slider), expected);
        }
        let max_gain = f32::from(display_boost_percent(1000)) / 100.0;
        let max_db = 20.0 * max_gain.log10();
        assert!(
            (max_db - 50.0).abs() < 0.01,
            "1000% mapped to {max_db:.3} dB"
        );

        let mut previous = 0;
        for value in 0..=MAX_VOLUME_PERCENT {
            let boosted = display_boost_percent(value);
            assert!(boosted <= volume_boss_dsp::MAX_BOOST_PERCENT);
            assert!(boosted >= previous, "Amp curve fell at {value}%");
            previous = boosted;
        }
    }

    #[test]
    #[cfg(windows)]
    fn saved_boost_does_not_jump_when_upgrading() {
        // Each test thread gets an empty in-memory preference store.
        for key in ["ProtectedGainVolumePercent", "FixedGainVolumePercent", "VolumePercent"] {
            for (old, expected) in [(0, 0), (75, 75), (100, 100), (101, 100), (1000, 100)] {
                std::thread::spawn(move || {
                    assert_eq!(load_saved_volume(32), 32);
                    setting_values::write(key, old);
                    assert_eq!(load_saved_volume(32), expected);
                    assert_eq!(setting_values::read(VOLUME_PERCENT_VALUE), Some(u32::from(expected)));
                    setting_values::write(key, 14);
                    assert_eq!(load_saved_volume(32), expected);
                    for explicit in [0, 65, 425, 1000] {
                        save_volume_setting(explicit).unwrap();
                        assert_eq!(load_saved_volume(32), explicit);
                    }
                })
                .join()
                .unwrap();
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn amp_meter_reports_overloads_and_suggests_a_lower_setting() {
        assert_eq!(amp_meter_text(400, 0., 0.), "Silence");
        assert_eq!(amp_meter_text(400, 0.5, 0.6), "Peak -6.0 dBFS");
        let advice = suggested_volume(400, 2.).unwrap();
        assert!(advice < 400);
        assert_eq!(amp_meter_text(400, 1.5, 2.), format!("OVER +6.0 dBTP · try {advice}%"));
        assert_eq!(amp_meter_text(400, 2., 2.), format!("OVER +6.0 dBFS · try {advice}%"));
        assert_eq!(amp_meter_text(400, 0.9, 2.), format!("OVER +6.0 dBTP · try {advice}%"));
    }

    #[test]
    fn peak_advice_is_conservative_and_does_not_change_fixed_gain() {
        assert_eq!(suggested_volume(1000, 0.9), None);
        for peak in [1.1, 2.0, 12.0, 316.23] {
            let recommended = suggested_volume(1000, peak).unwrap();
            assert!(f32::from(display_boost_percent(recommended)) * peak / 31623.0 <= 0.951);
        }
        assert_eq!(display_boost_percent(1000), 31623);
    }

    #[test]
    fn invalid_input_warning_uses_the_gold_theme_without_red_accents() {
        assert_eq!(WARNING, GOLD_BRIGHT);
        assert_eq!(GOLD, Color32::from_rgb(232, 198, 55));
    }

    #[test]
    fn window_identity_matches_app_and_excludes_explorer_and_tray_helper() {
        assert!(is_app_main_window_identity("Volume Tools", "Window Class"));
        assert!(!is_app_main_window_identity(
            "Volume Tools",
            "CabinetWClass"
        ));
        assert!(!is_app_main_window_identity(
            "Volume Tools",
            "ExploreWClass"
        ));
        assert!(!is_app_main_window_identity(
            "Volume Tools",
            "tray_icon_app"
        ));
        assert!(!is_app_main_window_identity(
            "Volume Tools",
            "VolumeToolsTrayClass"
        ));
        assert!(!is_app_main_window_identity("", "Window Class"));
        assert!(!is_app_main_window_identity("Other App", "Window Class"));
    }

    #[test]
    fn executable_name_matching_is_case_insensitive_and_covers_installed_aliases() {
        assert!(is_matching_executable_name(
            "VolumeTools.exe",
            Some("volume-tools.exe")
        ));
        assert!(is_matching_executable_name(
            "VOLUME-TOOLS.EXE",
            Some("volume-tools.exe")
        ));
        assert!(is_matching_executable_name("VolumeTools.exe", None));
        assert!(!is_matching_executable_name(
            "explorer.exe",
            Some("volume-tools.exe")
        ));
        assert!(!is_matching_executable_name("notepad.exe", None));
    }

    #[cfg(windows)]
    #[test]
    fn held_peak_uses_maximum_true_peak_in_either_order_and_expires() {
        use volume_tools_router::{MeterReading, measure_peak};
        let tag = |r: MeterReading| MeterReading { gain: 100, generation: 1, ..r };
        let a = tag(measure_peak(&[0.85, 0.85, -0.85], 1));
        let b = tag(measure_peak(&[0.95, 0.60], 1));
        let quiet = tag(measure_peak(&[0.1], 1));
        let t = Instant::now();
        assert!(a.output < b.output && a.true_peak > b.true_peak && b.true_peak > 1.0);
        for [first, second] in [[a, b], [b, a]] {
            let mut h = OverloadHistory::default();
            h.update(t, 100, first);
            let held = h.update(t + Duration::from_secs(1), 100, second);
            assert_eq!(held, a);
            assert_eq!(suggested_volume(100, held.true_peak), Some(72));
            assert_eq!(h.update(t + Duration::from_secs(5), 100, quiet), second);
            assert_eq!(h.update(t + Duration::from_secs(6), 100, quiet), quiet);
        }
        let mut h = OverloadHistory::default();
        h.update(t, 100, a);
        let protected = MeterReading { protected: true, ..quiet };
        assert_eq!(h.update(t, 100, protected), protected);
    }

    #[cfg(windows)]
    #[test]
    fn clean_output_preference_is_independent_of_amp_and_raw_is_guarded() {
        assert!(load_clean_output());
        for clean in [false, true] {
            setting_values::write(CLEAN_OUTPUT_VALUE, u32::from(clean));
            for amp in [false, true] {
                let settings = load_audiophile_settings(amp);
                assert_eq!(settings.clean_output(), clean);
                assert_eq!(settings.enabled, amp);
            }
        }
        assert!(allow_clean_switch(false, 1000, 31623));
        assert!(!allow_clean_switch(true, 101, 100));
        assert!(!allow_clean_switch(true, 100, 31623));
        assert!(allow_clean_switch(true, 100, 100));
    }

    #[cfg(windows)]
    #[test]
    fn amp_renderer_and_device_formats_describe_the_opened_path() {
        use volume_tools_router::{CHANNEL_MASK_5_1_2, CHANNEL_MASK_7_1, CHANNEL_MASK_7_1_4};
        assert_eq!(renderer_text(2, 8, CHANNEL_MASK_7_1, true), "Stereo · Front pair");
        assert_eq!(renderer_text(6, 8, CHANNEL_MASK_7_1, true), "3D · 7.1");
        assert_eq!(renderer_text(8, 8, CHANNEL_MASK_5_1_2, true), "3D · 5.1.2");
        assert_eq!(renderer_text(8, 12, CHANNEL_MASK_7_1_4, true), "3D · 7.1.4");
        assert_eq!(renderer_text(8, 2, 3, false), "Downmix");
        assert_eq!(format_resolution(48000, 24, false), "24-bit PCM · 48 kHz");
        assert_eq!(format_resolution(44100, 32, true), "32-bit float · 44.1 kHz");
        assert_eq!(format_resolution(0, 0, false), "Unavailable");
    }

    #[cfg(windows)]
    #[test]
    fn warning_uses_recent_peaks_at_the_same_gain_only() {
        let mut h = OverloadHistory::default();
        let t = Instant::now();
        assert_eq!(display_boost_percent(400), 681);
        let mut read = |secs, volume, gain, generation, output| {
            h.update(t + Duration::from_secs(secs), volume, volume_tools_router::MeterReading {
                gain, generation, samples: 96, output, true_peak: output, ..Default::default()
            }).output
        };
        assert_eq!(read(0, 400, 681, 1, 5.0655), 5.0655);
        let high = read(4, 400, 681, 1, 0.01);
        assert_eq!(high, 5.0655);
        let v = suggested_volume(400, high).unwrap();
        assert!(f32::from(display_boost_percent(v)) / 681.0 * high <= 0.89);
        assert_eq!(read(6, 400, 681, 1, 0.7), 0.7);
        assert_eq!(read(7, 400, 681, 1, 3.0), 3.0);
        assert_eq!(read(8, 1000, 681, 1, 3.0), 0.0);
        assert_eq!(read(9, 1000, 31623, 2, 3.0), 3.0);
        assert_eq!(read(10, 1000, 31623, 3, 1.25), 1.25);
    }

    #[test]
    fn master_3d_needs_no_optional_presets() {
        let off = spatial_controls(false, 27, 100, 0, 0);
        assert_eq!(volume_boss_dsp::unpack_sound_3d_params_ex(off), (0,0,0,volume_boss_dsp::ROOM_OFF));
        assert_eq!(SPATIAL_MOTION_MODES[0].0, "Off");
        assert_eq!(volume_boss_dsp::HrtfProfile::from_u8(BASE_3D_PROFILE as u8).name(), "Off");
        assert_ne!(off, spatial_controls(true, 0, 0, 0, 0));
        for motion in volume_boss_dsp::MOTION_MENU {
            let v = spatial_controls(false, 1, 100, 55, motion);
            assert_eq!(volume_boss_dsp::unpack_sound_3d_params_ex(v), (0,0,55,volume_boss_dsp::ROOM_OFF | motion as u8));
        }
    }

    #[test]
    fn balanced_keeps_room_slot_zero_and_ten_choices() {
        assert_eq!(super::SOUND_3D_MODES[0].0, "Balanced");
        assert_eq!(volume_boss_dsp::ROOM_MENU[0], 0);
        assert_eq!(volume_boss_dsp::ROOM_MENU.len(), 10);
    }

    #[test]
    fn volume_notice_fits_and_distinguishes_pending_gain_from_windows_volume() {
        let ctx = egui::Context::default();
        install_ui_font(&ctx);
        for (width, height) in [(216.0, 80.0), (248.0, 88.0), (280.0, 92.0)] {
            let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(width, height));
            for pending in [false, true] {
                let output = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| show_volume_notice(ui, rect,
                        pending.then(|| ("Driver signature blocked (Code 52)".into(),
                            "Requested 1000%  ·  Windows 37%".into()))));
                });
                let mut labels = Vec::new();
                for shape in output.shapes {
                    if let egui::Shape::Text(t) = shape.shape {
                        let bounds = t.visual_bounding_rect();
                        assert!(rect.expand(1.0).contains_rect(bounds), "{}", t.galley.text());
                        assert!((bounds.center().x - rect.center().x).abs() < 2.0);
                        labels.push(t.galley.text().to_owned());
                    }
                }
                assert_eq!(labels.len(), 4);
                if pending {
                    assert_eq!(labels[0], "BOOST INACTIVE");
                    assert!(labels[1].contains("Code 52"));
                    assert_eq!(labels[2], "Requested 1000%  ·  Windows 37%");
                    continue;
                }
                assert_eq!(labels[0], "DANGER");
                assert_eq!(labels[1..].join(" "), "Volumes above 100% can damage speakers, headphones, or hearing. Use at your own risk; no liability is accepted.");
            }
        }
    }

    #[test]
    fn warning_box_fits_symmetrically_beside_percent_readout() {
        let row = egui::Rect::from_min_size(egui::pos2(42.0, 120.0), Vec2::new(416.0, 94.0));
        let percent_right = 42.0 + 150.0;
        let rect = warning_box_rect(row, percent_right);
        assert_eq!(rect.right(), row.right());
        assert!((rect.left() - (percent_right + 16.0)).abs() < 0.01);
        assert!((rect.center().y - row.center().y).abs() < 0.01);
        assert_eq!(rect.height(), 90.0);
    }

    #[test]
    fn warning_box_remains_valid_when_window_is_minimized() {
        let row = egui::Rect::from_min_size(egui::pos2(42.0, 120.0), Vec2::ZERO);
        let warning = warning_box_rect(row, 100.0);
        assert!(warning.left() <= warning.right());
        assert!(warning.top() <= warning.bottom());
        let sized = warning_box_rect_sized(row, 80.0, 200.0);
        assert!(sized.left() <= sized.right());
    }

    #[test]
    fn rotate_vec2_preserves_length_and_identity_at_zero() {
        let v = Vec2::new(6.0, -8.0);
        assert_eq!(rotate_vec2(v, 0.0), v);
        let rotated = rotate_vec2(v, std::f32::consts::FRAC_PI_2);
        assert!((rotated.length() - v.length()).abs() < 1e-4);
        assert!((rotated.x - 8.0).abs() < 1e-4);
        assert!((rotated.y - 6.0).abs() < 1e-4);
    }

    #[test]
    fn sound_3d_setting_reads_safely() {
        let _ = load_sound_3d_setting();
    }

    #[test]
    fn sound_3d_mode_reads_and_writes_safely() {
        let prev = load_sound_3d_mode();
        save_sound_3d_mode(27);
        assert_eq!(load_sound_3d_mode(), 27);
        assert_eq!(SOUND_3D_MODES.len(), volume_boss_dsp::SOUND_3D_MODE_COUNT);
        save_sound_3d_mode(prev);
    }

    #[test]
    fn sound_3d_motion_reads_and_writes_safely() {
        let prev = load_sound_3d_motion();
        save_sound_3d_motion(13);
        assert_eq!(load_sound_3d_motion(), 0);
        save_sound_3d_motion(15);
        assert_eq!(load_sound_3d_motion(), 15);
        assert_eq!(
            SPATIAL_MOTION_MODES.len(),
            volume_boss_dsp::SPATIAL_MOTION_MODE_COUNT
        );
        save_sound_3d_motion(prev);
    }

    #[test]
    fn sound_3d_reverb_and_intensity_reads_and_writes_safely() {
        let prev_reverb = load_sound_3d_reverb_percent();
        let prev_intensity = load_sound_3d_intensity_percent();

        save_sound_3d_reverb_percent(45);
        assert_eq!(load_sound_3d_reverb_percent(), 45);

        save_sound_3d_intensity_percent(80);
        assert_eq!(load_sound_3d_intensity_percent(), 80);

        save_sound_3d_reverb_percent(prev_reverb);
        save_sound_3d_intensity_percent(prev_intensity);
    }

    #[test]
    fn sound_3d_room_elevation_and_custom_reads_and_writes_safely() {
        let prev_room = load_sound_3d_room_percent();
        let prev_elev = load_sound_3d_elevation_code();
        let prev_hrtf = load_sound_3d_hrtf_profile();
        save_sound_3d_hrtf_profile(2);
        assert_eq!(load_sound_3d_hrtf_profile(), 2);
        save_sound_3d_hrtf_profile(prev_hrtf);
        let (prev_prof, prev_croom, prev_celev) = load_sound_3d_custom_profile();

        save_sound_3d_room_percent(72);
        assert_eq!(load_sound_3d_room_percent(), 72);

        let code = volume_boss_dsp::encode_elevation_opt(Some(-45));
        save_sound_3d_elevation_code(code);
        assert_eq!(load_sound_3d_elevation_code(), code);

        let custom = volume_boss_dsp::Sound3dModeProfile {
            side_expansion: 1.75,
            wet_gain: 0.34,
            reverb_feedback: 0.88,
            reverb_damp: 0.25,
            sub_bass_gain: 1.40,
            vocal_focus_gain: 1.25,
            cross_bleed: 0.24,
            early_refl_gain: 0.30,
        };
        save_sound_3d_custom_profile(custom, 85, volume_boss_dsp::encode_elevation_opt(Some(60)));
        let (loaded, lroom, lelev) = load_sound_3d_custom_profile();
        assert!((loaded.side_expansion - custom.side_expansion).abs() < 0.02);
        assert_eq!(lroom, 85);
        assert_eq!(volume_boss_dsp::decode_elevation_opt(lelev), Some(60));

        save_sound_3d_room_percent(prev_room);
        save_sound_3d_elevation_code(prev_elev);
        save_sound_3d_custom_profile(prev_prof, prev_croom, prev_celev);
    }

    #[test]
    fn target_language_setting_reads_safely() {
        let lang = load_target_language();
        assert!(!lang.is_empty());
    }

    #[test]
    fn target_language_menu_uses_full_names_instead_of_codes() {
        let turkish = TARGET_LANGUAGES
            .iter()
            .find(|(code, _, _)| *code == "tr-TR")
            .map(|(_, display_name, _)| *display_name);
        assert_eq!(turkish, Some("Turkish"));
        assert!(
            TARGET_LANGUAGES
                .iter()
                .all(|(_, display_name, _)| display_name.len() > 2)
        );
    }

    #[test]
    fn dubbing_setting_reads_and_writes_safely() {
        let prev = load_dubbing_setting();
        save_dubbing_setting(true);
        assert!(load_dubbing_setting());
        save_dubbing_setting(false);
        assert!(!load_dubbing_setting());
        save_dubbing_setting(prev);
    }

    #[test]
    fn eq_modes_and_save_slot_count_are_well_formed() {
        assert_eq!(EQ_SAVE_SLOT_COUNT, 9);
        assert_eq!(EQ_TOP_PRESETS.len(), 5);
        assert_eq!(EQ_BOTTOM_PRESETS.len(), 6);

        let all_modes: Vec<_> = EQ_TOP_PRESETS
            .iter()
            .chain(EQ_BOTTOM_PRESETS.iter())
            .collect();
        assert!(all_modes.iter().any(|(name, _)| *name == "Pop"));
        assert!(all_modes.iter().any(|(name, _)| *name == "Movie"));
        assert!(!all_modes.iter().any(|(name, _)| *name == "Reset"));

        for (i, (name, bands)) in all_modes.iter().enumerate() {
            assert!(bands.iter().all(|g| (-12.0..=12.0).contains(g)));
            assert!(bands.iter().any(|g| g.abs() >= 1.0));
            let packed = volume_boss_dsp::pack_eq_state(true, bands);
            let (enabled, unpacked) = volume_boss_dsp::unpack_eq_state(packed);
            assert!(enabled);
            assert_eq!(unpacked, *bands, "preset {name} did not round-trip cleanly");

            for (other_name, other_bands) in all_modes.iter().skip(i + 1) {
                assert_ne!(name, other_name);
                assert_ne!(
                    bands, other_bands,
                    "presets {name} and {other_name} should differ"
                );
            }
        }
    }

    #[test]
    fn install_ui_font_supports_global_unicode_scripts() {
        let ctx = egui::Context::default();
        super::install_ui_font(&ctx);
        super::ensure_extended_ui_fonts(&ctx);
        // Trigger a minimal frame so the font atlas/font definitions initialize and validate cleanly.
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 360.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.fonts_mut(|fonts| {
                    let font_id = egui::FontId::proportional(14.0);
                    for sample in [
                        "ÇçĞğİıÖöŞşÜü",
                        "Привет мир",
                        "Γεια σου",
                        "مرحبا بالعالم",
                        "שלום",
                        "你好世界",
                        "こんにちはカタカナ",
                        "안녕하세요",
                        "नमस्ते",
                        "নমস্কার ગુજરાતી ਸਤ ਸ੍ਰੀ ਅਕਾਲ",
                        "வணக்கம் నమస్కారం ನಮಸ್ಕಾರ നമസ്കാരം",
                        "สวัสดี",
                        "ສະບາຍດີ សួស្តី මම ආයුබෝවන්",
                        "မင်္ဂလာပါ བཀྲ་ཤིས་",
                        "ꦱꦸꦒꦼꦁ ᠰᠠᠢᠨ ᎣᏏᏲ",
                        "ሰላም 😀",
                        "გამარჯობა Բարև",
                    ] {
                        let galley = fonts.layout_no_wrap(
                            sample.to_owned(),
                            font_id.clone(),
                            egui::Color32::WHITE,
                        );
                        assert!(
                            !galley.rows.is_empty(),
                            "Expected laid-out glyphs for sample `{sample}`"
                        );
                        for row in &galley.rows {
                            for glyph in &row.glyphs {
                                assert_ne!(
                                    glyph.chr, '\u{FFFD}',
                                    "Unexpected replacement glyph in `{sample}`"
                                );
                                let is_combining_mark = matches!(
                                    glyph.chr as u32,
                                    0x0300..=0x036F
                                        | 0x0483..=0x0489
                                        | 0x0591..=0x05C7
                                        | 0x0610..=0x065F
                                        | 0x0670
                                        | 0x06D6..=0x06ED
                                        | 0x0900..=0x0903
                                        | 0x093A..=0x094F
                                        | 0x0951..=0x0957
                                        | 0x0962..=0x0963
                                        | 0x0981..=0x0983
                                        | 0x09BC
                                        | 0x09BE..=0x09CD
                                        | 0x09D7
                                        | 0x09E2..=0x09E3
                                        | 0x0A01..=0x0A03
                                        | 0x0A3C..=0x0A4D
                                        | 0x0A70..=0x0A71
                                        | 0x0A81..=0x0A83
                                        | 0x0ABC
                                        | 0x0ABE..=0x0ACD
                                        | 0x0AE2..=0x0AE3
                                        | 0x0B01..=0x0B03
                                        | 0x0B3C
                                        | 0x0B3E..=0x0B4D
                                        | 0x0B56..=0x0B57
                                        | 0x0B82
                                        | 0x0BBE..=0x0BCD
                                        | 0x0BD7
                                        | 0x0C00..=0x0C04
                                        | 0x0C3E..=0x0C56
                                        | 0x0C81..=0x0C83
                                        | 0x0CBC
                                        | 0x0CBE..=0x0CD6
                                        | 0x0D00..=0x0D03
                                        | 0x0D3B..=0x0D4D
                                        | 0x0D57
                                        | 0x0D81..=0x0D83
                                        | 0x0DCA
                                        | 0x0DCF..=0x0DDF
                                        | 0x0E31
                                        | 0x0E34..=0x0E3A
                                        | 0x0E47..=0x0E4E
                                        | 0x0EB1
                                        | 0x0EB4..=0x0EBC
                                        | 0x0EC8..=0x0ECD
                                        | 0x0F18..=0x0F19
                                        | 0x0F35
                                        | 0x0F37
                                        | 0x0F39
                                        | 0x0F71..=0x0F84
                                        | 0x0F86..=0x0F87
                                        | 0x0F8D..=0x0FBC
                                        | 0x0FC6
                                        | 0x102B..=0x103E
                                        | 0x1056..=0x1059
                                        | 0x17B4..=0x17D3
                                        | 0x180B..=0x180D
                                        | 0x1885..=0x1886
                                        | 0x1A17..=0x1A1B
                                        | 0x1B00..=0x1B04
                                        | 0x1B34..=0x1B44
                                        | 0xA980..=0xA983
                                        | 0xA9B3..=0xA9C0
                                        | 0xFE00..=0xFE0F
                                        | 0xFE20..=0xFE2F
                                );
                                assert!(
                                    glyph.size().x > 0.0
                                        || is_combining_mark
                                        || glyph.chr.is_whitespace(),
                                    "Missing font glyph for `{}` (U+{:04X}) in `{sample}`",
                                    glyph.chr,
                                    glyph.chr as u32
                                );
                            }
                        }
                    }
                });
            });
        });
    }

    #[cfg(windows)]
    #[test]
    fn amp_settings_card_fits_200px_with_amp_label_and_right_aligned_switches() {
        use super::{
            AMP_SETTINGS_CARD_HEIGHT, APP_CARD_WIDTH, Vec2, compact_control_visuals, egui,
            engine_control, render_amp_settings_body,
        };

        let ctx = egui::Context::default();
        let inner_width = APP_CARD_WIDTH - 30.0;
        let inner_height = AMP_SETTINGS_CARD_HEIGHT - 16.0;
        assert_eq!(AMP_SETTINGS_CARD_HEIGHT, 200.0);

        let mut amp_enabled = true;
        let mut clean = true;
        let telemetry = engine_control::DirectDriveTelemetry::default();
        let mut used_height = 0.0_f32;

        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(APP_CARD_WIDTH, AMP_SETTINGS_CARD_HEIGHT),
            )),
            ..Default::default()
        };
        let output = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                compact_control_visuals(ui, false);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
                ui.set_min_width(inner_width);
                ui.set_max_width(inner_width);
                ui.set_width(inner_width);
                ui.set_min_height(inner_height);
                ui.set_max_height(inner_height);
                let top = ui.cursor().top();
                render_amp_settings_body(ui, telemetry, 1000, &mut amp_enabled, &mut clean);
                used_height = ui.cursor().top() - top;
            });
        });

        assert!(
            used_height <= inner_height,
            "Amp card contents ({used_height:.1} px) exceeded 200px card inner height ({inner_height:.1} px)"
        );

        let mut bypass_height = 0.0_f32;
        amp_enabled = false;
        clean = false;
        let raw_bypass = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(APP_CARD_WIDTH, AMP_SETTINGS_CARD_HEIGHT),
            )),
            ..Default::default()
        };
        let bypass_output = ctx.run(raw_bypass, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                compact_control_visuals(ui, false);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
                ui.set_min_width(inner_width);
                ui.set_max_width(inner_width);
                ui.set_width(inner_width);
                ui.set_min_height(inner_height);
                ui.set_max_height(inner_height);
                let top = ui.cursor().top();
                render_amp_settings_body(ui, telemetry, 1000, &mut amp_enabled, &mut clean);
                bypass_height = ui.cursor().top() - top;
            });
        });
        assert!(
            bypass_height <= inner_height,
            "Amp card contents ({bypass_height:.1} px) exceeded 200px card inner height ({inner_height:.1} px)"
        );

        let collect_texts = |shapes: &[egui::epaint::ClippedShape]| -> Vec<(String, f32, f32)> {
            shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => {
                        Some((text.galley.text().to_owned(), text.pos.x, text.pos.y))
                    }
                    _ => None,
                })
                .collect()
        };
        let texts = collect_texts(&output.shapes);
        assert!(!texts.iter().any(|(t,_,_)| t=="Objects"));
        assert!(!texts.iter().any(|(t,_,_)| t.contains("dB range") || t.contains("Native 20 ms")));
        assert!(
            !texts.iter().any(|(t, _, _)| t.contains("Power Gain")),
            "Power Gain text must be removed"
        );

        assert!(texts.iter().any(|(t, _, _)| t == "Pending · Restoration · Clean"));
        assert!(texts.iter().any(|(t, _, _)| t == "For RAW, lower to 100%"));
        let bypass_texts = collect_texts(&bypass_output.shapes);
        for labels in [&texts, &bypass_texts] {
            assert!(labels.iter().any(|(t, _, _)| t.contains("316.23×") && t.contains("+50.0 dB digital")));
            for required in ["Clean output", "Target", "Windows mix", "Route"] {
                assert!(labels.iter().any(|(t, _, _)| t == required), "Missing {required}");
            }
        }
        for removed in ["Restore", "Testing", "A/B", "R128", "2×"] {
            assert!(
                !bypass_texts.iter().any(|(t, _, _)| t.contains(removed)),
                "{removed} must not appear in Amp card UI"
            );
        }
        assert!(
            !bypass_texts.iter().any(|(t, _, _)| t == "Calibrate"),
            "Calibrate control must be removed"
        );
        assert!(
            !bypass_texts.iter().any(|(t, _, _)| t == "Speaker"),
            "Speaker calibration row must be removed"
        );
        assert!(bypass_texts.iter().any(|(t, _, _)| t == "Pending · Direct · RAW"));
    }

    #[cfg(windows)]
    #[test]
    fn display_dubbing_card_fits_fixed_240px_for_tallest_provider() {
        use super::{
            APP_CARD_WIDTH, DISPLAY_DUBBING_CARD_HEIGHT, TranslationModelList, Vec2,
            WALLPAPER_SETTINGS_CARD_HEIGHT, compact_control_visuals, dubbing, egui,
            render_dubbing_settings_body,
        };

        assert_eq!(DISPLAY_DUBBING_CARD_HEIGHT, 240.0);
        assert_eq!(WALLPAPER_SETTINGS_CARD_HEIGHT, 240.0);
        let ctx = egui::Context::default();
        let inner_width = APP_CARD_WIDTH - 30.0;
        let inner_height = DISPLAY_DUBBING_CARD_HEIGHT - 16.0;
        let mut settings = dubbing::TranslationSettings::default();
        for provider in [dubbing::TranslationProvider::Custom, dubbing::TranslationProvider::HuggingFace, dubbing::TranslationProvider::Local] {
            settings.provider = provider;
            settings.custom_endpoint = "https://example.invalid/v1/chat/completions".to_owned();
            settings.custom_api_key = "secret".to_owned();
            settings.custom_model = "model-x".to_owned();
            let mut model_list = TranslationModelList {
                request: Some(dubbing::ModelListRequest::Custom {
                    endpoint: settings.custom_endpoint.clone(),
                    key: settings.custom_api_key.clone(),
                }),
                result: Some(Err(dubbing::ModelListError::Failed(
                    "HTTP 401 unauthorized".to_owned(),
                ))),
                ..TranslationModelList::default()
            };
            let mut status = Some("Model download failed. Check the connection and retry downloading the selected model.".to_owned());
            let mut used_height = 0.0_f32;
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(APP_CARD_WIDTH, DISPLAY_DUBBING_CARD_HEIGHT),
                )),
                ..Default::default()
            };
            let output = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut card=ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                        ui.cursor().min,Vec2::new(inner_width,inner_height))));
                    let ui=&mut card;
                    compact_control_visuals(ui, false);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
                    ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
                    ui.set_min_width(inner_width);
                    ui.set_max_width(inner_width);
                    ui.set_width(inner_width);
                    let top = ui.cursor().top();
                    // Account for "Display & Dubbing BETA" header + Display 3-column combos + separator (~72 px)
                    ui.add_space(72.0);
                    render_dubbing_settings_body(
                        ui,
                        &mut settings,
                        &mut model_list,
                        &mut status,
                        &mut "auto".to_owned(),
                        &mut "tr-TR".to_owned(),
                    );
                    assert!(
                        ui.min_rect().width() <= inner_width + 1.,
                        "{provider:?} width overflow {:?}",
                        ui.min_rect()
                    );
                    used_height = ui.cursor().top() - top;
                });
            });
            if provider == dubbing::TranslationProvider::Local {
                let labels: Vec<_> = output.shapes.iter().filter_map(|item| match &item.shape {
                    egui::Shape::Text(text) => Some(text.galley.text()),
                    _ => None,
                }).collect();
                for label in ["Provider", "Speech", "Translate", "Voice", "Smart Match", "Save"] {
                    assert!(labels.contains(&label), "Missing {label} in {labels:?}");
                }
                assert!(!labels.contains(&"Rematch"));
                assert!(!labels.iter().any(|label| label.starts_with("Download ~")));
                assert!(!labels.contains(&"All models"));
            }
            assert!(
                used_height <= inner_height,
                "{provider:?} Display & Dubbing contents ({used_height:.1} px) exceeded 240px card inner height ({inner_height:.1} px)"
            );
        }
    }
}
