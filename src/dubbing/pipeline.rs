//! One ordered pipeline per session. Listen once across playback devices, excluding our own rendering and speech.
use super::input::{Converter, Utterances};
use super::recognition::Recognizer;
use super::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};

#[derive(Clone)]
struct Route {
    revision: usize,
    source: Option<String>,
    locale: String,
    target: String,
    mode: VoiceMode,
}

impl Route {
    fn load(revision: usize) -> Self {
        let locale = target_locale();
        Self {
            revision,
            source: get_source_lang().or_else(models::preferred_source),
            target: source_lang_short(&locale).unwrap(),
            locale,
            mode: get_voice_mode(),
        }
    }
    fn valid(&self) -> bool {
        self.revision == SETTINGS_REVISION.load(Ordering::Acquire)
    }
}
struct Job<T> {
    end: Instant,
    route: Route,
    data: T,
}
impl<T> Job<T> {
    fn next<U>(self, data: U) -> Job<U> {
        Job {
            end: self.end,
            route: self.route,
            data,
        }
    }
    fn current(&self) -> bool {
        self.route.valid() && self.end.elapsed() < Duration::from_secs(15)
    }
}
struct Line {
    heard: String,
    source: String,
    male: bool,
}
struct Translation {
    local: Option<models::Voice>,
    line: Line,
    text: String,
}
struct Audio {
    pcm: Vec<f32>,
    rate: u32,
    channels: usize,
}

fn open_input() -> Result<volume_tools_router::ApplicationAudioCapture, String> {
    let input = volume_tools_router::ApplicationAudioCapture::open()?;
    if !input.is_self_isolated() {
        return Err(
            "Windows cannot isolate Dub playback. Use a supported virtual output or Windows 11."
                .into(),
        );
    }
    Ok(input)
}

fn fold_stereo(samples: &mut Vec<f32>) {
    // Avoid losing inverted stereo recordings to phase cancellation.
    let (sum, power) = samples.chunks_exact(2).fold((0., 0.), |(sum, power), f| {
        (
            sum + (f[0] + f[1]).powi(2),
            power + f[0] * f[0] + f[1] * f[1],
        )
    });
    let inverted = sum < power * 0.06;
    for i in 0..samples.len() / 2 {
        samples[i] = if inverted {
            samples[2 * i]
        } else {
            (samples[2 * i] + samples[2 * i + 1]) * 0.5
        };
    }
    samples.truncate(samples.len() / 2);
}

fn capture(active: &AtomicBool, done: &AtomicBool, sender: SyncSender<Job<Vec<f32>>>) {
    let mut waiting = None;
    let mut buffer = Vec::new();
    let mut mono = Vec::new();
    let running = || active.load(Ordering::Acquire) && !done.load(Ordering::Acquire);
    while running() {
        let mut tap = match open_input() {
            Ok(tap) => tap,
            Err(error) => {
                let since = waiting.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_secs(3) {
                    write_status("Waiting for audio input", "", "", "", Some(&error));
                    *since = Instant::now();
                }
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
        };
        waiting = None;
        write_status("Listening...", "", "Auto", "", None);
        let mut convert = Converter::new(48_000);
        let mut chunks = Utterances::live();
        let mut last = None;
        let mut route = Route::load(SETTINGS_REVISION.load(Ordering::Acquire));
        while running() {
            tap.wait_for_audio(20);
            if tap.read_stereo(&mut buffer).is_err() {
                break;
            }
            let revision = SETTINGS_REVISION.load(Ordering::Acquire);
            if route.revision != revision {
                chunks = Utterances::live();
                route = Route::load(revision);
                convert = Converter::new(48_000);
                last = None;
                continue;
            }
            let offer = |data| {
                // Capture must never block the real-time router.
                if let Err(std::sync::mpsc::TrySendError::Full(_)) = sender.try_send(Job {
                    end: Instant::now(),
                    route: route.clone(),
                    data,
                }) {
                    write_status(
                        "Catching up...",
                        "",
                        "",
                        "",
                        Some("Recognition is behind live audio. A phrase was skipped."),
                    );
                }
            };
            if buffer.is_empty() {
                if last.is_some_and(|time: Instant| time.elapsed() >= Duration::from_millis(360)) {
                    if let Some(data) = chunks.finish() {
                        offer(data);
                    }
                    last = None;
                }
                continue;
            }
            last = Some(Instant::now());
            fold_stereo(&mut buffer);
            convert.push(&buffer, &mut mono);
            chunks.push(&mono, offer);
        }
    }
}

fn receive<T>(rx: &Receiver<Job<T>>, active: &AtomicBool) -> Option<Job<T>> {
    while active.load(Ordering::Acquire) {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(job) if job.current() && active.load(Ordering::Acquire) => return Some(job),
            Ok(_) | Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    None
}

fn recognize(
    rx: Receiver<Job<Vec<f32>>>,
    tx: SyncSender<Job<Line>>,
    active: &Arc<AtomicBool>,
    once: bool,
) {
    if !active.load(Ordering::Acquire) {
        return;
    }
    let mut recognizer = match Recognizer::open(active.clone()) {
        Ok(r) => r,
        Err(e) => {
            write_status("Model error", "", "", "", Some(&e));
            return;
        }
    };
    let mut previous = None;
    while let Some(job) = receive(&rx, active) {
        if previous != Some(job.route.revision) {
            let settings = get_translation_settings();
            if settings.provider == TranslationProvider::Local
                && let Err(e) = resolve_local_languages(
                    &settings,
                    job.route.source.as_deref(),
                    &job.route.locale,
                )
            {
                write_status("Language error", "", "", "", Some(&e));
                continue;
            }
            if models::chosen_asr() != recognizer.choice {
                match Recognizer::open(active.clone()) {
                    Ok(next) => recognizer = next,
                    Err(e) => {
                        write_status("Model error", "", "", "", Some(&e));
                        continue;
                    }
                }
            }
            previous = Some(job.route.revision);
        }
        if !job.current() {
            continue;
        }
        write_status("Recognizing...", "", "", "", None);
        match recognizer.read(&job.data, job.route.source.as_deref()) {
            Ok(Some((heard, source, male))) => {
                let heard = unicode_text::normalize(&heard);
                let male = job.route.mode.resolve_male(male);
                if tx
                    .send(job.next(Line {
                        heard,
                        source,
                        male,
                    }))
                    .is_err()
                    || once
                {
                    break;
                }
            }
            Ok(None) => write_status("Listening...", "", "", "", None),
            Err(e) => write_status("Recognition error", "", "", "", Some(&e)),
        }
    }
}

fn translate_lines(rx: Receiver<Job<Line>>, tx: SyncSender<Job<Translation>>, active: &AtomicBool) {
    let mut last = None;
    let mut cfg = get_translation_settings();
    if active.load(Ordering::Acquire) && cfg.provider == TranslationProvider::Local {
        let _ = super::local::prepare(cfg.local.mt.saved_route());
    }
    while let Some(job) = receive(&rx, active) {
        if last != Some(job.route.revision) {
            cfg = get_translation_settings();
            cfg.local.mt = cfg.local.mt.route(job.route.source.as_deref(), &job.route.locale);
            if cfg.provider != TranslationProvider::Local {
                super::local::release();
            }
            last = Some(job.route.revision);
        }
        if !job.route.valid() {
            continue;
        }
        let line = &job.data;
        let gender = if line.male { "Male" } else { "Female" };
        write_status("Translating...", &line.heard, gender, "", None);
        let result = if cfg.provider == TranslationProvider::Local {
            resolve_local_languages(&cfg, Some(&line.source), &job.route.locale).and_then(
                |(src, dst)| translate::translate_text(&line.heard, Some(&src), &dst, &cfg),
            )
        } else {
            translate::translate_text(&line.heard, Some(&line.source), &job.route.target, &cfg)
        };
        if !job.current() || !active.load(Ordering::Acquire) {
            continue;
        }
        match result {
            Ok(text) => {
                let text = unicode_text::normalize(&text);
                write_status("Preparing voice...", &line.heard, gender, &text, None);
                let Job {
                    route,
                    end,
                    data: line,
                } = job;
                if tx
                    .send(Job {
                        route,
                        end,
                        data: Translation {
                            line,
                            text,
                            local: (cfg.provider == TranslationProvider::Local)
                                .then_some(cfg.local.voice),
                        },
                    })
                    .is_err()
                {
                    break;
                }
            }
            Err(e) => write_status("Translation error", &line.heard, gender, "", Some(&e)),
        }
    }
}

fn synthesize(
    text: &str,
    locale: &str,
    male: bool,
    speed: u32,
    local: Option<models::Voice>,
    cancelled: impl Fn() -> bool,
) -> Result<Audio, String> {
    let rate = if speed == 0 {
        100
    } else {
        speed.clamp(50, 200)
    };
    if local.is_none_or(|voice| voice.archive().is_none()) {
        offline::release();
    }
    if !local.is_some_and(|voice| voice.pokka()) {
        super::pokka::release();
    }
    let (pcm, rate, channels) = if let Some(voice) = local.filter(|v| v.pokka()) {
        voice_model::release();
        let samples = super::pokka::render(voice, locale, text, male, &cancelled)?;
        let pcm = if rate == 100 { samples } else {
            speech::wsola_time_scale(&samples, 24000, 1, rate as f32 / 100.)
        };
        (pcm, 24000, 1)
    } else if let Some(voice) = local.filter(|v| v.archive().is_some()) {
        voice_model::release();
        if cancelled() {
            return Err("Stopped".into());
        }
        offline::render(voice, locale, text, rate)?
    } else if let Some(index) = local.and_then(|v| v.style(male)) {
        if !voice_model::supports(locale, index) {
            return Err(format!("Selected voice does not support {locale}. Choose another voice."));
        }
        (
            voice_model::render(text, locale, index, rate, &cancelled)?,
            44100,
            1,
        )
    } else {
        voice_model::release();
        let wav = speech::request_voice(
            text,
            locale,
            male,
            &format!("{:+}%", rate as i32 - 100),
            local.is_some(),
            cancelled,
        )?;
        SynthAudio::Wav(wav).decode()?
    };
    if !pcm.iter().any(|v| v.abs() > 0.001) {
        return Err(format!("Silent voice for {locale}"));
    }
    Ok(Audio {
        pcm: trim_pcm_silence(&pcm, channels, rate),
        rate,
        channels,
    })
}
fn live_speed(requested: u32, lag: Duration) -> u32 {
    if requested != 0 {
        return requested.clamp(50, 200);
    }
    let extra = lag.as_millis().saturating_sub(1100) / 140;
    100 + extra.min(28) as u32
}

fn voices(rx: Receiver<Job<Translation>>, tx: SyncSender<Job<Audio>>, active: &AtomicBool) {
    let cfg = get_translation_settings();
    if active.load(Ordering::Acquire)
        && cfg.provider == TranslationProvider::Local
        && cfg.local.voice.style(false).is_some()
    {
        voice_model::warm_up(cfg.local.voice.v2());
    }
    let mut ready_at = Instant::now();
    while let Some(job) = receive(&rx, active) {
        let lag = ready_at
            .max(Instant::now())
            .saturating_duration_since(job.end);
        let res = synthesize(
            &job.data.text,
            &job.route.locale,
            job.data.line.male,
            live_speed(get_speech_speed_percent(), lag),
            job.data.local,
            || !active.load(Ordering::Acquire) || !job.current(),
        );
        if !job.current() {
            continue;
        }
        match res {
            Ok(audio) => {
                let duration = Duration::from_secs_f64(
                    audio.pcm.len() as f64 / (audio.rate as f64 * audio.channels as f64),
                );
                ready_at = ready_at.max(Instant::now()) + duration;
                if tx.send(job.next(audio)).is_err() {
                    break;
                }
            }
            Err(e) => write_status("Voice error", "", "", "", Some(&e)),
        }
    }
}

fn play(rx: Receiver<Job<Audio>>, active: &AtomicBool) {
    while let Some(job) = receive(&rx, active) {
        let a = &job.data;
        write_status("Speaking...", "", "", "", None);
        let result = play_pcm_wasapi_cancellable(&a.pcm, a.rate, a.channels, || {
            !active.load(Ordering::Acquire) || !job.route.valid()
        });
        match result {
            Ok(()) => write_status("Listening...", "", "", "", None),
            Err(e) => write_status("Playback error", "", "", "", Some(&e)),
        }
    }
}

pub fn start_pure_rust_dubbing_engine(
    active: Arc<AtomicBool>,
    on_finished: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    std::thread::Builder::new()
        .name("volume-tools-dub".into())
        .spawn(move || {
            if std::panic::catch_unwind(|| run_pure_rust_dubbing_loop(active.clone(), false))
                .is_err()
            {
                write_status(
                    "Dubbing stopped",
                    "",
                    "",
                    "",
                    Some("Restart Dubbing to retry."),
                );
            }
            on_finished();
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn run_pure_rust_dubbing_loop(active: Arc<AtomicBool>, once: bool) {
    bind_status_session(&active);
    let (raw, rx) = sync_channel(8);
    let (lines, lr) = sync_channel(4);
    let (words, wr) = sync_channel(2);
    let (audio, ar) = sync_channel(1);
    let done = AtomicBool::new(false);
    fn worker(active: &Arc<AtomicBool>, process: impl FnOnce()) {
        bind_status_session(active);
        let _com = crate::audio::ComMtaGuard::enter();
        process();
    }
    struct Finished<'a>(&'a AtomicBool);
    impl Drop for Finished<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _finished = Finished(&done);
            worker(&active, || recognize(rx, lines, &active, once))
        });
        scope.spawn(|| worker(&active, || translate_lines(lr, words, &active)));
        scope.spawn(|| worker(&active, || voices(wr, audio, &active)));
        scope.spawn(|| worker(&active, || play(ar, &active)));
        capture(&active, &done, raw);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires Windows process loopback"]
    fn isolated_windows_capture_opens() {
        let input = open_input().unwrap();
        assert!(input.is_process_loopback() && input.is_self_isolated());
    }
    #[test]
    fn downmix_preserves_dialogue() {
        for (mut stereo, expected) in [
            (vec![0.5, -0.5, -0.2, 0.2], vec![0.5, -0.2]),
            (vec![0., 0.6, 0.2, 0.2], vec![0.3, 0.2]),
        ] {
            fold_stereo(&mut stereo);
            assert_eq!(stereo, expected);
        }
    }
    #[test]
    #[ignore = "Requires local speech models"]
    fn russian_dialogue() {
        let voice = Some(models::Voice::Supertonic);
        let source = synthesize("Привет, как дела?", "ru-RU", false, 100, voice, || false).unwrap();
        let mut converter = Converter::new(source.rate);
        let mut phrases = Utterances::live();
        let mut buf = vec![];
        let mut chunks = vec![];
        for packet in source.pcm.chunks(239) {
            let mut stereo: Vec<_> = packet.iter().flat_map(|x| [x * 0.03, -x * 0.03]).collect();
            fold_stereo(&mut stereo);
            converter.push(&stereo, &mut buf);
            phrases.push(&buf, |p| chunks.push(p));
        }
        chunks.extend(phrases.finish());
        let mut recognizer =
            Recognizer::open_choice(Arc::new(AtomicBool::new(true)), models::Asr::BaseQ8).unwrap();
        let (heard, lang, _) = recognizer.read(&chunks[0], Some("ru")).unwrap().unwrap();
        super::super::local::prepare(models::Mt::Hy).unwrap();
        let text = super::super::local::translate(&heard, &lang, "tr", models::Mt::Hy).unwrap();
        eprintln!("{heard} -> {text}");
        let output = synthesize(&text, "tr-TR", true, 100, voice, || false).unwrap();
        assert!(
            output.pcm.len() > 8000
                && (text.to_lowercase().contains("merhaba")
                    || text.to_lowercase().contains("nasıl"))
        );
    }
    #[test]
    #[ignore = "Requires cached Tiny Q5, Base Q8, Hy-MT3 and Supertonic"]
    fn offline_dialogue() {
        let voice = Some(models::Voice::Supertonic);
        let source = synthesize(
            "Where is the train station?",
            "en-US",
            false,
            100,
            voice,
            || false,
        )
        .unwrap();
        let mut buf = Vec::new();
        let mut converter = Converter::new(source.rate);
        let mut phrases = Utterances::default();
        let mut chunks = Vec::new();
        for packet in source.pcm.chunks(239) {
            converter.push(packet, &mut buf);
            for s in &mut buf {
                *s *= 0.02;
            }
            phrases.push(&buf, |p| chunks.push(p));
        }
        chunks.extend(phrases.finish());
        assert_eq!(chunks.len(), 1);
        super::super::local::prepare(models::Mt::Hy).unwrap();
        for choice in [models::Asr::TinyQ5, models::Asr::BaseQ8] {
            let mut recognizer =
                Recognizer::open_choice(Arc::new(AtomicBool::new(true)), choice).unwrap();
            let start = Instant::now();
            let (heard, lang, _) = recognizer.read(&chunks[0], Some("en")).unwrap().unwrap();
            let asr = start.elapsed();
            let text = super::super::local::translate(&heard, &lang, "tr", models::Mt::Hy).unwrap();
            let translation = start.elapsed() - asr;
            let output = synthesize(&text, "tr-TR", true, 100, voice, || false).unwrap();
            eprintln!(
                "{choice:?} {heard} -> {text} ASR {asr:?} MT {translation:?} total {:?}",
                start.elapsed()
            );
            assert!(output.pcm.len() > 22050 && text.to_lowercase().contains("tren"));
        }
    }
    #[test]
    #[ignore = "Requires verified sherpa-onnx packs, uses only generated speech"]
    fn exercise_offline_models() {
        let mut pcm = Vec::new();
        let mut russian = Vec::new();
        let mut fingerprints = std::collections::HashSet::new();
        for id in models::Voice::PICKS {
            let Some(pack) = id.archive() else { continue };
            let code = pack.languages;
            let audio = synthesize(
                translation_sample(code).unwrap(),
                code,
                false,
                100,
                Some(id),
                || false,
            )
            .unwrap();
            assert!(
                audio.pcm.len() > 4000 && audio.pcm.iter().any(|s| s.abs() > 0.01),
                "{id:?}"
            );
            let bytes: Vec<u8> = audio.pcm.iter().flat_map(|x| x.to_le_bytes()).collect();
            assert!(
                fingerprints.insert(
                    ring::digest::digest(&ring::digest::SHA256, &bytes)
                        .as_ref()
                        .to_vec()
                )
            );
            if code == "ru" {
                Converter::new(audio.rate).push(&audio.pcm, &mut russian);
            }
            if code == "en" {
                Converter::new(audio.rate).push(&audio.pcm, &mut pcm);
            }
            eprintln!("Synthesized {id:?}");
        }
        assert_eq!(fingerprints.len(), 8);
        offline::release();
        assert!(!pcm.is_empty());
        for id in models::Asr::PICKS
            .into_iter()
            .filter(|id| id.archive().is_some())
        {
            eprintln!("Opening {id:?}");
            let mut engine = Recognizer::open_choice(Arc::new(AtomicBool::new(true)), id).unwrap();
            let (audio, code) = if id == models::Asr::Dolphin {
                (&russian, "ru")
            } else {
                (&pcm, "en")
            };
            let (s, lang, _) = engine
                .read(audio, Some(code))
                .unwrap()
                .expect("No transcription");
            assert_eq!(lang, code);
            assert!(!s.is_empty());
            eprintln!(
                "{id:?} recognized keyword: {}",
                s.to_lowercase().contains(if code == "ru" {
                    "вокзал"
                } else {
                    "station"
                })
            );
        }
    }

    #[test]
    #[ignore = "Run prepare_quick_picks first. Uses only generated speech and local models."]
    fn exercise_quick_speech_and_voices() {
        let mut pcm = Vec::new();
        for voice in models::Voice::PICKS {
            let locale = voice.archive().map_or("en", |pack| pack.languages);
            let audio = synthesize(
                translation_sample(locale).unwrap(),
                locale,
                false,
                100,
                Some(voice),
                || false,
            )
            .unwrap();
            // Preserve the original 16,000 samples at 44.1 kHz duration check
            // across Piper voices that synthesize at a lower sample rate.
            let frames = audio.pcm.len() / audio.channels;
            assert!(frames * 44_100 > 16_000 * audio.rate as usize,
                "{voice:?} produced {frames} frames at {} Hz", audio.rate);
            assert!(audio.pcm.iter().all(|s| s.is_finite()));
            assert!(audio.pcm.iter().any(|s| s.abs() > 0.01));
            if pcm.is_empty() {
                Converter::new(audio.rate).push(&audio.pcm, &mut pcm);
            }
            eprintln!("Synthesized {voice:?} at {} Hz, {frames} frames", audio.rate);
        }
        voice_model::release();
        let mut failures = Vec::new();
        for id in models::Asr::PICKS {
            let mut engine = Recognizer::open_choice(Arc::new(AtomicBool::new(true)), id).unwrap();
            if id == models::Asr::Dolphin {
                let audio = synthesize(
                    translation_sample("ru").unwrap(),
                    "ru-RU",
                    false,
                    100,
                    Some(models::Voice::Irina),
                    || false,
                )
                .unwrap();
                let mut ru = Vec::new();
                Converter::new(audio.rate).push(&audio.pcm, &mut ru);
                assert!(engine.read(&ru, Some("ru")).unwrap().is_some());
                continue;
            }
            let result = engine.read(&pcm, Some("en")).unwrap();
            if result.is_some_and(|(s, lang, _)| lang == "en" && s.to_lowercase().contains("station")) {
                eprintln!("Recognized {id:?}");
            } else { failures.push(id); }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn auto_only_accelerates_when_behind() {
        assert_eq!(live_speed(0, Duration::from_millis(500)), 100);
        assert_eq!(live_speed(0, Duration::from_secs(10)), 128);
        assert_eq!(live_speed(85, Duration::from_secs(10)), 85);
    }
    #[test]
    fn stale_and_changed_routes_never_reach_playback() {
        let revision = SETTINGS_REVISION.load(Ordering::Acquire);
        let route = Route {
            revision,
            source: Some("en".into()),
            locale: "tr-TR".into(),
            target: "tr".into(),
            mode: VoiceMode::Auto,
        };
        let mut job = Job {
            route,
            end: Instant::now(),
            data: (),
        };
        assert!(job.current());
        job.route.revision = revision.wrapping_add(1);
        assert!(!job.current());
        job.route.revision = revision;
        job.end -= Duration::from_secs(16);
        assert!(!job.current());
    }
    #[test]
    fn closed_session_finishes_without_a_router() {
        run_pure_rust_dubbing_loop(Arc::new(AtomicBool::new(false)), false);
    }
    #[test]
    #[ignore = "Uses installed/online voices and public translation with synthetic sentences only"]
    fn spoken_english_to_turkish() {
        let _com = crate::audio::ComMtaGuard::enter();
        let mut recognizer = Recognizer::open(Arc::new(AtomicBool::new(true))).unwrap();
        let mut passed = 0;
        for (phrase, language, expected) in [
            ("The train arrives at nine.", None, "tren"),
            (
                "Please do not open the door until I come back.",
                Some("en"),
                "açma",
            ),
            ("We have to leave before the storm starts.", None, "fırtına"),
        ] {
            let voice = synthesize(phrase, "en-US", false, 100, None, || false).unwrap();
            let mono = voice
                .pcm
                .chunks_exact(voice.channels)
                .map(|v| v[0])
                .collect::<Vec<_>>();
            let mut converter = Converter::new(voice.rate);
            let mut chunks = Utterances::live();
            let mut parts = vec![];
            let mut buf = Vec::new();
            for packet in mono.chunks(239) {
                converter.push(packet, &mut buf);
                chunks.push(&buf, |v| parts.push(v));
            }
            parts.extend(chunks.finish());
            let start = Instant::now();
            let mut spoken = String::new();
            for audio in parts {
                let Some((heard, src, _)) = recognizer.read(&audio, language).unwrap() else {
                    continue;
                };
                eprintln!("ASR {:?} [{}] {} / {}", start.elapsed(), src, phrase, heard);
                assert_eq!(src, "en");
                let tr = translate::translate_text(
                    &heard,
                    Some(&src),
                    "tr",
                    &TranslationSettings::default(),
                )
                .unwrap();
                let voice = synthesize(&tr, "tr-TR", true, 100, None, || false).unwrap();
                eprintln!(
                    "READY {:?} {} ({} Hz, {} samples)",
                    start.elapsed(),
                    tr,
                    voice.rate,
                    voice.pcm.len()
                );
                assert!(
                    voice.pcm.len() > voice.rate as usize / 3
                        && voice.pcm.iter().all(|x| x.is_finite())
                );
                spoken.push_str(&tr.to_lowercase());
            }
            if spoken.contains(expected) {
                passed += 1;
            }
        }
        assert_eq!(passed, 3);
    }
}
