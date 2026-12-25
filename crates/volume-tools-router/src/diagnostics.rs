//! Read-only loopback diagnostics. Never render or persist captured samples.
use super::{ApplicationAudioCapture, RouterDsp};
use std::time::{Duration, Instant};
use volume_boss_dsp::pack_eq_state_3d;

const FRAMES: usize = 480;
// Same restoration switches and initial Voice, Detail and Air values as the app.
const AMP_DEFAULTS: u32 = 1 | (1 << 4) | (1 << 5) | (28 << 9) | (22 << 16) | (20 << 23);
// Private anonymous control block and meter. The diagnostic cannot change
// production settings, replace the UI meter or write to the playback queue.
struct Trial {
    dsp: RouterDsp,
    settings: (u32, u32),
    control: super::SharedControl,
    meter: crate::meter::RouteMeter,
    capture: std::collections::VecDeque<u8>,
    render: std::collections::VecDeque<u8>,
    samples: Vec<f32>,
    stereo: Vec<f32>,
    expanded: Vec<f32>,
    result: Vec<f32>,
}

impl Trial {
    fn new(mode: usize) -> Result<Self, String> {
        let view = memmap2::MmapMut::map_anon(std::mem::size_of::<super::ControlBlock>())
            .map_err(|e| e.to_string())?;
        let control = super::SharedControl { view };
        if mode == 3 {
            control.control().audiophile_params.store(
                AMP_DEFAULTS, std::sync::atomic::Ordering::Relaxed,
            );
        }
        Ok(Self {
            dsp: RouterDsp::new(48000., 100, false),
            settings: (
                100,
                pack_eq_state_3d(mode == 2, mode == 1, &[-4., -3., 4., 5., -3., -4.]),
            ),
            control,
            meter: Default::default(),
            capture: std::collections::VecDeque::with_capacity(FRAMES * 8),
            render: std::collections::VecDeque::with_capacity(FRAMES * 8),
            samples: Vec::with_capacity(FRAMES * 2),
            stereo: Vec::with_capacity(FRAMES * 2),
            expanded: Vec::with_capacity(FRAMES * 8),
            result: Vec::with_capacity(FRAMES * 2),
        })
    }
    fn block(&mut self, pcm: &[f32]) -> Result<&[f32], String> {
        self.routed_block(pcm, 2, 2, 3, crate::Listening::default())
    }

    fn routed_block(
        &mut self,
        pcm: &[f32],
        input: usize,
        output: usize,
        mask: u32,
        listening: crate::Listening,
    ) -> Result<&[f32], String> {
        super::enqueue_pcm(&mut self.capture, pcm);
        self.render.clear();
        super::process_capture_bytes(
            &mut self.capture,
            &mut self.render,
            &mut self.samples,
            &mut self.stereo,
            &mut self.expanded,
            &mut self.dsp,
            &self.control,
            &mut 0,
            0,
            input,
            output,
            mask,
            listening,
            &mut self.meter,
            self.settings,
            0.,
        );
        self.result.clear();
        self.result.extend(
            self.render
                .make_contiguous()
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(f32::from_le_bytes),
        );
        if self.result.len() != pcm.len() / input * output
            || !self.result.iter().all(|s| s.is_finite())
        {
            return Err("Invalid DSP output".into());
        }
        Ok(&self.result)
    }
}

fn compare(pcm: &[f32]) -> Result<String, String> {
    // Keep only one large DSP instance alive, including on 1 MiB Windows stacks.
    let mut reference_pcm = Vec::with_capacity(pcm.len());
    let mut reference = 0_f64;
    {
        let mut dry = Trial::new(0)?;
        for block in pcm.chunks_exact(FRAMES * 2) {
            let original = dry.block(block)?;
            reference += original.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
            reference_pcm.extend_from_slice(original);
        }
    }
    if pcm.len() < FRAMES * 2 * 10 || reference < pcm.len() as f64 * 1e-10 {
        return Err("No measurable system audio. Start playback and repeat the check.".into());
    }
    let mut delta = [0_f64; 3];
    for (i, sum) in delta.iter_mut().enumerate() {
        let mut test = Trial::new(i + 1)?;
        let mut energy = 0_f64;
        for (block, original) in pcm
            .chunks_exact(FRAMES * 2)
            .zip(reference_pcm.chunks_exact(FRAMES * 2))
        {
            let out = test.block(block)?;
            energy += out.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
            *sum += original
                .iter()
                .zip(out)
                .map(|(&a, &b)| f64::from(a - b).powi(2))
                .sum::<f64>();
        }
        if energy < reference * 1e-8 || !energy.is_finite() || !sum.is_finite() {
            return Err("Missing or invalid processed signal".into());
        }
    }
    let [space, eq, amp] = delta.map(|d| (d / reference).sqrt());
    let result = format!(
        "{} frames · relative RMS change · 3D {space:.4} · EQ {eq:.4} · Amp {amp:.4}",
        reference_pcm.len() / 2
    );
    if space.min(eq).min(amp) < 1e-5 {
        return Err(format!("Inconclusive · {result}"));
    }
    Ok(result)
}

pub fn system_audio_check() -> Result<String, String> {
    let mut input = ApplicationAudioCapture::open()?;
    let mut pcm = Vec::with_capacity(48000 * 4);
    let mut chunk = Vec::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) && pcm.len() < 48000 * 4 {
        input.wait_for_audio(15);
        input.read_stereo(&mut chunk)?;
        pcm.extend_from_slice(&chunk[..chunk.len().min(48000 * 4 - pcm.len())]);
    }
    drop(input);
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || compare(&pcm))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "DSP check stopped".to_owned())?
}

fn cpu_time() -> Result<u64, String> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentThread, GetThreadTimes},
    };
    let [mut created, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    // Pseudo-handle is valid for this thread and does not require CloseHandle.
    unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut created,
            &mut end,
            &mut kernel,
            &mut user,
        )
    }
    .map_err(|e| e.to_string())?;
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Ok(ticks(kernel) + ticks(user))
}

pub fn benchmark() -> Result<String, String> {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(measure)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Timing stopped".to_owned())?
}

fn measure() -> Result<String, String> {
    let signal: Vec<f32> = (0..FRAMES)
        .flat_map(|i| {
            [
                (0.13 * i as f32).sin() * 0.08,
                (0.29 * i as f32).sin() * 0.09,
            ]
        })
        .collect();
    let mut lines = Vec::new();
    for (mode, name) in ["Dry", "3D", "EQ", "Amp"].iter().enumerate() {
        let mut trial = Trial::new(mode)?;
        for _ in 0..20 {
            trial.block(&signal)?;
        }
        let mut impulse = vec![0.; FRAMES * 2];
        impulse[0] = 0.1;
        let delay = {
            let mut probe = Trial::new(mode)?;
            let mut response = Vec::new();
            for i in 0..12 {
                response.extend_from_slice(probe.block(&impulse)?);
                if i == 0 {
                    impulse[0] = 0.;
                }
            }
            response
                .chunks_exact(2)
                .position(|f| f[0].abs().max(f[1].abs()) > 1e-6)
                .ok_or("Silent impulse response")? as f64
                / 48.
        };
        let blocks = 5000;
        let mut times = Vec::with_capacity(blocks);
        let start = cpu_time()?;
        for _ in 0..blocks {
            let t = Instant::now();
            std::hint::black_box(trial.block(&signal)?);
            times.push(t.elapsed().as_secs_f64() * 1000.);
        }
        let cpu = (cpu_time()? - start) as f64 * 1e-7;
        times.sort_unstable_by(f64::total_cmp);
        lines.push(format!("{name} · onset {delay:.3} ms · p50 {:.4} ms · p95 {:.4} ms · p99 {:.4} ms · CPU {:.3}% of one core · {} over 10 ms",
            times[blocks/2-1], times[blocks*95/100-1], times[blocks*99/100-1],cpu*10000./blocks as f64, times.iter().filter(|&&t|t>10.).count()));
    }
    Ok(lines.join("\n"))
}

#[test]
fn no_positive_result_for_silence() {
    assert!(compare(&[0.; 9600]).is_err());
    let signal: Vec<f32> = (0..48000)
        .flat_map(|i| [(0.13 * i as f32).sin() * 0.1, 0.])
        .collect();
    assert!(compare(&signal).is_ok());
}

#[test]
fn protected_amp_toggle_preserves_continuity_on_a_sustained_tone() {
    let mut trial = Trial::new(3).unwrap();
    assert_eq!(trial.settings.0, 100);
    let mut previous = 0.;
    let mut worst = 0.0_f32;
    for packet in 0..80 {
        let enabled = packet % 20 < 10;
        trial.control.control().audiophile_params.store(
            if enabled { AMP_DEFAULTS } else { AMP_DEFAULTS & !1 },
            std::sync::atomic::Ordering::Relaxed,
        );
        let pcm: Vec<_> = (packet * FRAMES..(packet + 1) * FRAMES)
            .flat_map(|i| [0.5 * (std::f64::consts::TAU * 93. * i as f64 / 48000.).sin() as f32; 2])
            .collect();
        for frame in trial.block(&pcm).unwrap().chunks_exact(2) {
            worst = worst.max((frame[0] - previous).abs());
            previous = frame[0];
        }
        if packet % 10 == 9 {
            assert_eq!(trial.dsp.audiophile.is_enabled(), enabled);
        }
    }
    assert!(worst < 0.02, "largest adjacent sample step {worst}");
}

#[test]
fn actual_route_keeps_heights_separate_and_can_bypass() {
    let mut trial = Trial::new(1).unwrap();
    let pcm: Vec<_> = (0..FRAMES)
        .flat_map(|i| [(i as f32 * 0.17).sin() * 0.04, 0.025])
        .collect();
    let settings = crate::Listening {
        height_pct: 50,
        ..Default::default()
    };
    for (channels, mask) in [(8, crate::CHANNEL_MASK_5_1_2), (12, super::HEIGHT_714)] {
        let bed = if channels == 8 { 6 } else { 8 };
        trial.settings.1 = volume_boss_dsp::SOUND_3D_FLAG_ENABLED;
        let out = trial
            .routed_block(&pcm, 2, channels, mask, settings)
            .unwrap();
        assert!(out.chunks_exact(channels).any(|f| f[bed].abs() > 1e-5));
        trial.settings.1 = 0;
        let out = trial
            .routed_block(&pcm, 2, channels, mask, settings)
            .unwrap();
        assert!(
            out.chunks_exact(channels)
                .all(|f| f[bed..].iter().all(|x| *x == 0.))
        );
        assert!(crate::measure_peak(out, channels).output > 0.);
    }
}
