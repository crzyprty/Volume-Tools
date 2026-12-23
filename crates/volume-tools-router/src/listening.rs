//! Per-user adjustments shared with the in-process WASAPI route.
//! One atomic snapshot per block. Zero restores the original signal path.
use std::sync::atomic::{AtomicU64, Ordering};
use volume_boss_dsp::{BiquadCoeffs, BiquadState};

static CURRENT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Listening {
    pub dialogue: u8,
    pub center_db: i8,
    pub head_pct: i8,
    pub pinna_pct: i8,
    pub left_db: i8,
    pub right_db: i8,
    pub height_pct: u8,
    pub spatial_voice: bool,
}

impl Listening {
    pub fn words(self) -> [u32; 2] {
        [
            u32::from_le_bytes([
                self.dialogue,
                self.center_db as u8,
                self.head_pct as u8,
                self.pinna_pct as u8,
            ]),
            u32::from_le_bytes([
                self.left_db as u8,
                self.right_db as u8,
                self.height_pct,
                u8::from(self.spatial_voice),
            ]),
        ]
    }
    pub fn from_words([a, b]: [u32; 2]) -> Self {
        let [dialogue, center, head, pinna] = a.to_le_bytes();
        let [left, right, height, object] = b.to_le_bytes();
        Self {
            dialogue: dialogue.min(100),
            center_db: (center as i8).clamp(-12, 6),
            head_pct: (head as i8).clamp(-20, 20),
            pinna_pct: (pinna as i8).clamp(-30, 30),
            left_db: (left as i8).clamp(-12, 0),
            right_db: (right as i8).clamp(-12, 0),
            height_pct: height.min(100),
            spatial_voice: object == 1,
        }
    }
    pub fn publish(self) {
        let [a, b] = self.words();
        CURRENT.store(u64::from(a) | (u64::from(b) << 32), Ordering::Release);
    }
    pub fn current() -> Self {
        let bits = CURRENT.load(Ordering::Acquire);
        Self::from_words([bits as u32, (bits >> 32) as u32])
    }
}

pub(crate) struct Dialogue {
    filters: [BiquadState; 2],
    band: [BiquadCoeffs; 2],
    alpha: f32,
    wet: f32,
    gain: f32,
    trim: [f32; 2],
}

fn db(v: i8) -> f32 {
    10_f32.powf(f32::from(v) / 20.)
}
fn smooth(current: &mut f32, target: f32, alpha: f32) -> f32 {
    *current += (target - *current) * alpha;
    if (*current - target).abs() < 0.0001 {
        *current = target;
    }
    *current
}

impl Dialogue {
    pub fn new(rate: f32) -> Self {
        Self {
            filters: Default::default(),
            band: [
                BiquadCoeffs::high_pass(240., rate, 0.707),
                BiquadCoeffs::low_pass(4200_f32.min(rate * 0.43), rate, 0.707),
            ],
            alpha: 1. - (-1. / (0.008 * rate)).exp(),
            wet: 0.,
            gain: 1.,
            trim: [1.; 2],
        }
    }
    // Before expansion to 7.1. Stereo has a phantom center, never alter the side.
    pub fn process(&mut self, pcm: &mut [f32], channels: usize, s: Listening) {
        if !matches!(channels, 2 | 6 | 8) {
            return;
        }
        if s.dialogue == 0 && s.center_db == 0 && self.wet == 0. && self.gain == 1. {
            self.filters = Default::default();
            return;
        }
        let gain = db(s.center_db);
        let presence = f32::from(s.dialogue) / 100.;
        for frame in pcm.chunks_exact_mut(channels) {
            let clean = |v: f32| if v.is_finite() { v.clamp(-8., 8.) } else { 0. };
            let mid = if channels == 2 {
                (clean(frame[0]) + clean(frame[1])) * 0.5
            } else {
                clean(frame[2])
            };
            let high = self.filters[0].process(mid, &self.band[0]);
            let voice = self.filters[1].process(high, &self.band[1]);
            let out = (mid + voice * smooth(&mut self.wet, presence, self.alpha))
                * smooth(&mut self.gain, gain, self.alpha);
            if channels == 2 {
                for x in frame {
                    *x = clean(*x) + (out - mid);
                }
            } else {
                frame[2] = out;
            }
        }
    }
    pub fn balance(&mut self, pcm: &mut [f32], s: Listening) {
        if s.left_db == 0 && s.right_db == 0 && self.trim == [1.; 2] {
            return;
        }
        let target = [db(s.left_db), db(s.right_db)];
        for f in pcm.chunks_exact_mut(2) {
            for i in 0..2 {
                f[i] *= smooth(&mut self.trim[i], target[i], self.alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hearing_limits_and_independent_channels() {
        let settings = Listening {
            center_db: -6,
            head_pct: -20,
            pinna_pct: 20,
            left_db: -6,
            height_pct: 65,
            ..Default::default()
        };
        assert_eq!(Listening::from_words(settings.words()), settings);
        for n in [6, 8] {
            let mut data = vec![0.2; n * 6000];
            Dialogue::new(48000.).process(&mut data, n, settings);
            let last = &data[data.len() - n..];
            assert!((last[2] - 0.10024).abs() < 0.001);
            for (i, x) in last.iter().enumerate() {
                if i != 2 {
                    assert_eq!(*x, 0.2);
                }
            }
        }
        let mut data = vec![0.2; 12000];
        Dialogue::new(48000.).balance(&mut data, settings);
        assert!((data[11998] - 0.10024).abs() < 0.001);
        assert_eq!(data[11999], 0.2);
    }
    #[test]
    fn dialogue_preserves_side_and_bypass() {
        let mut pcm: Vec<_> = (0..4800)
            .flat_map(|i| {
                let x = (i as f32 * 0.16).sin() * 0.1;
                [x + 0.02, x - 0.02]
            })
            .collect();
        let before = pcm.clone();
        let mut d = Dialogue::new(48000.);
        d.process(&mut pcm, 2, Listening::default());
        assert_eq!(pcm, before);
        d.process(
            &mut pcm,
            2,
            Listening {
                dialogue: 100,
                ..Default::default()
            },
        );
        assert!(
            pcm.chunks_exact(2)
                .all(|p| (p[0] - p[1] - 0.04).abs() < 1e-6)
        );
        assert!(pcm.iter().any(|x| *x > 0.18));
    }
}
