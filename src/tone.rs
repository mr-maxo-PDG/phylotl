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
    for at in (0..n).step_by(SAMPLES_PER_LOOK) {
        let next = set(ctl((at + SAMPLES_PER_LOOK) as f32 / SR));
        if now.0 < 1e-7 && next.0 < 1e-7 { now = next; f = Filter::default(); continue; }
        for (i, o) in out[at..(at + SAMPLES_PER_LOOK).min(n)].iter_mut().enumerate() {
            let t = i as f32 / SAMPLES_PER_LOOK as f32;
            let (low, mid) = f.run(rng.unit() * 2.0 - 1.0, now.1 + (next.1 - now.1) * t, k);
            *o += (if part == Part::Low { low } else { mid }) * (now.0 + (next.0 - now.0) * t);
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

fn turn(re: &mut [f64], im: &mut [f64], back: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let sign = if back { 1.0 } else { -1.0 };
    let table: Vec<(f64, f64)> = (0..n / 2).map(|k| { let a = sign * std::f64::consts::TAU * k as f64 / n as f64; (a.cos(), a.sin()) }).collect();
    let mut len = 2;
    while len <= n {
        for i in (0..n).step_by(len) { for k in 0..len / 2 {
            let (c, s) = table[k * (n / len)];
            let (a, b) = (i + k, i + k + len / 2);
            let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
            (re[b], im[b]) = (re[a] - x, im[a] - y);
            re[a] += x;
            im[a] += y;
        } }
        len *= 2;
    }
}

pub fn answer(x: &[f32], h: &[f32]) -> Vec<f32> {
    if x.iter().all(|v| *v == 0.0) || h.is_empty() { return vec![0.0; x.len()]; }
    let n = (x.len() + h.len()).next_power_of_two();
    let (mut re, mut im) = (vec![0.0f64; n], vec![0.0f64; n]);
    for (a, v) in re.iter_mut().zip(x) { *a = *v as f64; }
    for (a, v) in im.iter_mut().zip(h) { *a = *v as f64; }
    turn(&mut re, &mut im, false);
    let (mut pr, mut pi) = (vec![0.0f64; n], vec![0.0f64; n]);
    for k in 0..n {
        let j = (n - k) & (n - 1);
        let (a, b, c, d) = (re[k], im[k], re[j], -im[j]);
        let (sr, si) = (a * a - b * b - (c * c - d * d), 2.0 * a * b - 2.0 * c * d);
        pr[k] = si * 0.25;
        pi[k] = -sr * 0.25;
    }
    turn(&mut pr, &mut pi, true);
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
