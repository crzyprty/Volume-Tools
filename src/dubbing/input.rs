//! Stateful conversion of arbitrary router packets to contiguous 20 ms frames.
use volume_boss_dsp::{BiquadCoeffs, BiquadState};

pub(super) const RATE: usize = 16000;
const FRAME: usize = RATE / 50;
const PRE: usize = FRAME * 10;

pub(super) struct Converter {
    rate: u32,
    phase: u32,
    previous: f32,
    filters: [BiquadState; 2],
    coeff: [BiquadCoeffs; 2],
}
impl Converter {
    pub fn new(rate: u32) -> Self {
        let rate = rate.clamp(8000, 384000);
        let cutoff = 7000f32.min(rate as f32 * 0.43);
        Self {
            rate,
            phase: 0,
            previous: 0.,
            filters: Default::default(),
            coeff: [0.5412, 1.3066].map(|q| BiquadCoeffs::low_pass(cutoff, rate as f32, q)),
        }
    }
    pub fn push(&mut self, data: &[f32], out: &mut Vec<f32>) {
        out.clear();
        for &v in data {
            let mut v = if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
            for (filter, c) in self.filters.iter_mut().zip(&self.coeff) {
                v = filter.process(v, c);
            }
            self.phase += RATE as u32;
            while self.phase >= self.rate {
                self.phase -= self.rate;
                out.push(v + (self.previous - v) * (self.phase as f32 / RATE as f32));
            }
            self.previous = v;
        }
    }
}

#[derive(Default)]
pub(super) struct Utterances {
    frame: Vec<f32>,
    audio: Vec<f32>,
    voiced: usize,
    quiet: usize,
    level: f32,
    vad: Option<whisper_rs::WhisperVadContext>,
}
fn energy(slice: &[f32]) -> f32 {
    slice.iter().map(|v| v * v).sum::<f32>() / slice.len().max(1) as f32
}
impl Utterances {
    pub fn live() -> Self {
        let vad = super::models::vad_path().ok().and_then(|path| {
            let mut params = whisper_rs::WhisperVadContextParams::new();
            params.set_n_threads(1);
            params.set_use_gpu(false);
            whisper_rs::WhisperVadContext::new(path.to_str()?, params).ok()
        });
        Self {
            vad,
            ..Self::default()
        }
    }
    // Music can keep RMS above the silence threshold between sentences.
    fn speech_ended(&mut self) -> bool {
        const WINDOW: usize = 25 * 512;
        let len = self.audio.len();
        if len < WINDOW || (len - WINDOW) % (6 * FRAME) != 0 {
            return false;
        }
        let Some(vad) = self.vad.as_mut() else {
            return false;
        };
        let Some(samples) = super::level_dubbing_speech(&self.audio[len - WINDOW..], RATE as f32)
        else {
            return false;
        };
        if vad.detect_speech(&samples).is_err() {
            return false;
        }
        Self::end_after_dialogue(vad.probabilities())
    }

    fn end_after_dialogue(p: &[f32]) -> bool {
        // Require sustained speech before a low-probability tail. Game effects
        // can keep the RMS gate open throughout a gap in dialogue.
        if p.len() < 12 {
            return false;
        }
        let (before, tail) = p.split_at(p.len() - 7);
        before.windows(4).any(|w| w.iter().all(|&v| v > 0.36))
            && tail.iter().all(|&v| v < 0.18)
    }

    pub fn push(&mut self, mut data: &[f32], mut emit: impl FnMut(Vec<f32>)) {
        while !data.is_empty() {
            let (head, rest) = data.split_at((FRAME - self.frame.len()).min(data.len()));
            data = rest;
            self.frame.extend_from_slice(head);
            if self.frame.len() != FRAME {
                break;
            }
            let rms = energy(&self.frame).sqrt();
            self.level = rms.max(self.level * 0.94);
            self.audio.append(&mut self.frame);
            if rms > (self.level * 0.032).clamp(0.000045, 0.0008) {
                self.voiced += 1;
                self.quiet = 0;
            } else if self.voiced == 0 {
                if self.audio.len() > PRE {
                    self.audio.drain(..FRAME);
                }
                continue;
            } else {
                self.quiet += 1;
            }
            // Give short internal pauses time to resolve. After 2.5 seconds
            // prefer the next clause boundary. No overlapping audio is replayed.
            let pause = if self.voiced <= 30 {
                12
            } else if self.audio.len() < 5 * RATE / 2 {
                18
            } else {
                12
            };
            if self.quiet >= pause || (self.quiet == 0 && self.speech_ended()) {
                if let Some(chunk) = self.finish() {
                    emit(chunk);
                }
            } else if self.audio.len() >= RATE * 4 {
                let start = self.audio.len() - RATE;
                let cut = start
                    + self.audio[start..]
                        .windows(FRAME * 4)
                        .step_by(FRAME)
                        .enumerate()
                        .min_by(|(_, a), (_, b)| energy(a).total_cmp(&energy(b)))
                        .map(|(i, _)| i * FRAME + FRAME * 2)
                        .unwrap_or(0);
                let tail = self.audio.split_off(cut);
                emit(std::mem::replace(&mut self.audio, tail));
                self.voiced = self.audio.len() / FRAME;
                self.quiet = 0;
            }
        }
    }
    pub fn finish(&mut self) -> Option<Vec<f32>> {
        self.audio.append(&mut self.frame);
        let enough = self.voiced >= 4;
        self.voiced = 0;
        self.quiet = 0;
        self.level = 0.;
        if !enough {
            self.audio.clear();
            return None;
        }
        self.audio.resize(self.audio.len().max(RATE * 3 / 4), 0.);
        Some(std::mem::take(&mut self.audio))
    }
}
#[cfg(test)]
pub(super) fn resample_to_16k_mono(data: &[f32], channels: usize, rate: u32, out: &mut Vec<f32>) {
    let mono = data
        .chunks_exact(channels)
        .map(|f| f.iter().sum::<f32>() / channels as f32)
        .collect::<Vec<_>>();
    Converter::new(rate).push(&mono, out);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_drift_or_replayed_packets() {
        for hz in [44100u32, 48000, 96000, 192000] {
            let input = (0..hz).map(|i| (i as f32 * 0.07).sin()).collect::<Vec<_>>();
            let mut expected = Vec::new();
            Converter::new(hz).push(&input, &mut expected);
            let mut actual = Vec::new();
            let mut buf = Vec::new();
            let mut c = Converter::new(hz);
            for chunk in input.chunks(251) {
                c.push(chunk, &mut buf);
                actual.extend_from_slice(&buf);
            }
            assert_eq!(expected.len(), RATE);
            assert_eq!(actual, expected);
        }
    }
    #[test]
    fn short_callout_after_effect_is_emitted_within_240ms() {
        let mut v = Utterances::default();
        let mut out = Vec::new();
        for (level, frames) in [(0.9, 2), (0.001, 14), (0., 12)] {
            v.push(&vec![level; frames * FRAME], |p| out.push(p));
        }
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].iter().filter(|&&x| x == 0.001).count(), 14 * FRAME);
    }

    #[test]
    fn dialogue_boundary_ignores_isolated_effects_and_active_speech() {
        let mut p = [0.06; 25];
        p[6] = 0.99;
        assert!(!Utterances::end_after_dialogue(&p));
        p[10..18].fill(0.4);
        assert!(Utterances::end_after_dialogue(&p));
        p[23] = 0.7;
        assert!(!Utterances::end_after_dialogue(&p));
    }

    #[test]
    fn quiet_speech_after_a_peak_stays_in_the_same_phrase() {
        let mut v = Utterances::default();
        let mut out = Vec::new();
        for (level, frames) in [(0.2, 6), (0.002, 55), (0., 20)] {
            v.push(&vec![level; frames * FRAME], |p| out.push(p));
        }
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].iter().filter(|&&v| v == 0.002).count(), 55 * FRAME);
    }
    #[test]
    fn no_cut_after_short_pause_and_no_loss_on_long_dialogue() {
        let mut v = Utterances::default();
        let mut out = Vec::new();
        for (s, n) in [(0., 50), (0.1, 90), (0., 16), (0.2, 80), (0., 25)] {
            v.push(&vec![s; FRAME * n], |a| out.push(a));
        }
        assert_eq!(out.len(), 1);
        assert!(v.finish().is_none());
        let long = vec![0.1; RATE * 14];
        let mut v = Utterances::default();
        let mut pieces = Vec::new();
        v.push(&long, |a| pieces.extend(a));
        pieces.extend(v.finish().unwrap());
        assert_eq!(pieces, long);
    }
}
