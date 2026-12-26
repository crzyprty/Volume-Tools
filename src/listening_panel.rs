use super::{GOLD_BRIGHT, MUTED, egui, queue_reg_u32, setting_values};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use volume_tools_router::{Listening, diagnostics, spatial};

const KEYS: [&str; 2] = ["ListeningV1", "HeadphoneTrimV1"];
type Check = fn() -> Result<String, String>;

fn profile_status(requested: bool, running: bool, room: bool) -> &'static str {
    match (requested, running, room) {
        (false, _, _) => "3D off",
        (true, false, _) => "Waiting for route",
        (true, true, false) => "3D active · Room off",
        (true, true, true) => "3D active",
    }
}

pub struct Panel {
    settings: Listening,
    pending: Option<Receiver<Result<String, String>>>,
    message: String,
}
impl Panel {
    pub fn load() -> Self {
        let settings =
            Listening::from_words(KEYS.map(|key| setting_values::read(key).unwrap_or_default()));
        settings.publish();
        Self {
            settings,
            pending: None,
            message: String::new(),
        }
    }

    fn run(&mut self, ctx: egui::Context, action: Check) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.message = "Checking…".to_owned();
        if std::thread::Builder::new()
            .name("studio-check".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let _ = tx.send(action());
                ctx.request_repaint();
            })
            .is_err()
        {
            self.pending = None;
            self.message = "Could not start audio check".into();
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, requested: bool, active: bool, room: bool) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => ui
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(200)),
                result => {
                    self.message = match result {
                        Ok(Ok(s)) | Ok(Err(s)) => s,
                        Err(_) => "Audio check stopped".into(),
                    };
                    self.pending = None;
                }
            }
        }
        let prior = self.settings;
        ui.spacing_mut().item_spacing.y = 4.;
        ui.spacing_mut().button_padding = egui::vec2(5., 2.);
        ui.spacing_mut().interact_size.y = 20.;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("LISTENING PROFILE")
                    .strong()
                    .color(GOLD_BRIGHT)
                    .size(10.),
            );
            let running = active && volume_tools_router::route_running();
            ui.label(
                egui::RichText::new(profile_status(requested, running, room))
                    .size(10.)
                    .color(MUTED),
            )
            .on_hover_text("Listening settings save automatically. Spatial dubbing uses a separate Windows audio stream.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(egui::RichText::new("Reset profile").size(10.))
                    .clicked()
                {
                    self.settings = Listening::default();
                }
            });
        });
        let s = &mut self.settings;
        let width = ui.available_width();
        let row =
            |ui: &mut egui::Ui, n: i32, min: i32, max: i32, label: &str, unit: &str, hint: &str| {
                let mut value = n as f32;
                super::show_studio_horizontal_slider(
                    ui,
                    width,
                    &mut value,
                    min as f32,
                    max as f32,
                    0.,
                    label,
                    &format!("{n}{unit}"),
                    min == -max,
                    hint,
                );
                value.round() as i32
            };
        s.dialogue = row(
            ui,
            s.dialogue.into(),
            0,
            100,
            "Dialogue",
            "%",
            "Enhance speech in the center channel or the shared part of stereo.",
        ) as u8;
        s.center_db = row(
            ui,
            s.center_db.into(),
            -12,
            6,
            "Center Level",
            " dB",
            "Adjust the center channel level.",
        ) as i8;
        s.height_pct = row(
            ui,
            s.height_pct.into(),
            0,
            100,
            "Height Mix",
            "%",
            "Send part of the mix to upper speakers on 5.1.2 or 7.1.4 outputs.",
        ) as u8;
        let mut open = ui.data(|d| {
            d.get_temp::<bool>(ui.id().with("calibration"))
                .unwrap_or(false)
        });
        ui.horizontal(|ui| {
            let text = if open {
                "Hide calibration"
            } else {
                "Headphone calibration"
            };
            if ui.button(egui::RichText::new(text).size(10.)).clicked() {
                open = !open;
            }
            ui.checkbox(
                &mut s.spatial_voice,
                egui::RichText::new("Spatial dubbing").size(10.),
            )
            .on_hover_text(
                "Place dubbed speech in front using Windows Spatial Audio when available.",
            );
        });
        let id = ui.id().with("calibration");
        ui.data_mut(|d| d.insert_temp(id, open));
        if open {
            s.left_db = row(
                ui,
                s.left_db.into(),
                -12,
                0,
                "Left Trim",
                " dB",
                "Reduce left headphone level.",
            ) as i8;
            s.right_db = row(
                ui,
                s.right_db.into(),
                -12,
                0,
                "Right Trim",
                " dB",
                "Reduce right headphone level.",
            ) as i8;
            s.head_pct = row(
                ui,
                s.head_pct.into(),
                -20,
                20,
                "Head Size",
                "%",
                "Adjust perceived width.",
            ) as i8;
            s.pinna_pct = row(
                ui,
                s.pinna_pct.into(),
                -30,
                30,
                "Ear Cues",
                "%",
                "Adjust front and back separation.",
            ) as i8;
        }
        if prior != *s {
            s.publish();
            for (key, word) in KEYS.into_iter().zip(s.words()) {
                queue_reg_u32(key, word);
            }
        }
        ui.add_space(4.);
        ui.columns(4, |cols| {
            let checks: [(&str,&str,Check);4]=[
                ("Check effects","Compare standard 3D, EQ and Amp settings in memory. This checks the effect of each preset, not your active profile. No recording is saved.",diagnostics::system_audio_check),
                ("Output","Read speaker layout and Windows Spatial Audio support.",spatial::probe),
                ("Object test","Play a quiet moving object for two seconds on the selected Windows spatial output.",spatial::demo),
                ("DSP timing","Measure 10 ms blocks at 48 kHz. Excludes device and system latency.",diagnostics::benchmark),
            ];
            for (ui, (label,hint,action)) in cols.iter_mut().zip(checks) {
                if ui.add_enabled(self.pending.is_none(),egui::Button::new(egui::RichText::new(label).size(10.)).min_size(egui::vec2(ui.available_width(), 22.))).on_hover_text(hint).clicked() {
                    self.run(ui.ctx().clone(),action);
                }
            }
        });
        if !self.message.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(&self.message).size(11.5)).wrap());
        }
    }
}

#[test]
fn room_bypass_does_not_disable_the_listening_profile() {
    assert_eq!(profile_status(true, true, false), "3D active · Room off");
    assert_eq!(profile_status(true, true, true), "3D active");
    assert_eq!(profile_status(true, false, false), "Waiting for route");
    assert_eq!(profile_status(false, true, true), "3D off");
}
