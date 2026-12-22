//! Synchronized playback of independently positioned instrument recordings.
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use rodio::{Decoder, source::UniformSourceIterator};
#[cfg(not(windows))]
use rodio::{OutputStream,Sink,Source};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::BufReader,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

const LIMIT: usize = 20;
const RATE: u32 = 48_000;
const GOLD: Color32 = Color32::from_rgb(249, 206, 53);
const GOLD_BRIGHT: Color32 = Color32::from_rgb(255, 211, 52);
const MUTED: Color32 = Color32::from_rgb(143, 148, 158);
#[derive(Clone, Serialize, Deserialize)]
struct Track {
    path: PathBuf,
    name: String,
    x: f32,
    y: f32,
    #[serde(default)]
    z: f32,
    enabled: bool,
    solo: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Layout {
    enabled: bool,
    #[serde(default)]
    auto_mode: bool,
    tracks: Vec<Track>,
}

impl Layout {
    fn parameters(&self) -> Vec<u32> {
        let solo = self
            .tracks
            .iter()
            .any(|t| t.enabled && t.solo && !t.path.as_os_str().is_empty());
        self.tracks
            .iter()
            .map(|t| {
                // Pack 7-bit x, y, z (0..=126, exact center = 63) into bits 0..21; bit 22 = enabled.
                let coordinate = |p: f32| ((p.clamp(-1., 1.) + 1.) * 63.).round() as u32;
                coordinate(t.x)
                    | (coordinate(t.y) << 7)
                    | (coordinate(t.z) << 14)
                    | (u32::from(t.enabled && (!solo || t.solo)) << 22)
            })
            .collect()
    }
}

type Samples = Box<dyn Iterator<Item = f32> + Send>;
struct Voice {
    stereo: Samples,
    control: Arc<AtomicU32>,
    history: [f32; 64],
    head: usize,
    applied: Option<u32>,
    low: f32,
    gain: [f32; 2],
    target: [f32; 2],
    delay: [f32; 2],
    tone: f32,
    elev: f32,
}

impl Voice {
    fn new(stereo: Samples, control: Arc<AtomicU32>) -> Self {
        Self {
            stereo,
            control,
            history: [0.; 64],
            head: 0,
            applied: None,
            low: 0.,
            gain: [0.; 2],
            target: [0.; 2],
            delay: [0.; 2],
            tone: 1.,
            elev: 0.,
        }
    }

    fn refresh(&mut self) {
        let bits = self.control.load(Ordering::Relaxed);
        if self.applied == Some(bits) {
            return;
        }
        self.applied = Some(bits);
        let x = (bits & 127) as f32 / 63. - 1.;
        let y = ((bits >> 7) & 127) as f32 / 63. - 1.;
        let z = ((bits >> 14) & 127) as f32 / 63. - 1.;
        let distance = (x * x + y * y + z * z * 0.4).sqrt();
        let side = x / distance.max(0.4);
        let horiz_cos = (z.abs() * std::f32::consts::FRAC_PI_2 * 0.60)
            .cos()
            .clamp(0.45, 1.0);
        let angle = (1. + 0.88 * side * horiz_cos) * std::f32::consts::FRAC_PI_4;
        let level = if bits >> 22 != 0 {
            1. / (1. + 0.6 * distance)
        } else {
            0.
        };
        self.target = [angle.cos() * level, angle.sin() * level];
        self.delay = [
            side.max(0.) * 28. * horiz_cos,
            (-side).max(0.) * 28. * horiz_cos,
        ];
        self.tone = (0.94 - 0.67 * y.max(0.) - (-z).max(0.) * 0.16).clamp(0.18, 0.98);
        self.elev = z;
    }

    fn frame(&mut self) -> Option<[f32; 2]> {
        if self.head == 0 {
            self.refresh();
        }
        let mono = (self.stereo.next()? + self.stereo.next()?) * 0.5;
        self.low += self.tone * (mono - self.low);
        // Subtle overhead air presence when elevated (Z > 0), exact LP when Z <= 0
        let elevated = if self.elev > 0.05 {
            self.low + (mono - self.low) * (self.elev * 0.22)
        } else {
            self.low
        };
        self.history[self.head] = elevated;
        let out = std::array::from_fn(|ch| {
            self.gain[ch] += 0.009 * (self.target[ch] - self.gain[ch]);
            let delay = self.delay[ch];
            let a = self.head.wrapping_sub(delay as usize) & 63;
            let b = a.wrapping_sub(1) & 63;
            (self.history[a] + delay.fract() * (self.history[b] - self.history[a])) * self.gain[ch]
        });
        self.head = (self.head + 1) & 63;
        Some(out)
    }
}

struct Mixer {
    voices: Vec<Voice>,
    right: Option<f32>,
    limiter: f32,
}

impl Iterator for Mixer {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        let mut sum = [0.; 2];
        self.voices.retain_mut(|v| {
            if let Some(frame) = v.frame() {
                sum[0] += frame[0];
                sum[1] += frame[1];
                true
            } else {
                false
            }
        });
        if self.voices.is_empty() {
            return None;
        }
        let ceiling = 0.98 / sum[0].abs().max(sum[1].abs()).max(0.98);
        self.limiter = (self.limiter + 0.00008).min(ceiling);
        self.right = Some(sum[1] * self.limiter);
        Some(sum[0] * self.limiter)
    }
}

// File reads and decoding stay off the device callback. Both channels underrun
// together so starvation cannot shift the stereo frame boundary.
const BLOCK: usize = 512;
#[cfg(not(windows))]
type Block = ([f32; BLOCK], usize);
#[cfg(not(windows))]
struct Output {
    rx: std::sync::mpsc::Receiver<Block>,
    block: Block,
    offset: usize,
}
#[cfg(not(windows))]
impl Output {
    fn start(mut mixer: Mixer) -> Result<Self, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        std::thread::Builder::new()
            .name("instrument-stage-mix".into())
            .spawn(move || {
                loop {
                    let mut samples = [0.; BLOCK];
                    let mut len = 0;
                    for slot in &mut samples {
                        let Some(sample) = mixer.next() else { break };
                        *slot = sample;
                        len += 1;
                    }
                    if len == 0 || tx.send((samples, len)).is_err() || len < BLOCK {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            rx,
            block: ([0.; BLOCK], 0),
            offset: 0,
        })
    }
}
#[cfg(not(windows))]
impl Iterator for Output {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.offset == self.block.1 {
            self.block = match self.rx.try_recv() {
                Ok(block) => block,
                Err(std::sync::mpsc::TryRecvError::Empty) => ([0.; BLOCK], BLOCK),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
            };
            self.offset = 0;
        }
        self.offset += 1;
        Some(self.block.0[self.offset - 1])
    }
}
#[cfg(not(windows))]
impl Source for Output {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(not(windows))]
struct Playback {
    sink: Sink,
    _stream: OutputStream,
    controls: Vec<Arc<AtomicU32>>,
}

#[cfg(windows)]
struct Playback {
    stop: Arc<std::sync::atomic::AtomicBool>,
    worker: std::thread::JoinHandle<Result<(),String>>,
    controls: Vec<Arc<AtomicU32>>,
}
#[cfg(windows)]
impl Drop for Playback {
    fn drop(&mut self) { self.stop.store(true,Ordering::Release); }
}

impl Playback {
    fn finished(&self)->bool {
        #[cfg(windows)]
        { self.worker.is_finished() }
        #[cfg(not(windows))]
        { self.sink.empty() }
    }
}

const STAGE_SLOT_COUNT: usize = 10;

pub const STAGE_CHANNEL_PRESETS: [&str; 19] = [
    // Vocals & Speech
    "Vocal",
    "Dialogue",
    // Drums & Rhythm
    "Drums",
    "Kick",
    "Snare",
    "Hi-Hat",
    "Cymbals",
    "Percussion",
    // Bass
    "Bass Guitar",
    "Subwoofer",
    // Instruments
    "Electric Guitar",
    "Acoustic Guitar",
    "Piano",
    "Synthesizer",
    "Strings",
    "Brass",
    // Surround & Ambience
    "Surround Left",
    "Surround Right",
    "Ambience",
];

fn channel_info(name: &str) -> (&str, &'static str) {
    let desc = match name {
        "Vocal" | "Lead Vocal" | "Backing Vocal" => {
            "Place vocals on the stage using the band around 800 Hz."
        }
        "Dialogue" => "Place dialogue front and center for clear, close speech.",
        "Drums" => {
            "Move the kick below 150 Hz and cymbals above 5.8 kHz together."
        }
        "Kick" => "Position the low end of the kick drum below 150 Hz.",
        "Snare" => "Move the snare to place the backbeat on the stage.",
        "Hi-Hat" => "Pan the hi-hat above 5.8 kHz to the left or right.",
        "Cymbals" => "Position the bright highs of crash and ride cymbals above 5.8 kHz.",
        "Percussion" => "Place percussion such as tambourines, bongos and shakers.",
        "Bass Guitar" => "Move the bass line below 150 Hz.",
        "Subwoofer" => "Place deep bass and low-frequency effects below 150 Hz.",
        "Electric Guitar" => {
            "Position the upper midrange of the electric guitar."
        }
        "Acoustic Guitar" => "Place the acoustic guitar on the stage.",
        "Piano" => {
            "Position piano and keyboard sounds around 2.6 kHz."
        }
        "Synthesizer" => "Place synth leads and pads on the stage.",
        "Strings" => "Position the string section, including violins, violas and cellos.",
        "Brass" => {
            "Place brass accents from trumpets, horns and trombones."
        }
        "Surround Left" => "Position surround sound to the left of or behind the listener.",
        "Surround Right" => "Position surround sound to the right of or behind the listener.",
        "Ambience" => "Place background sounds and environmental effects.",
        _ => "Drag this point to move the sound on the 3D stage.",
    };
    (
        if name.is_empty() {
            "Audio Source"
        } else {
            name
        },
        desc,
    )
}

fn default_channel_position(name: &str) -> (f32, f32) {
    match name.to_ascii_lowercase().as_str() {
        "vocal" | "lead vocal" | "dialogue" => (0.0, -0.45),
        "backing vocal" => (-0.48, -0.20),
        "drums" => (0.0, 0.20),
        "kick" => (0.0, -0.15),
        "snare" => (-0.18, 0.15),
        "hi-hat" => (0.50, 0.05),
        "cymbals" => (-0.55, 0.28),
        "percussion" => (0.45, -0.15),
        "bass guitar" => (0.18, 0.25),
        "subwoofer" => (0.0, 0.35),
        "electric guitar" => (-0.65, -0.10),
        "acoustic guitar" => (0.62, -0.15),
        "piano" | "keyboard" => (0.42, 0.18),
        "synthesizer" => (-0.42, 0.42),
        "strings" => (-0.60, 0.55),
        "brass" => (0.60, 0.50),
        "surround left" => (-0.82, 0.45),
        "surround right" => (0.82, 0.45),
        "ambience" | "floor noise" => (0.0, 0.65),
        _ => (0.0, 0.0),
    }
}

fn default_channel_elevation(name: &str) -> f32 {
    match name.to_ascii_lowercase().as_str() {
        "subwoofer" => -0.45,
        "kick" | "bass guitar" => -0.30,
        "drums" => -0.10,
        "vocal" | "lead vocal" | "dialogue" => 0.08,
        "backing vocal" => 0.15,
        "brass" => 0.18,
        "percussion" => 0.20,
        "surround left" | "surround right" => 0.25,
        "strings" => 0.30,
        "synthesizer" => 0.35,
        "hi-hat" => 0.40,
        "cymbals" => 0.50,
        "ambience" | "floor noise" => 0.60,
        _ => 0.0,
    }
}

#[derive(Default)]
pub(super) struct Stage {
    layout: Layout,
    selected: usize,
    playback: Option<Playback>,
    message: String,
    active_slot: usize,
    slots: [Option<Layout>; STAGE_SLOT_COUNT],
    active_channel: usize,
}

impl Stage {
    fn sync_channel_from_tracks(&mut self) {
        if !self.layout.enabled || (!self.layout.auto_mode && self.layout.tracks.is_empty()) {
            self.active_channel = 0;
            return;
        }
        if self.layout.auto_mode {
            self.active_channel = usize::MAX;
            return;
        }
        let target = self
            .layout
            .tracks
            .get(self.selected)
            .or_else(|| self.layout.tracks.first())
            .map(|t| t.name.as_str())
            .unwrap_or("Vocal");
        self.active_channel = STAGE_CHANNEL_PRESETS
            .iter()
            .position(|&preset| {
                preset.eq_ignore_ascii_case(target)
                    || (preset == "Vocal"
                        && (target.eq_ignore_ascii_case("Lead Vocal")
                            || target.eq_ignore_ascii_case("Backing Vocal")))
            })
            .map_or(1, |idx| idx + 1);
    }

    pub fn load() -> Self {
        let mut stage = Self::default();
        #[cfg(windows)]
        {
            let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            if let Ok((key, _)) = user.create_subkey(r"Software\Volume Tools") {
                if key.get_value::<u32, _>("StageSlotsResetV1").unwrap_or(0) == 0 {
                    for i in 0..STAGE_SLOT_COUNT {
                        let _ = key.delete_value(format!("StageSlot{}", i + 1));
                    }
                    let _ = key.delete_value("InstrumentStage");
                    let _ = key.set_value("ActiveStageSlot", &0u32);
                    let _ = key.set_value("StageSlotsResetV1", &1u32);
                }
                if let Ok(active) = key.get_value::<u32, _>("ActiveStageSlot") {
                    stage.active_slot = (active as usize).min(STAGE_SLOT_COUNT - 1);
                }
                for i in 0..STAGE_SLOT_COUNT {
                    let name = format!("StageSlot{}", i + 1);
                    if let Ok(raw) = key.get_value::<String, _>(&name)
                        && let Ok(mut layout) = serde_json::from_str::<Layout>(&raw)
                    {
                        layout.tracks.truncate(LIMIT);
                        for track in &mut layout.tracks {
                            if track.name.eq_ignore_ascii_case("Lead Vocal")
                                || track.name.eq_ignore_ascii_case("Backing Vocal")
                            {
                                track.name = "Vocal".to_string();
                            }
                            track.enabled = true;
                            track.solo = false;
                        }
                        stage.slots[i] = Some(layout);
                    }
                }
                if stage.slots[0].is_none()
                    && let Ok(raw) = key.get_value::<String, _>("InstrumentStage")
                    && let Ok(mut layout) = serde_json::from_str::<Layout>(&raw)
                {
                    layout.tracks.truncate(LIMIT);
                    for track in &mut layout.tracks {
                        if track.name.eq_ignore_ascii_case("Lead Vocal")
                            || track.name.eq_ignore_ascii_case("Backing Vocal")
                        {
                            track.name = "Vocal".to_string();
                        }
                        track.enabled = true;
                        track.solo = false;
                    }
                    stage.slots[0] = Some(layout);
                }
            }
            if let Some(active_layout) = &stage.slots[stage.active_slot] {
                stage.layout = active_layout.clone();
            } else if let Some(first) = &stage.slots[0] {
                stage.layout = first.clone();
            }
            stage.sync_channel_from_tracks();
        }
        stage
    }

    fn save(&mut self) {
        self.slots[self.active_slot] = Some(self.layout.clone());
        #[cfg(windows)]
        if let Err(e) = (|| -> std::io::Result<()> {
            let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            let (key, _) = user.create_subkey(r"Software\Volume Tools")?;
            key.set_value("ActiveStageSlot", &(self.active_slot as u32))?;
            let raw = serde_json::to_string(&self.layout)?;
            key.set_value(format!("StageSlot{}", self.active_slot + 1), &raw)?;
            key.set_value("InstrumentStage", &raw)?;
            Ok(())
        })() {
            self.message = e.to_string();
        }
    }

    fn switch_slot(&mut self, new_slot: usize, master: bool) {
        if new_slot == self.active_slot || new_slot >= STAGE_SLOT_COUNT {
            return;
        }
        self.save();
        self.active_slot = new_slot;
        if let Some(saved) = &self.slots[new_slot] {
            self.layout = saved.clone();
        } else {
            self.layout = Layout {
                enabled: false,
                auto_mode: false,
                tracks: Vec::new(),
            };
            self.slots[new_slot] = Some(self.layout.clone());
        }
        self.selected = 0;
        self.sync_channel_from_tracks();
        self.playback = None;
        self.save();
        if self.layout.enabled
            && master
            && self
                .layout
                .tracks
                .iter()
                .any(|t| !t.path.as_os_str().is_empty())
        {
            self.message = self.play().err().unwrap_or_default();
        }
    }

    pub fn playing(&self) -> bool {
        self.playback.is_some()
    }

    pub fn suspend_auto_profile(&mut self) {
        if self.layout.auto_mode {
            self.layout.enabled = false;
            self.layout.auto_mode = false;
            self.active_channel = 0;
            self.playback = None;
        }
    }

    pub fn is_active(&self) -> bool {
        self.layout.enabled && (self.layout.auto_mode || self.layout.tracks.iter().any(|t| t.enabled))
    }

    pub fn packed_stage_params(&self, master_3d: bool) -> u32 {
        if !master_3d || !self.layout.enabled {
            return 0;
        }
        if self.layout.auto_mode {
            return volume_boss_dsp::pack_stage_3d_params_ex(true, true, 0.0, 0.0, 1.0, 1.0, 1.0);
        }
        let solo_active = self.layout.tracks.iter().any(|t| t.enabled && t.solo);
        let active_tracks: Vec<&Track> = self
            .layout
            .tracks
            .iter()
            .filter(|t| t.enabled && (!solo_active || t.solo))
            .collect();
        if active_tracks.is_empty() {
            return 0;
        }

        let mut pan_sum = 0.0_f32;
        let mut depth_sum = 0.0_f32;
        let mut min_x = 1.0_f32;
        let mut max_x = -1.0_f32;
        let mut bass_weight = 0.0_f32;
        let mut vocal_weight = 0.0_f32;
        let mut bass_count = 0.0_f32;
        let mut vocal_count = 0.0_f32;
        let mut total_w = 0.0_f32;

        for t in &active_tracks {
            let lower = t.name.to_ascii_lowercase();
            let frontness = (1.0 - t.y) * 0.5;
            let role_weight = match lower.as_str() {
                "vocal" | "lead vocal" | "dialogue" | "drums" | "kick" | "bass guitar"
                | "subwoofer" => 1.35,
                _ => 1.0,
            };
            pan_sum += t.x * role_weight;
            depth_sum += t.y * role_weight;
            min_x = min_x.min(t.x);
            max_x = max_x.max(t.x);
            total_w += role_weight;

            if matches!(
                lower.as_str(),
                "drums" | "kick" | "bass guitar" | "subwoofer"
            ) {
                bass_weight += 0.90 + 0.55 * frontness;
                bass_count += 1.0;
            }
            if matches!(
                lower.as_str(),
                "vocal" | "lead vocal" | "backing vocal" | "dialogue" | "piano" | "acoustic guitar"
            ) {
                vocal_weight += 0.90 + 0.45 * frontness - 0.15 * t.x.abs();
                vocal_count += 1.0;
            }
        }

        let n = active_tracks.len() as f32;
        let pan_x = (pan_sum / total_w.max(1.0)).clamp(-1.0, 1.0);
        let depth_y = (depth_sum / total_w.max(1.0)).clamp(-1.0, 1.0);
        let width = if n > 1.0 {
            let normalized_span = ((max_x - min_x) * 0.5).clamp(0.0, 1.0);
            (0.85 + normalized_span * 2.35).clamp(0.4, 3.2)
        } else {
            (0.90 + active_tracks[0].x.abs() * 1.60).clamp(0.65, 2.5)
        };
        let bass_boost = if bass_count > 0.0 {
            (bass_weight / bass_count).clamp(0.6, 1.6)
        } else {
            (1.08 - 0.25 * ((depth_y + 1.0) * 0.5)).clamp(0.75, 1.35)
        };
        let vocal_focus = if vocal_count > 0.0 {
            (vocal_weight / vocal_count).clamp(0.6, 1.6)
        } else {
            (1.0 + 0.15 * (-depth_y).max(0.0)).clamp(0.8, 1.35)
        };

        volume_boss_dsp::pack_stage_3d_params(true, pan_x, depth_y, width, bass_boost, vocal_focus)
    }

    pub fn packed_stage_bands(&self, master_3d: bool) -> u32 {
        if !master_3d || !self.layout.enabled || self.layout.auto_mode {
            return 0;
        }
        let solo_active = self.layout.tracks.iter().any(|t| t.enabled && t.solo);
        let active_tracks: Vec<&Track> = self
            .layout
            .tracks
            .iter()
            .filter(|t| t.enabled && (!solo_active || t.solo))
            .collect();
        if active_tracks.is_empty() {
            return 0;
        }

        let mut sums = [(0.0_f32, 0.0_f32, 0.0_f32); 4];
        let mut add_band = |idx: usize, x: f32, y: f32| {
            sums[idx].0 += x;
            sums[idx].1 += y;
            sums[idx].2 += 1.0;
        };
        for t in &active_tracks {
            let lower = t.name.to_ascii_lowercase();
            match lower.as_str() {
                // Full drum kit spans Bass (kick/low tom) and Air (hi-hat/cymbals), leaving Vocal & Piano untouched.
                "drums" => {
                    add_band(0, t.x, t.y);
                    add_band(3, t.x, t.y);
                }
                "kick" | "bass guitar" | "subwoofer" => add_band(0, t.x, t.y),
                "vocal" | "lead vocal" | "backing vocal" | "dialogue" => add_band(1, t.x, t.y),
                "snare" => {
                    add_band(1, t.x, t.y);
                    add_band(3, t.x, t.y);
                }
                "acoustic guitar" => {
                    add_band(2, t.x, t.y);
                }
                "hi-hat" | "cymbals" | "floor noise" => add_band(3, t.x, t.y),
                "percussion" | "ambience" | "surround left" | "surround right" => {
                    add_band(2, t.x, t.y);
                    add_band(3, t.x, t.y);
                }
                _ => add_band(2, t.x, t.y),
            }
        }

        let avg = |idx: usize| -> Option<(f32, f32)> {
            let (sx, sy, c) = sums[idx];
            (c > 0.0).then(|| ((sx / c).clamp(-1.0, 1.0), (sy / c).clamp(-1.0, 1.0)))
        };

        volume_boss_dsp::pack_stage_3d_bands(volume_boss_dsp::StageBandCoords {
            bass: avg(0),
            vocal: avg(1),
            inst: avg(2),
            air: avg(3),
        })
    }

    pub fn packed_stage_band_elevs(&self, master_3d: bool) -> u32 {
        if !master_3d || !self.layout.enabled || self.layout.auto_mode {
            return 0;
        }
        let solo_active = self.layout.tracks.iter().any(|t| t.enabled && t.solo);
        let active_tracks: Vec<&Track> = self
            .layout
            .tracks
            .iter()
            .filter(|t| t.enabled && (!solo_active || t.solo))
            .collect();
        if active_tracks.is_empty() {
            return 0;
        }

        let mut sums = [(0.0_f32, 0.0_f32); 4];
        let mut g_sum = 0.0_f32;
        let mut g_cnt = 0.0_f32;
        let mut add = |idx: usize, z: f32| {
            sums[idx].0 += z;
            sums[idx].1 += 1.0;
        };
        for t in &active_tracks {
            let z = t.z.clamp(-1.0, 1.0);
            g_sum += z;
            g_cnt += 1.0;
            match t.name.to_ascii_lowercase().as_str() {
                "drums" => {
                    add(0, z);
                    add(3, z);
                }
                "kick" | "bass guitar" | "subwoofer" => add(0, z),
                "vocal" | "lead vocal" | "backing vocal" | "dialogue" => add(1, z),
                "snare" => {
                    add(1, z);
                    add(3, z);
                }
                "acoustic guitar" => add(2, z),
                "hi-hat" | "cymbals" | "floor noise" => add(3, z),
                "percussion" | "ambience" | "surround left" | "surround right" => {
                    add(2, z);
                    add(3, z);
                }
                _ => add(2, z),
            }
        }
        let avg = |idx: usize| -> Option<f32> {
            let (s, c) = sums[idx];
            (c > 0.0).then(|| (s / c).clamp(-1.0, 1.0))
        };
        let global = (g_cnt > 0.0).then(|| (g_sum / g_cnt).clamp(-1.0, 1.0));
        volume_boss_dsp::pack_stage_3d_band_elevs(volume_boss_dsp::StageBandElevs {
            bass: avg(0),
            vocal: avg(1),
            inst: avg(2),
            air: avg(3),
            global,
        })
    }

    pub fn update(&mut self, master: bool) {
        if !master || !self.layout.enabled || self.playback.as_ref().is_some_and(|p| p.finished())
        {
            self.playback = None;
        }
    }

    fn play(&mut self) -> Result<(), String> {
        let mut voices = Vec::new();
        let mut controls = Vec::new();
        for (track, bits) in self.layout.tracks.iter().zip(self.layout.parameters()) {
            let control = Arc::new(AtomicU32::new(bits));
            controls.push(control.clone());
            if track.path.as_os_str().is_empty() {
                continue;
            }
            let fail = |e: String| format!("{} — {e}", track.path.display());
            let file = File::open(&track.path).map_err(|e| fail(e.to_string()))?;
            let source = Decoder::new(BufReader::new(file)).map_err(|e| fail(e.to_string()))?;
            let stereo = UniformSourceIterator::<_, f32>::new(source, 2, RATE);
            voices.push(Voice::new(Box::new(stereo), control));
        }
        // Process-excluded loopback cannot hear our own virtual endpoint.
        // The stage mixer already positions tracks, so send it to the physical device.
        #[cfg(windows)]
        {
            let stop=Arc::new(std::sync::atomic::AtomicBool::new(false));
            let done=stop.clone();
            let (tx,rx)=std::sync::mpsc::sync_channel(4);
            let mut mixer=Mixer{ voices, right:None, limiter:1. };
            std::thread::Builder::new().name("stage mixer".into()).spawn(move || {
                loop {
                    let block:Vec<_>=mixer.by_ref().take(BLOCK).collect();
                    if block.is_empty() || tx.send(block).is_err(){break;}
                }
            }).map_err(|e|e.to_string())?;
            let worker=std::thread::Builder::new().name("stage output".into())
                .spawn(move ||volume_tools_router::play_scene(rx,&done)).map_err(|e|e.to_string())?;
            self.playback=Some(Playback{stop,worker,controls});
        }
        #[cfg(not(windows))]
        {
        let (stream, handle) = OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = Sink::try_new(&handle).map_err(|e| e.to_string())?;
        sink.append(Output::start(Mixer {
            voices,
            right: None,
            limiter: 1.,
        })?);
        self.playback = Some(Playback {
            sink,
            _stream: stream,
            controls,
        });
        }
        Ok(())
    }

    #[allow(dead_code)]
    fn add_point(&mut self) {
        let preset_idx = self.active_channel.saturating_sub(1);
        let preset_name = STAGE_CHANNEL_PRESETS
            .get(preset_idx)
            .copied()
            .unwrap_or("Vocal");
        if self.active_channel == 0 {
            self.active_channel = 1;
        }
        self.add_point_named(preset_name);
    }

    fn add_point_named(&mut self, name: &str) {
        if self.layout.tracks.len() >= LIMIT {
            return;
        }
        let (dx, dy) = default_channel_position(name);
        let occupied = |x: f32, y: f32| {
            self.layout
                .tracks
                .iter()
                .any(|t| ((x - t.x) * 2.8).hypot(y - t.y) < 0.25)
        };
        let (x, y) = if !occupied(dx, dy) {
            (dx, dy)
        } else {
            // Pick the least crowded cell, including after points have been dragged.
            let cells =
                (0..LIMIT).map(|i| (-0.84 + 0.42 * (i % 5) as f32, -0.84 + 0.56 * (i / 5) as f32));
            let clearance = |x: f32, y: f32| {
                self.layout
                    .tracks
                    .iter()
                    .map(|t| ((x - t.x) * 2.8).hypot(y - t.y))
                    .fold((x * 2.8).hypot(y), f32::min)
            };
            cells
                .max_by(|&(x, y), &(u, v)| clearance(x, y).total_cmp(&clearance(u, v)))
                .unwrap()
        };
        self.selected = self.layout.tracks.len();
        self.layout.tracks.push(Track {
            path: PathBuf::new(),
            name: name.to_string(),
            x,
            y,
            z: default_channel_elevation(name),
            enabled: true,
            solo: false,
        });
        if let Some(p) = &mut self.playback {
            p.controls.push(Arc::new(AtomicU32::new(0)));
        }
    }

    pub fn add_point_at(&mut self, name: &str, x: f32, y: f32) {
        if self.layout.tracks.len() >= LIMIT {
            return;
        }
        self.selected = self.layout.tracks.len();
        self.layout.tracks.push(Track {
            path: PathBuf::new(),
            name: name.to_string(),
            x: x.clamp(-1.0, 1.0),
            y: y.clamp(-1.0, 1.0),
            z: default_channel_elevation(name),
            enabled: true,
            solo: false,
        });
        if let Some(p) = &mut self.playback {
            p.controls.push(Arc::new(AtomicU32::new(0)));
        }
    }

    #[allow(dead_code)]
    fn remove_point(&mut self) {
        if self.layout.tracks.is_empty() {
            return;
        }
        if let Some(p) = &mut self.playback {
            p.controls.remove(self.selected).store(0, Ordering::Relaxed);
        }
        self.layout.tracks.remove(self.selected);
        self.selected = self
            .selected
            .min(self.layout.tracks.len().saturating_sub(1));
    }

    pub fn remove_point_at(&mut self, index: usize) {
        if index >= self.layout.tracks.len() {
            return;
        }
        if let Some(p) = &mut self.playback {
            p.controls.remove(index).store(0, Ordering::Relaxed);
        }
        self.layout.tracks.remove(index);
        self.selected = self
            .selected
            .min(self.layout.tracks.len().saturating_sub(1));
        if self.layout.tracks.is_empty() {
            self.layout.enabled = false;
            self.active_channel = 0;
        }
    }

    fn map(&mut self, ui: &mut egui::Ui, master: bool) -> bool {
        let size = ui.available_size();
        if size.x <= 12.0 || size.y <= 12.0 {
            return false;
        }
        let is_interactive = master && ui.is_enabled();
        let (rect, bg_resp) = ui.allocate_exact_size(
            size,
            if is_interactive {
                egui::Sense::click_and_drag()
            } else {
                egui::Sense::hover()
            },
        );
        let p = ui.painter_at(rect);
        let center = rect.center();
        let scale = rect.shrink(6.).size() * 0.5;
        let stage_live = is_interactive
            && self.layout.enabled
            && (self.layout.auto_mode || !self.layout.tracks.is_empty());
        p.text(
            center,
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::monospace(16.0),
            if is_interactive {
                Color32::WHITE
            } else {
                Color32::from_rgb(100, 105, 115)
            },
        );
        let hint_color = Color32::from_rgba_unmultiplied(170, 178, 192, 110);
        p.text(
            egui::pos2(rect.left() + 5.0, center.y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            "L",
            egui::FontId::proportional(8.0),
            hint_color,
        );
        p.text(
            egui::pos2(rect.right() - 5.0, center.y - 2.0),
            egui::Align2::RIGHT_BOTTOM,
            "R",
            egui::FontId::proportional(8.0),
            hint_color,
        );
        let mut changed = false;
        let mut to_remove = None;
        let mut point_interacted = false;
        let shift_held = ui.input(|i| i.modifiers.shift);
        let wheel_y = if is_interactive {
            ui.input(|i| i.raw_scroll_delta.y)
        } else {
            0.0
        };

        for (i, t) in self.layout.tracks.iter_mut().enumerate() {
            let mut point = center + Vec2::new(t.x * scale.x, t.y * scale.y);
            let r = ui.interact(
                egui::Rect::from_center_size(point, Vec2::splat(15.)),
                ui.id().with(("stage-point", i)),
                if is_interactive {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::hover()
                },
            );
            if is_interactive {
                if r.secondary_clicked() {
                    to_remove = Some(i);
                    point_interacted = true;
                } else if r.clicked() || r.dragged() {
                    self.selected = i;
                    point_interacted = true;
                }
                if r.hovered() && wheel_y.abs() > 0.1 {
                    let step = if wheel_y > 0.0 { 0.10 } else { -0.10 };
                    let next_z = (t.z + step).clamp(-1.0, 1.0);
                    if (next_z - t.z).abs() > 0.001 {
                        t.z = next_z;
                        self.selected = i;
                        changed = true;
                    }
                }
                if r.dragged()
                    && let Some(pos) = r.interact_pointer_pos()
                {
                    if shift_held {
                        let dy = r.drag_delta().y;
                        if dy.abs() > 0.01 {
                            t.z = (t.z - dy / (scale.y.max(12.0) * 1.4)).clamp(-1.0, 1.0);
                        }
                    } else {
                        t.x = ((pos.x - center.x) / scale.x).clamp(-1., 1.);
                        t.y = ((pos.y - center.y) / scale.y).clamp(-1., 1.);
                        point = center + Vec2::new(t.x * scale.x, t.y * scale.y);
                    }
                }
                changed |= r.drag_stopped();
            }
            let z = t.z.clamp(-1.0, 1.0);
            let color = if !is_interactive {
                Color32::from_rgb(100, 105, 115)
            } else if t.enabled && self.layout.enabled {
                GOLD
            } else {
                Color32::GRAY
            };
            // Visual Z elevation cues: overhead cyan-gold floating halo + anchor, floor purple ring
            let visual_pt = point + Vec2::new(0.0, -z * 3.5);
            if is_interactive && z.abs() > 0.05 {
                let z_color = if z > 0.0 {
                    Color32::from_rgba_unmultiplied(110, 225, 255, 150)
                } else {
                    Color32::from_rgba_unmultiplied(185, 130, 245, 145)
                };
                p.line_segment([point, visual_pt], Stroke::new(1.0_f32, z_color));
                if z > 0.0 {
                    p.circle_stroke(visual_pt, 5.4 + z * 1.6, Stroke::new(1.0_f32, z_color));
                } else {
                    p.circle_stroke(point, 5.0 + (-z) * 1.2, Stroke::new(1.0_f32, z_color));
                }
            }
            if stage_live && t.enabled {
                p.circle_filled(
                    visual_pt,
                    7.5,
                    Color32::from_rgba_unmultiplied(249, 206, 53, 35),
                );
            }
            p.circle_filled(visual_pt, 3.7, color);
            if self.selected == i && is_interactive {
                p.circle_stroke(visual_pt, 5.8, Stroke::new(1.0_f32, color));
            }
            let (channel_name, desc) = channel_info(&t.name);
            let side = if t.x < -0.2 {
                "left"
            } else if t.x > 0.2 {
                "right"
            } else {
                "center"
            };
            let depth = if t.y < -0.2 {
                "front"
            } else if t.y > 0.2 {
                "back"
            } else {
                "middle"
            };
            let z_pct = (z * 100.0).round() as i32;
            let elev_lbl = if z > 0.05 {
                format!("↑+{z_pct}%")
            } else if z < -0.05 {
                format!("↓{z_pct}%")
            } else {
                "0%".to_string()
            };
            if is_interactive {
                r.on_hover_cursor(if shift_held {
                    egui::CursorIcon::ResizeVertical
                } else {
                    egui::CursorIcon::Grab
                })
                .on_hover_text(format!(
                    "● {channel_name} · [{side}, {depth}, Z:{elev_lbl}]\n{desc}\n\n• Drag to move the sound.\n• Scroll or hold Shift and drag to adjust height.\n• Right-click to remove the point."
                ));
            }
        }

        if is_interactive && self.layout.enabled && self.layout.auto_mode {
            crate::request_repaint_after_if_visible(ui.ctx(), Duration::from_millis(33));
            let live = volume_boss_dsp::live_stage_auto_bands();
            let live_z = volume_boss_dsp::live_stage_auto_elevs();
            let auto_bands = [
                (
                    "Bass",
                    live.bass,
                    live_z.bass,
                    Color32::from_rgb(255, 165, 65),
                ),
                (
                    "Vocal",
                    live.vocal,
                    live_z.vocal,
                    Color32::from_rgb(249, 206, 53),
                ),
                (
                    "Inst",
                    live.inst,
                    live_z.inst,
                    Color32::from_rgb(100, 210, 255),
                ),
                (
                    "Air",
                    live.air,
                    live_z.air,
                    Color32::from_rgb(185, 145, 255),
                ),
            ];
            let active_dots: Vec<_> = auto_bands
                .into_iter()
                .filter_map(|(label, coord, ez, color)| {
                    coord.map(|(ax, ay)| {
                        let az = ez.unwrap_or(0.0);
                        (
                            label,
                            center + Vec2::new(ax * scale.x, ay * scale.y - az * 3.0),
                            az,
                            color,
                        )
                    })
                })
                .collect();
            let mut occupied: Vec<egui::Rect> = active_dots
                .iter()
                .map(|(_, pt, _, _)| egui::Rect::from_center_size(*pt, Vec2::splat(10.0)))
                .collect();
            let label_font = egui::FontId::proportional(7.5);
            let bounds = rect.shrink(3.0);
            let offsets = [
                (Vec2::new(0.0, -7.0), egui::Align2::CENTER_BOTTOM),
                (Vec2::new(0.0, 8.0), egui::Align2::CENTER_TOP),
                (Vec2::new(8.0, 0.0), egui::Align2::LEFT_CENTER),
                (Vec2::new(-8.0, 0.0), egui::Align2::RIGHT_CENTER),
                (Vec2::new(7.0, -7.0), egui::Align2::LEFT_BOTTOM),
                (Vec2::new(-7.0, -7.0), egui::Align2::RIGHT_BOTTOM),
                (Vec2::new(7.0, 7.0), egui::Align2::LEFT_TOP),
                (Vec2::new(-7.0, 7.0), egui::Align2::RIGHT_TOP),
                (Vec2::new(0.0, -17.0), egui::Align2::CENTER_BOTTOM),
                (Vec2::new(0.0, 18.0), egui::Align2::CENTER_TOP),
            ];
            for &(label, pt, az, dot_color) in &active_dots {
                p.circle_filled(pt, 8.0, dot_color.gamma_multiply(0.24));
                if az.abs() > 0.08 {
                    p.circle_stroke(
                        pt,
                        5.2 + az.abs() * 1.4,
                        Stroke::new(0.8_f32, dot_color.gamma_multiply(0.65)),
                    );
                }
                p.circle_filled(pt, 3.6, dot_color);
                let label_size = Vec2::new(label.len() as f32 * 4.5 + 3.0, 10.0);
                let mut chosen = (pt + offsets[0].0, offsets[0].1);
                for &(delta, align) in &offsets {
                    let anchor = pt + delta;
                    let candidate = align.anchor_size(anchor, label_size);
                    if bounds.contains_rect(candidate)
                        && !occupied.iter().any(|r| r.intersects(candidate))
                    {
                        chosen = (anchor, align);
                        occupied.push(candidate);
                        break;
                    }
                }
                p.text(
                    chosen.0,
                    chosen.1,
                    label,
                    label_font.clone(),
                    dot_color.gamma_multiply(0.92),
                );
            }
        }

        if let Some(idx) = to_remove {
            self.remove_point_at(idx);
            changed = true;
        } else if is_interactive && !point_interacted && bg_resp.clicked() {
            if let Some(pos) = bg_resp.interact_pointer_pos() {
                let norm_x = ((pos.x - center.x) / scale.x).clamp(-1., 1.);
                let norm_y = ((pos.y - center.y) / scale.y).clamp(-1., 1.);
                self.layout.auto_mode = false;
                let preset_idx = if self.active_channel == usize::MAX {
                    0
                } else {
                    self.active_channel.saturating_sub(1)
                };
                let preset_name = STAGE_CHANNEL_PRESETS
                    .get(preset_idx)
                    .copied()
                    .unwrap_or("Vocal");
                if self.active_channel == 0 || self.active_channel == usize::MAX {
                    self.active_channel = 1;
                }
                self.add_point_at(preset_name, norm_x, norm_y);
                self.layout.enabled = true;
                changed = true;
            }
        } else if is_interactive && !point_interacted {
            let hover_msg = if self.layout.enabled && self.layout.auto_mode {
                "3D Sound Stage (8-channel spatial audio)\nPosition sound in real time for games, music and movies.\nClick to add a point and switch to manual control."
            } else {
                "3D Sound Stage (Live Audio)\nClick to add and activate a point.\nDrag to move it left, right, forward or back.\nRight-click to remove it."
            };
            bg_resp
                .on_hover_cursor(egui::CursorIcon::Crosshair)
                .on_hover_text(hover_msg);
        }

        changed
    }

    /// Renders the interactive 3D Stage Black Box (slot selector, Z elevation, and 2D spatial map).
    pub fn editor(&mut self, ui: &mut egui::Ui, master: bool) {
        if !master {
            ui.disable();
        }
        if self.controls(ui, master) {
            self.save();
        }
    }

    /// Renders the unified Off / 3D Profile (HRTF) / Channels selector dropdown
    /// using the caller's compact dropdown styling.
    /// Returns `true` when `hrtf_profile` changed.
    pub fn profile_channel_selector(
        &mut self,
        ui: &mut egui::Ui,
        master: bool,
        width: f32,
        hrtf_profile: &mut usize,
    ) -> bool {
        let mut dirty = false;
        let mut hrtf_changed = false;
        let prof = volume_boss_dsp::HrtfProfile::from_u8(*hrtf_profile as u8);
        let channel_label = if *hrtf_profile == super::BASE_3D_PROFILE {
            "Off"
        } else {
            prof.name()
        };
        let stage_active = *hrtf_profile != super::BASE_3D_PROFILE;
        let label_color = if !master {
            MUTED
        } else if stage_active {
            GOLD_BRIGHT
        } else {
            Color32::from_rgb(200, 205, 215)
        };

        egui::ComboBox::from_id_salt("stage_channel_selector")
            .selected_text(RichText::new(channel_label).size(9.5).color(label_color))
            .truncate()
            .width(width)
            .height(320.0)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(!stage_active, "Off")
                    .on_hover_text("Disable the headphone profile and keep manual positions")
                    .clicked()
                {
                    *hrtf_profile = super::BASE_3D_PROFILE;
                    hrtf_changed = true;
                    self.suspend_auto_profile();
                    dirty = true;
                    ui.close();
                }
                ui.separator();
                ui.label(
                    RichText::new("3D Profile")
                        .size(8.5)
                        .color(Color32::from_rgb(155, 162, 175)),
                );
                for i in volume_boss_dsp::PROFILE_MENU {
                    let item_prof = volume_boss_dsp::HrtfProfile::from_u8(i as u8);
                    let selected = *hrtf_profile == i;
                    if ui
                        .selectable_label(selected, item_prof.name())
                        .on_hover_text(item_prof.description())
                        .clicked()
                    {
                        *hrtf_profile = i;
                        hrtf_changed = true;
                        // Changing the listening profile must preserve manual scene points.
                        if self.layout.tracks.is_empty() && !self.layout.enabled {
                            self.active_channel = usize::MAX;
                            self.layout.enabled = true;
                            self.layout.auto_mode = true;
                        }
                        dirty = true;
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(format!("3D Stage & Profile: {channel_label}"));

        if !self.layout.enabled {
            self.playback = None;
        }
        if dirty {
            self.save();
        }
        hrtf_changed
    }

    fn controls(&mut self, ui: &mut egui::Ui, master: bool) -> bool {
        let mut dirty = false;
        ui.spacing_mut().item_spacing = Vec2::new(3., 1.);
        ui.spacing_mut().button_padding = Vec2::new(3., 0.);
        ui.spacing_mut().interact_size.y = 16.;
        if !self.message.is_empty() {
            ui.horizontal(|ui| {
                ui.colored_label(GOLD, "!").on_hover_text(&self.message);
            });
        }
        dirty |= self.map(ui, master);
        if !self.layout.enabled {
            self.playback = None;
        }
        if let Some(p) = &self.playback {
            for (control, bits) in p.controls.iter().zip(self.layout.parameters()) {
                control.store(bits, Ordering::Relaxed);
            }
        }
        dirty
    }
}

// Stereo only carries reliable left/right balance. Reserve front/back cues
// for real surround channels or a trajectory reported by the renderer.
#[cfg(windows)]
fn direction_points(m: volume_tools_router::MeterReading, mode: usize) -> [(f32,f32,f32);7] {
    let mut points = [(0.,0.,0.);7];
    let [l,r,c,_,bl,br,sl,sr] = m.source_energy.map(|e|e.sqrt() as f32);
    let strongest = l.max(r).max(c).max(bl).max(br).max(sl).max(sr);
    let level = m.stereo_peaks.into_iter().fold(m.output,f32::max);
    let strength = ((level.max(1e-6).log10()+3.5)/3.5).clamp(0.,1.);
    if strongest<1e-7 || strength==0. {return points;}
    if let Some((id,[pan,depth,height])) = m.motion && id as usize == mode && mode!=0 {
        points[0]=(pan*1.12,depth*1.12,strength*(1.+height*0.18));
    } else if c.max(bl).max(br).max(sl).max(sr)<strongest*0.015 {
        points[0]=((r-l)/(r+l),0.,strength);
    } else {
        for (dst,(x,y,s)) in points.iter_mut().zip([
            (-0.72,-0.76,l),(0.72,-0.76,r),(0.,-0.94,c),(-0.72,0.76,bl),
            (0.72,0.76,br),(-1.,0.,sl),(1.,0.,sr)
        ]) {
            *dst=(x,y,strength*s/strongest);
        }
    }
    points
}

#[cfg(windows)]
pub(super) fn draw_direction(ui:&egui::Ui,rect:egui::Rect,meter:Option<volume_tools_router::MeterReading>,mode:usize) {
    let points=direction_points(meter.unwrap_or_default(),mode);
    let center=rect.center();
    let radius=(rect.height()*0.42).min(rect.width()*0.25);
    let grid=ui.painter_at(rect);
    for scale in [0.52,1.] {
        grid.circle_stroke(center,radius*scale,Stroke::new(1_f32,Color32::from_white_alpha(25)));
    }
    grid.line_segment([center-egui::vec2(radius,0.),center+egui::vec2(radius,0.)],Stroke::new(1_f32,Color32::from_white_alpha(19)));
    let painter=ui.painter_at(rect);
    let now=ui.input(|i|i.time as f32);
    let id=ui.id().with("source-waves");
    let mut history=ui.data_mut(|d|d.get_temp::<[(f32,f32,f32);7]>(id)).unwrap_or_default();
    let dt=ui.input(|i|i.stable_dt).clamp(0.001,0.1);
    for (index,((x,y,a),(to_x,to_y,target))) in history.iter_mut().zip(points).enumerate() {
        let follow=if *a<0.025 {1.} else {1.-(-dt*26.).exp()};
        if target>0. {
            *x+=(to_x-*x)*follow;
            *y+=(to_y-*y)*follow;
        }
        *a += (target-*a)*(1.-(-dt*if target>*a {32.} else {13.}).exp());
        if *a<0.025 {continue;}
        let pos=rect.center()+egui::vec2(*x,*y)*(rect.size()*0.5-egui::vec2(17.,12.));
        let tint=if *y>0.15 {Color32::from_rgb(98,196,251)} else {GOLD};
        for i in 0..3 {
            let t=(now*1.7+i as f32/3.+index as f32*0.13).fract();
            let radius=3.+t*(7.+*a*16.);
            painter.circle_stroke(pos,radius,Stroke::new(1.1_f32,tint.gamma_multiply((*a*(1.-t)).clamp(0.,1.))));
        }
        painter.circle_filled(pos,5.+*a*3.,tint.gamma_multiply(0.16 * *a));
        if pos.distance(rect.center())>6. {
            painter.circle_filled(pos,1.5+*a*1.8,tint.gamma_multiply((*a*1.4).min(1.)));
        }
    }
    ui.data_mut(|d|d.insert_temp(id,history));
}

#[cfg(all(test,windows))]
#[test]
fn direction_matches_channels_motion_and_silence() {
    let mut m=volume_tools_router::MeterReading::default();
    m.stereo_peaks=[0.25;2];
    assert!(direction_points(m,0).iter().all(|p|p.2==0.));
    m.source_energy[0]=1.;
    assert_eq!(direction_points(m,0)[0].0,-1.);
    m.source_energy[1]=1.;
    assert_eq!(direction_points(m,0)[0].0,0.);
    m.source_energy[0]=0.;
    assert_eq!(direction_points(m,0)[0].0,1.);
    m.source_energy[5]=1.;
    assert!(direction_points(m,0)[4].1>0.);
    m.motion=Some((2,[-0.5,0.3,0.]));
    assert!(direction_points(m,2)[0].0<0.);
    m.stereo_peaks=[0.;2];
    assert_eq!(direction_points(m,2)[0].2,0.);
    m.output=0.25;
    assert!(direction_points(m,0)[4].2>0.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_off_presets_preserves_manual_stage() {
        let mut stage=Stage::default();
        stage.layout.enabled=true;
        stage.layout.auto_mode=true;
        stage.suspend_auto_profile();
        assert_eq!(stage.packed_stage_params(true),0);
        stage.add_point();
        stage.layout.enabled=true;
        let saved=stage.packed_stage_params(true);
        stage.suspend_auto_profile();
        assert_ne!(saved,0);
        assert_eq!(stage.packed_stage_params(true),saved);
        assert_eq!(stage.layout.tracks.len(),1);
    }

    #[test]
    fn empty_points_can_be_added_up_to_twenty_and_removed_to_zero() {
        let mut stage = Stage::default();
        for count in 1..=LIMIT {
            stage.add_point();
            assert_eq!(stage.selected, count - 1);
            assert_eq!(stage.layout.tracks.len(), count);
            let t = &stage.layout.tracks[count - 1];
            assert!(t.path.as_os_str().is_empty());
            assert!(
                stage.layout.tracks[..count - 1]
                    .iter()
                    .all(|other| (other.x, other.y) != (t.x, t.y))
            );
        }
        stage.add_point();
        assert_eq!(stage.layout.tracks.len(), LIMIT);
        stage.selected = 4;
        for count in (0..LIMIT).rev() {
            stage.remove_point();
            assert_eq!(stage.layout.tracks.len(), count);
        }
        stage.remove_point();
        assert_eq!(stage.selected, 0);
    }

    #[test]
    fn background_does_not_paint_perspective_grid_lines() {
        let ctx = egui::Context::default();
        let mut stage = Stage::default();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(128.0);
                ui.set_height(72.0);
                stage.controls(ui, true);
            });
        });

        let idle_grid = Color32::from_rgba_unmultiplied(120, 130, 145, 36);
        let live_grid = Color32::from_rgba_unmultiplied(249, 206, 53, 38);
        assert!(output.shapes.iter().all(|shape| {
            !matches!(
                &shape.shape,
                egui::Shape::LineSegment { stroke, .. }
                    if stroke.color == idle_grid || stroke.color == live_grid
            )
        }));
    }

    #[test]
    fn compact_panel_accepts_clicks_and_drags() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        let mut stage = Stage::default();
        let frame = |stage: &mut Stage, events: Vec<Event>| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(128.);
                        ui.set_height(72.);
                        stage.controls(ui, true);
                    });
                },
            )
        };
        let label_center = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap()
        };
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut output = frame(&mut stage, vec![]);
        let left = label_center(&output, "L");
        let right = label_center(&output, "R");
        let canvas_center = egui::pos2((left.x + right.x) * 0.5, (left.y + right.y) * 0.5);
        assert!(!stage.layout.enabled);
        frame(
            &mut stage,
            vec![
                Event::PointerMoved(canvas_center),
                press(canvas_center, true),
            ],
        );
        let _ = frame(&mut stage, vec![press(canvas_center, false)]);
        assert!(stage.layout.enabled);
        assert_eq!(stage.layout.tracks.len(), 1);
        for count in 2..=20 {
            stage.add_point_named("Vocal");
            assert_eq!(stage.layout.tracks.len(), count);
        }
        output = frame(&mut stage, vec![]);
        let dot = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Circle(c) if c.fill == GOLD => Some(c.center),
                _ => None,
            })
            .unwrap();
        let old = (stage.layout.tracks[0].x, stage.layout.tracks[0].y);
        let to = dot + Vec2::new(8., 5.);
        frame(&mut stage, vec![Event::PointerMoved(dot), press(dot, true)]);
        frame(&mut stage, vec![Event::PointerMoved(to)]);
        let _ = frame(&mut stage, vec![press(to, false)]);
        assert_ne!(old, (stage.layout.tracks[0].x, stage.layout.tracks[0].y));
        // Right click the moved dot to remove the track
        let right_press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            &mut stage,
            vec![Event::PointerMoved(to), right_press(to, true)],
        );
        frame(&mut stage, vec![right_press(to, false)]);
        assert_eq!(stage.layout.tracks.len(), 19);
    }

    fn control(x: f32, y: f32) -> Arc<AtomicU32> {
        control_xyz(x, y, 0.0)
    }

    fn control_xyz(x: f32, y: f32, z: f32) -> Arc<AtomicU32> {
        let layout = Layout {
            enabled: true,
            auto_mode: false,
            tracks: vec![Track {
                path: "test.wav".into(),
                name: "Test".into(),
                x,
                y,
                z,
                enabled: true,
                solo: false,
            }],
        };
        Arc::new(AtomicU32::new(layout.parameters()[0]))
    }

    #[test]
    fn dragging_crosses_the_listener_without_restarting_audio() {
        let pos = control(-1., 0.);
        let mut voice = Voice::new(Box::new(std::iter::repeat(1.)), pos.clone());
        let left = (0..1500).map(|_| voice.frame().unwrap()).last().unwrap();
        pos.store(control(1., 0.).load(Ordering::Relaxed), Ordering::Relaxed);
        let right = (0..1500).map(|_| voice.frame().unwrap()).last().unwrap();
        assert!(left[0] > left[1] * 5. && right[1] > right[0] * 5.);
        pos.store(0, Ordering::Relaxed);
        for _ in 0..1600 {
            voice.frame();
        }
        assert!(voice.frame().unwrap().iter().all(|v| v.abs() < 0.00001));
    }

    #[test]
    fn twenty_synchronized_voices_preserve_length_and_headroom() {
        let voices = (0..LIMIT)
            .map(|i| {
                Voice::new(
                    Box::new(std::iter::repeat_n(1., (100 + i) * 2)),
                    control(0., 0.),
                )
            })
            .collect();
        let samples: Vec<_> = Mixer {
            voices,
            right: None,
            limiter: 1.,
        }
        .collect();
        assert_eq!(samples.len(), (100 + LIMIT - 1) * 2);
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() < 0.981));
        assert!(
            samples
                .as_chunks::<2>()
                .0
                .iter()
                .all(|s| (s[0] - s[1]).abs() < 0.00001)
        );
    }

    #[test]
    fn edge_to_edge_layout_uses_the_expanded_stage_width() {
        let mut stage = Stage::default();
        stage.layout.enabled = true;
        stage.layout.tracks = vec![
            Track {
                path: PathBuf::new(),
                name: "Vocal".into(),
                x: -1.0,
                y: 0.0,
                z: 0.0,
                enabled: true,
                solo: false,
            },
            Track {
                path: PathBuf::new(),
                name: "Piano".into(),
                x: 1.0,
                y: 0.0,
                z: 0.0,
                enabled: true,
                solo: false,
            },
        ];

        let (_, _, _, width, _, _) =
            volume_boss_dsp::unpack_stage_3d_params(stage.packed_stage_params(true));
        assert!(width > 3.1, "expanded stage width={width}");
    }

    #[test]
    fn solo_and_mute_preserve_other_track_settings() {
        let track = Track {
            path: "a.wav".into(),
            name: "a".into(),
            x: 0.,
            y: 0.,
            z: 0.,
            enabled: true,
            solo: false,
        };
        let mut layout = Layout {
            enabled: true,
            auto_mode: false,
            tracks: vec![track.clone(), track],
        };
        layout.tracks[1].solo = true;
        assert_eq!(
            layout
                .parameters()
                .iter()
                .map(|v| v >> 22)
                .collect::<Vec<_>>(),
            [0, 1]
        );
        layout.tracks[1].enabled = false;
        assert_eq!(
            layout
                .parameters()
                .iter()
                .map(|v| v >> 22)
                .collect::<Vec<_>>(),
            [1, 0]
        );
    }

    #[test]
    fn rear_filters_high_frequencies_at_the_same_distance() {
        let energy = |y| {
            let tone = (0..4000).flat_map(|i| [if i % 2 == 0 { 1. } else { -1. }; 2]);
            let mut voice = Voice::new(Box::new(tone), control(0., y));
            (0..4000)
                .filter_map(|_| voice.frame())
                .skip(1000)
                .map(|f| f[0] * f[0])
                .sum::<f32>()
        };
        assert!(energy(-1.) > energy(1.) * 10.);
    }

    #[test]
    fn elevation_z_packs_cleanly_and_foreshortens_itd() {
        let layout = Layout {
            enabled: true,
            auto_mode: false,
            tracks: vec![Track {
                path: "cym.wav".into(),
                name: "Cymbals".into(),
                x: 0.9,
                y: 0.0,
                z: 0.95,
                enabled: true,
                solo: false,
            }],
        };
        let param = layout.parameters()[0];
        assert_eq!(param >> 22, 1);
        let z_unpacked = ((param >> 14) & 127) as f32 / 63.0 - 1.0;
        assert!((z_unpacked - 0.95).abs() < 0.04, "z_unpacked={z_unpacked}");

        let stage = Stage {
            layout,
            ..Default::default()
        };
        let packed_elevs = stage.packed_stage_band_elevs(true);
        let unpacked_elevs = volume_boss_dsp::unpack_stage_3d_band_elevs(packed_elevs);
        assert!(unpacked_elevs.air.is_some_and(|z| z > 0.7));
        assert!(unpacked_elevs.global.is_some_and(|z| z > 0.9));

        let mut v_horizon =
            Voice::new(Box::new(std::iter::repeat(1.0)), control_xyz(0.8, 0.0, 0.0));
        let mut v_overhead =
            Voice::new(Box::new(std::iter::repeat(1.0)), control_xyz(0.8, 0.0, 1.0));
        v_horizon.refresh();
        v_overhead.refresh();
        assert!(v_horizon.delay[0] > v_overhead.delay[0] * 1.3);
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires a Windows output device"]
fn play_twenty_wav_recordings_on_the_default_device() {
    let path =
        std::env::temp_dir().join(format!("volume-stage-silence-{}.wav", std::process::id()));
    let mut writer = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 1,
            sample_rate: 44100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for _ in 0..44100 {
        writer.write_sample(0i16).unwrap();
    }
    writer.finalize().unwrap();
    let mut stage = Stage::default();
    stage.layout.enabled = true;
    stage.layout.tracks = vec![
        Track {
            path: path.clone(),
            name: "silence".into(),
            x: 0.,
            y: 0.,
            z: 0.,
            enabled: true,
            solo: false
        };
        LIMIT
    ];
    let start = std::time::Instant::now();
    let result = stage.play();
    if result.is_ok() {
        while stage.playing() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
            stage.update(true);
        }
    }
    let ended = !stage.playing();
    drop(stage);
    std::fs::remove_file(path).unwrap();
    result.unwrap();
    assert!(ended && start.elapsed() >= Duration::from_millis(850));
}

#[test]
fn ten_stage_slots_switch_and_preserve_independent_tracks() {
    let mut stage = Stage::default();
    assert_eq!(stage.active_slot, 0);
    stage.add_point();
    stage.add_point();
    stage.add_point();
    assert_eq!(stage.layout.tracks.len(), 3);

    stage.switch_slot(4, false);
    assert_eq!(stage.active_slot, 4);
    assert_eq!(stage.layout.tracks.len(), 0);

    stage.add_point();
    assert_eq!(stage.layout.tracks.len(), 1);

    stage.switch_slot(9, false);
    assert_eq!(stage.active_slot, 9);
    assert_eq!(stage.layout.tracks.len(), 0);

    stage.switch_slot(0, false);
    assert_eq!(stage.active_slot, 0);
    assert_eq!(stage.layout.tracks.len(), 3);

    stage.switch_slot(4, false);
    assert_eq!(stage.active_slot, 4);
    assert_eq!(stage.layout.tracks.len(), 1);
}
