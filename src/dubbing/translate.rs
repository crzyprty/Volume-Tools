//! Every request uses the language pair captured with the audio.
//! Never re-read registry settings in a provider or silently switch a paid provider.
use super::*;
use serde_json::{Value, json};
use std::io::Read;

fn google_tag(code: &str) -> &str {
    match code {
        "zh" => "zh-CN",
        "zh-HK" => "zh-TW",
        other => other,
    }
}

fn checked(input: &str, result: &str) -> Result<String, String> {
    let result = result.trim();
    let lower = result.to_lowercase();
    if result.is_empty()
        || result.contains(['\0', '\u{fffd}'])
        || lower.starts_with("mymemory warning")
        || lower.starts_with("mymemory error")
        || lower.starts_with("<!doctype")
        || lower.starts_with("<html")
        || lower.starts_with("query length limit exceeded")
        || result.chars().count() > input.chars().count().saturating_mul(8) + 80
    {
        return Err("Translation service returned invalid text.".into());
    }
    // Names, brand names and numbers legitimately stay unchanged.
    if input
        .split_whitespace()
        .filter(|s| s.chars().any(char::is_alphabetic))
        .count()
        >= 3
        && input.to_lowercase() == lower
    {
        return Err("Service returned the original sentence. Check the source language.".into());
    }
    Ok(result.to_owned())
}

fn request_json(request: ureq::Request, service: &str) -> Result<Value, String> {
    let response = request
        .timeout(Duration::from_secs(4))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("{service} HTTP {code}"),
            _ => format!("{service} is unreachable"),
        })?;
    serde_json::from_reader(response.into_reader().take(262144))
        .map_err(|_| format!("Invalid response from {service}"))
}

fn google(text: &str, src: &str, dst: &str) -> Result<String, String> {
    let body = request_json(
        http_agent()
            .get("https://translate.googleapis.com/translate_a/single")
            .query("client", "gtx")
            .query("sl", google_tag(src))
            .query("tl", google_tag(dst))
            .query("dt", "t")
            .query("q", text),
        "Google",
    )?;
    let mut out = String::new();
    for part in body[0].as_array().ok_or("Missing translation")? {
        out.push_str(part[0].as_str().ok_or("Incomplete translation")?);
    }
    checked(text, &clean_html_entities(&out))
}

fn memory_result(body: &Value, text: &str) -> Result<String, String> {
    if body["quotaFinished"] == true
        || body["responseStatus"] == 429
        || body["responseStatus"] == "429"
    {
        return Err("MyMemory quota reached. Select another translator in Settings.".into());
    }
    if body["responseStatus"] != 200 && body["responseStatus"] != "200" {
        return Err("MyMemory could not translate this language pair.".into());
    }
    let data = &body["responseData"];
    // Fuzzy translation memories can substitute a different sentence or number.
    if data["match"].as_f64().is_some_and(|score| score < 0.80) {
        return Err("MyMemory returned only a partial match.".into());
    }
    let result = data["translatedText"]
        .as_str()
        .ok_or("Missing translation")?;
    checked(text, &clean_html_entities(result))
}

fn memory(mut text: &str, src: &str, dst: &str) -> Result<String, String> {
    let mut out = Vec::new();
    while !text.is_empty() {
        let (piece, tail) = text.split_at(translation_chunk_end(text));
        let body = request_json(
            http_agent()
                .get("https://api.mymemory.translated.net/get")
                .query("langpair", &format!("{src}|{dst}"))
                .query("q", piece),
            "MyMemory",
        )?;
        out.push(memory_result(&body, piece)?);
        text = tail.trim_start();
    }
    Ok(out.join(" "))
}

fn automatic(text: &str, src: &str, dst: &str) -> Result<String, String> {
    static RETRY: Mutex<Option<Instant>> = Mutex::new(None);
    let cooling = RETRY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| t > Instant::now());
    if cooling {
        return memory(text, src, dst).or_else(|failed| google(text, src, dst).map_err(|_| failed));
    }
    match google(text, src, dst) {
        Ok(out) => Ok(out),
        Err(err) => {
            *RETRY.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Instant::now() + Duration::from_secs(45));
            memory(text, src, dst).map_err(|e| format!("{err}. {e}"))
        }
    }
}

pub(super) fn translate_text(
    text: &str,
    source: Option<&str>,
    dst: &str,
    cfg: &TranslationSettings,
) -> Result<String, String> {
    use TranslationProvider::*;
    let text = text.trim();
    let src = source
        .filter(|s| !s.is_empty() && *s != "auto")
        .ok_or("Source language unknown. Choose a source language.")?;
    if text.is_empty() {
        return Err("No spoken text".into());
    }
    if cfg.provider == Local && let Some(pair) = cfg.local.mt.pair() {
        if src.split('-').next()!=Some(pair.source) || dst.split('-').next()!=Some(pair.target) {
            return Err(format!("This model requires {} to {}.", pair.source, pair.target));
        }
    }
    if src.eq_ignore_ascii_case(dst) {
        return Ok(text.to_owned());
    }
    let provider = cfg.provider;
    let output = match provider {
        Auto => automatic(text, src, dst),
        Local => super::local::translate(text, src, dst, cfg.local.mt),
        AiStudio => translate_ai_studio(text, Some(src), dst, cfg),
        Custom => translate_custom(text, Some(src), dst, cfg),
        Microsoft => translate_microsoft_at(
            "https://api.cognitive.microsofttranslator.com/translate",
            Some(src),
            text,
            dst,
            require_service_key(&cfg.microsoft_api_key, provider)?,
            &cfg.microsoft_region,
        ),
        Google => request_text_translation(
            http_agent()
                .post("https://translation.googleapis.com/language/translate/v2")
                .set(
                    "X-Goog-Api-Key",
                    require_service_key(&cfg.google_cloud_key, provider)?,
                ),
            json!({"q": text,"source":google_tag(src),"target":google_tag(dst),"format":"text"}),
            "/data/translations/0/translatedText",
            provider,
        )
        .map(|s| clean_html_entities(&s)),
        DeepL => {
            let key = require_service_key(&cfg.deepl_api_key, provider)?;
            let from = src.split('-').next().unwrap_or(src).to_ascii_uppercase();
            request_text_translation(
                http_agent()
                    .post(deepl_endpoint(key))
                    .set("Authorization", &format!("DeepL-Auth-Key {key}")),
                json!({"text":[text],"source_lang":from,"target_lang":deepl_language(dst)}),
                "/translations/0/text",
                provider,
            )
        }
        OpenAi | Groq | Mistral | DeepSeek => {
            let i = provider.chat_index().ok_or("Unknown provider")?;
            let chat = &cfg.chat[i];
            translate_chat(
                &format!("{}/chat/completions", CHAT_ENDPOINTS[i].base),
                chat.model.trim(),
                require_service_key(&chat.api_key, provider)?,
                &translation_prompt(text, Some(src), dst),
                provider,
            )
        }
    }?;
    checked(text, &output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn do_not_speak_errors_fuzzy_matches_or_untranslated_phrases() {
        for (s, score) in [
            ("MYMEMORY WARNING: limit", 1.0),
            ("Open the door.", 0.85),
            ("Kapıyı kapat.", 0.72),
        ] {
            let packet =
                json!({"responseStatus":200,"responseData":{"translatedText":s,"match":score}});
            assert!(memory_result(&packet, "Open the door.").is_err());
        }
        assert!(memory_result(&json!({"responseStatus":200,"quotaFinished":true,"responseData":{"translatedText":"OK"}}),"OK").is_err());
        assert_eq!(checked("Berlin", "Berlin").unwrap(), "Berlin");
    }
    #[test]
    fn preserve_same_language_without_contacting_provider() {
        let text = "İğdır'da saat 12.30, değil mi?";
        assert_eq!(
            translate_text(text, Some("tr"), "tr", &TranslationSettings::default()).unwrap(),
            text
        );
        assert!(translate_text(text, None, "tr", &TranslationSettings::default()).is_err());
    }
}
