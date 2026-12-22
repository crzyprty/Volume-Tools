use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::analyzer::ContentMetrics;
use crate::dsp::{Biquad, StereoSample};

#[cfg(feature = "onnx")]
mod ort_backend;
#[cfg(feature = "onnx")]
pub use ort_backend::{OnnxLayout, OnnxModelSpec, OrtNeuralBackend};

pub const NEURAL_FRAME_SAMPLES: usize = 960;
pub const NEURAL_STEREO_CHUNK_FRAMES: usize = NEURAL_FRAME_SAMPLES / 2; // 480 frames = 10 ms @ 48 kHz
const NEURAL_HOP_FRAMES: usize = NEURAL_STEREO_CHUNK_FRAMES / 2; // 240 frames = 50% overlap-add
const NEURAL_OUT_RING_FRAMES: usize = NEURAL_STEREO_CHUNK_FRAMES * 2;
const QUEUE_CAPACITY: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NeuralMode {
    PureDsp,
    #[default]
    Auto,
    Required,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnnxProfile {
    #[default]
    Generic,
    /// Lossy music restoration profile compatible with JusperLee/Apollo Band-Sequence models.
    ApolloMusic,
    /// Ultra-fast Vocos + Linkwitz-Riley bandwidth extension compatible with LavaSR-ONNX.
    LavaSr,
    /// Micro-model super-resolution compatible with FlashSR / NovaSR.
    FlashSr,
}

#[derive(Clone, Copy)]
pub struct NeuralFrame {
    pub sequence: u64,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub valid_samples: u16,
    pub samples: [f32; NEURAL_FRAME_SAMPLES],
}

impl Default for NeuralFrame {
    fn default() -> Self {
        Self {
            sequence: 0,
            sample_rate_hz: 48_000,
            channels: 2,
            valid_samples: 0,
            samples: [0.0; NEURAL_FRAME_SAMPLES],
        }
    }
}

impl fmt::Debug for NeuralFrame {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NeuralFrame")
            .field("sequence", &self.sequence)
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("channels", &self.channels)
            .field("valid_samples", &self.valid_samples)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuralError(pub String);

impl fmt::Display for NeuralError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for NeuralError {}

pub trait NeuralBackend: Send + 'static {
    fn process_frame(
        &mut self,
        input: &NeuralFrame,
        output: &mut NeuralFrame,
    ) -> Result<(), NeuralError>;
}

/// Shared streaming restoration / super-resolution interface across neural profiles
/// (`ApolloMusic`, `LavaSr`, `FlashSr`, `NovaSR`).
pub trait NeuralUpscaler: NeuralBackend {
    fn profile(&self) -> OnnxProfile;
    fn chunk_frames(&self) -> usize {
        NEURAL_STEREO_CHUNK_FRAMES
    }
    fn overlap_frames(&self) -> usize {
        NEURAL_HOP_FRAMES
    }
    fn upscale_chunk(
        &mut self,
        input: &NeuralFrame,
        output: &mut NeuralFrame,
    ) -> Result<(), NeuralError> {
        self.process_frame(input, output)
    }
}

pub struct NeuralWorker {
    input: HeapProd<NeuralFrame>,
    output: HeapCons<NeuralFrame>,
    stop: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    dropped_input: Arc<AtomicU64>,
    dropped_output: Arc<AtomicU64>,
    handle: Option<JoinHandle<()>>,
}

impl NeuralWorker {
    pub fn start<B: NeuralBackend>(mut backend: B) -> Result<Self, NeuralError> {
        let in_rb = HeapRb::<NeuralFrame>::new(QUEUE_CAPACITY);
        let out_rb = HeapRb::<NeuralFrame>::new(QUEUE_CAPACITY);
        let (input_prod, mut input_cons) = in_rb.split();
        let (mut output_prod, output_cons) = out_rb.split();

        let stop = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(AtomicBool::new(false));
        let dropped_input = Arc::new(AtomicU64::new(0));
        let dropped_output = Arc::new(AtomicU64::new(0));
        let worker_stop = Arc::clone(&stop);
        let worker_failed = Arc::clone(&failed);
        let worker_dropped_output = Arc::clone(&dropped_output);

        let handle = thread::Builder::new()
            .name("audiophile-neural-worker".to_owned())
            .spawn(move || {
                while !worker_stop.load(Ordering::Acquire) {
                    let Some(frame) = input_cons.try_pop() else {
                        thread::park_timeout(Duration::from_micros(250));
                        continue;
                    };
                    let mut enhanced = NeuralFrame {
                        sequence: frame.sequence,
                        sample_rate_hz: frame.sample_rate_hz,
                        channels: frame.channels,
                        valid_samples: frame.valid_samples,
                        ..NeuralFrame::default()
                    };
                    match backend.process_frame(&frame, &mut enhanced) {
                        Ok(()) => {
                            if output_prod.try_push(enhanced).is_err() {
                                worker_dropped_output.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(_) => {
                            worker_failed.store(true, Ordering::Release);
                            break;
                        }
                    }
                }
            })
            .map_err(|error| NeuralError(format!("could not start neural worker: {error}")))?;

        Ok(Self {
            input: input_prod,
            output: output_cons,
            stop,
            failed,
            dropped_input,
            dropped_output,
            handle: Some(handle),
        })
    }

    #[inline]
    pub fn try_submit(&mut self, frame: NeuralFrame) -> bool {
        if self.failed.load(Ordering::Acquire) || self.input.try_push(frame).is_err() {
            self.dropped_input.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        true
    }

    #[inline]
    pub fn try_receive(&mut self) -> Option<NeuralFrame> {
        self.output.try_pop()
    }

    pub fn is_failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    pub fn dropped_frames(&self) -> (u64, u64) {
        (
            self.dropped_input.load(Ordering::Relaxed),
            self.dropped_output.load(Ordering::Relaxed),
        )
    }
}

impl Drop for NeuralWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            handle.thread().unpark();
            let _ = handle.join();
        }
    }
}

/// Zero-allocation overlap-add bridge connecting the 64-bit RT pipeline to an optional
/// background `NeuralWorker`, with Linkwitz-Riley 4th-order high-frequency blending.
pub struct NeuralStreamBridge {
    sample_rate_hz: f64,
    in_ring_l: [f64; NEURAL_STEREO_CHUNK_FRAMES],
    in_ring_r: [f64; NEURAL_STEREO_CHUNK_FRAMES],
    in_head: usize,
    in_count: usize,
    hop_counter: usize,
    sequence: u64,
    hann: [f64; NEURAL_STEREO_CHUNK_FRAMES],
    out_acc_l: [f64; NEURAL_OUT_RING_FRAMES],
    out_acc_r: [f64; NEURAL_OUT_RING_FRAMES],
    out_read: usize,
    out_write_base: usize,
    out_avail: usize,
    configured_cutoff_hz: f64,
    hp_l1: Biquad,
    hp_l2: Biquad,
    hp_r1: Biquad,
    hp_r2: Biquad,
    neural_active: bool,
}

impl NeuralStreamBridge {
    pub fn new(sample_rate_hz: f64) -> Self {
        let mut hann = [0.0_f64; NEURAL_STEREO_CHUNK_FRAMES];
        for (i, slot) in hann.iter_mut().enumerate() {
            *slot = 0.5
                * (1.0
                    - (std::f64::consts::TAU * i as f64 / NEURAL_STEREO_CHUNK_FRAMES as f64).cos());
        }
        let cutoff = 16_000.0_f64.min(sample_rate_hz * 0.42);
        Self {
            sample_rate_hz,
            in_ring_l: [0.0; NEURAL_STEREO_CHUNK_FRAMES],
            in_ring_r: [0.0; NEURAL_STEREO_CHUNK_FRAMES],
            in_head: 0,
            in_count: 0,
            hop_counter: 0,
            sequence: 0,
            hann,
            out_acc_l: [0.0; NEURAL_OUT_RING_FRAMES],
            out_acc_r: [0.0; NEURAL_OUT_RING_FRAMES],
            out_read: 0,
            out_write_base: 0,
            out_avail: 0,
            configured_cutoff_hz: cutoff,
            hp_l1: Biquad::high_pass(cutoff, sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2),
            hp_l2: Biquad::high_pass(cutoff, sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2),
            hp_r1: Biquad::high_pass(cutoff, sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2),
            hp_r2: Biquad::high_pass(cutoff, sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2),
            neural_active: false,
        }
    }

    pub fn reset(&mut self) {
        self.in_ring_l.fill(0.0);
        self.in_ring_r.fill(0.0);
        self.in_head = 0;
        self.in_count = 0;
        self.hop_counter = 0;
        self.out_acc_l.fill(0.0);
        self.out_acc_r.fill(0.0);
        self.out_read = 0;
        self.out_write_base = 0;
        self.out_avail = 0;
        self.hp_l1.reset();
        self.hp_l2.reset();
        self.hp_r1.reset();
        self.hp_r2.reset();
        self.neural_active = false;
    }

    pub fn is_neural_active(&self) -> bool {
        self.neural_active
    }

    /// Feeds one RT stereo sample, submits fixed chunks non-blocking on each hop, and returns
    /// optional overlap-added neural output (filtered above `cutoff` when HF refinement is active).
    #[inline]
    pub fn process_sample(
        &mut self,
        worker: Option<&mut NeuralWorker>,
        input: StereoSample,
        metrics: ContentMetrics,
        mix: f64,
    ) -> StereoSample {
        let Some(worker) = worker else {
            self.neural_active = false;
            return input;
        };
        if self.sample_rate_hz < 16_000.0 || worker.is_failed() || mix <= 1.0e-5 {
            self.neural_active = false;
            return input;
        }

        let cutoff = metrics
            .codec_cutoff_hz
            .clamp(7_000.0, self.sample_rate_hz * 0.45);
        if (cutoff - self.configured_cutoff_hz).abs() >= 250.0 {
            self.configured_cutoff_hz = cutoff;
            self.hp_l1
                .set_high_pass(cutoff, self.sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2);
            self.hp_l2
                .set_high_pass(cutoff, self.sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2);
            self.hp_r1
                .set_high_pass(cutoff, self.sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2);
            self.hp_r2
                .set_high_pass(cutoff, self.sample_rate_hz, std::f64::consts::FRAC_1_SQRT_2);
        }

        // Record incoming sample into circular chunk buffer.
        self.in_ring_l[self.in_head] = input.left;
        self.in_ring_r[self.in_head] = input.right;
        self.in_head = (self.in_head + 1) % NEURAL_STEREO_CHUNK_FRAMES;
        self.in_count = (self.in_count + 1).min(NEURAL_STEREO_CHUNK_FRAMES);
        self.hop_counter += 1;

        if self.in_count == NEURAL_STEREO_CHUNK_FRAMES && self.hop_counter >= NEURAL_HOP_FRAMES {
            self.hop_counter = 0;
            self.sequence = self.sequence.wrapping_add(1);
            let mut frame = NeuralFrame {
                sequence: self.sequence,
                sample_rate_hz: self.sample_rate_hz.round() as u32,
                channels: 2,
                valid_samples: NEURAL_FRAME_SAMPLES as u16,
                samples: [0.0; NEURAL_FRAME_SAMPLES],
            };
            for i in 0..NEURAL_STEREO_CHUNK_FRAMES {
                let idx = (self.in_head + i) % NEURAL_STEREO_CHUNK_FRAMES;
                frame.samples[i * 2] = self.in_ring_l[idx] as f32;
                frame.samples[i * 2 + 1] = self.in_ring_r[idx] as f32;
            }
            let _ = worker.try_submit(frame);
        }

        // Drain any completed neural chunks into the overlap-add circular buffer.
        while let Some(chunk) = worker.try_receive() {
            let frames = (usize::from(chunk.valid_samples) / 2).min(NEURAL_STEREO_CHUNK_FRAMES);
            if frames > 0 {
                for i in 0..frames {
                    let slot = (self.out_write_base + i) % NEURAL_OUT_RING_FRAMES;
                    let w = self.hann[i];
                    let nl = f64::from(chunk.samples[i * 2]);
                    let nr = f64::from(chunk.samples[i * 2 + 1]);
                    if nl.is_finite() {
                        self.out_acc_l[slot] += nl * w;
                    }
                    if nr.is_finite() {
                        self.out_acc_r[slot] += nr * w;
                    }
                }
                self.out_write_base =
                    (self.out_write_base + NEURAL_HOP_FRAMES) % NEURAL_OUT_RING_FRAMES;
                self.out_avail = (self.out_avail + NEURAL_HOP_FRAMES).min(NEURAL_OUT_RING_FRAMES);
            }
        }

        if self.out_avail == 0 {
            self.neural_active = false;
            return input;
        }

        let nl = self.out_acc_l[self.out_read];
        let nr = self.out_acc_r[self.out_read];
        self.out_acc_l[self.out_read] = 0.0;
        self.out_acc_r[self.out_read] = 0.0;
        self.out_read = (self.out_read + 1) % NEURAL_OUT_RING_FRAMES;
        self.out_avail -= 1;
        self.neural_active = true;

        // Complementary Linkwitz-Riley high-pass adds ONLY synthesized upper-band extension
        // without phase-fighting the low/mid fundamental from the 64-bit DSP chain.
        let hf_l = self.hp_l2.process(self.hp_l1.process(nl));
        let hf_r = self.hp_r2.process(self.hp_r1.process(nr));
        let blend = mix.clamp(0.0, 1.0);
        StereoSample {
            left: input.left + hf_l * blend,
            right: input.right + hf_r * blend,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PassthroughScale(f32);

    impl NeuralBackend for PassthroughScale {
        fn process_frame(
            &mut self,
            input: &NeuralFrame,
            output: &mut NeuralFrame,
        ) -> Result<(), NeuralError> {
            for index in 0..usize::from(input.valid_samples) {
                output.samples[index] = input.samples[index] * self.0;
            }
            Ok(())
        }
    }

    impl NeuralUpscaler for PassthroughScale {
        fn profile(&self) -> OnnxProfile {
            OnnxProfile::LavaSr
        }
    }

    #[test]
    fn worker_moves_fixed_frames_without_blocking_the_producer() {
        let mut worker = NeuralWorker::start(PassthroughScale(2.0)).unwrap();
        let mut input = NeuralFrame {
            sequence: 7,
            valid_samples: 2,
            ..NeuralFrame::default()
        };
        input.samples[..2].copy_from_slice(&[0.25, -0.5]);
        assert!(worker.try_submit(input));
        let mut output = None;
        for _ in 0..100 {
            if let Some(frame) = worker.try_receive() {
                output = Some(frame);
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let output = output.expect("worker did not produce a frame");
        assert_eq!(output.sequence, 7);
        assert_eq!(&output.samples[..2], &[0.5, -1.0]);
    }
}
