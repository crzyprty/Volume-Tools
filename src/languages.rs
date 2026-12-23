//! Language table shared by the UI (target/source menus) and the dubbing engine.

/// (registry code, menu label, hover description)
pub const TARGET_LANGUAGES: [(&str, &str, &str); 31] = [
    ("en-US", "English", "English • United States"),
    ("tr-TR", "Turkish", "Turkish • Turkey"),
    ("en-GB", "English (UK)", "English • United Kingdom"),
    ("ja-JP", "Japanese", "Japanese • Japan"),
    ("cmn-CN", "Chinese (Mandarin)", "Chinese (Mandarin) • China"),
    (
        "zh-TW",
        "Chinese (Traditional)",
        "Chinese (Traditional) • Taiwan",
    ),
    ("yue-HK", "Cantonese", "Cantonese • Hong Kong"),
    ("ko-KR", "Korean", "Korean • South Korea"),
    ("th-TH", "Thai", "Thai • Thailand"),
    ("vi-VN", "Vietnamese", "Vietnamese • Vietnam"),
    ("ms-MY", "Malay", "Malay • Malaysia"),
    (
        "tl-PH",
        "Filipino (Tagalog)",
        "Filipino (Tagalog) • Philippines",
    ),
    ("id-ID", "Indonesian", "Indonesian • Indonesia"),
    ("de-DE", "German", "German • Germany"),
    ("fr-FR", "French", "French • France"),
    ("es-ES", "Spanish", "Spanish • Spain"),
    ("it-IT", "Italian", "Italian • Italy"),
    ("ru-RU", "Russian", "Russian • Russia"),
    ("ar-SA", "Arabic", "Arabic • Saudi Arabia"),
    ("pt-BR", "Portuguese", "Portuguese • Brazil"),
    ("az-AZ", "Azerbaijani", "Azerbaijani • Azerbaijan"),
    ("kk-KZ", "Kazakh", "Kazakh • Kazakhstan"),
    ("uz-UZ", "Uzbek", "Uzbek • Uzbekistan"),
    ("hi-IN", "Hindi", "Hindi • India"),
    ("nl-NL", "Dutch", "Dutch • Netherlands"),
    ("pl-PL", "Polish", "Polish • Poland"),
    ("sv-SE", "Swedish", "Swedish • Sweden"),
    ("uk-UA", "Ukrainian", "Ukrainian • Ukraine"),
    ("el-GR", "Greek", "Greek • Greece"),
    ("cs-CZ", "Czech", "Czech • Czechia"),
    ("fi-FI", "Finnish", "Finnish • Finland"),
];

/// Registry value for the spoken source language. `"auto"` (or missing/unknown) = auto-detect.
pub const SOURCE_LANGUAGE_VALUE: &str = "SourceLanguage";
pub const SOURCE_LANGUAGE_AUTO: &str = "auto";
