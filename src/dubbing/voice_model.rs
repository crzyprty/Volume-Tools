//! In-process ONNX speech synthesis with packaged Supertonic 3 voices.
use super::{local::session, models};
use ort::{session::Session, value::Tensor};
use std::{cell::RefCell, path::Path};
use unicode_normalization_alignments::UnicodeNormalization;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const RATE: usize = 44100;
const STEPS: usize = 5;
const LANGS: &str =
    "ar bg hr cs da nl en et fi fr de el hi hu id it ja ko lv lt pl pt ro ru sk sl es sv tr uk vi";
thread_local! {static ENGINE:RefCell<Option<VoiceEngine>>=const{RefCell::new(None)};}

#[derive(serde::Deserialize)]
struct Component {
    data: Vec<Vec<Vec<f32>>>,
}
#[derive(serde::Deserialize)]
struct Style {
    style_ttl: Component,
    style_dp: Component,
}
struct VoiceEngine {
    v2: bool,
    duration: Session,
    encoder: Session,
    estimator: Session,
    vocoder: Session,
    index: Vec<i64>,
    voices: Vec<Style>,
}
fn language(locale: &str) -> std::result::Result<&str, String> {
    let code = locale.split('-').next().unwrap_or_default();
    if !LANGS.split_whitespace().any(|l| l == code) {
        return Err(format!(
            "Supertonic 3 does not support {locale}. Select Windows voice."
        ));
    }
    Ok(code)
}
pub(super) fn release() {
    ENGINE.with(|cell| cell.replace(None));
}
fn load(v2: bool) -> std::result::Result<VoiceEngine, String> {
    let dir = models::voice_dir(v2)?;
    VoiceEngine::load(&dir, v2).map_err(|e| format!("Supertonic: {e}"))
}
pub(super) fn warm_up(v2: bool) {
    ENGINE.with(|slot| *slot.borrow_mut() = load(v2).ok());
}
pub(super) fn supports(locale: &str, index: usize) -> bool {
    language(locale).is_ok_and(|l| index < 10 || matches!(l, "en" | "ko" | "es" | "pt" | "fr"))
}
pub(super) fn render(
    text: &str,
    locale: &str,
    index: usize,
    speed: u32,
    cancelled: &impl Fn() -> bool,
) -> std::result::Result<Vec<f32>, String> {
    let lang = language(locale)?;
    let v2 = index >= 10;
    if v2 && !matches!(lang, "en" | "ko" | "es" | "pt" | "fr") {
        return Err("Supertonic 2 supports EN, KO, ES, PT and FR. Choose Supertonic 3 for Turkish or Russian.".into());
    }
    let index = index % 10;
    ENGINE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.as_ref().is_none_or(|v| v.v2 != v2) {
            *slot = None;
            *slot = Some(load(v2)?);
        }
        let engine = slot.as_mut().unwrap();
        let mut samples = Vec::new();
        for chunk in super::speech::split_tts_chunks(text, 170) {
            if cancelled() {
                return Err("Speech request expired".into());
            }
            let part = engine
                .run(&chunk, lang, index, speed, cancelled)
                .map_err(|e| format!("Supertonic: {e}"))?;
            samples.extend(part);
        }
        Ok(samples)
    })
}

impl VoiceEngine {
    fn load(dir: &Path, v2: bool) -> Result<Self> {
        let style = |file: &str| -> Result<Style> {
            Ok(serde_json::from_slice(&std::fs::read(dir.join(file))?)?)
        };
        Ok(Self {
            v2,
            duration: session(&dir.join("duration_predictor.onnx"))?,
            encoder: session(&dir.join("text_encoder.onnx"))?,
            estimator: session(&dir.join("vector_estimator.onnx"))?,
            vocoder: session(&dir.join("vocoder.onnx"))?,
            index: serde_json::from_slice(&std::fs::read(dir.join("unicode_indexer.json"))?)?,
            voices: ["F1", "F2", "F3", "F4", "F5", "M1", "M2", "M3", "M4", "M5"]
                .iter()
                .map(|id| style(&format!("{id}.json")))
                .collect::<Result<_>>()?,
        })
    }
    fn run(
        &mut self,
        text: &str,
        lang: &str,
        index: usize,
        speed: u32,
        cancelled: &impl Fn() -> bool,
    ) -> Result<Vec<f32>> {
        let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.ends_with(['.', '!', '?', '。', '！', '？']) {
            text.push('.');
        }
        let ids: Vec<i64> = format!("<{lang}>{text}</{lang}>")
            .nfkd()
            // Unknown punctuation or emoji must never become a negative ONNX index.
            // Keep the original transcript intact and substitute only for synthesis.
            .map(|(c, _)| {
                self.index
                    .get(c as usize)
                    .copied()
                    .filter(|&id| id >= 0)
                    .unwrap_or(self.index[32])
            })
            .collect();
        let n = ids.len();
        let ids = Tensor::from_array(([1, n], ids))?;
        let mask = Tensor::from_array(([1, 1, n], vec![1f32; n]))?;
        let style = &self.voices[index];
        let flatten = |c: &Component| {
            c.data
                .iter()
                .flatten()
                .flatten()
                .copied()
                .collect::<Vec<f32>>()
        };
        let dp = Tensor::from_array(([1, 8, 16], flatten(&style.style_dp)))?;
        let ttl = Tensor::from_array(([1, 50, 256], flatten(&style.style_ttl)))?;
        let duration = self
            .duration
            .run(ort::inputs!["text_ids"=>&ids,"style_dp"=>dp,"text_mask"=>&mask])?;
        let seconds = duration["duration"].try_extract_tensor::<f32>()?.1[0] * 100.
            / speed.clamp(50, 200) as f32;
        if !(0.05..=35.).contains(&seconds) {
            return Err("Invalid voice duration".into());
        }
        let frames = (seconds * RATE as f32) as usize;
        let len = frames.div_ceil(512 * 6);
        let emb = self
            .encoder
            .run(ort::inputs!["text_ids"=>ids,"style_ttl"=>&ttl,"text_mask"=>&mask])?;
        // Keep the same synthesized fixture between recognition test runs.
        use rand::Rng;
        #[cfg(test)]
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
        #[cfg(not(test))]
        let mut rng = rand::thread_rng();
        let noise: Vec<f32> = (0..144 * len)
            .map(|_| {
                let r = (-2. * rng.r#gen::<f32>().max(1e-7).ln()).sqrt();
                r * (std::f32::consts::TAU * rng.r#gen::<f32>()).cos()
            })
            .collect();
        let mut x = Tensor::from_array(([1, 144, len], noise))?.into_dyn();
        let latent_mask = Tensor::from_array(([1, 1, len], vec![1f32; len]))?;
        let steps = Tensor::from_array(([1], vec![STEPS as f32]))?;
        for step in 0..STEPS {
            if cancelled() {
                return Err("Speech expired".into());
            }
            let mut out = self.estimator.run(ort::inputs![
              "noisy_latent"=>&x,"text_emb"=>&emb["text_emb"],"style_ttl"=>&ttl,
              "latent_mask"=>&latent_mask,"text_mask"=>&mask,
              "current_step"=>Tensor::from_array(([1],vec![step as f32]))?,"total_step"=>&steps
            ])?;
            x = out
                .remove("denoised_latent")
                .ok_or("Voice estimator failed")?;
        }
        let result = self.vocoder.run(ort::inputs!["latent"=>x])?;
        let pcm = result["wav_tts"].try_extract_tensor::<f32>()?.1;
        let mut output = pcm[..frames.min(pcm.len())].to_vec();
        super::apply_dubbing_output_dynamics(&mut output, 1., 0.97);
        Ok(output)
    }
}

#[cfg(test)]
#[test]
fn supported_voice_languages() {
    for code in ["tr-TR", "ru-RU", "en-US"] {
        assert!(language(code).is_ok());
    }
    assert!(language("zz").is_err());
}
#[cfg(test)]
#[test]
#[ignore = "Requires verified Supertonic 3 files"]
fn supertonic_local_voices() {
    for (text, tag, male) in [
        ("Merhaba, bugün hava çok güzel.", "tr-TR", false),
        ("Мне нравится музыка.", "ru-RU", true),
    ] {
        let now = std::time::Instant::now();
        let pcm = render(text, tag, if male { 5 } else { 0 }, 100, &|| false).unwrap();
        let energy = pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32;
        eprintln!(
            "{tag} {} frames, RMS {}, {:?}",
            pcm.len(),
            energy.sqrt(),
            now.elapsed()
        );
        assert!(
            pcm.len() > RATE / 2 && energy.sqrt() > 0.004 && pcm.iter().all(|v| v.abs() <= 0.97)
        );
    }
    release();
}

#[cfg(test)]
#[test]
#[ignore = "Requires verified Supertonic files"]
fn all_voice_styles_render() {
    for i in 0..10 {
        let pcm = render("The next train leaves at ten. Please check the platform.", "en-US", i, 100, &|| false).unwrap();
        assert!(pcm.len() > RATE / 3 && pcm.iter().any(|s| s.abs() > 0.01));
        if let Some(dir) = std::env::var_os("VT_VOICE_SAMPLES") {
            let label = format!("{}{}.wav", if i < 5 { "F" } else { "M" }, i % 5 + 1);
            let mut writer = hound::WavWriter::create(Path::new(&dir).join(label), hound::WavSpec {
                channels: 1, sample_rate: RATE as u32, bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            }).unwrap();
            for sample in pcm {
                writer.write_sample((sample.clamp(-1., 1.) * i16::MAX as f32) as i16).unwrap();
            }
            writer.finalize().unwrap();
        }
        let tr = render("Merhaba, nasılsın?", "tr-TR", i, 118, &|| false).unwrap();
        assert!(tr.len() > RATE / 3 && tr.iter().any(|s| s.abs() > 0.01));
    }
    release();
}

#[cfg(test)]
#[test]
#[ignore = "Requires Supertonic 2 files"]
fn all_v2_styles_render() {
    assert!(render("Merhaba", "tr-TR", 10, 100, &|| false).is_err());
    for i in 10..20 {
        let pcm = render("Welcome to the studio.", "en-US", i, 100, &|| false).unwrap();
        assert!(pcm.len() > RATE / 3 && pcm.iter().any(|v| v.abs() > 0.01));
    }
    release();
}
