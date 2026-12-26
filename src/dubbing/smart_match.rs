// The saved choices stay authoritative until the user changes speech or languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SmartMatch {
    pub enabled: bool,
    pub keep_mt: bool,
    pub keep_voice: bool,
}

impl Default for SmartMatch {
    fn default() -> Self {
        Self {
            enabled: true,
            keep_mt: false,
            keep_voice: false,
        }
    }
}

impl SmartMatch {
    pub(super) fn read(key: &winreg::RegKey) -> Self {
        key.get_value::<String, _>("SmartMatchV1")
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub(super) fn save(self, key: &winreg::RegKey) -> Result<(), String> {
        let raw = serde_json::to_string(&self).map_err(|e| e.to_string())?;
        key.set_value("SmartMatchV1", &raw)
            .map_err(|e| format!("Smart Match: {e}"))
    }

    pub fn apply(self, choices: &mut Choices, source: Option<&str>, target: &str) {
        if !self.enabled {
            return;
        }
        let mut mem = Memory {
            size: std::mem::size_of::<Memory>() as u32,
            ..Default::default()
        };
        unsafe { GlobalMemoryStatusEx(&mut mem) };
        self.suggest(
            choices,
            source,
            target,
            mem.total,
            std::thread::available_parallelism().map_or(4, usize::from),
            device().0,
        );
    }

    fn suggest(
        self,
        c: &mut Choices,
        source: Option<&str>,
        target: &str,
        ram: u64,
        threads: usize,
        gpu: bool,
    ) {
        use Asr::*;
        let tier = match c.asr {
            LargeV3 | LargeV2 | QwenLarge | Cohere | OmniLarge => 3,
            LargeV3Turbo | Turbo | LargeV3Q5 | LargeV2Q5 | Qwen | ParakeetV3 => 2,
            Medium | Small | Omni | Dolphin | Sense => 1,
            _ => 0,
        };
        // Leave room for recognition, synthesis and the desktop on CPU-only systems.
        let capacity = if threads >= 8 && ram >= (if gpu { 15 } else { 23 }) * GIB {
            3
        } else if threads >= 6 && ram >= 11 * GIB {
            2
        } else if threads >= 4 && ram >= 7 * GIB {
            1
        } else {
            0
        };
        let level = tier.min(capacity);
        if !self.keep_mt {
            c.mt = match level {
                3 => Mt::Hy7,
                2 => Mt::Hy,
                _ if source.is_some()
                    && Mt::Opus.route(source, target).pair().is_some()
                    && capacity == 0 =>
                {
                    Mt::Opus
                }
                _ => Mt::M2M,
            };
        }
        if !self.keep_voice {
            let order = match level {
                3 => [Voice::Pokka, Voice::Supertonic, Voice::Windows],
                2 => [Voice::Supertonic, Voice::Pokka, Voice::Windows],
                1 => [Voice::PokkaMini, Voice::Supertonic, Voice::Windows],
                _ => [Voice::Windows; 3],
            };
            c.voice = order
                .into_iter()
                .find(|&voice| Choices { voice, ..*c }.validate_voice(target).is_ok())
                .unwrap_or(Voice::Windows);
        }
    }
}

impl Asr {
    fn qwen_pack(self) -> Option<(&'static str, &'static [Model])> {
        match self {
            Self::QwenLarge => Some((QDIR_LARGE, &QWEN_LARGE)),
            _ if self.gpu() => Some((QDIR, &QWEN)),
            _ => None,
        }
    }
}

// Size checks are estimates. The download worker still verifies every checksum.
fn size_matches(path: &Path, size: u64) -> bool {
    path.metadata().is_ok_and(|m| m.len() == size)
}

impl Archive {
    fn missing_bytes(&self, root: &Path) -> u64 {
        let dir = root.join(self.folder);
        if self
            .files
            .iter()
            .all(|&(name, size, _)| size_matches(&dir.join(name), size))
            || size_matches(&root.join(self.download.name), self.download.bytes)
        {
            0
        } else {
            self.download.bytes
        }
    }
}

impl Choices {
    pub fn download_bytes(self, source: Option<&str>, target: &str) -> Option<u64> {
        let root = cache_dir().ok()?;
        let offline = root.join("offline");
        let missing = |dir: &str, models: &[Model]| -> u64 {
            let dir = root.join(dir);
            models
                .iter()
                .filter(|m| !size_matches(&dir.join(m.name), m.bytes))
                .map(|m| m.bytes)
                .sum()
        };
        let mut bytes = if let Some(pack) = self.asr.archive() {
            pack.missing_bytes(&offline)
        } else {
            let m = self.asr.whisper()?;
            if folders(&root)
                .iter()
                .any(|d| size_matches(&d.join(m.name), m.bytes))
            {
                0
            } else {
                m.bytes
            }
        };
        if let Some((dir, files)) = self.asr.qwen_pack() {
            bytes += missing(dir, files);
        }
        let (dir, files) = self.mt.route(source, target).pack();
        bytes += missing(dir, files);
        bytes += if let Some((dir, files)) = self.voice.pokka_pack() {
            missing(dir, files)
        } else if let Some(pack) = self.voice.archive() {
            pack.missing_bytes(&offline) + phonemizer::missing_bytes(&offline)
        } else if self.voice.v2() {
            missing("supertonic-2", SUPER2)
        } else if self.voice != Voice::Windows {
            missing(VOICE_DIR, &SUPER)
        } else {
            0
        };
        Some(bytes)
    }
}

#[cfg(test)]
mod smart_tests {
    use super::*;
    #[test]
    fn match_respects_hardware_and_manual_choices() {
        let mut c = Choices {
            asr: Asr::LargeV3,
            ..Default::default()
        };
        let mut smart = SmartMatch::default();
        smart.suggest(&mut c, Some("en"), "tr-TR", 16 * GIB, 12, true);
        assert_eq!((c.mt, c.voice), (Mt::Hy7, Voice::Pokka));
        smart.suggest(&mut c, Some("en"), "tr-TR", 16 * GIB, 12, false);
        assert_eq!((c.mt, c.voice), (Mt::Hy, Voice::Supertonic));
        smart.keep_mt = true;
        c.asr = Asr::Tiny;
        smart.suggest(&mut c, None, "en-US", 4 * GIB, 2, false);
        assert_eq!((c.mt, c.voice), (Mt::Hy, Voice::Windows));
        smart.keep_voice = true;
        smart.keep_mt = false;
        c.asr = Asr::LargeV3;
        smart.suggest(&mut c, Some("en"), "fr-FR", 4 * GIB, 2, false);
        assert_eq!((c.mt, c.voice), (Mt::Opus, Voice::Windows));
        smart.suggest(&mut c, None, "fr-FR", 32 * GIB, 12, false);
        assert_eq!((c.mt, c.voice), (Mt::Hy7, Voice::Windows));
        smart.enabled = false;
        let saved = serde_json::to_string(&smart).unwrap();
        assert_eq!(serde_json::from_str::<SmartMatch>(&saved).unwrap(), smart);
        c.asr = Asr::Base;
        smart.apply(&mut c, None, "tr-TR");
        assert_eq!(c.mt, Mt::Hy7);
    }

    #[test]
    fn recommended_voices_support_each_target() {
        for asr in Asr::PICKS {
            for (target, _, _) in crate::languages::TARGET_LANGUAGES {
                let mut c = Choices {
                    asr,
                    ..Default::default()
                };
                SmartMatch::default().suggest(&mut c, None, target, 32 * GIB, 12, true);
                c.validate_voice(target).unwrap();
            }
        }
        assert!(Asr::Tiny.qwen_pack().is_none());
        assert_eq!(Asr::QwenLarge.qwen_pack().unwrap().0, QDIR_LARGE);
    }
}
