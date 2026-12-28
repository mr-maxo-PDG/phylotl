use crate::law::Powers;
use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

pub const RATE: usize = 48_000;
const SR: f32 = RATE as f32;
pub const SAMPLES_PER_LOOK: usize = 48;

pub fn bell(rng: &mut Rng) -> f32 { (rng.unit() + rng.unit() + rng.unit() - 1.5) * 2.0 }

pub fn wait(rng: &mut Rng, rate: f32) -> f32 { -(1.0 - rng.unit()).max(1e-6).ln() / rate.max(1e-6) }

pub struct Wander { a: f32, b: f32, c: f32, rng: Rng }
impl Wander {
    pub fn new(seed: u64, hz: f32) -> Self {
        let c = 1.0 - (-TAU * hz * SAMPLES_PER_LOOK as f32 / SR).exp();
        let mut w = Wander { a: 0.0, b: 0.0, c, rng: Rng::new(seed) };
        for _ in 0..(6.0 / c) as usize { w.next(); }
        w
    }
    pub fn next(&mut self) -> f32 {
        self.a += (bell(&mut self.rng) - self.a) * self.c;
        self.b += (self.a - self.b) * self.c;
        self.b * 2.0 / self.c.sqrt()
    }
}

#[derive(Default, Clone, Copy)]
pub struct Filter { a: f32, b: f32 }
impl Filter {
    #[inline]
    pub fn run(&mut self, x: f32, g: f32, k: f32) -> (f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * a1 * self.a + g * g * a1 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1 * k)
    }
}
pub fn lean(hz: f32) -> f32 { (PI * hz.clamp(12.0, 19_000.0) / SR).tan() }

#[derive(Clone, Copy, PartialEq)]
pub enum Part { Low, Mid }

pub fn shaped(out: &mut [f32], seed: u64, part: Part, q: f32, mut ctl: impl FnMut(f32) -> (f32, f32)) {
    let (mut rng, mut f, k) = (Rng::new(seed), Filter::default(), 1.0 / q);
    let set = |(level, hz): (f32, f32)| {
        let hz = hz.clamp(20.0, 16_000.0);
        let width = if part == Part::Low { hz * 1.57 * q.max(0.7) } else { hz * 1.57 / q };
        (level * (3.0 * (SR * 0.5 / width).max(1.0)).sqrt(), lean(hz))
    };
    let mut now = set(ctl(0.0));
    let n = out.len();
    let is_low = part == Part::Low;
    let inv_step = 1.0 / SAMPLES_PER_LOOK as f32;
    for at in (0..n).step_by(SAMPLES_PER_LOOK) {
        let next = set(ctl((at + SAMPLES_PER_LOOK) as f32 / SR));
        if now.0 < 1e-7 && next.0 < 1e-7 { now = next; f = Filter::default(); continue; }
        let dg = (next.1 - now.1) * inv_step;
        let dl = (next.0 - now.0) * inv_step;
        let (mut g, mut lvl) = (now.1, now.0);
        if dg == 0.0 {
            let a1 = 1.0 / (1.0 + g * (g + k));
            let ga1 = g * a1;
            let g2a1 = g * ga1;
            for o in &mut out[at..(at + SAMPLES_PER_LOOK).min(n)] {
                let x = rng.unit() * 2.0 - 1.0;
                let v3 = x - f.b;
                let v1 = a1 * f.a + ga1 * v3;
                let v2 = f.b + ga1 * f.a + g2a1 * v3;
                f.a = 2.0 * v1 - f.a;
                f.b = 2.0 * v2 - f.b;
                *o += (if is_low { v2 } else { v1 * k }) * lvl;
                lvl += dl;
            }
        } else {
            for o in &mut out[at..(at + SAMPLES_PER_LOOK).min(n)] {
                let (low, mid) = f.run(rng.unit() * 2.0 - 1.0, g, k);
                *o += (if is_low { low } else { mid }) * lvl;
                g += dg;
                lvl += dl;
            }
        }
        now = next;
    }
}

pub fn howl(out: &mut [f32], seed: u64, q: f32, mut level_and_hz: impl FnMut(f32) -> (f32, f32)) {
    let (mut rng, mut first, mut second, k) = (Rng::new(seed), Filter::default(), Filter::default(), 1.0 / q);
    let set = |(level, hz): (f32, f32)| {
        let hz = hz.clamp(20.0, 16_000.0);
        let width = hz * std::f32::consts::FRAC_PI_4 / q;
        (level * (3.0 * SR * 0.5 / width).sqrt(), lean(hz))
    };
    let mut now = set(level_and_hz(0.0));
    for (at, look) in out.chunks_mut(SAMPLES_PER_LOOK).enumerate() {
        let next = set(level_and_hz(((at + 1) * SAMPLES_PER_LOOK) as f32 / SR));
        for (i, o) in look.iter_mut().enumerate() {
            let t = i as f32 / SAMPLES_PER_LOOK as f32;
            let g = now.1 + (next.1 - now.1) * t;
            let once = first.run(rng.unit() * 2.0 - 1.0, g, k).1;
            *o += second.run(once, g, k).1 * (now.0 + (next.0 - now.0) * t);
        }
        now = next;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn ring(out: &mut [f32], sec: f32, level: f32, hz: f32, decay: f32, grit: f32, glide: f32, rng: &mut Rng) {
    if sec < 0.0 || !(30.0..17_000.0).contains(&hz) || level < 1e-6 { return; }
    let from = (sec * SR) as usize;
    let n = ((decay * 7.5 + 0.002) * SR) as usize;
    let (mut f, g, mut phase) = (Filter::default(), lean(hz), 0.0f32);
    let rise = (0.25 * decay).clamp(0.0002, 0.02);
    for i in 0..n {
        let Some(o) = out.get_mut(from + i) else { return };
        let t = i as f32 / SR;
        let e = (1.0 - (-t / rise).exp()) * (-t / decay).exp();
        phase += TAU * (hz * (1.0 + glide * (t / decay).min(4.0))).min(19_000.0) / SR;
        if phase > TAU { phase -= TAU; }
        let mut v = (1.0 - grit) * phase.sin();
        if grit > 0.0 { v += grit * 2.2 * f.run(rng.unit() * 2.0 - 1.0, g, 0.6).1; }
        *o += level * e * v;
    }
}

pub fn bubble(out: &mut [f32], sec: f32, level: f32, r: f32, rising: f32, rng: &mut Rng) {
    let loss = 0.13 / r + 0.0072 / (r * r.sqrt());
    ring(out, sec, level, 3.26 / r, 1.0 / loss, 0.0, rising, rng);
}

pub fn dull(x: &mut [f32], hz: f32) {
    if hz > 17_000.0 { return; }
    let c = 1.0 - (-TAU * hz / SR).exp();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for v in x { a += (*v - a) * c; b += (a - b) * c; *v = b; }
}

pub fn thin(x: &mut [f32], hz: f32) {
    let c = 1.0 - (-TAU * hz / SR).exp();
    let mut a = 0.0f32;
    for v in x { a += (*v - a) * c; *v -= a; }
}

fn turn_with_table(re: &mut [f64], im: &mut [f64], table: &[(f64, f64)], back: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let sign = if back { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let stride = n / len;
        for i in (0..n).step_by(len) {
            for k in 0..half {
                let (c, s0) = table[k * stride];
                let s = s0 * sign;
                let (a, b) = (i + k, i + k + half);
                let (rb, ib) = (re[b], im[b]);
                let (x, y) = (rb * c - ib * s, rb * s + ib * c);
                re[b] = re[a] - x;
                im[b] = im[a] - y;
                re[a] += x;
                im[a] += y;
            }
        }
        len *= 2;
    }
}

fn twiddle_table(n: usize) -> Vec<(f64, f64)> {
    (0..n / 2).map(|k| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        (a.cos(), a.sin())
    }).collect()
}

fn fft_f32(re: &mut [f32], im: &mut [f32], bitrev: &[usize], twiddles: &[(f32, f32)], back: bool) {
    let n = re.len();
    for i in 0..n {
        let j = bitrev[i];
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    // Stage len = 2: twiddle is (1, 0).
    for i in (0..n).step_by(2) {
        let (ra, ia, rb, ib) = (re[i], im[i], re[i + 1], im[i + 1]);
        re[i] = ra + rb;
        im[i] = ia + ib;
        re[i + 1] = ra - rb;
        im[i + 1] = ia - ib;
    }
    // Stage len = 4: twiddles are (1, 0) and (0, sign).
    let sign = if back { 1.0f32 } else { -1.0f32 };
    if n >= 4 {
        for i in (0..n).step_by(4) {
            let (r0, i0, r2, i2) = (re[i], im[i], re[i + 2], im[i + 2]);
            re[i] = r0 + r2;
            im[i] = i0 + i2;
            re[i + 2] = r0 - r2;
            im[i + 2] = i0 - i2;
            let (r1, i1, r3, i3) = (re[i + 1], im[i + 1], re[i + 3], im[i + 3]);
            let (x, y) = (-i3 * sign, r3 * sign);
            re[i + 1] = r1 + x;
            im[i + 1] = i1 + y;
            re[i + 3] = r1 - x;
            im[i + 3] = i1 - y;
        }
    }
    let mut len = 8;
    let mut tw_off = 0usize;
    while len <= n {
        let half = len / 2;
        let tw = &twiddles[tw_off..tw_off + half];
        tw_off += half;
        for i in (0..n).step_by(len) {
            for k in 0..half {
                let (c, s0) = tw[k];
                let s = s0 * sign;
                let (a, b) = (i + k, i + k + half);
                let (rb, ib) = (re[b], im[b]);
                let (x, y) = (rb * c - ib * s, rb * s + ib * c);
                re[b] = re[a] - x;
                im[b] = im[a] - y;
                re[a] += x;
                im[a] += y;
            }
        }
        len *= 2;
    }
}

fn bitrev_table(n: usize) -> Vec<usize> {
    let mut out = vec![0usize; n];
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        out[i] = j;
    }
    out
}

fn stage_twiddles_f32(n: usize) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut len = 8;
    while len <= n {
        let half = len / 2;
        for k in 0..half {
            let a = std::f64::consts::TAU * k as f64 / len as f64;
            out.push((a.cos() as f32, a.sin() as f32));
        }
        len *= 2;
    }
    out
}

pub struct StereoReverb {
    block: usize,
    fft_n: usize,
    bitrev: Vec<usize>,
    twiddles: Vec<(f32, f32)>,
    parts: Vec<(Vec<f32>, Vec<f32>)>,
}

impl StereoReverb {
    pub fn new(clap: &[Vec<f32>; 2], signal_len: usize) -> Option<Self> {
        let h_len = clap[0].len().max(clap[1].len());
        if h_len == 0 || signal_len == 0 { return None; }
        let block = h_len.next_power_of_two().clamp(1024, 32768);
        let fft_n = block * 2;
        let bitrev = bitrev_table(fft_n);
        let twiddles = stage_twiddles_f32(fft_n);
        let num_parts = h_len.div_ceil(block);
        let mut parts = Vec::with_capacity(num_parts);
        for p in 0..num_parts {
            let start = p * block;
            let mut hr = vec![0.0f32; fft_n];
            let mut hi = vec![0.0f32; fft_n];
            if start < clap[0].len() {
                let end = (start + block).min(clap[0].len());
                hr[..end - start].copy_from_slice(&clap[0][start..end]);
            }
            if start < clap[1].len() {
                let end = (start + block).min(clap[1].len());
                hi[..end - start].copy_from_slice(&clap[1][start..end]);
            }
            fft_f32(&mut hr, &mut hi, &bitrev, &twiddles, false);
            parts.push((hr, hi));
        }
        Some(StereoReverb { block, fft_n, bitrev, twiddles, parts })
    }

    pub fn convolve(&self, x: &[f32]) -> [Vec<f32>; 2] {
        if x.iter().all(|v| *v == 0.0) { return [vec![0.0; x.len()], vec![0.0; x.len()]]; }
        let (block, fft_n) = (self.block, self.fft_n);
        let m_blocks = x.len().div_ceil(block);
        let mut x_fd: Vec<Option<(Vec<f32>, Vec<f32>)>> = Vec::with_capacity(m_blocks);
        for m in 0..m_blocks {
            let start = m * block;
            let end = (start + block).min(x.len());
            let chunk = &x[start..end];
            if chunk.iter().all(|v| *v == 0.0) {
                x_fd.push(None);
            } else {
                let mut re = vec![0.0f32; fft_n];
                let mut im = vec![0.0f32; fft_n];
                re[..chunk.len()].copy_from_slice(chunk);
                fft_f32(&mut re, &mut im, &self.bitrev, &self.twiddles, false);
                x_fd.push(Some((re, im)));
            }
        }
        let mut out_l = vec![0.0f32; x.len()];
        let mut out_r = vec![0.0f32; x.len()];
        let mut acc_r = vec![0.0f32; fft_n];
        let mut acc_i = vec![0.0f32; fft_n];
        let inv = 1.0f32 / fft_n as f32;
        for m in 0..m_blocks {
            let p_max = self.parts.len().min(m + 1);
            let mut any = false;
            for p in 0..p_max {
                if let Some((xr, xi)) = &x_fd[m - p] {
                    let (hr, hi) = &self.parts[p];
                    if !any {
                        for k in 0..fft_n {
                            acc_r[k] = xr[k] * hr[k] - xi[k] * hi[k];
                            acc_i[k] = xr[k] * hi[k] + xi[k] * hr[k];
                        }
                        any = true;
                    } else {
                        for k in 0..fft_n {
                            acc_r[k] += xr[k] * hr[k] - xi[k] * hi[k];
                            acc_i[k] += xr[k] * hi[k] + xi[k] * hr[k];
                        }
                    }
                }
            }
            if !any { continue; }
            fft_f32(&mut acc_r, &mut acc_i, &self.bitrev, &self.twiddles, true);
            let base = m * block;
            let take = fft_n.min(x.len() - base);
            for i in 0..take {
                out_l[base + i] += acc_r[i] * inv;
                out_r[base + i] += acc_i[i] * inv;
            }
        }
        [out_l, out_r]
    }
}

pub fn answer(x: &[f32], h: &[f32]) -> Vec<f32> {
    if x.iter().all(|v| *v == 0.0) || h.is_empty() { return vec![0.0; x.len()]; }
    let n = (x.len() + h.len()).next_power_of_two();
    let table = twiddle_table(n);
    let (mut re, mut im) = (vec![0.0f64; n], vec![0.0f64; n]);
    for (a, v) in re.iter_mut().zip(x) { *a = *v as f64; }
    for (a, v) in im.iter_mut().zip(h) { *a = *v as f64; }
    turn_with_table(&mut re, &mut im, &table, false);
    let (mut pr, mut pi) = (vec![0.0f64; n], vec![0.0f64; n]);
    for k in 0..n {
        let j = (n - k) & (n - 1);
        let (a, b, c, d) = (re[k], im[k], re[j], -im[j]);
        let (sr, si) = (a * a - b * b - (c * c - d * d), 2.0 * a * b - 2.0 * c * d);
        pr[k] = si * 0.25;
        pi[k] = -sr * 0.25;
    }
    turn_with_table(&mut pr, &mut pi, &table, true);
    pr[..x.len()].iter().map(|v| (*v / n as f64) as f32).collect()
}

pub fn loudness(x: &[[f32; 2]]) -> f32 {
    let c = 1.0 - (-TAU * 180.0 / SR).exp();
    let mut low = [0.0f32; 2];
    let mut parts: Vec<f32> = x.chunks(RATE * 2 / 5).map(|p| {
        let mut sum = 0.0f32;
        for v in p { for s in 0..2 { low[s] += (v[s] - low[s]) * c; sum += (v[s] - low[s]).sq(); } }
        sum / (2 * p.len()) as f32
    }).collect();
    parts.sort_by(f32::total_cmp);
    let top = &parts[parts.len() / 2..];
    (top.iter().sum::<f32>() / top.len() as f32).sqrt()
}

pub fn hold(x: &mut [[f32; 2]], most: f32) {
    let reach = RATE / 100;
    let need: Vec<f32> = x.chunks(SAMPLES_PER_LOOK).map(|p| most / p.iter().flat_map(|v| v.iter()).fold(most, |a, v| a.max(v.abs()))).collect();
    let ahead = reach / SAMPLES_PER_LOOK + 1;
    let floor: Vec<f32> = (0..need.len()).map(|i| need[i.saturating_sub(1)..(i + ahead).min(need.len())].iter().copied().fold(1.0, f32::min)).collect();
    let mut gain = 1.0f32;
    let mut set = Vec::with_capacity(floor.len() + 1);
    for f in &floor { gain = if *f < gain { *f } else { gain + (*f - gain) * 0.004 }; set.push(gain); }
    set.push(gain);
    let ease: Vec<f32> = (0..set.len()).map(|i| { let w = &set[(i + 1).saturating_sub(ahead)..=i]; w.iter().sum::<f32>() / w.len() as f32 }).collect();
    for (i, v) in x.iter_mut().enumerate() {
        let (k, t) = (i / SAMPLES_PER_LOOK, (i % SAMPLES_PER_LOOK) as f32 / SAMPLES_PER_LOOK as f32);
        let g = ease[k] + (ease[k + 1] - ease[k]) * t;
        *v = v.map(|s| (s * g).clamp(-most, most));
    }
}

pub fn wav(x: &[[f32; 2]]) -> Vec<u8> {
    let bytes = (x.len() * 4) as u32;
    let mut o = Vec::with_capacity(44 + bytes as usize);
    o.extend(b"RIFF");
    o.extend((36 + bytes).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend((RATE as u32).to_le_bytes());
    o.extend((RATE as u32 * 4).to_le_bytes());
    o.extend(4u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(bytes.to_le_bytes());
    let mut rng = Rng::new(0xD17);
    for v in x { for s in v { o.extend(((s * 32_767.0 + rng.unit() - rng.unit()).round().clamp(-32_767.0, 32_767.0) as i16).to_le_bytes()); } }
    o
}
