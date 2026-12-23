//! Optional measurement. Only averaged short impulse responses leave memory.
//! A direction check rejects endpoints that expose pre-spatial loopback.
use super::*;
use std::collections::VecDeque;
use volume_boss_dsp::{BinauralRenderParams, Multichannel71BinauralEngine};

const PERIOD: usize = 2048;
const N: usize = 24;
const LENGTH: usize = 512;
const LEAD: usize = 4800;
// Single-sample pulses every 42.7 ms. About -77 dBFS RMS over each period.
// Leave enough peak resolution for endpoints with 16-bit quantization noise.
const LEVEL: f32 = 0.006;
const SIDE: usize = LEAD * 2 + PERIOD * N;
type Response = [[f32; 2]; LENGTH];

fn sign(i: usize) -> f32 {
    if (0x9b13a5 >> (i % N)) & 1 == 0 {
        -1.
    } else {
        1.
    }
}
fn stimulus(i: usize) -> f32 {
    let i = i % SIDE;
    if !(LEAD..LEAD + PERIOD * N).contains(&i) || !(i - LEAD).is_multiple_of(PERIOD) {
        return 0.;
    }
    sign((i - LEAD) / PERIOD) * LEVEL
}

fn capture() -> Result<Vec<[f32; 2]>, String> {
    let _com = ComGuard::enter()?;
    let id = physical()?;
    let device = wasapi::DeviceEnumerator::new()
        .and_then(|en| en.get_device(&id))
        .map_err(|e| e.to_string())?;
    let mix = device
        .get_iaudioclient()
        .and_then(|a| a.get_mixformat())
        .map_err(|e| e.to_string())?;
    if mix.get_nchannels() != 2 || mix.get_samplespersec() != 48000 {
        return Err("Use a 48 kHz stereo endpoint".into());
    }
    let format = wasapi::WaveFormat::new(32, 32, wasapi::SampleType::Float, RATE, 2, Some(3));
    let client = crate::live::initialize_polling_loopback(&device, &format)?;
    let capture = client.get_audiocaptureclient().map_err(|e| e.to_string())?;
    client.start_stream().map_err(|e| e.to_string())?;
    let worker = std::thread::spawn(move || {
        render(
            &id,
            2 * SIDE,
            stimulus,
            |t| [if t < 0.5 { -0.5 } else { 0.5 }, 0., -0.8660254],
            || false,
            &mut false,
        )
    });
    let mut bytes = VecDeque::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) {
        std::thread::sleep(Duration::from_millis(3));
        while capture
            .get_next_packet_size()
            .map_err(|e| e.to_string())?
            .unwrap_or(0)
            > 0
        {
            capture
                .read_from_device_to_deque(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 6 * RATE * 8 {
                return Err("Unexpected capture size".into());
            }
        }
        if worker.is_finished() {
            break;
        }
    }
    client.stop_stream().map_err(|e| e.to_string())?;
    worker.join().map_err(|_| "Object worker stopped")??;
    let data: Vec<[f32; 2]> = bytes
        .make_contiguous()
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| {
            [
                f32::from_le_bytes(b[..4].try_into().unwrap()),
                f32::from_le_bytes(b[4..].try_into().unwrap()),
            ]
        })
        .collect();
    if data
        .iter()
        .flatten()
        .any(|v| !v.is_finite() || v.abs() > LEVEL * 3.)
    {
        return Err("Other audio or excessive level. Try again in silence.".into());
    }
    Ok(data)
}

fn response(data: &[[f32; 2]], side: usize) -> Result<Response, String> {
    let limit = data
        .len()
        .checked_sub((N - 1) * PERIOD + SIDE + LENGTH)
        .ok_or("Short capture")?;
    let sample = |base: usize, i: usize| data[side * SIDE + base + i * PERIOD];
    // Align near-ear peaks while preserving the interaural delay.
    let score = |base: usize| {
        (0..N)
            .map(|i| sample(base, i)[side] * sign(i))
            .sum::<f32>()
            .abs()
    };
    let peak = (0..=limit)
        .max_by(|&a, &b| score(a).total_cmp(&score(b)))
        .ok_or("No peak")?;
    if peak < 32 || score(peak) < LEVEL * N as f32 * 0.01 {
        return Err("No correlated spatial signal".into());
    }
    let mut result = [[0.; 2]; LENGTH];
    let mut energy = [0_f64; 2];
    let mut residual = 0_f64;
    for (j, p) in result.iter_mut().enumerate() {
        for c in 0..2 {
            let tap = |i| sample(peak - 32 + j, i)[c] * sign(i) / LEVEL;
            p[c] = (0..N).map(tap).sum::<f32>() / N as f32;
            energy[c] += f64::from(p[c]).powi(2);
            residual += (0..N)
                .map(|i| f64::from(tap(i) - p[c]).powi(2))
                .sum::<f64>()
                / N as f64;
        }
    }
    let error = residual / (energy[0] + energy[1]);
    eprintln!("side {side} · channel energy {energy:?} · residual {error:.6}");
    if error > 0.015 || energy[side] < energy[1 - side] * 1.05 || energy[1 - side] < 0.00001 {
        return Err("Loopback did not provide a stable directional binaural response".into());
    }
    Ok(result)
}

fn reference(side: usize) -> Response {
    let mut dsp = Multichannel71BinauralEngine::default();
    let params = BinauralRenderParams {
        room_wet: 0.,
        ..Default::default()
    };
    let mut ir = [[0.; 2]; LENGTH];
    for (n, frame) in ir.iter_mut().enumerate() {
        let mut src = [0.; 8];
        if n == 32 {
            src[side] = LEVEL;
        }
        let (l, r) = dsp.process_frame_7_1(&src, params);
        *frame = [l / LEVEL, r / LEVEL];
    }
    ir
}

#[test]
#[ignore = "Very quiet directional impulses. Requires 48 kHz stereo, spatial sound and a quiet endpoint."]
fn spatial_impulse_comparison() {
    let data = capture().unwrap();
    eprintln!("{} frames in memory", data.len());
    let measured = [response(&data, 0).unwrap(), response(&data, 1).unwrap()];
    drop(data);
    let builtin = [reference(0), reference(1)];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/spatial-audit");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, irs) in [("windows", measured), ("volume-tools", builtin)] {
        let bytes: Vec<_> = irs
            .iter()
            .flatten()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        std::fs::write(dir.join(format!("{name}.ir")), bytes).unwrap();
    }
}

#[test]
fn rejects_mono_and_mixed_measurements() {
    let mut data = vec![[0.; 2]; SIDE * 2];
    for (i, x) in data.iter_mut().enumerate() {
        *x = [stimulus(i); 2];
    }
    assert!(response(&data, 0).is_err());
    for x in &mut data {
        x[1] *= 0.5;
    }
    assert!(response(&data, 0).is_ok());
    data[LEAD + 9][0] = LEVEL;
    assert!(response(&data, 0).is_err());
}
