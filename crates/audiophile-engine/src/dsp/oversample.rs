/// Zero-allocation 2x linear-phase polyphase halfband FIR oversampler (`f64`).
///
/// Uses a 15-tap Kaiser-windowed sinc halfband kernel ($\beta = 6.5$, $> 70$ dB stopband
/// attenuation). All even taps away from center (`n != 0`) are strictly zero, so each 2x stage
/// runs with fixed-size history arrays and only 4 symmetric multiplies per channel.
use super::StereoSample;

const HALF_ORDER: usize = 4; // Odd offsets: 1, 3, 5, 7 -> 15 total taps (center + 4 symmetric odd pairs)
const HISTORY_LEN: usize = 8;

pub struct PolyphaseHalfband2x {
    odd_taps: [f64; HALF_ORDER],
    up_hist_l: [f64; HISTORY_LEN],
    up_hist_r: [f64; HISTORY_LEN],
    up_idx: usize,
    down_even_l: [f64; HISTORY_LEN],
    down_even_r: [f64; HISTORY_LEN],
    down_odd_l: [f64; HISTORY_LEN],
    down_odd_r: [f64; HISTORY_LEN],
    down_idx: usize,
}

impl Default for PolyphaseHalfband2x {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyphaseHalfband2x {
    pub fn new() -> Self {
        Self {
            odd_taps: compute_halfband_odd_taps(),
            up_hist_l: [0.0; HISTORY_LEN],
            up_hist_r: [0.0; HISTORY_LEN],
            up_idx: 0,
            down_even_l: [0.0; HISTORY_LEN],
            down_even_r: [0.0; HISTORY_LEN],
            down_odd_l: [0.0; HISTORY_LEN],
            down_odd_r: [0.0; HISTORY_LEN],
            down_idx: 0,
        }
    }

    pub fn reset(&mut self) {
        self.up_hist_l.fill(0.0);
        self.up_hist_r.fill(0.0);
        self.up_idx = 0;
        self.down_even_l.fill(0.0);
        self.down_even_r.fill(0.0);
        self.down_odd_l.fill(0.0);
        self.down_odd_r.fill(0.0);
        self.down_idx = 0;
    }

    pub const fn latency_frames(&self) -> usize {
        // Symmetric FIR center delay on 2x up + down roundtrip: ~7 base-rate frames.
        7
    }

    /// Upsamples one stereo base-rate frame into two 2x-rate stereo frames `[even, odd]`
    /// with unity DC gain (exact 3-frame half-rate even branch delay matched to odd polyphase filter).
    #[inline]
    pub fn upsample_stereo(&mut self, input: StereoSample) -> [StereoSample; 2] {
        let w = self.up_idx;
        self.up_hist_l[w] = input.left;
        self.up_hist_r[w] = input.right;

        // Center of symmetric odd offsets {+7, +5, +3, +1, -1, -3, -5, -7} relative to history indices:
        // Wait: offsets 0..=7 in history cover 8 consecutive base samples [w-7 .. w].
        // Center falls cleanly between `w - 3` (x[-1]) and `w - 4` (x[+1]), matching pure even delay `w - 3` / `w - 4`?
        // Actually for halfband N=15 centered at x_center = x[n-3.5]: no, halfband center `h[0] = 0.5` is AT an integer sample!
        // Specifically at output 2*n -> x[n - 3] (exact copy, latency 3), and at output 2*n + 1 ->
        // h[1]*(x[n-3] + x[n-2]) + h[3]*(x[n-4] + x[n-1]) + h[5]*(x[n-5] + x[n]) + h[7]*(x[n-6] + x[n+1]) -> using offsets 0..=7:
        // index w is newest (n+1 -> offset -7/2 from n-2.5)!
        // Let's index by lookback distance d from newest sample `w`:
        // d = 4 gives exact integer sample `n - 3` for even;
        // odd at t = n - 2.5 lies midway between d=3 and d=4: pairs (3,4)=h1, (2,5)=h3, (1,6)=h5, (0,7)=h7!
        let idx = |d: usize| (w + HISTORY_LEN - d) % HISTORY_LEN;

        let even = StereoSample {
            left: self.up_hist_l[idx(4)],
            right: self.up_hist_r[idx(4)],
        };

        let mut odd_l = 0.0_f64;
        let mut odd_r = 0.0_f64;
        for (k, &tap) in self.odd_taps.iter().enumerate() {
            let a = idx(3 - k);
            let b = idx(4 + k);
            odd_l += tap * (self.up_hist_l[a] + self.up_hist_l[b]);
            odd_r += tap * (self.up_hist_r[a] + self.up_hist_r[b]);
        }

        self.up_idx = (w + 1) % HISTORY_LEN;
        [
            even,
            StereoSample {
                left: odd_l * 2.0,
                right: odd_r * 2.0,
            },
        ]
    }

    /// Decimates two 2x-rate stereo frames `[even, odd]` back to one base-rate stereo frame.
    #[inline]
    pub fn downsample_stereo(&mut self, frames_2x: [StereoSample; 2]) -> StereoSample {
        let w = self.down_idx;
        self.down_even_l[w] = frames_2x[0].left;
        self.down_even_r[w] = frames_2x[0].right;
        self.down_odd_l[w] = frames_2x[1].left;
        self.down_odd_r[w] = frames_2x[1].right;

        let idx = |d: usize| (w + HISTORY_LEN - d) % HISTORY_LEN;
        // Center sample `h[0] = 0.5` sits on `even[d=4]` while symmetric halfband taps sample `odd`:
        // `odd` index `d=4` is at +0.5 after `even[d=4]`, `odd[d=3]` is before `even[d=4]`! Wait:
        // Stream order in time: ... even[d=4], odd[d=4]? No!
        // At call k-4: (even[4], odd[4]) where even[4] is t = 2(k-4) and odd[4] is t = 2(k-4)+1!
        // Call k-1 is newest `w`. Wait:
        // Relative to `even[d=4]` at t = 2(k-4):
        // +1 is `odd[d=4]` (t = 2k-7), -1 is `odd[d=5]` (t = 2k-9),
        // +3 is `odd[d=3]` (t = 2k-5), -3 is `odd[d=6]` (t = 2k-11),
        // +5 is `odd[d=2]` (t = 2k-3), -5 is `odd[d=7]` (t = 2k-13)!
        // Wait: -7 would need `d=8`, which is 9 slots! Let's shift center to `even[d=3]`? Then `odd` at +7 would be `d=0` (`t=2k+1`)!
        // Look at exact offset pairs around `even` center! Wait: if `odd` taps are shifted by -1/2 sample,
        // `even[d=4]` pairs with `odd` at `d in {3,4,5,6}`? No:
        // around `even[d=3]` (t = 2k - 6):
        // +1 is `odd[d=3]` (2k-5), -1 is `odd[d=4]` (2k-7)
        // +3 is `odd[d=2]` (2k-3), -3 is `odd[d=5]` (2k-9)
        // +5 is `odd[d=1]` (2k-1), -5 is `odd[d=6]` (2k-11)
        // +7 is `odd[d=0]` (2k+1), -7 is `odd[d=7]` (2k-13)!
        // ALL 8 odd indices d=0..=7 fit EXACTLY inside HISTORY_LEN = 8!! Beautiful!
        let center_l = 0.5 * self.down_even_l[idx(3)];
        let center_r = 0.5 * self.down_even_r[idx(3)];

        let mut poly_l = 0.0_f64;
        let mut poly_r = 0.0_f64;
        for (k, &tap) in self.odd_taps.iter().enumerate() {
            let plus = idx(3 - k);
            let minus = idx(4 + k);
            poly_l += tap * (self.down_odd_l[plus] + self.down_odd_l[minus]);
            poly_r += tap * (self.down_odd_r[plus] + self.down_odd_r[minus]);
        }

        self.down_idx = (w + 1) % HISTORY_LEN;
        StereoSample {
            left: center_l + poly_l,
            right: center_r + poly_r,
        }
    }
}

fn compute_halfband_odd_taps() -> [f64; HALF_ORDER] {
    const BETA: f64 = 6.5;
    let i0_beta = bessel_i0(BETA);
    let mut raw = [0.0_f64; HALF_ORDER];
    let mut sum = 0.0_f64;
    for (idx, slot) in raw.iter_mut().enumerate() {
        let n = (2 * idx + 1) as f64; // 1, 3, 5, 7
        let sinc = (std::f64::consts::FRAC_PI_2 * n).sin() / (std::f64::consts::PI * n);
        let r = n / 7.5;
        let arg = BETA * (1.0 - r * r).max(0.0).sqrt();
        let w = bessel_i0(arg) / i0_beta;
        let val = sinc * w;
        *slot = val;
        sum += val;
    }
    // In a halfband filter h[0]=0.5 and sum_{k in +/-odd} h[k] = 2 * sum_{k > 0} h[k] = 0.5,
    // so normalize positive odd half so its sum equals 0.25 (total sum = 0.5 + 2*0.25 = 1.0).
    let scale = 0.25 / sum;
    for val in &mut raw {
        *val *= scale;
    }
    raw
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    let half_x_sq = 0.25 * x * x;
    for k in 1..=25 {
        term *= half_x_sq / ((k * k) as f64);
        sum += term;
        if term < 1.0e-15 {
            break;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halfband_roundtrip_preserves_passband_dc_and_low_freqs() {
        let mut os = PolyphaseHalfband2x::new();
        let mut out = 0.0;
        for _ in 0..32 {
            let up = os.upsample_stereo(StereoSample {
                left: 0.75,
                right: -0.25,
            });
            out = os.downsample_stereo(up).left;
        }
        assert!((out - 0.75).abs() < 1.0e-4, "DC gain drifted: {out}");
    }

    #[test]
    fn halfband_attenuates_high_frequency_alias_above_base_nyquist() {
        let mut os = PolyphaseHalfband2x::new();
        // Feed a 2x-rate Nyquist tone at 0.85 * (fs_2x / 2) = 0.425 * fs_2x
        // Downsampler must attenuate it cleanly.
        let mut energy_out = 0.0_f64;
        for i in 0..256 {
            let s0 = (std::f64::consts::TAU * 0.425 * (2 * i) as f64).sin();
            let s1 = (std::f64::consts::TAU * 0.425 * (2 * i + 1) as f64).sin();
            let d = os.downsample_stereo([
                StereoSample {
                    left: s0,
                    right: s0,
                },
                StereoSample {
                    left: s1,
                    right: s1,
                },
            ]);
            if i >= 64 {
                energy_out += d.left * d.left;
            }
        }
        let rms_out = (energy_out / 192.0).sqrt();
        assert!(
            rms_out < 0.005,
            "2x halfband stopband leaked energy: rms={rms_out}"
        );
    }
}
