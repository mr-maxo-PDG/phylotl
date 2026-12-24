use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::{Made, CW};
use crate::law::Powers;
use crate::rng::{fbm, hash, Rng};
use crate::traffic::{cell, node, settle, smoothed, Hub, Ways, GN};

const FEWEST_POCKETS: usize = 2;
const MORE_POCKETS: f32 = 9.0;
const CREEP_LOOKS_AHEAD_CELLS: usize = 16;
const LONGEST_CREEP_CELLS: usize = 160;
const SHARE_OF_COLOUR_FROM_THE_ROCK: f32 = 0.72;
const LEAST_BRIGHTNESS_OF_A_FLUID: f32 = 118.0;
const TRIES_AT_A_POCKET: usize = 900;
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
const CRACK_OPENED_BY_ALL_OF_IT: f32 = 0.6;

#[derive(Clone, Copy, Debug)]
pub struct Vein { pub a: (f32, f32), pub b: (f32, f32), pub flow: f32, pub tint: [f32; 3] }

#[derive(Clone, Debug)]
pub struct Film { pub path: Vec<(f32, f32)>, pub flow: f32, pub tint: [f32; 3] }

#[derive(Clone, Copy, Debug)]
pub struct Wet { pub i: usize, pub under_top: f32, pub over_bed: f32, pub tint: [f32; 3] }

#[derive(Clone, Copy, Debug)]
pub struct Exit { pub x: f32, pub ceiling: f32, pub floor: f32, pub flow: f32, pub tint: [f32; 3] }

#[derive(Clone, Default)]
pub struct Seep { pub veins: Vec<Vein>, pub exits: Vec<Exit>, pub films: Vec<Film>, pub pools: Vec<Wet>, pub fed: Vec<f32> }

struct Pocket { x: f32, y: f32, wide: f32, high: f32 }

impl Pocket {
    fn holds(&self, seed: u64, x: f32, y: f32) -> bool {
        let ragged = 0.62 + 0.76 * fbm(seed ^ 0x601, x / 9.0, y / 6.0);
        ((x - self.x) / self.wide).hypot((y - self.y) / self.high) < ragged
    }
}

fn is_ceiling(g: &Ground, i: usize) -> bool {
    i + (LEAST_FALL_CELLS + 1) * W < N && matches!(g.cell[i], Cell::Rock | Cell::Loose) && g.under[i + W] && (1..=LEAST_FALL_CELLS).all(|d| g.cell[i + d * W] == Cell::Air)
}

fn ceiling_below(g: &Ground, x: usize, from: usize) -> Option<usize> {
    (from..(from + FARTHEST_CEILING_CELLS).min(H - LEAST_FALL_CELLS - 4)).find(|y| g.open(at(x, *y + 1))).map(|y| at(x, y)).filter(|i| is_ceiling(g, *i))
}

fn find_pocket(g: &Ground, rng: &mut Rng) -> Option<Pocket> {
    (0..TRIES_AT_A_POCKET).find_map(|_| {
        let wide = 6.0 + 34.0 * rng.unit().cube();
        let p = Pocket { x: rng.range(wide + 12.0, W as f32 - wide - 12.0), y: rng.range(12.0, H as f32 - 50.0), wide, high: wide * rng.range(0.28, 0.75) };
        let bottom = (p.y + 1.4 * p.high) as usize + NEAREST_CEILING_CELLS;
        if bottom + 30 > H { return None; }
        ceiling_below(g, p.x as usize, bottom)?;
        let clear = (0..32).all(|k| {
            let turn = std::f32::consts::TAU * k as f32 / 32.0;
            [0.5, 1.0].iter().all(|out| {
                let (x, y) = (p.x + out * (1.4 * p.wide + LEAST_COVER_CELLS) * turn.cos(), p.y + out * (1.4 * p.high + LEAST_COVER_CELLS) * turn.sin());
                x > 3.0 && y > 3.0 && x < W as f32 - 3.0 && y < H as f32 - 3.0 && { let i = at(x as usize, y as usize); g.solid(i) && g.matter(i).made != Made::Root }
            })
        });
        clear.then_some(p)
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

fn ease(g: &Ground) -> Vec<f32> {
    (0..GN).map(|n| {
        let (x, y) = (cell(n) % CW, cell(n) / CW);
        if x < 3 || y < 3 || x >= W - 3 || y >= H - 3 { return 0.0; }
        let near = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
        if near.iter().all(|i| g.open(*i)) { return 0.0; }
        let widest = near.iter().map(|i| g.k[*i]).fold(0.0, f32::max);
        0.06 + (12.0 * widest).min(1.0) * (0.3 + 1.5 * fbm(g.seed ^ 0x602, x as f32 / 13.0, y as f32 / 13.0)).cube() * (0.6 + 0.8 * hash(g.seed ^ 0x604, n as i64, 0))
    }).collect()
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

fn colour_of_the_rock_round(g: &Ground, p: &Pocket) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    for k in 0..32 {
        let turn = std::f32::consts::TAU * k as f32 / 32.0;
        let tone = g.matter(at((p.x + 1.4 * p.wide * turn.cos()) as usize, (p.y + 1.4 * p.high * turn.sin()) as usize)).tone;
        for (s, t) in sum.iter_mut().zip(tone) { *s += t / 32.0; }
    }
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
        for _ in 0..FEWEST_POCKETS + (MORE_POCKETS * rng.unit()) as usize {
            let Some(p) = find_pocket(g, &mut rng) else { break };
            let sites = exits(g, &p, &mut rng);
            if sites.len() < FEWEST_EXITS { continue; }
            seep.drain(g, &p, &sites);
        }
        for e in &seep.exits { for (y, share) in [(e.ceiling, 0.85), (e.floor, 1.0)] { wet_round(&mut seep.fed, (e.x, y), 5.0 + WIDEST_WETTED_CELLS * e.flow, share * (0.35 + 0.65 * e.flow)); } }
        for f in &seep.films { for q in f.path.iter().step_by(3) { wet_round(&mut seep.fed, *q, 3.0 + 9.0 * f.flow, 0.12 + 0.2 * f.flow); } }
        seep
    }

    fn drain(&mut self, g: &mut Ground, p: &Pocket, sites: &[usize]) {
        let mut k = ease(g);
        let tint = colour_of_the_rock_round(g, p);
        let nodes: Vec<usize> = sites.iter().map(|i| node((i % W) as f32, (i / W) as f32)).collect();
        let mouth = node(p.x, p.y + 0.5 * p.high);
        k[mouth] = k[mouth].max(1.0);
        for n in &nodes { k[*n] = k[*n].max(0.2); }
        let used = settle(&mut k, &Ways { along: 1.5, upright: 0.7, slanting: 1.0 }, &nodes, &[Hub { at: mouth, weight: 1.0 }], GATHERS);
        let all = nodes.len() as f32;
        let held: Vec<usize> = nodes.iter().copied().chain([mouth]).collect();
        let places = smoothed(&used, PULLS_ON_A_SEEP, &held, |x, y| x > 3.0 && y > 3.0 && x < W as f32 - 3.0 && y < H as f32 - 3.0 && g.solid(at(x as usize, y as usize)));
        for ((a, b), f) in &used {
            let vein = Vein { a: places[a], b: places[b], flow: f / all, tint };
            if p.holds(g.seed, vein.a.0, vein.a.1) && p.holds(g.seed, vein.b.0, vein.b.1) { continue; }
            for (x, y) in [vein.a, vein.b] { let i = at(x as usize, y as usize); if g.solid(i) { g.k[i] = g.k[i].max(CRACK_OPENED_BY_ALL_OF_IT * vein.flow.sqrt()); g.flux[i] = g.flux[i].max(0.02 * vein.flow); } }
            self.veins.push(vein);
        }
        let water = |f: usize| if used.keys().any(|(a, b)| *a == f || *b == f) { p.wide * p.high / (400.0 * all) } else { 0.0 };
        for (i, n) in sites.iter().zip(&nodes) {
            let flow = (water(*n).sqrt() * (0.55 + 0.9 * hash(g.seed ^ 0x603, *i as i64, 0))).min(1.0);
            if flow <= 0.0 { continue; }
            self.let_out(g, &creep(g, (i % W, i / W + 1), hash(g.seed ^ 0x605, *i as i64, 0) < 0.5), flow, tint);
        }
        for y in (p.y - 1.5 * p.high).max(2.0) as usize..=(p.y + 1.5 * p.high) as usize { for x in (p.x - 1.5 * p.wide).max(2.0) as usize..=(p.x + 1.5 * p.wide) as usize {
            if p.holds(g.seed, x as f32, y as f32) { let i = at(x, y); g.cell[i] = Cell::Water; g.under[i] = true; }
        } }
        let reach = |x: usize, y: usize, step: f32| (1..80).take_while(|d| p.holds(g.seed, x as f32, y as f32 + step * *d as f32)).count() as f32;
        for y in (p.y - 1.5 * p.high).max(2.0) as usize..=(p.y + 1.5 * p.high) as usize { for x in (p.x - 1.5 * p.wide).max(2.0) as usize..=(p.x + 1.5 * p.wide) as usize {
            if p.holds(g.seed, x as f32, y as f32) { self.pools.push(Wet { i: at(x, y), under_top: reach(x, y, -1.0), over_bed: reach(x, y, 1.0), tint }); }
        } }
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
    use crate::{history::Canvas, land::Land, law::Rates};

    fn grown(seed: u64) -> Ground { Ground::make(seed, &Rates::default(), Land::born(seed), &Canvas::make(seed)) }

    fn worlds_that_drip() -> Vec<Ground> { [1, 4, 5, 8, 28, 405, 473, 521].into_iter().map(grown).filter(|g| !g.seep.exits.is_empty()).collect() }

    #[test]
    fn many_worlds_have_a_pocket_that_drips_into_a_cave() {
        let worlds = worlds_that_drip();
        assert!(worlds.len() >= 4, "{} of 8", worlds.len());
        for e in worlds.iter().flat_map(|g| &g.seep.exits) { assert!(e.floor - e.ceiling >= LEAST_FALL_CELLS as f32 - 1.0, "falls {} cells", e.floor - e.ceiling); }
    }

    #[test]
    fn a_film_creeps_over_rock_and_ends_lower_than_it_began() {
        let worlds = worlds_that_drip();
        let films: Vec<(&Ground, &Film)> = worlds.iter().flat_map(|g| g.seep.films.iter().map(move |f| (g, f))).collect();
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
