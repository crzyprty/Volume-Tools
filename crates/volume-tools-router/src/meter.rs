//! Read-only, in-process diagnostics. Audio never waits on the UI.
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Producer, Split},
};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MeterReading {
    pub generation: u64,
    pub gain: u16,
    pub input: f32,
    pub mix: f32,
    pub tone: f32,
    pub output: f32,
    pub spectrum: [f32; 24],
    pub motion: Option<(u8, [f32; 3])>,
    // Source energy before downmix, ordered FL, FR, C, LFE, BL, BR, SL, SR.
    pub source_energy: [f64; 8],
    pub stereo_peaks: [f32; 2],
    pub reduction_db: f32,
    pub cutoff_hz: f32,
    pub energy: f64,
    pub protected: bool,
    pub true_peak: f32,
    pub samples: u64,
    pub over: u64,
    pub queue_ms: f32,
    pub gaps: u64,
}

impl MeterReading {
    pub fn first_over(&self) -> &'static str {
        if self.input > 1.0 {
            "Input"
        } else if self.mix > 1.0 {
            "Mix / EQ"
        } else if self.tone > 1.0 {
            "Amp"
        } else if self.output > 1.0 {
            "Gain"
        } else if self.true_peak > 1.0 {
            "Inter-sample"
        } else {
            "None"
        }
    }
    fn merge(&mut self, block: Self) {
        if self.generation != block.generation {
            *self = block;
            return;
        }
        self.input = self.input.max(block.input);
        self.mix = self.mix.max(block.mix);
        self.tone = self.tone.max(block.tone);
        self.output = self.output.max(block.output);
        self.energy += block.energy;
        self.spectrum = block.spectrum;
        self.motion = block.motion;
        for (sum,e) in self.source_energy.iter_mut().zip(block.source_energy) { *sum += e; }
        for (peak, value) in self.stereo_peaks.iter_mut().zip(block.stereo_peaks) {
            *peak = peak.max(value);
        }
        self.cutoff_hz = block.cutoff_hz;
        self.protected = block.protected;
        self.reduction_db = self.reduction_db.max(block.reduction_db);
        self.true_peak = self.true_peak.max(block.true_peak);
        self.samples = self.samples.saturating_add(block.samples);
        self.over = self.over.saturating_add(block.over);
        self.queue_ms = block.queue_ms;
        self.gaps = block.gaps;
    }
}
static READOUT: Mutex<Option<HeapCons<MeterReading>>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

pub fn take_meter() -> MeterReading {
    let mut result = MeterReading::default();
    if let Some(queue) = READOUT
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .as_mut()
    {
        while let Some(snapshot) = queue.try_pop() {
            result.merge(snapshot);
        }
    }
    result
}

pub(crate) fn peak(data: &[f32]) -> f32 {
    data.iter().fold(0.0_f32, |a, &b| a.max(b.abs()))
}

// ITU-R BS.1770-5 Annex 2, four polyphase FIRs, exact units of 1/8192.
// The last two phases mirror the first two. Only the meter is oversampled.
pub(super) const FIR: [[f32; 2]; 12] = [
    [14., -239.],
    [90., 240.],
    [-161., -424.],
    [272., 730.],
    [-487., -1364.],
    [1125., 3810.],
    [7964., 6388.],
    [-838., -1641.],
    [390., 832.],
    [-218., -477.],
    [122., 271.],
    [-68., -155.],
];

#[derive(Default)]
pub(crate) struct RouteMeter {
    generation: u64,
    gain: u16,
    history: [[f32; 12]; 12],
    source_energy: [f64; 8],
    pending: MeterReading,
    protection: Option<bool>,
    sender: Option<HeapProd<MeterReading>>,
    gaps: u64,
}

impl RouteMeter {
    pub(crate) fn open() -> Self {
        let (sender, receiver) = HeapRb::new(128).split();
        *READOUT.lock().unwrap_or_else(|err| err.into_inner()) = Some(receiver);
        Self {
            sender: Some(sender),
            ..Self::default()
        }
    }
    pub(crate) fn begin(&mut self, gain: u16, gaps: usize) {
        if self.generation == 0 || self.gain != gain {
            self.generation = NEXT.fetch_add(1, Ordering::Relaxed);
            self.gain = gain;
            self.pending = MeterReading::default();
            self.history = Default::default();
        }
        self.gaps = self.gaps.saturating_add(gaps as u64);
    }

    fn inspect(&mut self, data: &[f32], channels: usize) -> MeterReading {
        let mut r = MeterReading {
            generation: self.generation,
            gain: self.gain,
            gaps: self.gaps,
            samples: data.len() as u64,
            ..Default::default()
        };
        let mut interpolated = 0.0_f32;
        for frame in data.chunks_exact(channels) {
            for (peak, sample) in r.stereo_peaks.iter_mut().zip(frame) {
                *peak = peak.max(sample.abs());
            }
            for (x, h) in frame.iter().zip(&mut self.history) {
                let v = if x.is_finite() { *x } else { 0.0 };
                r.output = r.output.max(v.abs());
                r.energy += f64::from(v).powi(2);
                r.over += u64::from(v.abs() > 1.0);
                h.copy_within(1..12, 0);
                h[11] = v;
                let mut sums = [0.0; 4];
                for i in 0..12 {
                    let [a, b] = FIR[i];
                    sums[0] += h[i] * a;
                    sums[1] += h[i] * b;
                    sums[2] += h[11 - i] * b;
                    sums[3] += h[11 - i] * a;
                }
                for n in sums {
                    interpolated = interpolated.max(n.abs());
                }
            }
        }
        r.true_peak = r.output.max(interpolated / 8192.0);
        r
    }

    pub(crate) fn capture_direction(&mut self, data: &[f32], channels: usize) {
        self.source_energy.fill(0.);
        if !matches!(channels, 2 | 6 | 8) {return;}
        for frame in data.chunks_exact(channels) {
            for (energy,&value) in self.source_energy.iter_mut().zip(frame) {
                if value.is_finite() { *energy += f64::from(value.clamp(-1.,1.)).powi(2); }
            }
        }
        if channels == 6 {
            // Surround pair is carried in positions 4/5 of the 5.1 source.
            self.source_energy.copy_within(4..6, 6);
            self.source_energy[4..6].fill(0.);
        }
    }

    pub(crate) fn record(
        &mut self,
        data: &[f32],
        channels: usize,
        stages: [f32; 3],
        dsp: &mut crate::RouterDsp,
        queue_ms: f32,
    ) {
        // A held RAW peak cannot describe Clean output, even at equal gain.
        let clean = dsp.protected();
        if self.protection.replace(clean).is_some_and(|old| old != clean) {
            self.generation = NEXT.fetch_add(1, Ordering::Relaxed);
            self.pending = MeterReading::default();
            self.history = Default::default();
        }
        let mut r = self.inspect(data, channels);
        [r.input, r.mix, r.tone] = stages;
        r.queue_ms = queue_ms;
        let spectrum = dsp.audiophile.spectrum();
        r.protected = clean;
        // Audio thread owns the engine. The UI gets a copy through the existing meter queue.
        r.motion = unsafe { dsp.engine.as_mut().rendered_motion() };
        if r.output > 1e-6 { r.source_energy = self.source_energy; }
        if r.output > 1e-7 {
            if spectrum.ready {
                r.spectrum = spectrum.bands;
                r.cutoff_hz = spectrum.metrics.codec_cutoff_hz as f32;
            }
            r.reduction_db = dsp.master.reduction;
        }
        self.pending.merge(r);
        if let Some(sender) = self.sender.as_mut() {
            // A hidden UI must never exert backpressure or accumulate ancient peaks.
            let _ = sender.try_push(std::mem::take(&mut self.pending));
        }
    }
}

/// Offline verification with the same four-phase meter as the device route.
pub fn measure_peak(data: &[f32], channels: usize) -> MeterReading {
    assert!((1..=12).contains(&channels));
    let mut meter = RouteMeter::default();
    let mut r = meter.inspect(data, channels);
    // Flush the FIR, including any peak at the end of the last packet.
    let tail = meter.inspect(&[0.; 144][..channels*12], channels);
    r.true_peak = r.true_peak.max(tail.true_peak);
    r
}

#[cfg(test)]
mod tests {
    #[test]
    fn width_controls_stereo_on_virtual_and_native_routes() {
        fn measure(rate: f32, channels: usize, width: u8) -> (f32, f32) {
            let mut dsp = RouterDsp::new(rate, 100, true);
            dsp.set_live_route_mode(true);
            dsp.set_audiophile_params(1 << 30);
            dsp.update(100, volume_boss_dsp::pack_eq_state_3d(false, true, &[0.; 6]));
            dsp.set_3d_params(volume_boss_dsp::pack_sound_3d_params_ex(0, 1, width, 0));
            let mut out = Vec::new();
            let mut energy = [0f32; 2];
            let mut input = vec![0.; channels * 480];
            for packet in 0..42 {
                for (i, f) in input.chunks_exact_mut(channels).enumerate() {
                    let t = std::f32::consts::TAU * (i + packet*480) as f32 / rate;
                    let m = 0.10 * (t * 550.).sin();
                    let s = 0.05 * (t * 2100.).sin();
                    f.fill(0.);
                    f[0] = m + s;
                    f[1] = m - s;
                }
                let pcm = if channels == 8 {
                    let r = dsp.process_7_1_to_stereo(&mut input, &mut out);
                    assert_eq!((r.status, r.clipped_samples), (0,0));
                    &out
                } else {
                    let r = dsp.process_interleaved(&mut input, channels as u32);
                    assert_eq!((r.status, r.clipped_samples), (0,0));
                    &input
                };
                if packet >= 22 {
                    for lr in pcm.chunks_exact(2) {
                        energy[0] += ((lr[0]+lr[1])*0.5).powi(2);
                        energy[1] += ((lr[0]-lr[1])*0.5).powi(2);
                    }
                }
            }
            ((energy[0]/9600.).sqrt(), (energy[1]/9600.).sqrt())
        }
        for rate in [44100., 48000.] {
            for ch in [8, 2] {
                let low = measure(rate,ch,1);
                let auto = measure(rate,ch,0);
                let high = measure(rate,ch,100);
                eprintln!("{rate} {ch}ch mid/side RMS min={low:?} auto={auto:?} max={high:?}");
                assert!(high.1 > low.1*1.5 && auto.1 > low.1 && auto.1 < high.1);
                assert!((0.80..1.20).contains(&(high.0/low.0)));
            }
        }
    }

    #[test]
    fn extended_range_reaches_100_db_only_on_protected_route() {
        assert_eq!(crate::requested_gain(0, true), 0.);
        assert_eq!(crate::requested_gain(50, true), 0.5);
        assert_eq!(crate::requested_gain(100, true), 1.);
        assert_eq!(crate::requested_gain(31623, true), 100_000.);
        assert_eq!(crate::requested_gain(31623, false), 316.23);
        let mut dsp = RouterDsp::new(48000., 31623, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1 << 30);
        dsp.set_extended_boost(true);
        let mut audio = Vec::new();
        for i in 0..120 {
            let mut pcm = [0.000001; 960];
            if i == 110 { pcm[0] = 1.; }
            let r = dsp.process_interleaved(&mut pcm, 2);
            assert_eq!((r.status, r.clipped_samples), (0, 0));
            if i == 0 { assert!(r.peak < 0.001); }
            if i == 108 { assert!((pcm[959] - 0.1).abs() < 1e-5); }
            audio.extend_from_slice(&pcm);
        }
        let m = measure_peak(&audio, 2);
        assert!(m.true_peak <= 1. && m.output > 0.80 && m.over == 0);
        dsp.set_extended_boost(false);
        dsp.clear_pending_output();
        let mut pcm = [0.000001; 960];
        dsp.process_interleaved(&mut pcm, 2);
        dsp.process_interleaved(&mut [0.000001; 960], 2);
        pcm.fill(0.000001);
        dsp.process_interleaved(&mut pcm, 2);
        assert!((pcm[959] - 0.00031623).abs() < 1e-7);
    }

    #[test]
    fn transient_does_not_push_steady_background_down() {
        for (rate, gain) in [(44100, 600), (48000, 600), (96000, 1200)] {
            let mut dsp = RouterDsp::new(rate as f32, gain, false);
            dsp.set_live_route_mode(true);
            dsp.set_audiophile_params(1 << 30);
            dsp.set_extended_boost(true);
            // Settle the 50 dB/s user gain ramp before comparing identical sections.
            for _ in 0..110 {
                dsp.process_interleaved(&mut vec![0.; 2 * (rate / 100)], 2);
            }
            let mut tone = Vec::new();
            let ms = |t: usize| rate * t / 1000;
            for i in 0..ms(240) {
                let accent = (ms(100)..ms(102)).contains(&i);
                let level = if accent { 0.96 } else { 0.008 };
                let sample = level * (std::f32::consts::TAU * 1000. * i as f32 / rate as f32).sin();
                tone.extend_from_slice(&[sample, -0.5*sample]);
            }
            for chunk in tone.chunks_mut(254) { dsp.process_interleaved(chunk, 2); }
            let rms = |t| {
                let m = measure_peak(&tone[2*ms(t)..2*ms(t+20)],2);
                (m.energy/m.samples as f64).sqrt()
            };
            let dip = 20.*(rms(140)/rms(60)).log10();
            eprintln!("{rate} Hz {gain}% after accent: {dip:.2} dB");
            assert!(measure_peak(&tone,2).true_peak <= 1.);
            assert!(dip.abs() < 0.5, "background changed by {dip:.2} dB");
        }
    }

    #[test]
    fn direction_survives_downmix_and_resets_on_silence() {
        let mut meter=RouteMeter::default();
        for (channels, index, expected) in [(2,1,1),(6,4,6),(8,5,5)] {
            let mut input=vec![0.;channels*2];
            input[index]=0.5;
            meter.capture_direction(&input,channels);
            assert_eq!(meter.source_energy[expected],0.25);
            assert_eq!(meter.source_energy.iter().sum::<f64>(),0.25);
        }
        meter.capture_direction(&[0.,f32::NAN],2);
        assert_eq!(meter.source_energy,[0.;8]);
    }

    #[test]
    fn motion_meter_tracks_real_left_and_right_output_with_room_off() {
        for center in [false,true] {
            let mut dsp = RouterDsp::new(16000., 100, true);
            dsp.set_live_route_mode(true);
            dsp.set_audiophile_params(1 << 30);
            dsp.set_3d_params(volume_boss_dsp::pack_sound_3d_params_ex(0,0,0,volume_boss_dsp::ROOM_OFF|3));
            let mut meter = RouteMeter::default();
            meter.begin(100,0);
            let mut out = Vec::new();
            let mut seen = [false;2];
            for block in 0..120 {
                let mut input = vec![0.;8*320];
                for (i,f) in input.chunks_exact_mut(8).enumerate() {
                    let x = 0.08 * (std::f32::consts::TAU * i as f32/32.).sin();
                    if center { f[2]=x; } else { f[0]=x; f[1]=x; }
                }
                dsp.process_7_1_to_stereo(&mut input,&mut out);
                meter.record(&out,2,[0.1;3],&mut dsp,0.);
                let (mode,[pan,_,_]) = meter.pending.motion.unwrap();
                assert_eq!(mode,3);
                if matches!(block,37|112) {
                    let [l,r]=meter.pending.stereo_peaks;
                    eprintln!("center={center}, pan={pan:.2}, L={l:.4}, R={r:.4}");
                    if pan > 0.75 && r > l * 1.45 { seen[1]=true; }
                    if pan < -0.75 && l > r * 1.45 { seen[0]=true; }
                }
                meter.pending=Default::default();
            }
            assert_eq!(seen,[true,true]);
            dsp.set_3d_params(volume_boss_dsp::pack_sound_3d_params_ex(0,0,0,volume_boss_dsp::ROOM_OFF));
            dsp.process_7_1_to_stereo(&mut vec![0.01; 8*320],&mut out);
            meter.record(&out,2,[0.1;3],&mut dsp,0.);
            assert!(meter.pending.motion.is_none());
        }
    }

    #[test]
    fn protected_boost_recovers_quiet_audio_between_transients() {
        for restore in [0, 1 | 16 | 32 | (28 << 9) | (22 << 16) | (20 << 23)] {
            let mut levels = Vec::new();
            for gain in [100, 681, 1500, 3162, 31623] {
                let mut dsp = RouterDsp::new(48000., gain, false);
                dsp.set_live_route_mode(true);
                dsp.set_audiophile_params((1 << 30) | restore);
                let mut audio = Vec::new();
                let mut stereo = Vec::new();
                // An 8-channel Windows mix carrying stereo with a short accent every 100 ms.
                for packet in 0..60 {
                    let mut input = [0.; 8 * 480];
                    for (i, frame) in input.chunks_exact_mut(8).enumerate() {
                        let a = if packet % 10 == 0 && i < 96 { 0.90 } else { 0.024 };
                        frame[0] = a * (std::f32::consts::TAU * i as f32 / 48.).sin();
                        frame[1] = frame[0];
                    }
                    let r = dsp.process_7_1_to_stereo(&mut input, &mut stereo);
                    assert_eq!((r.status, r.clipped_samples), (0, 0));
                    audio.extend_from_slice(&stereo);
                }
                let m = measure_peak(&audio, 2);
                let quiet = measure_peak(&audio[55 * 960..], 2);
                let db = 10. * (quiet.energy / quiet.samples as f64).log10();
                eprintln!("amp={} gain={gain} quiet RMS={db:.2} dBFS, peak={:.3}", restore != 0, m.true_peak);
                assert!(m.true_peak <= 1. && m.over == 0 && db.is_finite());
                levels.push(db);
            }
            assert!(levels[4] - levels[0] > 12., "{levels:?}");
            assert!(levels[4] - levels[2] > 2., "{levels:?}");
            // 0.024 * 31.62 already reaches 0.759, just 0.78 dB below
            // the 0.83 ceiling. Do not require extra ducking to create headroom.
            assert!(levels[3] >= -6. && levels[4] >= levels[3] - 0.1, "{levels:?}");
        }
    }

    #[test]
    fn protected_direct_keeps_clean_peaks_linear() {
        let mut dsp = RouterDsp::new(48000., 100, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1 << 30);
        let mut tone: Vec<f32> = (0..4800)
            .map(|i| 0.80 * (std::f32::consts::TAU * i as f32 / 48.).sin())
            .collect();
        dsp.process_interleaved(&mut tone, 1);
        assert!((measure_peak(&tone, 1).output - 0.80).abs() < 1e-5);
    }

    #[test]
    fn protected_sine_preserves_shape_and_stereo_balance_across_packets() {
        for rate in [44100., 48000., 96000., 192000.] {
            let mut dsp = RouterDsp::new(rate, 31623, false);
            dsp.set_live_route_mode(true);
            dsp.set_audiophile_params(1 << 30);
            let mut tone = Vec::new();
            for i in 0..9600 {
                let x = 0.90 * (std::f64::consts::TAU * i as f64 / 48.).sin() as f32;
                tone.extend_from_slice(&[x, -0.5 * x]);
            }
            for block in tone.chunks_mut(254) {
                dsp.process_interleaved(block, 2);
            }
            let m = measure_peak(&tone, 2);
            assert!(m.output > 0.8 && m.true_peak <= 1.);
            // A clean sine repeats its shape irrespective of the initial delay.
            // Verify its second-order recurrence to detect added harmonics.
            let c = 2. * (std::f32::consts::TAU / 48.).cos();
            for f in tone[9600..].windows(5).step_by(2) {
                assert!((f[0] - c * f[2] + f[4]).abs() < 1e-5);
                assert_eq!(f[1], -0.5 * f[0]);
            }
            dsp.update(100, 0);
            // Allow the peak hold and recovery interval, independent of rate.
            let mut quiet = vec![0.01; 2 * rate as usize / 25];
            dsp.process_interleaved(&mut quiet[..512], 2);
            dsp.process_interleaved(&mut quiet[512..], 2);
            assert!((quiet[quiet.len() - 1] - 0.01).abs() < 1e-6);
        }
    }

    #[test]
    fn protected_downmix_and_max_gain_are_bounded() {
        for rate in [8000., 16000., 22050., 44100., 48000., 96000., 192000.] {
            for restore in [0, 1 | 16 | 32 | (28 << 9) | (22 << 16) | (20 << 23)] {
                for gain in [100, 3162, 31623] {
                    let mut dsp = RouterDsp::new(rate, gain, false);
                    dsp.set_live_route_mode(true);
                    dsp.set_audiophile_params((1 << 30) | restore);
                    let mut out = Vec::new();
                    let mut all = Vec::new();
                    for packet in 0..6 {
                        let mut source = vec![0.; 8 * 480];
                        for (i, f) in source.chunks_exact_mut(8).enumerate() {
                            let x = if packet == 0 {
                                0.8
                            } else if packet == 1 {
                                if i % 4 < 2 { 0.8 } else { -0.8 }
                            } else {
                                0.75 * (i as f32 * 0.19).sin()
                            };
                            f.fill(x);
                        }
                        let r = dsp.process_7_1_to_stereo(&mut source, &mut out);
                        assert_eq!((r.status, r.clipped_samples), (0, 0));
                        assert!(out.iter().all(|s| s.is_finite()));
                        all.extend_from_slice(&out);
                    }
                    let measured = measure_peak(&all, 2);
                    assert!(
                        measured.output > 0.15 && measured.true_peak <= 1.0,
                        "{rate} {gain} {restore} {measured:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn protected_direct_preserves_quiet_gain_and_clears_after_mute() {
        let mut dsp = RouterDsp::new(48000., 31623, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1 << 30);
        let mut buf = [0.0001; 960];
        dsp.process_interleaved(&mut buf, 2);
        assert!((buf[500] - 0.031623).abs() < 1e-6);
        dsp.clear_pending_output();
        buf.fill(0.);
        dsp.process_interleaved(&mut buf, 2);
        assert!(buf.iter().all(|x| *x == 0.));
    }
    #[test]
    fn invalid_and_high_frequency_input_cannot_poison_protection() {
        let mut dsp = RouterDsp::new(48000., 100, false);
        dsp.set_live_route_mode(true);
        dsp.set_audiophile_params(1 << 30);
        let mut test = vec![0.; 4800];
        for (i, f) in test.chunks_exact_mut(2).enumerate() {
            f.fill(if i % 4 < 2 { 0.8 } else { -0.8 });
        }
        test[0] = f32::NAN;
        test[1] = f32::INFINITY;
        for s in test.chunks_mut(74) {
            dsp.process_interleaved(s, 2);
        }
        let result = measure_peak(&test, 2);
        assert!(result.true_peak <= 1. && result.output > 0.4);
        assert!(dsp.reduction_db() > 0.);
    }
    use super::*;
    use crate::RouterDsp;
    #[test]
    fn identifies_surround_and_gain_overloads() {
        for (n, level, gain, stage) in [
            (2, 0.8, 100, "None"),
            (3, 0.6, 100, "Mix / EQ"),
            (8, 0.8, 100, "Mix / EQ"),
            (2, 0.1, 2448, "Gain"),
            (1, 1.2, 100, "Input"),
        ] {
            let mut dsp = RouterDsp::new(48000., gain, false);
            dsp.set_live_route_mode(true);
            let mut src = vec![0f32; 8 * 4800];
            for (i, frame) in src.chunks_exact_mut(8).enumerate() {
                frame[..n].fill(level * (i as f32 * std::f32::consts::TAU / 48.).sin());
            }
            let mut out = Vec::new();
            let raw = peak(&src);
            let report = dsp.process_7_1_to_stereo(&mut src, &mut out);
            let mut meter = RouteMeter::default();
            meter.begin(gain as u16, 0);
            let mut r = meter.inspect(&out, 2);
            r.input = raw;
            r.mix = dsp.mix_peak;
            r.tone = dsp.tone_peak;
            assert_eq!(r.first_over(), stage);
            assert_eq!(r.over, report.clipped_samples as u64);
        }
    }
    #[test]
    fn gain_change_replaces_old_peak_preserving_new_first_block() {
        let mut m = RouteMeter::default();
        m.begin(100, 0);
        let mut r = m.inspect(&[9., 0.], 2);
        m.begin(681, 1);
        r.merge(m.inspect(&[2., 0.], 2));
        m.begin(681, 0);
        r.merge(m.inspect(&[0.1, 0.1], 2));
        assert_eq!((r.output, r.over, r.samples, r.gaps), (2., 1, 4, 1));
        assert_eq!(r.true_peak, 2.);
    }
    #[test]
    fn intersample_peaks_survive_packet_boundaries() {
        let mut m = RouteMeter::default();
        m.begin(100, 0);
        let mut r = MeterReading::default();
        for _ in 0..64 {
            for v in [0.8, 0.8, -0.8, -0.8] {
                r.merge(m.inspect(&[v, 0.], 2));
            }
        }
        assert_eq!(r.over, 0);
        assert_eq!(r.output, 0.8);
        assert!(r.true_peak > 1.06 && r.true_peak < 1.4);
        assert_eq!(r.first_over(), "Inter-sample");
    }
}
