//! Local framed IPC. GPU initialization and device failures are isolated
//! from both the audio callback and the CPU recognizer.
use super::*;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
};

const LANGS: &[(&str, &str)] = &[
    ("ar", "Arabic"),
    ("yue", "Cantonese"),
    ("zh", "Chinese"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    ("en", "English"),
    ("fil", "Filipino"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("de", "German"),
    ("el", "Greek"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("mk", "Macedonian"),
    ("ms", "Malay"),
    ("fa", "Persian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("es", "Spanish"),
    ("sv", "Swedish"),
    ("th", "Thai"),
    ("tr", "Turkish"),
    ("vi", "Vietnamese"),
];
fn language(v: &str) -> Option<&'static str> {
    LANGS
        .iter()
        .find(|(code, name)| v.eq_ignore_ascii_case(code) || v.eq_ignore_ascii_case(name))
        .map(|(code, _)| *code)
}
pub struct Worker {
    child: Child,
    requests: Sender<Vec<u8>>,
    replies: Receiver<Value>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    pub fn open(active: &AtomicBool, choice: models::Asr) -> Result<Option<Self>, String> {
        let Some(dir) = models::qwen_dir(choice) else {
            return Ok(None);
        };
        let exe = models::worker_path().ok_or("GPU worker not installed")?;
        let mut child = Command::new(exe)
            .arg(dir)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (requests, rx) = mpsc::channel::<Vec<u8>>();
        let (tx, replies) = mpsc::channel();
        let worker = Self {
            child,
            requests,
            replies,
        };
        std::thread::Builder::new()
            .name("dub-qwen-ipc".into())
            .spawn(move || {
                for line in output.lines().map_while(Result::ok) {
                    let Some(data) = line.strip_prefix("VTASR ") else {
                        continue;
                    };
                    let Ok(reply) = serde_json::from_str(data) else {
                        break;
                    };
                    if tx.send(reply).is_err() {
                        break;
                    }
                    let Ok(request) = rx.recv() else { break };
                    if input
                        .write_all(&request)
                        .and_then(|_| input.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let msg = worker.wait(active, 35)?;
        if msg["ready"].as_str().is_none() {
            return Err("GPU startup failed".into());
        }
        #[cfg(test)]
        eprintln!("Qwen ready: {}", msg["ready"]);
        Ok(Some(worker))
    }
    fn wait(&self, active: &AtomicBool, seconds: u64) -> Result<Value, String> {
        let limit = Instant::now() + Duration::from_secs(seconds);
        while active.load(Ordering::Acquire) && Instant::now() < limit {
            match self.replies.recv_timeout(Duration::from_millis(50)) {
                Ok(value) => return Ok(value),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err("GPU worker exited".into()),
            }
        }
        Err("GPU request timed out or stopped".into())
    }
    pub fn read(
        &self,
        audio: &[f32],
        selected: Option<&str>,
        active: &AtomicBool,
    ) -> Result<Option<(String, String)>, String> {
        let mut head = [0; 8];
        if let Some(tag) = selected {
            let Some(code) = language(tag.split('-').next().unwrap_or(tag)) else {
                return Ok(None);
            };
            head[4..4 + code.len()].copy_from_slice(code.as_bytes());
        }
        if audio.is_empty() || audio.len() > 16000 * 16 {
            return Ok(None);
        }
        head[..4].copy_from_slice(&(audio.len() as u32).to_le_bytes());
        let mut message = Vec::with_capacity(8 + audio.len() * 4);
        message.extend_from_slice(&head);
        for sample in audio {
            message.extend_from_slice(&sample.to_le_bytes());
        }
        self.requests
            .send(message)
            .map_err(|_| "GPU worker unavailable")?;
        let msg = self.wait(active, 6)?;
        if msg.get("error").is_some() {
            return Err("GPU recognition failed".into());
        }
        let Some(text) = msg["text"]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            return Ok(None);
        };
        let Some(lang) = selected.or_else(|| language(msg["language"].as_str()?)) else {
            return Ok(None);
        };
        Ok(Some((text.to_string(), lang.to_string())))
    }
}
#[test]
fn maps_source_names_without_defaulting_to_english() {
    assert_eq!(language("Turkish"), Some("tr"));
    assert_eq!(language("Russian"), Some("ru"));
    assert_eq!(language("unknown"), None);
}
