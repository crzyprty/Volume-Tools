//! External Piper frontend shared by the downloaded VITS voices.
use super::{Model, Voice, ensure_cached, file_sha256, lock};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PACKAGE: Model = Model {
    name: "piper-phonemize_windows_amd64.zip",
    url: "https://github.com/rhasspy/piper-phonemize/releases/download/2023.11.14-4/piper-phonemize_windows_amd64.zip",
    bytes: 61_911_468,
    sha256: "a6f1a3f80eba222c1b8eb3904a9c18781f3c21827bd2dc36bd85b216a306d945",
};
const DIR: &str = "piper-phonemize-2023.11.14-4";
const EXE: &str = "piper_phonemize_exe.exe";
const FILES: [(&str, &str, u64, &str); 4] = [
    (
        "bin",
        EXE,
        214_016,
        "c33f5a654c9ebb83e269832b930b948a351f75abf9bb3c3082b79e4daa1ba5c6",
    ),
    (
        "bin",
        "piper_phonemize.dll",
        407_040,
        "2a077a15bbd91107c7d89e816888f5490a5f4b19933900223908b57baa7a1007",
    ),
    (
        "bin",
        "espeak-ng.dll",
        380_928,
        "ba9b7190157f20ebb4bf51440018a252324f6dfc316e9c4ff9e0d6f339572429",
    ),
    (
        "lib",
        "onnxruntime.dll",
        9_271_704,
        "a630f67f4a82b6689e4178bf81d362d945522dd907b2a92cb43cebf72c83a06f",
    ),
];
const REPAIR: &str = "Piper phonemizer unavailable. Save to download or repair.";

// Never trust the model cache's timestamp shortcut for executable files.
// FILE_SHARE_READ keeps each checked file from being replaced during use.
fn checked_file(path: &Path, bytes: u64, sha256: &str) -> io::Result<File> {
    let mut file = OpenOptions::new().read(true).share_mode(1).open(path)?;
    if file.metadata()?.len() != bytes || file_sha256(&mut file)? != sha256 {
        return Err(io::Error::other("Piper integrity check failed"));
    }
    Ok(file)
}

fn verify(dir: &Path) -> io::Result<Vec<File>> {
    const REPARSE_POINT: u32 = 0x400;
    if fs::symlink_metadata(dir)?.file_attributes() & REPARSE_POINT != 0 {
        return Err(io::Error::other("Unexpected Piper directory"));
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !FILES.iter().any(|&(_, name, ..)| entry.file_name() == name)
            || entry.metadata()?.file_attributes() & REPARSE_POINT != 0
        {
            return Err(io::Error::other("Unexpected Piper file"));
        }
    }
    FILES
        .iter()
        .map(|&(_, name, bytes, hash)| checked_file(&dir.join(name), bytes, hash))
        .collect()
}

pub(super) fn install(base: &Path) -> Result<(), String> {
    let _lock = lock(base)?;
    let dest = base.join(DIR);
    if verify(&dest).is_ok() {
        return Ok(());
    }
    let path = ensure_cached(base, &PACKAGE, None)?;
    let unpack = || -> io::Result<()> {
        let mut file = checked_file(&path, PACKAGE.bytes, PACKAGE.sha256)?;
        file.rewind()?;
        let mut zip = zip::ZipArchive::new(file)?;
        let temp = tempfile::tempdir_in(base)?;
        let staged = temp.path().join(DIR);
        fs::create_dir(&staged)?;
        for (folder, name, bytes, _) in FILES {
            let entry = zip.by_name(&format!("piper-phonemize/{folder}/{name}"))?;
            let mut out = File::create_new(staged.join(name))?;
            if io::copy(&mut entry.take(bytes + 1), &mut out)? != bytes {
                return Err(io::Error::other("Invalid Piper file size"));
            }
        }
        verify(&staged)?;
        if dest.exists() {
            fs::rename(&dest, temp.path().join("old"))?;
        }
        fs::rename(staged, &dest)
    };
    unpack().map_err(|e| format!("Piper phonemizer: {e}"))?;
    let _ = fs::remove_file(path);
    Ok(())
}

pub(crate) fn phonemes(
    voice: Voice,
    model_dir: &Path,
    text: &str,
) -> Result<Vec<Vec<i32>>, String> {
    let language = match voice {
        Voice::Dfki | Voice::Fahrettin | Voice::Fettah => "tr",
        Voice::Lessac => "en-us",
        Voice::Thorsten => "de",
        Voice::Siwis => "fr", // The France voice is stored as "fr" in Siwis's eSpeak data.
        Voice::Davefx => "es",
        Voice::Paola => "it",
        Voice::Irina => "ru",
        Voice::Faber => "pt-br",
        Voice::Pim => "nl",
        Voice::Gosia => "pl",
        Voice::Lisa => "sv",
        Voice::Lada => "uk",
        Voice::Jirka => "cs",
        Voice::Harri => "fi",
        Voice::Rapunzelina => "el",
        Voice::Kareem => "ar",
        Voice::Vais1000 => "vi",
        _ => return Err("Not a Piper voice".into()),
    };
    if text.len() > 4095 || text.trim().is_empty() || text.contains('\0') {
        return Err("Invalid Piper text length or content".into());
    }
    let model_dir = std::path::absolute(model_dir).map_err(|_| REPAIR)?;
    let dir = model_dir.parent().ok_or(REPAIR)?.join(DIR);
    let _verified = verify(&dir).map_err(|_| REPAIR)?;
    let mut child = Command::new(dir.join(EXE))
        .current_dir(&dir)
        .env_remove("PATH")
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .args(["-l", language, "--espeak_data"])
        .arg(model_dir.join("espeak-ng-data"))
        .arg("--allow_missing_phonemes")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| REPAIR)?;
    // Keep the text off the command line and drain stdout while enforcing the deadline.
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let input = text.replace(['\r', '\n'], " ");
    let worker = std::thread::spawn(move || -> io::Result<Vec<u8>> {
        writeln!(stdin, "{input}")?;
        drop(stdin);
        let mut bytes = Vec::new();
        stdout.take(1024 * 1024).read_to_end(&mut bytes)?;
        Ok(bytes)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err("Piper phonemizer failed".into()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Piper phonemizer timed out".into());
            }
        }
    }
    let output = worker
        .join()
        .ok()
        .and_then(Result::ok)
        .ok_or("Piper I/O failed")?;
    parse(&output)
}

fn parse(output: &[u8]) -> Result<Vec<Vec<i32>>, String> {
    #[derive(serde::Deserialize)]
    struct Response {
        phonemes: Vec<char>,
    }
    let response: Response = serde_json::from_slice(output).map_err(|_| "Invalid Piper output")?;
    if response.phonemes.is_empty() {
        return Err("Piper returned no phonemes".into());
    }
    Ok(response
        .phonemes
        .split_inclusive(|c| matches!(c, '.' | '!' | '?'))
        .map(|sentence| sentence.iter().map(|&c| c as i32).collect())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unicode_sentences_and_rejects_invalid_phonemes() {
        let result = parse(r#"{"phonemes":["ʃ","ı",".","ˈ","ɛ","!"]}"#.as_bytes()).unwrap();
        assert_eq!(result, [vec![643, 305, 46], vec![712, 603, 33]]);
        assert!(parse(br#"{"phonemes":[]}"#).is_err());
        assert!(parse(br#"{"phonemes":["bad"]}"#).is_err());
    }

    #[test]
    fn missing_helper_never_starts_a_download_during_render() {
        let base = tempfile::tempdir().unwrap();
        let model = base.path().join("voice");
        assert_eq!(
            phonemes(Voice::Dfki, &model, "Merhaba").unwrap_err(),
            REPAIR
        );
        assert_eq!(fs::read_dir(base.path()).unwrap().count(), 0);
    }

    #[test]
    #[ignore = "Synchronizes the Piper CLI and verifies all downloaded Piper voices"]
    fn verify_piper_cli() {
        for (voice, text) in [
            (Voice::Dfki, "Merhaba dünya. Şimdi sıra sende!"),
            (Voice::Fahrettin, "Kırmızı çiçekler."),
            (Voice::Fettah, "Güneş doğuyor."),
            (Voice::Lessac, "Good morning."),
            (Voice::Thorsten, "Schöne Grüße."),
            (Voice::Siwis, "Bonne journée."),
            (Voice::Davefx, "Buenos días."),
            (Voice::Paola, "Buongiorno."),
            (Voice::Irina, "Доброе утро."),
            (Voice::Faber, "Bom dia."),
            (Voice::Pim, "Goedemorgen."),
            (Voice::Gosia, "Dzień dobry."),
            (Voice::Lisa, "God morgon."),
            (Voice::Lada, "Доброго ранку."),
            (Voice::Jirka, "Dobré ráno."),
            (Voice::Harri, "Hyvää huomenta."),
            (Voice::Rapunzelina, "Καλημέρα."),
            (Voice::Kareem, "صباح الخير."),
            (Voice::Vais1000, "Chào buổi sáng."),
        ] {
            super::super::sync_voice(voice).unwrap();
            let dir = voice.archive().unwrap().ready().unwrap();
            let sentences = phonemes(voice, &dir, text).unwrap();
            assert!(sentences.iter().all(|s| s.len() > 1));
            if voice == Voice::Dfki {
                assert_eq!(sentences.len(), 2);
                assert!(sentences[1].contains(&('ʃ' as i32)));
            }
            let locale = voice.archive().unwrap().languages;
            let (samples, rate, channels) =
                super::super::super::offline::render(voice, locale, text, 100).unwrap();
            assert_eq!(channels, 1);
            assert!(samples.len() > rate as usize / 5);
            assert!(samples.iter().any(|v| v.abs() > 0.005));
            eprintln!("Verified {voice:?}: {} frames at {rate} Hz", samples.len());
        }
    }
}
