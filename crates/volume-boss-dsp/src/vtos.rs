//! Volume Tools Object Stream v1. Self-contained blocks of signed PCM24 with
//! first-order prediction and independently animated object slots.
use crate::object_scene::{SpatialObjectMetadata as Meta, SpatialPosition};
use std::io::{self, ErrorKind, Read, Write};
pub const RATE: u32 = 48000;
pub const BED: usize = 10;
pub const MAX: usize = 200;
pub const N: usize = 256;
const MAGIC: &[u8; 8] = b"VTOS\x01\x00\x00\x00";
const MAX_PACKET: usize = 2 + MAX * 20 + (BED + MAX) * (1 + 3 * N);
fn invalid(s: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, s)
}
fn validate(m: Meta) -> bool {
    let p = m.position;
    [p.x, p.y, p.z].iter().all(|v| (-1.0..=1.).contains(v))
        && (0.0..=1.).contains(&m.size)
        && (0.0..=4.).contains(&m.gain)
}
/// Planar FL FR FC LFE1 BL BR SL SR, then LFE2 (7.2) or Top-L Top-R
/// (legacy 7.1.2). Objects always start at BED in memory. The padded
/// slot is omitted from 9-channel streams on disk.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Layout {
    SevenTwo,
    SevenOneTwo,
}
impl Layout {
    fn width(self) -> usize {
        match self {
            Self::SevenTwo => 9,
            Self::SevenOneTwo => 10,
        }
    }
}
#[derive(Clone)]
pub struct Packet {
    pub layout: Layout,
    pub frames: usize,
    pub lanes: Vec<[f32; N]>,
    pub metadata: Vec<Meta>,
}
impl Packet {
    pub fn new(objects: usize) -> io::Result<Self> {
        if objects > MAX {
            return Err(invalid("Maximum 200 objects"));
        }
        Ok(Self {
            layout: Layout::SevenOneTwo,
            frames: 0,
            lanes: vec![[0.; N]; BED + objects],
            metadata: vec![Meta::default(); objects],
        })
    }
    fn check(&self) -> io::Result<()> {
        if !(1..=N).contains(&self.frames)
            || self.metadata.len() > MAX
            || self.lanes.len() != BED + self.metadata.len()
            || !self.metadata.iter().copied().all(validate)
        {
            return Err(invalid("Invalid VTOS scene"));
        }
        Ok(())
    }
}
const CRC: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = (c >> 1) ^ if c & 1 == 1 { 0xedb88320 } else { 0 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};
fn crc(bytes: &[u8]) -> u32 {
    !bytes
        .iter()
        .fold(!0u32, |s, &b| CRC[((s as u8) ^ b) as usize] ^ (s >> 8))
}
fn pcm(v: f32) -> i32 {
    (v * 8388608.).round().clamp(-8388608., 8388607.) as i32
}
fn encode_lane(lane: &[f32], buf: &mut Vec<u8>) {
    if lane.iter().all(|s| *s == 0.) {
        buf.push(0);
        return;
    }
    let start = buf.len();
    buf.push(1);
    let mut prev = 0;
    for &s in lane {
        let x = pcm(s);
        let d = x - prev;
        prev = x;
        let mut code = ((d << 1) ^ (d >> 31)) as u32;
        while code >= 128 {
            buf.push(code as u8 | 128);
            code >>= 7;
        }
        buf.push(code as u8);
    }
    if buf.len() - start > lane.len() * 3 {
        buf.truncate(start);
        buf.push(2);
        for &s in lane {
            buf.extend_from_slice(&pcm(s).to_le_bytes()[..3]);
        }
    }
}
fn read<const L: usize>(r: &mut impl Read) -> io::Result<[u8; L]> {
    let mut b = [0; L];
    r.read_exact(&mut b)?;
    Ok(b)
}
fn decode_lane(src: &mut &[u8], lane: &mut [f32]) -> io::Result<()> {
    match read::<1>(src)?[0] {
        0 => lane.fill(0.),
        1 => {
            let mut prev = 0;
            for v in lane {
                let mut code = 0;
                for shift in [0, 7, 14, 21] {
                    let b = read::<1>(src)?[0];
                    if shift == 21 && b > 15 {
                        return Err(invalid("Bad VTOS delta"));
                    }
                    code |= ((b & 127) as i32) << shift;
                    if b & 128 == 0 {
                        break;
                    }
                }
                prev += (code >> 1) ^ -(code & 1);
                if !(-8388608..=8388607).contains(&prev) {
                    return Err(invalid("PCM24 overflow"));
                }
                *v = prev as f32 / 8388608.;
            }
        }
        2 => {
            for v in lane {
                let [a, b, c] = read(src)?;
                *v = (i32::from_le_bytes([0, a, b, c]) >> 8) as f32 / 8388608.;
            }
        }
        _ => return Err(invalid("Unknown VTOS predictor")),
    }
    Ok(())
}
pub struct Encoder<W> {
    layout: Layout,
    dst: W,
    count: usize,
    buf: Vec<u8>,
}
impl<W: Write> Encoder<W> {
    pub fn new(dst: W, count: usize) -> io::Result<Self> {
        Self::with_layout(dst, count, Layout::SevenOneTwo)
    }
    pub fn with_layout(mut dst: W, count: usize, layout: Layout) -> io::Result<Self> {
        if count > MAX {
            return Err(invalid("Too many objects"));
        }
        dst.write_all(MAGIC)?;
        dst.write_all(&RATE.to_le_bytes())?;
        dst.write_all(&[layout.width() as u8, count as u8])?;
        Ok(Self {
            layout,
            dst,
            count,
            buf: Vec::with_capacity(MAX_PACKET + N),
        })
    }
    pub fn push(&mut self, p: &Packet) -> io::Result<()> {
        p.check()?;
        if p.layout != self.layout {
            return Err(invalid("Bed layout changed"));
        }
        if p.metadata.len() != self.count {
            return Err(invalid("Object count changed"));
        }
        let b = &mut self.buf;
        b.clear();
        b.extend_from_slice(&(p.frames as u16).to_le_bytes());
        for m in &p.metadata {
            for v in [m.position.x, m.position.y, m.position.z, m.size, m.gain] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        for lane in p.lanes[..p.layout.width()].iter().chain(&p.lanes[BED..]) {
            encode_lane(&lane[..p.frames], b);
        }
        self.dst.write_all(&(b.len() as u32).to_le_bytes())?;
        self.dst.write_all(&crc(b).to_le_bytes())?;
        self.dst.write_all(b)
    }
    pub fn finish(mut self) -> io::Result<W> {
        self.dst.write_all(&[0; 4])?;
        self.dst.flush()?;
        Ok(self.dst)
    }
}
pub struct Decoder<R> {
    pub layout: Layout,
    src: R,
    pub count: usize,
    buf: Vec<u8>,
    done: bool,
}
impl<R: Read> Decoder<R> {
    pub fn new(mut src: R) -> io::Result<Self> {
        if &read::<8>(&mut src)? != MAGIC || u32::from_le_bytes(read(&mut src)?) != RATE {
            return Err(invalid("Unknown VTOS version or sample rate"));
        }
        let [bed, n] = read(&mut src)?;
        if !matches!(bed, 9 | 10) || n as usize > MAX {
            return Err(invalid("Bad VTOS layout"));
        }
        Ok(Self {
            src,
            layout: if bed == 9 {
                Layout::SevenTwo
            } else {
                Layout::SevenOneTwo
            },
            count: n as usize,
            buf: Vec::with_capacity(MAX_PACKET),
            done: false,
        })
    }
    pub fn next_packet(&mut self, p: &mut Packet) -> io::Result<bool> {
        p.frames = 0;
        if self.done {
            return Ok(false);
        }
        let len = u32::from_le_bytes(read(&mut self.src)?) as usize;
        if len == 0 {
            self.done = true;
            return Ok(false);
        }
        if len > MAX_PACKET || p.metadata.len() != self.count || p.lanes.len() != BED + self.count {
            return Err(invalid("Bad packet length or layout"));
        }
        let expected = u32::from_le_bytes(read(&mut self.src)?);
        self.buf.resize(len, 0);
        self.src.read_exact(&mut self.buf)?;
        if crc(&self.buf) != expected {
            return Err(invalid("Damaged VTOS packet"));
        }
        let mut src = &self.buf[..];
        let n = u16::from_le_bytes(read(&mut src)?) as usize;
        if !(1..=N).contains(&n) {
            return Err(invalid("Invalid VTOS frame count"));
        }
        for m in &mut p.metadata {
            let mut f = || read(&mut src).map(f32::from_le_bytes);
            *m = Meta {
                position: SpatialPosition::new(f()?, f()?, f()?),
                size: f()?,
                gain: f()?,
            };
            if !validate(*m) {
                return Err(invalid("Bad VTOS object metadata"));
            }
        }
        p.layout = self.layout;
        let (bed, objects) = p.lanes.split_at_mut(BED);
        if self.layout == Layout::SevenTwo {
            bed[9].fill(0.);
        }
        for lane in bed[..self.layout.width()].iter_mut().chain(objects) {
            decode_lane(&mut src, &mut lane[..n])?;
        }
        if !src.is_empty() {
            return Err(invalid("Trailing packet data"));
        }
        p.frames = n;
        Ok(true)
    }
}

// Render the bed and independent sources over a fixed set of virtual
// directions, so FIR cost stays bounded as the object count increases.
use crate::binaural_hrir::{DirectionalHrirFilter, HrtfProfile};
const DIRS: [(f32, f32); 16] = [
    (-30., 0.),
    (30., 0.),
    (0., 0.),
    (0., 0.),
    (-150., 0.),
    (150., 0.),
    (-90., 0.),
    (90., 0.),
    (-90., 65.),
    (90., 65.),
    (-42., 45.),
    (42., 45.),
    (-138., 45.),
    (138., 45.),
    (-90., -55.),
    (90., -55.),
];
const D: usize = DIRS.len();
pub struct Renderer {
    filters: Vec<DirectionalHrirFilter>,
    vectors: [[f32; 3]; D],
    prev: Vec<[f32; D]>,
    mix: Vec<[f32; N]>,
    lfe: [f32; 2],
    limit: f32,
}
impl Renderer {
    pub fn new(profile: HrtfProfile) -> Self {
        let filters = DIRS
            .iter()
            .map(|&(az, el)| {
                let mut h = DirectionalHrirFilter::default();
                h.configure(az, el, RATE as f32, profile);
                h
            })
            .collect();
        let vectors = DIRS.map(|(az, el)| {
            let (s, c) = az.to_radians().sin_cos();
            let (v, h) = el.to_radians().sin_cos();
            [h * s, h * c, v]
        });
        Self {
            filters,
            vectors,
            prev: Vec::with_capacity(MAX),
            mix: vec![[0.; N]; D],
            lfe: [0.; 2],
            limit: 1.,
        }
    }
    fn gains(&self, m: Meta) -> [f32; D] {
        let SpatialPosition { x, y, z } = m.position;
        let length = (x * x + y * y + z * z).sqrt();
        let (x, y, z) = if length < 1e-5 {
            (0., 1., 0.)
        } else {
            (x / length, y / length, z / length)
        };
        let mut gains = [0.; D];
        for (i, &[a, b, c]) in self.vectors.iter().enumerate() {
            if i == 3 {
                continue;
            }
            let dot = (a * x + b * y + c * z).clamp(-1., 1.);
            let focus = (0.5 + 0.5 * dot).powi(14);
            gains[i] = focus * (1. - m.size) + m.size * 0.28;
        }
        let norm = gains.iter().map(|g| g * g).sum::<f32>().sqrt().max(1e-9);
        let scale = m.gain / (norm * (1. + 0.35 * length));
        gains.map(|g| g * scale)
    }
    pub fn render(&mut self, p: &Packet, out: &mut [f32]) -> io::Result<()> {
        p.check()?;
        if out.len() != p.frames * 2 {
            return Err(invalid("Stereo output size mismatch"));
        }
        let n = p.frames;
        for (i, mix) in self.mix.iter_mut().enumerate() {
            if i < if p.layout == Layout::SevenTwo { 8 } else { BED } {
                mix[..n].copy_from_slice(&p.lanes[i][..n]);
            } else {
                mix[..n].fill(0.);
            }
        }
        self.prev.truncate(p.metadata.len());
        for (i, &meta) in p.metadata.iter().enumerate() {
            let next = self.gains(meta);
            if i == self.prev.len() {
                self.prev.push(next);
            }
            for (ch, (&old, &new)) in self.prev[i].iter().zip(&next).enumerate() {
                if old.max(new) < 1e-6 {
                    continue;
                }
                let step = (new - old) / n as f32;
                for j in 0..n {
                    self.mix[ch][j] += p.lanes[BED + i][j] * (old + step * (j + 1) as f32);
                }
            }
            self.prev[i] = next;
        }
        for (i, pair) in out.chunks_exact_mut(2).enumerate() {
            // Keep the two effects feeds independent up to headphone fold-down.
            let dual = p.layout == Layout::SevenTwo;
            let feeds = [self.mix[3][i], if dual { p.lanes[8][i] } else { 0. }];
            for (lp, bass) in self.lfe.iter_mut().zip(feeds) {
                *lp += 0.015586 * (if bass.is_finite() { bass } else { 0. } - *lp);
            }
            let [a, b] = self.lfe;
            let (mut l, mut r) = if dual {
                (0.40 * a + 0.10 * b, 0.10 * a + 0.40 * b)
            } else {
                (0.5 * a, 0.5 * a)
            };
            for (ch, f) in self.filters.iter_mut().enumerate() {
                if ch == 3 {
                    continue;
                }
                let (a, b) = f.process_mono(self.mix[ch][i]);
                l += a;
                r += b;
            }
            let peak = l.abs().max(r.abs());
            self.limit = (self.limit + 0.00008).min(0.85 / peak.max(0.85));
            pair[0] = l * self.limit;
            pair[1] = r * self.limit;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_bed_and_200_objects_round_trip_with_motion() {
        let mut p = Packet::new(MAX).unwrap();
        let mut w = Encoder::new(Vec::new(), MAX).unwrap();
        let mut state = 15u32;
        for (ch, lane) in p.lanes.iter_mut().enumerate() {
            for (i, s) in lane.iter_mut().enumerate() {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                *s = match ch {
                    0 => 0.,
                    1 => i as f32 / 8388608.,
                    _ => ((state as i32) >> 8) as f32 / 8388608.,
                };
            }
        }
        p.frames = N;
        p.lanes[BED][0] = -1.;
        p.lanes[BED][1] = 8388607. / 8388608.;
        for (i, m) in p.metadata.iter_mut().enumerate() {
            m.position.x = i as f32 / MAX as f32;
            m.size = m.position.x;
        }
        w.push(&p).unwrap();
        p.metadata[MAX - 1].position.z = 1.;
        p.frames = 13;
        w.push(&p).unwrap();
        let bytes = w.finish().unwrap();
        let mut src = Decoder::new(&bytes[..]).unwrap();
        let mut q = Packet::new(src.count).unwrap();
        assert!(src.next_packet(&mut q).unwrap());
        assert_eq!(q.lanes, p.lanes);
        assert_eq!(q.metadata[MAX - 1].position.z, 0.);
        let mut r = Renderer::new(HrtfProfile::from_u8(0));
        let mut audio = [0.; N * 2];
        r.render(&q, &mut audio).unwrap();
        assert!(audio.iter().all(|v| v.abs() <= 0.851));
        assert!(audio.iter().any(|v| v.abs() > 0.1));
        assert!(src.next_packet(&mut q).unwrap());
        assert_eq!(q.frames, 13);
        assert_eq!(q.metadata, p.metadata);
        assert!(!src.next_packet(&mut q).unwrap());
    }
    #[test]
    fn dual_subs_are_independent_and_all_200_objects_move() {
        let mut p = Packet::new(MAX).unwrap();
        p.layout = Layout::SevenTwo;
        p.frames = N;
        let mut enc = Encoder::with_layout(Vec::new(), MAX, p.layout).unwrap();
        for (i, lane) in p.lanes[BED..].iter_mut().enumerate() {
            lane[i] = 0.01;
        }
        for x in [-1., 1.] {
            for m in &mut p.metadata {
                m.position = SpatialPosition::new(x, 0., 0.);
            }
            enc.push(&p).unwrap();
        }
        let bytes = enc.finish().unwrap();
        assert_eq!(&bytes[12..14], &[9, 200]);
        let mut decoder = Decoder::new(bytes.as_slice()).unwrap();
        let mut q = Packet::new(MAX).unwrap();
        for x in [-1., 1.] {
            assert!(decoder.next_packet(&mut q).unwrap());
            assert_eq!(q.layout, p.layout);
            for (i, m) in q.metadata.iter().enumerate() {
                assert_eq!(m.position.x, x);
                assert!((q.lanes[BED + i][i] - 0.01).abs() < 1e-6);
            }
            let mut renderer = Renderer::new(HrtfProfile::from_u8(0));
            let mut out = [0.; 2 * N];
            renderer.render(&q, &mut out).unwrap();
            let balance = out
                .chunks_exact(2)
                .map(|v| v[1] * v[1] - v[0] * v[0])
                .sum::<f32>();
            assert!(balance * x > 0.);
        }
        for channel in [3, 8] {
            let mut packet = Packet::new(0).unwrap();
            packet.layout = Layout::SevenTwo;
            packet.frames = N;
            packet.lanes[channel].fill(0.1);
            let mut out = [0.; 2 * N];
            Renderer::new(HrtfProfile::from_u8(0))
                .render(&packet, &mut out)
                .unwrap();
            let [left, right] = [out[2 * N - 2], out[2 * N - 1]];
            assert!(if channel == 3 {
                left > right * 3.
            } else {
                right > left * 3.
            });
        }
    }
    #[test]
    fn rejects_bad_layout_truncation_and_corruption() {
        assert!(Packet::new(MAX + 1).is_err());
        let mut p = Packet::new(1).unwrap();
        let mut w = Encoder::new(Vec::new(), 1).unwrap();
        p.frames = 1;
        p.metadata[0].size = f32::NAN;
        assert!(w.push(&p).is_err());
        p.metadata[0].size = 0.;
        w.push(&p).unwrap();
        let mut data = w.finish().unwrap();
        for i in 0..data.len() {
            let ok = Decoder::new(&data[..i]).and_then(|mut d| {
                while d.next_packet(&mut p)? {}
                Ok(())
            });
            assert!(ok.is_err());
        }
        data[24] ^= 0x08;
        assert!(
            Decoder::new(&data[..])
                .unwrap()
                .next_packet(&mut p)
                .is_err()
        );
    }
    #[test]
    fn position_size_and_height_reach_binaural_output() {
        let run = |x, z, size, bed: usize| {
            let mut p = Packet::new(1).unwrap();
            p.frames = N;
            p.metadata[0] = Meta {
                position: SpatialPosition::new(x, 0., z),
                size,
                gain: 1.,
            };
            p.lanes[bed][0] = 0.1;
            let mut r = Renderer::new(HrtfProfile::from_u8(0));
            let mut out = [0.; N * 2];
            r.render(&p, &mut out).unwrap();
            out
        };
        let energy =
            |a: &[f32], side: usize| a.iter().skip(side).step_by(2).map(|v| v * v).sum::<f32>();
        let left = run(-1., 0., 0., 10);
        let right = run(1., 0., 0., 10);
        assert!(energy(&left, 0) > energy(&left, 1));
        assert!(energy(&right, 1) > energy(&right, 0));
        assert_ne!(left, run(-1., 0., 1., 10));
        assert_ne!(left, run(-1., 1., 0., 10));
        for lane in 0..BED {
            assert!(energy(&run(0., 0., 0., lane), 0) > 0.);
        }
    }
}
