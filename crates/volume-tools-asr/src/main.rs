//! Isolated, local-only recognition worker. No network, audio device, or shell.
//! Protocol on stdin = sample count LE u32, four bytes of language, then f32le PCM.
//! Only framed replies on stdout. The parent owns timeouts and process lifetime.
use qwen3_asr_wgpu::{AsrInference, Backend, StopReason, TranscribeOptions};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn prepare_tokenizer(dir: &Path) -> Result<()> {
    // Convert the three original Qwen tokenizer assets to the HF tokenizer
    // format expected by the Rust runtime. Always rebuild from checked inputs.
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(dir.join(name))?)?) };
    let config = read("tokenizer_config.json")?;
    let mut extra = Vec::new();
    for (index, token) in config["added_tokens_decoder"]
        .as_object()
        .ok_or("Missing added tokens")?
    {
        let mut v = token.clone();
        v["id"] = json!(index.parse::<u32>()?);
        extra.push(v);
    }
    extra.sort_by_key(|v| v["id"].as_u64());
    let merges = fs::read_to_string(dir.join("merges.txt"))?;
    let rules = merges
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>();
    let byte =
        json!({"type":"ByteLevel","add_prefix_space":false,"trim_offsets":false,"use_regex":false});
    let pattern = r"(?i:'s|'t|'re|'ve|'m|'ll|'d)|[^\r\n\p{L}\p{N}]?\p{L}+|\p{N}| ?[^\s\p{L}\p{N}]+[\r\n]*|\s*[\r\n]+|\s+(?!\S)|\s+";
    let data = json!({"version":"1.0","truncation":null,"padding":null,"added_tokens":extra,
        "normalizer":{"type":"NFC"},
        "pre_tokenizer":{"type":"Sequence","pretokenizers":[
            {"type":"Split","pattern":{"Regex":pattern},"behavior":"Isolated","invert":false},byte]},
        "post_processor":byte,"decoder":byte,
        "model":{"type":"BPE","dropout":null,"unk_token":null,"continuing_subword_prefix":"","end_of_word_suffix":"",
            "fuse_unk":false,"byte_fallback":false,"ignore_merges":false,"vocab":read("vocab.json")?,"merges":rules}});
    let temp = dir.join(format!("tokenizer-{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    file.write_all(&serde_json::to_vec(&data)?)?;
    drop(file);
    fs::rename(temp, dir.join("tokenizer.json"))?;
    Ok(())
}

fn reply(data: Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "VTASR {data}")?;
    out.flush()
}
fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).ok_or("Missing model folder")?;
    let dir = Path::new(&path);
    prepare_tokenizer(dir)?;
    let engine = AsrInference::load(dir, Backend::Gpu)?;
    reply(json!({"ready":engine.device_description()}))?;
    let mut input = io::stdin().lock();
    let mut header = [0u8; 8];
    while input.read_exact(&mut header).is_ok() {
        let count = u32::from_le_bytes(header[..4].try_into()?) as usize;
        if count == 0 || count > 16_000 * 16 {
            return Err("Invalid utterance length".into());
        }
        let language = std::str::from_utf8(&header[4..])?.trim_end_matches('\0');
        let mut pcm = vec![0; count * 4];
        input.read_exact(&mut pcm)?;
        let samples = pcm
            .chunks_exact(4)
            .map(|s| f32::from_le_bytes(s.try_into().unwrap()))
            .collect::<Vec<_>>();
        let mut opts = TranscribeOptions::default().with_max_new_tokens(120);
        if !language.is_empty() {
            opts = opts.with_language(language)
        }
        match engine.transcribe_samples(&samples, opts) {
            Ok(result) if matches!(result.stop_reason, StopReason::Eos) => {
                reply(json!({"text":result.text,"language":result.language}))?;
            }
            Ok(_) => reply(json!({"error":"Incomplete transcription"}))?,
            Err(err) => reply(json!({"error":err.to_string()}))?,
        }
    }
    Ok(())
}
