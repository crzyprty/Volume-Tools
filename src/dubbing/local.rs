//! Offline translation. Translation and speech sessions share one ORT environment.
use ort::{
    session::{Session, SessionInputValue},
    value::{DynValue, Tensor},
};
use std::{
    cell::RefCell,
    path::Path,
    time::{Duration, Instant},
};
use tokenizers::Tokenizer;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

use super::models::{self, Mt};
thread_local! { static MODEL: RefCell<Option<Engine>> = const { RefCell::new(None) }; }
pub(super) fn release() {
    MODEL.with(|m| m.replace(None));
}
enum Engine {
    Seq(Mt, Translator),
    Hy(Hy),
    Worker(Mt, super::translation_worker::Worker),
}
pub(super) fn prepare(model: Mt) -> std::result::Result<(), String> {
    MODEL.with(|slot| {
        let mut slot = slot.borrow_mut();
        let same = match slot.as_ref() {
            Some(Engine::Worker(current, _)) | Some(Engine::Seq(current, _)) => *current == model,
            Some(Engine::Hy(t)) => model == t.id,
            None => false,
        };
        if !same {
            *slot = None;
            let dir = models::translation_dir(model)?;
            *slot = Some(
                match model {
                    Mt::Hy | Mt::Hy7 => Hy::load(&dir, model).map(Engine::Hy),
                    mt if mt.python() => super::translation_worker::Worker::start(&dir)
                        .map(|worker| Engine::Worker(mt, worker)).map_err(Into::into),
                    mt => Translator::load(&dir, mt).map(|t| Engine::Seq(mt, t)),
                }
                .map_err(|e| format!("Local model: {e}"))?,
            );
        }
        Ok(())
    })
}
pub(super) fn translate(
    text: &str,
    src: &str,
    dst: &str,
    model: Mt,
) -> std::result::Result<String, String> {
    model.validate_languages(Some(src), dst)?;
    let model = model.route(Some(src), dst);
    if let Some(pair) = model.pair() {
        let src = src.split('-').next().unwrap_or(src);
        let dst = dst.split('-').next().unwrap_or(dst);
        if src != pair.source || dst != pair.target {
            return Err(format!(
                "This OPUS model requires {} to {}. Select M2M100 or Hy-MT3 for other languages.",
                pair.source, pair.target
            ));
        }
    }
    prepare(model)?;
    MODEL.with(|slot| {
        let mut slot = slot.borrow_mut();
        match slot.as_mut().unwrap() {
            Engine::Worker(_, worker) => {
                let result = worker.translate(text, src, dst);
                if result.is_err() { *slot = None; }
                return result;
            }
            Engine::Seq(_, t) => t.run(text, src, dst),
            Engine::Hy(t) => t.run(text, dst),
        }
        .map_err(|e| format!("Local translation: {e}"))
    })
}
pub(super) fn session(path: &Path) -> Result<Session> {
    static ENV: std::sync::OnceLock<std::result::Result<ort::environment::Environment, String>> =
        std::sync::OnceLock::new();
    let env = ENV
        .get_or_init(|| {
            let dll = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name("onnxruntime.dll");
            #[cfg(any(test, debug_assertions))]
            let dll = if dll.is_file() {
                dll
            } else {
                Path::new(env!("CARGO_MANIFEST_DIR")).join("target/inference/onnxruntime.dll")
            };
            ort::init_from(dll)
                .map_err(|e| e.to_string())?
                .with_telemetry(false)
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(String::as_str)?;
    Ok(Session::builder(env)?
        .with_intra_threads(4)
        .map_err(|e| e.to_string())?
        .with_inter_threads(1)
        .map_err(|e| e.to_string())?
        .with_intra_op_spinning(false)
        .map_err(|e| e.to_string())?
        .commit_from_file(path)?)
}
struct Translator {
    nllb: bool,
    pair: Option<&'static models::Pair>,
    tokenizer: Tokenizer,
    encoder: Session,
    decoder: Session,
}
impl Translator {
    fn load(dir: &Path, mt: Mt) -> Result<Self> {
        let session = |file: &str| session(&dir.join(file));
        // This conversion contains unreachable BPE merges whose operands are
        // absent from the released vocabulary. Preserve IDs and merge order.
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("tokenizer.json"))?)?;
        if mt.pair().is_some() {
            // These Marian exports omit the SentencePiece normalization map.
            // Use Unicode NFKC and the actual special-token index from the vocab.
            if json["normalizer"]["type"] == "Precompiled"
                && json["normalizer"]["precompiled_charsmap"].is_null()
            {
                json["normalizer"] = serde_json::json!({"type":"NFKC"});
            }
            let unk = json["model"]["vocab"]
                .as_array()
                .ok_or("Missing Marian vocabulary")?
                .iter()
                .position(|entry| entry[0] == "<unk>")
                .ok_or("Missing unknown token")?;
            json["model"]["unk_id"] = unk.into();
        }
        if mt.pair().is_none() && mt != Mt::Nllb {
            let model = &mut json["model"];
            let mut merges = model["merges"].take();
            let vocab = model["vocab"].as_object().ok_or("Missing vocabulary")?;
            merges
                .as_array_mut()
                .ok_or("Missing merges")?
                .retain(|entry| {
                    entry
                        .as_str()
                        .and_then(|s| s.split_once(' '))
                        .is_some_and(|(a, b)| {
                            vocab.contains_key(a)
                                && vocab.contains_key(b)
                                && vocab.contains_key(&format!("{a}{b}"))
                        })
                });
            model["merges"] = merges;
        }
        let files = mt.pack().1;
        Ok(Self {
            nllb: mt == Mt::Nllb,
            pair: mt.pair(),
            tokenizer: Tokenizer::from_bytes(serde_json::to_vec(&json)?)?,
            encoder: session(files.iter().find(|f| f.name.starts_with("encoder_model")).unwrap().name)?,
            decoder: session(files.iter().find(|f| f.name.starts_with("decoder_model_merged")).unwrap().name)?,
        })
    }
    fn lang(&self, code: &str) -> Result<i64> {
        if self.nllb {
            let token = super::translation_worker::language(code)
                .ok_or_else(|| format!("Unknown language: {code}"))?;
            return self.tokenizer.token_to_id(token).map(i64::from)
                .ok_or_else(|| format!("Unsupported NLLB language: {code}").into());
        }
        let code = match code.split('-').next().unwrap_or(code) {
            "nb" | "nn" => "no",
            "cmn" => "zh",
            other => other,
        };
        self.tokenizer
            .token_to_id(&format!("__{code}__"))
            .filter(|id| *id >= 128004)
            .map(i64::from)
            .ok_or_else(|| format!("Unsupported M2M100 language: {code}").into())
    }
    fn run(&mut self, text: &str, src: &str, dst: &str) -> Result<String> {
        let start = Instant::now();
        let (eos, mut ids, mut input, layers, heads, limit) = if let Some(pair) = self.pair {
            (0, Vec::new(), vec![pair.start as i64], 6, 8, pair.start)
        } else {
            (
                2,
                vec![self.lang(src)?],
                vec![2, self.lang(dst)?],
                12,
                16,
                if self.nllb { 256001 } else { 128004 },
            )
        };
        let sentence = self.tokenizer.encode(text, false)?;
        ids.extend(sentence.get_ids().iter().copied().map(i64::from));
        ids.push(eos);
        let n = ids.len();
        if n > 512 {
            return Err("Sentence too long".into());
        }
        let mask = Tensor::from_array(([1, n], vec![1i64; n]))?;
        let hidden = self.encoder.run(ort::inputs![
            "input_ids"=>Tensor::from_array(([1,n],ids))?,
            "attention_mask"=>&mask
        ])?;
        // The first pass consumes </s> and the target language. Subsequent
        // passes reuse encoder keys and append only one decoder token.
        let mut cache: Vec<(String, DynValue)> = Vec::with_capacity(48);
        let fp16 = hidden["last_hidden_state"].try_extract_tensor::<half::f16>().is_ok();
        for layer in 0..layers {
            for kind in [
                "decoder.key",
                "decoder.value",
                "encoder.key",
                "encoder.value",
            ] {
                cache.push((
                    format!("{layer}.{kind}"),
                    if fp16 {
                        Tensor::from_array(([1, heads, 0, 64], Vec::<half::f16>::new()))?.into_dyn()
                    } else {
                        Tensor::from_array(([1, heads, 0, 64], Vec::<f32>::new()))?.into_dyn()
                    },
                ));
            }
        }

        let mut tokens = Vec::new();
        for step in 0..(3 * n + 16).min(192) {
            if start.elapsed() > Duration::from_secs(10) {
                return Err("Time limit exceeded".into());
            }
            let mut args: Vec<(String, SessionInputValue)> = vec![
                ("encoder_attention_mask".into(), (&mask).into()),
                (
                    "encoder_hidden_states".into(),
                    (&hidden["last_hidden_state"]).into(),
                ),
                (
                    "input_ids".into(),
                    Tensor::from_array(([1, input.len()], input))?.into(),
                ),
                (
                    "use_cache_branch".into(),
                    Tensor::from_array(([1], vec![step > 0]))?.into(),
                ),
            ];
            for (key, value) in &cache {
                args.push((format!("past_key_values.{key}"), value.into()));
            }
            let mut out = self.decoder.run(args)?;
            let converted;
            let row = if let Ok((shape, logits)) = out["logits"].try_extract_tensor::<f32>() {
                &logits[logits.len() - shape[2] as usize..]
            } else {
                let (shape, logits) = out["logits"].try_extract_tensor::<half::f16>()?;
                converted = logits[logits.len() - shape[2] as usize..].iter()
                    .map(|v| v.to_f32()).collect::<Vec<_>>();
                &converted[..]
            };
            let mut next = eos;
            let mut best = f32::NEG_INFINITY;
            for (i, &v) in row.iter().enumerate().take(limit).skip(eos as usize) {
                if v > best {
                    best = v;
                    next = i as i64;
                }
            }
            if next == eos {
                return Ok(self.tokenizer.decode(&tokens, true)?);
            }
            tokens.push(next as u32);
            input = vec![next];
            for (key, value) in &mut cache {
                if step == 0 || key.contains("decoder") {
                    *value = out
                        .remove(format!("present.{key}"))
                        .ok_or("Missing decoder cache")?;
                }
            }
        }
        Err("Incomplete translation".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires verified M2M100 and a Turkish Windows voice"]
    fn local_translation_and_speech() {
        use super::super::{
            SynthAudio, TranslationProvider, TranslationSettings, speech, translate::translate_text,
        };
        let cfg = TranslationSettings {
            provider: TranslationProvider::Local,
            ..Default::default()
        };
        for (src, dst, text, expected) in [
            ("en", "tr", "Where is the train station?", "tren"),
            ("ru", "tr", "Я люблю музыку.", "müz"),
            ("tr", "en", "Bugün hava çok güzel.", "weather"),
        ] {
            let now = Instant::now();
            let s = translate_text(text, Some(src), dst, &cfg).unwrap();
            eprintln!("{src}->{dst} {s} {:?}", now.elapsed());
            assert!(s.to_lowercase().contains(expected));
            if dst == "tr" {
                let wav = speech::installed_voice(&s, "tr-TR", true, "+0%").unwrap();
                assert!(
                    SynthAudio::Wav(wav)
                        .decode()
                        .unwrap()
                        .0
                        .iter()
                        .any(|v| v.abs() > 0.001)
                );
            }
        }
        assert!(translate_text("hello", Some("en"), "zz", &cfg).is_err());
        release();
    }
}

// Hy-MT3 INT4. The tokenizer's chat template uses BOS, User, then Assistant.
// Keep the key/value cache for a single utterance, never across speakers.
struct Hy {
    id: Mt,
    decoder: Session,
    tokenizer: Tokenizer,
}
fn max_token<T: Copy + Into<f32>>(row: &[T]) -> Result<u32> {
    let mut best = f32::NEG_INFINITY;
    let mut token = None;
    for (i, &v) in row.iter().enumerate() {
        let value = v.into();
        if value > best {
            best = value;
            token = Some(i as u32);
        }
    }
    token.ok_or_else(|| "Invalid translation scores".into())
}

impl Hy {
    fn load(dir: &Path, id: Mt) -> Result<Self> {
        let file = if id == Mt::Hy7 { "model_q4f16.onnx" } else { "model.onnx" };
        Ok(Self {
            id,
            decoder: session(&dir.join(file))?,
            tokenizer: Tokenizer::from_file(dir.join("tokenizer.json"))?,
        })
    }
    fn run(&mut self, text: &str, dst: &str) -> Result<String> {
        let target = crate::languages::TARGET_LANGUAGES
            .iter()
            .find(|(tag, _, _)| super::source_lang_short(tag).as_deref() == Some(dst))
            .map(|(_, name, _)| *name)
            .ok_or("Unknown target language")?;
        let prompt = format!(
            "Translate the following text into {target}. Note that you should only output the translated result without any additional explanation:\n\n{text}"
        );
        let sentence = self.tokenizer.encode(prompt, false)?;
        // The two exports have different chat templates, token ranges and KV formats.
        let large = self.id == Mt::Hy7;
        let reserved = if large { 127957..128167 } else { 120000..120034 };
        if sentence.len() > 512 || sentence.get_ids().iter().any(|i| reserved.contains(i)) {
            return Err("Invalid or oversized sentence".into());
        }
        let mut ids = if large { vec![127958i64] } else { vec![120000i64, 120006] };
        ids.extend(sentence.get_ids().iter().copied().map(i64::from));
        ids.push(if large { 127962 } else { 120007 });
        let mut cache: Vec<(String, DynValue)> = Vec::with_capacity(64);
        for layer in 0..32 {
            for kind in ["key", "value"] {
                let empty = if large {
                    Tensor::from_array(([1, 8, 0, 128], Vec::<half::f16>::new()))?.into_dyn()
                } else {
                    Tensor::from_array(([1, 4, 0, 128], Vec::<f32>::new()))?.into_dyn()
                };
                cache.push((format!("{layer}.{kind}"), empty));
            }
        }
        let mut tokens = Vec::<u32>::new();
        let mut offset = 0usize;
        let start = Instant::now();
        for _ in 0..192 {
            if start.elapsed() > Duration::from_secs(10) {
                return Err("Translation timed out".into());
            }
            let n = ids.len();
            let mut args: Vec<(String, SessionInputValue)> = vec![
                (
                    "input_ids".into(),
                    Tensor::from_array(([1, n], ids))?.into(),
                ),
                (
                    "attention_mask".into(),
                    Tensor::from_array(([1, offset + n], vec![1i64; offset + n]))?.into(),
                ),
                (
                    "position_ids".into(),
                    Tensor::from_array((
                        [1, n],
                        (offset as i64..(offset + n) as i64).collect::<Vec<i64>>(),
                    ))?
                    .into(),
                ),
            ];
            offset += n;
            for (name, v) in &cache {
                args.push((format!("past_key_values.{name}"), v.into()));
            }
            let mut output = self.decoder.run(args)?;
            let token = if large {
                let (shape, logits) = output["logits"].try_extract_tensor::<half::f16>()?;
                max_token(&logits[logits.len() - shape[2] as usize..])?
            } else {
                let (shape, logits) = output["logits"].try_extract_tensor::<f32>()?;
                max_token(&logits[logits.len() - shape[2] as usize..])?
            };
            if (large && matches!(token, 127960 | 127967 | 127957))
                || (!large && matches!(token, 120020 | 120001 | 120008))
            {
                return Ok(self.tokenizer.decode(&tokens, true)?);
            }
            tokens.push(token);
            ids = vec![i64::from(token)];
            for (name, v) in &mut cache {
                *v = output
                    .remove(format!("present.{name}"))
                    .ok_or("Missing key/value cache")?;
            }
        }
        Err("Incomplete translation".into())
    }
}

#[cfg(test)]
#[test]
#[ignore = "Requires Hy-MT3 files"]
fn hy_translation() {
    verify_hy(Mt::Hy)
}

#[cfg(test)]
#[test]
#[ignore = "Requires Hy-MT3 7B files"]
fn hy7_translation() {
    verify_hy(Mt::Hy7)
}

#[cfg(test)]
fn verify_hy(id: Mt) {
    use super::{TranslationProvider, TranslationSettings, translate::translate_text};
    let mut cfg = TranslationSettings {
        provider: TranslationProvider::Local,
        ..Default::default()
    };
    cfg.local.mt = id;
    for (src, dst, text, expected) in [
        ("en", "tr", "Where is the train station?", "tren"),
        ("ru", "tr", "Я люблю музыку.", "müz"),
        ("tr", "en", "Bugün hava çok güzel.", "weather"),
    ] {
        let now = Instant::now();
        let s = translate_text(text, Some(src), dst, &cfg).unwrap();
        eprintln!("{src}->{dst} {s} {:?}", now.elapsed());
        assert!(s.to_lowercase().contains(expected));
    }
    release();
}

#[cfg(test)]
#[test]
#[ignore = "Requires cached OPUS English/German and Russian/English"]
fn opus_translation() {
    for (src, dst, input, word) in [
        ("en", "de", "Where is the train station?", "bahnhof"),
        ("ru", "en", "Где вокзал?", "station"),
    ] {
        let mt = Mt::MENU
            .iter()
            .find(|(m, _, _)| m.pair().is_some_and(|p| p.source == src && p.target == dst))
            .unwrap()
            .0;
        assert!(translate(input, src, "tr", mt).is_err());
        let r = translate(input, src, dst, mt).unwrap();
        eprintln!("{src}-{dst} {r}");
        assert!(r.to_lowercase().contains(word));
    }
}

#[cfg(test)]
#[test]
#[ignore = "Requires validated local translation files"]
fn selected_translation_smoke() {
    let id: Mt = serde_json::from_value(serde_json::Value::String(std::env::var("VT_TEST_MT").unwrap())).unwrap();
    let (dst, expected) = match id {
        Mt::Plamo | Mt::Tower => ("de", "bahnhof"),
        Mt::Tri => ("zh", "站"),
        _ => ("tr", "tren"),
    };
    let output = translate("Where is the train station?", "en", dst, id).unwrap();
    assert!(output.to_lowercase().contains(expected), "{id:?}: {output}");
    release();
}
