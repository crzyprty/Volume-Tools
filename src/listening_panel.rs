use super::{GOLD_BRIGHT, MUTED, egui, queue_reg_u32, setting_values};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use volume_tools_router::{Listening, diagnostics, spatial};

const KEYS: [&str; 2] = ["ListeningV1", "HeadphoneTrimV1"];
type Check = fn() -> Result<String, String>;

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

    pub fn show(&mut self, ui: &mut egui::Ui, active: bool) {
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
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("LISTENING PROFILE")
                    .strong()
                    .color(GOLD_BRIGHT)
                    .size(11.5),
            );
            if !active || !volume_tools_router::route_running() {
                ui.label(
                    egui::RichText::new("3D route inactive")
                        .size(11.)
                        .color(MUTED),
                );
            }
            if ui.small_button("Reset profile").clicked() {
                self.settings = Listening::default();
            }
        });
        let s = &mut self.settings;
        ui.small("Dialogue uses the center channel or the shared part of stereo.");
        ui.add(
            egui::Slider::new(&mut s.dialogue, 0..=100)
                .suffix("%")
                .text("Dialogue clarity"),
        );
        ui.add(
            egui::Slider::new(&mut s.center_db, -12..=6)
                .suffix(" dB")
                .text("Center level"),
        );
        ui.collapsing("Headphone calibration",|ui| {
            ui.small("Use centered speech at a comfortable level. Reduce the louder ear until the voice is centered. Adjust head size for width and ear cues for front / back separation.");
            ui.add(egui::Slider::new(&mut s.left_db,-12..=0).suffix(" dB").text("Left trim"));
            ui.add(egui::Slider::new(&mut s.right_db,-12..=0).suffix(" dB").text("Right trim"));
            ui.add(egui::Slider::new(&mut s.head_pct,-20..=20).suffix("%").text("Head size"));
            ui.add(egui::Slider::new(&mut s.pinna_pct,-30..=30).suffix("%").text("Ear cues"));
        });
        ui.add(
            egui::Slider::new(&mut s.height_pct, 0..=100)
                .suffix("%")
                .text("Speaker height mix"),
        )
        .on_hover_text(
            "Moves part of the speaker bed to the upper pair(s) on 5.1.2 or 7.1.4 PCM outputs.",
        );
        ui.checkbox(&mut s.spatial_voice, "Windows Spatial Audio for dubbed speech")
            .on_hover_text("Position the voice in front. Uses regular playback if Windows cannot open the object stream.");
        if prior != *s {
            s.publish();
            for (key, word) in KEYS.into_iter().zip(s.words()) {
                queue_reg_u32(key, word);
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let checks: [(&str,&str,Check);4]=[
                ("Check effects","Compare 3D, EQ and Amp on two seconds of current system audio in memory. No recording is saved.",diagnostics::system_audio_check),
                ("Output","Read speaker layout and Windows Spatial Audio support.",spatial::probe),
                ("Object test","Play a quiet moving object for two seconds on the selected Windows spatial output.",spatial::demo),
                ("DSP timing","Measure 10 ms blocks at 48 kHz. Excludes device and system latency.",diagnostics::benchmark),
            ];
            for (label,hint,action) in checks {
                if ui.add_enabled(self.pending.is_none(),egui::Button::new(label).small()).on_hover_text(hint).clicked() {
                    self.run(ui.ctx().clone(),action);
                }
            }
        });
        if !self.message.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(&self.message).size(11.5)).wrap());
        }
    }
}
