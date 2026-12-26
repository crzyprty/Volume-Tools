//! CPU models running in-process. Resolve only the selected, verified package.
use super::models::{Asr, Voice, phonemizer};
use sherpa_onnx::{
    GenerationConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineTts, OfflineTtsConfig,
};
use std::{cell::RefCell, path::Path};

pub(super) fn recognizer(choice: Asr, dir: &Path) -> Result<OfflineRecognizer, String> {
    let pack = choice.archive().ok_or("Missing speech package")?;
    let mut config = OfflineRecognizerConfig::default();
    let model = &mut config.model_config;
    model.num_threads = 3;
    model.provider = Some("cpu".into());
    let path = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
    model.tokens = path("tokens.txt");
    let file = path(pack.file);
    match choice {
        Asr::Omni | Asr::OmniLarge => model.omnilingual.model = file,
        Asr::ParakeetV3 => {
            model.transducer.encoder = file;
            model.transducer.decoder = path("decoder.int8.onnx");
            model.transducer.joiner = path("joiner.int8.onnx");
            model.model_type = Some("nemo_transducer".into());
        }
        Asr::Cohere => {
            model.cohere_transcribe.encoder = file;
            model.cohere_transcribe.decoder = path("decoder.int8.onnx");
            model.cohere_transcribe.use_punct = true;
            model.cohere_transcribe.use_itn = true;
        }
        Asr::Sense => {
            model.sense_voice.model = file;
            model.sense_voice.language = Some("auto".into());
        }
        Asr::Moonshine => {
            model.moonshine.encoder = file;
            model.moonshine.merged_decoder = path("decoder_model_merged.ort");
        }
        Asr::Parakeet | Asr::FastConformer | Asr::Citrinet => model.nemo_ctc.model = file,
        Asr::Zipformer => model.zipformer_ctc.model = file,
        Asr::Dolphin => model.dolphin.model = file,
        _ => return Err("Unknown speech model".into()),
    }
    OfflineRecognizer::create(&config).ok_or_else(|| format!("Could not load {}", pack.label))
}

thread_local! {
    static SYNTH:RefCell<Option<(Voice, OfflineTts)>>=const{RefCell::new(None)};
}

pub(super) fn release() {
    SYNTH.with(|s| s.replace(None));
}

pub(super) fn render(
    voice: Voice,
    locale: &str,
    text: &str,
    speed: u32,
) -> Result<(Vec<f32>, u32, usize), String> {
    let pack = voice.archive().ok_or("Missing voice package")?;
    if !pack.supports(locale) || text.contains('\0') {
        return Err(format!("Invalid input for {}", pack.label));
    }
    let dir = pack.ready()?;
    let phonemes = phonemizer::phonemes(voice, &dir, text)?;
    SYNTH.with(|slot| {
        let mut cached = slot.borrow_mut();
        if cached.as_ref().is_none_or(|(id, _)| *id != voice) {
            let path = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
            let mut cfg = OfflineTtsConfig::default();
            cfg.model.num_threads = 2;
            cfg.model.provider = Some("cpu".into());
            cfg.model.vits.model = path(pack.file);
            cfg.model.vits.tokens = path("tokens.txt");
            cfg.max_num_sentences = 1;
            *cached = None;
            let engine =
                OfflineTts::create(&cfg).ok_or_else(|| format!("Could not load {}", pack.label))?;
            *cached = Some((voice, engine));
        }
        let config = GenerationConfig {
            speed: speed as f32 / 100.,
            phoneme_codepoints: Some(phonemes),
            ..Default::default()
        };
        let audio = cached
            .as_ref()
            .unwrap()
            .1
            .generate_with_config("", &config, None::<fn(&[f32], f32) -> bool>)
            .ok_or("Piper synthesis failed")?;
        if audio.sample_rate() <= 0
            || audio.samples().is_empty()
            || audio.samples().iter().any(|x| !x.is_finite())
        {
            return Err("Invalid Piper audio".into());
        }
        Ok((audio.samples().to_vec(), audio.sample_rate() as u32, 1))
    })
}
