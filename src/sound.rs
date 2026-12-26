use crate::body::{touching, Body, Life};
use crate::ear::{sides, Ear, Heard};
use crate::fly::{wingbeat, Flight, Flock, OFFERS};
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::law::Powers;
use crate::motion::{speed_at, Motion};
use crate::rng::{hash, Rng};
use crate::tone::{answer, bubble, hold, howl, lean, loudness, ring, shaped, thin, wait, Filter, Part, Wander, SAMPLES_PER_LOOK, RATE};
use crate::wind::{metres_per_cell, Wind};
use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::TAU;

pub const STEMS: [&str; 13] = ["breeze", "leaves", "stems", "mouths", "waves", "falls", "drips", "pumps", "limbs", "creaks", "grit", "wings", "rain"];
const BREEZE: usize = 0; const LEAVES: usize = 1; const STALKS: usize = 2; const MOUTHS: usize = 3; const WAVES: usize = 4; const FALLS: usize = 5;
const DRIPS: usize = 6; const PUMPS: usize = 7; const LIMBS: usize = 8; const CREAKS: usize = 9; const GRIT: usize = 10; const WINGS: usize = 11; const RAIN: usize = 12;
const MOST_VOICES_PER_STEM: [usize; 13] = [5, 26, 10, 10, 14, 10, 30, 8, 40, 10, 14, 48, 16];
const SOURCE_WIDTH_METRES: [f32; 13] = [1.0, 0.8, 0.8, 0.6, 1.0, 0.5, 0.3, 0.4, 0.3, 0.6, 0.3, 0.14, 0.9];
const FRESH_BREEZE_METRES_PER_SECOND: f32 = 7.0;
const FETCH_PAST_VIEW_METRES: f32 = 20_000.0;
const LANES: usize = 6;
const SHARE_OF_WIND_HEARD_AS_STEADY: f32 = 0.55;
const SHARE_OF_WIND_PITCH_THAT_HOLDS_STILL: f32 = 0.15;
const LOUDNESS_GROWS_WITH_WIND_SPEED_TO_THE: f32 = 1.2;
const EACH_NARROWER_EDGE_NEEDS_MORE_WIND_BY: f32 = 0.5;
const LOUDNESS_OF_A_FRESH_BREEZE_PLACE: f32 = 0.08;
const LOUDNESS_A_FRESH_BREEZE_PLACE_IS_PLAYED_AT: f32 = 0.086;
const SHARE_OF_QUIET_THAT_STAYS_QUIET: f32 = 0.65;
const LOUDER_THAN_USUAL_BEFORE_THE_EAR_EASES: f32 = 1.5;
const SHARE_OF_A_SUDDEN_SWELL_EASED: f32 = 0.7;
const SHARE_OF_LEAF_SOUND_WITH_NO_BRANCH_MOVING: f32 = 0.06;
const LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND: f32 = 0.35;
const LEAST_SWELL_SEEN_CELLS: f32 = 0.5;
const LEAST_RUB_HEARD_METRES_PER_SECOND: f32 = 0.01;
const CELLS_ONE_VOICE_OF_STEPS_COVERS: usize = 40;
const SHARE_OF_LEAF_SOUND_THAT_IS_SMOOTH: f32 = 0.35;
const SHARE_OF_A_TRICKLE_THAT_HISSES: f32 = 0.2;

pub struct World<'a> { pub g: &'a Ground, pub life: &'a Life, pub flock: &'a Flock, pub flight: &'a Flight, pub wind: &'a Wind, pub motion: &'a Motion }

#[derive(Clone, Debug)]
enum Kind {
    Edge { rough: f32, open: f32 },
    Leaf { mass: f32, long: f32, dry: f32, open: f32, speeds: Vec<f32> },
    Stalk { thick: f32, run: f32, open: f32 },
    Mouth { hz: [f32; 3], wide: f32, open: f32, sharp: f32 },
    Wave { high: f32, every: f32, steep: f32, loose: bool, shore: bool },
    Fall { drop: f32, flow: f32, pool: bool },
    Drip { every: f32, seen_landing_first: Option<f32>, drop: f32, pool: bool, hard: f32, bead: f32 },
    Pump { hz: f32, wide: f32, phase: f32 },
    Steps { steps: Vec<Step> },
    Rub { s: f32, loose: bool, speeds: Vec<f32> },
    Creak { load: f32, thick: f32, tall: f32 },
    Grit { hard: f32, every: f32, many: f32 },
    Wing { who: usize },
    Rain { onto: Onto, rain: Rainfall, wide_metres: f32 },
}

#[derive(Clone, Copy, Debug)]
struct Step { sec: f32, force: f32, wide_metres: f32, metres_per_second: f32, drags: bool, onto: Underfoot }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Underfoot { Water, Leaves, Loose, Rock { hard: f32 } }

#[derive(Clone, Copy, Debug)]
enum Onto { Pool, Stone { hard: f32 }, Soil, Leaf { long_metres: f32 } }

#[derive(Clone, Copy, Debug)]
struct Rainfall { drop_millimetres: f32, metres_per_second: f32, drops_per_square_metre_second: f32 }

impl Rainfall {
    fn of(g: &Ground) -> Option<Self> {
        let mm_per_hour = g.day.falls_mm_per_hour * (1.0 - g.day.falls_as_snow);
        if mm_per_hour < 0.02 { return None; }
        let drop_millimetres = 1.1 * mm_per_hour.powf(0.21);
        let metres_per_second = (9.65 - 10.3 * (-0.6 * drop_millimetres).exp()).max(1.0) * g.land.gravity().sqrt();
        let drop_cubic_millimetres = 0.5236 * drop_millimetres.cube();
        Some(Rainfall { drop_millimetres, metres_per_second, drops_per_square_metre_second: mm_per_hour * 1e6 / 3600.0 / drop_cubic_millimetres })
    }

    fn strike(&self) -> f32 { (self.drop_millimetres / 1.5).powf(1.5) * self.metres_per_second / 5.0 }

    fn loud(&self, wide_metres: f32) -> f32 { 0.006 * self.strike() * (self.drops_per_square_metre_second * wide_metres).sqrt() }
}

#[derive(Clone, Debug)]
pub struct Voice { pub stem: usize, pub x: f32, pub y: f32, loud: f32, kind: Kind }

pub struct Take { pub dry: Vec<[f32; 2]>, pub wet: Vec<f32> }

#[derive(Default, Clone, Copy)]
struct Heap { sum: f32, x: f32, y: f32, a: f32, b: f32, c: f32 }
impl Heap {
    fn add(&mut self, w: f32, x: f32, y: f32, a: f32, b: f32, c: f32) {
        self.sum += w; self.x += w * x; self.y += w * y; self.a += w * a; self.b += w * b; self.c += w * c;
    }
    fn mean(&self) -> Heap { let s = self.sum.max(1e-9); Heap { sum: self.sum, x: self.x / s, y: self.y / s, a: self.a / s, b: self.b / s, c: self.c / s } }
}

fn spot(x: f32, y: f32) -> usize { at((x.max(1.0) as usize).min(W - 2), (y.max(1.0) as usize).min(H - 2)) }

impl World<'_> {
    pub fn voices(&self) -> Vec<Voice> {
        let mut v = vec![];
        self.edges(&mut v);
        self.growth(&mut v);
        self.mouths(&mut v);
        self.water(&mut v);
        self.drops(&mut v);
        self.bodies(&mut v);
        self.grit(&mut v);
        self.rain(&mut v);
        let m = metres_per_cell(self.g);
        for (who, f) in self.flock.flyers.iter().enumerate() {
            let s = &self.flock.sites[f.home];
            v.push(Voice { stem: WINGS, x: s.x, y: s.y, loud: wing_level(f.s, m), kind: Kind::Wing { who } });
        }
        v
    }

    fn edges(&self, v: &mut Vec<Voice>) {
        const WIDE: usize = 72;
        let g = self.g;
        let top: Vec<usize> = (0..W).map(|x| (0..H).find(|y| g.cell[at(x, *y)] != Cell::Air).unwrap_or(H)).collect();
        for x0 in (0..W).step_by(WIDE) {
            let xs: Vec<usize> = (x0..(x0 + WIDE).min(W - 1)).filter(|x| top[*x] > 2 && top[*x] < H).collect();
            if xs.len() < 12 { continue; }
            let climb = xs.iter().map(|x| top[*x].abs_diff(top[x + 1]).min(12)).sum::<usize>() as f32 / xs.len() as f32;
            let hard = xs.iter().map(|x| if g.cell[at(*x, top[*x])] == Cell::Water { 0.0 } else { g.hard[at(*x, top[*x])] }).sum::<f32>() / xs.len() as f32;
            let open = xs.iter().map(|x| 1.0 - g.shut[at(*x, top[*x] - 1)]).sum::<f32>() / xs.len() as f32;
            let rough = (0.25 + 0.45 * hard + 0.3 * climb.min(1.5)).min(1.2);
            let y = xs.iter().map(|x| top[*x]).sum::<usize>() as f32 / xs.len() as f32;
            v.push(Voice { stem: BREEZE, x: x0 as f32 + WIDE as f32 * 0.5, y: y - 6.0, loud: 0.10 * open, kind: Kind::Edge { rough, open } });
        }
    }

    fn rain(&self, v: &mut Vec<Voice>) {
        const WIDE: usize = 48;
        let (g, m) = (self.g, metres_per_cell(self.g));
        let Some(rain) = Rainfall::of(g) else { return };
        let mut struck: BTreeMap<(usize, usize, u8), Heap> = BTreeMap::new();
        for i in W..N {
            let open = 1.0 - g.shut[i - W];
            if g.cell[i] == Cell::Air || g.cell[i - W] != Cell::Air || open < 0.5 { continue; }
            let kind = match g.cell[i] { Cell::Water => 0, Cell::Loose => 1, _ => 2 };
            struck.entry((i % W / WIDE, i / W / WIDE, kind)).or_default().add(open, (i % W) as f32, (i / W) as f32 - 1.0, g.hard[i], 0.0, 0.0);
        }
        for ((_, _, kind), h) in struck {
            let (h, wide_metres) = (h.mean(), h.sum * m);
            let onto = match kind { 0 => Onto::Pool, 1 => Onto::Soil, _ => Onto::Stone { hard: h.a } };
            v.push(Voice { stem: RAIN, x: h.x, y: h.y, loud: rain.loud(wide_metres), kind: Kind::Rain { onto, rain, wide_metres } });
        }
    }

    fn growth(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let mut leaf: BTreeMap<(usize, usize, i32), Heap> = BTreeMap::new();
        let mut borne_by: BTreeMap<(usize, usize, i32), Vec<(usize, usize, f32)>> = BTreeMap::new();
        for (who, b) in self.life.bodies.iter().enumerate().filter(|(_, b)| b.alive) {
            let (f, dry) = (b.t.form, ((b.price[1] - 1.0) / 0.9).clamp(0.0, 1.0));
            let big = (0.55 + 2.6 * f.blade * f.blade) * (1.0 - 0.5 * dry) * if f.tuft > 0.6 { 1.5 } else { 1.0 };
            let mut bare = Heap::default();
            for (node, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air) {
                let i = spot(n.x, n.y);
                if g.cell[i] != Cell::Air { continue; }
                let open = 1.0 - g.shut[i];
                if b.t.taste < 0.62 && n.light > n.dead && n.light > 0.004 && n.fringe > 0.06 && n.r <= 1.5 * n.s {
                    let long = 0.62 * 1.15 * (1.5 + 2.6 * n.fringe) * n.s.powf(if n.s > 1.0 { 0.45 } else { 0.85 }) * big * (0.75 + 0.75 * b.t.reach) * m;
                    let w = n.fringe * n.s.powf(1.2);
                    let group = (n.x as usize / 54, n.y as usize / 54, long.log2().floor() as i32);
                    borne_by.entry(group).or_default().push((who, node, w));
                    leaf.entry(group).or_default().add(w, n.x, n.y, long, 0.35 * dry + 0.65 * b.t.stiff, open);
                } else if n.run > 0.0 { bare.add(2.0 * n.s * m, n.x, n.y, 2.0 * n.r * m, open, 0.0); }
            }
            let h = bare.mean();
            if h.sum > 0.3 && b.t.stiff > 0.2 { v.push(Voice { stem: STALKS, x: h.x, y: h.y, loud: 0.035 * h.sum.sqrt() * h.b, kind: Kind::Stalk { thick: h.a, run: h.sum, open: h.b } }); }
        }
        for i in 4 * W..N - W {
            if g.film[i] < 0.12 || g.cell[i - W] != Cell::Air || g.shut[i - W] > 0.6 { continue; }
            leaf.entry((i % W / 54, i / W / 54, -99)).or_default().add(0.05 * g.film[i], (i % W) as f32, (i / W) as f32 - 1.0, 0.7 * m, 0.45, 1.0 - g.shut[i - W]);
        }
        let rain = Rainfall::of(g);
        for (group, h) in leaf.iter().map(|(k, h)| (k, h.mean())).filter(|(_, h)| h.sum > 0.15 && h.c > 0.05) {
            if let Some(rain) = rain.filter(|_| h.c > 0.5 && h.a > 1.5 * m) {
                let wide_metres = (h.sum * h.a).min(54.0 * m);
                v.push(Voice { stem: RAIN, x: h.x, y: h.y, loud: rain.loud(wide_metres), kind: Kind::Rain { onto: Onto::Leaf { long_metres: h.a }, rain, wide_metres } });
            }
            let speeds = borne_by.get(group).map_or_else(Vec::new, |parts| self.motion.mean_speeds(parts));
            v.push(Voice { stem: LEAVES, x: h.x, y: h.y, loud: 0.045 * h.sum.sqrt() * h.c, kind: Kind::Leaf { mass: h.sum, long: h.a, dry: h.b, open: h.c, speeds } });
        }
    }

    fn mouths(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let hollow = |i: usize| g.cell[i] == Cell::Air && g.under[i];
        let mut part = vec![0u32; N];
        let mut size = vec![0u32];
        for i in W..N - W {
            if part[i] != 0 || !hollow(i) { continue; }
            let id = size.len() as u32;
            let (mut line, mut count) = (VecDeque::from([i]), 0);
            part[i] = id;
            while let Some(a) = line.pop_front() {
                count += 1;
                for n in [a - 1, a + 1, a - W, a + W] { if n >= W && n < N - W && part[n] == 0 && hollow(n) { part[n] = id; line.push_back(n); } }
            }
            size.push(count);
        }
        let mut lips: BTreeMap<(u32, usize, usize), Heap> = BTreeMap::new();
        for i in W..N - W {
            if part[i] == 0 { continue; }
            if let Some(o) = [i - 1, i + 1, i - W, i + W].into_iter().find(|n| g.cell[*n] == Cell::Air && !g.under[*n]) {
                lips.entry((part[i], i % W / 40, i / W / 40)).or_default().add(1.0, (i % W) as f32, (i / W) as f32, 1.0 - g.shut[o], 0.0, 0.0);
            }
        }
        for ((id, _, _), h) in lips {
            let (h, area, wide) = (h.mean(), size[id as usize] as f32 * m * m, h.sum * m);
            if size[id as usize] < 60 || h.sum < 3.0 { continue; }
            let low = 54.6 * (wide / (area * (0.12 + 0.6 * wide))).sqrt();
            let sharp = (2.0 + 5.0 * area.sqrt() / wide).min(11.0);
            v.push(Voice { stem: MOUTHS, x: h.x, y: h.y, loud: 0.17 * h.a * (sharp / 11.0), kind: Kind::Mouth { hz: [low, low * 2.63, low * 4.41], wide, open: h.a, sharp } });
        }
        for x in (3..W - 3).step_by(2) { for y in 4..H - 40 {
            let i = at(x, y);
            if g.cell[i] != Cell::Rock || g.cell[i - W] != Cell::Air || g.under[i - W] || g.k[i] <= 0.03 { continue; }
            let deep = (0..40).take_while(|d| g.k[i + d * W] > 0.03 && g.cell[i + d * W] == Cell::Rock).count() as f32 * m;
            if deep < 0.09 { continue; }
            let hz = 343.0 / (4.0 * deep);
            v.push(Voice { stem: MOUTHS, x: x as f32, y: y as f32, loud: 0.03, kind: Kind::Mouth { hz: [hz, hz * 3.02, hz * 5.05], wide: m, open: 1.0 - g.shut[i - W], sharp: 9.0 } });
        } }
    }

    fn water(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let pull = 9.81 * g.land.gravity();
        for y in 2..H - 2 {
            let mut x = 0;
            while x < W {
                let top = |x: usize| g.cell[at(x, y)] == Cell::Water && g.cell[at(x, y - 1)] == Cell::Air;
                if !top(x) { x += 1; continue; }
                let a = x;
                while x < W && top(x) { x += 1; }
                let (long, out) = ((x - a) as f32, (a == 0) as u8 + (x == W) as u8);
                let open = (a..x).map(|q| 1.0 - g.shut[at(q, y - 1)]).sum::<f32>() / long;
                if long < 5.0 || open < 0.15 { continue; }
                let fetch = long * m + FETCH_PAST_VIEW_METRES * out as f32;
                let blow = (FRESH_BREEZE_METRES_PER_SECOND * 0.62 * self.wind.force * open).max(1e-3);
                let deep = |q: usize| (0..H - y).take_while(|d| g.cell[at(q, y + d)] == Cell::Water).count() as f32;
                let floor = (0..5).map(|k| deep(a + (x - a - 1) * k / 4)).fold(0.0, f32::max) * m;
                let high = if self.wind.force > 0.0 { (0.0016 * blow * (fetch / pull).sqrt()).min(0.55 * floor.max(m)).min(0.045 * long * m * (1.0 + 60.0 * out as f32)) } else { 0.0 };
                if high < 5e-4 { continue; }
                let every = (blow / (3.5 * pull) * (pull * fetch / blow.sq()).powf(0.33)).clamp(0.28, 9.0);
                let loud = 0.75 * high.powf(0.62);
                for (end, dir) in [(a, 1i64), (x - 1, -1i64)] {
                    if (dir == 1 && a == 0) || (dir == -1 && x == W) { continue; }
                    let reach = (long as usize / 2).clamp(1, 14);
                    let steep = (deep((end as i64 + dir * reach as i64) as usize) / reach as f32).min(1.6) / 1.6;
                    let bank = spot(end as f32 - dir as f32, y as f32 + 1.0);
                    v.push(Voice { stem: WAVES, x: end as f32 + dir as f32 * 3.0, y: y as f32, loud, kind: Kind::Wave { high, every, steep, loose: g.cell[bank] == Cell::Loose, shore: true } });
                }
                for q in 0..(long / 150.0) as usize {
                    let x = a as f32 + long * (q as f32 + 0.5) / (long / 150.0).floor();
                    v.push(Voice { stem: WAVES, x, y: y as f32, loud: 0.35 * loud, kind: Kind::Wave { high, every: every * 0.9, steep: 0.5, loose: false, shore: false } });
                }
            }
        }
        let mut line = 0;
        while line < g.fall.len() {
            let from = line;
            while line + 1 < g.fall.len() && g.fall[line].0.abs_diff(g.fall[line + 1].0) <= 1 && g.fall[line + 1].1 >= g.fall[line].1 && g.fall[line + 1].1 - g.fall[line].1 <= 5 { line += 1; }
            line += 1;
            let run = &g.fall[from..line];
            let (fx, fy) = run[0];
            let near = (0..9).flat_map(|d| [at(fx.saturating_sub(d), fy), at((fx + d).min(W - 1), fy)]).map(|i| g.flux[i]).fold(0.0, f32::max);
            let flow = (near * 140.0).clamp(0.0, 1.0) * (0.35 + 0.9 * g.land.wet);
            if flow <= 0.0 { continue; }
            let mut k = 0;
            while k < run.len() {
                let top = k;
                while k + 1 < run.len() && run[k + 1].0 == run[k].0 { k += 1; }
                let drop = (run[k].1 - run[top].1) as f32 * m;
                let end = at(run[k].0, (run[k].1 + 1).min(H - 1));
                let pool = g.cell[end] == Cell::Water;
                if drop > 1.5 * m { v.push(Voice { stem: FALLS, x: run[k].0 as f32, y: run[k].1 as f32, loud: 0.13 * flow * (0.3 + drop).sqrt(), kind: Kind::Fall { drop, flow, pool } }); }
                k += 1;
            }
        }
    }

    fn drops(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let mut best: BTreeMap<(usize, usize), (f32, usize)> = BTreeMap::new();
        for i in 4 * W..N - 8 * W {
            if !matches!(g.cell[i], Cell::Drip | Cell::Rock) || g.cell[i + W] != Cell::Air || !g.under[i + W] || g.cell[i + 3 * W] != Cell::Air { continue; }
            let seep = (0..14).filter(|d| i >= d * W).map(|d| g.flux[i - d * W]).fold(0.0, f32::max) * 120.0 * if g.cell[i] == Cell::Drip { 1.6 } else { 0.5 };
            if seep <= 0.02 { continue; }
            let b = best.entry((i % W / 9, i / W / 9)).or_insert((0.0, i));
            if seep > b.0 { *b = (seep, i); }
        }
        for (seep, i) in best.into_values() {
            let fall = (1..H).take_while(|d| i + d * W < N - W && g.cell[i + d * W] == Cell::Air).count();
            let end = i + (fall + 1) * W;
            let drop = fall as f32 * m;
            let every = (2.2 / (seep.min(2.0) * (0.25 + g.land.wet))).clamp(0.7, 26.0) * (0.7 + 0.6 * hash(g.seed ^ 0xD41, i as i64, 0));
            let bead = 0.0011 + 0.0016 * hash(g.seed ^ 0xD42, i as i64, 0);
            v.push(Voice { stem: DRIPS, x: (i % W) as f32, y: (end / W) as f32 - 1.0, loud: 0.17 * drop.min(4.0).sqrt() / every.sqrt(), kind: Kind::Drip { every, seen_landing_first: None, drop, pool: g.cell[end] == Cell::Water, hard: g.hard[end], bead } });
        }
        for (n, e) in g.seep.exits.iter().enumerate() {
            let d = e.dripping(g.seed, n, self.wind.round_seconds, 9.8 * g.land.gravity() / m);
            let end = spot(e.x, e.floor + 1.0);
            let drop = (e.floor - e.ceiling) * m;
            v.push(Voice { stem: DRIPS, x: e.x, y: e.floor - 1.0, loud: 0.17 * drop.min(4.0).sqrt() / d.wait.sqrt(), kind: Kind::Drip { every: d.wait, seen_landing_first: Some((d.falls - d.lead).rem_euclid(d.wait)), drop, pool: g.cell[end] == Cell::Water, hard: g.hard[end], bead: 0.0013 + 0.0016 * e.flow.min(1.0) } });
        }
    }

    fn bodies(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        for (who, b) in self.life.bodies.iter().enumerate().filter(|(_, b)| b.alive) {
            let soft = 1.0 - b.t.stiff;
            if let Some(throb) = b.throb(self.wind) {
                let n = &b.n[throb.heart];
                let widest = b.n.iter().filter(|n| n.alive && n.air).map(|n| n.r).fold(0.0, f32::max);
                if throb.swell * widest > LEAST_SWELL_SEEN_CELLS {
                    let loud = (0.25 * (throb.swell * widest * m / 0.2).powf(0.7)).min(0.35);
                    v.push(Voice { stem: PUMPS, x: n.x, y: n.y, loud, kind: Kind::Pump { hz: throb.hz, wide: widest * m, phase: who as f32 * 2.4 } });
                }
            }
            if b.walk.is_some() { self.steps(b, v); continue; }
            for (i, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air && n.inner.flex > 0.3 && n.run < 4.0 * n.s) {
                let beside = spot(n.x, n.y);
                if b.t.stiff > 0.6 || !touching(g, beside) { continue; }
                let speeds = self.motion.mean_speeds(&[(who, i, 1.0)]);
                if speeds.iter().copied().fold(0.0, f32::max) < LEAST_RUB_HEARD_METRES_PER_SECOND { continue; }
                let loose = [beside, beside + W, beside - W, beside + 1, beside - 1].iter().any(|i| g.cell[*i] == Cell::Loose);
                v.push(Voice { stem: LIMBS, x: n.x, y: n.y, loud: 0.10 * n.s.powf(0.8) * soft.sq(), kind: Kind::Rub { s: n.s, loose, speeds } });
            }
            let up: Vec<_> = b.n.iter().filter(|n| n.alive && n.air && n.run > 0.0).collect();
            let Some(base) = up.iter().max_by(|a, b| a.r.total_cmp(&b.r)) else { continue };
            let tall = (up.iter().map(|n| n.y).fold(0.0, f32::max) - up.iter().map(|n| n.y).fold(H as f32, f32::min)) * m;
            let i = spot(base.x, base.y);
            if tall < 0.6 || b.t.stiff < 0.4 || g.cell[i] != Cell::Air { continue; }
            let thick = base.r * m;
            let load = (tall / (14.0 * thick)).clamp(0.15, 1.6) * (1.0 - g.shut[i]);
            v.push(Voice { stem: CREAKS, x: base.x, y: base.y, loud: 0.32 * load * tall.min(8.0).sqrt() * b.t.stiff, kind: Kind::Creak { load, thick, tall } });
        }
    }

    fn steps(&self, b: &Body, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let body_metres = b.n.iter().filter(|n| n.alive && n.air).map(|n| n.r.sq()).sum::<f32>().sqrt() * m;
        let mut heard: BTreeMap<(usize, usize), (f32, f32, Vec<Step>)> = BTreeMap::new();
        for t in b.touches(g, self.wind.round_seconds) {
            let r = b.n[t.node as usize].r;
            let metres_per_second = t.cells_per_second * m;
            let force = (0.55 * body_metres.powf(0.9) * t.carries.sqrt() * metres_per_second.max(0.05).sqrt() * if t.drags { 0.35 } else { 1.0 }).min(0.8);
            let here = heard.entry((t.x as usize / CELLS_ONE_VOICE_OF_STEPS_COVERS, t.y as usize / CELLS_ONE_VOICE_OF_STEPS_COVERS)).or_default();
            here.0 += t.x;
            here.1 += t.y;
            here.2.push(Step { sec: t.sec, force, wide_metres: 2.0 * r * m, metres_per_second, drags: t.drags, onto: self.underfoot(t.x, t.y, r) });
        }
        for (x, y, steps) in heard.into_values() {
            let many = steps.len() as f32;
            let loud = steps.iter().map(|s| s.force).fold(0.0, f32::max);
            v.push(Voice { stem: LIMBS, x: x / many, y: y / many, loud, kind: Kind::Steps { steps } });
        }
    }

    fn underfoot(&self, x: f32, y: f32, r: f32) -> Underfoot {
        let g = self.g;
        let from = spot(x, y);
        if g.cell[from] == Cell::Water { return Underfoot::Water; }
        let below = (0..(r + 3.0) as usize).map(|d| from + d * W).take_while(|i| *i < N).find(|i| g.solid(*i)).unwrap_or(from);
        if g.film[below] > 0.12 { Underfoot::Leaves } else if g.cell[below] == Cell::Loose { Underfoot::Loose } else { Underfoot::Rock { hard: g.hard[below] } }
    }

    fn step(&self, s: &Step, o: &mut [f32], rng: &mut Rng) {
        let thud = (95.0 * (s.wide_metres / 0.10).powf(-0.45)).clamp(30.0, 420.0);
        let press = (0.5 * s.wide_metres / s.metres_per_second.max(0.05)).clamp(0.02, if s.drags { 0.5 } else { 0.22 });
        let (grains, grain_hz, grain_dies, body) = match s.onto {
            Underfoot::Water => (0.0, 0.0, 0.0, 0.35),
            Underfoot::Leaves => (26.0, 2600.0, 0.0030, 0.55),
            Underfoot::Loose => (34.0, 900.0, 0.0040, 0.80),
            Underfoot::Rock { hard } => (9.0, 1500.0 + 2400.0 * hard, 0.0015 + 0.002 * hard, 0.9),
        };
        if !s.drags {
            ring(o, s.sec, body * s.force * (thud / 95.0).min(1.0), thud, (2.2 / thud).min(0.06), 0.30, -0.15, rng);
            ring(o, s.sec, 0.45 * body * s.force, 3.2 * thud, 1.5 / thud, 0.6, 0.0, rng);
        }
        for _ in 0..(grains * (0.5 + s.wide_metres.sqrt()).min(3.0)) as usize {
            let late = if s.drags { rng.unit() } else { rng.unit().sq() };
            ring(o, s.sec + press * late, 0.40 * s.force * rng.unit().sq(), grain_hz * (0.5 + 1.2 * rng.unit()), grain_dies * (0.5 + rng.unit()), 0.9, 0.0, rng);
        }
        if s.onto == Underfoot::Water {
            for _ in 0..8 { bubble(o, s.sec + 0.02 + press * rng.unit(), 0.6 * s.force * rng.unit(), (0.04 * s.wide_metres * (0.3 + rng.unit())).clamp(0.0015, 0.02), 0.2, rng); }
        }
    }

    fn grit(&self, v: &mut Vec<Voice>) {
        let g = self.g;
        let mut best: BTreeMap<(usize, usize), (f32, usize)> = BTreeMap::new();
        for i in 6 * W..N - 6 * W {
            if !g.solid(i) || i % W < 3 || i % W > W - 4 { continue; }
            let hangs = (1..4).all(|d| g.cell[i + d * W] == Cell::Air) || [i - 1, i + 1].iter().any(|n| (0..5).all(|d| g.cell[n + d * W] == Cell::Air));
            if !hangs { continue; }
            let give = g.worked[i] * 1.5 + if g.cell[i] == Cell::Loose { 0.35 } else { 0.0 } + if g.k[i] > 0.03 { 0.20 } else { 0.0 } + 0.25 * g.matter(i).creep;
            let b = best.entry((i % W / 36, i / W / 36)).or_insert((0.0, i));
            let give = give * (0.4 + hash(g.seed ^ 0x617, i as i64, 1));
            if give > b.0 { *b = (give, i); }
        }
        for (give, i) in best.into_values().filter(|b| b.0 > 0.1) {
            v.push(Voice { stem: GRIT, x: (i % W) as f32, y: (i / W) as f32, loud: 0.07 * give.min(1.5), kind: Kind::Grit { hard: g.hard[i], every: 7.0 / give.min(1.5), many: 3.0 + 26.0 * give.min(1.5) * hash(g.seed ^ 0x618, i as i64, 0) } });
        }
    }

    pub fn place(&self, v: &[Voice], like: Option<usize>) -> (f32, f32) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let mut best = (-1.0f32, (W as f32 * 0.5, H as f32 * 0.3));
        for y in (14..H - 14).step_by(9) { for x in (24..W - 24).step_by(9) {
            let i = at(x, y);
            if g.cell[i] != Cell::Air || [i - 6, i + 6, i - 6 * W, i + 6 * W].iter().any(|n| g.cell[*n] != Cell::Air) { continue; }
            if !(8..56).any(|d| i + d * W < N && g.cell[i + d * W] != Cell::Air) { continue; }
            let mut got = [0.0f32; STEMS.len()];
            for o in v {
                let j = spot(o.x, o.y);
                let wall = if g.under[j] == g.under[i] { 1.0 } else { 0.12 };
                got[o.stem] += (o.loud * wall / (1.0 + (o.x - x as f32).hypot(o.y - y as f32) * m)).sq();
            }
            let score = match like { Some(k) => got[k].sqrt(), None => got.iter().map(|s| (s.sqrt() * 12.0).min(1.0).sqrt()).sum() };
            if score > best.0 { best = (score, (x as f32 + 0.5, y as f32 + 0.5)); }
        } }
        best.1
    }

    fn air(&self, seed: u64, x: f32, open: f32) -> impl FnMut(f32) -> f32 + '_ {
        let (mut slow, mut quick) = (Wander::new(seed ^ 0xA1, 1.3), Wander::new(seed ^ 0xA2, 6.0));
        let steady = SHARE_OF_WIND_HEARD_AS_STEADY * 0.5 * self.wind.force;
        move |sec| (steady + (1.0 - SHARE_OF_WIND_HEARD_AS_STEADY) * self.wind.at(x, sec)) * open * (1.0 + 0.26 * slow.next() + 0.15 * quick.next()).max(0.05)
    }

    fn gust(&self, seed: u64, x: f32, open: f32, share_steady: f32) -> impl FnMut(f32) -> f32 + '_ {
        let mut drift = Wander::new(seed ^ 0xA1, 0.7);
        let steady = share_steady * 0.5 * self.wind.force;
        move |sec| (steady + (1.0 - share_steady) * self.wind.at(x, sec)) * open * (1.0 + 0.10 * drift.next()).max(0.05)
    }

    fn strength_beside_a_fresh_breeze(&self, narrower: f32) -> f32 {
        self.wind.force.powf(LOUDNESS_GROWS_WITH_WIND_SPEED_TO_THE + EACH_NARROWER_EDGE_NEEDS_MORE_WIND_BY * narrower)
    }

    fn play(&self, v: &Voice, seed: u64, secs: f32, o: &mut [f32]) {
        let mut rng = Rng::new(seed);
        match v.kind.clone() {
            Kind::Edge { rough, open } => {
                let wide = 0.0095 - 0.0050 * rough.min(1.0);
                for (k, up, level, q) in [(0u64, 1.0, 0.085, 3.0), (1, 2.3, 0.110, 9.0), (2, 4.1, 0.075, 14.0), (3, 7.3, 0.026, 20.0)] {
                    let (mut heard, mut felt) = (self.gust(seed, v.x, open, SHARE_OF_WIND_HEARD_AS_STEADY), self.gust(seed, v.x, open, SHARE_OF_WIND_PITCH_THAT_HOLDS_STILL));
                    let level = level * self.strength_beside_a_fresh_breeze(k as f32);
                    howl(o, seed ^ 0xE0 ^ k, q, |s| (level * rough.sqrt() * heard(s).powf(1.1).min(2.0), up * (60.0 + 0.2 * FRESH_BREEZE_METRES_PER_SECOND * felt(s) / wide)));
                }
            }
            Kind::Leaf { mass, long, dry, open, speeds } => {
                let shaken = |sec: f32| speed_at(&speeds, sec) / LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND;
                let hz = 3600.0 * (long / 0.03).powf(-0.52);
                let level = 0.045 * mass.sqrt();
                let lag = 1.0 - (-(SAMPLES_PER_LOOK as f32) / RATE as f32 / (0.05 + 0.9 * long.sqrt() * 0.4)).exp();
                for (k, up, part, q) in [(0u64, 1.0, 0.75, 0.9), (1, 2.2, 0.20, 0.8), (2, 0.40, 0.30, 0.8)] {
                    let (mut air, mut held) = (self.air(seed ^ k << 8, v.x, open), 0.0f32);
                    let (mut stir, mut lull) = (Wander::new(seed ^ 0x5E ^ k, 8.0), Wander::new(seed ^ 0x5F, 1.1));
                    shaped(o, seed ^ 0x1E ^ k, Part::Mid, q, |s| {
                        held += (air(s) - held) * lag;
                        let blown = SHARE_OF_LEAF_SOUND_WITH_NO_BRANCH_MOVING * held + shaken(s);
                        let u = blown.sq() / (1.0 + 0.35 * blown) * (0.16 * stir.next() + 0.08 * lull.next()).exp();
                        (SHARE_OF_LEAF_SOUND_THAT_IS_SMOOTH * part * level * u, up * hz * (0.75 + 0.35 * held.min(1.6)))
                    });
                }
                let most = (90.0 * mass.sqrt() * (0.25 + dry)).min(500.0);
                let mut t = wait(&mut rng, most);
                while t < secs {
                    let u = (SHARE_OF_LEAF_SOUND_WITH_NO_BRANCH_MOVING * self.wind.at(v.x, t) * open + shaken(t)).sq().min(2.2) / 2.2;
                    if rng.unit() < u {
                        let near = rng.unit().cube();
                        ring(o, t, level * (0.2 + 2.6 * near) * (0.5 + u), hz * (0.45 + 1.9 * rng.unit()), 0.0012 + 0.011 * rng.unit().sq() * (long / 0.03).sqrt().min(3.0), 0.85, 0.0, &mut rng);
                    }
                    t += wait(&mut rng, most);
                }
            }
            Kind::Stalk { thick, run, open } => {
                let mut air = self.air(seed, v.x, open);
                let strength = self.strength_beside_a_fresh_breeze(0.0);
                shaped(o, seed ^ 0x57, Part::Mid, 2.2, |s| { let u = air(s); (0.030 * strength * run.min(60.0).sqrt() * u.powf(1.2).min(2.0), 0.2 * FRESH_BREEZE_METRES_PER_SECOND * u / thick.max(0.002)) });
            }
            Kind::Mouth { hz, wide, open, sharp } => {
                for (k, f) in hz.into_iter().enumerate().filter(|(_, f)| (48.0..3800.0).contains(f)) {
                    let mut air = self.air(seed ^ (k as u64) << 8, v.x, open);
                    let mut drift = Wander::new(seed ^ 0x40 ^ k as u64, 0.5);
                    let level = 0.24 * self.strength_beside_a_fresh_breeze(0.0) * wide.min(1.5).powf(0.4) / (1.0 + 1.1 * k as f32);
                    shaped(o, seed ^ 0x41 ^ k as u64, Part::Mid, sharp, |s| { let u = air(s); (level * (u - 0.25 * open).max(0.0).powf(1.6).min(3.0), f * (1.0 + 0.03 * drift.next() + 0.05 * u)) });
                }
            }
            Kind::Wave { high, every, steep, loose, shore } => self.wave(v, seed, secs, o, [high, every, steep], loose, shore),
            Kind::Fall { drop, flow, pool } => {
                let mut swell = Wander::new(seed ^ 0xFA, 2.4);
                let mut slow = Wander::new(seed ^ 0xFB, 0.45);
                let speed = (2.0 * 9.81 * self.g.land.gravity() * drop).sqrt();
                let force = 0.05 * flow * (0.3 + drop).sqrt();
                let hiss = SHARE_OF_A_TRICKLE_THAT_HISSES * force;
                shaped(o, seed ^ 0xF0, Part::Mid, 0.5, |_| ((hiss * (0.5 + 0.22 * swell.next()).max(0.05)), 1700.0 + 260.0 * speed + 500.0 * slow.next()));
                let mut roll = Wander::new(seed ^ 0xFC, 5.0);
                shaped(o, seed ^ 0xF1, Part::Mid, 0.6, |_| (hiss * 0.55 * (0.8 + 0.3 * roll.next()).max(0.0), (620.0 / (0.6 + drop)).clamp(140.0, 800.0)));
                let rate = (40.0 + 260.0 * flow) * if pool { 1.0 } else { 0.55 };
                let (mut t, mut burst) = (0.0, 1.0f32);
                while t < secs {
                    if rng.unit() < 0.02 { burst = 0.25 + 1.6 * rng.unit(); }
                    t += wait(&mut rng, rate * burst);
                    let r = 0.00045 * (1.0 - 0.995 * rng.unit()).powf(-0.62).min(if pool { 14.0 } else { 7.0 }) * (0.7 + 0.5 * flow);
                    let level = force * 1.5 * (r / 0.001).powf(0.8).min(5.0) * rng.unit().sq();
                    bubble(o, t, level, r, 0.03 + 0.12 * rng.unit().sq(), &mut rng);
                }
            }
            Kind::Drip { every, seen_landing_first, drop, pool, hard, bead } => {
                let hit = (0.30 * drop.min(4.0).sqrt() * (bead / 0.002)).min(0.8);
                let mut t = seen_landing_first.unwrap_or(every * rng.unit());
                while t < secs {
                    let k = hit * (0.55 + 0.6 * rng.unit());
                    if pool {
                        ring(o, t, 0.25 * k, 4200.0 + 2500.0 * rng.unit(), 0.0009, 0.8, 0.0, &mut rng);
                        let mut late = t + 0.006 + 0.016 * rng.unit();
                        for n in 0..2 { if rng.unit() < [0.85, 0.3][n] {
                            let r = bead * (0.75 + 0.75 * rng.unit()) * if n == 0 { 1.0 } else { 0.6 };
                            bubble(o, late, k * 0.9, r, 0.05 + 0.10 * rng.unit(), &mut rng);
                            late += 0.012 + 0.05 * rng.unit();
                        } }
                    } else {
                        ring(o, t, 0.5 * k, (900.0 + 2300.0 * hard) * (0.8 + 0.4 * rng.unit()), 0.0016 + 0.002 * hard, 0.7, 0.0, &mut rng);
                        for _ in 0..(3.0 + 6.0 * rng.unit()) as usize { ring(o, t + 0.004 + 0.045 * rng.unit().sq(), 0.11 * k * rng.unit(), 2400.0 + 5200.0 * rng.unit(), 0.0009 + 0.002 * rng.unit(), 0.75, 0.0, &mut rng); }
                    }
                    t += every * if seen_landing_first.is_some() { 1.0 } else { (0.86 + 0.28 * rng.unit()) * if rng.unit() < 0.07 { 1.0 + rng.unit() } else { 1.0 } };
                }
            }
            Kind::Pump { hz, wide, phase } => {
                let mut t = ((0.25 - phase / TAU).rem_euclid(1.0)) / hz;
                let tone = (46.0 * (wide / 0.12).powf(-0.40)).clamp(32.0, 190.0);
                while t < secs {
                    let (k, late) = (v.loud * (0.85 + 0.3 * rng.unit()), (0.30 / hz).min(0.34));
                    for (at, level, up) in [(t, 1.0, 1.0), (t + late, 0.55, 1.35)] {
                        ring(o, at, k * level, tone * up, 2.6 / tone, 0.12, -0.10, &mut rng);
                        ring(o, at + 0.004, 0.30 * k * level, tone * up * 3.1, 1.6 / tone, 0.85, 0.0, &mut rng);
                    }
                    for squeezed in 0..3 {
                        let r = (wide * (0.035 + 0.05 * rng.unit())).clamp(0.0022, 0.012);
                        bubble(o, t + 0.03 + 0.045 * squeezed as f32 + 0.02 * rng.unit(), 0.5 * k * (0.5 + 0.5 * rng.unit()), r, 0.16, &mut rng);
                    }
                    t += 1.0 / hz;
                }
            }
            Kind::Steps { steps } => for s in &steps { self.step(s, o, &mut rng); },
            Kind::Rub { s, loose, speeds } => {
                const MOST_GRAINS_PER_SECOND: f32 = 160.0;
                const SPEED_OF_A_FULL_RUB_METRES_PER_SECOND: f32 = 0.25;
                let mut t = wait(&mut rng, MOST_GRAINS_PER_SECOND);
                while t < secs {
                    let u = (speed_at(&speeds, t) / SPEED_OF_A_FULL_RUB_METRES_PER_SECOND).min(1.5);
                    if rng.unit() < u { ring(o, t, v.loud * u * rng.unit().sq(), if loose { 700.0 } else { 1700.0 } * s.powf(-0.3) * (0.5 + 1.5 * rng.unit()), 0.003 + 0.010 * rng.unit().sq(), 0.95, 0.0, &mut rng); }
                    t += wait(&mut rng, MOST_GRAINS_PER_SECOND);
                }
            }
            Kind::Creak { load, thick, tall } => {
                let base = (215.0 * (thick / 0.10).powf(-0.45)).clamp(70.0, 900.0);
                let (mut t, mut wound, mut give) = (0.0f32, 0.0f32, 0.4 + 0.9 * rng.unit());
                while t < secs {
                    let bend = (self.wind.push(v.x, t + 0.05) - self.wind.push(v.x, t)).abs();
                    wound += bend * load * 1.6;
                    t += 0.05;
                    if wound < give { continue; }
                    let long = 0.12 + 0.55 * rng.unit() * tall.min(6.0).sqrt() * 0.5;
                    let (mut s, k) = (0.0, v.loud * (0.35 + 0.8 * rng.unit()));
                    let (first, last) = (22.0 + 60.0 * rng.unit(), 22.0 + 60.0 * rng.unit());
                    while s < long {
                        let p = s / long;
                        let e = k * (p * (1.0 - p) * 4.0).sqrt() * (0.35 + 0.65 * rng.unit());
                        for (up, part) in [(1.0, 1.0), (2.32, 0.55), (4.1, 0.30), (6.7, 0.14)] { ring(o, t + s, e * part, base * up * (0.96 + 0.08 * rng.unit()), 0.020 / up.sqrt(), 0.25, 0.0, &mut rng); }
                        s += (0.55 + 0.9 * rng.unit()) / (first + (last - first) * p);
                    }
                    t += long;
                    (wound, give) = (0.0, 0.5 + 1.8 * rng.unit());
                }
            }
            Kind::Grit { hard, every, many } => {
                let mut t = wait(&mut rng, 1.0 / every);
                while t < secs {
                    let long = 0.08 + 0.9 * rng.unit().sq();
                    for _ in 0..(1.0 + many * rng.unit().sq()) as usize {
                        let far = rng.unit();
                        ring(o, t + long * far, v.loud * (1.2 - far) * (0.15 + 2.2 * rng.unit().cube()), (1000.0 + 3300.0 * hard) * (0.4 + 1.3 * rng.unit()), 0.0010 + 0.0040 * rng.unit().sq(), 0.75, 0.0, &mut rng);
                    }
                    t += wait(&mut rng, 1.0 / every);
                }
            }
            Kind::Wing { .. } => {}
            Kind::Rain { onto, rain, wide_metres } => {
                let (hz, spread, near_share, dies_seconds) = match onto {
                    Onto::Pool => (5200.0, 0.5, 0.8, 0.0),
                    Onto::Stone { hard } => (2300.0 + 2600.0 * hard, 0.6, 0.7, 0.0012 + 0.0016 * hard),
                    Onto::Soil => (950.0, 0.6, 0.45, 0.0022),
                    Onto::Leaf { long_metres } => ((1500.0 * (long_metres / 0.05).powf(-0.45)).clamp(260.0, 4200.0), 0.8, 1.0, 0.0035),
                };
                let force = rain.loud(wide_metres);
                let (mut gust, mut sheet) = (self.air(seed ^ 0x3A, v.x, 1.0), Wander::new(seed ^ 0x3B, 0.35));
                shaped(o, seed ^ 0x3C, Part::Mid, spread, |s| { let k = (0.75 + 0.25 * sheet.next() + 0.15 * gust(s)).max(0.1); (0.55 * force * k, hz * (0.9 + 0.1 * k)) });
                shaped(o, seed ^ 0x3D, Part::Mid, 0.5, |_| (0.16 * force, 2.4 * hz));
                let heard_apart = (rain.drops_per_square_metre_second * wide_metres * 0.6).min(420.0);
                let mut t = wait(&mut rng, heard_apart);
                while t < secs {
                    let size = 0.45 + 1.1 * rng.unit() + 0.9 * rng.unit().cube();
                    let level = near_share * 0.06 * rain.strike() * size.powf(1.5) * (0.1 + 1.5 * rng.unit().cube());
                    if matches!(onto, Onto::Pool) {
                        ring(o, t, 0.5 * level, 5200.0 + 5200.0 * rng.unit(), 0.0007, 0.85, 0.0, &mut rng);
                        if rng.unit() < 0.45 { bubble(o, t + 0.004 + 0.012 * rng.unit(), 0.8 * level, 0.00032 * rain.drop_millimetres * size.powf(1.6), 0.04 + 0.1 * rng.unit(), &mut rng); }
                    } else {
                        ring(o, t, level, hz * (0.6 + 0.9 * rng.unit()) / size.sqrt(), dies_seconds * (0.7 + 0.6 * rng.unit()), 0.72, 0.0, &mut rng);
                    }
                    t += wait(&mut rng, heard_apart);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn wave(&self, v: &Voice, seed: u64, secs: f32, o: &mut [f32], [high, every, steep]: [f32; 3], loose: bool, shore: bool) {
        let mut rng = Rng::new(seed ^ 0x5EA);
        let long = (0.42 * every).clamp(0.16, 2.6);
        let mut sets = Wander::new(seed ^ 0x5EB, 0.06);
        let mut come: Vec<(f32, f32, f32)> = vec![];
        let mut t = -3.0 * every * rng.unit() - 2.0;
        while t < secs + every {
            for _ in 0..every.ceil() as usize * 8 { sets.next(); }
            let h = (0.62 + 0.30 * sets.next() + 0.45 * (rng.unit() - 0.35)).clamp(0.08, 1.7);
            for _ in 0..3 { come.push((t + long * 1.1 * (rng.unit() - 0.5), h * (0.35 + 0.65 * rng.unit()), 0.7 + 0.7 * rng.unit())); }
            t += every * (0.62 + 0.76 * rng.unit());
        }
        come.sort_by(|a, b| a.0.total_cmp(&b.0));
        let shape = |x: f32, rise: f32, fall: f32| if x <= 0.0 { 0.0 } else { (1.0 - (-x / rise).exp()).sq() * (-x / fall).exp() };
        let sum = |s: f32, start: f32, rise: f32, fall: f32| -> f32 {
            come.iter().take_while(|c| c.0 + start * long < s).map(|c| c.1 * shape(s - c.0 - start * long, rise * long * c.2, fall * long * c.2)).sum()
        };
        let (loud, small) = (v.loud, (high / 0.4).powf(-0.22).clamp(0.8, 3.0));
        let far = if shore { 1.0 } else { 0.4 };
        let slap = 0.5 + 0.5 * steep;
        shaped(o, seed ^ 1, Part::Low, 0.7, |s| (loud * 0.42 * slap * sum(s, -0.9, 0.55, 0.60), 105.0 * small));
        shaped(o, seed ^ 2, Part::Mid, 0.55, |s| { let b = sum(s, 0.0, 0.13 + 0.12 * (1.0 - steep), 0.42); (loud * 0.55 * slap * b, (330.0 + 520.0 * b.min(1.6)) * small) });
        shaped(o, seed ^ 3, Part::Mid, 0.5, |s| { let b = sum(s, 0.08, 0.20, 0.75); (loud * 0.42 * far * b, (1250.0 + 700.0 * b.min(1.6)) * small.sqrt()) });
        let run = 0.9 + 1.5 * (1.0 - steep);
        let mut fizz = Wander::new(seed ^ 0x5EC, 9.0);
        shaped(o, seed ^ 4, Part::Mid, 0.5, |s| { let b = sum(s, 0.25, 0.45, run); (loud * 0.20 * far * b * (1.0 + 0.22 * fizz.next()), 5200.0 - 1500.0 * b.min(1.5)) });
        if shore && loose { shaped(o, seed ^ 5, Part::Mid, 0.8, |s| (loud * 0.16 * sum(s, 1.3, 0.8, 0.8), 2300.0)); }
        let mut air = Rng::new(seed ^ 6);
        for c in &come {
            let n = (60.0 * c.1 * high.powf(0.25) * far * (0.5 + long)) as usize;
            for _ in 0..n {
                let late = long * c.2 * (0.15 - 0.9 * (1.0 - air.unit()).max(1e-4).ln());
                let r = (0.0011 * (1.0 - 0.99 * air.unit()).powf(-0.6)).min(0.004 + 0.02 * high);
                bubble(o, c.0 + late, loud * 0.22 * c.1 * (r / 0.003).min(1.6) * air.unit().sq(), r, 0.12 * air.unit(), &mut air);
            }
        }
    }

    fn wing(&self, ear: &Ear, who: usize, seed: u64, track: &[crate::fly::Seen], dry: &mut [[f32; 2]], wet: &mut [f32]) {
        let mut rng = Rng::new(seed);
        let (m, s) = (ear.m, self.flock.flyers[who].s);
        let beat = wingbeat(s, m);
        let loud = wing_level(s, m);
        let parts: Vec<f32> = (1..=9).map(|k| if beat * k as f32 > 9000.0 { 0.0 } else { (0.35 + 0.65 * rng.unit()) * [0.8, 1.0, 0.55, 0.42, 0.24, 0.17, 0.11, 0.07, 0.05][k - 1] }).collect();
        let own = 1.0 + 0.10 * (rng.unit() - 0.5);
        let mut stray = Wander::new(seed ^ 0xB1, 1.6);
        let mut shake = Wander::new(seed ^ 0xB2, 14.0);
        let mut deep = Wander::new(seed ^ 0xB3, 5.0);
        let (mut puff, mut air, mut soft) = (Filter::default(), Rng::new(seed ^ 0xB4), [0.0f32; 4]);
        let c = 1.0 - (-TAU * 9.0 * SAMPLES_PER_LOOK as f32 / RATE as f32).exp();
        let (mut now, mut hard): (Option<[f32; 5]>, f32) = (None, 0.0);
        let (mut phase, mut dull) = (rng.unit(), [0.0f32; 2]);
        let hiss = lean((beat * 11.0).clamp(500.0, 7000.0));
        let tone = (beat / 70.0).powf(1.2).min(1.0);
        for (b, from) in (0..dry.len()).step_by(SAMPLES_PER_LOOK).enumerate() {
            let p = &track[b.min(track.len() - 1)];
            let h: Heard = ear.hear(p.x, p.y);
            let d = (p.x - ear.x).hypot(p.y - ear.y).max(4.0);
            let toward = -((p.x - ear.x) * p.vx + (p.y - ear.y) * p.vy) / d * m;
            let was = &track[b.saturating_sub(1).min(track.len() - 1)];
            let turn = (p.vx - was.vx).hypot(p.vy - was.vy) * m * RATE as f32 / SAMPLES_PER_LOOK as f32;
            hard += ((turn / 5.0).min(1.5) - hard) * c;
            let work = 0.95 + 0.12 * hard + 0.13 * (-p.vy * m).clamp(-1.0, 1.0) + 0.10 * (p.vx.hypot(p.vy) * m).min(2.5);
            let aim = [h.gain * p.up * (1.0 + h.far) / (SOURCE_WIDTH_METRES[WINGS] + h.far), h.side, h.cut, h.room * p.up];
            if now.is_none() { soft = aim; }
            for k in 0..4 { soft[k] += (aim[k] - soft[k]) * c; }
            let hz = beat * own * work * (0.75 + 0.25 * p.up) * (1.0 + toward / 343.0) * (1.0 + 0.030 * stray.next() + 0.008 * shake.next());
            let next = [soft[0] * loud * (1.0 + 0.16 * deep.next()).max(0.2), soft[1], soft[2], soft[3] * loud, hz];
            let was = now.unwrap_or(next);
            now = Some(next);
            if was[0].max(next[0]).max(was[3]).max(next[3]) < 2e-6 { continue; }
            let pole = 1.0 - (-TAU * next[2] / RATE as f32).exp();
            let ((l0, r0), (l1, r1)) = (sides(was[1]), sides(next[1]));
            for i in 0..SAMPLES_PER_LOOK.min(dry.len() - from) {
                let t = i as f32 / SAMPLES_PER_LOOK as f32;
                let mix = |a: f32, b: f32| a + (b - a) * t;
                phase = (phase + mix(was[4], next[4]) / RATE as f32).fract();
                let a = TAU * phase;
                let mut v = 0.0;
                for (k, p) in parts.iter().enumerate() { if *p > 0.0 { v += p * (a * (k + 1) as f32 + k as f32 * 1.7).sin(); } }
                let stroke = (0.5 + 0.5 * a.sin()).sq();
                let breath = puff.run(air.unit() * 2.0 - 1.0, hiss, 1.4).1;
                let v = 0.55 * tone * v + breath * (0.10 + 2.85 * (1.0 - tone)) * (0.25 + stroke);
                dull[0] += (v - dull[0]) * pole;
                dull[1] += (dull[0] - dull[1]) * pole;
                let v = dull[1];
                let gain = mix(was[0], next[0]);
                dry[from + i][0] += v * gain * mix(l0, l1);
                dry[from + i][1] += v * gain * mix(r0, r1);
                wet[from + i] += v * mix(was[3], next[3]);
            }
        }
    }

    pub fn choose(&self, ear: &Ear, v: &[Voice]) -> Vec<(Voice, Heard)> {
        let mut near: Vec<(Voice, Heard)> = v.iter().map(|v| { let mut h = ear.hear(v.x, v.y); h.gain *= (1.0 + h.far) / (SOURCE_WIDTH_METRES[v.stem] + h.far); (v.clone(), h) }).collect();
        let worth = |p: &(Voice, Heard)| p.0.loud * (p.1.gain + 0.3 * p.1.room * ear.room.back) * (p.1.cut / 2500.0).min(1.0);
        near.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        let mut left = MOST_VOICES_PER_STEM;
        near.retain(|p| { let ok = left[p.0.stem] > 0 && worth(p) > 2e-6; if ok { left[p.0.stem] -= 1; } ok });
        near.sort_by_key(|p| p.0.stem);
        near
    }

    pub fn takes(&self, ear: &Ear, near: &[(Voice, Heard)], secs: f32) -> Vec<Take> {
        let n = (secs * RATE as f32) as usize;
        let mut stems: Vec<Take> = STEMS.iter().map(|_| Take { dry: vec![[0.0; 2]; n], wet: vec![0.0; n] }).collect();
        let seen: Vec<Vec<crate::fly::Seen>> = if near.iter().any(|p| p.0.stem == WINGS) { (0..n / SAMPLES_PER_LOOK + 1).map(|b| self.flight.at((b * SAMPLES_PER_LOOK) as f32 / RATE as f32)).collect() } else { vec![] };
        let one = |p: &(Voice, Heard)| {
            let (v, h) = p;
            let seed = crate::rng::mix(self.g.seed ^ (v.stem as u64) << 40 ^ (v.x * 8.0) as u64 ^ ((v.y * 8.0) as u64) << 20);
            let (mut dry, mut wet) = (vec![[0.0f32; 2]; n], vec![0.0f32; n]);
            if let Kind::Wing { who } = v.kind {
                let track: Vec<_> = seen.iter().map(|s| s[who]).collect();
                self.wing(ear, who, seed ^ who as u64, &track, &mut dry, &mut wet);
            } else {
                let mut mono = vec![0.0f32; n];
                self.play(v, seed, secs, &mut mono);
                ear.put(&mut mono, h, &mut dry, &mut wet);
            }
            (v.stem, dry, wet)
        };
        let one = &one;
        for batch in near.chunks(LANES) {
            let done: Vec<_> = std::thread::scope(|t| batch.iter().map(|p| t.spawn(move || one(p))).collect::<Vec<_>>().into_iter().map(|h| h.join().expect("voice")).collect());
            for (k, dry, wet) in done {
                for (a, b) in stems[k].dry.iter_mut().zip(&dry) { a[0] += b[0]; a[1] += b[1]; }
                for (a, b) in stems[k].wet.iter_mut().zip(&wet) { *a += b; }
            }
        }
        stems
    }

    pub fn tell(&self, ear: &Ear, near: &[(Voice, Heard)]) -> String {
        let r = &ear.room;
        let mut o = format!("ear at {:.0},{:.0}; a cell is {:.1} cm; wind {:.2}; place: rings {:.2} s, {:.1} m between walls, {:.0}% shut in", ear.x, ear.y, ear.m * 100.0, self.wind.force, r.ring_seconds, r.free_metres, r.shut * 100.0);
        for (k, name) in STEMS.iter().enumerate() {
            let of: Vec<_> = near.iter().filter(|p| p.0.stem == k).collect();
            let Some((v, h)) = of.first() else { continue };
            let what = match &v.kind {
                Kind::Wing { who } => {
                    let f = &self.flock.flyers[*who];
                    let top = (0..4).max_by(|a, b| { let s = &self.flock.sites[f.home]; (s.gives[*a] * f.taste[*a]).total_cmp(&(s.gives[*b] * f.taste[*b])) }).unwrap_or(0);
                    format!("{:.1} cm long, {:.0} beats a second, there for {}", 35.0 * f.s * ear.m, wingbeat(f.s, ear.m), OFFERS[top])
                }
                k => format!("{k:.3?}"),
            };
            o += &format!("\n    {name}: {} voices, loudest {:.1} m off, cut {:.0} Hz: {what}", of.len(), ((v.x - ear.x).hypot(v.y - ear.y)) * ear.m, h.cut);
        }
        o
    }
}

fn wing_level(s: f32, m: f32) -> f32 { (0.0032 * (s * m / 0.03).powf(1.1)).min(0.019) }

pub fn arrive(ear: &Ear, takes: &[Take], seed: u64) -> Vec<Vec<[f32; 2]>> {
    let clap = ear.room.clap(seed);
    takes.iter().map(|t| {
        let back = [answer(&t.wet, &clap[0]), answer(&t.wet, &clap[1])];
        let mut side = [0, 1].map(|s| t.dry.iter().zip(&back[s]).map(|(d, b)| d[s] + b).collect::<Vec<f32>>());
        side.iter_mut().for_each(|s| thin(s, 28.0));
        side[0].iter().zip(&side[1]).map(|(l, r)| [*l, *r]).collect()
    }).collect()
}

pub fn level(x: &[[f32; 2]]) -> f32 {
    let l = loudness(x);
    if l < 1e-7 { 0.0 } else { (LOUDNESS_A_FRESH_BREEZE_PLACE_IS_PLAYED_AT / l * (l / LOUDNESS_OF_A_FRESH_BREEZE_PLACE).powf(SHARE_OF_QUIET_THAT_STAYS_QUIET)).min(60.0) }
}

pub fn finish(x: &[[f32; 2]], gain: f32) -> Vec<[f32; 2]> {
    let n = x.len();
    let (a, z) = ((RATE * 2 / 5).min(n / 4) as f32, (RATE * 6 / 5).min(n / 3) as f32);
    let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let mut o: Vec<[f32; 2]> = x.iter().enumerate().map(|(i, v)| { let e = gain * ease(i as f32 / a) * ease((n - 1 - i) as f32 / z); [v[0] * e, v[1] * e] }).collect();
    ease_sudden_swells(&mut o);
    hold(&mut o, 0.84);
    o
}

fn ease_sudden_swells(o: &mut [[f32; 2]]) {
    const BLOCK: usize = RATE / 50;
    const BLOCKS_HEARD_AHEAD: usize = 4;
    const LET_GO_PER_BLOCK: f32 = 0.94;
    let loud: Vec<f32> = o.chunks(BLOCK).map(|b| (b.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / (2 * b.len()) as f32).sqrt()).collect();
    if loud.len() < 3 { return; }
    let mut heard = vec![0.0f32; loud.len()];
    let mut held = 0.0f32;
    for k in 0..loud.len() {
        let near = &loud[k.saturating_sub(BLOCKS_HEARD_AHEAD)..(k + BLOCKS_HEARD_AHEAD + 1).min(loud.len())];
        held = (near.iter().map(|v| v * v).sum::<f32>() / near.len() as f32).sqrt().max(held * LET_GO_PER_BLOCK);
        heard[k] = held;
    }
    let mut sorted = heard.clone();
    sorted.sort_by(f32::total_cmp);
    let calm = LOUDER_THAN_USUAL_BEFORE_THE_EAR_EASES * sorted[sorted.len() / 2].max(1e-6);
    let eased: Vec<f32> = heard.iter().map(|h| (calm / h.max(calm)).powf(SHARE_OF_A_SUDDEN_SWELL_EASED)).collect();
    for (i, v) in o.iter_mut().enumerate() {
        let at = (i as f32 / BLOCK as f32 - 0.5).clamp(0.0, (eased.len() - 1) as f32);
        let (k, t) = (at as usize, at.fract());
        let e = eased[k] + (eased[(k + 1).min(eased.len() - 1)] - eased[k]) * t;
        v[0] *= e; v[1] *= e;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{history, land, law};

    fn grown(seed: u64) -> (Ground, Life) {
        let mut r = law::Rates::default();
        let land = land::Land::born(seed);
        land.bend(&mut r);
        let mut g = Ground::make(seed, &r, land, &history::Canvas::make(seed));
        let mut life = Life::seed(&g, seed, 24);
        for _ in 0..240 { life.step(&mut g, &r, seed); }
        (g, life)
    }

    fn hear(g: &Ground, life: &Life, force: Option<f32>, like: usize, spot: Option<(f32, f32)>) -> (Vec<f32>, (f32, f32), Vec<u8>) {
        let mut wind = Wind::of(g, 0.0);
        if let Some(f) = force { wind.force = f; }
        let flock = Flock::settle(g, life, g.seed);
        let flight = flock.fly(g, &wind, g.seed, 3.0, false);
        let motion = if force == Some(0.0) { Motion::default() } else { Motion::of(g, life, &wind, 3.0) };
        let w = World { g, life, flock: &flock, flight: &flight, wind: &wind, motion: &motion };
        let all = w.voices();
        let at = spot.unwrap_or_else(|| w.place(&all, Some(like)));
        let ear = Ear::new(g, at.0, at.1);
        let parts = arrive(&ear, &w.takes(&ear, &w.choose(&ear, &all), 3.0), g.seed);
        let mix: Vec<[f32; 2]> = (0..parts[0].len()).map(|i| parts.iter().fold([0.0; 2], |s, p| [s[0] + p[i][0], s[1] + p[i][1]])).collect();
        (parts.iter().map(|p| crate::tone::loudness(p)).collect(), at, crate::tone::wav(&finish(&mix, level(&mix))))
    }

    #[test]
    fn stopped_wind_and_still_branches_quiet_the_leaves_and_the_same_seed_sounds_the_same() {
        let (g, life) = grown(502);
        let (a, at, x) = hear(&g, &life, None, LEAVES, None);
        let (_, _, y) = hear(&g, &life, None, LEAVES, None);
        assert!(x == y, "one seed gave two sounds");
        let (b, _, _) = hear(&g, &life, Some(0.0), LEAVES, Some(at));
        for k in [BREEZE, LEAVES] { assert!(a[k] > 1e-4 && b[k] < 0.05 * a[k], "{}: windy {} still {}", STEMS[k], a[k], b[k]); }
    }

    fn decibels_apart(loud: f32, quiet: f32) -> f32 { 20.0 * (loud.max(1e-9) / quiet.max(1e-9)).log10() }

    fn mean_loudness(v: &[[f32; 2]]) -> f32 { (v.iter().map(|v| v[0] * v[0]).sum::<f32>() / v.len() as f32).sqrt() }

    #[test]
    fn a_sudden_loud_stretch_is_eased_and_an_even_sound_is_left_alone() {
        let hum = |i: usize| (i as f32 * 0.05).sin();
        let mut sudden: Vec<[f32; 2]> = (0..8 * RATE).map(|i| [hum(i) * if i > 6 * RATE { 0.6 } else { 0.05 }; 2]).collect();
        let mut even: Vec<[f32; 2]> = (0..8 * RATE).map(|i| [hum(i) * 0.05; 2]).collect();
        let before = even.clone();
        ease_sudden_swells(&mut sudden);
        ease_sudden_swells(&mut even);
        let jump = decibels_apart(mean_loudness(&sudden[7 * RATE..]), mean_loudness(&sudden[2 * RATE..4 * RATE]));
        assert!((3.0..11.0).contains(&jump), "{jump} dB");
        assert!(even == before);
    }

    fn breeze_alone(seed: u64, secs: f32, force: Option<f32>) -> (Wind, f32, Vec<f32>) {
        let (g, life) = grown(seed);
        let mut wind = Wind::of(&g, 0.0);
        if let Some(f) = force { wind.force = f; }
        let flock = Flock::settle(&g, &life, seed);
        let flight = flock.fly(&g, &wind, seed, secs, false);
        let motion = Motion::default();
        let w = World { g: &g, life: &life, flock: &flock, flight: &flight, wind: &wind, motion: &motion };
        let v = w.voices().into_iter().filter(|v| v.stem == BREEZE).max_by(|a, b| a.loud.total_cmp(&b.loud)).expect("an open edge");
        let mut sound = vec![0.0f32; (secs * RATE as f32) as usize];
        w.play(&v, 7, secs, &mut sound);
        (wind.clone(), v.x, sound)
    }

    fn root_mean_square(v: &[f32]) -> f32 { (v.iter().map(|v| v * v).sum::<f32>() / v.len() as f32).sqrt() }

    #[test]
    fn a_breeze_does_not_swell_like_surf() {
        for seed in [833, 405] {
            let (_, _, sound) = breeze_alone(seed, 16.0, None);
            let seconds: Vec<f32> = sound.chunks_exact(RATE).map(root_mean_square).collect();
            let (most, least) = (seconds.iter().copied().fold(0.0, f32::max), seconds.iter().copied().fold(f32::MAX, f32::min));
            assert!(most > 0.0 && decibels_apart(most, least) < 12.0, "seed {seed}: {seconds:?}");
        }
    }

    #[test]
    fn a_breeze_rises_in_pitch_with_the_gust_and_has_no_hiss_like_rain() {
        const HISS_STARTS_HZ: f32 = 3000.0;
        for seed in [833, 405] {
            let (wind, x, sound) = breeze_alone(seed, 16.0, None);
            let half = RATE / 2;
            let crossings: Vec<f32> = sound.chunks_exact(half).map(|s| s.windows(2).filter(|p| p[0] < 0.0 && p[1] >= 0.0).count() as f32).collect();
            let gusts: Vec<f32> = (0..crossings.len()).map(|k| wind.at(x, 0.5 * k as f32 + 0.25)).collect();
            let follows = alike(&crossings, &gusts);
            let mut hiss = sound.clone();
            for _ in 0..3 { thin(&mut hiss, HISS_STARTS_HZ); }
            let below = decibels_apart(root_mean_square(&sound), root_mean_square(&hiss));
            println!("seed {seed}: pitch follows gust {follows:.2}, hiss {below:.0} dB below");
            assert!(follows > 0.6 && below > 34.0, "seed {seed}: pitch follows gust {follows}, hiss {below} dB below");
        }
    }

    #[test]
    fn a_light_wind_is_played_far_more_quietly_than_a_fresh_one() {
        let played = |force: f32| {
            let both: Vec<[f32; 2]> = breeze_alone(833, 4.0, Some(force)).2.iter().map(|v| [*v; 2]).collect();
            mean_loudness(&both) * level(&both)
        };
        let quieter = decibels_apart(played(1.0), played(0.5));
        println!("half the wind is played {quieter:.1} dB quieter");
        assert!(quieter > 7.0, "half the wind is played only {quieter:.1} dB quieter");
    }

    #[test]
    fn a_seep_is_heard_when_its_drop_is_seen_to_land() {
        let (g, _) = grown(405);
        let e = &g.seep.exits[0];
        let d = e.dripping(g.seed, 0, 8.0, 100.0);
        let first = (d.falls - d.lead).rem_euclid(d.wait);
        assert!(((first + d.lead - d.falls) / d.wait).fract().abs() < 1e-3);
        assert!(((8.0 / d.wait).round() - 8.0 / d.wait).abs() < 1e-3);
    }

    fn alike(a: &[f32], b: &[f32]) -> f32 {
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (ma, mb) = (mean(a), mean(b));
        let of = |x: &[f32], mx: f32, y: &[f32], my: f32| x.iter().zip(y).map(|(p, q)| (p - mx) * (q - my)).sum::<f32>();
        of(a, ma, b, mb) / (of(a, ma, a, ma) * of(b, mb, b, mb)).sqrt().max(1e-12)
    }

    fn smooth(v: &[f32], half: usize) -> Vec<f32> { (0..v.len()).map(|i| { let s = &v[i.saturating_sub(half)..(i + half + 1).min(v.len())]; s.iter().sum::<f32>() / s.len() as f32 }).collect() }

    #[derive(Clone)]
    struct Plant { cells_per_second: f32, swell: f32, likeness: f32 }

    fn each_plant_seen_and_heard(seed: u64) -> Vec<Plant> {
        const SECS: f32 = 16.0;
        let (g, life) = grown(seed);
        let wind = Wind::of(&g, SECS);
        let flock = Flock::settle(&g, &life, seed);
        let flight = flock.fly(&g, &wind, seed, SECS, true);
        let motion = Motion::of(&g, &life, &wind, SECS);
        let w = World { g: &g, life: &life, flock: &flock, flight: &flight, wind: &wind, motion: &motion };
        let all = w.voices();
        let at = w.place(&all, Some(LEAVES));
        let ear = Ear::new(&g, at.0, at.1);
        let near: Vec<_> = w.choose(&ear, &all).into_iter().filter(|p| p.0.stem == LEAVES).collect();
        let m = metres_per_cell(&g);
        let step = (RATE as f32 / crate::motion::LOOKS_PER_SECOND) as usize;
        near.iter().filter_map(|p| {
            let Kind::Leaf { speeds, .. } = &p.0.kind else { return None };
            if speeds.is_empty() { return None; }
            let seen = smooth(speeds, 4);
            let alone = arrive(&ear, &w.takes(&ear, std::slice::from_ref(p), SECS), seed);
            let heard = smooth(&alone[LEAVES].chunks(step).map(|c| (c.iter().map(|v| v[0].sq() + v[1].sq()).sum::<f32>() / c.len() as f32).sqrt()).collect::<Vec<_>>(), 4);
            let many = seen.len().min(heard.len()) - 20;
            let speed = seen.iter().sum::<f32>() / seen.len() as f32;
            let swell = (seen.iter().map(|v| (v - speed).sq()).sum::<f32>() / seen.len() as f32).sqrt() / speed.max(1e-9);
            Some(Plant { cells_per_second: speed / m, swell, likeness: alike(&seen[10..many], &heard[10..many]) })
        }).collect()
    }

    #[test]
    fn leaves_are_heard_when_the_branches_are_seen_to_move() {
        const PLAINLY_MOVING_CELLS_PER_SECOND: f32 = 0.3;
        const FEWEST_MOVING_WORLDS: usize = 4;
        let worlds: Vec<Vec<Plant>> = std::thread::scope(|t| [1u64, 2, 4, 6, 11, 14, 17, 20, 28, 405, 422, 473, 482, 521, 541, 562, 709, 811, 833, 837].map(|s| t.spawn(move || each_plant_seen_and_heard(s))).map(|h| h.join().expect("world")).to_vec());
        let plain: Vec<Vec<&Plant>> = worlds.iter().map(|w| w.iter().filter(|p| p.cells_per_second > PLAINLY_MOVING_CELLS_PER_SECOND).collect()).collect();
        let moving = plain.iter().filter(|w| !w.is_empty()).count();
        let mut plants: Vec<&Plant> = plain.into_iter().flatten().collect();
        plants.sort_by(|a, b| a.likeness.total_cmp(&b.likeness));
        let said: Vec<_> = plants.iter().take(12).map(|p| format!("{:.2} cells/s, swells by {:.2}, likeness {:.2}", p.cells_per_second, p.swell, p.likeness)).collect();
        let unlike = plants.iter().filter(|p| p.likeness <= 0.6).count();
        println!("{} plants in {moving} worlds, {unlike} unlike their own sound, middle likeness {:.2}, middle swell {:.2}; worst: {said:?}", plants.len(), plants[plants.len() / 2].likeness, plants[plants.len() / 2].swell);
        assert!(moving >= FEWEST_MOVING_WORLDS && unlike * 20 <= plants.len(), "{unlike} of {} plants do not match their own sound: {said:?}", plants.len());
    }

    #[test]
    fn a_step_is_heard_when_a_moving_foot_is_drawn_coming_to_rest() {
        const FRAME_SECONDS: f32 = 1.0 / 30.0;
        let (mut before, mut after, mut feet) = (0.0f32, 0.0f32, 0);
        for seed in [521, 482, 422, 833] {
            let (g, mut life) = grown(seed);
            life.set_out(&g, seed, 8.0);
            for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
                for t in b.touches(&g, 7.0).iter().filter(|t| !t.drags && t.sec > 4.0 * FRAME_SECONDS) {
                    let drawn = |frames: f32| { let n = &b.stride_at(&g, t.sec + (frames + 0.5) * FRAME_SECONDS).n[t.node as usize]; (n.x, n.y) };
                    let went = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) / b_cells_a_frame(t.cells_per_second);
                    before += went(drawn(-4.0), drawn(-1.0)).min(9.0);
                    after += went(drawn(1.0), drawn(4.0)).min(9.0);
                    feet += 1;
                }
            }
        }
        println!("{feet} footfalls; foot speed over body speed {:.2} before, {:.2} after", before / feet as f32 / 3.0, after / feet as f32 / 3.0);
        assert!(feet > 20 && before > 2.0 * after, "{feet} footfalls, {before} before, {after} after");
    }

    fn b_cells_a_frame(cells_per_second: f32) -> f32 { cells_per_second / 30.0 }

    #[test]
    fn a_heart_is_heard_only_when_its_body_is_drawn_swelling() {
        for seed in [521, 541] {
            let (g, life) = grown(seed);
            let wind = Wind::of(&g, 8.0);
            let looks: Vec<Life> = (0..40).map(|k| life.blown(&g, &wind, k as f32 * 0.2)).collect();
            let (flock, motion) = (Flock::settle(&g, &life, seed), Motion::default());
            let flight = flock.fly(&g, &wind, seed, 8.0, true);
            let w = World { g: &g, life: &life, flock: &flock, flight: &flight, wind: &wind, motion: &motion };
            for v in w.voices().iter().filter(|v| v.stem == PUMPS) {
                let who = life.bodies.iter().position(|b| b.alive && b.throb(&wind).is_some_and(|t| (b.n[t.heart].x, b.n[t.heart].y) == (v.x, v.y))).expect("a body for each heart");
                let swings = (0..life.bodies[who].n.len()).filter(|n| life.bodies[who].n[*n].alive).map(|n| {
                    let wide = looks.iter().map(|l| l.bodies[who].n[n].r);
                    wide.clone().fold(0.0, f32::max) - wide.fold(f32::MAX, f32::min)
                }).fold(0.0, f32::max);
                assert!(swings > 0.8, "seed {seed}: a heart is heard but its body swells {swings} cells");
            }
        }
    }

    #[test]
    fn a_beat_is_heard_each_time_the_pulse_is_drawn_and_on_small_speakers() {
        const SECS: f32 = 12.0;
        let (g, life) = grown(502);
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, SECS, true);
        let w = World { g: &g, life: &life, flock: &flock, flight: &flight, wind: &wind, motion: &motion };
        let (hz, phase) = (1.0, 2.4);
        let v = Voice { stem: PUMPS, x: 0.0, y: 0.0, loud: 0.3, kind: Kind::Pump { hz, wide: 0.08, phase } };
        let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
        w.play(&v, 7, SECS, &mut o);
        let mut high = o.iter().map(|x| [*x; 2]).collect::<Vec<_>>();
        for s in 0..2 { let mut one: Vec<f32> = high.iter().map(|v| v[s]).collect(); thin(&mut one, 300.0); for (h, x) in high.iter_mut().zip(one) { h[s] = x; } }
        let near_beat = |sec: f32| { let widest = (TAU * hz * sec + phase).sin(); widest > 0.0 };
        let (mut on, mut off) = (0.0f32, 0.0f32);
        for (i, x) in high.iter().enumerate() { if near_beat(i as f32 / RATE as f32) { on += x[0].sq(); } else { off += x[0].sq(); } }
        assert!(on > 1.5 * off && on > 0.0, "above 300 Hz: {on} while swollen, {off} while not");
        assert!(crate::tone::loudness(&high) > 0.10 * crate::tone::loudness(&o.iter().map(|x| [*x; 2]).collect::<Vec<_>>()), "nothing left on a small speaker");
    }

    #[test]
    fn branches_near_rock_bend_without_jumping() {
        for seed in [833, 521] {
            let (g, life) = grown(seed);
            let jump = Motion::of(&g, &life, &Wind::of(&g, 8.0), 8.0).sharpest_jump();
            println!("sharpest jump, seed {seed}: {jump:.2} m/s");
            assert!(jump < 0.6, "seed {seed}: a branch jumps at {jump} m/s for one look");
        }
    }

    #[test]
    fn no_water_no_sound_of_water() {
        let (mut g, life) = grown(563);
        let (a, at, _) = hear(&g, &life, None, WAVES, None);
        assert!(a[WAVES] > 1e-4, "no waves to take away: {a:?}");
        for c in g.cell.iter_mut().filter(|c| **c == Cell::Water) { *c = Cell::Air; }
        g.water.iter_mut().for_each(|w| *w = 0.0);
        g.flux.iter_mut().for_each(|w| *w = 0.0);
        g.fall.clear();
        g.seep.exits.clear();
        let (b, _, _) = hear(&g, &life, None, WAVES, Some(at));
        for k in [WAVES, FALLS, DRIPS] { assert!(b[k] == 0.0, "{} without water: {}", STEMS[k], b[k]); }
    }

    #[test]
    fn harder_rain_is_louder_and_snow_falls_silently() {
        let (mut g, life) = grown(563);
        let mut at = None;
        let mut wet = |falls_mm_per_hour: f32, falls_as_snow: f32| {
            g.day = crate::day::Day { falls_mm_per_hour, falls_as_snow, ..Default::default() };
            let (loud, ear, _) = hear(&g, &life, None, RAIN, at);
            at = Some(ear);
            loud[RAIN]
        };
        let (hard, light, snow, dry) = (wet(8.0, 0.0), wet(0.4, 0.0), wet(8.0, 1.0), wet(0.0, 0.0));
        assert!(hard > 1.5 * light && light > 1e-4, "hard {hard} light {light}");
        assert!(snow == 0.0 && dry == 0.0, "snow {snow} dry {dry}");
    }

    #[test]
    fn a_larger_cave_rings_longer_and_a_wall_dulls_what_is_behind_it() {
        let (mut g, _) = grown(405);
        let (x, y) = (W / 2, H / 2);
        let mut cave = |half: usize| {
            for i in 0..N {
                let inside = (i % W).abs_diff(x) < half && (i / W).abs_diff(y) < half / 2;
                g.cell[i] = if inside { Cell::Air } else { Cell::Loose };
                g.under[i] = inside;
            }
            Ear::new(&g, x as f32, y as f32).room.ring_seconds
        };
        let (small, large) = (cave(14), cave(140));
        assert!(large > 2.0 * small, "ring small {small} large {large}");
        let mut wall = |thick: usize| {
            for i in 0..N { g.cell[i] = if i % W >= x + 30 && i % W < x + 30 + thick { Cell::Loose } else { Cell::Air }; g.under[i] = false; }
            Ear::new(&g, x as f32, y as f32).hear(x as f32 + 90.0, y as f32)
        };
        let (free, shut) = (wall(0), wall(30));
        assert!(shut.gain < 0.5 * free.gain && shut.cut < 0.5 * free.cut, "free {free:?} walled {shut:?}");
    }

    #[test]
    fn flyers_need_food_and_the_small_hum_higher_and_none_holds_one_note() {
        let (mut g, mut life) = grown(502);
        let m = metres_per_cell(&g);
        assert!(crate::fly::wingbeat(0.5, m) > 2.0 * crate::fly::wingbeat(2.0, m));
        let (flock, wind) = (Flock::settle(&g, &life, 502), Wind::of(&g, 0.0));
        assert!(flock.flyers.len() > 20);
        let flight = flock.fly(&g, &wind, 502, 8.0, false);
        let speeds: Vec<Vec<f32>> = (0..160).map(|k| flight.at(k as f32 * 0.05).iter().map(|p| p.vx.hypot(p.vy) * m).collect()).collect();
        let lively = (0..flock.flyers.len()).filter(|n| { let v = speeds.iter().map(|s| s[*n]); v.clone().fold(0.0, f32::max) - v.fold(9.0, f32::min) > 0.5 }).count();
        assert!(lively * 2 > flock.flyers.len(), "only {lively} of {} change speed", flock.flyers.len());
        life.bodies.clear();
        g.net.fruits.clear();
        g.fall.clear();
        g.dead.iter_mut().for_each(|d| *d = 0.0);
        assert!(Flock::settle(&g, &life, 502).flyers.is_empty(), "flyers with nothing to live on");
    }

    #[test]
    fn looped_wind_and_flight_end_where_they_began() {
        let (g, life) = grown(502);
        let wind = Wind::of(&g, 8.0);
        for x in [10.0, 500.0, 1000.0] { assert!((wind.at(x, 0.0) - wind.at(x, 8.0)).abs() < 1e-3); }
        let flight = Flock::settle(&g, &life, 502).fly(&g, &wind, 502, 8.0, true);
        let far = flight.at(0.0).iter().zip(&flight.at(8.0)).map(|(a, b)| (a.x - b.x).hypot(a.y - b.y)).fold(0.0, f32::max);
        assert!(far < 1.0, "a flyer jumps {far} cells where the loop starts again");
    }

    #[test]
    fn drawn_flyers_mark_the_picture_only_near_where_they_are_heard() {
        let (g, life) = grown(502);
        let flock = Flock::settle(&g, &life, 502);
        let seen = flock.fly(&g, &Wind::of(&g, 0.0), 502, 1.0, false).at(0.5);
        let lines: Vec<usize> = flock.flyers.iter().map(|f| f.line).collect();
        let (wide, plain) = (W * crate::draw::OUT, [120u8; 3]);
        let mut px = vec![plain; wide * H * crate::draw::OUT];
        crate::draw::flyers(&g, &seen, &lines, &mut px);
        let marked: Vec<usize> = (0..px.len()).filter(|i| px[*i] != plain).collect();
        assert!(marked.len() > seen.len(), "{} pixels for {} flyers", marked.len(), seen.len());
        for i in marked {
            let (x, y) = ((i % wide) as f32 / crate::draw::OUT as f32, (i / wide) as f32 / crate::draw::OUT as f32);
            assert!(seen.iter().any(|p| (p.x - x).hypot(p.y - y) < 2.0 + p.s), "a mark at {x},{y} with no flyer");
        }
    }
}
