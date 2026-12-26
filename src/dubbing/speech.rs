use std::io::Cursor;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceGender};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::core::HSTRING;

use super::SynthAudio;

const MAX_AUDIO_BYTES: u32 = 16 * 1024 * 1024;

impl SynthAudio {
    pub(super) fn decode(self) -> Result<(Vec<f32>, u32, usize), String> {
        match self {
            Self::Wav(bytes) => {
                let mut reader =
                    hound::WavReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
                let format = reader.spec();
                if format.channels == 0 || format.sample_rate == 0 {
                    return Err("Invalid WAV channel count or sample rate".to_owned());
                }
                let samples = match format.sample_format {
                    hound::SampleFormat::Float => reader
                        .samples::<f32>()
                        .map(|s| {
                            s.map(|v| {
                                if v.is_finite() {
                                    v.clamp(-1.0, 1.0)
                                } else {
                                    0.0
                                }
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|e| e.to_string())?,
                    hound::SampleFormat::Int => {
                        let bits = format.bits_per_sample;
                        if bits == 0 || bits > 32 {
                            return Err(format!("Unsupported WAV bit depth: {bits}"));
                        }
                        if bits <= 16 {
                            let scale = (1_u32 << (bits - 1)) as f32;
                            reader
                                .samples::<i16>()
                                .map(|s| {
                                    s.map(|v| {
                                        if bits == 8 {
                                            (v as f32 / 128.0).clamp(-1.0, 1.0)
                                        } else {
                                            (v as f32 / scale).clamp(-1.0, 1.0)
                                        }
                                    })
                                })
                                .collect::<Result<Vec<_>, _>>()
                                .map_err(|e| e.to_string())?
                        } else {
                            let scale = (1_u64 << (bits - 1)) as f32;
                            reader
                                .samples::<i32>()
                                .map(|s| s.map(|v| (v as f32 / scale).clamp(-1.0, 1.0)))
                                .collect::<Result<Vec<_>, _>>()
                                .map_err(|e| e.to_string())?
                        }
                    }
                };
                Ok((samples, format.sample_rate, usize::from(format.channels)))
            }
        }
    }
}

#[cfg(test)]
pub(super) fn installed_voice(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
) -> Result<Vec<u8>, String> {
    request_voice(text, locale, male, rate, true, || false)
}
pub(super) fn request_voice(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
    local: bool,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<u8>, String> {
    static WORKER: OnceLock<Result<mpsc::SyncSender<SpeechRequest>, String>> = OnceLock::new();
    let worker = WORKER
        .get_or_init(start_worker)
        .as_ref()
        .map_err(Clone::clone)?;
    let (reply, response) = mpsc::sync_channel(1);
    let expired = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    worker
        .try_send(SpeechRequest {
            text: text.to_owned(),
            locale: locale.to_owned(),
            male,
            local,
            rate: rate.to_owned(),
            reply,
            expired: expired.clone(),
        })
        .map_err(|error| match error {
            mpsc::TrySendError::Full(_) => "Windows speech queue is full",
            mpsc::TrySendError::Disconnected(_) => "Windows speech worker stopped",
        })?;
    let start = Instant::now();
    loop {
        if cancelled() || start.elapsed() >= Duration::from_secs(12) {
            expired.store(true, std::sync::atomic::Ordering::Release);
            return Err("Speech request expired".into());
        }
        match response.recv_timeout(Duration::from_millis(50)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Speech worker stopped".into()),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
        }
    }
}

struct SpeechRequest {
    local: bool,
    expired: std::sync::Arc<std::sync::atomic::AtomicBool>,
    text: String,
    locale: String,
    male: bool,
    rate: String,
    reply: mpsc::SyncSender<Result<Vec<u8>, String>>,
}

fn start_worker() -> Result<mpsc::SyncSender<SpeechRequest>, String> {
    let (work, inbox) = mpsc::sync_channel::<SpeechRequest>(4);
    let (init, ready) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("windows-speech".into())
        .spawn(move || {
            let status = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string());
            let initialized = status.is_ok();
            if init.send(status).is_ok() && initialized {
                // Serialize WinRT calls and keep this apartment alive across dubbing sessions.
                while let Ok(request) = inbox.recv() {
                    if request.expired.load(std::sync::atomic::Ordering::Acquire) {
                        continue;
                    }
                    let result = if request.local {
                        synthesize_local_voice(&request.text, &request.locale, request.male, &request.rate, false)
                            .map(|(audio, _)| audio)
                            .map_err(|_| format!("Local: install a Windows speech voice for {}.", request.locale))
                    } else {
                        synthesize_voice(&request.text, &request.locale, request.male, &request.rate)
                    };
                    let _ = request.reply.send(result);
                }
            }
            if initialized {
                unsafe { RoUninitialize() };
            }
        })
        .map_err(|error| error.to_string())?;
    ready
        .recv()
        .map_err(|_| "Windows speech worker did not start".to_owned())??;
    Ok(work)
}

fn voice_locale(locale: &str) -> &str {
    match locale {
        "cmn-CN" => "zh-CN",
        "yue-HK" => "zh-HK",
        "tl-PH" => "fil-PH",
        _ => locale,
    }
}

fn canonical_primary_lang(tag: &str) -> &str {
    let primary = tag.split('-').next().unwrap_or(tag);
    if primary.eq_ignore_ascii_case("cmn") || primary.eq_ignore_ascii_case("yue") {
        "zh"
    } else {
        primary
    }
}

fn voice_score(tag: &str, locale: &str, gender_matches: bool) -> Option<u8> {
    let locale = voice_locale(locale);
    if matches!(locale, "zh-TW" | "zh-HK") && !tag.eq_ignore_ascii_case(locale) {
        return None;
    }
    let language = canonical_primary_lang(locale);
    let voice_language = canonical_primary_lang(tag);
    (!language.is_empty() && voice_language.eq_ignore_ascii_case(language))
        .then(|| 10 * u8::from(gender_matches) + 2 * u8::from(tag.eq_ignore_ascii_case(locale)))
}

fn synthesize_local_voice(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
    require_exact_gender: bool,
) -> Result<(Vec<u8>, bool), String> {
    synthesize_winrt_voice(text, locale, male, rate, require_exact_gender)
        .or_else(|_| synthesize_sapi5_voice(text, locale, male, rate, require_exact_gender))
}

fn tts_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(3))
            .timeout_read(Duration::from_secs(5))
            .build()
    })
}

fn synthesize_natural_winrt_voice(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
) -> Option<Vec<u8>> {
    let voices = SpeechSynthesizer::AllVoices().ok()?;
    let requested_gender = if male {
        VoiceGender::Male
    } else {
        VoiceGender::Female
    };
    let mut best = None;
    for voice in voices {
        let is_natural = voice
            .DisplayName()
            .ok()
            .is_some_and(|name| name.to_string().to_ascii_lowercase().contains("natural"));
        if !is_natural {
            continue;
        }
        let tag = voice.Language().ok()?.to_string();
        if voice.Gender().ok()? != requested_gender {
            continue;
        }
        let Some(score) = voice_score(&tag, locale, true) else {
            continue;
        };
        if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
            best = Some((score, voice));
        }
    }
    let (_, voice) = best?;
    let synth = SpeechSynthesizer::new().ok()?;
    synth.SetVoice(&voice).ok()?;
    let percent = parse_rate_percent(rate);
    let options = synth.Options().ok()?;
    options
        .SetSpeakingRate((1.0 + percent / 100.0).clamp(0.5, 2.0))
        .ok()?;
    let operation = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(6);
    while operation.Status().ok()?.0 == 0 {
        if Instant::now() >= deadline {
            let _ = operation.Cancel();
            return None;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    if operation.Status().ok()?.0 != 1 {
        return None;
    }
    let stream = operation.GetResults().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > u64::from(MAX_AUDIO_BYTES) {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let load_op = reader.LoadAsync(size as u32).ok()?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while load_op.Status().ok()?.0 == 0 {
        if Instant::now() >= deadline {
            let _ = load_op.Cancel();
            return None;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    if load_op.GetResults().ok()? != size as u32 {
        return None;
    }
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

fn synthesize_voice(text: &str, locale: &str, male: bool, rate: &str) -> Result<Vec<u8>, String> {
    // Avoid a websocket timeout on every utterance when a matching voice is installed.
    if let Some(wav) = synthesize_natural_winrt_voice(text, locale, male, rate) {
        return Ok(wav);
    }
    if let Ok((wav, true)) = synthesize_local_voice(text, locale, male, rate, true) {
        return Ok(wav);
    }
    if let Ok(wav) = synthesize_edge_neural_tts(text, locale, male, rate) {
        return Ok(wav);
    }
    // 4. Online studio voices are acceptable only when the provider has the requested gender.
    if let Ok(wav) = synthesize_online_tts(text, locale, male, rate) {
        return Ok(wav);
    }
    // 5. Last resort when all genuine gender-matched online/local voices are unavailable
    // (e.g. offline mode on Windows where only Zira Female or Tolga Male is installed, or
    // Edge neural websocket is blocked): pitch-shift the best available local/web voice so
    // Male mode never goes silent or plays unshifted female speech.
    let shift_factor = if male { 0.72 } else { 1.32 };
    if let Ok((wav, matched_gender)) = synthesize_local_voice(text, locale, male, rate, false) {
        if matched_gender {
            return Ok(wav);
        }
        if let Ok(shifted) = pitch_shift_wav(wav, shift_factor) {
            return Ok(shifted);
        }
    }
    if male && let Ok(wav) = synthesize_google_tts(text, locale, rate, Some(0.72)) {
        return Ok(wav);
    }
    let profile = if male { "male" } else { "female" };
    Err(format!("No usable {profile} voice for {locale}."))
}

pub(super) fn warm_catalog() -> Result<usize, String> {
    static CRYPTO: OnceLock<()> = OnceLock::new();
    CRYPTO.get_or_init(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
    edge_voices_catalog().map(|voices| voices.len())
}

fn edge_voices_catalog() -> Result<Vec<msedge_tts::voice::Voice>, String> {
    static VOICES: OnceLock<Mutex<Option<Vec<msedge_tts::voice::Voice>>>> = OnceLock::new();
    let cache = VOICES.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.as_ref()
    {
        return Ok(cached.clone());
    }
    // Do not poison future requests if startup DNS/network temporarily fails.
    let fetched = msedge_tts::voice::get_voices_list().map_err(|error| error.to_string())?;
    if !fetched.is_empty()
        && let Ok(mut guard) = cache.lock()
    {
        *guard = Some(fetched.clone());
    }
    Ok(fetched)
}

fn escape_ssml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn direct_edge_voice_name(locale: &str, male: bool) -> Option<&'static str> {
    // Prefer the catalog for locales where the primary language is ambiguous.
    if matches!(voice_locale(locale), "en-GB" | "zh-TW" | "zh-HK" | "fil-PH") {
        return None;
    }
    let primary = canonical_primary_lang(locale).to_ascii_lowercase();
    match (primary.as_str(), male) {
        ("tr", true) => Some("Microsoft Server Speech Text to Speech Voice (tr-TR, AhmetNeural)"),
        ("tr", false) => Some("Microsoft Server Speech Text to Speech Voice (tr-TR, EmelNeural)"),
        ("en", true) => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, AndrewMultilingualNeural)")
        }
        ("en", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, AvaMultilingualNeural)")
        }
        ("de", true) => Some("Microsoft Server Speech Text to Speech Voice (de-DE, ConradNeural)"),
        ("de", false) => Some("Microsoft Server Speech Text to Speech Voice (de-DE, KatjaNeural)"),
        ("fr", true) => Some("Microsoft Server Speech Text to Speech Voice (fr-FR, HenriNeural)"),
        ("fr", false) => Some("Microsoft Server Speech Text to Speech Voice (fr-FR, DeniseNeural)"),
        ("es", true) => Some("Microsoft Server Speech Text to Speech Voice (es-ES, AlvaroNeural)"),
        ("es", false) => Some("Microsoft Server Speech Text to Speech Voice (es-ES, ElviraNeural)"),
        ("it", true) => Some("Microsoft Server Speech Text to Speech Voice (it-IT, DiegoNeural)"),
        ("it", false) => Some("Microsoft Server Speech Text to Speech Voice (it-IT, ElsaNeural)"),
        ("pt", true) => Some("Microsoft Server Speech Text to Speech Voice (pt-BR, AntonioNeural)"),
        ("pt", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (pt-BR, FranciscaNeural)")
        }
        ("ru", true) => Some("Microsoft Server Speech Text to Speech Voice (ru-RU, DmitryNeural)"),
        ("ru", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (ru-RU, SvetlanaNeural)")
        }
        ("ja", true) => Some("Microsoft Server Speech Text to Speech Voice (ja-JP, KeitaNeural)"),
        ("ja", false) => Some("Microsoft Server Speech Text to Speech Voice (ja-JP, NanamiNeural)"),
        ("ko", true) => Some("Microsoft Server Speech Text to Speech Voice (ko-KR, InJoonNeural)"),
        ("ko", false) => Some("Microsoft Server Speech Text to Speech Voice (ko-KR, SunHiNeural)"),
        ("ar", true) => Some("Microsoft Server Speech Text to Speech Voice (ar-SA, HamedNeural)"),
        ("ar", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (ar-SA, ZariyahNeural)")
        }
        ("zh", true) => Some("Microsoft Server Speech Text to Speech Voice (zh-CN, YunxiNeural)"),
        ("zh", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (zh-CN, XiaoxiaoNeural)")
        }
        ("nl", true) => Some("Microsoft Server Speech Text to Speech Voice (nl-NL, MaartenNeural)"),
        ("nl", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (nl-NL, ColetteNeural)")
        }
        ("pl", true) => Some("Microsoft Server Speech Text to Speech Voice (pl-PL, MarekNeural)"),
        ("pl", false) => Some("Microsoft Server Speech Text to Speech Voice (pl-PL, ZofiaNeural)"),
        ("hi", true) => Some("Microsoft Server Speech Text to Speech Voice (hi-IN, MadhurNeural)"),
        ("hi", false) => Some("Microsoft Server Speech Text to Speech Voice (hi-IN, SwaraNeural)"),
        ("uk", true) => Some("Microsoft Server Speech Text to Speech Voice (uk-UA, OstapNeural)"),
        ("uk", false) => Some("Microsoft Server Speech Text to Speech Voice (uk-UA, PolinaNeural)"),
        ("vi", true) => Some("Microsoft Server Speech Text to Speech Voice (vi-VN, NamMinhNeural)"),
        ("vi", false) => Some("Microsoft Server Speech Text to Speech Voice (vi-VN, HoaiMyNeural)"),
        ("th", true) => Some("Microsoft Server Speech Text to Speech Voice (th-TH, NiwatNeural)"),
        ("th", false) => {
            Some("Microsoft Server Speech Text to Speech Voice (th-TH, PremwadeeNeural)")
        }
        ("id", true) => Some("Microsoft Server Speech Text to Speech Voice (id-ID, ArdiNeural)"),
        ("id", false) => Some("Microsoft Server Speech Text to Speech Voice (id-ID, GadisNeural)"),
        ("sv", true) => Some("Microsoft Server Speech Text to Speech Voice (sv-SE, MattiasNeural)"),
        ("sv", false) => Some("Microsoft Server Speech Text to Speech Voice (sv-SE, SofieNeural)"),
        _ => None,
    }
}

fn direct_edge_speech_config(locale: &str, male: bool) -> Option<msedge_tts::tts::SpeechConfig> {
    let voice_name = direct_edge_voice_name(locale, male)?;
    Some(msedge_tts::tts::SpeechConfig {
        voice_name: voice_name.to_owned(),
        audio_format: "audio-24khz-48kbitrate-mono-mp3".to_owned(),
        pitch: 0,
        rate: 0,
        volume: 0,
    })
}

fn preferred_edge_voice(locale: &str, male: bool) -> Result<msedge_tts::voice::Voice, String> {
    static CRYPTO: OnceLock<()> = OnceLock::new();
    CRYPTO.get_or_init(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
    let voices = edge_voices_catalog()?;
    let requested_gender = if male { "Male" } else { "Female" };
    let locale = voice_locale(locale);
    let primary = canonical_primary_lang(locale);
    let preferred = match (primary.to_ascii_lowercase().as_str(), male) {
        ("tr", true) => Some("tr-TR-AhmetNeural"),
        ("tr", false) => Some("tr-TR-EmelNeural"),
        ("en", true) => Some("en-US-AndrewMultilingualNeural"),
        ("en", false) => Some("en-US-AvaMultilingualNeural"),
        _ => None,
    };
    let exact_locale = |voice: &&msedge_tts::voice::Voice| {
        voice.gender.as_deref() == Some(requested_gender)
            && voice
                .locale
                .as_deref()
                .is_some_and(|tag| tag.eq_ignore_ascii_case(locale))
    };
    let same_language = |voice: &&msedge_tts::voice::Voice| {
        voice.gender.as_deref() == Some(requested_gender)
            && voice
                .locale
                .as_deref()
                .is_some_and(|tag| canonical_primary_lang(tag).eq_ignore_ascii_case(primary))
    };
    let preferred_voice = preferred.and_then(|name| {
        voices
            .iter()
            .find(|voice| voice.short_name.as_deref() == Some(name) && exact_locale(voice))
    });
    preferred_voice
        .or_else(|| voices.iter().find(exact_locale))
        .or_else(|| {
            if matches!(locale, "zh-TW" | "zh-HK") {
                None
            } else {
                voices.iter().find(same_language)
            }
        })
        .cloned()
        .ok_or_else(|| format!("No Microsoft neural {requested_gender} voice for {locale}"))
}

fn synthesize_edge_neural_tts(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
) -> Result<Vec<u8>, String> {
    static RETRY_AFTER: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    let retry_after = RETRY_AFTER.get_or_init(|| Mutex::new(None));
    if retry_after
        .lock()
        .ok()
        .and_then(|deadline| *deadline)
        .is_some_and(|deadline| Instant::now() < deadline)
    {
        return Err("Microsoft neural speech is cooling down after a timeout".into());
    }
    let (reply, response) = mpsc::sync_channel(1);
    let text = text.to_owned();
    let locale = locale.to_owned();
    let rate = rate.to_owned();
    std::thread::Builder::new()
        .name("edge-neural-speech".into())
        .spawn(move || {
            let _ = reply.send(synthesize_edge_neural_tts_blocking(
                &text, &locale, male, &rate,
            ));
        })
        .map_err(|error| error.to_string())?;
    match response.recv_timeout(Duration::from_millis(2500)) {
        Ok(result) => {
            if let Ok(mut deadline) = retry_after.lock() {
                *deadline = result
                    .is_err()
                    .then(|| Instant::now() + Duration::from_secs(10));
            }
            result
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            if let Ok(mut deadline) = retry_after.lock() {
                *deadline = Some(Instant::now() + Duration::from_secs(10));
            }
            Err("Microsoft neural speech timed out; using the fallback voice".into())
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            if let Ok(mut deadline) = retry_after.lock() {
                *deadline = Some(Instant::now() + Duration::from_secs(10));
            }
            Err("Microsoft neural speech worker stopped".into())
        }
    }
}

fn synthesize_edge_neural_tts_blocking(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
) -> Result<Vec<u8>, String> {
    type EdgeClient = msedge_tts::tts::client::MSEdgeTTSClient<std::net::TcpStream>;
    static CLIENT: OnceLock<Mutex<Option<EdgeClient>>> = OnceLock::new();
    static CRYPTO: OnceLock<()> = OnceLock::new();
    CRYPTO.get_or_init(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });

    let mut config = if let Some(direct) = direct_edge_speech_config(locale, male) {
        direct
    } else {
        let voice = preferred_edge_voice(locale, male)?;
        msedge_tts::tts::SpeechConfig::from(&voice)
    };
    config.audio_format = "audio-24khz-48kbitrate-mono-mp3".to_owned();
    config.rate = parse_rate_percent(rate).round().clamp(-50.0, 100.0) as i32;
    config.pitch = 0;
    config.volume = 0;
    let escaped = escape_ssml_text(text);
    let client_lock = CLIENT.get_or_init(|| Mutex::new(None));
    let audio = match client_lock.try_lock() {
        Ok(mut client) => {
            if client.is_none() {
                *client =
                    Some(msedge_tts::tts::client::connect().map_err(|error| error.to_string())?);
            }
            let first = client
                .as_mut()
                .expect("Edge client initialized")
                .synthesize(&escaped, &config);
            match first {
                Ok(audio) => audio,
                Err(_) => {
                    *client = Some(
                        msedge_tts::tts::client::connect().map_err(|error| error.to_string())?,
                    );
                    client
                        .as_mut()
                        .expect("Edge client reconnected")
                        .synthesize(&escaped, &config)
                        .map_err(|error| error.to_string())?
                }
            }
        }
        Err(std::sync::TryLockError::Poisoned(poisoned)) => {
            let mut client = poisoned.into_inner();
            *client = Some(msedge_tts::tts::client::connect().map_err(|error| error.to_string())?);
            client
                .as_mut()
                .expect("Edge client recovered")
                .synthesize(&escaped, &config)
                .map_err(|error| error.to_string())?
        }
        Err(std::sync::TryLockError::WouldBlock) => {
            let mut one_shot =
                msedge_tts::tts::client::connect().map_err(|error| error.to_string())?;
            one_shot
                .synthesize(&escaped, &config)
                .map_err(|error| error.to_string())?
        }
    };
    if audio.audio_bytes.is_empty() {
        return Err("Microsoft neural speech returned empty audio".into());
    }
    let mut samples = Vec::new();
    let mut sample_rate = 24_000;
    let mut channels = 1;
    decode_mp3_bytes_into(
        audio.audio_bytes,
        &mut samples,
        &mut sample_rate,
        &mut channels,
    )?;
    encode_f32_to_wav(&samples, sample_rate, channels)
}

fn parse_rate_percent(rate: &str) -> f64 {
    rate.trim_end_matches('%').parse::<f64>().unwrap_or(0.0)
}

fn synthesize_winrt_voice(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
    require_exact_gender: bool,
) -> Result<(Vec<u8>, bool), String> {
    let requested_gender = if male {
        VoiceGender::Male
    } else {
        VoiceGender::Female
    };
    let synthesize = || -> windows::core::Result<Option<(Vec<u8>, bool)>> {
        let voices = SpeechSynthesizer::AllVoices()?;
        let mut best = None;
        for voice in voices {
            let tag = voice.Language()?.to_string();
            let gender_matches = voice.Gender()? == requested_gender;
            if require_exact_gender && !gender_matches {
                continue;
            }
            let Some(base_score) = voice_score(&tag, locale, gender_matches) else {
                continue;
            };
            let is_natural = voice
                .DisplayName()
                .ok()
                .is_some_and(|name| name.to_string().to_ascii_lowercase().contains("natural"));
            let score = base_score + if is_natural { 20 } else { 0 };
            if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
                best = Some((score, voice));
            }
        }
        let voice = if let Some((_, v)) = best {
            v
        } else {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL,
                format!("No matching WinRT voice for {locale}"),
            ));
        };
        let actual_gender = voice.Gender()?;
        let matched_gender = actual_gender == requested_gender;
        let synth = SpeechSynthesizer::new()?;
        synth.SetVoice(&voice)?;
        let percent = parse_rate_percent(rate);
        let options = synth.Options()?;
        options.SetSpeakingRate((1.0 + percent / 100.0).clamp(0.5, 2.0))?;
        if !matched_gender {
            let _ = options.SetAudioPitch(if male { 0.93 } else { 1.06 });
        }

        let operation = synth.SynthesizeTextToStreamAsync(&HSTRING::from(text))?;
        let deadline = Instant::now() + Duration::from_secs(8);
        while operation.Status()?.0 == 0 {
            if Instant::now() >= deadline {
                let _ = operation.Cancel();
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if operation.Status()?.0 != 1 {
            return Ok(None);
        }
        let stream = operation.GetResults()?;
        let size = stream.Size()?;
        if size == 0 || size > u64::from(MAX_AUDIO_BYTES) {
            return Ok(None);
        }
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        let load_op = reader.LoadAsync(size as u32)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        while load_op.Status()?.0 == 0 {
            if Instant::now() >= deadline {
                let _ = load_op.Cancel();
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if load_op.GetResults()? != size as u32 {
            return Ok(None);
        }
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(Some((bytes, matched_gender)))
    };
    synthesize()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Windows WinRT voice unavailable".into())
}

fn sapi5_lcid_to_tag(hex_lcid: &str) -> Option<&'static str> {
    let primary = hex_lcid
        .split([';', ',', ' '])
        .next()
        .unwrap_or(hex_lcid)
        .trim();
    let code = u32::from_str_radix(primary, 16).ok()?;
    Some(match code & 0x03FF {
        0x09 => "en-US",
        0x1F => "tr-TR",
        0x07 => "de-DE",
        0x0C => "fr-FR",
        0x0A => "es-ES",
        0x10 => "it-IT",
        0x16 => "pt-BR",
        0x19 => "ru-RU",
        0x11 => "ja-JP",
        0x12 => "ko-KR",
        0x04 => "zh-CN",
        0x01 => "ar-SA",
        0x13 => "nl-NL",
        0x15 => "pl-PL",
        0x1D => "sv-SE",
        0x14 => "nb-NO",
        0x06 => "da-DK",
        0x0B => "fi-FI",
        0x08 => "el-GR",
        0x39 => "hi-IN",
        0x21 => "id-ID",
        0x22 => "uk-UA",
        0x2A => "vi-VN",
        0x1E => "th-TH",
        0x05 => "cs-CZ",
        0x0E => "hu-HU",
        0x18 => "ro-RO",
        _ => return None,
    })
}

fn pcm_i16_to_wav(pcm_bytes: &[u8], sample_rate: u32, channels: u16) -> Vec<u8> {
    let byte_rate = sample_rate * u32::from(channels) * 2;
    let block_align = channels * 2;
    let data_len = pcm_bytes.len() as u32;
    let riff_len = 36_u32.saturating_add(data_len);
    let mut wav = Vec::with_capacity(44 + pcm_bytes.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_len.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm_bytes);
    wav
}

fn read_sapi5_attr(
    attrs: &windows::Win32::Media::Speech::ISpDataKey,
    key: windows::core::PCWSTR,
) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    let ptr = unsafe { attrs.GetStringValue(key) }.ok()?;
    let value = unsafe { ptr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(ptr.0 as _)) };
    value
}

fn encode_f32_to_wav(samples: &[f32], sample_rate: u32, channels: u16) -> Result<Vec<u8>, String> {
    let mut wav_buf = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: channels.max(1),
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::new(&mut wav_buf, spec).map_err(|e| e.to_string())?;
    for s in samples {
        let i16_sample = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer.write_sample(i16_sample).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    Ok(wav_buf.into_inner())
}

fn synthesize_sapi5_voice(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
    require_exact_gender: bool,
) -> Result<(Vec<u8>, bool), String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::Media::Audio::WAVEFORMATEX;
    use windows::Win32::Media::Speech::{
        ISpObjectTokenCategory, ISpStream, ISpVoice, SPCAT_VOICES, SPF_DEFAULT,
        SpObjectTokenCategory, SpStream, SpVoice,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        CreateStreamOnHGlobal, GetHGlobalFromStream,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::core::{GUID, HSTRING, PCWSTR, w};

    const SPDFID_WAVE_FORMAT_EX: GUID = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);

    let category: ISpObjectTokenCategory =
        unsafe { CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL) }
            .map_err(|e| e.to_string())?;
    unsafe { category.SetId(SPCAT_VOICES, false) }.map_err(|e| e.to_string())?;
    let tokens = unsafe { category.EnumTokens(PCWSTR::null(), PCWSTR::null()) }
        .map_err(|e| e.to_string())?;

    let mut best: Option<(u8, bool, windows::Win32::Media::Speech::ISpObjectToken)> = None;
    loop {
        let mut slot = [None];
        if unsafe { tokens.Next(1, slot.as_mut_ptr(), None) }.is_err() {
            break;
        }
        let Some(token) = slot[0].take() else {
            break;
        };
        let Ok(attrs) = (unsafe { token.OpenKey(w!("Attributes")) }) else {
            continue;
        };
        let Some(lang_hex) = read_sapi5_attr(&attrs, w!("Language")) else {
            continue;
        };
        let Some(tag) = sapi5_lcid_to_tag(&lang_hex) else {
            continue;
        };
        let token_male =
            read_sapi5_attr(&attrs, w!("Gender")).is_some_and(|g| g.eq_ignore_ascii_case("Male"));
        let gender_matches = token_male == male;
        if require_exact_gender && !gender_matches {
            continue;
        }
        let Some(score) = voice_score(tag, locale, gender_matches) else {
            continue;
        };
        if best.as_ref().is_none_or(|(prev, _, _)| score > *prev) {
            best = Some((score, token_male, token));
        }
    }

    let (_, actual_male, token) =
        best.ok_or_else(|| format!("No SAPI5 voice installed for {locale}"))?;

    let base_stream =
        unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }.map_err(|e| e.to_string())?;
    let sp_stream: ISpStream =
        unsafe { CoCreateInstance(&SpStream, None, CLSCTX_ALL) }.map_err(|e| e.to_string())?;
    let wf = WAVEFORMATEX {
        wFormatTag: 1,
        nChannels: 1,
        nSamplesPerSec: 22_050,
        nAvgBytesPerSec: 44_100,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    unsafe { sp_stream.SetBaseStream(&base_stream, &SPDFID_WAVE_FORMAT_EX, &wf) }
        .map_err(|e| e.to_string())?;

    let voice: ISpVoice =
        unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL) }.map_err(|e| e.to_string())?;
    unsafe { voice.SetVoice(&token) }.map_err(|e| e.to_string())?;
    unsafe { voice.SetOutput(&sp_stream, false) }.map_err(|e| e.to_string())?;
    let sapi_rate = ((parse_rate_percent(rate) / 10.0).round() as i32).clamp(-10, 10);
    let _ = unsafe { voice.SetRate(sapi_rate) };

    let wide = HSTRING::from(text);
    unsafe { voice.Speak(PCWSTR(wide.as_ptr()), SPF_DEFAULT.0 as u32, None) }
        .map_err(|e| e.to_string())?;
    let _ = unsafe { voice.WaitUntilDone(10_000) };
    drop(voice);
    drop(sp_stream);

    let hglobal = unsafe { GetHGlobalFromStream(&base_stream) }.map_err(|e| e.to_string())?;
    let size = unsafe { GlobalSize(hglobal) };
    if size == 0 || size > MAX_AUDIO_BYTES as usize {
        return Err("SAPI5 generated no audio".into());
    }
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return Err("Could not lock SAPI5 memory stream".into());
    }
    let pcm_bytes = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), size) }.to_vec();
    let _ = unsafe { GlobalUnlock(hglobal) };
    Ok((pcm_i16_to_wav(&pcm_bytes, 22_050, 1), actual_male == male))
}

// Bound provider requests even for unspaced CJK, Thai and long tokens.
// Preserve combining marks, emoji sequences and significant whitespace.
pub(super) fn split_tts_chunks(text: &str, max_chars: usize) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation;
    let mut chunks = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let mut length = 0;
        let mut cut = 0;
        let mut boundary = 0;
        for (index, cluster) in rest.grapheme_indices(true) {
            let next = length + cluster.chars().count();
            if next > max_chars && cut > 0 {
                break;
            }
            length = next;
            cut = index + cluster.len();
            if cluster.trim().is_empty()
                || matches!(cluster, "." | "!" | "?" | "。" | "！" | "？" | "؟" | "।")
            {
                boundary = cut;
            }
        }
        if cut < rest.len() && boundary > 0 {
            cut = boundary;
        }
        chunks.push(rest[..cut].trim_end().to_owned());
        rest = rest[cut..].trim_start();
    }
    chunks
}

#[test]
fn dub_unicode_chunks_keep_combining_marks_and_spaceless_sentences() {
    use unicode_segmentation::UnicodeSegmentation;
    for word in ["界", "が", "क्‍ष", "حَ", "İ", "👩‍💻"] {
        let input = word.repeat(210);
        let chunks = split_tts_chunks(&input, 179);
        assert_eq!(chunks.concat(), input);
        assert!(
            chunks
                .iter()
                .all(|s| s.chars().count() <= 179 && s.graphemes(true).all(|g| g == word))
        );
    }
    assert!(split_tts_chunks("   ", 180).is_empty());
    assert_eq!(split_tts_chunks("Merhaba dünya", 8), ["Merhaba", "dünya"]);
}

fn online_tts_lang_tag(locale: &str) -> String {
    let lower = locale.trim().to_ascii_lowercase();
    match lower.as_str() {
        "cmn" | "cmn-cn" | "zh" | "zh-cn" => "zh-CN".to_owned(),
        "zh-tw" => "zh-TW".to_owned(),
        "yue" | "yue-hk" | "zh-hk" => "zh-HK".to_owned(),
        _ => lower.split('-').next().unwrap_or(&lower).to_owned(),
    }
}

fn decode_mp3_bytes_into(
    mp3: Vec<u8>,
    out_samples: &mut Vec<f32>,
    out_rate: &mut u32,
    out_channels: &mut u16,
) -> Result<(), String> {
    use rodio::Source as _;

    let decoder = rodio::Decoder::new(Cursor::new(mp3)).map_err(|e| e.to_string())?;
    *out_rate = decoder.sample_rate();
    *out_channels = decoder.channels().max(1);
    out_samples.extend(decoder.convert_samples::<f32>());
    Ok(())
}

fn read_tts_mp3(resp: ureq::Response) -> Result<Vec<u8>, String> {
    use std::io::Read as _;

    let mut mp3 = Vec::new();
    resp.into_reader()
        .take(4 * 1024 * 1024)
        .read_to_end(&mut mp3)
        .map_err(|e| e.to_string())?;
    if mp3.is_empty() {
        return Err("TTS endpoint returned empty audio".into());
    }
    Ok(mp3)
}

fn streamelements_voice_name(locale: &str, male: bool, speed: f32) -> Option<&'static str> {
    let primary = locale.trim().split(['-', '_']).next().unwrap_or("");
    if primary.eq_ignore_ascii_case("en") {
        // Keep native Brian for English male across all speeds (we time-scale cleanly via WSOLA).
        if male {
            return Some("Brian");
        }
        if (speed - 1.0).abs() < 0.15 {
            return Some("Joanna");
        }
        return None;
    }
    if male {
        return match primary.to_ascii_lowercase().as_str() {
            "de" => Some("Hans"),
            "es" => Some("Enrique"),
            "fr" => Some("Mathieu"),
            "it" => Some("Giorgio"),
            "pt" => Some("Ricardo"),
            "ru" => Some("Maxim"),
            "ja" => Some("Takumi"),
            _ => None,
        };
    }
    None
}

fn synthesize_streamelements_tts(
    agent: &ureq::Agent,
    chunks: &[String],
    voice: &str,
    speed: f32,
) -> Result<Vec<u8>, String> {
    let mut out_samples = Vec::new();
    let mut out_rate = 24_000_u32;
    let mut out_channels = 1_u16;
    for chunk in chunks {
        let resp = agent
            .get("https://api.streamelements.com/kappa/v2/speech")
            .query("voice", voice)
            .query("text", chunk)
            .set("User-Agent", "Mozilla/5.0")
            .call()
            .map_err(|e| e.to_string())?;
        let mp3 = read_tts_mp3(resp)?;
        decode_mp3_bytes_into(mp3, &mut out_samples, &mut out_rate, &mut out_channels)?;
    }
    if (speed - 1.0).abs() >= 0.05 {
        out_samples = wsola_time_scale(&out_samples, out_rate, usize::from(out_channels), speed);
    }
    encode_f32_to_wav(&out_samples, out_rate, out_channels)
}

/// Phase-aligned WSOLA time-scaling without altering pitch (`speed > 1.0` speaks faster).
pub(super) fn wsola_time_scale(samples: &[f32], sample_rate: u32, channels: usize, speed: f32) -> Vec<f32> {
    let speed = speed.clamp(0.60, 1.85);
    if samples.is_empty() || sample_rate == 0 || channels == 0 || (speed - 1.0).abs() < 0.03 {
        return samples.to_vec();
    }
    let orig_frames = samples.len() / channels;
    let win_frames = ((sample_rate as f32 * 0.018).round() as usize).max(64);
    let hop_syn = (win_frames / 2).max(32);
    let tolerance = ((sample_rate as f32 * 0.007).round() as usize).max(16);
    if orig_frames <= win_frames + tolerance * 2 {
        return samples.to_vec();
    }

    let scaled_frames = ((orig_frames as f32) / speed).round() as usize;
    if scaled_frames <= win_frames {
        return samples.to_vec();
    }

    let mut scaled = vec![0.0_f32; scaled_frames * channels];
    let mut weights = vec![0.0_f32; scaled_frames];
    let mut hann = Vec::with_capacity(win_frames);
    for i in 0..win_frames {
        let w = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / win_frames as f32).cos());
        hann.push(w);
    }

    let copy_win = win_frames.min(scaled_frames);
    for f in 0..copy_win {
        weights[f] = hann[f];
        for c in 0..channels {
            scaled[f * channels + c] = samples[f * channels + c] * hann[f];
        }
    }

    let overlap = win_frames - hop_syn;
    let mut out_pos = hop_syn;
    let mut prev_in_next = hop_syn.min(orig_frames.saturating_sub(win_frames));
    while out_pos + overlap < scaled_frames {
        let nominal_in = ((out_pos as f32) * speed).round() as isize;
        let search_lo = (nominal_in - tolerance as isize).max(0) as usize;
        let search_hi = (nominal_in + tolerance as isize)
            .min(orig_frames.saturating_sub(win_frames) as isize)
            .max(search_lo as isize) as usize;

        let natural_ref = prev_in_next.min(orig_frames.saturating_sub(win_frames));
        let mut best_in = (nominal_in.max(0) as usize).clamp(search_lo, search_hi);
        let mut best_score = f32::NEG_INFINITY;
        for cand in search_lo..=search_hi {
            let mut dot = 0.0_f32;
            let mut norm_a = 0.0_f32;
            let mut norm_b = 0.0_f32;
            for f in (0..overlap).step_by(2) {
                let a = samples[(natural_ref + f) * channels];
                let b = samples[(cand + f) * channels];
                dot += a * b;
                norm_a += a * a;
                norm_b += b * b;
            }
            let denom = (norm_a * norm_b).sqrt();
            if denom > 1e-5 {
                let score = dot / denom;
                if score > best_score {
                    best_score = score;
                    best_in = cand;
                }
            }
        }

        let frames_to_mix = win_frames.min(scaled_frames - out_pos);
        for f in 0..frames_to_mix {
            let w = hann[f];
            weights[out_pos + f] += w;
            let src_base = (best_in + f) * channels;
            let dst_base = (out_pos + f) * channels;
            for c in 0..channels {
                scaled[dst_base + c] += samples[src_base + c] * w;
            }
        }
        prev_in_next = (best_in + hop_syn).min(orig_frames.saturating_sub(win_frames));
        out_pos += hop_syn;
    }

    for (f, &w) in weights.iter().enumerate() {
        if w > 1e-4 {
            let base = f * channels;
            for c in 0..channels {
                scaled[base + c] /= w;
            }
        }
    }
    super::apply_dubbing_output_dynamics(&mut scaled, 1., 0.98);
    scaled
}

/// Combined single-pass WSOLA time-scale + pitch resampling (`factor < 1.0` deepens pitch,
/// `speed > 1.0` speaks faster without double-stretching artifacts).
fn wsola_pitch_and_speed(
    samples: &[f32],
    sample_rate: u32,
    channels: usize,
    factor: f32,
    speed: f32,
) -> Vec<f32> {
    if samples.is_empty() || sample_rate == 0 || channels == 0 {
        return samples.to_vec();
    }
    let factor = factor.clamp(0.65, 1.35);
    let speed = speed.clamp(0.65, 1.50);
    if (factor - 1.0).abs() < 0.03 {
        return wsola_time_scale(samples, sample_rate, channels, speed);
    }

    let orig_frames = samples.len() / channels;
    let win_frames = ((sample_rate as f32 * 0.018).round() as usize).max(64);
    let tolerance = ((sample_rate as f32 * 0.007).round() as usize).max(16);
    if orig_frames <= win_frames + tolerance * 2 {
        return samples.to_vec();
    }

    let scaled = wsola_time_scale(samples, sample_rate, channels, speed / factor);
    let scaled_frames = scaled.len() / channels;
    if scaled_frames <= win_frames {
        return samples.to_vec();
    }

    let target_frames = ((orig_frames as f32) / speed).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(target_frames * channels);
    let mut prev_lpf = vec![0.0_f32; channels];
    let lpf_alpha = if factor < 0.95 { 0.95 } else { 1.0 };
    for i in 0..target_frames {
        let src_pos = i as f32 * factor;
        let idx1 = (src_pos.floor() as usize).min(scaled_frames.saturating_sub(1));
        let idx0 = idx1.saturating_sub(1);
        let idx2 = (idx1 + 1).min(scaled_frames.saturating_sub(1));
        let idx3 = (idx2 + 1).min(scaled_frames.saturating_sub(1));
        let t = src_pos - idx1 as f32;
        let t2 = t * t;
        let t3 = t2 * t;
        for c in 0..channels {
            let p0 = scaled[idx0 * channels + c];
            let p1 = scaled[idx1 * channels + c];
            let p2 = scaled[idx2 * channels + c];
            let p3 = scaled[idx3 * channels + c];
            let cubic = 0.5
                * ((2.0 * p1)
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            prev_lpf[c] += (cubic - prev_lpf[c]) * lpf_alpha;
            out.push(prev_lpf[c]);
        }
    }
    super::apply_dubbing_output_dynamics(&mut out, 1., 0.98);
    out
}

#[cfg(test)]
fn wsola_pitch_shift(samples: &[f32], sample_rate: u32, channels: usize, factor: f32) -> Vec<f32> {
    wsola_pitch_and_speed(samples, sample_rate, channels, factor, 1.0)
}

fn pitch_shift_wav(wav: Vec<u8>, factor: f32) -> Result<Vec<u8>, String> {
    let (pcm, rate, channels) = super::SynthAudio::Wav(wav).decode()?;
    let shifted = wsola_pitch_and_speed(&pcm, rate, channels, factor, 1.0);
    let ch_u16 = u16::try_from(channels).map_err(|_| "Unsupported channel count".to_owned())?;
    encode_f32_to_wav(&shifted, rate, ch_u16)
}

fn synthesize_online_tts(
    text: &str,
    locale: &str,
    male: bool,
    rate: &str,
) -> Result<Vec<u8>, String> {
    let chunks = split_tts_chunks(text.trim(), 180);
    if chunks.is_empty() {
        return Err("Empty text".into());
    }
    let speed = (1.0 + parse_rate_percent(rate) as f32 / 100.0).clamp(0.65, 1.50);
    let agent = tts_http_agent();

    if let Some(voice) = streamelements_voice_name(locale, male, speed)
        && let Ok(wav) = synthesize_streamelements_tts(agent, &chunks, voice, speed)
    {
        return Ok(wav);
    }

    // Google's public endpoint does not expose gender selection. Keep `synthesize_online_tts`
    // genuine-gender only; Step 5 invokes `synthesize_google_tts(..., Some(0.72))` only after
    // all genuine male sources fail.
    if male {
        return Err(format!(
            "No genuine online male voice is available for {locale}"
        ));
    }

    synthesize_google_tts(text, locale, rate, None)
}

fn synthesize_google_tts(
    text: &str,
    locale: &str,
    rate: &str,
    pitch_factor: Option<f32>,
) -> Result<Vec<u8>, String> {
    let chunks = split_tts_chunks(text.trim(), 180);
    if chunks.is_empty() {
        return Err("Empty text".into());
    }
    let speed = (1.0 + parse_rate_percent(rate) as f32 / 100.0).clamp(0.65, 1.50);
    let agent = tts_http_agent();
    let tl = online_tts_lang_tag(locale);
    let mut out_samples: Vec<f32> = Vec::new();
    let mut out_rate = 24_000_u32;
    let mut out_channels = 1_u16;

    // Request Google TTS at native ttsspeed=1.00 to avoid Google's choppy server-side
    // time-stretching; apply smooth local WSOLA scaling in a single pass below if needed.
    for chunk in chunks {
        let resp = agent
            .get("https://translate.googleapis.com/translate_tts")
            .query("ie", "UTF-8")
            .query("client", "tw-ob")
            .query("tl", &tl)
            .query("ttsspeed", "1.00")
            .query("q", &chunk)
            .set("User-Agent", "Mozilla/5.0")
            .call()
            .map_err(|e| e.to_string())?;
        let mp3 = read_tts_mp3(resp)?;
        decode_mp3_bytes_into(mp3, &mut out_samples, &mut out_rate, &mut out_channels)?;
    }

    if let Some(factor) = pitch_factor {
        out_samples = wsola_pitch_and_speed(
            &out_samples,
            out_rate,
            usize::from(out_channels),
            factor,
            speed,
        );
    } else if (speed - 1.0).abs() >= 0.04 {
        out_samples = wsola_time_scale(&out_samples, out_rate, usize::from(out_channels), speed);
    }

    encode_f32_to_wav(&out_samples, out_rate, out_channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_selection_rejects_wrong_language_and_prefers_requested_profile() {
        assert_eq!(voice_score("en-US", "tr-TR", true), None);
        assert_eq!(voice_score("zh-CN", "yue-HK", true), None);
        assert_eq!(voice_score("zh-HK", "yue-HK", true), Some(12));
        assert_eq!(voice_score("fil-PH", "tl-PH", true), Some(12));
        assert!(direct_edge_voice_name("en-GB", true).is_none());
        assert_eq!(voice_score("tr-TR", "tr-tr", true), Some(12));
        assert!(voice_score("en-GB", "en-US", true) > voice_score("en-US", "en-US", false));
        assert_eq!(sapi5_lcid_to_tag("409"), Some("en-US"));
        assert_eq!(sapi5_lcid_to_tag("41F"), Some("tr-TR"));
        assert!(voice_score("zh-CN", "cmn-CN", true).is_some());
        assert_eq!(online_tts_lang_tag("cmn-CN"), "zh-CN");
        assert_eq!(online_tts_lang_tag("zh-TW"), "zh-TW");
        assert_eq!(online_tts_lang_tag("yue-HK"), "zh-HK");
        assert_eq!(online_tts_lang_tag("ja-JP"), "ja");
        assert_eq!(online_tts_lang_tag("ko-KR"), "ko");
        let wav = pcm_i16_to_wav(&[100_u8, 0, 200, 0], 22_050, 1);
        let (pcm, rate, channels) = SynthAudio::Wav(wav).decode().unwrap();
        assert_eq!(rate, 22_050);
        assert_eq!(channels, 1);
        assert_eq!(pcm.len(), 2);
    }

    #[test]
    fn wsola_pitch_shift_deepens_female_signal_into_male_range() {
        let sr = 24_000_u32;
        let f0_female = 210.0_f32;
        let samples: Vec<f32> = (0..sr as usize)
            .map(|i| {
                let t = i as f32 / sr as f32;
                0.5 * (2.0 * std::f32::consts::PI * f0_female * t).sin()
                    + 0.25 * (2.0 * std::f32::consts::PI * 2.0 * f0_female * t).sin()
            })
            .collect();
        let shifted = wsola_pitch_shift(&samples, sr, 1, 0.70);
        assert_eq!(shifted.len(), samples.len());
        let (gender, detected_f0) = volume_boss_dsp::detect_voice_pitch_gender(&shifted, sr as f32);
        assert_eq!(gender, volume_boss_dsp::VoiceGender::Male);
        assert!(
            detected_f0 < 160.0,
            "expected deepened F0, got {detected_f0}"
        );
    }

    #[test]
    #[ignore = "requires a Turkish Windows voice or the online speech fallback"]
    fn turkish_voice_profiles_produce_distinct_audio() {
        let text = "Bugün kısa bir ses denemesi yapıyoruz.";
        let fixture = |male| {
            let wav = installed_voice(text, "tr-TR", male, "+0%").unwrap();
            let (samples, rate, channels) = SynthAudio::Wav(wav).decode().unwrap();
            assert!(samples.len() > rate as usize * channels / 2);
            assert!(samples.iter().any(|sample| sample.abs() > 0.01));
            samples
        };
        assert_ne!(fixture(true), fixture(false));
    }

    #[test]
    #[ignore = "requires the Microsoft neural speech service"]
    fn edge_neural_male_voice_returns_decodable_audio() {
        let wav = synthesize_edge_neural_tts(
            "Bugün güçlü ve doğal bir erkek sesi deniyoruz.",
            "tr-TR",
            true,
            "+0%",
        )
        .unwrap();
        let (samples, rate, channels) = SynthAudio::Wav(wav).decode().unwrap();
        assert!(rate >= 16_000 && channels > 0);
        assert!(samples.iter().any(|sample| sample.abs() > 0.01));
    }

    #[test]
    #[ignore = "requires installed English female and Turkish male Windows voices"]
    fn repeated_voice_requests_across_threads() {
        std::thread::scope(|scope| {
            for (locale, male) in [("en-US", false), ("tr-TR", true)] {
                scope.spawn(move || {
                    for _ in 0..4 {
                        let data = installed_voice("Volume Tools.", locale, male, "+0%").unwrap();
                        let (pcm, _, _) = SynthAudio::Wav(data).decode().unwrap();
                        assert!(pcm.iter().any(|v| v.abs() > 0.001));
                    }
                });
            }
        });
    }

    #[test]
    #[ignore = "probes real male/female TTS gender detection"]
    fn auto_gender_detector_classifies_real_male_and_female_voices() {
        for (locale, male, text) in [
            (
                "tr-TR",
                true,
                "Merhaba arkadaşlar, bugün yeni bir video ile karşınızdayız.",
            ),
            (
                "tr-TR",
                false,
                "Merhaba arkadaşlar, bugün yeni bir video ile karşınızdayız.",
            ),
            (
                "en-US",
                true,
                "Hello everyone, welcome back to the channel today.",
            ),
            (
                "en-US",
                false,
                "Hello everyone, welcome back to the channel today.",
            ),
        ] {
            let wav = installed_voice(text, locale, male, "+0%").unwrap();
            let (pcm, rate, ch) = SynthAudio::Wav(wav).decode().unwrap();
            let mut mono_16k = Vec::new();
            crate::dubbing::resample_to_16k_mono(&pcm, ch, rate, &mut mono_16k);
            let filtered = crate::dubbing::filter_vocal_band(&mono_16k, 16_000.0);
            let (detected, pitch) = volume_boss_dsp::detect_voice_pitch_gender(&filtered, 16_000.0);
            eprintln!(
                "locale={locale} expected_male={male} -> detected={detected:?} pitch={pitch:.1} Hz"
            );
            let expected = if male {
                volume_boss_dsp::VoiceGender::Male
            } else {
                volume_boss_dsp::VoiceGender::Female
            };
            assert_eq!(
                detected, expected,
                "Failed for {locale} male={male} (pitch={pitch})"
            );
        }
    }

    #[test]
    fn pitch_shift_wav_deepens_encoded_wav_to_male_pitch() {
        let sr = 24_000_u32;
        let len = (sr as usize) / 2;
        let female_wave: Vec<f32> = (0..len)
            .map(|i| 0.4 * (2.0 * std::f32::consts::PI * 210.0 * (i as f32 / sr as f32)).sin())
            .collect();
        let wav = encode_f32_to_wav(&female_wave, sr, 1).unwrap();
        let shifted_wav = pitch_shift_wav(wav, 0.72).unwrap();
        let (pcm, out_sr, ch) = SynthAudio::Wav(shifted_wav).decode().unwrap();
        assert_eq!(out_sr, sr);
        assert_eq!(ch, 1);
        let (gender, pitch) = volume_boss_dsp::detect_voice_pitch_gender(&pcm, out_sr as f32);
        assert_eq!(gender, volume_boss_dsp::VoiceGender::Male);
        assert!(
            pitch < 165.0,
            "Expected deepened pitch < 165 Hz, got {pitch}"
        );
    }

    #[test]
    fn synth_audio_decodes_float32_and_int24_wav() {
        let mut float_buf = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(
                &mut float_buf,
                hound::WavSpec {
                    channels: 2,
                    sample_rate: 48_000,
                    bits_per_sample: 32,
                    sample_format: hound::SampleFormat::Float,
                },
            )
            .unwrap();
            writer.write_sample(0.25_f32).unwrap();
            writer.write_sample(-0.50_f32).unwrap();
            writer.finalize().unwrap();
        }
        let (samples_f, sr_f, ch_f) = SynthAudio::Wav(float_buf.into_inner()).decode().unwrap();
        assert_eq!(sr_f, 48_000);
        assert_eq!(ch_f, 2);
        assert!((samples_f[0] - 0.25).abs() < 1e-6);
        assert!((samples_f[1] + 0.50).abs() < 1e-6);

        let mut int24_buf = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(
                &mut int24_buf,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 24_000,
                    bits_per_sample: 24,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            writer.write_sample(4_194_304_i32).unwrap(); // +0.5 of 2^23
            writer.finalize().unwrap();
        }
        let (samples_24, sr_24, ch_24) = SynthAudio::Wav(int24_buf.into_inner()).decode().unwrap();
        assert_eq!(sr_24, 24_000);
        assert_eq!(ch_24, 1);
        assert!((samples_24[0] - 0.50).abs() < 1e-4);
    }
}
