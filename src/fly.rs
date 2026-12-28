use crate::body::Life;
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::homeward::{bent_home, there_and_back};
use crate::law::adapt;
use crate::organ::POD;
use crate::rng::Rng;
use crate::wind::{metres_per_cell, Wind};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

pub const OFFERS: [&str; 4] = ["light", "fruit", "running water", "the dead"];
const STEP_SECONDS: f32 = 1.0 / 30.0;
const BIN_CELLS: usize = 24;
const MOST_FLYERS: usize = 260;
const STEPS_BEFORE_START: usize = 90;
const MOST_BENT_OVER_ITS_WAY: f32 = 0.35;
const FASTEST_DASH: f32 = 3.4;
const SHARE_OF_THE_TIME_NEEDED_WHEN_IT_HEADS_BACK: f32 = 0.6;
const SECONDS_TO_LAND_OR_LIFT_OFF: f32 = 0.4;

#[derive(Clone, Debug)]
pub struct Site { pub x: f32, pub y: f32, pub gives: [f32; 4], left: [f32; 4] }

#[derive(Clone, Debug)]
pub struct Flyer {
    pub s: f32,
    pub taste: [f32; 4],
    pub line: usize,
    pub home: usize,
    store: f32,
}

#[derive(Clone)]
pub struct Flock { pub sites: Vec<Site>, pub flyers: Vec<Flyer>, way: Vec<Vec<f32>> }

#[derive(Clone, Copy, Debug, Default)]
pub struct Seen { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub up: f32, pub s: f32 }

pub struct Flight { frames: Vec<Vec<Seen>> }

pub fn wingbeat(s: f32, m: f32) -> f32 { 210.0 * (s * m / 0.03).powf(-0.78) }

impl Flock {
    pub fn settle(g: &Ground, life: &Life, seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xF17);
        let mut f = Flock { way: vec![], sites: Self::offers(g, life), flyers: vec![] };
        if f.sites.is_empty() { return f; }
        let lines = 2 + (rng.unit() * 4.0) as usize;
        f.way = vec![vec![0.0; f.sites.len()]; lines];
        for line in 0..lines {
            let s = 0.34 * 32.0f32.powf(rng.unit() * rng.unit());
            let taste = [0, 1, 2, 3].map(|_| rng.unit().sqrt());
            for _ in 0..(26.0 * s.powf(-0.6)) as usize + 3 {
                let home = (rng.unit() * f.sites.len() as f32) as usize % f.sites.len();
                let own = (0.26 * (rng.unit() + rng.unit() - 1.0)).exp();
                f.flyers.push(Flyer { s: (s * own).clamp(0.34, 11.0), taste, line, home, store: 3.0 });
            }
        }
        for _ in 0..260 { f.season(&mut rng); }
        for b in &mut f.flyers { b.s = (b.s * (0.055 * (b.store - 3.0)).exp()).clamp(0.34, 11.0); }
        f
    }

    fn offers(g: &Ground, life: &Life) -> Vec<Site> {
        let mut bins: BTreeMap<(usize, usize), ([f32; 4], f32, f32, f32)> = BTreeMap::new();
        let mut give = |x: f32, y: f32, k: usize, v: f32| {
            if !(4.0..W as f32 - 4.0).contains(&x) || !(4.0..H as f32 - 4.0).contains(&y) || v <= 0.0 { return; }
            let Some(up) = (0..7).find(|d| y as usize > *d && g.cell[at(x as usize, y as usize - d)] == Cell::Air) else { return };
            let y = y - up as f32;
            let b = bins.entry((x as usize / BIN_CELLS, y as usize / BIN_CELLS)).or_default();
            b.0[k] += v;
            (b.1, b.2, b.3) = (b.1 + v * x, b.2 + v * y, b.3 + v);
        };
        for b in life.bodies.iter().filter(|b| b.alive) { for n in b.n.iter().filter(|n| n.alive && n.air) {
            let i = at((n.x as usize).min(W - 1), (n.y as usize).min(H - 1));
            give(n.x, n.y, 0, b.lit(n) * g.shut[i] * 0.35 * n.s.min(2.0));
            give(n.x, n.y, 1, n.inner.organ[POD] * n.s.min(3.0) * 1.2);
        } }
        for f in &g.net.fruits {
            give(f.x + f.off_wall.0 * f.size * 0.6, f.y + f.off_wall.1 * f.size * 0.6, 0, 0.12 * f.size);
            give(f.x + f.off_wall.0, f.y + f.off_wall.1, 1, 0.05 * f.size);
        }
        for (x, y) in &g.fall { give(*x as f32, *y as f32, 2, 0.05); }
        for i in 4 * W..N - W { if g.cell[i - W] == Cell::Air && g.solid(i) && g.dead[i] > 1.1 { give((i % W) as f32, (i / W - 1) as f32, 3, 0.05 * (g.dead[i] - 1.1)); } }
        bins.into_values().filter(|b| b.3 > 0.10).filter_map(|(gives, x, y, v)| {
            let (x, y) = ((x / v) as i64, (y / v) as i64);
            let (x, y) = (0..12i64).flat_map(|d| [(0, -d), (-d, 0), (d, 0), (0, d)])
                .map(|(dx, dy)| ((x + dx).clamp(4, W as i64 - 5) as usize, (y + dy).clamp(4, H as i64 - 5) as usize))
                .find(|(x, y)| g.cell[at(*x, *y)] == Cell::Air)?;
            Some(Site { x: x as f32 + 0.5, y: y as f32 + 0.5, gives, left: gives })
        }).collect()
    }

    fn season(&mut self, rng: &mut Rng) {
        for s in &mut self.sites { for k in 0..4 { s.left[k] += (s.gives[k] - s.left[k]) * 0.35; } }
        self.way.iter_mut().flatten().for_each(|w| *w = adapt(*w, 0.0, 0.0, 1.0, 0.03));
        let mut young = vec![];
        for f in &mut self.flyers {
            let (hx, hy) = (self.sites[f.home].x, self.sites[f.home].y);
            let range = 60.0 * f.s.sqrt();
            let pull: Vec<f32> = self.sites.iter().zip(&self.way[f.line]).map(|(s, w)| {
                let food: f32 = (0..4).map(|k| s.left[k] * f.taste[k]).sum();
                let d = ((s.x - hx).hypot(s.y - hy) / range).min(20.0);
                (0.05 + w) * food / (1.0 + d * d)
            }).collect();
            let mut roll = rng.unit() * pull.iter().sum::<f32>();
            let to = pull.iter().position(|p| { roll -= p; roll <= 0.0 && *p > 0.0 }).unwrap_or(f.home);
            let need = 0.17 * f.s.powf(0.75);
            let s = &mut self.sites[to];
            let mut ate = 0.0;
            for k in 0..4 { let e = (s.left[k] * f.taste[k] * 0.5).min(2.4 * need - ate).max(0.0); s.left[k] -= e; ate += e; }
            let far = ((s.x - hx).hypot(s.y - hy) / range).min(2.0);
            self.way[f.line][to] = adapt(self.way[f.line][to], ate / need, 0.02, 0.7, 0.0).min(4.0);
            f.store = (f.store + ate / need - 1.0 - 0.3 * far).min(12.0);
            f.home = to;
            if f.store > 7.0 && rng.unit() < 0.16 {
                f.store -= 5.0;
                let mut c = f.clone();
                c.s = (c.s * (0.16 * rng.range(-1.0, 1.0)).exp()).clamp(0.34, 11.0);
                c.taste.iter_mut().for_each(|t| *t = (*t + 0.08 * rng.range(-1.0, 1.0)).clamp(0.0, 1.0));
                c.store = 2.5;
                young.push(c);
            }
        }
        self.flyers.retain(|f| f.store > -4.0 && rng.unit() > 0.012);
        let room = MOST_FLYERS.saturating_sub(self.flyers.len());
        self.flyers.extend(young.into_iter().take(room));
    }

    pub fn fly(&self, g: &Ground, wind: &Wind, seed: u64, secs: f32, closed: bool) -> Flight {
        let m = metres_per_cell(g);
        let count = if closed { (secs / STEP_SECONDS).round().max(1.0) as usize + 1 } else { (secs / STEP_SECONDS) as usize + 3 };
        let mut frames = vec![Vec::with_capacity(self.flyers.len()); count];
        for (n, f) in self.flyers.iter().enumerate() {
            let mut rng = Rng::new(seed ^ 0xF1E ^ (n as u64) << 20);
            let mut home = &self.sites[f.home];
            let mut p = Seen { x: home.x, y: home.y, up: 1.0, s: f.s, ..Default::default() };
            let wide = (7.0 + 9.0 * f.s.sqrt()) * rng.range(0.6, 1.6);
            let top = 0.70 * f.s.sqrt().min(2.2) / m;
            let bold = rng.range(0.10, 0.45);
            let mut dash = 1.0f32;
            let (mut goal, mut turn, mut rest) = ((home.x, home.y), 0.0f32, if rng.unit() < 0.25 { rng.range(0.0, 5.0) } else { 0.0 });
            let mut flown: Vec<Seen> = Vec::with_capacity(count);
            for k in 0..STEPS_BEFORE_START + count {
                let sec = (k as f32 - STEPS_BEFORE_START as f32) * STEP_SECONDS;
                let seconds_left = (STEPS_BEFORE_START + count - k) as f32 * STEP_SECONDS;
                let start = flown.first().copied().filter(|_| closed);
                let far_from = |s: &Seen| (s.x - p.x).hypot(s.y - p.y);
                let heads_back = start.filter(|s| far_from(s) > SHARE_OF_THE_TIME_NEEDED_WHEN_IT_HEADS_BACK * 1.2 * top * seconds_left);
                let lands = start.filter(|s| seconds_left < SECONDS_TO_LAND_OR_LIFT_OFF && far_from(s) < 1.0).map(|s| s.up < 0.5);
                let i = at((p.x as usize).clamp(1, W - 2), (p.y as usize).clamp(1, H - 2));
                let air = wind.at(p.x, sec) * (1.0 - g.shut[i]).max(0.0);
                turn -= STEP_SECONDS;
                if turn <= 0.0 {
                    turn = rng.range(0.15, 1.1) * f.s.powf(0.25);
                    if rng.unit() < 0.02 {
                        let ways = &self.way[f.line];
                        let mut roll = rng.unit() * ways.iter().sum::<f32>();
                        let to = ways.iter().position(|w| { roll -= w; roll <= 0.0 && *w > 0.0 }).map(|s| &self.sites[s]);
                        if let Some(s) = to.filter(|s| (s.x - p.x).hypot(s.y - p.y) < 160.0) { home = s; }
                    }
                    let off = rng.unit() < bold;
                    dash = if off { rng.range(1.6, FASTEST_DASH) } else { rng.range(0.25, 1.1) };
                    if off { turn = rng.range(0.4, 1.8) * f.s.powf(0.25); }
                    let (a, d) = (rng.range(0.0, TAU), wide * if off { rng.range(2.5, 9.0) } else { rng.unit().sqrt() });
                    goal = (home.x + d * a.cos(), home.y + 0.75 * d * a.sin() - 0.25 * wide);
                    let blown = (air * 1.3 / f.s.powf(0.3) - 1.0).clamp(0.0, 1.0);
                    if rest <= 0.0 && rng.unit() < 0.12 + 0.5 * blown { rest = rng.range(0.7, 7.0); }
                }
                rest -= STEP_SECONDS;
                let down = lands.unwrap_or(rest > 0.0 && heads_back.is_none());
                p.up += (if down { 0.0 } else { 1.0 } - p.up) * 0.25;
                let toward = heads_back.map_or(goal, |s| (s.x, s.y));
                let (gx, gy) = (toward.0 - p.x, toward.1 - p.y);
                let l = gx.hypot(gy).max(1.0);
                let v = if down { 0.0 } else if heads_back.is_some() { (l / seconds_left).min(1.2 * top * FASTEST_DASH) } else { 1.2 * top * dash * (l / wide).min(1.0) };
                let want = (gx / l * v + if down { 0.0 } else { 0.25 * air / m }, gy / l * v);
                let quick = (0.16 * f.s.powf(-0.3)).min(0.5);
                let stray = if down { 0.0 } else { 0.10 * top };
                p.vx += (want.0 - p.vx) * quick + stray * rng.range(-1.0, 1.0);
                p.vy += (want.1 - p.vy) * quick + stray * rng.range(-1.0, 1.0);
                let (x, y) = (p.x + p.vx * STEP_SECONDS, p.y + p.vy * STEP_SECONDS);
                let ok = x > 3.0 && y > 3.0 && x < W as f32 - 3.0 && y < H as f32 - 3.0 && g.cell[at(x as usize, y as usize)] == Cell::Air;
                if ok { p.x = x; p.y = y; } else { p.vx *= -0.5; p.vy *= -0.5; turn = 0.0; }
                if k >= STEPS_BEFORE_START { flown.push(p); }
            }
            if closed { end_where_it_began(&mut flown, g); }
            for (frame, seen) in frames.iter_mut().zip(flown) { frame.push(seen); }
        }
        Flight { frames }
    }
}

impl Flight {
    pub fn at(&self, sec: f32) -> Vec<Seen> {
        let step = (sec / STEP_SECONDS).clamp(0.0, self.frames.len() as f32 - 1.01);
        let (k, f) = (step as usize, step.fract());
        self.frames[k].iter().zip(&self.frames[k + 1]).map(|(a, b)| blend(a, b, f)).collect()
    }
}

fn end_where_it_began(flown: &mut [Seen], g: &Ground) {
    let in_air = |(x, y): (f32, f32)| x >= 0.0 && y >= 0.0 && x < W as f32 && y < H as f32 && g.cell[at(x as usize, y as usize)] == Cell::Air;
    let way: Vec<(f32, f32)> = flown.iter().map(|s| (s.x, s.y)).collect();
    let last = flown.len() - 1;
    if let Some(bent) = bent_home(&way, MOST_BENT_OVER_ITS_WAY, in_air) {
        for (seen, spot) in flown.iter_mut().zip(bent) { (seen.x, seen.y) = spot; }
    } else {
        let back: Vec<Seen> = there_and_back(last, 12.0).into_iter().enumerate().map(|(k, step)| {
            let seen = blend(&flown[step as usize], &flown[(step as usize + 1).min(last)], step.fract());
            if 2 * k <= last { seen } else { Seen { vx: -seen.vx, vy: -seen.vy, ..seen } }
        }).collect();
        flown.copy_from_slice(&back);
    }
    flown[last] = flown[0];
}

fn blend(a: &Seen, b: &Seen, t: f32) -> Seen {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Seen { x: m(a.x, b.x), y: m(a.y, b.y), vx: m(a.vx, b.vx), vy: m(a.vy, b.vy), up: m(a.up, b.up), s: a.s }
}
