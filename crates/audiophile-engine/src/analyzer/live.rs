//! A single producer sends short, bounded blocks. FFT planning and analysis stay off WASAPI.
use super::{ContentAnalyzer, ContentMetrics};
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Producer, Split},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

#[derive(Default, Clone, Copy)]
pub struct Spectrum {
    pub metrics: ContentMetrics,
    pub bands: [f32; 24],
    pub ready: bool,
}

pub(crate) struct LiveAnalyzer {
    audio: HeapProd<[f32; 128]>,
    results: HeapCons<Spectrum>,
    pending: [f32; 128],
    used: usize,
    stop: Arc<AtomicBool>,
    latest: Spectrum,
}

impl LiveAnalyzer {
    pub fn start(rate: f64) -> std::io::Result<Self> {
        let (audio, mut input) = HeapRb::<[f32; 128]>::new(64).split();
        let (mut tx, results) = HeapRb::<Spectrum>::new(16).split();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        thread::Builder::new()
            .name("volume-spectrum".into())
            .spawn(move || {
                let mut fft = ContentAnalyzer::new(rate);
                let mut edges = [1usize; 25];
                for (i, e) in edges.iter_mut().enumerate() {
                    let hz = 36.0 * (20_000.0_f64.min(rate * 0.5) / 36.0).powf(i as f64 / 24.0);
                    *e = ((hz * super::FFT_SIZE as f64 / rate).round() as usize)
                        .clamp(1, super::FFT_SIZE / 2);
                }
                while !done.load(Ordering::Acquire) {
                    let Some(block) = input.try_pop() else {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    };
                    for sample in block {
                        if let Some(metrics) = fft.push_stereo(sample as f64, sample as f64) {
                            let bands = std::array::from_fn(|i| {
                                let lo = edges[i];
                                let hi = edges[i + 1].max(lo + 1);
                                let energy = fft.fft_spectrum[lo..hi]
                                    .iter()
                                    .map(|x| x.norm_sqr())
                                    .sum::<f64>();
                                (energy.sqrt() * 4.0 / super::FFT_SIZE as f64) as f32
                            });
                            let _ = tx.try_push(Spectrum {
                                metrics,
                                bands,
                                ready: true,
                            });
                        }
                    }
                }
            })?;
        Ok(Self {
            audio,
            results,
            pending: [0.; 128],
            used: 0,
            stop,
            latest: Spectrum::default(),
        })
    }
    pub fn push(&mut self, samples: &[f32], channels: usize) -> Spectrum {
        for frame in samples.chunks_exact(channels) {
            let x = if channels == 1 {
                frame[0]
            } else {
                0.5 * (frame[0] + frame[1])
            };
            self.pending[self.used] = if x.is_finite() { x.clamp(-8., 8.) } else { 0. };
            self.used += 1;
            if self.used == 128 {
                let _ = self.audio.try_push(self.pending);
                self.used = 0;
            }
        }
        while let Some(r) = self.results.try_pop() {
            self.latest = r;
        }
        self.latest
    }
}
impl Drop for LiveAnalyzer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shows_actual_one_khz_tone() {
        let mut worker = LiveAnalyzer::start(48000.).unwrap();
        let block: Vec<f32> = (0..4096)
            .map(|i| (i as f32 * std::f32::consts::TAU / 48.).sin() * 0.5)
            .collect();
        worker.push(&block, 1);
        for _ in 0..200 {
            let frame = worker.push(&[], 1);
            if frame.ready {
                let (index, value) = frame
                    .bands
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .unwrap();
                assert!((11..=13).contains(&index) && *value > 0.4);
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("FFT worker did not publish a frame");
    }
}
