//! Single-pass transcription. Language detection is independent for each utterance.
use super::*;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    WhisperVadContext, WhisperVadContextParams,
};

pub(super) struct Recognizer {
    pub(super) choice: models::Asr,
    backend: Backend,
    qwen: Option<qwen::Worker>,
    next_gpu_check: Option<Instant>,
    gpu_start: Option<std::sync::mpsc::Receiver<Result<Option<qwen::Worker>, String>>>,
    cpu_name: &'static str,
    vad: WhisperVadContext,
    active: Arc<AtomicBool>,
    options: FullParams<'static, 'static>,
    last_language: Option<&'static str>,
}
enum Backend {
    Whisper(WhisperState),
    Offline(sherpa_onnx::OfflineRecognizer),
}
struct Limit<'a> {
    active: &'a AtomicBool,
    deadline: Instant,
}
unsafe extern "C" fn abort(data: *mut std::ffi::c_void) -> bool {
    // The stack value is kept alive through the synchronous full() call.
    let limit = unsafe { &*data.cast::<Limit>() };
    !limit.active.load(Ordering::Acquire) || Instant::now() >= limit.deadline
}

impl Recognizer {
    pub fn open(active: Arc<AtomicBool>) -> Result<Self, String> {
        Self::open_choice(active, models::chosen_asr())
    }
    pub(super) fn open_choice(
        active: Arc<AtomicBool>,
        choice: models::Asr,
    ) -> Result<Self, String> {
        let (model, silero) = models::model_paths(choice)?;
        let (backend, cpu_name) = if let Some(pack) = choice.archive() {
            (
                Backend::Offline(offline::recognizer(choice, &model)?),
                pack.label,
            )
        } else {
            let mut params = WhisperContextParameters::default();
            params.use_gpu(gpu::available());
            let ctx = WhisperContext::new_with_params(&model, params)
                .map_err(|e| format!("Whisper: {e}"))?;
            let state = ctx.create_state().map_err(|e| e.to_string())?;
            (Backend::Whisper(state), models::name(&model))
        };
        let mut v = WhisperVadContextParams::new();
        v.set_n_threads(1);
        v.set_use_gpu(false);
        let vad = WhisperVadContext::new(silero.to_str().ok_or("Invalid speech model path")?, v)
            .map_err(|e| format!("Silero: {e}"))?;
        let mut options = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        options.set_n_threads(
            std::thread::available_parallelism()
                .map_or(2, usize::from)
                .saturating_sub(2)
                .clamp(1, 4) as i32,
        );
        options.set_no_context(true);
        options.set_language(None);
        options.set_translate(false);
        options.set_print_progress(false);
        options.set_print_timestamps(false);
        options.set_print_realtime(false);
        options.set_single_segment(true);
        options.set_no_timestamps(true);
        options.set_suppress_nst(true);
        options.set_temperature_inc(0.);
        models::engine(cpu_name);
        let mut r = Self {
            choice,
            qwen: None,
            gpu_start: None,
            next_gpu_check: choice.gpu().then(Instant::now),
            cpu_name,
            backend,
            vad,
            active,
            options,
            last_language: None,
        };
        r.try_gpu();
        Ok(r)
    }
    fn gpu_label(&self) -> &'static str {
        if self.choice == models::Asr::QwenLarge {
            "Qwen3-ASR 1.7B · GPU"
        } else {
            "Qwen3-ASR 0.6B · GPU"
        }
    }

    fn try_gpu(&mut self) {
        // Never block the speech queue on GPU initialization or weight verification.
        if let Some(rx) = &self.gpu_start {
            let result = match rx.try_recv() {
                Ok(value) => value,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("GPU startup ended".into()),
            };
            self.gpu_start = None;
            match result {
                Ok(Some(worker)) => {
                    self.qwen = Some(worker);
                    self.next_gpu_check = None;
                    models::engine(self.gpu_label());
                }
                Ok(None) => self.next_gpu_check = Some(Instant::now() + Duration::from_secs(5)),
                Err(_) => {
                    self.next_gpu_check = None;
                    models::engine(&format!("{} · GPU fallback", self.cpu_name));
                }
            }
            return;
        }
        if self.next_gpu_check.is_none_or(|t| Instant::now() < t) {
            return;
        }
        self.next_gpu_check = None;
        let (tx, rx) = std::sync::mpsc::channel();
        let active = self.active.clone();
        let choice = self.choice;
        if std::thread::Builder::new()
            .name("dub-gpu-start".into())
            .spawn(move || {
                let _ = tx.send(qwen::Worker::open(&active, choice));
            })
            .is_ok()
        {
            self.gpu_start = Some(rx);
        }
    }
    pub fn read(
        &mut self,
        pcm: &[f32],
        selected: Option<&str>,
    ) -> Result<Option<(String, String, bool)>, String> {
        if !self.active.load(Ordering::Acquire) {
            return Ok(None);
        }
        let selected = if self.choice.english_only() {
            if selected
                .is_some_and(|s| !s.split('-').next().unwrap_or("").eq_ignore_ascii_case("en"))
            {
                return Err("English-only model. Choose a multilingual Speech model.".into());
            }
            Some("en")
        } else {
            selected
        };
        let Some(audio) = level_dubbing_speech(pcm, 16000.) else {
            return Ok(None);
        };
        self.vad
            .detect_speech(&audio)
            .map_err(|e| format!("Speech detection: {e}"))?;
        let Some(range) = speech_bounds(self.vad.probabilities(), audio.len()) else {
            return Ok(None);
        };
        let original = &pcm[range.clone()];
        let audio = &audio[range];
        self.try_gpu();
        if let Some(worker) = &self.qwen {
            match worker.read(&audio, selected, &self.active) {
                Ok(Some((text, source))) if !noise(&text) => {
                    models::engine(self.gpu_label());
                    let (gender, _) = detect_voice_pitch_gender(&audio, 16000.);
                    return Ok(Some((text, source, matches!(gender, VoiceGender::Male))));
                }
                Ok(_) => models::engine(self.cpu_name),
                Err(_) => {
                    self.qwen = None;
                    models::engine(&format!("{} · GPU fallback", self.cpu_name));
                }
            }
            if !self.active.load(Ordering::Acquire) {
                return Ok(None);
            }
        }
        let state = match &mut self.backend {
            Backend::Whisper(state) => state,
            Backend::Offline(engine) => {
                let source = selected.ok_or("Select the spoken language for this model.")?;
                if !self
                    .choice
                    .archive()
                    .is_some_and(|pack| pack.supports(source))
                {
                    return Err(format!("Unsupported spoken language: {source}"));
                }
                let stream = engine.create_stream();
                if self.choice == models::Asr::Cohere {
                    stream.set_option("language", &models::language_code(source));
                }
                // VAD benefits from fast leveling. The recognizer needs the
                // original consonant/vowel balance and context at both edges.
                let utterance = offline_utterance(original);
                stream.accept_waveform(16_000, &utterance);
                engine.decode(&stream);
                let result = stream.get_result().ok_or("Speech recognition failed")?;
                let text = result.text.trim();
                if noise(text) || !self.active.load(Ordering::Acquire) {
                    return Ok(None);
                }
                let (gender, _) = detect_voice_pitch_gender(audio, 16000.);
                return Ok(Some((
                    text.to_owned(),
                    source.to_owned(),
                    matches!(gender, VoiceGender::Male),
                )));
            }
        };
        let lang = selected
            .map(|tag| {
                let code = tag.split('-').next().unwrap_or(tag);
                whisper_rs::get_lang_id(code)
                    .and_then(whisper_rs::get_lang_str)
                    .ok_or_else(|| format!("Unsupported spoken language: {tag}"))
            })
            .transpose()?;
        if self.last_language != lang {
            self.options.set_language(lang);
            self.last_language = lang;
        }
        // Give the encoder both boundaries even when WASAPI stops at the
        // last syllable. Padding is local to inference, never to playback.
        let mut utterance = vec![0.; 1600];
        utterance.extend_from_slice(&audio);
        utterance.resize(utterance.len() + 4800, 0.);
        let mut opts = self.options.clone();
        // Bound decoder loops on short phrases while leaving room for
        // multilingual subwords in rapid speech.
        opts.set_max_tokens((16 + audio.len().div_ceil(640)).min(128) as i32);
        opts.set_audio_ctx(
            (utterance.len().div_ceil(320) + 160)
                .next_multiple_of(64)
                .clamp(512, 1500) as i32,
        );
        let mut guard = Limit {
            active: &self.active,
            deadline: Instant::now() + Duration::from_secs(10),
        };
        unsafe {
            opts.set_abort_callback(Some(abort));
            opts.set_abort_callback_user_data(std::ptr::from_mut(&mut guard).cast());
        }
        let mut text = String::new();
        // The reduced window is fast, but some decoders loop on short
        // utterances. Retry only suspect speech with the native context.
        for attempt in 0..2 {
            if attempt == 1 {
                if !self.active.load(Ordering::Acquire)
                    || guard.deadline.saturating_duration_since(Instant::now())
                        < Duration::from_millis(500)
                {
                    return Ok(None);
                }
                opts.set_audio_ctx(0);
                utterance.resize(utterance.len() + 8000, 0.);
            }
            state
                .full(opts.clone(), &utterance)
                .map_err(|e| format!("Speech recognition failed: {e}"))?;
            let mut bytes = Vec::new();
            for seg in state.as_iter() {
                if seg.no_speech_probability() <= 0.62 {
                    bytes.extend_from_slice(seg.to_bytes().map_err(|e| e.to_string())?);
                }
            }
            // A decoder segment can end inside a UTF-8 scalar.
            text = decode_segments(&bytes);
            if !noise(text.trim()) {
                break;
            }
            if attempt == 1 || (!text.trim().is_empty() && !repeated(&text)) {
                return Ok(None);
            }
        }
        let text = text.trim();
        let id = state.full_lang_id_from_state();
        let source = selected
            .or_else(|| (id >= 0).then(|| whisper_rs::get_lang_str(id)).flatten())
            .ok_or("Select the spoken language")?;
        let (gender, _) = detect_voice_pitch_gender(&audio, 16000.);
        Ok(Some((
            text.to_owned(),
            source.to_owned(),
            matches!(gender, VoiceGender::Male),
        )))
    }
}

fn noise(text: &str) -> bool {
    if !text.chars().any(char::is_alphanumeric)
        || text.contains('\u{fffd}')
        || (text.starts_with('[') && text.ends_with(']'))
        || (text.starts_with('(') && text.ends_with(')'))
    {
        return true;
    }
    repeated(text)
}

fn repeated(text: &str) -> bool {
    let words = text
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| c.is_ascii_punctuation()))
        .collect::<Vec<_>>();
    // A token limit may leave an incomplete final copy. Check complete
    // consecutive copies, including those after a non-repeated prefix.
    (1..=12.min(words.len() / 4)).any(|width| {
        words
            .windows(width * 4)
            .any(|w| w[width..] == w[..width * 3])
    })
}

#[test]
fn partial_decoder_loop_is_not_a_translation_request() {
    assert!(noise(
        "Where is the train? Where is the train? Where is the train? Where is the train? Where is"
    ));
    assert!(!noise("Is it here? Is it here?"));
}

#[test]
fn rejects_noise_but_keeps_spoken_dialogue() {
    for s in ["[Music]", "...", "stop it stop it stop it stop it"] {
        assert!(noise(s));
    }
    for s in [
        "Thank you for watching!",
        "Hayır, hayır!",
        "12.30",
        "こんにちは",
    ] {
        assert!(!noise(s));
    }
}

// At 16 kHz, add 100 ms before and 300 ms after speech for offline decoding.
fn offline_utterance(samples: &[f32]) -> Vec<f32> {
    const PRE: usize = 1600;
    const POST: usize = 4800;
    let mut utterance = vec![0.; PRE + samples.len() + POST];
    let signal = &mut utterance[PRE..PRE + samples.len()];
    let mut peak = 0.0_f32;
    for (out, &x) in signal.iter_mut().zip(samples) {
        *out = if x.is_finite() { x } else { 0. };
        peak = peak.max(out.abs());
    }
    let gain = (0.85 / peak.max(f32::MIN_POSITIVE)).min(400.);
    for x in signal {
        *x *= gain;
    }
    utterance
}

#[test]
fn offline_speech_context_preserves_syllable_levels_and_boundaries() {
    let utterance = offline_utterance(&[0.001, 0.01, f32::NAN, -0.8]);
    assert!(utterance[..1600].iter().all(|&x| x == 0.));
    assert!((utterance[1600] * 10. - utterance[1601]).abs() < 1e-6);
    assert_eq!(utterance[1602], 0.);
    assert!((utterance[1603] + 0.85).abs() < 1e-6);
    assert_eq!(utterance[1604..], [0.; 4800]);
}

// Preserve soft consonants and the full gap between words. Skip only outer noise.
fn speech_bounds(p: &[f32], len: usize) -> Option<std::ops::Range<usize>> {
    let first = p.iter().position(|&v| v > 0.28)?;
    let last = p.iter().rposition(|&v| v > 0.28)?;
    if first == last {
        return None;
    }
    if len < 25600 {
        return Some(0..len);
    }
    let start = (first * 512).saturating_sub(3200).min(len - 12000);
    let end = ((last + 1) * 512 + 4000).max(start + 12000).min(len);
    Some(start..end)
}

#[test]
fn bounds_retain_low_level_edges_and_between_word_gaps() {
    let mut p = [0.02; 100];
    p[25] = 0.7;
    assert!(speech_bounds(&p, 51200).is_none());
    p[69] = 0.9;
    assert_eq!(speech_bounds(&p, 51200), Some(9600..39840));
}

fn decode_segments(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.utf8_chunks() {
        out.push_str(chunk.valid());
        if !chunk.invalid().is_empty() {
            out.push(' ');
        }
    }
    super::unicode_text::normalize(&out)
}
#[test]
fn split_utf8_survives_every_boundary() {
    let sample = "\u{130}\u{11f}\u{15f} \u{416}\u{44f} \u{645}\u{631}\u{62d}\u{628}\u{627} \u{928}\u{94d}\u{926} \u{65e5}\u{672c}\u{8a9e} \u{d55c}\u{ad6d} \u{20000} \u{1f469}\u{200d}\u{1f4bb}";
    for i in 0..sample.len() {
        let (a, b) = sample.as_bytes().split_at(i);
        assert_eq!(decode_segments(&[a, b].concat()), sample);
    }
    assert_eq!(decode_segments(b"hello \xf0\x9f"), "hello");
    assert_eq!(
        decode_segments("I\u{307}stanbul".as_bytes()),
        "\u{130}stanbul"
    );
}

#[cfg(test)]
#[test]
#[ignore = "Requires the three multilingual ONNX packs in VT_TEST_OFFLINE_MODELS"]
fn multilingual_packs_decode_reference_speech() {
    use models::Asr;
    // Recent Cargo versions can link the test into a different directory from OUT_DIR.
    // Load the packaged runtime before the Windows loader can select the system DLL.
    let exe = std::env::current_exe().unwrap();
    if !exe.with_file_name("onnxruntime.dll").exists() {
        let dir = tempfile::tempdir().unwrap();
        let child = dir.path().join("speech-test.exe");
        std::fs::copy(&exe, &child).unwrap();
        for name in ["onnxruntime.dll", "onnxruntime_providers_shared.dll"] {
            let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/inference").join(name);
            std::fs::copy(runtime, dir.path().join(name)).unwrap();
        }
        let status = std::process::Command::new(child)
            .args(["multilingual_packs_decode_reference_speech", "--ignored", "--nocapture"])
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let reference = Asr::Cohere
        .archive().unwrap().ready().unwrap().join("test_wavs/en.wav");
    let mut reader = hound::WavReader::open(reference).unwrap();
    assert_eq!(reader.spec().sample_rate, 16_000);
    let pcm: Vec<_> = reader.samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / 32768.0)
        .collect();
    for id in [Asr::OmniLarge, Asr::ParakeetV3, Asr::Cohere] {
        eprintln!("Checking {id:?}");
        let mut engine = Recognizer::open_choice(Arc::new(AtomicBool::new(true)), id).unwrap();
        let (text, lang, _) = engine.read(&pcm, Some("en")).unwrap().expect("missing speech");
        assert_eq!(lang, "en");
        assert!(text.split_whitespace().count() >= 3, "{id:?}");
    }
}
