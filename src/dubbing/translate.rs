//! Every request uses the language pair captured with the audio.
//! Never re-read registry settings in a provider or silently switch a paid provider.
use super::*;
use serde_json::json;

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
    fn do_not_speak_errors_or_untranslated_phrases() {
        assert!(checked("Open the door.", "Open the door.").is_err());
        assert!(checked("Hello", "<html>error").is_err());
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
