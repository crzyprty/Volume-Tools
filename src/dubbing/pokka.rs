//! Native CPU synthesis. Only pinned studio presets are used.
use super::models::{self, Voice};
use pokka_core::{GenParams, PokkaFrontend, PokkaModel};
use std::{cell::RefCell, path::Path};

struct Engine {
    voice: Voice,
    model: PokkaModel,
    frontend: PokkaFrontend,
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

pub(super) fn release() {
    ENGINE.with(|slot| slot.replace(None));
}

fn language(voice: Voice, locale: &str) -> Result<&str, String> {
    // Japanese requires a separate reading frontend, unavailable in the native build.
    let lang = match locale.split('-').next().unwrap_or("") {
        "cmn" => "zh",
        other => other,
    };
    let shared = "en fr de es it pt ru ar zh ko hi cs uk fa";
    let extra = "tr id pl nl vi yue sv ur th bn";
    if shared.split_whitespace().any(|x| x == lang)
        || (voice == Voice::Pokka && extra.split_whitespace().any(|x| x == lang))
    {
        Ok(lang)
    } else {
        Err(format!(
            "{voice:?} does not support {locale}. Choose another voice."
        ))
    }
}

pub(super) fn validate(voice: Voice, locale: &str) -> Result<(), String> {
    language(voice, locale).map(|_| ())
}

impl Engine {
    fn load(voice: Voice, path: &Path) -> Result<Self, String> {
        Ok(Self {
            voice,
            frontend: PokkaFrontend::from_bundle_dir(path)?,
            model: PokkaModel::from_dir(path, true)?,
        })
    }

    fn speak(
        &self,
        lang: &str,
        locale: &str,
        text: &str,
        male: bool,
        cancelled: &impl Fn() -> bool,
    ) -> Result<Vec<f32>, String> {
        let preset = match (lang, male) {
            ("en", true) if locale == "en-GB" => "en-gb-m",
            ("en", false) if locale == "en-GB" => "en-gb-f",
            ("en", true) => "en-us-m",
            ("en", false) => "en-us-f",
            ("es", true) => "es-m",
            ("hi", true) => "hi-m",
            ("ru", false) => "ru-f",
            ("ko", false) => "ko-f",
            _ => lang,
        };
        let (frames, speaker) = self.model.resolve_voice(preset, None)?;
        let variety = (lang == "en").then_some(if locale == "en-GB" { "en-GB" } else { "en-US" });
        let mut audio = Vec::new();
        for (part, _) in self.frontend.split_text_for_tts(text, lang, variety, 150) {
            if cancelled() {
                return Err("Stopped".into());
            }
            let tokens = self.frontend.encode(lang, &part, variety);
            if tokens.len() < 2 {
                continue;
            }
            let mut chunk = Vec::new();
            // Some short utterances restart after a long quiet tail. Never
            // apply this guard across sentence boundaries or longer passages.
            let short = part.chars().count() <= 64
                && !part
                    .trim_end_matches(['.', '?', '!', '。'])
                    .contains(['.', '?', '!', '。', ';', ':']);
            let mut quiet = 0;
            let mut spoken = 0;
            self.model.stream_until(
                &tokens,
                speaker,
                frames,
                &GenParams::default(),
                None,
                |pcm| {
                    if short {
                        for frame in pcm.chunks(480) {
                            chunk.extend_from_slice(frame);
                            if frame.iter().any(|x| x.abs() >= 0.008) {
                                spoken += frame.len();
                                quiet = 0;
                            } else {
                                quiet += frame.len();
                            }
                            if spoken >= 12000 && quiet >= 33600 {
                                return false;
                            }
                        }
                    } else {
                        chunk.extend_from_slice(pcm);
                    }
                    !cancelled()
                },
            );
            if cancelled() {
                return Err("Stopped".into());
            }
            let mut trimmed = pokka_core::trim_chunk_silence(&chunk);
            pokka_core::apply_edge_fade(&mut trimmed, 120);
            if !audio.is_empty() {
                audio.extend([0.; 1200]);
            }
            audio.extend(trimmed);
        }
        if audio.is_empty() || audio.iter().any(|v| !v.is_finite()) {
            return Err("Pokka returned invalid audio".into());
        }
        Ok(audio)
    }
}

pub(super) fn render(
    voice: Voice,
    locale: &str,
    text: &str,
    male: bool,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<f32>, String> {
    let lang = language(voice, locale)?;
    ENGINE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_none_or(|e| e.voice != voice) {
            *slot = None;
            *slot = Some(Engine::load(voice, &models::pokka_dir(voice)?)?);
        }
        slot.as_ref()
            .unwrap()
            .speak(lang, locale, text, male, cancelled)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_presets_are_specific_to_each_package() {
        assert!(validate(Voice::Pokka, "tr-TR").is_ok());
        assert!(validate(Voice::PokkaMini, "tr-TR").is_err());
        assert!(validate(Voice::PokkaMini, "cmn-CN").is_ok());
        assert!(validate(Voice::Pokka, "ja-JP").is_err());
    }

    #[test]
    #[ignore = "Requires verified Pokka test bundles"]
    fn pokka_native_speech() {
        for voice in [Voice::PokkaMini, Voice::Pokka] {
            let dir = models::pokka_dir(voice).unwrap();
            let engine = Engine::load(voice, &dir).unwrap();
            for (locale, text) in [
                ("en-US", "The next train leaves in five minutes."),
                ("de-DE", "Der nächste Zug fährt in fünf Minuten ab."),
                ("fr-FR", "Le prochain train part dans cinq minutes."),
                ("tr-TR", "Bir sonraki tren beş dakika sonra kalkıyor."),
            ] {
                if voice == Voice::PokkaMini && locale == "tr-TR" {
                    continue;
                }
                let lang = language(voice, locale).unwrap();
                let pcm = engine.speak(lang, locale, text, false, &|| false).unwrap();
                assert!((12000..96000).contains(&pcm.len()) && pcm.iter().any(|x| x.abs() > 0.01));
                eprintln!("{voice:?} {lang} {} samples", pcm.len());
            }
        }
    }
}
