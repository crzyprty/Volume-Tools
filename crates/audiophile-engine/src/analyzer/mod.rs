mod live;
pub(crate) use live::LiveAnalyzer;
pub use live::Spectrum;
use std::sync::Arc;

use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};

pub const FFT_SIZE: usize = 2_048;
pub const FFT_HOP: usize = 512;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentKind {
    #[default]
    Music,
    Speech,
    GameCinema,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentMetrics {
    pub codec_cutoff_hz: f64,
    pub spectral_flatness: f64,
    pub hnr_db: f64,
    pub clipped_fraction: f64,
    pub crest_factor_db: f64,
    pub content: ContentKind,
    pub full_bandwidth: bool,
    pub brickwalled: bool,
}

impl Default for ContentMetrics {
    fn default() -> Self {
        Self {
            codec_cutoff_hz: 20_000.0,
            spectral_flatness: 0.0,
            hnr_db: 0.0,
            clipped_fraction: 0.0,
            crest_factor_db: 20.0,
            content: ContentKind::Music,
            // Fail conservative until the first complete FFT window proves a hard cutoff.
            full_bandwidth: true,
            brickwalled: false,
        }
    }
}

pub struct ContentAnalyzer {
    sample_rate_hz: f64,
    ring: Box<[f64]>,
    write_index: usize,
    samples_seen: usize,
    samples_since_fft: usize,
    window: Box<[f64]>,
    fft_input: Box<[f64]>,
    fft_spectrum: Box<[Complex<f64>]>,
    fft_scratch: Box<[Complex<f64>]>,
    fft: Arc<dyn RealToComplex<f64>>,
    block_peak: f64,
    block_energy: f64,
    block_samples: usize,
    clipped_samples: usize,
    plateau_samples: usize,
    previous_sample: f64,
    metrics: ContentMetrics,
}

impl ContentAnalyzer {
    pub fn new(sample_rate_hz: f64) -> Self {
        let mut planner = RealFftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let fft_input = fft.make_input_vec().into_boxed_slice();
        let fft_spectrum = fft.make_output_vec().into_boxed_slice();
        let fft_scratch = fft.make_scratch_vec().into_boxed_slice();
        let window = (0..FFT_SIZE)
            .map(|index| 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / FFT_SIZE as f64).cos())
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            sample_rate_hz,
            ring: vec![0.0; FFT_SIZE].into_boxed_slice(),
            write_index: 0,
            samples_seen: 0,
            samples_since_fft: 0,
            window,
            fft_input,
            fft_spectrum,
            fft_scratch,
            fft,
            block_peak: 0.0,
            block_energy: 0.0,
            block_samples: 0,
            clipped_samples: 0,
            plateau_samples: 0,
            previous_sample: 0.0,
            metrics: ContentMetrics::default(),
        }
    }

    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.write_index = 0;
        self.samples_seen = 0;
        self.samples_since_fft = 0;
        self.block_peak = 0.0;
        self.block_energy = 0.0;
        self.block_samples = 0;
        self.clipped_samples = 0;
        self.plateau_samples = 0;
        self.previous_sample = 0.0;
        self.metrics = ContentMetrics::default();
    }

    pub fn metrics(&self) -> ContentMetrics {
        self.metrics
    }

    #[inline]
    pub fn push_stereo(&mut self, left: f64, right: f64) -> Option<ContentMetrics> {
        let sample = ((finite(left) + finite(right)) * 0.5).clamp(-8.0, 8.0);
        self.ring[self.write_index] = sample;
        self.write_index = (self.write_index + 1) % FFT_SIZE;
        self.samples_seen = self.samples_seen.saturating_add(1);
        self.samples_since_fft += 1;
        self.block_samples += 1;
        self.block_peak = self.block_peak.max(sample.abs());
        self.block_energy += sample * sample;
        if sample.abs() >= 0.999_5 {
            self.clipped_samples += 1;
            if (sample.abs() - self.previous_sample.abs()).abs() < 1.0e-5 {
                self.plateau_samples += 1;
            }
        }
        self.previous_sample = sample;

        if self.samples_seen < FFT_SIZE || self.samples_since_fft < FFT_HOP {
            return None;
        }
        self.samples_since_fft = 0;
        self.analyze();
        Some(self.metrics)
    }

    fn analyze(&mut self) {
        for index in 0..FFT_SIZE {
            self.fft_input[index] =
                self.ring[(self.write_index + index) % FFT_SIZE] * self.window[index];
        }
        if self
            .fft
            .process_with_scratch(
                &mut self.fft_input,
                &mut self.fft_spectrum,
                &mut self.fft_scratch,
            )
            .is_err()
        {
            return;
        }

        let nyquist_bin = self.fft_spectrum.len().saturating_sub(1);
        let bin_hz = self.sample_rate_hz / FFT_SIZE as f64;
        let mut total_energy = 0.0;
        let mut log_sum = 0.0;
        let mut arithmetic_sum = 0.0;
        let mut peak_energy = 0.0;
        let mut noise_energy = 0.0;
        let mut low_energy = 0.0;
        let mut mid_energy = 0.0;
        let mut high_energy = 0.0;

        for bin in 1..nyquist_bin {
            let energy = self.fft_spectrum[bin].norm_sqr().max(1.0e-24);
            total_energy += energy;
            arithmetic_sum += energy;
            log_sum += energy.ln();
            let hz = bin as f64 * bin_hz;
            if hz < 250.0 {
                low_energy += energy;
            } else if hz < 5_000.0 {
                mid_energy += energy;
            } else {
                high_energy += energy;
            }
            let previous = self.fft_spectrum[bin - 1].norm_sqr();
            let next = self.fft_spectrum[bin + 1].norm_sqr();
            if energy > previous * 1.25 && energy > next * 1.25 {
                peak_energy += energy;
            } else {
                noise_energy += energy;
            }
        }

        let bins = (nyquist_bin.saturating_sub(1)).max(1) as f64;
        let flatness = if arithmetic_sum > 1.0e-20 {
            (log_sum / bins).exp() / (arithmetic_sum / bins)
        } else {
            0.0
        };
        let hnr_db = 10.0 * ((peak_energy + 1.0e-20) / (noise_energy + 1.0e-20)).log10();
        let cutoff = self.detect_cutoff(total_energy, bin_hz);
        let clipped_fraction = self.clipped_samples as f64 / self.block_samples.max(1) as f64;
        let rms = (self.block_energy / self.block_samples.max(1) as f64).sqrt();
        let crest_factor_db = 20.0 * ((self.block_peak + 1.0e-12) / (rms + 1.0e-12)).log10();
        let total_bands = (low_energy + mid_energy + high_energy).max(1.0e-20);
        let low_ratio = low_energy / total_bands;
        let mid_ratio = mid_energy / total_bands;
        let content = if mid_ratio > 0.72 && flatness < 0.18 && low_ratio < 0.28 {
            ContentKind::Speech
        } else if low_ratio > 0.32 || flatness > 0.32 {
            ContentKind::GameCinema
        } else {
            ContentKind::Music
        };
        let full_bandwidth = cutoff >= (20_000.0_f64.min(self.sample_rate_hz * 0.43));
        let brickwalled =
            clipped_fraction > 0.001 || (self.plateau_samples > 2 && crest_factor_db < 6.0);

        let smoothing = if self.metrics.codec_cutoff_hz <= 0.0 {
            1.0
        } else {
            0.18
        };
        self.metrics = ContentMetrics {
            codec_cutoff_hz: lerp(self.metrics.codec_cutoff_hz, cutoff, smoothing),
            spectral_flatness: lerp(self.metrics.spectral_flatness, flatness, 0.22),
            hnr_db: lerp(self.metrics.hnr_db, hnr_db, 0.22),
            clipped_fraction: lerp(self.metrics.clipped_fraction, clipped_fraction, 0.65),
            crest_factor_db: lerp(self.metrics.crest_factor_db, crest_factor_db, 0.25),
            content,
            full_bandwidth,
            brickwalled,
        };

        self.block_peak = 0.0;
        self.block_energy = 0.0;
        self.block_samples = 0;
        self.clipped_samples = 0;
        self.plateau_samples = 0;
    }

    fn detect_cutoff(&self, total_energy: f64, bin_hz: f64) -> f64 {
        if total_energy <= 1.0e-20 {
            return 20_000.0_f64.min(self.sample_rate_hz * 0.45);
        }
        let nyquist_bin = self.fft_spectrum.len().saturating_sub(1);
        let search_start = (8_000.0 / bin_hz) as usize;
        let search_end = ((self.sample_rate_hz * 0.46) / bin_hz) as usize;
        let width = ((700.0 / bin_hz).round() as usize).max(4);
        let mut best_drop_db = 0.0;
        let mut best_bin = 0;
        for bin in search_start.max(width)..search_end.min(nyquist_bin.saturating_sub(width + 1)) {
            let mut below = 0.0;
            let mut above = 0.0;
            for offset in 0..width {
                below += self.fft_spectrum[bin - offset].norm_sqr();
                above += self.fft_spectrum[bin + 1 + offset].norm_sqr();
            }
            if below < total_energy * 1.0e-5 {
                continue;
            }
            let drop_db = 10.0 * ((below + 1.0e-24) / (above + 1.0e-24)).log10();
            if drop_db > best_drop_db {
                best_drop_db = drop_db;
                best_bin = bin;
            }
        }
        if best_drop_db >= 13.0 {
            return best_bin as f64 * bin_hz;
        }

        // Energy-percentile fallbacks are only meaningful in the upper spectrum. A voice,
        // bass-heavy song, or quiet passage can naturally keep 99.7% of its energy below
        // 4-6 kHz without having a codec brick wall there. Treating that as a cutoff makes
        // the bandwidth extender synthesize a loud 8-11 kHz burst from ordinary transients.
        // If there is no measured upper-band edge, fail conservative and leave restoration
        // effectively bypassed instead of inventing high-frequency content.
        let minimum_inferred_cutoff_hz = 8_000.0;
        let mut cumulative = 0.0;
        for bin in 1..nyquist_bin {
            cumulative += self.fft_spectrum[bin].norm_sqr();
            if cumulative >= total_energy * 0.997 {
                let inferred = bin as f64 * bin_hz;
                if inferred >= minimum_inferred_cutoff_hz {
                    return inferred.min(self.sample_rate_hz * 0.49);
                }
                break;
            }
        }
        20_000.0_f64.min(self.sample_rate_hz * 0.43)
    }
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn lerp(current: f64, target: f64, amount: f64) -> f64 {
    current + (target - current) * amount
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_a_synthetic_lossy_band_edge() {
        let mut analyzer = ContentAnalyzer::new(48_000.0);
        for index in 0..(FFT_SIZE * 8) {
            let t = index as f64 / 48_000.0;
            let mut sample = 0.0;
            for partial in 1..=48 {
                let frequency = 220.0 + partial as f64 * 280.0;
                if frequency < 14_000.0 {
                    sample += (std::f64::consts::TAU * frequency * t).sin() / partial as f64;
                }
            }
            analyzer.push_stereo(sample * 0.25, sample * 0.25);
        }
        let cutoff = analyzer.metrics().codec_cutoff_hz;
        assert!((12_500.0..=15_500.0).contains(&cutoff), "cutoff={cutoff}");
        assert!(!analyzer.metrics().full_bandwidth);
    }

    #[test]
    fn clipping_is_reported_without_non_finite_metrics() {
        let mut analyzer = ContentAnalyzer::new(48_000.0);
        for index in 0..(FFT_SIZE * 2) {
            let sample = if index % 16 < 8 { 1.0 } else { -1.0 };
            analyzer.push_stereo(sample, sample);
        }
        let metrics = analyzer.metrics();
        assert!(metrics.clipped_fraction > 0.9);
        assert!(metrics.brickwalled);
        assert!(metrics.codec_cutoff_hz.is_finite());
    }

    #[test]
    fn low_frequency_content_is_not_mistaken_for_a_codec_cutoff() {
        let mut analyzer = ContentAnalyzer::new(48_000.0);
        for index in 0..(FFT_SIZE * 4) {
            let time = index as f64 / 48_000.0;
            let sample = 0.35 * (std::f64::consts::TAU * 440.0 * time).sin();
            analyzer.push_stereo(sample, sample);
        }
        let metrics = analyzer.metrics();
        assert!(metrics.codec_cutoff_hz >= 20_000.0, "{metrics:?}");
        assert!(metrics.full_bandwidth, "{metrics:?}");
    }
}
