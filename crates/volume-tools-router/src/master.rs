//! Slider and dubbing control ramps, plus optional linked output dynamics.
//! Raw playback uses only the control ramps, independent of the signal.
use audiophile_engine::dsp::Biquad;
use std::f64::consts::{FRAC_1_SQRT_2 as Q, TAU};
use volume_boss_dsp::{
    NUM_7_1_CHANNELS as RESTORE_CHANNELS, object_scene::SPATIAL_BED_7_1_4_CHANNELS as N,
};
// Reserve ~1.6 dB for reconstruction at an abrupt stream stop. The detector
// can see future samples during playback but can't predict a device cut.
const CEILING: f64 = 0.83;
const MAX_GAIN: f64 = 100_000.;

/// Keep the live slider on an audio clock. A long WASAPI packet may cross
/// from the normal range into the slower extended range partway through.
pub(crate) struct Gain {
    pub current: f64,
    pub target: f64,
    pub extended_from: Option<f64>,
}

pub(crate) fn duck_target(amount: f32) -> f64 {
    // Auto/100 lowers the original bed by 12 dB while TTS plays separately.
    10f64.powf(-0.6 * f64::from(amount.clamp(0., 1.)))
}

#[derive(Clone, Copy)]
struct Split {
    lp: [Biquad; 2],
    hp: [Biquad; 2],
}
impl Split {
    fn new(hz: f64, rate: f64) -> Self {
        Self {
            lp: [Biquad::low_pass(hz, rate, Q); 2],
            hp: [Biquad::high_pass(hz, rate, Q); 2],
        }
    }
    fn run(&mut self, x: f64) -> (f64, f64) {
        let l = self.lp[0].process(x);
        let h = self.hp[0].process(x);
        (self.lp[1].process(l), self.hp[1].process(h))
    }
}
fn bell(rate: f64, hz: f64, q: f64, db: f64) -> Biquad {
    let (s, c) = (TAU * hz / rate).sin_cos();
    let a = 10f64.powf(db / 40.);
    let alpha = s / (2. * q);
    Biquad::from_raw(
        1. + alpha * a,
        -2. * c,
        1. - alpha * a,
        1. + alpha / a,
        -2. * c,
        1. - alpha / a,
    )
}

#[derive(Clone, Copy)]
struct Bands {
    tone: [Biquad; 4],
    low: Split,
    high: Split,
    align: Split,
}
impl Bands {
    fn new(rate: f64) -> Self {
        let high = Split::new(3500., rate);
        Self {
            tone: [
                Biquad::high_pass(24., rate, Q),
                bell(rate, 260., 1.5, -0.8),
                bell(rate, 1100., 2.2, -0.4),
                bell(rate, 2800., 1.1, 0.8),
            ],
            low: Split::new(250., rate),
            high,
            align: high,
        }
    }
    fn run(&mut self, mut x: f64) -> [f64; 3] {
        for f in &mut self.tone {
            x = f.process(x);
        }
        let (low, rest) = self.low.run(x);
        let (mid, hi) = self.high.run(rest);
        // Match the phase of the second LR4 crossover on the bass branch.
        let (u, v) = self.align.run(low);
        [u + v, mid, hi]
    }
}

pub(crate) struct Master {
    rate: f64,
    // The optional legacy multiband processor only handles source beds up
    // to 7.1. Peak protection also covers the four height channels.
    filters: [Bands; RESTORE_CHANNELS],
    envelope: [f64; 3],
    power: f64,
    blend: f64,
    rms_step: f64,
    attack: f64,
    release: f64,
    level: f64,
    // PCM in the live route is f32. Keep the sidechain, filter and gain
    // calculations in f64, but don't double the storage of delayed frames.
    lag: Box<[[f32; N]]>,
    pos: usize,
    history: [[f64; 12]; N],
    fir_tail: [u8; N],
    limits: Box<[f64]>,
    limit_pos: usize,
    limit_sum: f64,
    hold: usize,
    below_half: usize,
    held_peak: f64,
    recent_peak: f64,
    previous_peak: f64,
    window_left: usize,
    window_frames: usize,
    hold_frames: usize,
    trough_frames: usize,
    resume_frames: usize,
    transient_decay: f64,
    rise: f64,
    fall: f64,
    duck_attack: f64,
    duck: f64,
    channels: usize,
    pub reduction: f32,
}

impl Master {
    pub fn new(rate: f64) -> Self {
        let lookahead = (rate * 0.001).ceil().max(1.) as usize;
        Self {
            rate,
            filters: [Bands::new(rate); RESTORE_CHANNELS],
            envelope: [0.; 3],
            power: 0.,
            blend: 0.,
            rms_step: 1. - (-1. / (0.12 * rate)).exp(),
            attack: 1. - (-1. / (0.003 * rate)).exp(),
            release: 1. - (-1. / (0.09 * rate)).exp(),
            level: 1.,
            lag: vec![[0.; N]; lookahead + 12].into_boxed_slice(),
            pos: 0,
            history: [[0.; 12]; N],
            fir_tail: [0; N],
            limits: vec![0.; lookahead].into_boxed_slice(),
            limit_pos: 0,
            limit_sum: 0.,
            hold: 0,
            below_half: 0,
            held_peak: 0.,
            recent_peak: 0.,
            previous_peak: 0.,
            window_left: 0,
            window_frames: (rate * 0.006).ceil() as usize,
            hold_frames: (rate * 0.026).ceil() as usize,
            trough_frames: (rate * 0.010).ceil() as usize,
            resume_frames: 0,
            transient_decay: (-1. / (rate * 0.0035)).exp(),
            rise: 10f64.powf(40. / rate),
            fall: 10f64.powf(-100. / rate),
            duck_attack: 1. - (-1. / (rate * 0.012)).exp(),
            duck: 1.,
            channels: 0,
            reduction: 0.,
        }
    }
    pub(crate) fn latency_frames(&self) -> usize {
        self.lag.len()
    }

    // Advance once per frame, including across packet boundaries. The offset
    // lets a silent stream ramp up from zero and mute reach zero exactly.
    #[inline]
    pub(crate) fn manual_gain(&self, current: f64, target: f64) -> f64 {
        if current < target {
            target.min((current + 1.) * self.rise - 1.)
        } else if current > target {
            target.max((current + 1.) * self.fall - 1.)
        } else {
            target
        }
    }

    #[inline]
    pub(crate) fn next_duck(&mut self, target: f64) -> f64 {
        let delta = target - self.duck;
        if delta.abs() < 1e-8 {
            self.duck = target;
        } else {
            self.duck += delta
                * if delta < 0. {
                    self.duck_attack
                } else {
                    self.release
                };
        }
        self.duck
    }

    pub fn reset(&mut self) {
        self.filters = [Bands::new(self.rate); RESTORE_CHANNELS];
        self.envelope = [0.; 3];
        self.power = 0.;
        self.blend = 0.;
        self.level = 1.;
        self.lag.fill([0.; N]);
        self.pos = 0;
        self.history = [[0.; 12]; N];
        self.fir_tail = [0; N];
        self.limits.fill(0.);
        self.limit_pos = 0;
        self.limit_sum = 0.;
        self.hold = 0;
        self.below_half = 0;
        self.held_peak = 0.;
        self.recent_peak = 0.;
        self.previous_peak = 0.;
        self.window_left = 0;
        self.channels = 0;
        self.resume_frames = 0;
        self.duck = 1.;
        self.reduction = 0.;
    }

    // Four ITU FIR phases, including the 11 samples from the previous packets.
    fn protect(&mut self, x: &[f64], out: &mut [f32], gain: f64, decay: f64) -> f64 {
        let mut peak = 0f64;
        for ((&sample, h), tail) in x.iter().zip(&mut self.history).zip(&mut self.fir_tail) {
            // A stereo mix can occupy just two lanes of a surround bed.
            // Skip the silent lanes only once all FIR taps have drained.
            if sample != 0. {
                *tail = h.len() as u8;
            } else if *tail > 0 {
                *tail -= 1;
            } else {
                continue;
            }
            peak = peak.max(sample.abs());
            h.copy_within(1.., 0);
            h[11] = sample;
            let mut p = [0.; 4];
            for (i, [a, b]) in super::meter::FIR.iter().enumerate() {
                p[0] += h[i] * f64::from(*a);
                p[1] += h[i] * f64::from(*b);
                p[2] += h[11 - i] * f64::from(*b);
                p[3] += h[11 - i] * f64::from(*a);
            }
            for v in p {
                peak = peak.max(v.abs() / 8192.);
            }
        }
        // Detect before gain. A loud transient must not leave a gain-dependent
        // attenuation behind when the user moves the slider back to unity.
        // Keep a bounded 6-12 ms record of what is still playing, independent
        // of packet size. A single impulse must not set the level of later speech.
        if self.window_left == 0 {
            self.previous_peak = self.recent_peak;
            self.recent_peak = 0.;
            self.window_left = self.window_frames;
        }
        self.window_left -= 1;
        self.recent_peak = self.recent_peak.max(peak);
        // Allow slightly unequal sampled peaks. Hold through one half cycle
        // at 20 Hz, but release an isolated hit once the recent program has
        // stayed below half amplitude for 10 ms (a 20 Hz trough lasts 8.33 ms).
        self.below_half = if peak < 0.5 * self.held_peak {
            self.below_half.saturating_add(1)
        } else {
            0
        };
        if peak >= 0.9999 * self.held_peak {
            self.held_peak = self.held_peak.max(peak);
            self.hold = self.hold_frames;
        } else if self.hold > 0 && self.below_half < self.trough_frames {
            self.hold -= 1;
        } else {
            self.hold = 0;
            // Only accelerate recovery above the recent program peaks. Keep
            // the slow release for sustained tones and near the normal envelope.
            let body = self.previous_peak.max(self.recent_peak);
            let normal = self.held_peak * decay;
            let transient = (self.held_peak * self.transient_decay).max(1.04 * body);
            self.held_peak = normal.min(transient).max(peak);
        }
        // Smooth the common channel limit over the lookahead. The extra 12
        // delayed frames let all FIR phases contribute before a peak is played.
        let limit = gain.min(CEILING / self.held_peak.max(CEILING / MAX_GAIN));
        self.limit_sum += limit - self.limits[self.limit_pos];
        self.limits[self.limit_pos] = limit;
        self.limit_pos = (self.limit_pos + 1) % self.limits.len();
        let delayed = &mut self.lag[self.pos];
        let applied = (self.limit_sum / self.limits.len() as f64).max(0.);
        let ratio = if gain > 0. { limit / gain } else { 1. };
        for (i, y) in out.iter_mut().enumerate() {
            *y = (f64::from(delayed[i]) * applied * self.duck).clamp(-CEILING, CEILING) as f32;
            delayed[i] = x[i] as f32;
        }
        self.pos = (self.pos + 1) % self.lag.len();
        ratio
    }

    pub fn process(
        &mut self,
        data: &mut [f32],
        channels: usize,
        gain: &mut Gain,
        restore: bool,
        mask: f32,
    ) -> (f32, u32) {
        if !(1..=N).contains(&channels) || data.is_empty() || !data.len().is_multiple_of(channels) {
            return (0., 0);
        }
        if self.channels != channels {
            if self.channels != 0 {
                self.reset();
            }
            self.channels = channels;
            // After a mute the route also fades its first 10 ms of PCM.
            // Keep the gain ramp on that clock even for one-frame packets.
            if gain.current == 0. && gain.target > 0. && gain.extended_from.is_none() {
                self.resume_frames = (self.rate * 0.010).ceil() as usize;
            }
        }
        let restore = restore && channels <= RESTORE_CHANNELS;
        // Apply the dub dip after dynamics so normalization cannot undo it.
        let duck_target = duck_target(mask);
        let mut peak = 0f32;
        let mut minimum = 1f64;
        let extend = if gain.extended_from.is_some() {
            10f64.powf(2.5 / self.rate)
        } else {
            1.
        };
        let fade = 1. / (self.rate * 0.015);
        // Recover faster between accents as the slider rises. Keep a longer
        // release at ordinary levels to preserve dynamics and avoid pumping.
        let boost = (gain.target.max(1.).log10() / 2.5).clamp(0., 2.);
        let recovery_seconds = 0.090 - 0.069 * boost.min(1.) - 0.003 * (boost - 1.).max(0.);
        let decay = (-1. / (self.rate * recovery_seconds)).exp();
        for frame in data.chunks_exact_mut(channels) {
            if let Some(base) = gain.extended_from {
                self.resume_frames = 0;
                let g = gain.current;
                gain.current = if g > gain.target {
                    self.manual_gain(g, gain.target)
                } else if g < base {
                    self.manual_gain(g, base)
                } else {
                    gain.target.min(g * extend)
                };
            } else if self.resume_frames > 0 {
                gain.current += (gain.target - gain.current) / self.resume_frames as f64;
                self.resume_frames -= 1;
            } else {
                gain.current = self.manual_gain(gain.current, gain.target);
            }
            let mut x = [0.; N];
            for (s, v) in frame.iter().zip(&mut x) {
                // Preserve over-range PCM for the linked detector. Clamping
                // a hot channel here would flatten it before any attenuation.
                *v = if s.is_finite() { f64::from(*s) } else { 0. };
            }
            self.blend = (self.blend + if restore { fade } else { -fade }).clamp(0., 1.);
            if self.blend > 0. {
                let mut bands = [[0.; 3]; RESTORE_CHANNELS];
                let mut top = [0f64; 3];
                let mut energy = 0.;
                for i in 0..channels {
                    x[i] = x[i].clamp(-8., 8.);
                    energy += x[i] * x[i];
                    bands[i] = self.filters[i].run(x[i]);
                    for (max, b) in top.iter_mut().zip(bands[i]) {
                        *max = max.max(b.abs());
                    }
                }
                self.power += self.rms_step * (energy / channels as f64 - self.power);
                // Bounded RMS levelling, gated to avoid raising background noise in pauses.
                let rms = self.power.sqrt();
                let desired = if rms > 0.001 {
                    (0.14 / rms).clamp(1., 2.)
                } else {
                    1.
                };
                self.level += self.rms_step * (desired - self.level);
                let mut scale = [0.; 3];
                for i in 0..3 {
                    let v = &mut self.envelope[i];
                    *v += (top[i] - *v)
                        * if top[i] > *v {
                            self.attack
                        } else {
                            self.release
                        };
                    let threshold = [0.30, 0.23, 0.16][i];
                    scale[i] = (threshold / v.max(threshold)).sqrt();
                }
                for i in 0..channels {
                    let wet =
                        (bands[i][0] * scale[0] + bands[i][1] * scale[1] + bands[i][2] * scale[2])
                            * self.level;
                    x[i] += self.blend * (wet - x[i]);
                }
            }
            // Let the linked lookahead stage handle transients. Reshaping
            // individual samples here added harmonics before the detector.
            self.next_duck(duck_target);
            minimum = minimum.min(self.protect(&x[..channels], frame, gain.current, decay));
            for s in frame {
                peak = peak.max(s.abs());
            }
        }
        self.reduction = (-20. * minimum.log10()) as f32;
        (peak, 0)
    }
}

use audiophile_engine::{
    NeuralBackend, NeuralError, NeuralFrame, NeuralWorker, OnnxModelSpec, OnnxProfile,
    OrtNeuralBackend,
};

struct OptionalModel {
    spec: OnnxModelSpec,
    backend: Option<OrtNeuralBackend>,
}
impl NeuralBackend for OptionalModel {
    fn process_frame(
        &mut self,
        input: &NeuralFrame,
        output: &mut NeuralFrame,
    ) -> Result<(), NeuralError> {
        // This executes on the neural worker. Initialization and inference never block the route.
        if self.backend.is_none() {
            self.backend = Some(OrtNeuralBackend::load(self.spec.clone())?);
        }
        self.backend.as_mut().unwrap().process_frame(input, output)
    }
}
pub(crate) fn model_worker() -> Option<NeuralWorker> {
    let base = std::env::current_exe().ok()?.parent()?.join("models");
    let model = base.join("restorer.onnx");
    let runtime = base.join("onnxruntime.dll");
    if !model.is_file() || !runtime.is_file() {
        return None;
    }
    let spec = OnnxModelSpec::for_profile(OnnxProfile::Generic, model, Some(runtime));
    NeuralWorker::start(OptionalModel {
        spec,
        backend: None,
    })
    .ok()
}

#[test]
fn clean_gain_and_resume_follow_frames_across_packet_sizes() {
    fn render(rate: usize, packet: usize) -> Vec<f32> {
        let mut m = Master::new(rate as f64);
        let mut gain = Gain {
            current: 0.,
            target: 1.,
            extended_from: None,
        };
        let mut out = Vec::new();
        for target in [1., 316.23, 1.] {
            gain.target = target;
            let mut pcm = vec![0.001; rate / 12];
            for chunk in pcm.chunks_mut(packet) {
                m.process(chunk, 1, &mut gain, false, 0.);
                assert_eq!(m.reduction, 0.);
            }
            assert!((f64::from(*pcm.last().unwrap()) - 0.001 * target).abs() < 1e-6);
            out.extend(pcm);
        }
        out
    }
    for rate in [8_000, 44_100, 48_000, 96_000] {
        let reference = render(rate, 480);
        for packet in [1, 127, 4096] {
            assert!(
                reference == render(rate, packet),
                "{rate} Hz / {packet} frames"
            );
        }
    }
}

#[test]
fn clean_preserves_pcm_after_delay_and_clears_unused_lanes() {
    let mut m = Master::new(48_000.);
    let mut gain = Gain {
        current: 1.,
        target: 1.,
        extended_from: None,
    };
    assert_eq!(m.latency_frames(), 60);
    for channels in [1, 2, 6, 8, 12, 2] {
        let mut input = vec![0.; 241 * channels];
        // Single-LSB 24-bit pulses and isolated impulses followed by
        // digital silence exercise the FIR tail.
        for (i, frame) in input.chunks_exact_mut(channels).enumerate() {
            frame[0] = if i % 2 == 0 { 1. } else { -1. } / 8_388_608.;
            if i == 1 || i == 63 {
                frame[channels - 1] = 0.4375;
            }
        }
        let mut pcm = input.clone();
        for chunk in pcm.chunks_mut(7 * channels) {
            m.process(chunk, channels, &mut gain, false, 0.);
        }
        let delay = channels * m.latency_frames();
        assert!(pcm[..delay].iter().all(|&v| v == 0.));
        assert_eq!(&pcm[delay..], &input[..input.len() - delay]);
        if channels > 1 {
            assert_eq!(m.fir_tail[channels - 1], 0);
            assert_eq!(m.history[channels - 1], [0.; 12]);
        }
    }
}

#[test]
fn clean_links_last_channel_at_maximum_gain_without_early_clipping() {
    for channels in [1, 2, 6, 8, 12] {
        let mut m = Master::new(48_000.);
        let mut gain = Gain {
            current: 316.23,
            target: 316.23,
            extended_from: None,
        };
        let mut pcm = vec![0.; 1_920 * channels];
        for (i, frame) in pcm.chunks_exact_mut(channels).enumerate() {
            let value = if i % 4 < 2 { 12. } else { -12. };
            frame[0] = -0.25 * value;
            frame[channels - 1] = value;
        }
        for chunk in pcm.chunks_mut(37 * channels) {
            m.process(chunk, channels, &mut gain, false, 0.);
        }
        let measured = crate::measure_peak(&pcm, channels);
        assert!(measured.output > 0.35 && measured.true_peak <= 1.);
        assert!(m.reduction > 50.);
        if channels > 1 {
            for frame in pcm.chunks_exact(channels) {
                assert_eq!(frame[0], -0.25 * frame[channels - 1]);
                assert!(frame[1..channels - 1].iter().all(|&v| v == 0.));
            }
        }
    }
}

#[test]
fn linked_limiter_preserves_bass_waveform_at_high_gain() {
    // Measure the residual after fitting a single gain to the delayed input.
    // A varying gain inside each bass cycle creates audible harmonics.
    for rate in [44100, 48000, 96000] {
        let mut m = Master::new(rate as f64);
        for hz in [20., 30., 40., 80.] {
            m.reset();
            let x: Vec<_> = (0..rate / 2)
                .map(|i| (0.4 * (TAU * hz * i as f64 / rate as f64).sin()) as f32)
                .collect();
            let mut y = x.clone();
            for chunk in y.chunks_mut(127) {
                let mut gain = Gain {
                    current: 50.,
                    target: 50.,
                    extended_from: None,
                };
                m.process(chunk, 1, &mut gain, false, 0.);
            }
            let start = rate / 4;
            let input = &x[start - m.latency_frames()..];
            let output = &y[start..];
            let dot = |a: &[f32], b: &[f32]| -> f64 {
                a.iter()
                    .zip(b)
                    .map(|(&l, &r)| f64::from(l) * f64::from(r))
                    .sum()
            };
            let input = &input[..output.len()];
            let gain = dot(input, output) / dot(input, input);
            let error: f64 = input
                .iter()
                .zip(output)
                .map(|(&x, &y)| (gain * f64::from(x) - f64::from(y)).powi(2))
                .sum();
            let residual = (error / dot(output, output)).sqrt();
            eprintln!(
                "{rate} Hz / {hz} Hz bass residual = {:.6}%",
                residual * 100.
            );
            assert!(gain > 2. && residual < 0.0001);
        }
    }
}

#[test]
fn dub_reduces_the_bed_by_twelve_db_then_recovers() {
    let mut m = Master::new(48000.);
    let mut block = [0.1; 960];
    for (mask, count, expected) in [(0., 4, 0.1), (1., 20, 0.025118864), (0., 90, 0.1)] {
        for _ in 0..count {
            block.fill(0.1);
            let mut gain = Gain {
                current: 1.,
                target: 1.,
                extended_from: None,
            };
            m.process(&mut block, 2, &mut gain, false, mask);
        }
        assert!((block[958] - expected).abs() < 0.0001);
    }
}
