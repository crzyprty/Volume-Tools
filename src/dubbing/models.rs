use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use ring::digest::{Context, SHA256};

#[path = "phonemizer.rs"]
pub(super) mod phonemizer;

#[derive(Clone, Copy)]
pub(super) struct Model {
    pub(super) name: &'static str,
    url: &'static str,
    bytes: u64,
    sha256: &'static str,
}

include!("pokka_assets.rs");

const WHISPER: Model = Model {
    name: "ggml-large-v3-turbo-q5_0.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin?download=true",
    bytes: 574_041_195,
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
};

const BASE: Model = Model {
    name: "ggml-base.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin?download=true",
    bytes: 147_951_465,
    sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
};

const SMALL_Q5: Model = Model {
    name: "ggml-small-q5_1.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin?download=true",
    bytes: 190_085_487,
    sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
};

const TINY: Model = Model {
    name: "ggml-tiny.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin?download=true",
    bytes: 77_691_713,
    sha256: "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21",
};

// Existing full-precision small models remain usable as a high-quality fallback.
const OPTIONAL_WHISPER: [Model; 1] = [Model {
    name: "ggml-small.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin?download=true",
    bytes: 487_601_967,
    sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
}];

const SILERO: Model = Model {
    name: "ggml-silero-v6.2.0.bin",
    url: "https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/ggml-silero-v6.2.0.bin?download=true",
    bytes: 885_098,
    sha256: "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987",
};

const MT_DIR: &str = "m2m100-418m-int8";
macro_rules! mt_file {
    ($name:literal,$prefix:literal,$bytes:literal,$hash:literal) => {Model {
        name:$name, bytes:$bytes, sha256:$hash,
        url:concat!("https://huggingface.co/Xenova/m2m100_418M/resolve/9c374f0b7aca709787cea97b047bfbbd1559d177/", $prefix, $name)
    }};
}
const MT: [Model; 3] = [
    mt_file!(
        "tokenizer.json",
        "",
        7988527,
        "03d9e111731c2d71f39a2c2a88499743e4c251385d07f0384b4349a23ba54363"
    ),
    mt_file!(
        "encoder_model_quantized.onnx",
        "onnx/",
        287856370,
        "13a94e354a9140764eb81102d77d3ec6952d796e6f113c651eeb3c3443da0386"
    ),
    mt_file!(
        "decoder_model_merged_quantized.onnx",
        "onnx/",
        344128178,
        "007654bcabb6cea6fd3bde34ce933137b431330b3755781145d7b6906270b45a"
    ),
];
include!("model_assets.rs");
const HY_DIR: &str = "hy-mt3-int4";
const VOICE_DIR: &str = "supertonic-3";

include!("archive.rs");
include!("offline_catalog.rs");
include!("whisper_catalog.rs");
include!("translation_assets.rs");
include!("text_model_assets.rs");
include!("local_catalog.rs");
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Voice {
    #[default]
    Windows,
    Pokka,
    PokkaMini,
    Supertonic,
    F1,
    F2,
    F3,
    F4,
    F5,
    M1,
    M2,
    M3,
    M4,
    M5,
    V2F1,
    V2F2,
    V2F3,
    V2F4,
    V2F5,
    V2M1,
    V2M2,
    V2M3,
    V2M4,
    V2M5,
    Dfki,
    Fahrettin,
    Fettah,
    Lessac,
    Thorsten,
    Siwis,
    Davefx,
    Irina,
    Paola,
    Faber,
    Pim,
    Gosia,
    Lisa,
    Lada,
    Jirka,
    Harri,
    Rapunzelina,
    Kareem,
    Vais1000,
}
impl Asr {
    // Automatic and source-guided recognizers both run locally.
    pub const PICKS: [Self; 20] = [
        Self::OmniLarge,
        Self::LargeV3Turbo,
        Self::QwenLarge,
        Self::Omni,
        Self::LargeV3,
        Self::Qwen,
        Self::ParakeetV3,
        Self::Cohere,
        Self::Small,
        Self::Tiny,
        Self::LargeV3Q5,
        Self::Turbo,
        Self::Medium,
        Self::Base,
        Self::LargeV3TurboQ8,
        Self::LargeV2,
        Self::MediumQ5,
        Self::SmallFull,
        Self::BaseQ5,
        Self::TinyQ5,
    ];

    pub fn picks_for(source: Option<&str>) -> [Self; 20] {
        // Replace source-specific engines that cannot recognize the selected language.
        Self::PICKS.map(|asr| {
            if let Some(pack) = asr.archive()
                && !source.is_some_and(|tag| pack.supports(tag))
            {
                return match asr {
                    Self::OmniLarge => Self::LargeV2Q5,
                    Self::Omni => Self::MediumQ8,
                    Self::ParakeetV3 => Self::SmallQ8,
                    Self::Cohere => Self::BaseQ8,
                    _ => asr,
                };
            }
            asr
        })
    }

    pub fn needs_source(self) -> bool {
        self.archive().is_some() && !self.english_only()
    }
}
include!("smart_match.rs");
impl Mt {
    pub const PICKS: [Self; 20] = [
        Self::Hy,
        Self::Index2,
        Self::Hy7,
        Self::Gemma,
        Self::Plamo,
        Self::Madlad,
        Self::M2M,
        Self::Vox,
        Self::Nllb,
        Self::Index9,
        Self::Hy15Small,
        Self::Hy15Large,
        Self::MBart,
        Self::Hy2Small,
        Self::Qwen3Instruct,
        Self::Qwen3Large,
        Self::Hy2Large,
        Self::Riva,
        Self::Tower,
        Self::Tri,
    ];

    pub fn access_page(self) -> Option<&'static str> {
        match self {
            Self::Gemma => Some("https://huggingface.co/google/translategemma-4b-it"),
            Self::Vox => Some("https://huggingface.co/voxnexusai/VoxNexus-MT-0.6B"),
            _ => None,
        }
    }

    pub(super) fn python(self) -> bool {
        matches!(
            self,
            Self::Index2 | Self::Index9 | Self::Gemma | Self::Plamo | Self::Madlad | Self::Vox
                | Self::Hy15Small | Self::Hy15Large | Self::Tower | Self::Tri
                | Self::MBart | Self::Hy2Small | Self::Qwen3Instruct | Self::Qwen3Large
                | Self::Hy2Large | Self::Riva
        )
    }

    pub(crate) fn validate_languages(self, src: Option<&str>, dst: &str) -> Result<(), String> {
        let allowed = match self {
            Self::Hy15Small | Self::Hy15Large | Self::Hy2Small | Self::Hy2Large => "zh en fr pt es ja tr ru ar ko th it de vi ms id tl hi pl cs nl uk kk",
            Self::MBart => "ar cs de en es fi fr hi it ja kk ko nl ru tr vi zh az id pl pt sv th tl uk",
            Self::Riva => {
                if language_code(dst) != "en" && src.is_some_and(|s| language_code(s) != "en") {
                    return Err("Riva requires English as the source or target.".into());
                }
                "en cs de el es fi fr it nl pl pt ru sv zh ja hi ko uk ar vi tr id th"
            }
            Self::Tri => "en ko ja zh",
            Self::Tower => "en de fr zh pt nl ru ko it es",
            Self::Plamo => "ja en zh ko ar az de es fr hi id it kk ms nl pl ru th tl uz vi",
            Self::Vox => "en zh hi es ar fr pt id ru de ja vi tr tl ko th it pl uk ms nl cs",
            _ => return Ok(()),
        };
        for tag in src.into_iter().chain([dst]) {
            if matches!(tag, "yue-HK" | "zh-HK") ||
                !allowed.split_whitespace().any(|code| code == language_code(tag)) {
                return Err(format!("This translator does not support {tag}. Choose another model."));
            }
        }
        Ok(())
    }

    pub(super) fn route(self, source: Option<&str>, target: &str) -> Self {
        if self != Self::Opus { return self; }
        let Some(source) = source.map(language_code) else { return Self::M2M };
        let target = language_code(target);
        Self::MENU.iter().map(|row| row.0).find(|mt| {
            mt.pair().is_some_and(|p| p.source == source && p.target == target)
        }).unwrap_or(Self::M2M)
    }

    pub(super) fn saved_route(self) -> Self {
        if self != Self::Opus { return self; }
        self.route(super::get_source_lang().as_deref(), &super::target_locale())
    }
}
impl Voice {
    pub const MENU: &'static [(Self, &'static str, &'static str)] = &[
        (Self::Pokka, "Pokka", "497 MB · 24 languages · CPU Q8"),
        (Self::PokkaMini, "Pokka Mini", "162 MB · 14 languages · CPU Q8"),
        (Self::Dfki, DFKI.label, DFKI.details),
        (Self::Fahrettin, FAHRETTIN.label, FAHRETTIN.details),
        (Self::Fettah, FETTAH.label, FETTAH.details),
        (Self::Lessac, LESSAC.label, LESSAC.details),
        (Self::Thorsten, THORSTEN.label, THORSTEN.details),
        (Self::Siwis, SIWIS.label, SIWIS.details),
        (Self::Davefx, DAVEFX.label, DAVEFX.details),
        (Self::Irina, IRINA.label, IRINA.details),
        (Self::Paola, PAOLA.label, PAOLA.details),
        (Self::Faber, FABER.label, FABER.details),
        (Self::Pim, PIM.label, PIM.details),
        (Self::Gosia, GOSIA.label, GOSIA.details),
        (Self::Lisa, LISA.label, LISA.details),
        (Self::Lada, LADA.label, LADA.details),
        (Self::Jirka, JIRKA.label, JIRKA.details),
        (Self::Harri, HARRI.label, HARRI.details),
        (Self::Rapunzelina, RAPUNZELINA.label, RAPUNZELINA.details),
        (Self::Kareem, KAREEM.label, KAREEM.details),
        (Self::Vais1000, VAIS1000.label, VAIS1000.details),
        (
            Self::Windows,
            "Windows",
            "Installed voices · No model download",
        ),
        (
            Self::Supertonic,
            "Supertonic 3",
            "401 MB · 31 languages incl. TR, RU, EN · OpenRAIL",
        ),
        (
            Self::F1,
            "Supertonic 3 F1",
            "Female voice 1 · Same 401 MB pack",
        ),
        (
            Self::F2,
            "Supertonic 3 F2",
            "Female voice 2 · Same 401 MB pack",
        ),
        (
            Self::F3,
            "Supertonic 3 F3",
            "Female voice 3 · Same 401 MB pack",
        ),
        (
            Self::F4,
            "Supertonic 3 F4",
            "Female voice 4 · Same 401 MB pack",
        ),
        (
            Self::F5,
            "Supertonic 3 F5",
            "Female voice 5 · Same 401 MB pack",
        ),
        (
            Self::M1,
            "Supertonic 3 M1",
            "Male voice 1 · Same 401 MB pack",
        ),
        (
            Self::M2,
            "Supertonic 3 M2",
            "Male voice 2 · Same 401 MB pack",
        ),
        (
            Self::M3,
            "Supertonic 3 M3",
            "Male voice 3 · Same 401 MB pack",
        ),
        (
            Self::M4,
            "Supertonic 3 M4",
            "Male voice 4 · Same 401 MB pack",
        ),
        (
            Self::M5,
            "Supertonic 3 M5",
            "Male voice 5 · Same 401 MB pack",
        ),
        (
            Self::V2F1,
            "Supertonic 2 F1",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2F2,
            "Supertonic 2 F2",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2F3,
            "Supertonic 2 F3",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2F4,
            "Supertonic 2 F4",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2F5,
            "Supertonic 2 F5",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2M1,
            "Supertonic 2 M1",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2M2,
            "Supertonic 2 M2",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2M3,
            "Supertonic 2 M3",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2M4,
            "Supertonic 2 M4",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
        (
            Self::V2M5,
            "Supertonic 2 M5",
            "267 MB · EN, KO, ES, PT, FR only",
        ),
    ];

    pub const PICKS: [Self; 20] = [
        Self::Supertonic,
        Self::Pokka,
        Self::Windows,
        Self::Lessac,
        Self::Thorsten,
        Self::Siwis,
        Self::Davefx,
        Self::Irina,
        Self::Paola,
        Self::Fahrettin,
        Self::Faber,
        Self::Pim,
        Self::Gosia,
        Self::Lisa,
        Self::Lada,
        Self::Jirka,
        Self::Harri,
        Self::Rapunzelina,
        Self::Kareem,
        Self::Vais1000,
    ];

    pub fn picks_for(target: &str) -> [Self; 20] {
        // Keep the available engines first, then their fixed speaker profiles.
        let mut picks = Self::PICKS;
        let supported = |voice| Choices { voice, ..Default::default() }.validate_voice(target).is_ok();
        picks.sort_by_key(|&voice| !supported(voice));
        let mut extra = Self::MENU.iter()
            .map(|row| row.0)
            .filter(|&voice| !Self::PICKS.contains(&voice) && supported(voice));
        for voice in picks.iter_mut().skip_while(|v| supported(**v)) {
            let Some(next) = extra.next() else { break };
            *voice = next;
        }
        picks
    }

    pub(super) fn pokka(self) -> bool {
        matches!(self, Self::Pokka | Self::PokkaMini)
    }

    fn pokka_pack(self) -> Option<(&'static str, &'static [Model])> {
        match self {
            Self::Pokka => Some(("pokka-q8", POKKA)),
            Self::PokkaMini => Some(("pokka-mini-q8", POKKA_MINI)),
            _ => None,
        }
    }

    pub(super) fn v2(self) -> bool {
        self.style(false).is_some_and(|v| v >= 10)
    }

    pub(super) fn style(self, male: bool) -> Option<usize> {
        match self {
            Self::Supertonic => Some(if male { 5 } else { 0 }),
            Self::F1 => Some(0),
            Self::F2 => Some(1),
            Self::F3 => Some(2),
            Self::F4 => Some(3),
            Self::F5 => Some(4),
            Self::M1 => Some(5),
            Self::M2 => Some(6),
            Self::M3 => Some(7),
            Self::M4 => Some(8),
            Self::M5 => Some(9),
            Self::V2F1 => Some(10),
            Self::V2F2 => Some(11),
            Self::V2F3 => Some(12),
            Self::V2F4 => Some(13),
            Self::V2F5 => Some(14),
            Self::V2M1 => Some(15),
            Self::V2M2 => Some(16),
            Self::V2M3 => Some(17),
            Self::V2M4 => Some(18),
            Self::V2M5 => Some(19),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Choices {
    pub asr: Asr,
    pub mt: Mt,
    pub voice: Voice,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            asr: Asr::Small,
            mt: Mt::M2M,
            voice: Voice::Windows,
        }
    }
}

impl Choices {
    pub(super) fn fixed_source(self) -> Option<&'static str> {
        self.mt
            .pair()
            .map(|p| p.source)
            .or_else(|| self.asr.english_only().then_some("en"))
    }

    pub(crate) fn validate(self, source: Option<&str>, target: &str) -> Result<(), String> {
        if !crate::languages::TARGET_LANGUAGES
            .iter()
            .any(|(code, _, _)| *code == target)
        {
            return Err("Choose a supported target language.".into());
        }
        if let Some(src) = source
            && !crate::languages::TARGET_LANGUAGES
                .iter()
                .any(|(tag, _, _)| {
                    *tag == src
                        || language_code(tag) == src
                        || super::source_lang_short(tag).as_deref() == Some(src)
                })
        {
            return Err("Choose a supported spoken language.".into());
        }
        let pair = self.mt.pair();
        if let Some(p) = pair
            && (language_code(target) != p.target
                || source.is_some_and(|s| language_code(s) != p.source))
        {
            return Err(format!(
                "This OPUS model requires Auto or {} as input and {} as output.",
                p.source, p.target
            ));
        }
        self.mt.validate_languages(source, target)?;
        self.validate_speech(source)?;
        self.validate_voice(target)
    }

    pub(crate) fn validate_speech(self, source: Option<&str>) -> Result<(), String> {
        let pair = self.mt.pair();
        if self.asr.english_only()
            && source
                .or_else(|| pair.map(|p| p.source))
                .is_some_and(|s| language_code(s) != "en")
        {
            return Err("Choose a multilingual Speech model for this source.".into());
        }
        if let Some(pack) = self.asr.archive() {
            let src = source
                .or_else(|| self.fixed_source())
                .ok_or("Select the spoken language for this Speech model.")?;
            if !pack.supports(src) {
                return Err(format!(
                    "{} does not support {src}. Choose another Speech model.",
                    pack.label
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn validate_voice(self, target: &str) -> Result<(), String> {
        if self.voice.pokka() {
            super::pokka::validate(self.voice, target)?;
        }
        if let Some(pack) = self.voice.archive()
            && !pack.supports(target)
        {
            return Err(format!(
                "{} requires {} output.",
                pack.label, pack.languages
            ));
        }
        if let Some(i) = self.voice.style(false) && !super::voice_model::supports(target, i) {
            return Err(format!("Selected voice does not support {target}. Choose another voice."));
        }
        Ok(())
    }

    pub fn read(key: &winreg::RegKey) -> Self {
        let mut choices: Self = key.get_value::<String, _>("LocalModelsV1")
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if choices.mt.pair().is_some() { choices.mt = Mt::Opus; }
        choices
    }
    pub fn save(self, key: &winreg::RegKey) -> Result<(), String> {
        let raw = serde_json::to_string(&self).map_err(|e| e.to_string())?;
        key.set_value("LocalModelsV1", &raw)
            .map_err(|e| format!("Model selection: {e}"))
    }
}

pub(super) fn language_code(tag: &str) -> String {
    match tag.split('-').next().unwrap_or_default() {
        "cmn" | "yue" => "zh".to_owned(),
        code => code.to_ascii_lowercase(),
    }
}
fn selected() -> Option<Choices> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Volume Tools")
        .ok()?;
    let provider: String = key.get_value(super::TRANSLATION_PROVIDER_VALUE).unwrap_or_default();
    (super::TranslationProvider::from_registry(&provider) == super::TranslationProvider::Local)
        .then(|| Choices::read(&key))
}
pub(super) fn preferred_source() -> Option<String> {
    selected()?.fixed_source().map(str::to_owned)
}
pub(super) fn vad_path() -> Result<PathBuf,String> { install_vad(&cache_dir()?) }
pub(super) fn chosen_asr() -> Asr {
    selected().map_or(Asr::Auto, |c| c.asr)
}
impl Asr {
    pub(super) fn gpu(self) -> bool {
        matches!(self, Self::Qwen | Self::QwenLarge) || (self == Self::Auto && device().0)
    }
    fn existing(self, dirs: &[PathBuf], startup: bool) -> Option<PathBuf> {
        if matches!(self, Self::Qwen | Self::QwenLarge) || (self == Self::Auto && (startup || self.gpu())) {
            cached(dirs, self.whisper()?)
        } else {
            find_existing(dirs, self.whisper()?)
        }
    }
}

fn pack_ready(name: &str, files: &[Model]) -> Result<PathBuf, String> {
    let dir = cache_dir()?.join(name);
    if files.iter().all(|m| m.matches(&dir.join(m.name))) {
        Ok(dir)
    } else {
        Err(format!(
            "{name} is missing or downloading. Save your selection to retry."
        ))
    }
}
pub(super) fn translation_dir(mt: Mt) -> Result<PathBuf, String> {
    let (name, files) = mt.pack();
    pack_ready(name, files)
}
pub(super) fn voice_dir(v2: bool) -> Result<PathBuf, String> {
    if v2 {
        pack_ready("supertonic-2", SUPER2)
    } else {
        pack_ready(VOICE_DIR, &SUPER)
    }
}
fn sync_pack(name: &str, files: &[Model]) -> Result<(), String> {
    let dir = cache_dir()?.join(name);
    let _lock = lock(&dir)?;
    for m in files {
        if !enabled() {
            return Err("Downloads paused".into());
        }
        ensure_cached(&dir, m, None)?;
    }
    Ok(())
}
pub(super) fn pokka_dir(voice: Voice) -> Result<PathBuf, String> {
    let (dir, files) = voice.pokka_pack().ok_or("Not a Pokka voice")?;
    pack_ready(dir, files)
}

fn sync_voice(voice: Voice) -> Result<(), String> {
    if let Some((dir, files)) = voice.pokka_pack() {
        return sync_pack(dir, files);
    }
    if let Some(pack) = voice.archive() {
        pack.install()?;
        phonemizer::install(&pack.base()?)?;
    } else if voice.v2() {
        sync_pack("supertonic-2", SUPER2)?;
    } else if voice != Voice::Windows {
        sync_pack(VOICE_DIR, &SUPER)?;
    }
    Ok(())
}
const QDIR_LARGE: &str = "qwen3-asr-1.7b";
macro_rules! large_qfile {
    ($name:literal, $bytes:literal, $hash:literal) => {
        Model {
            name: $name,
            bytes: $bytes,
            sha256: $hash,
            url: concat!("https://huggingface.co/Qwen/Qwen3-ASR-1.7B/resolve/7278e1e70fe206f11671096ffdd38061171dd6e5/", $name),
        }
    };
}
const QWEN_LARGE: [Model; 7] = [
    large_qfile!("config.json", 6194, "2e74a751548b8ad7d7526d29365ad8144c345d8b412b1152d25dc6698452712f"),
    large_qfile!("merges.txt", 1671853, "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5"),
    large_qfile!("vocab.json", 2776833, "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"),
    large_qfile!("tokenizer_config.json", 12487, "4942d005604266809309cabc9f4e9cb89ce855d59b14681fdc0e1cc62ea26c4c"),
    large_qfile!("model.safetensors.index.json", 64821, "f994739fe38e5210b9e3e8ce6c6307315e2ceac3cb630e7b7414d69dce520f60"),
    large_qfile!("model-00001-of-00002.safetensors", 4220320824, "a4cd1f1a04d90b757dc7f7dd26254e69a013b19e80efe590a83c6a3bde8608d6"),
    large_qfile!("model-00002-of-00002.safetensors", 478200688, "6e0b9d9e09e2e0238e7ef3cc8a484ab387e91b90f1900bedf88bc92d7929ccfc"),
];

const QDIR: &str = "qwen3-asr-0.6b";
macro_rules! qfile {
    ($name:literal,$bytes:literal,$hash:literal) => {Model{
        name:$name,bytes:$bytes,sha256:$hash,
        url:concat!("https://huggingface.co/Qwen/Qwen3-ASR-0.6B/resolve/5eb144179a02acc5e5ba31e748d22b0cf3e303b0/",$name)
    }};
}
const QWEN: [Model; 5] = [
    qfile!(
        "config.json",
        6193,
        "76d3ae4601ce939830b2517f4a6cadb86cc51316c3900af6b020b051c21a478c"
    ),
    qfile!(
        "merges.txt",
        1671853,
        "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5"
    ),
    qfile!(
        "vocab.json",
        2776833,
        "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"
    ),
    qfile!(
        "tokenizer_config.json",
        12487,
        "4942d005604266809309cabc9f4e9cb89ce855d59b14681fdc0e1cc62ea26c4c"
    ),
    qfile!(
        "model.safetensors",
        1876091704,
        "79d6cbd4c98c7bbffe9db2edac07f56cd6637d0d5944b27f6c2b8353840323ea"
    ),
];
use std::sync::atomic::{AtomicBool, Ordering};
static RECHECK: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<String> = Mutex::new(String::new());
static ACTIVE: Mutex<String> = Mutex::new(String::new());
pub fn status() -> String {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
fn report(text: impl Into<String>) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text.into();
}
pub fn active() -> String {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn engine(text: &str) {
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = text.into();
}
pub fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}
pub fn enabled() -> bool {
    !PAUSED.load(Ordering::Acquire)
        && winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Volume Tools")
            .and_then(|k| k.get_value::<u32, _>("AutomaticUpdates"))
            .unwrap_or(1)
            != 0
}
pub fn pause(paused: bool) {
    PAUSED.store(paused, Ordering::Release);
    if paused {
        report("Automatic downloads paused");
    }
}
pub fn sync_background() {
    if !enabled() {
        report("Downloads paused");
        return;
    }
    RECHECK.store(true, Ordering::Release);
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    if std::thread::Builder::new()
        .name("dub-model-check".into())
        .spawn(|| {
            loop {
                RECHECK.store(false, Ordering::Release);
                match sync_all() {
                    Ok(_) => report(""),
                    Err(e) => report(format!("Model check failed · {e}")),
                }
                BUSY.store(false, Ordering::Release);
                if !RECHECK.load(Ordering::Acquire) || BUSY.swap(true, Ordering::AcqRel) {
                    break;
                }
            }
        })
        .is_err()
    {
        BUSY.store(false, Ordering::Release);
        report("Model check failed to start");
    }
}

pub fn worker_path() -> Option<PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("volume-tools-asr.exe");
    if path.is_file() {
        return Some(path);
    }
    #[cfg(any(test, debug_assertions))]
    {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/volume-tools-asr.exe");
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

const GIB: u64 = 1024 * 1024 * 1024;
#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    load: u32,
    total: u64,
    free: u64,
    other: [u64; 5],
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(data: *mut Memory) -> i32;
    fn GetDiskFreeSpaceExW(
        dir: *const u16,
        free: *mut u64,
        total: *mut u64,
        available: *mut u64,
    ) -> i32;
}
fn disk_free(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide = dir.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let mut free = 0;
    (unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } != 0)
        .then_some(free)
}
fn choose(gpu: u64, ram: u64, cpus: usize) -> (bool, &'static Model) {
    let model = if cpus >= 8 && ram >= 7 * GIB {
        &SMALL_Q5
    } else if cpus >= 4 && ram >= 3 * GIB {
        &BASE
    } else {
        &TINY
    };
    (gpu >= 5 * GIB && ram >= 7 * GIB, model)
}
fn device() -> (bool, &'static Model) {
    static CHOICE: OnceLock<(bool, &'static Model)> = OnceLock::new();
    *CHOICE.get_or_init(|| {
        let mut mem = Memory { size: std::mem::size_of::<Memory>() as u32, ..Default::default() };
        unsafe { GlobalMemoryStatusEx(&mut mem) };
        let mut gpu = 0;
        if worker_path().is_some()
            && let Ok(class) = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
                .open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}")
        {
            for name in class.enum_keys().flatten().filter(|s|s.parse::<u32>().is_ok()) {
                if let Ok(key)=class.open_subkey(name)
                    && let Ok(raw)=key.get_raw_value("HardwareInformation.qwMemorySize")
                    && let Ok(bytes)=raw.bytes.as_ref().try_into()
                {
                    gpu=gpu.max(u64::from_le_bytes(bytes));
                }
            }
        }
        choose(gpu,mem.total,std::thread::available_parallelism().map_or(4,usize::from))
    })
}
fn cache_dir() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(root) = std::env::var_os("VT_TEST_DUBBING_DIR") {
        return Ok(PathBuf::from(root));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Volume Tools/models"))
        .ok_or("Local AppData unavailable".into())
}
fn folders(cache: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![cache.to_owned()];
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.join("models"));
    }
    #[cfg(any(test, debug_assertions))]
    dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/models"));
    dirs
}
fn label(model: &Model) -> &'static str {
    for mt in Mt::PICKS {
        if (mt.python() || mt == Mt::Nllb) && mt.pack().1.iter().any(|f| f.url == model.url) {
            return Mt::MENU.iter().find(|row| row.0 == mt).unwrap().1;
        }
    }
    if model.name.ends_with(".tar.bz2") {
        return model.name.trim_end_matches(".tar.bz2");
    }
    if model.url.contains("/bgub/pokka/") {
        return if model.url.contains("/pokka-mini-q8/") { "Pokka Mini" } else { "Pokka" };
    }
    if model.url.contains("/opus-mt-") {
        return "OPUS";
    }
    if model.url.contains("/supertonic-2/") {
        return "Supertonic 2";
    }
    if model.url.contains("/m2m100_418M/") {
        return "M2M100";
    }
    if HY7.iter().any(|m| m.sha256 == model.sha256) {
        return "Hy-MT3 7B";
    }
    if HY.iter().any(|m| m.sha256 == model.sha256) {
        return "Hy-MT3";
    }
    if SUPER.iter().any(|m| m.sha256 == model.sha256) {
        return "Supertonic 3";
    }
    if model.url.contains("/Qwen3-ASR-1.7B/") {
        "Qwen3-ASR 1.7B"
    } else if model.name == SILERO.name {
        "Silero VAD"
    } else {
        whisper_label(model.name).unwrap_or("Qwen3-ASR 0.6B")
    }
}
pub fn name(path: &Path) -> &'static str {
    path.file_name()
        .and_then(|n| n.to_str())
        .and_then(whisper_label)
        .unwrap_or("Whisper")
}
fn preferred() -> &'static Model {
    if super::gpu::available() {
        &WHISPER
    } else {
        device().1
    }
}
fn cache_order(target: &Model) -> [&Model; 6] {
    [
        target,
        &BASE,
        &SMALL_Q5,
        &OPTIONAL_WHISPER[0],
        &WHISPER,
        &TINY,
    ]
}
fn cached(dirs: &[PathBuf], target: &Model) -> Option<PathBuf> {
    cache_order(target).into_iter().find_map(|m| find_existing(dirs, m))
}
fn lock(cache: &Path) -> Result<File, String> {
    fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(cache.join("download.lock"))
        .map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(file)
}
pub fn qwen_dir(choice: Asr) -> Option<PathBuf> {
    let (folder, files): (_, &[Model]) = if choice == Asr::QwenLarge {
        (QDIR_LARGE, &QWEN_LARGE)
    } else {
        (QDIR, &QWEN)
    };
    let dir = cache_dir().ok()?.join(folder);
    files.iter()
        .all(|m| m.matches(&dir.join(m.name)))
        .then_some(dir)
}
pub(super) fn model_paths(choice: Asr) -> Result<(PathBuf, PathBuf), String> {
    let cache = cache_dir()?;
    let dirs = folders(&cache);
    if let Some(pack) = choice.archive() {
        return Ok((pack.ready()?, install_vad(&cache)?));
    }
    let target = choice.whisper().ok_or("Unknown speech model")?;
    let current = choice.existing(&dirs, true);
    let vad = Some(install_vad(&cache)?);
    if let (Some(m), Some(v)) = (&current, &vad) {
        return Ok((m.clone(), v.clone()));
    }
    if !enabled() {
        return Err("Enable Update in Settings to download missing speech models.".into());
    }
    let _lock = lock(&cache)?;
    let vad = ensure_cached(&cache, &SILERO, vad)?;
    let model = ensure_cached(&cache, target, current)?;
    Ok((model, vad))
}

// Seed the small VAD directly from the executable, including offline installs.
fn install_vad(cache: &Path) -> Result<PathBuf, String> {
    let path = cache.join(SILERO.name);
    if SILERO.matches(&path) {
        return Ok(path);
    }
    fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(cache).map_err(|e| e.to_string())?;
    tmp.write_all(include_bytes!("../../assets/models/ggml-silero-v6.2.0.bin"))
        .map_err(|e| e.to_string())?;
    if !SILERO.matches(tmp.path()) {
        return Err("Invalid bundled speech detector".into());
    }
    tmp.persist(&path).map_err(|e| e.to_string())?;
    Ok(path)
}
pub fn sync_all() -> Result<(PathBuf, PathBuf), String> {
    if !enabled() {
        return Err("Automatic downloads paused".into());
    }
    report("Checking dubbing models...");
    let cache = cache_dir()?;
    let vad = install_vad(&cache)?;

    // Online translators still use hardware-selected local speech recognition.
    let local = selected();
    if let Some(c) = local
        && c.mt.access_page().is_some()
        && std::env::var("HF_TOKEN").unwrap_or_default().trim().is_empty()
        && translation_dir(c.mt).is_err()
    {
        return Err("Approve model access and set HF_TOKEN before starting Volume Tools.".into());
    }
    let asr = local.map_or(Asr::Auto, |c| c.asr);
    let checkpoint = || {
        if !enabled() || RECHECK.load(Ordering::Acquire) {
            return Err("Sync interrupted".to_string());
        }
        Ok(())
    };
    checkpoint()?;
    let speech = if let Some(pack) = asr.archive() {
        pack.install()?
    } else {
        let model = asr.whisper().ok_or("Unknown speech model")?;
        let _lock = lock(&cache)?;
        ensure_cached(&cache, model, find_existing(&folders(&cache), model))?
    };
    if let Some((dir, files)) = asr.qwen_pack() {
        checkpoint()?;
        sync_pack(dir, files)?;
    }
    if let Some(choices) = local {
        checkpoint()?;
        if choices.mt.python() {
            report("Checking local translation runtime…");
            super::translation_worker::ensure_runtime(&cache)?;
        }
        let (name, files) = choices.mt.pack();
        sync_pack(name, files)?;
        checkpoint()?;
        sync_voice(choices.voice)?;
    }
    report("");
    Ok((speech, vad))
}

fn find_existing(folders: &[PathBuf], model: &Model) -> Option<PathBuf> {
    folders
        .iter()
        .map(|folder| folder.join(model.name))
        .find(|path| model.matches(path))
}

fn ensure_cached(
    cache: &Path,
    model: &Model,
    existing: Option<PathBuf>,
) -> Result<PathBuf, String> {
    if let Some(path) = existing {
        return Ok(path);
    }
    let path = cache.join(model.name);
    if model.matches(&path) {
        return Ok(path);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    model.download(cache, &path).map_err(|error| {
        format!(
            "Could not download {}: {error}. Retry in Settings.",
            model.name
        )
    })?;
    Ok(path)
}

fn file_sha256(file: &mut File) -> io::Result<String> {
    let mut hash = Context::new(&SHA256);
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(hash
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

impl Model {
    fn matches(&self, path: &Path) -> bool {
        self.verify(path).unwrap_or(false)
    }

    fn verify(&self, path: &Path) -> io::Result<bool> {
        type VerifiedKey = (PathBuf, &'static str);
        type VerifiedStamp = (u64, Option<SystemTime>);
        static VERIFIED_CACHE: OnceLock<Mutex<HashMap<VerifiedKey, VerifiedStamp>>> =
            OnceLock::new();

        let mut file = File::open(path)?;
        let metadata = file.metadata()?;
        if metadata.len() != self.bytes {
            return Ok(false);
        }
        let modified = metadata.modified().ok();
        let cache_key = (path.to_path_buf(), self.sha256);
        let cache = VERIFIED_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if modified.is_some()
            && let Ok(guard) = cache.lock()
            && guard.get(&cache_key).copied() == Some((self.bytes, modified))
        {
            return Ok(true);
        }

        let matches = if let Some(oid) = self.sha256.strip_prefix("git:") {
            // Gated metadata has a Git blob ID. All weight files have SHA-256.
            let mut digest = Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
            digest.update(format!("blob {}\0", self.bytes).as_bytes());
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            digest.update(&bytes);
            let actual: String = digest.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect();
            actual == oid
        } else {
            file_sha256(&mut file)? == self.sha256
        };
        if matches
            && modified.is_some()
            && let Ok(mut guard) = cache.lock()
        {
            guard.insert(cache_key, (self.bytes, modified));
        }
        Ok(matches)
    }

    fn download(&self, cache: &Path, path: &Path) -> Result<(), String> {
        let agent = ureq::AgentBuilder::new()
            .https_only(true)
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(50))
            .timeout(Duration::from_secs(3600))
            .try_proxy_from_env(true)
            .redirects(10)
            .build();
        let mut last = String::new();
        for attempt in 0..3 {
            if !enabled() {
                return Err("Paused".into());
            }
            if attempt != 0 {
                std::thread::sleep(Duration::from_secs(2 * attempt));
            }
            match self.download_once(&agent, cache, path) {
                Ok(()) => return Ok(()),
                Err(e) if RECHECK.load(Ordering::Acquire) => return Err(e),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
    fn download_once(&self, agent: &ureq::Agent, cache: &Path, path: &Path) -> Result<(), String> {
        let part = cache.join(format!("{}.part", self.name));
        let mut start = fs::metadata(&part).map_or(0, |m| m.len());
        if start >= self.bytes {
            if self.matches(&part) {
                return fs::rename(&part, path).map_err(|e| e.to_string());
            }
            fs::remove_file(&part).map_err(|e| e.to_string())?;
            start = 0;
        }
        if disk_free(cache).is_some_and(|free| free < self.bytes - start + 64 * 1024 * 1024) {
            return Err("Insufficient disk space".into());
        }
        let mut req = agent
            .get(self.url)
            .set("User-Agent", "VolumeTools/1.3")
            .set("Accept-Encoding", "identity");
        if self.url.starts_with("https://huggingface.co/google/translategemma-4b-it/") ||
            self.url.starts_with("https://huggingface.co/voxnexusai/VoxNexus-MT-0.6B/") {
            let token = std::env::var("HF_TOKEN").unwrap_or_default();
            if token.trim().is_empty() {
                return Err("Approve model access on Hugging Face and set HF_TOKEN before starting Volume Tools".into());
            }
            req = req.set("Authorization", &format!("Bearer {}", token.trim()));
        }
        if start > 0 {
            req = req.set("Range", &format!("bytes={start}-"));
        }
        report(format!("Connecting · {}…", label(self)));
        let response = req
            .call()
            .map_err(|e| format!("Network error ({})", e.kind()))?;
        let range = response.header("Content-Range");
        if response.status() == 200 {
            start = 0
        } else if response.status() != 206
            || range != Some(format!("bytes {start}-{}/{}", self.bytes - 1, self.bytes).as_str())
        {
            return Err("Invalid download range".into());
        }
        if response
            .header("Content-Length")
            .and_then(|s| s.parse::<u64>().ok())
            .is_some_and(|n| n != self.bytes - start)
        {
            return Err("Unexpected file size".into());
        }
        let mut reader = response.into_reader().take(self.bytes - start + 1);
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(start == 0)
            .append(start > 0)
            .open(&part)
            .map_err(|e| e.to_string())?;
        let mut done = start;
        let mut last = None;
        let mut buf = [0u8; 64 * 1024];
        loop {
            // Keep the partial file so a newly selected pack can take priority.
            if RECHECK.load(Ordering::Acquire)
                && std::thread::current().name() == Some("dub-model-check")
            {
                return Err("Selection changed".into());
            }
            if PAUSED.load(Ordering::Acquire) {
                return Err("Paused".into());
            }
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            if last != Some(done / 1048576) {
                if !enabled() {
                    return Err("Paused".into());
                }
                last = Some(done / 1048576);
                report(format!(
                    "{} · {}% · {} / {} MB",
                    label(self),
                    100 * done / self.bytes,
                    done / 1000000,
                    self.bytes.div_ceil(1000000)
                ));
            }
        }
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        if done < self.bytes {
            return Err("Interrupted download".into());
        }
        report(format!("Verifying {}…", label(self)));
        if !self.matches(&part) {
            let _ = fs::remove_file(&part);
            return Err("Incorrect model size or SHA-256".into());
        }
        fs::rename(part, path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_picks_are_distinct_engines_and_voices() {
        use std::collections::HashSet;
        fn check<T: Copy + PartialEq, const N: usize>(items: [T; N], menu: &[(T, &str, &str)]) {
            let mut names = HashSet::new();
            for item in items {
                let row = menu.iter().find(|r| r.0 == item).unwrap();
                assert!(names.insert(row.1));
            }
        }
        check(Asr::PICKS, Asr::MENU);
        check(Asr::picks_for(None), Asr::MENU);
        for asr in Asr::picks_for(None) {
            Choices { asr, ..Default::default() }.validate_speech(None).unwrap();
            assert!(!asr.english_only());
        }
        check(Mt::PICKS, Mt::MENU);
        check(Voice::PICKS, Voice::MENU);
        assert!(!Voice::PICKS.contains(&Voice::PokkaMini));
        assert!(Voice::Paola.archive().unwrap().supports("it-IT"));
        let defaults = Choices::default();
        assert!(Asr::PICKS.contains(&defaults.asr));
        assert!(Mt::PICKS.contains(&defaults.mt));
        assert!(Voice::PICKS.contains(&defaults.voice));
        assert!(Asr::PICKS.contains(&Asr::Qwen));
        assert!(Asr::PICKS.contains(&Asr::Small));
        assert!(Voice::PICKS.contains(&Voice::Supertonic));
        assert!(Voice::PICKS.contains(&Voice::Windows));
        assert_eq!(Asr::PICKS.len(), 20);
        for id in [Asr::LargeV3, Asr::LargeV3Turbo, Asr::OmniLarge, Asr::Omni] {
            assert!(Asr::PICKS.contains(&id));
            assert_eq!(serde_json::from_str::<Asr>(&serde_json::to_string(&id).unwrap()).unwrap(), id);
        }
        assert_eq!(Asr::PICKS[0], Asr::OmniLarge);
        assert!(Asr::PICKS.contains(&Asr::Small));
        for id in Asr::PICKS {
            assert!(!id.english_only());
            let src = id.needs_source().then_some("en");
            assert_eq!(Choices { asr: id, ..Default::default() }.validate_speech(None).is_err(), src.is_some());
            for mt in Mt::PICKS {
                let choices = Choices { asr: id, mt, ..Default::default() };
                choices.validate(src, if mt == Mt::Tri { "ja-JP" } else { "de-DE" }).unwrap();
                assert!(mt.route(None, "tr-TR").pair().is_none());
            }
        }
        assert_eq!(
            Mt::PICKS
                .map(|m| m.route(Some("en"), "fr").pack().0)
                .into_iter()
                .collect::<HashSet<_>>()
                .len(),
            20
        );
        let packs = Asr::MENU.iter().filter_map(|row| row.0.archive())
            .chain(Voice::MENU.iter().filter_map(|row| row.0.archive()));
        let mut hashes = HashSet::new();
        for p in packs {
            assert!(hashes.insert(p.download.sha256));
            assert!(p.download.url.ends_with(p.download.name));
        }
        assert_eq!(hashes.len(), 30);
        for (locale, _, _) in crate::languages::TARGET_LANGUAGES {
            let speech = Asr::picks_for(Some(locale));
            check(speech, Asr::MENU);
            for asr in speech {
                Choices { asr, ..Default::default() }.validate_speech(Some(locale)).unwrap();
            }
            let voices = Voice::picks_for(locale);
            for &(voice, _, _) in Voice::MENU {
                if voice.archive().is_some_and(|pack| pack.supports(locale)) {
                    assert!(voices.contains(&voice), "{locale}: {voice:?}");
                }
            }
            check(voices, Voice::MENU);
            assert_eq!(voices.len(), 20);
            let mut unsupported = false;
            for voice in voices {
                let supported = Choices {voice, ..Default::default()}.validate_voice(locale).is_ok();
                assert!(!unsupported || !supported);
                unsupported |= !supported;
            }
        }
        let turkish = Voice::picks_for("tr-TR");
        assert_eq!(
            turkish.iter()
                .filter(|voice| Choices { voice: **voice, ..Default::default() }
                    .validate_voice("tr-TR").is_ok())
                .count(),
            16
        );
        let profiles: HashSet<_> = turkish.iter()
            .filter(|&&voice| voice != Voice::Supertonic)
            .filter_map(|v| v.style(false)).collect();
        assert_eq!(profiles, (0..10).collect());
        assert!(Mt::Riva.validate_languages(Some("tr-TR"), "en-US").is_ok());
        assert!(Mt::Riva.validate_languages(Some("fr"), "tr-TR").is_err());
        assert!(Mt::MBart.validate_languages(Some("en"), "ms-MY").is_err());
        assert!(Mt::Tri.validate_languages(Some("en"), "tr-TR").is_err());
        assert!(Mt::Tower.validate_languages(Some("tr"), "en-US").is_err());
        assert!(Mt::Hy15Small.validate_languages(Some("en"), "tr-TR").is_ok());
        assert!(Mt::Plamo.validate_languages(None, "tr-TR").is_err());
        assert!(Mt::Vox.validate_languages(Some("ja"), "tr-TR").is_ok());
        assert_eq!(Voice::PICKS.len(), 20);
        assert_eq!(Voice::PICKS.iter().filter(|v| v.pokka()).count(), 1);
        for files in [POKKA, POKKA_MINI] {
            assert!(files.iter().any(|m| m.name == "voices/ATTRIBUTION.md"));
            assert!(files.iter().all(|m| m.bytes > 0 && m.sha256.len() == 64
                && m.url.ends_with(m.name) && !m.name.contains("..")));
        }
    }

    #[test]
    fn single_m2m_entry_and_legacy_opus_routes() {
        assert_eq!(Mt::PICKS.iter().filter(|m| m.pack().0.starts_with("m2m100")).count(), 1);
        for legacy in [Mt::M2Fp32,Mt::M2Fp16,Mt::M2Q4,Mt::M2Bnb4,Mt::M2Int8,Mt::M2Uint8] {
            assert!(!Mt::PICKS.contains(&legacy));
            assert_eq!(serde_json::from_str::<Mt>(&serde_json::to_string(&legacy).unwrap()).unwrap(), legacy);
        }
        assert_eq!(Mt::PICKS.iter().filter(|m| **m == Mt::Opus || m.pair().is_some()).count(), 0);
        for &(mt, _, _) in Mt::MENU {
            if let Some(p) = mt.pair() {
                assert_eq!(Mt::Opus.route(Some(p.source), p.target), mt);
            }
        }
        assert_eq!(Mt::Opus.route(None, "en-US"), Mt::M2M);
        assert_eq!(Mt::Opus.route(Some("en-US"), "tr-TR"), Mt::M2M);
    }

    #[test]
    fn saved_models_outside_the_short_lists_still_load() {
        let raw = r#"{"asr":"Auto","mt":"OpusRuEn","voice":"V2F1"}"#;
        let c: Choices = serde_json::from_str(raw).unwrap();
        assert_eq!((c.asr, c.mt, c.voice), (Asr::Auto, Mt::OpusRuEn, Voice::V2F1));
        assert!(!Asr::PICKS.contains(&c.asr));
        assert!(!Mt::PICKS.contains(&c.mt));
        assert!(!Voice::PICKS.contains(&c.voice));
        assert!(c.validate(Some("ru-RU"), "en-US").is_ok());
        assert_eq!(serde_json::to_string(&c).unwrap(), raw);
    }

    #[test]
    #[ignore = "Downloads missing quick picks into the verified model cache"]
    fn prepare_quick_picks() {
        let mut failures = Vec::new();
        for choice in Asr::PICKS {
            if let Some(pack) = choice.archive() {
                pack.install().unwrap();
            } else if let Err(e) = model_paths(choice) {
                failures.push(format!("{choice:?} {e}"));
            } else { eprintln!("Prepared {choice:?}"); }
        }
        for model in Mt::PICKS {
            if model.python() { super::super::translation_worker::ensure_runtime(&cache_dir().unwrap()).unwrap(); }
            let (dir, files) = model.pack();
            if let Err(e) = sync_pack(dir, files) {
                failures.push(format!("{model:?} {e}"));
            } else { eprintln!("Prepared {model:?}"); }
        }
        sync_pack(VOICE_DIR, &SUPER).unwrap();
        sync_pack(QDIR, &QWEN).unwrap();
        sync_pack(QDIR_LARGE, &QWEN_LARGE).unwrap();
        for voice in Voice::PICKS.into_iter().filter(|v| v.archive().is_some() || v.pokka()) {
            sync_voice(voice).unwrap();
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn every_whisper_file_has_a_unique_download_and_label() {
        let mut names = std::collections::HashSet::new();
        for &(choice, label, _) in &Asr::MENU[1..] {
            if choice.gpu() { continue; }
            let Some(m) = choice.whisper() else { continue };
            assert!(names.insert(m.name));
            assert_eq!(name(Path::new(m.name)), label);
            assert!(m.url.ends_with(m.name) && m.sha256.len() == 64 && m.bytes > 10000000);
            assert_eq!(choice.english_only(), label.contains(" EN"));
        }
        assert_eq!(names.len(), 33);
    }

    #[test]
    fn local_choices_round_trip_independently() {
        let legacy: Choices = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy, Choices::default());
        for &(asr, _, _) in &Asr::MENU[1..] {
            for &(mt, _, _) in Mt::MENU {
                for voice in Voice::PICKS {
                    let c = Choices { asr, mt, voice };
                    let raw = serde_json::to_string(&c).unwrap();
                    assert_eq!(serde_json::from_str::<Choices>(&raw).unwrap(), c);
                    assert_eq!(asr.gpu(), matches!(asr, Asr::Qwen | Asr::QwenLarge));
                }
            }
        }
    }

    #[test]
    #[ignore = "Checks the pinned translation tokenizer download and offline reuse"]
    fn translation_download_and_reuse() {
        let cache = tempfile::tempdir().unwrap();
        let model = &MT[0];
        let path = ensure_cached(cache.path(), model, None).unwrap();
        assert!(model.matches(&path));
        let offline = Model {
            url: "https://127.0.0.1:1/",
            ..*model
        };
        assert_eq!(ensure_cached(cache.path(), &offline, None).unwrap(), path);
    }

    #[test]
    #[ignore = "downloads the production speech models"]
    fn missing_models_download_and_valid_copies_are_reused() {
        let cache = tempfile::tempdir().unwrap();
        for model in [&WHISPER, &SILERO] {
            let path = ensure_cached(cache.path(), model, None).unwrap();
            assert!(model.matches(&path));
            let offline = Model {
                url: "https://127.0.0.1:1/",
                ..*model
            };
            assert_eq!(ensure_cached(cache.path(), &offline, None).unwrap(), path);
        }
        assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 2);
    }

    #[test]
    fn optional_whisper_models_are_ranked_by_recognition_quality() {
        assert_eq!(WHISPER.name, "ggml-large-v3-turbo-q5_0.bin");
        assert_eq!(TINY.name, "ggml-tiny.bin");
        assert_eq!(SMALL_Q5.name, "ggml-small-q5_1.bin");
        assert_eq!(OPTIONAL_WHISPER[0].name, "ggml-small.bin");
    }

    #[test]
    fn bundled_vad_is_valid_and_base_precedes_tiny() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/models");
        assert!(SILERO.matches(&dir.join(SILERO.name)));
        let order=cache_order(&SMALL_Q5).map(|m|m.name);
        assert!(order.iter().position(|&n|n==BASE.name).unwrap() < order.iter().position(|&n|n==TINY.name).unwrap());
    }

    #[test]
    #[ignore = "Requires separately downloaded Whisper Base in assets/models"]
    fn bundled_models_are_valid_and_base_takes_priority_over_tiny() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/models");
        let model = cached(&[dir.clone()], &BASE).unwrap();
        let vad = find_existing(&[dir], &SILERO).unwrap();
        assert!(BASE.matches(&model));
        assert!(SILERO.matches(&vad));
    }
}

#[test]
fn automatic_hardware_tiers() {
    assert!(choose(8 * GIB, 16 * GIB, 16).0);
    assert!(!choose(2 * GIB, 16 * GIB, 16).0);
    assert_eq!(choose(0, 16 * GIB, 12).1.name, SMALL_Q5.name);
    assert_eq!(choose(0, 8 * GIB, 4).1.name, BASE.name);
    assert_eq!(choose(0, 2 * GIB, 2).1.name, TINY.name);
    assert!(
        QWEN.iter()
            .all(|m| m.sha256.len() == 64 && m.url.starts_with("https://huggingface.co/"))
    );
}
#[test]
fn damaged_model_is_not_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("asset");
    let m = Model {
        name: "asset",
        url: "",
        bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    };
    fs::write(&p, b"abd").unwrap();
    assert!(!m.matches(&p));
    fs::write(&p, b"ab").unwrap();
    assert!(!m.matches(&p));
    fs::write(&p, b"abc").unwrap();
    assert!(m.matches(&p));
}
