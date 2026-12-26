//! Optional local Transformers models. One isolated CPU worker per active model.
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const RUNTIME: &str = "mt-py312-v1";
const SCRIPT: &str = include_str!("translation_worker.py");

fn hidden(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.creation_flags(0x08000000)
        .env_remove("HF_TOKEN")
        .env_remove("HUGGING_FACE_HUB_TOKEN")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

fn python(root: &Path) -> PathBuf {
    root.join(RUNTIME).join("Scripts/python.exe")
}

fn installed_python() -> Option<PathBuf> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|h| {
            let key = RegKey::predef(h)
                .open_subkey(r"Software\Python\PythonCore\3.12\InstallPath")
                .ok()?;
            let exe = PathBuf::from(key.get_value::<String, _>("ExecutablePath").ok()?);
            (exe.is_absolute() && exe.is_file()).then_some(exe)
        })
        .or_else(|| {
            let exe = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("Programs/Python/Python312/python.exe");
            exe.is_file().then_some(exe)
        })
}

pub(super) fn ensure_runtime(root: &Path) -> Result<(), String> {
    let venv = root.join(RUNTIME);
    let marker = venv.join("ready");
    let exe = python(root);
    if exe.is_file() && marker.is_file() {
        return Ok(());
    }
    let base =
        installed_python().ok_or("Install 64-bit Python 3.12 from python.org, then Save again.")?;
    if !hidden(&base)
        .args(["-I", "-m", "venv"])
        .arg(&venv)
        .status()
        .is_ok_and(|s| s.success())
    {
        return Err("Could not create the translation environment".into());
    }
    if !hidden(&exe)
        .args([
            "-I",
            "-m",
            "pip",
            "--isolated",
            "install",
            "--disable-pip-version-check",
            "--only-binary=:all:",
            "--no-compile",
            "--index-url",
            "https://pypi.org/simple",
            "torch==2.16.0",
            "transformers==5.27.1",
            "sentencepiece==0.2.3",
            "numba==0.68.1",
            "protobuf==7.37.1",
            "pillow==13.0.0",
        ])
        .status()
        .is_ok_and(|s| s.success())
    {
        return Err(
            "Could not install the translation runtime from PyPI. Check your connection and retry."
                .into(),
        );
    }
    std::fs::write(marker, b"1").map_err(|e| e.to_string())
}

pub(super) fn language(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "zh-TW" => "zho_Hant",
        "zh-HK" => "yue_Hant",
        _ => match tag.split('-').next()? {
            "en" => "eng_Latn",
            "tr" => "tur_Latn",
            "ja" => "jpn_Jpan",
            "cmn" | "zh" => "zho_Hans",
            "yue" => "yue_Hant",
            "ko" => "kor_Hang",
            "th" => "tha_Thai",
            "vi" => "vie_Latn",
            "ms" => "zsm_Latn",
            "tl" => "tgl_Latn",
            "id" => "ind_Latn",
            "de" => "deu_Latn",
            "fr" => "fra_Latn",
            "es" => "spa_Latn",
            "it" => "ita_Latn",
            "ru" => "rus_Cyrl",
            "ar" => "arb_Arab",
            "pt" => "por_Latn",
            "az" => "azj_Latn",
            "kk" => "kaz_Cyrl",
            "uz" => "uzn_Latn",
            "hi" => "hin_Deva",
            "nl" => "nld_Latn",
            "pl" => "pol_Latn",
            "sv" => "swe_Latn",
            "uk" => "ukr_Cyrl",
            "el" => "ell_Grek",
            "cs" => "ces_Latn",
            "fi" => "fin_Latn",
            _ => return None,
        },
    })
}

fn language_name(code: &str) -> &str {
    crate::languages::TARGET_LANGUAGES
        .iter()
        .find(|(tag, _, _)| super::source_lang_short(tag).as_deref() == Some(code))
        .map_or(code, |(_, name, _)| *name)
}

pub(super) struct Worker {
    process: Child,
    input: ChildStdin,
    replies: Receiver<String>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Worker {
    pub(super) fn start(dir: &Path) -> Result<Self, String> {
        let exe = python(dir.parent().ok_or("Missing model root")?);
        let mut process = hidden(&exe)
            .args(["-I", "-B", "-u", "-X", "utf8", "-c", SCRIPT])
            .arg(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Translation runtime unavailable. Save to prepare it ({e})"))?;
        let input = process.stdin.take().unwrap();
        let output = process.stdout.take().unwrap();
        let (tx, replies) = mpsc::sync_channel(1);
        let worker = Self {
            process,
            input,
            replies,
        };
        std::thread::Builder::new()
            .name("mt-response".into())
            .spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(worker)
    }

    pub(super) fn translate(
        &mut self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<String, String> {
        let request = serde_json::json!({"text":text, "source":source, "target":target,
            "source_name":language_name(source), "target_name":language_name(target),
            "from_tag":language(source),"to_tag":language(target)});
        writeln!(self.input, "{request}").map_err(|_| "Translation worker stopped")?;
        let reply = self
            .replies
            .recv_timeout(Duration::from_secs(120))
            .map_err(|e| format!("Translation worker: {e}"))?;
        let data: serde_json::Value =
            serde_json::from_str(&reply).map_err(|_| "Invalid local translation reply")?;
        data["text"].as_str().map(str::to_owned).ok_or_else(|| {
            data["error"]
                .as_str()
                .unwrap_or("Local translation failed")
                .to_owned()
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn language_ids_cover_the_menu() {
        for (tag, _, _) in crate::languages::TARGET_LANGUAGES {
            assert!(super::language(tag).is_some(), "{tag}");
        }
    }
}
