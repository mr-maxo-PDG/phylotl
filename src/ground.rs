//! Ground: the part of a world's history that is in view, with the soil, seep and light that life needs.
use crate::history::{blur, Canvas, Made, Matter, CW};
use crate::land::Land;
use crate::law::{Powers, adapt, Rates};
use crate::rng::{fbm, hash, noise, Rng};

pub const W: usize = 1080;
pub const H: usize = 630;
pub const N: usize = W * H;
const DAMP_OF_ANY_CAVE_ROCK: f32 = 0.28;
const FOOD_BROUGHT_BY_A_SEEP: f32 = 0.6;
/// Slants the sky is sampled along.
pub const DIRS: [f32; 9] = [-1.3, -0.85, -0.5, -0.2, 0.05, 0.3, 0.6, 1.0, 1.5];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell { Air, Rock, Loose, Drip, Water }

/// A body of an earlier generation, flattened into the bed that buried it: limbs as (x, y, r) pairs from its middle.
#[derive(Clone)]
pub struct Fossil { pub x: f32, pub y: f32, pub tilt: f32, pub limbs: Vec<[f32; 7]> }

#[derive(Clone)]
pub struct Ground {
    pub fossils: Vec<Fossil>,
    pub net: crate::net::Net,
    pub small: crate::small::Small,
    pub seep: crate::seep::Seep,
    pub crawl: crate::crawl::Crawl,
    pub sealed: Option<crate::sealed::Shut>,
    pub time_as_it_is: Vec<f32>,
    pub limbs: Vec<crate::root::Limb>,
    pub dug: Vec<f32>,
    pub land: Land,
    pub day: crate::day::Day,
    pub weathered: [usize; 2],
    pub year: Option<crate::warmth::Year>,
    /// Cells a spring runs over on its way down.
    pub fall: Vec<(usize, usize)>,
    pub kinds: Vec<Matter>,
    /// Where each grain lay in its pile: height through it and way along it.
    pub lay: Vec<f32>,
    pub along: Vec<f32>,
    pub zoom: f32,
    /// The whole canvas, for what is seen far off, and the row its land mostly tops out at.
    pub far: Vec<u8>,
    pub skyline: f32,
    pub liquid: [f32; 3],
    #[cfg(feature = "default_look")]
    pub waters: crate::waters::Waters,
    /// How much of the sky is shut out here, 1 for all of it.
    pub shut: Vec<f32>,
    /// Light coming in over the top of the view, for each slant, and light that crystals give off.
    pub sill: Vec<Vec<f32>>,
    pub gleam: Vec<f32>,
    /// Light that bodies give off.
    pub lamp: Vec<f32>,
    pub seed: u64,
    pub film: Vec<f32>,
    /// Share of the way from the surface (0) down to whole rock (1).
    pub depth: Vec<f32>,
    pub humus: Vec<f32>,
    pub web: Vec<f32>,
    /// Ground a soft body has lately passed through.
    pub worked: Vec<f32>,
    pub cell: Vec<Cell>,
    pub bed: Vec<u16>,
    pub hard: Vec<f32>,
    /// Crack conductance; also what decides whether a root tip fits.
    pub k: Vec<f32>,
    pub flux: Vec<f32>,
    pub under: Vec<bool>,
    pub water: Vec<f32>,
    pub water_cap: Vec<f32>,
    pub dead: Vec<f32>,
    pub dead_cap: Vec<f32>,
    pub light: Vec<f32>,
    pub shade: Vec<f32>,
}

#[inline]
pub fn at(x: usize, y: usize) -> usize { y * W + x }

impl Ground {
    #[inline]
    pub fn solid(&self, i: usize) -> bool { matches!(self.cell[i], Cell::Rock | Cell::Loose | Cell::Drip) }

    /// Ground a tip fits into: loose grains, or rock along a crack.
    #[inline]
    pub fn enter(&self, i: usize) -> bool { self.cell[i] == Cell::Loose || (self.cell[i] == Cell::Rock && self.k[i] > 0.03) }

    /// Where tissue can stand: air, or water.
    #[inline]
    pub fn open(&self, i: usize) -> bool { matches!(self.cell[i], Cell::Air | Cell::Water) }

    #[inline]
    pub fn matter(&self, i: usize) -> &Matter { &self.kinds[self.bed[i].max(1) as usize - 1] }

    pub fn make(seed: u64, r: &Rates, land: Land, c: &Canvas) -> Self {
        let mut rng = Rng::new(seed);
        let (x0, y0) = c.frame(W, H);
        let tops = c.ground_tops();
        let part = |f: &Vec<f32>| (0..N).map(|i| f[(y0 + i / W) * CW + x0 + i % W]).collect::<Vec<f32>>();
        let mut supply: Vec<(f32, usize)> = c.supply.iter().copied().zip(0..).collect();
        supply.sort_by(|a, b| b.0.total_cmp(&a.0));
        // What the world has most of ends up in its water, as far as it dissolves.
        let (tint, n) = (supply[0].1, crate::history::NATURE[supply[0].1]);
        let t = 0.10 + 0.55 * n[1].sqrt() + if (5..8).contains(&tint) { 0.35 } else { 0.0 };
        let liquid = [0, 1, 2].map(|k| [26.0, 62.0, 74.0][k] * (1.0 - t) + n[6 + k] * 0.55 * t);
        let mut g = Ground {
            land, day: Default::default(), weathered: [0, 0], year: None, fossils: vec![], net: Default::default(), small: Default::default(), seep: Default::default(), crawl: Default::default(), sealed: None, time_as_it_is: (0..N).map(|i| c.time_as_it_is((y0 + i / W) * CW + x0 + i % W)).collect(), limbs: vec![], dug: vec![0.0; N], fall: vec![], kinds: c.kinds.clone(), lay: part(&c.lay), along: part(&c.along), zoom: c.zoom,
            far: c.seen_from_afar(), skyline: tops.iter().sum::<usize>() as f32 / CW as f32, liquid,
            #[cfg(feature = "default_look")]
            waters: crate::waters::Waters::clear(liquid),
            shut: vec![0.0; N], sill: vec![], gleam: vec![0.0; N], lamp: vec![0.0; N],
            seed, film: vec![0.0; N], depth: vec![1.0; N], humus: vec![0.0; N], web: vec![0.0; N], worked: vec![0.0; N],
            cell: vec![Cell::Air; N], bed: vec![0; N], hard: vec![0.5; N], k: vec![0.0; N], flux: vec![0.0; N],
            under: vec![false; N], water: vec![0.0; N], water_cap: vec![0.0; N], dead: vec![0.0; N], dead_cap: vec![0.0; N],
            light: vec![0.0; N], shade: vec![0.0; N],
        };
        for i in 0..N { g.bed[i] = c.mat[(y0 + i / W) * CW + x0 + i % W] as u16; if g.bed[i] != 0 { g.cell[i] = Cell::Rock; } }
        g.sky(c, x0, y0);
        for i in 0..N { if g.bed[i] == 0 { g.bed[i] = c.wall[(y0 + i / W) * CW + x0 + i % W] as u16; } }
        g.wall();
        g.cracks(r);
        g.drip(r, &mut rng);
        g.weathered = g.wear(r, c.level.saturating_sub(y0));
        g.soil(r);
        for i in 0..N { if y0 + i / W >= c.level && g.cell[i] == Cell::Air { g.cell[i] = Cell::Water; } }
        g.pools(r.pool as usize);
        g.springs();
        g.seep = crate::seep::Seep::run(&mut g);
        g.wet();
        let lit: Vec<f32> = (0..N).map(|i| if g.cell[i] == Cell::Rock && g.matter(i).made == Made::Crystal && hash(seed ^ 0x61, g.bed[i] as i64, 0) < 0.6 { 1.0 } else { 0.0 }).collect();
        g.gleam = blur(&lit, W, H, 16).iter().map(|v| (v * 1.3).min(0.55)).collect();
        g.net = crate::net::Net::grow(&mut g, seed);
        g.sealed = crate::sealed::the_sealed_place(&g);
        if let Some(s) = g.sealed.clone() { crate::sealed::show_signs(&mut g, &s); }
        g.relight();
        let mut small = crate::small::Small::settle(&g, &c.foliage, (x0, y0));
        g.crawl = crate::crawl::Crawl::settle(&g, &small);
        g.crawl.wear_down(&mut small);
        g.small = small;
        let seen = |p: (f32, f32)| (p.0 - x0 as f32, p.1 - y0 as f32);
        g.limbs = c.limbs.iter().map(|l| crate::root::Limb { a: seen(l.a), b: seen(l.b), r: l.r }).collect();
        g
    }

    /// Follow the sky down the whole canvas, so a view inside a mountain is as dark as it should be.
    fn sky(&mut self, c: &Canvas, x0: usize, y0: usize) {
        let mut seen = vec![0.0f32; N];
        let tops = c.ground_tops();
        let wood = |kind: u8| kind != 0 && c.kinds[kind as usize - 1].made == Made::Root;
        let blocks: Vec<bool> = (0..c.mat.len()).map(|i| c.mat[i] != 0 && !(i / CW < tops[i % CW] && wood(c.mat[i]))).collect();
        let mut row = vec![1.0f32; CW];
        let mut next = vec![0.0f32; CW];
        for s in DIRS {
            row.fill(1.0);
            for y in 0..y0 + H {
                if y == y0 { self.sill.push(row[x0..x0 + W].to_vec()); }
                let b_row = &blocks[y * CW..(y + 1) * CW];
                for x in 0..CW {
                    let fx = (x as f32 - s).clamp(0.0, CW as f32 - 1.001);
                    let a = fx as usize;
                    let f = fx - a as f32;
                    let v = row[a] * (1.0 - f) + row[a + 1] * f;
                    if y >= y0 && x >= x0 && x < x0 + W { seen[at(x - x0, y - y0)] += v / DIRS.len() as f32; }
                    next[x] = if b_row[x] { 0.0 } else { v };
                }
                std::mem::swap(&mut row, &mut next);
            }
        }
        for (i, v) in seen.iter_mut().enumerate() { let (x, y) = (x0 + i % W, y0 + i / W); if c.mat[y * CW + x] == 0 && y < tops[x] && wood(c.wall[y * CW + x]) { *v = 0.0; } }
        // Ground passes on what the open beside it sees, or every surface would count as shut.
        let open: Vec<f32> = (0..N).map(|i| (self.bed[i] == 0) as u8 as f32).collect();
        let lit: Vec<f32> = (0..N).map(|i| (self.bed[i] == 0 && seen[i] > 0.12) as u8 as f32).collect();
        let (a, b) = (blur(&lit, W, H, 4), blur(&open, W, H, 4));
        self.shut = (0..N).map(|i| if b[i] > 0.01 { 1.0 - a[i] / b[i] } else { 1.0 }).collect();
        for i in 0..N { self.under[i] = self.shut[i] > 0.5; }
    }

    pub fn crystals_fade_with_the_day(&mut self) {
        const FADES_PER_CELL: f32 = 0.995;
        let daylight = ((self.day.sun_up + 0.12) / 0.20).clamp(0.12, 1.0);
        let clear = |g: &Self, i: usize| g.solid(i) && g.matter(i).made == Made::Crystal;
        let mut fed = vec![0.0f32; N];
        let mut next: std::collections::VecDeque<usize> = (0..N).filter(|i| !self.solid(*i)).collect();
        for i in &next { fed[*i] = 1.0 - self.shut[*i]; }
        while let Some(i) = next.pop_front() {
            let given = fed[i] * FADES_PER_CELL;
            let (x, y) = (i % W, i / W);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < W, i + 1), (y > 0, i.wrapping_sub(W)), (y + 1 < H, i + W)] {
                if ok && clear(self, j) && given > fed[j] + 1e-3 { fed[j] = given; next.push_back(j); }
            }
        }
        for i in 0..N { if clear(self, i) { self.gleam[i] *= 1.0 - fed[i] * (1.0 - daylight); } }
    }

    /// The wall behind an opening is what lies nearest round it.
    fn wall(&mut self) {
        let mut line: std::collections::VecDeque<usize> = (0..N).filter(|i| self.bed[*i] != 0).collect();
        while let Some(i) = line.pop_front() {
            let (x, y) = (i % W, i / W);
            for (ok, n) in [(x > 0, i.wrapping_sub(1)), (x + 1 < W, i + 1), (y > 0, i.wrapping_sub(W)), (y + 1 < H, i + W)] {
                if !ok || self.bed[n] != 0 { continue; }
                self.bed[n] = self.bed[i];
                self.lay[n] = self.lay[i] + y as f32 - (n / W) as f32;
                self.along[n] = self.along[i] + (n % W) as f32 - x as f32;
                line.push_back(n);
            }
        }
        self.bed.iter_mut().for_each(|b| *b = (*b).max(1));
    }

    /// Signed distance in cells to the nearest joint, and its number. Joints cross a bed square to it, however it was bent.
    pub fn joint(&self, i: usize, x: f32, y: f32) -> (f32, f32) {
        let (b, m) = (self.bed[i] as u64, self.matter(i));
        let wide = match m.made { Made::Melt => 7.0, Made::Frozen => 60.0, Made::Grown | Made::Crystal | Made::Vein | Made::Root => 400.0, _ => 9.0 + 30.0 * hash(self.seed ^ 6, b as i64, 0) } * self.zoom.clamp(0.6, 1.8);
        let s = (self.along[i] + x.fract() + 0.25 * self.lay[i] * (hash(self.seed ^ 7, b as i64, 0) - 0.5) + 2.0 * noise(self.seed ^ 9, x / 9.0, y / 9.0)) / wide;
        let j = s.floor();
        ((s - j - hash(self.seed ^ b, j as i64, 1) * 0.8 - 0.1) * wide, j)
    }

    fn cracks(&mut self, r: &Rates) {
        for i in W..N {
            let (x, y) = (i % W, i / W);
            self.hard[i] = self.matter(i).hard;
            let (gap, j) = self.joint(i, x as f32, y as f32);
            let contact = self.bed[i - W] != self.bed[i];
            let crack = gap.abs() < 0.62 && hash(self.seed ^ 3, j as i64, self.bed[i] as i64) < 0.6;
            self.k[i] = if crack { r.joint_k } else if contact { r.parting_k } else { r.matrix_k * (0.5 + 3.0 * self.matter(i).leak) };
            if crack || contact { self.flux[i] = 0.008 * noise(self.seed ^ 8, x as f32 / 30.0, y as f32 / 30.0).sqrt(); }
        }
    }

    fn wear(&mut self, r: &Rates, sea_row: usize) -> [usize; 2] {
        const ROUNDS: usize = 120;
        const WEAR_PER_ROUND: f32 = 0.10;
        const CELLS_LOST_AT_MOST: f32 = 80.0;
        const LAID_PER_ROUND_AT_MOST: usize = 3;
        const GATHERED_WATER_CUTS: f32 = 0.7;
        if r.rain_wear + r.frost_wear <= 0.0 { return [0, 0]; }
        let top_of = |g: &Self, x: usize| (2..H.min(sea_row)).find(|y| g.cell[at(x, *y)] != Cell::Air).filter(|y| g.solid(at(x, *y)) && g.shut[at(x, *y - 1)] < 0.5);
        let mut top: Vec<Option<usize>> = (0..W).map(|x| top_of(self, x)).collect();
        let (mut taken, mut laid) = (0, 0);
        let (mut worn, mut lost) = (vec![0.0f32; W], vec![0.0f32; W]);
        let most = CELLS_LOST_AT_MOST * self.zoom.clamp(0.3, 1.5);
        for _ in 0..ROUNDS {
            let mut order: Vec<usize> = (0..W).filter(|x| top[*x].is_some()).collect();
            order.sort_by_key(|x| (top[*x], *x));
            let (mut flow, mut load) = (vec![1.0f32; W], vec![(0.0f32, 0u16); W]);
            for x in order {
                let Some(y) = top[x] else { continue };
                let below = |n: usize| top.get(n).map(|t| t.map_or(sea_row.min(H), |t| t)).filter(|t| *t > y);
                let (left, right) = (if x > 0 { below(x - 1) } else { None }, below(x + 1));
                let to = match (left, right) { (Some(a), Some(b)) => Some(if a > b { x - 1 } else { x + 1 }), (Some(_), None) => Some(x - 1), (None, Some(_)) => Some(x + 1), _ => None };
                let ahead = |side: i64| (1..=6i64).filter_map(|k| usize::try_from(x as i64 + side * k).ok().and_then(|n| top.get(n)).map(|t| (t.unwrap_or(sea_row.min(H)) as f32 - y as f32) / k as f32)).fold(0.0, f32::max);
                let slope = ahead(-1).max(ahead(1)).min(2.0);
                let i = at(x, y);
                let carries = 0.05 * flow[x].sqrt() * slope;
                if load[x].0 > carries + 1.0 && slope < 0.6 {
                    for _ in 0..LAID_PER_ROUND_AT_MOST {
                        let Some(y) = top[x].filter(|y| *y > 3 && load[x].0 > carries + 1.0) else { break };
                        let i = at(x, y - 1);
                        if self.cell[i] != Cell::Air { break; }
                        self.cell[i] = Cell::Loose;
                        self.bed[i] = load[x].1;
                        self.hard[i] = 0.1;
                        self.depth[i] = 0.5;
                        top[x] = Some(y - 1);
                        load[x].0 -= 1.0;
                        laid += 1;
                    }
                } else if lost[x] < most {
                    let gives = 1.5 * (1.1 - self.hard[i]).max(0.06).powf(1.6) * if self.cell[i] == Cell::Loose { 2.0 } else { 1.0 };
                    let cracked = if self.k[i] >= r.parting_k { 1.0 } else { 0.25 };
                    let before = worn[x];
                    worn[x] = adapt(worn[x], flow[x] * slope.sq(), WEAR_PER_ROUND * r.rain_wear * gives, GATHERED_WATER_CUTS, 0.0);
                    worn[x] = adapt(worn[x], slope, WEAR_PER_ROUND * r.frost_wear * cracked, 1.0, 0.0);
                    load[x].0 += worn[x] - before;
                    load[x].1 = self.bed[i];
                    if worn[x] >= 1.0 {
                        worn[x] -= 1.0;
                        lost[x] += 1.0;
                        self.cell[i] = Cell::Air;
                        top[x] = top_of(self, x);
                        taken += 1;
                    }
                }
                if let Some(n) = to {
                    flow[n] += flow[x];
                    if load[x].0 > 0.0 { load[n].0 += load[x].0; if load[n].1 == 0 { load[n].1 = load[x].1; } }
                }
            }
        }
        [taken, laid]
    }

    /// Soil gathers on every floor: deep where it is level, lit, low and soft, thin on crests, none on ice or crystal.
    fn soil(&mut self, r: &Rates) {
        let mut floors: Vec<(usize, usize, f32)> = vec![];
        for x in 1..W - 1 { for y in 4..H - 4 {
            let i = at(x, y);
            if self.cell[i] != Cell::Rock || self.cell[i - W] != Cell::Air { continue; }
            let m = self.matter(i);
            if matches!(m.made, Made::Frozen | Made::Crystal) { continue; }
            let run = (0..70).take_while(|d| i + d * W < N && self.cell[i + d * W] == Cell::Rock).count() as f32;
            // Height of the floor a little to each side; none found means an edge.
            let side = |q: usize| (y.saturating_sub(8).max(1)..(y + 9).min(H)).find(|v| self.cell[at(q, *v)] == Cell::Rock && self.cell[at(q, *v - 1)] == Cell::Air).map(|v| v as f32 - y as f32);
            let flat = match (side(x.saturating_sub(6)), side((x + 6).min(W - 1))) {
                (Some(a), Some(b)) => (1.0 - (a - b).abs() / 15.0).max(0.0) * (1.0 - (a + b) / 12.0).clamp(0.25, 2.2),
                _ => 0.12,
            };
            let make = (1.1 - 0.9 * m.hard) * (0.4 + m.feed) * (0.55 + 0.45 * (1.0 - self.shut[i])) * (0.5 + self.land.wet);
            floors.push((x, y, (r.cover * 1.5 * make * flat * self.zoom.clamp(0.45, 1.3)).min(run * 0.4)));
        } }
        let mut by = vec![vec![]; W];
        for (n, f) in floors.iter().enumerate() { by[f.0].push(n); }
        for &(x, y, _) in &floors {
            let (mut s, mut w) = (0.0, 0.0f32);
            for m in by[x.saturating_sub(9)..(x + 10).min(W)].iter().flatten() { if floors[*m].1.abs_diff(y) < 10 { s += floors[*m].2; w += 1.0; } }
            let deep = s / w.max(1.0) * (0.45 + 1.1 * fbm(self.seed ^ 0x51, x as f32 / 15.0, y as f32 / 15.0));
            if deep < 1.0 { continue; }
            for d in 0..deep as usize {
                let i = at(x, y + d);
                if y + d >= H || self.cell[i] != Cell::Rock { break; }
                let t = d as f32 / deep;
                let (gap, j) = self.joint(i, x as f32, (y + d) as f32);
                // The heart of a hard joint block outlasts the ground round it.
                if self.hard[i] > 0.45 && gap.abs() > 1.6 + 4.0 * (1.0 - t) && hash(self.seed ^ 0x5D, j as i64, self.bed[i] as i64) < t * 0.7 - 0.1 { continue; }
                self.cell[i] = Cell::Loose;
                self.depth[i] = t;
                self.humus[i] = (-(d as f32) / 7.0).exp() * (0.4 + self.matter(i).feed).min(1.0);
            }
        }
    }

    /// Seep water stands in the closed lows of a cave floor.
    fn pools(&mut self, most: usize) {
        let mut deep = vec![0usize; N];
        for y in (3..H - 4).rev() {
            let mut x = 1;
            while x < W - 1 {
                let open = |g: &Self, x: usize| g.cell[at(x, y)] == Cell::Air && g.under[at(x, y)];
                if !open(self, x) { x += 1; continue; }
                let a = x;
                while x < W - 1 && open(self, x) { x += 1; }
                let shut = a > 1 && x < W - 1 && self.solid(at(a - 1, y)) && self.solid(at(x, y)) && (a..x).all(|q| self.cell[at(q, y + 1)] != Cell::Air);
                let d = (a..x).map(|q| deep[at(q, y + 1)]).max().unwrap_or(0) + 1;
                if shut && x - a >= 3 && d <= most { for q in a..x { self.cell[at(q, y)] = Cell::Water; deep[at(q, y)] = d; } }
            }
        }
    }

    /// The same strengthening law, for life too small to be a body.
    pub fn skin(&mut self, r: &Rates) {
        for i in W + 1..N - W - 1 {
            let worked = self.worked[i] * 0.97;
            self.worked[i] = worked;
            if self.cell[i] != Cell::Loose { continue; }
            let from = self.web[i].max(self.web[i - 1]).max(self.web[i + 1]).max(self.web[i - W]).max(self.web[i + W]);
            if from != 0.0 {
                let eat = from * self.dead[i].min(1.0) * self.water[i];
                self.web[i] = adapt(self.web[i], eat, r.web_gain * 8.0, r.body_gamma, r.web_decay * 8.0).min(1.0);
                // Litter that is worked in and rotted leaves the ground darker.
                self.humus[i] = (self.humus[i] + (0.004 * self.web[i] + 0.02 * worked) * self.dead[i]).min(1.0);
            } else if worked != 0.0 {
                self.humus[i] = (self.humus[i] + (0.02 * worked) * self.dead[i]).min(1.0);
            }
        }
        for y in 1..H - 1 {
            let base = y * W;
            for x in 1..W - 1 {
                let i = base + x;
                let cell = self.cell[i];
                if !matches!(cell, Cell::Rock | Cell::Loose) { continue; }
                let mut l = -1.0f32;
                for n in [i - 1, i + 1, i - W, i + W] {
                    if self.open(n) { l = l.max(self.light[n]); }
                }
                if l < 0.0 { self.film[i] = 0.0; continue; }
                let take = l * (0.12 + self.water[i]).min(0.6) + self.dead[i].min(1.0) * 0.05;
                let film = adapt(self.film[i], take, r.film_gain, r.body_gamma, r.film_decay).min(1.0);
                self.film[i] = film;
                self.dead[i] = (self.dead[i] + film * r.film_litter).min(3.0);
            }
        }
    }

    /// Seep water leaves what it dissolved where it meets cave air.
    fn drip(&mut self, r: &Rates, rng: &mut Rng) {
        let roof: Vec<usize> = (W * 4..N - W * 3).filter(|i| self.cell[*i] == Cell::Rock && self.cell[i + W] == Cell::Air && self.under[i + W] && self.flux[*i] > 0.0 && (2..8).all(|q| i + q * W < N && self.cell[i + q * W] == Cell::Air)).collect();
        if roof.is_empty() { return; }
        let sum: f32 = roof.iter().map(|i| self.flux[*i].powf(1.5)).sum();
        let roofs_as_wide_as_the_view = (roof.len() as f32 / W as f32).clamp(1.0, 5.0);
        for _ in 0..(r.drip * roofs_as_wide_as_the_view) as usize {
            let mut t = rng.unit() * sum;
            let mut i = roof[0];
            for c in &roof { t -= self.flux[*c].powf(1.5); if t <= 0.0 { i = *c; break; } }
            let mut n = i + W;
            while n < N - 2 * W && self.cell[n] == Cell::Drip {
                let side = if rng.unit() < 0.5 { n - 1 } else { n + 1 };
                if rng.unit() < 0.10 && self.cell[side] == Cell::Air { n = side; break; }
                n += W;
            }
            if n >= N - 2 * W || self.cell[n] != Cell::Air { continue; }
            if rng.unit() < 0.45 { self.cell[n] = Cell::Drip; continue; }
            while n < N - 3 * W && self.cell[n + W] == Cell::Air { n += W; }
            for _ in 0..3 {
                let s = if rng.unit() < 0.5 { n - 1 } else { n + 1 };
                if n < N - 3 * W && self.cell[s] == Cell::Air && self.cell[s + W] == Cell::Air { n = s + W; }
            }
            self.cell[n] = Cell::Drip;
        }
    }

    fn soaked_by(&self, rain: f32) -> Vec<f32> {
        let share = W as f32 / 6.0;
        let mut held: Vec<f32> = (0..N).map(|i| match self.cell[i] {
            // Clay holds what falls on it and sand lets it go.
            Cell::Loose => (0.22 + 0.45 * rain + 0.35 * self.matter(i).mix[3] - 0.25 * self.matter(i).leak).clamp(0.10, 0.9),
            Cell::Rock if self.k[i] > 0.03 => 0.25 + 0.75 * (self.flux[i] * share).min(1.0),
            _ => 0.0,
        }).collect();
        for _ in 0..14 {
            let c = held.clone();
            for i in W..N - W {
                if self.cell[i] != Cell::Loose { continue; }
                let n = [i - 1, i + 1, i - W, i + W].iter().map(|n| if self.cell[*n] == Cell::Water { 1.0 } else { c[*n] }).fold(0.0, f32::max);
                held[i] = c[i].max(n * 0.95);
            }
        }
        held
    }

    pub fn turn_to(&mut self, land: Land, year: crate::warmth::Year) {
        let (before, after) = (self.soaked_by(self.land.wet), self.soaked_by(land.wet));
        for i in 0..N { self.water_cap[i] = (self.water_cap[i] + (after[i] - before[i])).max(0.0); }
        (self.land, self.year) = (land, Some(year));
    }

    fn wet(&mut self) {
        self.water_cap = self.soaked_by(self.land.wet);
        // Bare cave rock is fed by what seeps and drops onto it.
        for i in W..N - W {
            if self.cell[i] == Cell::Rock && ((self.under[i - W] && self.open(i - W)) || (self.under[i + W] && self.open(i + W))) {
                self.water_cap[i] = self.water_cap[i].max(DAMP_OF_ANY_CAVE_ROCK + (1.0 - DAMP_OF_ANY_CAVE_ROCK) * self.seep.fed[i]);
                self.dead[i] = 1.0 + 1.4 * noise(self.seed ^ 0x3C, (i % W) as f32 / 14.0, (i / W) as f32 / 14.0) + FOOD_BROUGHT_BY_A_SEEP * self.seep.fed[i];
            }
        }
        self.water = self.water_cap.clone();
        for i in W..N - W { if self.cell[i] == Cell::Loose { self.dead[i] = (if self.open(i - W) { 0.8 } else { 0.06 + 0.5 * self.humus[i] }) * (0.35 + 1.3 * self.matter(i).feed).min(1.5)
                // What dies above is washed down and comes to rest on cave floors.
                * if self.open(i - W) && self.under[i - W] { 2.2 } else { 1.0 };
            if hash(self.seed ^ 0x3B, i as i64, 0) < 0.004 { self.web[i] = 0.4; } } }
        self.dead_cap = self.dead.clone();
    }

    /// Skylight: a fan of directions swept down the grid, stopped by solids and thinned by tissue.
    pub fn relight(&mut self) {
        self.light.fill(0.0);
        let mut row = vec![0.0f32; W];
        let mut next = vec![0.0f32; W];
        let dirs_len = DIRS.len() as f32;
        for (n, &s) in DIRS.iter().enumerate() {
            row.copy_from_slice(&self.sill[n]);
            for y in 0..H {
                let base = y * W;
                let cells = &self.cell[base..base + W];
                let shade = &self.shade[base..base + W];
                let light = &mut self.light[base..base + W];
                for x in 0..W {
                    let fx = x as f32 - s;
                    let v = if fx < 0.0 {
                        row[0]
                    } else if fx >= (W - 1) as f32 {
                        row[W - 1]
                    } else {
                        let a = fx as usize;
                        let f = fx - a as f32;
                        row[a] * (1.0 - f) + row[a + 1] * f
                    };
                    light[x] += v / dirs_len;
                    next[x] = match cells[x] {
                        Cell::Air => v * (1.0 - shade[x]).max(0.0),
                        Cell::Water => v * (1.0 - shade[x]).max(0.0) * 0.988,
                        _ => 0.0,
                    };
                }
                std::mem::swap(&mut row, &mut next);
            }
        }
        for i in 0..N {
            if !self.solid(i) {
                self.light[i] = self.light[i].max((self.gleam[i] + self.lamp[i]).min(0.6) * (1.0 - self.shade[i]));
            }
        }
    }

    /// Where the busiest passages reach a wall, their water runs out and down it.
    fn springs(&mut self) {
        if self.land.wet < 0.3 { return; }
        let mut mouth: Vec<(f32, usize, i64)> = vec![];
        for y in 20..H - 6 { for x in 6..W - 6 {
            let i = at(x, y);
            if !self.under[i] { continue; }
            for d in [-1i64, 1] {
                let n = (i as i64 + d) as usize;
                if self.cell[n] == Cell::Air && !self.under[n] && self.cell[n + 3 * W] == Cell::Air { mouth.push((self.flux[i], i, d)); }
            }
        } }
        mouth.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut from: Vec<usize> = vec![];
        for (f, i, d) in mouth {
            if from.len() as f32 >= 1.0 + 2.5 * self.land.wet || f <= 0.0 { break; }
            if from.iter().any(|o| (o % W).abs_diff(i % W) < 40) { continue; }
            from.push(i);
            let (mut x, mut y) = ((i % W) as i64 + d, i / W);
            let mut run = 0;
            while y < H - 3 && x > 2 && x < W as i64 - 3 && run < 60 {
                self.fall.push((x as usize, y));
                let a = at(x as usize, y + 1);
                if self.cell[a] == Cell::Water { break; }
                if self.cell[a] == Cell::Air { y += 1; run = 0; continue; }
                let side = |s: i64| (0..4).any(|q| self.cell.get((a as i64 + s) as usize + q * W) == Some(&Cell::Air)) && self.cell[(a as i64 + s) as usize - W] == Cell::Air;
                if side(d) { x += d; } else if side(-d) && run == 0 { x -= d; } else { break; }
                run += 1;
            }
        }
    }

    /// Slack water buries what dies in it whole; fast water breaks it up. So fossils crowd into quiet beds.
    pub fn bury(&mut self, dead: &[crate::body::Body], r: &Rates, seed: u64) {
        let whole: Vec<_> = dead.iter().filter(|b| b.count > 14).collect();
        if whole.is_empty() { return; }
        let mut rng = Rng::new(seed ^ 0xF055);
        for _ in 0..60_000 {
            if self.fossils.len() as f32 >= r.fossils { break; }
            let (x, y) = (rng.range(14.0, W as f32 - 14.0), rng.range(20.0, H as f32 - 8.0));
            let i = at(x as usize, y as usize);
            let m = self.matter(i);
            // Slack mud keeps nearly all; ash that fell on them, reef that grew over them and ice keep some.
            let keep = match m.made { Made::Settled if m.flow <= 0.45 => 1.0, Made::Settled => 0.06, Made::Blown => 0.45, Made::Grown => 0.30, Made::Frozen => 0.16, _ => 0.0 };
            if self.cell[i] != Cell::Rock || rng.unit() > keep || hash(seed ^ 0xF0, self.bed[i] as i64, 0) > 0.75 { continue; }
            let same = |s: i64| (1..7).take_while(|d| { let n = i as i64 + s * d * W as i64; n >= 0 && (n as usize) < N && self.bed[n as usize] == self.bed[i] }).count() as f32;
            let (over, under) = (same(-1) + 1.0, same(1) + 1.0);
            if self.fossils.iter().any(|f| (f.x - x).hypot(f.y - y) < 24.0) { continue; }
            let (gx, gy) = (self.lay[i + 4] - self.lay[i - 4], self.lay[i + 4 * W] - self.lay[i - 4 * W]);
            let tilt = if gy.abs() > 0.5 { (-gx / gy).atan() } else { 0.0 };
            let from = whole[(rng.unit() * whole.len() as f32) as usize % whole.len()];
            let h = &from.n[from.hub as usize];
            let far = from.n.iter().filter(|n| n.alive).map(|n| (n.x - h.x).hypot(n.y - h.y)).fold(1.0, f32::max);
            let (s, turn) = (((9.0 + 84.0 * rng.unit().cube()) / far).min(1.6), rng.range(0.0, 6.28));
            // The weight above presses a body flat along the bed.
            let press = (0.75 * under.min(over) / 5.0).clamp(0.25, 0.75);
            let put = |n: &crate::body::Node| { let (x, y) = ((n.x - h.x) * s, (n.y - h.y) * s); (x * turn.cos() - y * turn.sin(), (x * turn.sin() + y * turn.cos()) * press, (n.r * s * (0.42 + 0.30 * n.inner.hard) * (1.0 - 0.6 * n.inner.flex)).clamp(0.18, 1.5)) };
            let mut limbs = vec![];
            for (k, n) in from.n.iter().enumerate().filter(|(_, n)| n.alive) {
                for c in n.link.iter().filter(|c| **c as usize > k) {
                    let (a, b) = (put(n), put(&from.n[*c as usize]));
                    limbs.push([a.0, a.1, a.2, b.0, b.1, b.2, n.fringe]);
                }
            }
            self.fossils.push(Fossil { x, y, tilt, limbs });
        }
    }
}
