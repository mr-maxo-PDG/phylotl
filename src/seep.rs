use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::{Made, CW};
use crate::law::Powers;
use crate::rng::{fbm, hash, Rng};
use crate::traffic::{cell, node, settle_lazy, smoothed, Hub, Ways};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const FEWEST_POCKETS: usize = 2;
const MORE_POCKETS: f32 = 14.0;
const CREEP_LOOKS_AHEAD_CELLS: usize = 16;
const LONGEST_CREEP_CELLS: usize = 160;
const SHARE_OF_COLOUR_FROM_THE_ROCK: f32 = 0.72;
const LEAST_BRIGHTNESS_OF_A_FLUID: f32 = 118.0;
const TRIES_AT_A_POCKET: usize = 500;
const SMALLEST_POCKET_AREA: f32 = 45.0;
const LARGEST_OVER_SMALLEST_POCKET: f32 = 110.0;
const SHRINKS_EACH_TIME_IT_FINDS_NO_ROOM: f32 = 0.99;
const HELP_FROM_AN_OPEN_CRACK: f32 = 5.0;
const HARDER_TO_EAT_UP_OR_DOWN: f32 = 1.5;
const ROUNDS_OF_SMOOTHING_A_POCKET: usize = 2;
const LEAST_COVER_CELLS: f32 = 5.0;
const NEAREST_CEILING_CELLS: usize = 8;
const FARTHEST_CEILING_CELLS: usize = 170;
const FEWEST_EXITS: usize = 2;
const EXITS_TRIED_PER_EXIT: usize = 14;
const LEAST_FALL_CELLS: usize = 5;
const LEAST_BETWEEN_EXITS_CELLS: usize = 6;
const GATHERS: f32 = 0.55;
const PULLS_ON_A_SEEP: usize = 3;
const WIDEST_WETTED_CELLS: f32 = 26.0;
const LEAST_DRAINED: f32 = 0.18;
const DRAINED_BY_MANY_EXITS: f32 = 0.45;
const CRACK_OPENED_BY_ALL_OF_IT: f32 = 0.6;

#[derive(Clone, Copy, Debug)]
pub struct Vein { pub a: (f32, f32), pub b: (f32, f32), pub flow: f32, pub tint: [f32; 3] }

#[derive(Clone, Debug)]
pub struct Film { pub path: Vec<(f32, f32)>, pub flow: f32, pub tint: [f32; 3] }

#[derive(Clone, Copy, Debug)]
pub struct Wet { pub i: usize, pub under_line: f32, pub deepest: f32, pub off_the_wall: f32, pub tint: [f32; 3] }

#[derive(Clone, Copy, Debug)]
pub struct Exit { pub x: f32, pub ceiling: f32, pub floor: f32, pub flow: f32, pub tint: [f32; 3] }

#[derive(Clone, Default)]
pub struct Seep { pub veins: Vec<Vein>, pub exits: Vec<Exit>, pub films: Vec<Film>, pub pools: Vec<Wet>, pub pockets: Vec<usize>, pub fed: Vec<f32> }

struct Pocket { x: f32, y: f32, wide: f32, high: f32, cells: Vec<usize>, x0: usize, y0: usize, bw: usize, bh: usize, held: Vec<bool> }

impl Pocket {
    fn of(mut cells: Vec<usize>) -> Self {
        cells.sort_unstable();
        let (left, right) = cells.iter().fold((W, 0), |(l, r), i| (l.min(i % W), r.max(i % W)));
        let (top, bottom) = (cells[0] / W, cells[cells.len() - 1] / W);
        let x0 = left.saturating_sub(1);
        let y0 = top.saturating_sub(1);
        let x1 = (right + 1).min(W - 1);
        let y1 = (bottom + 1).min(H - 1);
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut held = vec![false; bw * bh];
        for &i in &cells { held[(i / W - y0) * bw + (i % W - x0)] = true; }
        Pocket { x: 0.5 * (left + right) as f32, y: 0.5 * (top + bottom) as f32, wide: 0.5 * (right - left + 1) as f32, high: 0.5 * (bottom - top + 1) as f32, cells, x0, y0, bw, bh, held }
    }

    fn holds(&self, (x, y): (f32, f32)) -> bool {
        if x < 0.0 || y < 0.0 || x >= W as f32 || y >= H as f32 { return false; }
        let (cx, cy) = (x as usize, y as usize);
        cx >= self.x0 && cy >= self.y0 && cx < self.x0 + self.bw && cy < self.y0 + self.bh && self.held[(cy - self.y0) * self.bw + (cx - self.x0)]
    }

    fn off_the_wall(&self) -> Vec<f32> {
        const SLANT: f32 = std::f32::consts::SQRT_2;
        let (bw, bh) = (self.bw, self.bh);
        let mut far: Vec<f32> = self.held.iter().map(|&h| if h { f32::MAX } else { 0.0 }).collect();
        for y in 1..bh.saturating_sub(1) {
            for x in 1..bw.saturating_sub(1) {
                let i = y * bw + x;
                far[i] = far[i].min(far[i - 1] + 1.0).min(far[i - bw] + 1.0).min(far[i - bw - 1] + SLANT).min(far[i - bw + 1] + SLANT);
            }
        }
        for y in (1..bh.saturating_sub(1)).rev() {
            for x in (1..bw.saturating_sub(1)).rev() {
                let i = y * bw + x;
                far[i] = far[i].min(far[i + 1] + 1.0).min(far[i + bw] + 1.0).min(far[i + bw + 1] + SLANT).min(far[i + bw - 1] + SLANT);
            }
        }
        far
    }

    fn lowest(&self) -> usize { self.cells[self.cells.len() - 1] }
}

pub fn cells_from(is_start: impl Fn(usize) -> bool) -> Vec<f32> {
    const SLANT: f32 = std::f32::consts::SQRT_2;
    let mut far: Vec<f32> = (0..N).map(|i| if is_start(i) { 0.0 } else { f32::MAX }).collect();
    for y in 1..H - 1 { for x in 1..W - 1 { let i = at(x, y); far[i] = far[i].min(far[i - 1] + 1.0).min(far[i - W] + 1.0).min(far[i - W - 1] + SLANT).min(far[i - W + 1] + SLANT); } }
    for y in (1..H - 1).rev() { for x in (1..W - 1).rev() { let i = at(x, y); far[i] = far[i].min(far[i + 1] + 1.0).min(far[i + W] + 1.0).min(far[i + W + 1] + SLANT).min(far[i + W - 1] + SLANT); } }
    far
}

fn withstands(g: &Ground, i: usize) -> f32 {
    let (rock, x, y) = (g.matter(i), (i % W) as f32, (i / W) as f32);
    let grain = 0.35 + 1.5 * fbm(g.seed ^ 0x601, x / 11.0, y / 6.0) + 0.5 * hash(g.seed ^ 0x606, i as i64, 0);
    (0.15 + rock.hard).sq() / (0.12 + rock.solv) * grain.sq() / (1.0 + HELP_FROM_AN_OPEN_CRACK * (12.0 * g.k[i]).min(1.0))
}

fn eat(g: &Ground, may: &dyn Fn(usize) -> bool, from: usize, area: usize) -> Vec<usize> {
    let mut held = std::collections::BTreeSet::new();
    let mut edge = BinaryHeap::from([Reverse((0u32, from))]);
    while let Some(Reverse((spent, i))) = edge.pop() {
        if held.len() >= area { break; }
        if !held.insert(i) { continue; }
        for (n, hard) in [(i - 1, 1.0), (i + 1, 1.0), (i - W, HARDER_TO_EAT_UP_OR_DOWN), (i + W, HARDER_TO_EAT_UP_OR_DOWN)] {
            if may(n) && !held.contains(&n) { edge.push(Reverse((spent.saturating_add((200.0 * hard * withstands(g, n)) as u32 + 1), n))); }
        }
    }
    for _ in 0..ROUNDS_OF_SMOOTHING_A_POCKET {
        let round = |i: usize| [i - W - 1, i - W, i - W + 1, i - 1, i + 1, i + W - 1, i + W, i + W + 1];
        let near: std::collections::BTreeSet<usize> = held.iter().flat_map(|i| round(*i)).chain(held.iter().copied()).collect();
        held = near.into_iter().filter(|i| may(*i) && { let n = round(*i).iter().filter(|o| held.contains(o)).count(); n >= 5 || (n >= 3 && held.contains(i)) }).collect();
    }
    held.into_iter().collect()
}

fn is_ceiling(g: &Ground, i: usize) -> bool {
    i + (LEAST_FALL_CELLS + 1) * W < N && matches!(g.cell[i], Cell::Rock | Cell::Loose) && g.under[i + W] && (1..=LEAST_FALL_CELLS).all(|d| g.cell[i + d * W] == Cell::Air)
}

fn ceiling_below(g: &Ground, x: usize, from: usize) -> Option<usize> {
    (from..(from + FARTHEST_CEILING_CELLS).min(H - LEAST_FALL_CELLS - 4)).find(|y| g.open(at(x, *y + 1))).map(|y| at(x, y)).filter(|i| is_ceiling(g, *i))
}

fn find_pocket(g: &Ground, cover: &[f32], rng: &mut Rng) -> Option<Pocket> {
    let may = |i: usize| { let (x, y) = (i % W, i / W); x > 8 && y > 8 && x < W - 8 && y < H - 40 && cover[i] > LEAST_COVER_CELLS && g.matter(i).made != Made::Root };
    let wished = SMALLEST_POCKET_AREA * LARGEST_OVER_SMALLEST_POCKET.powf(rng.unit().powf(1.4));
    let eaten_from = |from: usize, tries: usize| {
        let area = (wished * SHRINKS_EACH_TIME_IT_FINDS_NO_ROOM.powf(tries as f32)).max(SMALLEST_POCKET_AREA);
        if !may(from) || cover[from] < 0.3 * area.sqrt() { return None; }
        ceiling_below(g, from % W, from / W + NEAREST_CEILING_CELLS)?;
        let cells = eat(g, &may, from, area as usize);
        if (cells.len() as f32) < 0.6 * area { return None; }
        let p = Pocket::of(cells);
        ceiling_below(g, p.lowest() % W, p.lowest() / W + NEAREST_CEILING_CELLS)?;
        Some(p)
    };
    let anywhere = (0..TRIES_AT_A_POCKET).find_map(|tries| eaten_from(at(rng.range(12.0, W as f32 - 12.0) as usize, rng.range(12.0, H as f32 - 50.0) as usize), tries));
    anywhere.or_else(|| {
        let y_limit = H - LEAST_FALL_CELLS - 4;
        let mut next_open = vec![usize::MAX; N];
        for x in 12..W - 12 {
            let mut seen = usize::MAX;
            for y in (12..y_limit).rev() {
                if g.open(at(x, y + 1)) { seen = y; }
                next_open[at(x, y)] = seen;
            }
        }
        let over_a_ceiling: Vec<usize> = (12..H - 50).flat_map(|y| (12..W - 12).map(move |x| at(x, y))).filter(|&i| {
            if !may(i) { return false; }
            let (x, from) = (i % W, i / W + NEAREST_CEILING_CELLS);
            if from >= y_limit { return false; }
            let y = next_open[at(x, from)];
            y < (from + FARTHEST_CEILING_CELLS).min(y_limit) && is_ceiling(g, at(x, y))
        }).collect();
        if over_a_ceiling.is_empty() { return None; }
        (0..TRIES_AT_A_POCKET).find_map(|tries| eaten_from(over_a_ceiling[(rng.unit() * over_a_ceiling.len() as f32) as usize % over_a_ceiling.len()], tries))
    })
}

fn exits(g: &Ground, p: &Pocket, rng: &mut Rng) -> Vec<usize> {
    let many = FEWEST_EXITS + (0.36 * p.wide * rng.unit()) as usize;
    let reach = 1.6 * p.wide + 34.0;
    let mut found: Vec<usize> = vec![];
    for _ in 0..many * EXITS_TRIED_PER_EXIT {
        if found.len() >= many { break; }
        let x = p.x + reach * (rng.unit() - rng.unit());
        if !(6.0..W as f32 - 6.0).contains(&x) { continue; }
        if let Some(i) = ceiling_below(g, x as usize, (p.y + p.high) as usize + 2) { if found.iter().all(|o| (o % W).abs_diff(i % W) >= LEAST_BETWEEN_EXITS_CELLS) { found.push(i); } }
    }
    found
}

fn ease_at(g: &Ground, n: usize) -> f32 {
    let c = cell(n);
    let (x, y) = (c % CW, c / CW);
    if x < 3 || y < 3 || x >= W - 3 || y >= H - 3 { return 0.0; }
    let near = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
    if near.iter().all(|i| g.open(*i)) { return 0.0; }
    let widest = near.iter().map(|i| g.k[*i]).fold(0.0, f32::max);
    0.06 + (12.0 * widest).min(1.0) * (0.3 + 1.5 * fbm(g.seed ^ 0x602, x as f32 / 13.0, y as f32 / 13.0)).cube() * (0.6 + 0.8 * hash(g.seed ^ 0x604, n as i64, 0))
}

fn hangs(g: &Ground, x: usize, y: usize) -> bool { g.cell[at(x, y)] == Cell::Air && g.solid(at(x, y - 1)) }

fn lower_ceiling(g: &Ground, (x, y): (usize, usize), left: bool) -> Option<Vec<(usize, usize)>> {
    let (mut path, mut at_y) = (vec![], y);
    for s in 1..=CREEP_LOOKS_AHEAD_CELLS {
        let nx = if left { x.checked_sub(s)? } else { x + s };
        if !(3..W - 3).contains(&nx) { return None; }
        at_y = [0i32, 1, -1, 2, -2, 3].iter().map(|q| (at_y as i32 + q) as usize).find(|ny| (3..H - 3).contains(ny) && hangs(g, nx, *ny))?;
        path.push((nx, at_y));
        if at_y > y { return Some(path); }
    }
    None
}

fn creep(g: &Ground, from: (usize, usize), left_first: bool) -> Vec<(usize, usize)> {
    let mut path = vec![from];
    while path.len() < LONGEST_CREEP_CELLS {
        let (x, y) = path[path.len() - 1];
        if !(3..W - 3).contains(&x) || y >= H - 4 { break; }
        let below = at(x, y + 1);
        if g.cell[below] == Cell::Air && (g.solid(below - 1) || g.solid(below + 1)) { path.push((x, y + 1)); continue; }
        if !hangs(g, x, y) { break; }
        let Some(on) = [left_first, !left_first].into_iter().find_map(|left| lower_ceiling(g, (x, y), left)) else { break };
        path.extend(on);
    }
    path
}

fn colour_of_the_rock_it_ate(g: &Ground, p: &Pocket) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    for i in &p.cells { for (s, t) in sum.iter_mut().zip(g.matter(*i).tone) { *s += t / p.cells.len() as f32; } }
    let grey = (sum[0] + sum[1] + sum[2]) / 3.0;
    [0, 1, 2].map(|k| {
        let rich = (grey + (sum[k] - grey) * 3.6).clamp(10.0, 240.0);
        1.5 * g.liquid[k] * (1.0 - SHARE_OF_COLOUR_FROM_THE_ROCK) + rich * SHARE_OF_COLOUR_FROM_THE_ROCK
    }).map(|v| v * LEAST_BRIGHTNESS_OF_A_FLUID / grey.clamp(40.0, LEAST_BRIGHTNESS_OF_A_FLUID))
}

pub struct Dripping { pub wait: f32, pub falls: f32, pub lead: f32 }

impl Exit {
    pub fn dripping(&self, seed: u64, n: usize, round_seconds: f32, pull_cells: f32) -> Dripping {
        const SLOWEST_SECONDS_BETWEEN_DROPS: f32 = 2.4;
        let round = if round_seconds > 0.0 { round_seconds } else { crate::wind::ROUND_SECONDS };
        let wait = round / (round * (0.6 + 4.0 * self.flow) / SLOWEST_SECONDS_BETWEEN_DROPS).round().max(1.0);
        Dripping { wait, falls: (2.0 * (self.floor - self.ceiling) / pull_cells).sqrt(), lead: wait * crate::rng::hash(seed ^ 0x611, n as i64, 0) }
    }
}

impl Seep {
    pub fn run(g: &mut Ground) -> Self {
        let mut rng = Rng::new(g.seed ^ 0x600);
        let mut seep = Seep { fed: vec![0.0; N], ..Seep::default() };
        let mut cover = cells_from(|i| !g.solid(i));
        for _ in 0..FEWEST_POCKETS + (MORE_POCKETS * rng.unit()) as usize {
            let Some(p) = find_pocket(g, &cover, &mut rng) else { continue };
            let sites = exits(g, &p, &mut rng);
            if sites.len() < FEWEST_EXITS { continue; }
            seep.drain(g, &p, &sites);
            cover = cells_from(|i| !g.solid(i));
        }
        seep.pools.sort_unstable_by_key(|p| p.i);
        for e in &seep.exits { for (y, share) in [(e.ceiling, 0.85), (e.floor, 1.0)] { wet_round(&mut seep.fed, (e.x, y), 5.0 + WIDEST_WETTED_CELLS * e.flow, share * (0.35 + 0.65 * e.flow)); } }
        for f in &seep.films { for q in f.path.iter().step_by(3) { wet_round(&mut seep.fed, *q, 3.0 + 9.0 * f.flow, 0.12 + 0.2 * f.flow); } }
        seep
    }

    fn drain(&mut self, g: &mut Ground, p: &Pocket, sites: &[usize]) {
        let tint = colour_of_the_rock_it_ate(g, p);
        let nodes: Vec<usize> = sites.iter().map(|i| node((i % W) as f32, (i / W) as f32)).collect();
        let mouth = node((p.lowest() % W) as f32, (p.lowest() / W) as f32);
        let used = settle_lazy(&Ways { along: 1.5, upright: 0.7, slanting: 1.0 }, &nodes, &[Hub { at: mouth, weight: 1.0 }], GATHERS, |n| {
            let mut v = ease_at(g, n);
            if n == mouth { v = v.max(1.0); }
            if nodes.contains(&n) { v = v.max(0.2); }
            v
        });
        let all = nodes.len() as f32;
        let held: Vec<usize> = nodes.iter().copied().chain([mouth]).collect();
        let places = smoothed(&used, PULLS_ON_A_SEEP, &held, |x, y| x > 3.0 && y > 3.0 && x < W as f32 - 3.0 && y < H as f32 - 3.0 && g.solid(at(x as usize, y as usize)));
        for ((a, b), f) in &used {
            let vein = Vein { a: places[a], b: places[b], flow: f / all, tint };
            if p.holds(vein.a) && p.holds(vein.b) { continue; }
            for (x, y) in [vein.a, vein.b] { let i = at(x as usize, y as usize); if g.solid(i) { g.k[i] = g.k[i].max(CRACK_OPENED_BY_ALL_OF_IT * vein.flow.sqrt()); g.flux[i] = g.flux[i].max(0.02 * vein.flow); } }
            self.veins.push(vein);
        }
        let water = |f: usize| if used.keys().any(|(a, b)| *a == f || *b == f) { p.cells.len() as f32 / (std::f32::consts::PI * 400.0 * all) } else { 0.0 };
        for (i, n) in sites.iter().zip(&nodes) {
            let flow = (water(*n).sqrt() * (0.55 + 0.9 * hash(g.seed ^ 0x603, *i as i64, 0))).min(1.0);
            if flow <= 0.0 { continue; }
            self.let_out(g, &creep(g, (i % W, i / W + 1), hash(g.seed ^ 0x605, *i as i64, 0) < 0.5), flow, tint);
        }
        let drained = LEAST_DRAINED + DRAINED_BY_MANY_EXITS * all / (all + 5.0);
        let waterline = p.cells[(drained * p.cells.len() as f32) as usize] / W;
        for i in &p.cells { g.cell[*i] = if i / W < waterline { Cell::Air } else { Cell::Water }; g.under[*i] = true; }
        let off_the_wall = p.off_the_wall();
        let deepest = (p.lowest() / W - waterline + 1) as f32;
        self.pools.extend(p.cells.iter().filter(|i| **i / W >= waterline).map(|i| Wet { i: *i, under_line: (i / W - waterline) as f32, deepest, off_the_wall: off_the_wall[(*i / W - p.y0) * p.bw + (*i % W - p.x0)], tint }));
        self.pockets.push(p.cells.len());
    }

    fn let_out(&mut self, g: &Ground, path: &[(usize, usize)], flow: f32, tint: [f32; 3]) {
        let (x, y) = path[path.len() - 1];
        let floor = (y..H - 1).find(|y| g.cell[at(x, *y)] != Cell::Air).unwrap_or(H - 1);
        if path.len() > 1 { self.films.push(Film { path: path.iter().map(|(x, y)| (*x as f32 + 0.5, *y as f32 + 0.5)).collect(), flow, tint }); }
        if floor < y + LEAST_FALL_CELLS { return; }
        let drip = Exit { x: x as f32 + 0.5, ceiling: y as f32, floor: floor as f32, flow, tint };
        match self.exits.iter_mut().find(|e| (e.x - drip.x).abs() < LEAST_BETWEEN_EXITS_CELLS as f32 && (e.ceiling - drip.ceiling).abs() < 8.0) {
            Some(e) => e.flow = e.flow.hypot(flow).min(1.0),
            None => self.exits.push(drip),
        }
    }

    pub fn tell(&self) -> String {
        let mut most: Vec<&Exit> = self.exits.iter().collect();
        most.sort_by(|a, b| b.flow.total_cmp(&a.flow));
        let at = most.iter().take(4).map(|e| format!(" {:.0},{:.0}", e.x, e.ceiling)).collect::<String>();
        format!("{} seeps drip from {} veins, {} films creep over rock; strongest at{at}", self.exits.len(), self.veins.len(), self.films.len())
    }
}

fn wet_round(fed: &mut [f32], (x0, y0): (f32, f32), reach: f32, much: f32) {
    for y in (y0 - reach).max(0.0) as usize..((y0 + reach) as usize).min(H) { for x in (x0 - reach).max(0.0) as usize..((x0 + reach) as usize).min(W) {
        let near = (1.0 - ((x as f32 - x0).hypot(y as f32 - y0) / reach).sq()).max(0.0);
        let v = &mut fed[at(x, y)];
        *v = (*v + much * near).min(1.0);
    } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grown(seed: u64) -> &'static Ground { crate::tests::plain_ground(seed) }

    fn worlds_that_drip() -> Vec<&'static Ground> { [1, 4, 5, 8, 28, 405, 473, 521].into_iter().map(grown).filter(|g| !g.seep.exits.is_empty()).collect() }

    #[test]
    fn many_worlds_have_a_pocket_that_drips_into_a_cave() {
        let worlds = worlds_that_drip();
        assert!(worlds.len() >= 4, "{} of 8", worlds.len());
        for e in worlds.iter().flat_map(|g| &g.seep.exits) { assert!(e.floor - e.ceiling >= LEAST_FALL_CELLS as f32 - 1.0, "falls {} cells", e.floor - e.ceiling); }
    }

    #[test]
    fn a_film_creeps_over_rock_and_ends_lower_than_it_began() {
        let worlds = worlds_that_drip();
        let films: Vec<(&Ground, &Film)> = worlds.iter().flat_map(|g| g.seep.films.iter().map(move |f| (*g, f))).collect();
        assert!(films.len() > 10, "{} films", films.len());
        for (g, f) in films {
            assert!(f.path[f.path.len() - 1].1 > f.path[0].1);
            for (x, y) in &f.path {
                let i = at(*x as usize, *y as usize);
                assert!([i - W, i - 1, i + 1, i - W - 1, i - W + 1, i + W - 1, i + W + 1].iter().any(|n| g.solid(*n)), "film in open air at {x},{y} in world {}", g.seed);
            }
        }
    }

    #[test]
    fn a_world_with_few_places_for_a_pocket_still_finds_one() {
        let counts: Vec<(u64, usize)> = std::thread::scope(|t| [35u64, 38, 42, 52, 58].map(|seed| t.spawn(move || (seed, grown(seed).seep.pockets.len()))).map(|h| h.join().expect("world")).into());
        for (seed, pockets) in counts {
            println!("seed {seed}: {pockets} pockets");
            assert!(pockets > 0, "seed {seed}");
        }
    }

    #[test]
    fn pockets_are_mostly_small_with_a_few_large_and_no_two_shaped_alike() {
        let mut areas: Vec<usize> = worlds_that_drip().iter().flat_map(|g| g.seep.pockets.clone()).collect();
        areas.sort_unstable();
        let (middle, largest) = (areas[areas.len() / 2], areas[areas.len() - 1]);
        println!("{} pockets, middle {middle} cells, largest {largest}", areas.len());
        assert!(areas.len() > 20 && largest > 5 * middle, "{areas:?}");
    }

    #[test]
    fn a_pocket_lies_in_rock_that_gives_way_more_easily_than_the_rock_beside_it() {
        let (mut inside, mut beside) = ((0.0f64, 0usize), (0.0f64, 0usize));
        for g in worlds_that_drip() {
            let far = cells_from(|i| g.seep.pools.binary_search_by_key(&i, |p| p.i).is_ok());
            for p in &g.seep.pools { inside.0 += withstands(&g, p.i) as f64; inside.1 += 1; }
            for i in (0..N).filter(|i| far[*i] > 4.0 && far[*i] < 14.0 && g.solid(*i)) { beside.0 += withstands(&g, i) as f64; beside.1 += 1; }
        }
        let (inside, beside) = (inside.0 / inside.1 as f64, beside.0 / beside.1 as f64);
        println!("withstands {inside:.3} inside, {beside:.3} beside");
        assert!(inside < 0.85 * beside, "{inside} inside, {beside} beside");
    }

    #[test]
    fn pockets_in_one_world_take_different_colours_from_their_rock() {
        let worlds = worlds_that_drip();
        let tints: std::collections::BTreeSet<[u32; 3]> = worlds.iter().flat_map(|g| g.seep.pools.iter().map(|p| p.tint.map(f32::to_bits))).collect();
        assert!(tints.len() > worlds.len(), "{} colours in {} worlds", tints.len(), worlds.len());
    }

    #[test]
    fn small_life_stands_thicker_where_a_seep_feeds_it() {
        let (mut wet, mut dry) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
        for g in worlds_that_drip() {
            for i in W..N - W {
                if !g.under[i] || !g.open(i) || !(g.solid(i - W) || g.solid(i + W)) { continue; }
                let side = if g.seep.fed[i] > 0.3 { &mut wet } else { &mut dry };
                side.1 += 1.0;
            }
            for s in &g.small.sprigs {
                let i = at(s.x as usize, s.y as usize);
                if !(g.under[i - W] || g.under[i + W]) || s.face { continue; }
                let side = if g.seep.fed[i] > 0.3 { &mut wet } else { &mut dry };
                side.0 += s.tall;
            }
        }
        assert!(wet.1 > 50.0 && wet.0 / wet.1 > 1.3 * dry.0 / dry.1, "wet {wet:?} dry {dry:?}");
    }
}
