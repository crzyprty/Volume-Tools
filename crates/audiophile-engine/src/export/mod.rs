use std::fmt;
use std::fs::File;
use std::path::Path;

use flacenc::bitsink::ByteSink;
use flacenc::component::BitRepr;
use flacenc::error::Verify;
use rubato::audioadapter_buffers::owned::InterleavedOwned;
use rubato::{
    Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::{AudioProcessor, AudiophileEngine, ConfigError, EngineConfig};

#[derive(Clone, Copy, Debug)]
pub struct TpdfDither {
    state: u64,
}

impl TpdfDither {
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    pub fn quantize_24(&mut self, sample: f64) -> i32 {
        const SCALE: f64 = 8_388_607.0;
        let noise = self.uniform() - self.uniform();
        let dithered = sample.clamp(-1.0, 1.0) * SCALE + noise;
        (dithered.round() as i64).clamp(-8_388_608, 8_388_607) as i32
    }

    fn uniform(&mut self) -> f64 {
        let mut value = self.state;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.state = value;
        (value >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64))
    }
}

#[derive(Clone, Debug)]
pub struct AudioFileRestoreOptions {
    pub target_sample_rate_hz: u32,
    pub config: EngineConfig,
    pub enable_dither: bool,
}

impl Default for AudioFileRestoreOptions {
    fn default() -> Self {
        Self {
            target_sample_rate_hz: 96_000,
            config: EngineConfig {
                sample_rate_hz: 96_000.0,
                oversample_2x: false,
                ..EngineConfig::default()
            },
            enable_dither: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FileRestoreReport {
    pub source_sample_rate_hz: u32,
    pub target_sample_rate_hz: u32,
    pub channels: usize,
    pub input_frames: usize,
    pub output_frames: usize,
    pub input_lufs: f64,
    pub output_lufs: f64,
    pub detected_cutoff_hz: f64,
}

#[derive(Debug)]
pub enum ExportError {
    Io(std::io::Error),
    Config(ConfigError),
    Decode(String),
    Resample(String),
    Encode(String),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Config(e) => write!(f, "invalid audiophile config: {e:?}"),
            Self::Decode(msg) => write!(f, "audio decode error: {msg}"),
            Self::Resample(msg) => write!(f, "sinc resample error: {msg}"),
            Self::Encode(msg) => write!(f, "FLAC encode error: {msg}"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<std::io::Error> for ExportError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<ConfigError> for ExportError {
    fn from(value: ConfigError) -> Self {
        Self::Config(value)
    }
}

/// High-quality windowed-sinc linear-phase resampling via `rubato` (`f64` Blackman-Harris2, 256 taps).
pub fn resample_interleaved_sinc(
    input: &[f32],
    channels: usize,
    src_rate_hz: u32,
    dst_rate_hz: u32,
) -> Result<Vec<f32>, ExportError> {
    if channels == 0 || src_rate_hz == 0 || dst_rate_hz == 0 {
        return Err(ExportError::Resample(
            "channels and sample rates must be positive".to_owned(),
        ));
    }
    if input.is_empty() || src_rate_hz == dst_rate_hz {
        return Ok(input.to_vec());
    }
    let frames = input.len() / channels;
    if frames == 0 {
        return Ok(Vec::new());
    }

    let ratio = f64::from(dst_rate_hz) / f64::from(src_rate_hz);
    let params = SincInterpolationParameters {
        sinc_len: 256,
        f_cutoff: None,
        oversampling_factor: 128,
        interpolation: SincInterpolationType::Cubic,
        window: WindowFunction::BlackmanHarris2,
    };
    let chunk_size = frames.clamp(64, 1024);
    let mut resampler = Async::<f64>::new_sinc(
        ratio,
        1.05,
        &params,
        chunk_size,
        channels,
        FixedAsync::Input,
    )
    .map_err(|e| ExportError::Resample(e.to_string()))?;

    let f64_in: Vec<f64> = input
        .iter()
        .take(frames * channels)
        .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
        .collect();
    let in_adapter = InterleavedOwned::new_from(f64_in, channels, frames)
        .map_err(|e| ExportError::Resample(format!("{e:?}")))?;
    let out_adapter = resampler
        .process_all(&in_adapter, frames, None)
        .map_err(|e| ExportError::Resample(e.to_string()))?;
    let out_f64 = out_adapter.take_data();
    Ok(out_f64.into_iter().map(|s| s as f32).collect())
}

/// Decodes MP3 / Opus / AAC / OGG / WAV / FLAC via `symphonia`, resamples with `rubato` sinc to
/// 48/96 kHz, processes through `AudiophileEngine`, applies 24-bit TPDF dithering, and writes a
/// 24-bit FLAC master via `flacenc`. Strictly non-RT (file/offline thread).
pub fn restore_file_to_flac(
    input_path: &Path,
    output_path: &Path,
    options: AudioFileRestoreOptions,
) -> Result<FileRestoreReport, ExportError> {
    if !(8_000..=192_000).contains(&options.target_sample_rate_hz) {
        return Err(ExportError::Config(ConfigError::SampleRate));
    }

    let file = File::open(input_path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = input_path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .map_err(|e| ExportError::Decode(e.to_string()))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| ExportError::Decode("no decodable audio track found".to_owned()))?;
    let track_id = track.id;
    let src_sample_rate = track
        .codec_params
        .sample_rate
        .ok_or_else(|| ExportError::Decode("missing sample rate in audio stream".to_owned()))?;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| ExportError::Decode(e.to_string()))?;

    let mut stereo_interleaved = Vec::<f32>::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut src_channels = 0usize;

    loop {
        let packet = match format.next_packet() {
            Ok(pkt) => pkt,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(err) => return Err(ExportError::Decode(err.to_string())),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(ExportError::Decode(err.to_string())),
        };

        let spec = *decoded.spec();
        let ch = spec.channels.count().max(1);
        src_channels = ch;
        let capacity = decoded.capacity() as u64;
        let sbuf = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(capacity, spec));
        if sbuf.capacity() < decoded.frames() * ch {
            *sbuf = SampleBuffer::<f32>::new(capacity, spec);
        }
        sbuf.copy_interleaved_ref(decoded);
        let raw = sbuf.samples();
        let frames = raw.len() / ch;
        stereo_interleaved.reserve(frames * 2);
        for f in raw.chunks_exact(ch) {
            if ch == 1 {
                stereo_interleaved.push(f[0]);
                stereo_interleaved.push(f[0]);
            } else {
                stereo_interleaved.push(f[0]);
                stereo_interleaved.push(f[1]);
            }
        }
    }

    if stereo_interleaved.is_empty() {
        return Err(ExportError::Decode(
            "decoded audio stream was empty".to_owned(),
        ));
    }

    let input_frames = stereo_interleaved.len() / 2;
    let mut upsampled = resample_interleaved_sinc(
        &stereo_interleaved,
        2,
        src_sample_rate,
        options.target_sample_rate_hz,
    )?;

    let mut engine_cfg = options.config;
    engine_cfg.sample_rate_hz = f64::from(options.target_sample_rate_hz);
    engine_cfg.bass_mono_hz = engine_cfg
        .bass_mono_hz
        .min(engine_cfg.sample_rate_hz * 0.40);
    let mut engine = AudiophileEngine::new(engine_cfg)?;
    let report = engine.process_interleaved(&mut upsampled, 2);

    // Trim initial lookahead zeros if engine introduced causal limiter lookahead delay, then flush tail.
    let latency = engine.latency_frames();
    let total_out_frames = upsampled.len() / 2;
    let valid_start = latency.min(total_out_frames) * 2;
    let mut tail = vec![0.0_f32; latency * 2];
    let _ = engine.process_interleaved(&mut tail, 2);

    let mut restored_samples = Vec::with_capacity(total_out_frames * 2);
    restored_samples.extend_from_slice(&upsampled[valid_start..]);
    restored_samples.extend_from_slice(&tail);
    let output_frames = restored_samples.len() / 2;

    let mut dither = TpdfDither::new(0x564F_4C55_4D45_544F);
    let pcm24: Vec<i32> = restored_samples
        .iter()
        .map(|&s| {
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            if options.enable_dither {
                dither.quantize_24(v)
            } else {
                (v.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32
            }
        })
        .collect();

    let mut enc_cfg = flacenc::config::Encoder::default();
    enc_cfg.block_size = 4096;
    let verified = enc_cfg
        .into_verified()
        .map_err(|(_, e)| ExportError::Encode(format!("{e:?}")))?;
    let source = flacenc::source::MemSource::from_samples(
        &pcm24,
        2,
        24,
        options.target_sample_rate_hz as usize,
    );
    let flac_stream = flacenc::encode_with_fixed_block_size(&verified, source, verified.block_size)
        .map_err(|e| ExportError::Encode(format!("{e:?}")))?;
    let mut sink = ByteSink::new();
    flac_stream
        .write(&mut sink)
        .map_err(|e| ExportError::Encode(format!("{e:?}")))?;
    let mut flac_bytes = sink.into_inner();
    // RFC 9639 fixed-blocksize streams allow a shorter final block while signaling
    // min_block_size == max_block_size in STREAMINFO (required by strict decoders like Symphonia).
    if flac_bytes.starts_with(b"fLaC") && flac_bytes.len() >= 42 {
        let max_bs = [flac_bytes[10], flac_bytes[11]];
        flac_bytes[8..10].copy_from_slice(&max_bs);
    }
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output_path, &flac_bytes)?;

    Ok(FileRestoreReport {
        source_sample_rate_hz: src_sample_rate,
        target_sample_rate_hz: options.target_sample_rate_hz,
        channels: src_channels.max(1),
        input_frames,
        output_frames,
        input_lufs: report.input_lufs,
        output_lufs: report.output_lufs,
        detected_cutoff_hz: report.metrics.codec_cutoff_hz,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn dither_is_bounded_at_full_scale() {
        let mut dither = TpdfDither::new(1);
        for sample in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            let value = dither.quantize_24(sample);
            assert!((-8_388_608..=8_388_607).contains(&value));
        }
    }

    #[test]
    fn restores_44k_wav_to_96khz_24bit_flac_roundtrip() {
        let dir = std::env::temp_dir().join("vt_audiophile_export_test");
        std::fs::create_dir_all(&dir).unwrap();
        let in_wav = dir.join("lossy_src.wav");
        let out_flac = dir.join("restored_96k.flac");

        // Write a tiny valid 44.1 kHz 16-bit stereo WAV (~0.25 s)
        let sr = 44_100_u32;
        let frames = 11_025_usize;
        let data_bytes = (frames * 2 * 2) as u32;
        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 4).to_le_bytes());
        wav.extend_from_slice(&4_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let s = (0.35
                * (std::f64::consts::TAU * 1_000.0 * i as f64 / f64::from(sr)).sin()
                * 32767.0)
                .round() as i16;
            wav.write_all(&s.to_le_bytes()).unwrap();
            wav.write_all(&s.to_le_bytes()).unwrap();
        }
        std::fs::write(&in_wav, wav).unwrap();

        let rep = restore_file_to_flac(&in_wav, &out_flac, AudioFileRestoreOptions::default())
            .expect("96kHz FLAC restoration failed");
        assert_eq!(rep.source_sample_rate_hz, 44_100);
        assert_eq!(rep.target_sample_rate_hz, 96_000);
        assert!(rep.output_frames > frames * 2);

        // Re-open the exported FLAC with symphonia to confirm 96 kHz 24-bit validity and decodable packets!
        let f = File::open(&out_flac).unwrap();
        let mut flac_hint = Hint::new();
        flac_hint.with_extension("flac");
        let mut probe = symphonia::default::get_probe()
            .format(
                &flac_hint,
                MediaSourceStream::new(Box::new(f), Default::default()),
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .unwrap();
        let track = probe.format.default_track().unwrap();
        assert_eq!(track.codec_params.sample_rate, Some(96_000));
        assert_eq!(track.codec_params.bits_per_sample, Some(24));
        let mut dec = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .unwrap();
        let pkt = probe.format.next_packet().unwrap();
        let decoded = dec.decode(&pkt).unwrap();
        assert!(decoded.frames() > 0);

        let _ = std::fs::remove_file(&in_wav);
        let _ = std::fs::remove_file(&out_flac);
    }
}
