use super::*;

#[test]
fn stopped_session_cannot_publish_late_status() {
    let active = Arc::new(AtomicBool::new(true));
    bind_status_session(&active);
    assert!(status_session_is_active());
    active.store(false, Ordering::Release);
    assert!(!status_session_is_active());
    STATUS_SESSION.with(|session| *session.borrow_mut() = None);
}
#[test]
fn saved_provider_labels_round_trip() {
    assert_eq!(TranslationProvider::SERVICES.len(), 21);
    let mut labels = std::collections::HashSet::new();
    assert_eq!(
        TranslationProvider::SERVICES
            .iter()
            .filter(|provider| provider.requires_api_key())
            .count(),
        19
    );
    let mut keys = std::collections::HashSet::new();
    for endpoint in CHAT_ENDPOINTS {
        assert!(keys.insert(endpoint.key_value));
        assert!(keys.insert(endpoint.model_value));
        assert!(!endpoint.default_model.is_empty());
    }
    for provider in TranslationProvider::SERVICES {
        assert!(labels.insert(provider.label()));
        assert_eq!(
            TranslationProvider::from_registry(provider.label()),
            provider
        );
    }
    assert_eq!(TranslationProvider::SERVICES[0], TranslationProvider::Local);
    assert_eq!(
        TranslationProvider::from_registry("AI Studio"),
        TranslationProvider::AiStudio
    );
    assert_eq!(
        TranslationProvider::from_registry("Google Gemini"),
        TranslationProvider::AiStudio
    );
    assert_eq!(
        TranslationProvider::from_registry("Google Cloud Translation"),
        TranslationProvider::Local
    );
    assert_eq!(TranslationProvider::SERVICES[2], TranslationProvider::HuggingFace);
    assert_eq!(TranslationProvider::SERVICES[1], TranslationProvider::OpenRouter);
    assert_eq!(
        TranslationProvider::from_registry("Auto (online)"),
        TranslationProvider::Local
    );
}
#[test]
fn source_language_maps_menu_codes_and_falls_back_to_auto() {
    assert_eq!(source_lang_short("auto"), None);
    assert_eq!(source_lang_short(""), None);
    assert_eq!(source_lang_short("xx-YY"), None);
    assert_eq!(source_lang_short("tr-TR").as_deref(), Some("tr"));
    assert_eq!(source_lang_short("en-GB").as_deref(), Some("en"));
    assert_eq!(source_lang_short("cmn-CN").as_deref(), Some("zh"));
    assert_eq!(source_lang_short("zh-TW").as_deref(), Some("zh-TW"));
    assert_eq!(source_lang_short("yue-HK").as_deref(), Some("zh-HK"));
}

#[test]
fn dub_preview_only_copies_recent_lines_and_keeps_export_intact() {
    let mut state = LiveDubbingState::default();
    state.history = (0..1000)
        .map(|i| (i.to_string(), "İstanbul".to_owned()))
        .collect();
    let (view, more) = history_preview(&state, 24);
    assert!(more);
    assert_eq!(view.history.len(), 24);
    assert_eq!(view.history[0].0, "976");
    assert_eq!(history_preview(&state, 1000).0.history.len(), 1000);
}
#[test]
fn multilingual_translation_entities() {
    assert_eq!(
        clean_html_entities("&Idot;&inodot;&Gbreve;&gbreve;&Scedil;&scedil;"),
        "İıĞğŞş"
    );
}
#[test]
#[ignore = "requires the local M2M100 model"]
fn local_provider_translates_english_dialogue_to_turkish() {
    let translated = translate::translate_text(
        "The train arrives at nine.",
        Some("en"),
        "tr",
        &TranslationSettings::default(),
    )
    .unwrap();
    let translated = translated.to_lowercase();
    assert!(
        translated.contains("tren") && translated.contains("dokuz"),
        "{translated}"
    );
}

#[test]
fn model_picker_filters_groq_and_mistral_models_that_do_not_support_chat() {
    let together = br#"[{"id":"chat-a","type":"chat"},{"id":"pic","type":"image"}]"#;
    assert_eq!(
        parse_chat_model_ids(&together[..], TranslationProvider::TogetherAi).unwrap(),
        ["chat-a"]
    );
    let groq =
        br#"{"data":[{"id":"whisper-large-v3"},{"id":"llama-3.3-70b-versatile","active":true},
            {"id":"inactive-model","active":false}]}"#;
    let mistral =
        br#"{"data":[{"id":"mistral-small-latest","capabilities":{"completion_chat":true}},
            {"id":"embed","capabilities":{"completion_chat":false}}]}"#;
    assert_eq!(
        parse_chat_model_ids(&groq[..], TranslationProvider::Groq).unwrap(),
        ["llama-3.3-70b-versatile"]
    );
    assert_eq!(
        parse_chat_model_ids(&mistral[..], TranslationProvider::Mistral).unwrap(),
        ["mistral-small-latest"]
    );
}

#[test]
fn google_model_page_only_offers_valid_generate_content_models() {
    let page: GoogleModelPage = serde_json::from_str(
        r#"{
            "nextPageToken": "next",
            "models": [
                {"name":"models/gemini-test","supportedGenerationMethods":["generateContent"]},
                {"name":"models/embedding-test","supportedGenerationMethods":["embedContent"]},
                {"name":"models/folder/invalid","supportedGenerationMethods":["generateContent"]}
            ]
        }"#,
    )
    .unwrap();
    let models: Vec<_> = page
        .models
        .iter()
        .filter_map(GoogleModel::generation_model_id)
        .collect();
    assert_eq!(models, ["gemini-test"]);
    assert_eq!(page.next_page_token.as_deref(), Some("next"));
    assert_eq!(
        normalize_gemini_model("models/gemini-2.5-flash-lite"),
        "gemini-2.5-flash-lite"
    );
    assert_eq!(
        normalize_gemini_model("gemini-3.5-flash-lite"),
        DEFAULT_GEMINI_MODEL
    );
    assert_eq!(
        normalize_gemini_model("gemini-3.8-flash"),
        "gemini-3.8-flash"
    );
    let prompt = translation_prompt("Do not lose this ending", Some("en"), "tr");
    assert!(prompt.contains("from en"));
    assert!(prompt.contains("Do not summarize, shorten, omit"));
    assert!(prompt.contains("without censoring, masking, or softening"));
    assert!(prompt.contains("profanity, swear words"));

    let gemini_body: serde_json::Value =
        serde_json::from_str(&gemini_generate_request_body(&prompt)).unwrap();
    let safety = gemini_body["safetySettings"].as_array().unwrap();
    assert_eq!(safety.len(), 4);
    assert!(
        safety
            .iter()
            .all(|entry| entry["threshold"] == "BLOCK_NONE")
    );
}

#[test]
fn microsoft_translator_disables_profanity_masking() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            bytes.push(byte[0]);
        }
        let request = String::from_utf8(bytes).unwrap();
        let content_length = request
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        if content_length > 0 {
            let mut req_body = vec![0_u8; content_length];
            stream.read_exact(&mut req_body).unwrap();
        }
        assert!(
            request.contains("profanityAction=NoAction"),
            "expected profanityAction=NoAction in {request}"
        );
        assert!(request.contains("from=en"));
        assert!(request.contains("to=tr"), "{request}");
        let body = r#"[{"translations":[{"text":"test"}]}]"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        stream.flush().unwrap();
        let _ = stream.shutdown(std::net::Shutdown::Write);
    });
    let translated = translate_microsoft_at(
        &format!("{base}/translate"),
        Some("en"),
        "what the hell",
        "tr",
        "ms-key",
        "westeurope",
    )
    .unwrap();
    assert_eq!(translated, "test");
    worker.join().unwrap();
}

#[test]
fn openai_model_picker_keeps_chat_models_and_removes_duplicate_ids() {
    let list = br#"{"data":[{"id":"gpt-5-mini"},{"id":"gpt-4o-audio-preview"},
            {"id":"text-embedding-3-small"},{"id":"ft:gpt-4.1-mini:org:model:id"},
            {"id":"o3-pro"},{"id":"gpt-5-mini"}]}"#;
    let ids = parse_chat_model_ids(&list[..], TranslationProvider::OpenAi).unwrap();
    assert_eq!(ids, ["ft:gpt-4.1-mini:org:model:id", "gpt-5-mini"]);
}

#[test]
fn custom_model_picker_loads_models_from_the_configured_api() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            bytes.push(byte[0]);
        }
        let request = String::from_utf8(bytes).unwrap();
        assert!(
            request.starts_with("GET /app/v1/models?version=1 HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key\r\n")
        );
        let body = r#"{"data":[{"id":"gemma:4b"},{"id":"llama:8b"}]}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let request = ModelListRequest::Custom {
        endpoint: format!("{base}/app/v1/chat/completions?version=1"),
        key: "test-key".to_owned(),
    };
    assert_eq!(request.fetch().unwrap(), ["gemma:4b", "llama:8b"]);
    worker.join().unwrap();
    assert!(matches!(
        custom_models_url(&format!("{base}/translate")),
        Err(ModelListError::Unsupported)
    ));
    assert!(custom_models_url("http://localhost:11434@example.com/v1/chat/completions").is_err());
}

#[test]
#[ignore = "requires an installed Windows speech voice"]
fn installed_voice_produces_decodable_audio() {
    let locale = windows::Media::SpeechSynthesis::SpeechSynthesizer::DefaultVoice()
        .unwrap()
        .Language()
        .unwrap()
        .to_string();
    let wav = speech::installed_voice("Volume Tools", &locale, false, "+10%").unwrap();
    let (samples, rate, channels) = SynthAudio::Wav(wav).decode().unwrap();
    assert!(rate > 0 && channels > 0 && samples.iter().any(|s| s.abs() > 0.001));
}
#[test]
fn disabled_dubbing_cancels_before_opening_a_device() {
    let active = AtomicBool::new(false);
    assert!(
        play_pcm_wasapi_cancellable(&[0.5; 16], 48_000, 1, || !active.load(Ordering::Acquire))
            .is_ok()
    );
}

#[test]
fn translator_provider_responses_and_endpoint_policy_are_parsed_safely() {
    let gemini = r#"{"candidates":[{"content":{"parts":[{"text":"Bonjour"}]}}]}"#;
    assert_eq!(parse_gemini_text(gemini).as_deref(), Some("Bonjour"));

    let custom = r#"{"choices":[{"message":{"content":"Hola"}}]}"#;
    assert_eq!(parse_custom_text(custom).as_deref(), Some("Hola"));
    let reasoned = custom.replace("Hola", "<think>reasoning</think> Hola");
    assert_eq!(parse_custom_text(&reasoned).as_deref(), Some("Hola"));
    assert_eq!(parse_custom_text(&custom.replace("Hola", "<think>unfinished")), None);

    let deepl = r#"{"translations":[{"text":" Merhaba "}]}"#;
    assert_eq!(
        translation_result(deepl, "/translations/0/text").as_deref(),
        Some("Merhaba")
    );
    let microsoft = r#"[{"translations":[{"text":"Merhaba","to":"tr"}]}]"#;
    assert_eq!(
        translation_result(microsoft, "/0/translations/0/text").as_deref(),
        Some("Merhaba")
    );
    assert_eq!(
        translation_result("{\"translations\":[]}", "/translations/0/text"),
        None
    );

    assert!(custom_endpoint_is_allowed(
        "https://api.example.com/v1/chat/completions"
    ));
    assert!(custom_endpoint_is_allowed(
        "http://127.0.0.1:11434/v1/chat/completions"
    ));
    assert!(custom_endpoint_is_allowed(
        "http://localhost:1234/v1/chat/completions"
    ));
    assert!(!custom_endpoint_is_allowed(
        "http://example.com/v1/chat/completions"
    ));
    assert!(!custom_endpoint_is_allowed("file:///tmp/translator"));
}

#[test]
fn translation_service_credentials_and_languages() {
    assert_eq!(
        deepl_endpoint("free-key:fx"),
        "https://api-free.deepl.com/v2/translate"
    );
    assert_eq!(
        deepl_endpoint("pro-key"),
        "https://api.deepl.com/v2/translate"
    );
    assert_eq!(deepl_language("en"), "EN-US");
    assert_eq!(deepl_language("pt"), "PT-BR");
    assert_eq!(deepl_language("zh"), "ZH-HANS");
    assert_eq!(deepl_language("tr"), "TR");
    assert!(require_service_key("", TranslationProvider::OpenAi).is_err());
    assert!(require_service_key("key\r\ninvalid", TranslationProvider::OpenAi).is_err());
    assert_eq!(
        microsoft_region(" westeurope ").unwrap(),
        Some("westeurope")
    );
    assert_eq!(microsoft_region("").unwrap(), None);
    assert!(microsoft_region("west europe").is_err());
}
#[test]
fn mask_strength_uses_auto_without_changing_saved_preferences() {
    assert!(
        effective_mask_percent(0) >= 90,
        "Auto must suppress the original centered voice so Dub is not heard as an echo"
    );
    assert_eq!(effective_mask_percent(0), DEFAULT_MASK_PERCENT);
    assert_eq!(effective_mask_percent(1), 1);
    assert_eq!(effective_mask_percent(50), 50);
    assert_eq!(effective_mask_percent(100), 100);
    assert_eq!(effective_mask_percent(200), 100);
}
#[test]
fn test_speech_speed_setting_reads_and_writes() {
    let original = get_speech_speed_percent();
    save_speech_speed_percent(0); // 0 selects automatic speech speed.
    assert_eq!(get_speech_speed_percent(), 0);
    assert!((get_speech_speed_factor() - 1.00).abs() < 1e-4);
    save_speech_speed_percent(135);
    assert_eq!(get_speech_speed_percent(), 135);
    assert!((get_speech_speed_factor() - 1.35).abs() < 1e-4);
    save_speech_speed_percent(250); // Clamped to 200
    assert_eq!(get_speech_speed_percent(), 200);
    assert!((get_speech_speed_factor() - 2.00).abs() < 1e-4);
    save_speech_speed_percent(30); // Below 50, clamped to 50
    assert_eq!(get_speech_speed_percent(), 50);
    assert!((get_speech_speed_factor() - 0.50).abs() < 1e-4);
    save_speech_speed_percent(original); // Restore
}

#[test]
fn original_audio_ducking_setting_uses_auto_and_clamps() {
    let original=get_mask_percent();
    for p in [0,1,75,100,200] {
        save_mask_percent(p);
        assert_eq!(get_mask_percent(),p.min(100));
    }
    save_mask_percent(original);
}

#[test]
fn dubbing_boost_is_audible_and_preserves_the_voice_waveform() {
    let mut unity = vec![0.05, -0.4, 0.9];
    apply_dubbing_output_dynamics(&mut unity, 1.0, 0.98);
    assert!((unity[0] - 0.05).abs() < 1e-6);
    assert!((unity[1] + 0.4).abs() < 1e-6);
    assert!((unity[2] - 0.9).abs() < 1e-6);

    let mut boosted = vec![0.05, -0.4, 0.9];
    apply_dubbing_output_dynamics(&mut boosted, 2.0, 0.98);
    let linked_gain = boosted[0] / unity[0];
    assert!(linked_gain > 1.0);
    assert!((boosted[1] / unity[1] - linked_gain).abs() < 1e-5);
    assert!((boosted[2] / unity[2] - linked_gain).abs() < 1e-5);
    assert!(boosted.iter().all(|sample| sample.abs() <= 0.98));

    let mut attenuated = vec![0.8, -0.8];
    apply_dubbing_output_dynamics(&mut attenuated, 0.5, 0.98);
    assert!((attenuated[0] - 0.4).abs() < 1e-6);
    assert!((attenuated[1] + 0.4).abs() < 1e-6);

    for gain in [0.5, 1., 2.] {
        let mut loud = [2.4, -0.6, f32::NAN, f32::INFINITY];
        apply_dubbing_output_dynamics(&mut loud, gain, 0.98);
        assert!((loud[0] - 0.98).abs() < 1e-6);
        assert_eq!(loud[0], -4. * loud[1]);
        assert_eq!(loud[2..], [0., 0.]);
    }
}

#[test]
fn dubbed_speech_lifts_quiet_phrases_and_leaves_headroom_for_the_bed() {
    for amplitude in [0., 0.0001, 0.03, 1.6] {
        let mut samples: Vec<f32> = (0..4800)
            .flat_map(|i| {
                let s = if i % 4 < 2 { amplitude } else { -amplitude };
                [s, -s * 0.5]
            }).collect();
        prepare_dubbed_speech(&mut samples, 2, 48000);
        let peak = volume_tools_router::measure_peak(&samples, 2).true_peak;
        assert!(peak <= 0.76001);
        assert_eq!(samples[0], 0.);
        assert_eq!(samples.last(), Some(&0.));
        assert!(samples.chunks_exact(2).all(|f| f[1] == -0.5 * f[0]));
        if amplitude <= 0.0001 {
            assert_eq!(samples[4800], amplitude);
        } else if amplitude < 0.1 {
            assert!((samples[4800] - amplitude * 2.).abs() < 1e-6);
        } else {
            assert!(peak > 0.75);
        }
    }
}

#[test]
fn float_render_boundary_never_sends_clipping_spikes_to_the_audio_device() {
    let mut output = [0.0_f32; 2];
    write_frames_to_buffer(
        output.as_mut_ptr().cast(),
        0,
        2,
        1,
        SampleFormat::Float32,
        &[1.0],
        |frame| if frame == 0 { 1.4 } else { -1.4 },
    );
    assert_eq!(output, [0.98, -0.98]);
}
#[test]
fn test_anti_pop_micro_fades() {
    let mut samples = vec![1.0_f32; 4800]; // 100ms of audio at 48kHz
    apply_anti_pop_enveloping(&mut samples, 1, 48000);

    assert!(samples[0].abs() < 1e-4, "First sample must taper to zero");
    assert!(samples[100] > samples[0]);
    assert!((samples[2400] - 1.0).abs() < 1e-4);
    assert!(
        samples[samples.len() - 1].abs() < 1e-4,
        "Last sample must taper to zero"
    );
}
#[test]
fn dubbing_capture_leveler_stabilizes_quiet_loud_and_fluctuating_speech() {
    let rms = |buf: &[f32]| -> f32 {
        (buf.iter().map(|&s| s * s).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    };

    // Pure silence and sub-threshold rumble must be rejected.
    assert!(level_dubbing_speech(&vec![0.0; 3200], 16000.0).is_none());
    assert!(level_dubbing_speech(&vec![0.00005; 3200], 16000.0).is_none());

    // Quiet 250 Hz voice (0.005 peak) and loud 250 Hz voice (0.75 peak) must reach a steady, high level.
    let make_tone = |amp: f32, len: usize| -> Vec<f32> {
        (0..len)
            .map(|i| amp * (2.0 * std::f32::consts::PI * 250.0 * i as f32 / 16000.0).sin())
            .collect()
    };
    let quiet_out = level_dubbing_speech(&make_tone(0.005, 8000), 16000.0).unwrap();
    let mut dirty = make_tone(0.005, 8000);
    dirty[0] = f32::NAN;
    dirty[300] = f32::INFINITY;
    let cleaned = level_dubbing_speech(&dirty, 16000.0).unwrap();
    assert!(cleaned.iter().all(|sample| sample.is_finite()));
    assert!(rms(&cleaned[1600..]) > 0.16);
    let whisper_out = level_dubbing_speech(&make_tone(0.0008, 8000), 16000.0).unwrap();
    let loud_out = level_dubbing_speech(&make_tone(0.75, 8000), 16000.0).unwrap();
    let quiet_rms = rms(&quiet_out[1600..]);
    let whisper_rms = rms(&whisper_out[1600..]);
    let loud_rms = rms(&loud_out[1600..]);
    assert!(
        (0.16..=0.28).contains(&quiet_rms),
        "quiet speech was not lifted to target level: {quiet_rms}"
    );
    assert!(
        (0.16..=0.28).contains(&whisper_rms),
        "whisper speech (0.0008 peak) was not boosted to target level: {whisper_rms}"
    );
    assert!(
        (0.16..=0.28).contains(&loud_rms),
        "loud speech was not leveled to target level: {loud_rms}"
    );
    assert!(
        quiet_out
            .iter()
            .chain(loud_out.iter())
            .all(|&s| s.abs() <= 0.98)
    );

    // Fluctuating clip with an early quiet half, a loud half, and a transient spike stays steady.
    let mut mixed = make_tone(0.015, 8000);
    mixed.extend(make_tone(0.70, 8000));
    mixed[10_000] = 0.95;
    let leveled = level_dubbing_speech(&mixed, 16000.0).unwrap();
    let first_half_rms = rms(&leveled[1600..7500]);
    let second_half_rms = rms(&leveled[11_000..15_500]);
    assert!(
        (0.16..=0.28).contains(&first_half_rms),
        "quiet half stayed too quiet: {first_half_rms}"
    );
    assert!(
        (0.16..=0.28).contains(&second_half_rms),
        "loud half drifted too far: {second_half_rms}"
    );
    assert!(leveled.iter().all(|&s| s.abs() <= 0.98));

    // 48 kHz stereo input (quiet 250 Hz voice + >8 kHz ultrasonic content) downsamples cleanly
    // with 4th-order anti-aliasing and levels to the exact same steady target RMS.
    let mut stereo_48k = Vec::with_capacity(24_000 * 2);
    for i in 0..24_000 {
        let t = i as f32 / 48_000.0;
        let voice = 0.01 * (2.0 * std::f32::consts::PI * 250.0 * t).sin();
        let ultra = 0.005 * (2.0 * std::f32::consts::PI * 14_000.0 * t).sin();
        let sample = voice + ultra;
        stereo_48k.push(sample);
        stereo_48k.push(sample);
    }
    let mut mono_16k = Vec::new();
    resample_to_16k_mono(&stereo_48k, 2, 48_000, &mut mono_16k);
    assert_eq!(mono_16k.len(), 8_000);
    let leveled_from_48k = level_dubbing_speech(&mono_16k, 16_000.0).unwrap();
    let leveled_48k_direct = level_dubbing_speech(
        &(0..24_000)
            .map(|i| 0.01 * (2.0 * std::f32::consts::PI * 250.0 * i as f32 / 48_000.0).sin())
            .collect::<Vec<_>>(),
        48_000.0,
    )
    .unwrap();
    assert!((0.16..=0.28).contains(&rms(&leveled_from_48k[1600..])));
    assert!((0.16..=0.28).contains(&rms(&leveled_48k_direct[4800..])));
}

#[test]
#[ignore = "Requires a Windows playback device. Sends 100 ms of silence only."]
fn wasapi_silent_render() {
    play_pcm_wasapi_cancellable(&[0.; 2400], 24000, 1, || false).unwrap();
}

#[test]
fn quick_model_compatibility() {
    use models::*;
    let mut c = Choices { asr: Asr::Tiny, mt: Mt::OpusTrEn, voice: Voice::F1 };
    assert!(c.validate(None, "en-US").is_ok());
    assert!(c.validate(Some("de"), "en-US").is_err());
    assert!(c.validate(None, "tr-TR").is_err());
    let cfg=TranslationSettings { provider:TranslationProvider::Local, local:c, ..Default::default() };
    assert!(translate::translate_text("test",Some("tr"),"tr",&cfg).is_err());
    c.asr = Asr::TinyEn;
    assert!(c.validate(None, "en-US").is_err());
    c.mt = Mt::Hy;
    c.voice = Voice::V2F1;
    assert!(c.validate(None, "tr-TR").is_err());
    let cfg=TranslationSettings { provider:TranslationProvider::Local, local:c, ..Default::default() };
    assert_eq!(translate::translate_text("test",Some("tr"),"tr",&cfg).unwrap(), "test");
    for voice in Voice::PICKS {
        c.voice = voice;
        let supported = voice.archive().map_or(!voice.v2() && voice != Voice::PokkaMini, |p| p.supports("tr-TR"));
        assert_eq!(c.validate(Some("en"), "tr-TR").is_ok(), supported);
    }
}

#[test]
fn every_opus_pair_has_source_and_target_menu_entries() {
    for (model, _, _) in models::Mt::MENU {
        if let Some(pair) = model.pair() {
            assert!(
                crate::languages::TARGET_LANGUAGES
                    .iter()
                    .any(|(tag, _, _)| super::models::language_code(tag) == pair.source),
                "missing source language for {model:?}"
            );
            assert!(
                crate::languages::TARGET_LANGUAGES
                    .iter()
                    .any(|(tag, _, _)| super::models::language_code(tag) == pair.target),
                "missing target language for {model:?}"
            );
        }
    }
}

#[test]
fn local_model_validation_and_test_languages_use_the_same_pair() {
    let settings = TranslationSettings {
        provider: TranslationProvider::Local,
        local: models::Choices {
            mt: models::Mt::OpusEnCs,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        super::resolve_local_languages(&settings, None, "cs-CZ").unwrap(),
        ("en".to_owned(), "cs".to_owned())
    );
    assert!(super::resolve_local_languages(&settings, None, "fi-FI").is_err());
    assert!(super::resolve_local_languages(&settings, Some("de"), "cs-CZ").is_err());
}

#[test]
#[ignore = "Run prepare_quick_picks first. Tests real offline translations."]
fn exercise_quick_translations() {
    let mut failures = Vec::new();
    let mut settings = TranslationSettings { provider: TranslationProvider::Local, ..Default::default() };
    for id in models::Mt::PICKS {
        settings.local.mt = id;
        let dst = match id {
            models::Mt::Plamo | models::Mt::Tower => "de",
            models::Mt::Tri => "zh",
            _ => "tr",
        };
        let expected = match dst {
            "zh" => "站",
            "ar" => "محط",
            "de" => "bahnhof",
            "es" => "estación",
            "fr" => "gare",
            "it" => "stazione",
            "en" => "station",
            "tr" => "istasyon",
            "fi" => "asema",
            "cs" => "nádraží",
            "ru" => "вокзал",
            _ => unreachable!(),
        };

        let target = crate::languages::TARGET_LANGUAGES
            .iter()
            .find(|(tag, _, _)| models::language_code(tag) == dst)
            .unwrap()
            .0;
        match test_translation_for(&settings, None, target) {
            Ok(s) if s.to_lowercase().contains(expected) => eprintln!("Translated {id:?}"),
            Ok(_) => failures.push(format!("{id:?} unexpected translation")),
            Err(e) => failures.push(format!("{id:?} {e}")),
        }
    }
    local::release();
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn provider_tests_require_configuration_before_requests() {
    for provider in TranslationProvider::SERVICES {
        let settings = TranslationSettings { provider, ..Default::default() };
        assert_eq!(validate_provider(&settings).is_ok(),
            matches!(provider, TranslationProvider::Local));
    }
}

thread_local! {
    static EXPECT_PROVIDER: std::cell::Cell<Option<TranslationProvider>> = const { std::cell::Cell::new(None) };
}

// Inspect the real dispatch, URL, authentication and response parsing. This
// interceptor only exists in tests and never forwards an HTTP request.
pub(super) fn provider_fixture() -> Option<&'static ureq::Agent> {
    EXPECT_PROVIDER.get()?;
    static MOCK: OnceLock<ureq::Agent> = OnceLock::new();
    Some(MOCK.get_or_init(|| ureq::builder().middleware(
        |request: ureq::Request, _next: ureq::MiddlewareNext| {
            use TranslationProvider::*;
            let provider = EXPECT_PROVIDER.get().unwrap();
            let url = url::Url::parse(request.url()).unwrap();
            let (host,auth,reply) = match provider {
                AiStudio => ("generativelanguage.googleapis.com", Some(("x-goog-api-key","fixture")),
                    r#"{"candidates":[{"content":{"parts":[{"text":"Merhaba"}]}}]}"#),
                Microsoft => ("api.cognitive.microsofttranslator.com", Some(("Ocp-Apim-Subscription-Key","fixture")),
                    r#"[{"translations":[{"text":"Merhaba"}]}]"#),
                DeepL => ("api.deepl.com", Some(("Authorization","DeepL-Auth-Key fixture")),
                    r#"{"translations":[{"text":"Merhaba"}]}"#),
                _ => {
                    let host = match provider {
                        HuggingFace => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "router.huggingface.co"
                        }
                        OpenRouter => "openrouter.ai", OpenAi => "api.openai.com", Mistral => "api.mistral.ai", Groq => "api.groq.com",
                        DeepSeek => "api.deepseek.com", Custom => "example.invalid",
                        Cerebras => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "api.cerebras.ai"
                        },
                        SambaNova => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "api.sambanova.ai"
                        },
                        TogetherAi => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "api.together.ai"
                        },
                        FireworksAi => {
                            assert_eq!(url.path(), "/inference/v1/chat/completions");
                            "api.fireworks.ai"
                        },
                        Nvidia => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "integrate.api.nvidia.com"
                        },
                        DeepInfra => {
                            assert_eq!(url.path(), "/v1/openai/chat/completions");
                            "api.deepinfra.com"
                        },
                        Zai => {
                            assert_eq!(url.path(), "/api/paas/v4/chat/completions");
                            "api.z.ai"
                        },
                        Cohere => {
                            assert_eq!(url.path(), "/compatibility/v1/chat/completions");
                            "api.cohere.ai"
                        },
                        MiniMax => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "api.minimax.io"
                        },
                        Scaleway => {
                            assert_eq!(url.path(), "/v1/chat/completions");
                            "api.scaleway.ai"
                        },
                        _ => panic!("Unexpected network request"),
                    };
                    assert!(url.path().ends_with("/chat/completions"));
                    (host,Some(("Authorization","Bearer fixture")),r#"{"choices":[{"message":{"content":"Merhaba"}}]}"#)
                }
            };
            assert_eq!(url.host_str(),Some(host));
            assert_eq!(url.scheme(),"https");
            if let Some((header,value))=auth {assert_eq!(request.header(header),Some(value));}
            Ok(ureq::Response::new(200,"OK",reply).unwrap())
        }).build()))
}

#[test]
fn provider_dispatch_with_synthetic_responses() {
    for provider in TranslationProvider::SERVICES {
        if provider == TranslationProvider::Local {continue;}
        EXPECT_PROVIDER.set(Some(provider));
        let mut s=TranslationSettings {
            provider, gemini_api_key:"fixture".into(), deepl_api_key:"fixture".into(),
            microsoft_api_key:"fixture".into(), custom_api_key:"fixture".into(),
            custom_endpoint:"https://example.invalid/v1/chat/completions".into(),
            custom_model:"demo".into(),..Default::default()
        };
        if let Some(chat) = s.chat_settings_mut(provider) {
            chat.api_key = "fixture".into();
        }
        let result = test_translation_for(&s, Some("en"), "tr-TR").unwrap();
        assert!(result.ends_with("Merhaba"), "{provider:?}");
        EXPECT_PROVIDER.set(None);
    }
}

#[test]
fn test_examples_cover_the_language_menu() {
    for (locale, _, _) in crate::languages::TARGET_LANGUAGES {
        assert!(
            translation_sample(&source_lang_short(locale).unwrap()).is_ok(),
            "{locale}"
        );
    }
    let c = models::Choices::default();
    assert!(c.validate(Some("xx"), "tr-TR").is_err());
    assert!(c.validate(None, "xx-XX").is_err());
}

#[test]
fn every_playback_format_writes_only_center_on_surround_outputs() {
    use windows::Win32::Media::Audio::WAVEFORMATEXTENSIBLE;
    for mask in [0x3fu32, 0x60f, 0x63f, 0x560f, 0x2860f, 0x2d63f] {
        let mut ext = WAVEFORMATEXTENSIBLE::default();
        ext.Format.wFormatTag = 0xfffe;
        ext.Format.nChannels = mask.count_ones() as u16;
        ext.Format.cbSize = 22;
        ext.dwChannelMask = mask;
        let channels = mask.count_ones() as usize;
        let positions = unsafe { wave_channel_mask(&ext.Format) };
        assert_eq!(positions, Some(mask));
        let gains = volume_tools_router::dialogue_channel_gains(channels, positions);
        for (fmt, bytes) in [
            (SampleFormat::Float32, 4),
            (SampleFormat::Int16, 2),
            (SampleFormat::Int24Packed, 3),
            (SampleFormat::Int32, 4),
        ] {
            let mut buf = [u32::MAX; 24];
            write_frames_to_buffer(buf.as_mut_ptr().cast(), 0, 2, channels, fmt, &gains, |i| {
                if i == 0 { 0.5 } else { -0.5 }
            });
            let data = buf.map(u32::to_le_bytes);
            for (i, sample) in data.as_flattened()[..2 * channels * bytes]
                .chunks_exact(bytes)
                .enumerate()
            {
                assert_eq!(sample.iter().any(|&b| b != 0), i % channels == 2);
            }
        }
    }
}
