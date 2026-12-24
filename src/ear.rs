use crate::ground::{at, Cell, Ground, H, W};
use crate::law::Powers;
use crate::rng::Rng;
use crate::tone::{dull, RATE};
use crate::wind::metres_per_cell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::TAU;

const GW: usize = W / 2;
const GH: usize = H / 2;

#[derive(Clone, Copy)]
struct Way { cost: u32, open: f32, rock: f32, skins: f32, side: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Heard { pub far: f32, pub gain: f32, pub cut: f32, pub side: f32, pub room: f32 }

pub struct Ear { pub x: f32, pub y: f32, pub m: f32, pub room: Room, way: Vec<Way> }

pub struct Room {
    pub ring_seconds: f32,
    pub free_metres: f32,
    pub shut: f32,
    pub back: f32,
    fast: f32,
    walls: Vec<(f32, f32)>,
    span: (f32, f32),
    soft: f32,
}

fn keeps(g: &Ground, i: usize) -> f32 {
    match g.cell[i] {
        Cell::Water | Cell::Air => 0.02,
        Cell::Loose => 0.35,
        Cell::Drip => 0.04,
        Cell::Rock => { let m = g.matter(i); 0.02 + 0.05 * m.leak + 0.03 * (1.0 - m.hard) }
    }
}

impl Room {
    pub fn of(g: &Ground, x: f32, y: f32) -> Self {
        let m = metres_per_cell(g);
        let own = g.cell[at(x as usize, y as usize)];
        let mut rng = Rng::new(g.seed ^ 0xEC40);
        let (mut run, mut lost, mut hits, mut soaked, mut inside) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0);
        let mut walls = vec![];
        const RAYS: usize = 192;
        for k in 0..RAYS {
            let (mut px, mut py, mut a) = (x, y, TAU * (k as f32 + rng.unit()) / RAYS as f32);
            for bounce in 0..24 {
                let (dx, dy) = (a.cos(), a.sin());
                let (mut far, mut hit) = (0.0f32, None);
                loop {
                    let (nx, ny) = (px + dx, py + dy);
                    if nx < 1.0 || ny < 1.0 || nx > W as f32 - 2.0 || ny > H as f32 - 2.0 {
                        if g.under[at(px as usize, py as usize)] { hit = Some(0.06); }
                        break;
                    }
                    let i = at(nx as usize, ny as usize);
                    if g.cell[i] != own { hit = Some(keeps(g, i)); break; }
                    far += 1.0;
                    lost += 0.0012 * g.shade[i];
                    (px, py) = (nx, ny);
                }
                run += far.max(1.0) * m;
                if bounce == 0 { walls.push((if hit.is_some() { far.max(1.0) * m } else { -1.0 }, dx)); }
                let Some(keep) = hit else { lost += 4.0; break };
                lost += -(1.0 - keep).ln();
                soaked += keep;
                hits += 1.0;
                if bounce == 2 { inside += 1; }
                for _ in 0..14 {
                    a = TAU * rng.unit();
                    let q = (px + 2.5 * a.cos(), py + 2.5 * a.sin());
                    if q.0 > 1.0 && q.1 > 1.0 && q.0 < W as f32 - 2.0 && q.1 < H as f32 - 2.0 && g.cell[at(q.0 as usize, q.1 as usize)] == own { break; }
                }
            }
        }
        let fast = if own == Cell::Water { 1480.0 } else { 343.0 };
        let ring = (13.8 * run / (fast * lost.max(1e-3))).clamp(0.02, 9.0);
        let free = run / (hits + 1.0);
        let shut = inside as f32 / RAYS as f32;
        let back = (0.9 * (ring / (3.0 * free.cube())).sqrt()).min(1.1) * shut.sqrt();
        let span = |dx: f32, dy: f32| {
            let one = |s: f32| (1..W).take_while(|d| { let (u, v) = (x + s * dx * *d as f32, y + s * dy * *d as f32); u > 1.0 && v > 1.0 && u < W as f32 - 2.0 && v < H as f32 - 2.0 && g.cell[at(u as usize, v as usize)] == own }).count() as f32;
            (one(1.0) + one(-1.0) + 1.0) * m
        };
        Room { ring_seconds: ring, free_metres: free, shut, back, fast, walls, span: (span(1.0, 0.0), span(0.0, 1.0)), soft: soaked / hits.max(1.0) }
    }

    pub fn clap(&self, seed: u64) -> [Vec<f32>; 2] {
        if self.back < 0.01 { return [vec![], vec![]]; }
        let sr = RATE as f32;
        let n = ((self.ring_seconds * 1.15 + 0.08) * sr) as usize;
        [0, 1].map(|ear| {
            let mut rng = Rng::new(seed ^ 0xC1A9 ^ ear as u64);
            let poles = [260.0f32, 1100.0, 4200.0].map(|hz| 1.0 - (-TAU * hz / sr).exp());
            let live = [1.0, 0.95, 0.72 - 0.4 * self.soft, 0.42 - 0.3 * self.soft].map(|k| 6.91 / (self.ring_seconds * k * sr));
            let begin = 2.0 * self.free_metres / self.fast * sr;
            let mut low = [0.0f32; 3];
            let mut h: Vec<f32> = (0..n).map(|i| {
                let (x, t) = (rng.unit() * 2.0 - 1.0, i as f32);
                let mut rest = x;
                let mut v = 0.0;
                for k in 0..3 { low[k] += (rest - low[k]) * poles[k]; v += low[k] * (-t * live[k]).exp() * [1.7, 1.3, 1.0][k]; rest -= low[k]; }
                (v + rest * 0.7 * (-t * live[3]).exp()) * (1.0 - (-t / begin).exp())
            }).collect();
            let e = h.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
            h.iter_mut().for_each(|v| *v /= e);
            let near = self.walls.iter().filter(|w| w.0 > 0.0).map(|w| 1.0 / (1.0 + w.0).sq()).sum::<f32>().sqrt().max(1e-6);
            for (far, dx) in self.walls.iter().filter(|w| w.0 > 0.0) {
                let from = (2.0 * far / self.fast * sr * (1.0 + 0.04 * rng.unit())) as usize;
                let side = 1.0 + 0.6 * dx * if ear == 0 { -1.0 } else { 1.0 };
                let (level, sign) = (0.55 * side / (1.0 + far) / near, if rng.unit() < 0.5 { -1.0 } else { 1.0 });
                for i in 0..18 { if let Some(o) = h.get_mut(from + i) { *o += level * sign * (rng.unit() - 0.25) * (-(i as f32) / 5.0).exp(); } }
            }
            let (fx, fy) = (self.fast / (2.0 * self.span.0), self.fast / (2.0 * self.span.1));
            for (k, hz) in [fx, fy, fx.hypot(fy), 2.0 * fx, 2.0 * fy].into_iter().enumerate() {
                if !(28.0..420.0).contains(&hz) { continue; }
                let (fall, start) = (6.91 / (self.ring_seconds * 0.8 * sr), rng.unit() * TAU);
                let level = 0.09 * self.shut * (fall * 2.0).sqrt() / (1.0 + 0.4 * k as f32);
                for (i, o) in h.iter_mut().enumerate() { *o += level * (-(i as f32) * fall).exp() * (TAU * hz * i as f32 / sr + start).sin() * (1.0 - (-(i as f32) / begin).exp()); }
            }
            h.iter_mut().for_each(|v| *v *= self.back);
            h
        })
    }
}

impl Ear {
    pub fn new(g: &Ground, x: f32, y: f32) -> Self {
        let (x, y) = (x.clamp(4.0, W as f32 - 5.0), y.clamp(4.0, H as f32 - 5.0));
        let m = metres_per_cell(g);
        let kind: Vec<u8> = (0..GW * GH).map(|n| {
            let i = at(n % GW * 2, n / GW * 2);
            let c = [i, i + 1, i + W, i + W + 1];
            if c.iter().filter(|c| g.solid(**c)).count() >= 2 { 2 } else { c.iter().any(|c| g.cell[*c] == Cell::Water) as u8 }
        }).collect();
        let none = Way { cost: u32::MAX, open: 0.0, rock: 0.0, skins: 0.0, side: 0.0 };
        let mut way = vec![none; GW * GH];
        let home = (y as usize / 2) * GW + x as usize / 2;
        way[home] = Way { cost: 0, ..none };
        let mut heap = BinaryHeap::from([Reverse((0u32, home as u32))]);
        while let Some(Reverse((d, i))) = heap.pop() {
            let i = i as usize;
            let w = way[i];
            if d > w.cost { continue; }
            for (dx, dy, l) in [(-1i64, 0i64, 1.0f32), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0), (-1, -1, 1.414), (1, -1, 1.414), (-1, 1, 1.414), (1, 1, 1.414)] {
                let (a, b) = ((i % GW) as i64 + dx, (i / GW) as i64 + dy);
                if a < 0 || b < 0 || a >= GW as i64 || b >= GH as i64 { continue; }
                let n = b as usize * GW + a as usize;
                let skin = kind[n] != kind[i] && kind[n] + kind[i] == 1;
                let cost = d + (l * 64.0 * if kind[n] == 2 { 9.0 } else { 1.0 }) as u32 + if skin { 64 * 30 } else { 0 };
                if cost >= way[n].cost { continue; }
                let step = 2.0 * l;
                let (open, rock) = if kind[n] == 2 { (w.open, w.rock + step) } else { (w.open + step, w.rock) };
                let (ex, ey) = ((a as f32 + 0.5) * 2.0 - x, (b as f32 + 0.5) * 2.0 - y);
                let side = if open + rock < 40.0 { ex / (ex.hypot(ey) + 14.0) } else { w.side };
                way[n] = Way { cost, open, rock, skins: w.skins + skin as u8 as f32, side };
                heap.push(Reverse((cost, n as u32)));
            }
        }
        Ear { x, y, m, room: Room::of(g, x, y), way }
    }

    pub fn hear(&self, x: f32, y: f32) -> Heard {
        let (a, b) = ((x.max(2.0) as usize / 2).clamp(1, GW - 2), (y.max(2.0) as usize / 2).clamp(1, GH - 2));
        let w = [0i64, -1, 1, -(GW as i64), GW as i64].iter().map(|d| self.way[((b * GW + a) as i64 + d) as usize]).min_by_key(|w| w.cost).expect("a way");
        let straight = (x - self.x).hypot(y - self.y) * self.m;
        let (open, rock) = (w.open * self.m, w.rock * self.m);
        let round = ((open + rock) * 0.95 - straight).max(0.0);
        let far = straight + round;
        let through = (-2.2 * rock).exp() * 0.16f32.powf(w.skins);
        let cut = 20_000.0 / (1.0 + 22.0 * rock) / (1.0 + 0.7 * round) / (1.0 + far / 45.0) / (1.0 + 14.0 * w.skins);
        Heard { far, gain: through / (1.0 + far) / (1.0 + 0.15 * round), cut: cut.max(90.0), side: w.side.clamp(-0.92, 0.92), room: through / (1.0 + (far / (4.0 * self.room.free_metres)).sq()) }
    }

    pub fn put(&self, x: &mut [f32], h: &Heard, dry: &mut [[f32; 2]], wet: &mut [f32]) {
        dull(x, h.cut);
        let (l, r) = sides(h.side);
        let (mut held, c) = (0.0f32, 1.0 - 0.75 * h.side.abs());
        for i in 0..x.len() {
            held += (x[i] - held) * c;
            let (a, b) = if h.side > 0.0 { (held, x[i]) } else { (x[i], held) };
            dry[i][0] += a * l * h.gain;
            dry[i][1] += b * r * h.gain;
            wet[i] += x[i] * h.room;
        }
    }
}

pub fn sides(side: f32) -> (f32, f32) {
    let a = (side + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * 1.414, a.sin() * 1.414)
}
