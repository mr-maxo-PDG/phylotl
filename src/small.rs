use crate::body::Form;
use crate::curtain::Strand;
use crate::ground::{at, Cell, Ground, H, W};
use crate::growth::{grow, Habit, Link};
use crate::history::Made;
use crate::law::{adapt, Powers};
use crate::rng::{fbm, hash, Rng};
use crate::seep::Exit;

const BLOCK_CELLS: usize = 3;
const BW: usize = W / BLOCK_CELLS;
const BH: usize = H / BLOCK_CELLS;
const BN: usize = BW * BH;
const FEWEST_SORTS: usize = 11;
const SORTS_ADDED_BY_CHANCE: f32 = 9.0;
const DRAWS_PER_SORT: usize = 20;
const SHAPES_PER_SORT: usize = 7;
const SHORTEST_CELLS: f32 = 0.9;
const TALLEST_CELLS: f32 = 13.0;
const ROUNDS_OF_SPREADING: usize = 12;
const ROOM_ON_ONE_SPOT: f32 = 1.0;
const WEAKEST_THAT_STANDS: f32 = 0.20;
const MOST_SPRIGS: usize = 22_000;
const LARGE_SHAPES_PER_SORT: usize = 5;
const LARGEST_FED_BY_A_SEEP_CELLS: f32 = 58.0;
const SHARE_OF_A_FALL_A_GROWTH_MAY_FILL: f32 = 0.42;
const HOMES: [(f32, f32, f32, f32); 6] = [(1.0, 0.1, 0.1, 0.85), (0.1, 1.0, 0.1, 0.05), (0.1, 0.1, 1.0, 0.75), (0.1, 1.0, 0.2, 0.8), (1.0, 0.3, 0.1, 0.05), (0.1, 0.2, 1.0, 0.1)];
const FAINTEST_FOOD: f32 = 0.02;
const FOOD_ON_A_BARE_FACE: f32 = 0.55;
const UPRIGHT_PULL: f32 = 0.9;
const FOOD_ON_THE_WRONG_SIDE: f32 = 0.45;
const FOOD_ADDED_BY_A_SEEP: f32 = 2.0;
const HEIGHT_ADDED_BY_A_SEEP: f32 = 1.4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tip { Bare, Bead, Blade, Cap, Star }

#[derive(Clone, Copy, Debug)]
pub struct Sort { pub habit: Habit, pub form: Form, pub tall_cells: f32, pub tip: Tip, pub tip_over_tall: f32, close: f32, light: f32, wet: f32, soil: f32, rock: f32, wood: f32, drowned: bool, hangs: bool }

impl Sort {
    fn born(rng: &mut Rng) -> Self {
        let mut habit = Habit::born(rng);
        let light = rng.unit();
        let hangs = rng.unit() < 0.25;
        habit.sinks = if hangs { 1.0 } else { -1.0 } * rng.range(0.3, 1.8);
        let mut takes = || 0.05 + 1.1 * rng.unit().sq();
        let (soil, rock, wood) = (takes(), takes(), takes());
        Sort {
            habit, form: Form::born(rng), light, hangs, soil, rock, wood, wet: rng.unit(),
            tall_cells: SHORTEST_CELLS * (TALLEST_CELLS / SHORTEST_CELLS).powf(rng.unit().powf(1.5)),
            tip: [Tip::Bare, Tip::Bead, Tip::Blade, Tip::Blade, Tip::Cap, Tip::Star][(rng.unit() * 6.0) as usize % 6],
            tip_over_tall: rng.range(0.05, 0.17),
            close: rng.range(0.35, 1.1),
            drowned: rng.unit() < 0.35,
        }
    }

    fn unlike(&self, o: &Self) -> f32 {
        let hue = (self.form.hue - o.form.hue).abs();
        self.habit.unlike(&o.habit) + 3.0 * hue + 1.2 * (self.tall_cells / o.tall_cells).ln().abs() + f32::from(self.tip != o.tip) + (self.light - o.light).abs()
            + 0.6 * ((self.soil - o.soil).abs() + (self.rock - o.rock).abs() + (self.wood - o.wood).abs())
    }

    fn of_world(rng: &mut Rng) -> Vec<Self> {
        let many = FEWEST_SORTS + (SORTS_ADDED_BY_CHANCE * rng.unit()) as usize;
        let mut sorts = vec![Sort::born(rng)];
        while sorts.len() < many {
            let apart = |k: &Sort| sorts.iter().map(|o| k.unlike(o)).fold(f32::MAX, f32::min);
            let next = (0..DRAWS_PER_SORT).map(|_| Sort::born(rng)).max_by(|a, b| apart(a).total_cmp(&apart(b))).expect("at least one draw");
            sorts.push(next);
        }
        for (k, (s, (soil, rock, wood, light))) in sorts.iter_mut().zip(HOMES.iter().chain(&HOMES).copied().take(10)).enumerate() { (s.soil, s.rock, s.wood, s.light) = (soil, rock, wood, light); s.drowned = k >= HOMES.len(); if light < 0.3 { s.hangs = k % 4 == 1; } }
        sorts
    }

    fn food(&self, s: &Spot) -> f32 {
        if s.drowned != self.drowned { return 0.0; }
        let suits = |want: f32, has: f32, narrow: f32| (-((want - has) / narrow).sq()).exp();
        s.on.map_or(0.0, |on| match on { On::Soil => self.soil, On::Rock => self.rock, On::Wood => self.wood })
            * suits(self.light, s.light, 0.34) * (0.35 + 0.65 * suits(self.wet, s.wet, 0.4)) * if s.face { FOOD_ON_A_BARE_FACE } else if (s.up.1 > 0.3) == self.hangs { 1.0 } else { FOOD_ON_THE_WRONG_SIDE }
            * (1.0 + FOOD_ADDED_BY_A_SEEP * s.fed)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum On { Soil, Rock, Wood }

struct Spot { block: usize, x: f32, y: f32, up: (f32, f32), face: bool, on: Option<On>, light: f32, wet: f32, fed: f32, drowned: bool }

#[derive(Clone, Copy, Debug)]
pub struct Sprig { pub x: f32, pub y: f32, pub up: (f32, f32), pub tall: f32, pub sort: usize, pub shape: usize, pub face: bool }

pub const LARGEST_HEAD_CELLS: f32 = 1.5;

impl Sprig {
    pub fn place(&self, (x, y): (f32, f32), sway: f32) -> (f32, f32) {
        let high = -y;
        (self.x + self.tall * (-x * self.up.1 + high * self.up.0 + sway * high * high), self.y + self.tall * (x * self.up.0 + high * self.up.1))
    }

    pub fn head_cells(&self, sort: &Sort) -> f32 { (self.tall * sort.tip_over_tall).max(0.24).min(LARGEST_HEAD_CELLS) }
}

#[derive(Clone, Debug, Default)]
pub struct Shape { pub links: Vec<Link>, pub tips: Vec<(f32, f32, f32)> }

#[derive(Clone, Copy, Debug)]
pub struct Leaf { pub long_cells: f32, pub wide_over_long: f32, pub hue: f32, pub cut: f32, pub hang: f32, pub each: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Twig { pub x: f32, pub y: f32, pub turn: f32 }

#[derive(Clone, Debug)]
pub struct Foliage { pub leaf: Leaf, pub twigs: Vec<Twig> }

impl Leaf {
    pub fn born(thick_cells: f32, rng: &mut Rng) -> Self {
        let longest = (0.30 * thick_cells).clamp(3.0, 24.0);
        Leaf { long_cells: 1.8 * (longest / 1.8).powf(rng.unit()), wide_over_long: 0.12 + 0.6 * rng.unit(), hue: rng.unit(), cut: rng.unit(), hang: rng.unit(), each: rng.range(0.8, 3.2) }
    }
}

#[derive(Clone, Default)]
pub struct Small { pub sorts: Vec<Sort>, pub shapes: Vec<Vec<Shape>>, pub sprigs: Vec<Sprig>, pub foliage: Vec<Foliage>, pub strands: Vec<Strand> }

pub fn off_the_surface(g: &Ground, x: f32, y: f32, reach: i32) -> (f32, f32) {
    let (mut nx, mut ny) = (0.0f32, 0.0f32);
    for dy in -reach..=reach { for dx in -reach..=reach {
        let (a, b) = (x as i32 + dx, y as i32 + dy);
        if a < 0 || b < 0 || a >= W as i32 || b >= H as i32 { continue; }
        if g.open(at(a as usize, b as usize)) { nx += dx as f32; ny += dy as f32; }
    } }
    let l = nx.hypot(ny);
    if l < 2.0 { (0.0, 0.0) } else { (nx / l, ny / l) }
}

fn spots(g: &Ground) -> Vec<Spot> {
    (0..BN).filter_map(|block| {
        let (bx, by) = (block % BW * BLOCK_CELLS, block / BW * BLOCK_CELLS);
        if bx < 4 || by < 4 || bx + 7 >= W || by + 7 >= H { return None; }
        let cells = (0..BLOCK_CELLS * BLOCK_CELLS).map(|k| at(bx + k % BLOCK_CELLS, by + k / BLOCK_CELLS));
        let beside = |i: usize| [i - W, i - 1, i + 1, i + W].into_iter().find(|n| g.open(*n));
        let edge = cells.clone().find_map(|i| if g.solid(i) { beside(i).map(|o| (i, o)) } else { None });
        let middle = at(bx + 1, by + 1);
        let face = edge.is_none();
        let (i, o) = edge.or_else(|| (g.solid(middle) && g.matter(middle).made == Made::Root).then_some((middle, middle)))?;
        let (x, y) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
        let up = if face { (0.0, -1.0) } else { off_the_surface(g, x, y, 3) };
        if up == (0.0, 0.0) { return None; }
        let on = match g.matter(i).made { Made::Frozen | Made::Crystal => None, Made::Root => Some(On::Wood), _ if g.cell[i] == Cell::Loose => Some(On::Soil), _ => Some(On::Rock) };
        let light = if face { 1.0 - g.shut[i] } else { g.light[o] }.min(1.0);
        Some(Spot { block, x, y, up, face, on, light, wet: g.water_cap[i].min(1.0), fed: g.seep.fed[i], drowned: g.cell[o] == Cell::Water })
    }).collect()
}

fn spread(seed: u64, sorts: &[Sort], spots: &[Spot]) -> Vec<(usize, f32)> {
    let many = sorts.len();
    let mut place = vec![usize::MAX; BN];
    for (n, s) in spots.iter().enumerate() { place[s.block] = n; }
    let beside: Vec<Vec<usize>> = spots.iter().map(|s| {
        let b = s.block;
        [b - 1, b + 1, b - BW, b + BW, b - BW - 1, b - BW + 1, b + BW - 1, b + BW + 1].iter().map(|b| place[*b]).filter(|n| *n != usize::MAX).collect()
    }).collect();
    let uneven = |k: usize, s: &Spot| 0.35 + 1.3 * fbm(seed ^ 0x511 ^ (k as u64) << 8, s.x / 34.0, s.y / 34.0);
    let food: Vec<f32> = spots.iter().flat_map(|s| sorts.iter().enumerate().map(move |(k, t)| t.food(s) * uneven(k, s))).collect();
    let mut k: Vec<f32> = (0..food.len()).map(|i| food[i] * hash(seed ^ 0x512, (spots[i / many].block * many + i % many) as i64, 0).sq().cube()).collect();
    for _ in 0..ROUNDS_OF_SPREADING {
        let was = k.clone();
        for (n, near) in beside.iter().enumerate() {
            let mut all = 0.0;
            for s in 0..many {
                let i = n * many + s;
                if food[i] < FAINTEST_FOOD { k[i] = 0.0; continue; }
                let from_beside = near.iter().map(|o| was[o * many + s]).sum::<f32>() / near.len().max(1) as f32;
                k[i] = adapt(was[i], food[i] * (was[i] + 1.2 * from_beside), 1.1, 1.4, 0.12);
                all += k[i];
            }
            if all > ROOM_ON_ONE_SPOT { for s in 0..many { k[n * many + s] *= ROOM_ON_ONE_SPOT / all; } }
        }
    }
    (0..spots.len()).map(|n| (0..many).map(|s| (s, k[n * many + s])).fold((0, 0.0), |m, v| if v.1 > m.1 { v } else { m })).collect()
}

fn shape(sort: &Sort, times: usize, rng: &mut Rng) -> Shape {
    let most = times * (4 + (20.0 * rng.unit() * (0.4 + 0.6 * sort.form.spread)) as usize);
    let away = Habit { sinks: -sort.habit.sinks.abs() - UPRIGHT_PULL, ..sort.habit };
    let links = grow((0.0, 0.0), &away, most, 1.0, |_, y| y < 0.0, rng);
    let far = links.iter().map(|l| l.b.0.abs().max(-l.b.1)).fold(1.0, f32::max);
    let links: Vec<Link> = links.iter().map(|l| Link { a: (l.a.0 / far, l.a.1 / far), b: (l.b.0 / far, l.b.1 / far), r: l.r / far }).collect();
    let tips = links.iter().filter(|l| links.iter().all(|o| o.a != l.b)).map(|l| (l.b.0, l.b.1, (l.b.1 - l.a.1).atan2(l.b.0 - l.a.0))).collect();
    Shape { links, tips }
}

pub fn suited(g: &Ground, sorts: &[Sort], x: f32, hanging: bool) -> Option<usize> {
    let suits = |s: &Sort| (s.rock.max(s.soil) + 0.3 * s.wet) * (1.3 - s.light) * if s.hangs == hanging { 1.0 } else { 0.4 } * (0.5 + hash(g.seed ^ 0x513, (s.form.hue * 1e4) as i64, (x / 60.0) as i64));
    sorts.iter().enumerate().map(|(k, s)| (k, suits(s))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
}

fn fed_by(g: &Ground, e: &Exit, sorts: &[Sort], rng: &mut Rng, sprigs: &mut Vec<Sprig>) {
    for (row, down) in [(e.ceiling, 1.0f32), (e.floor, -1.0)] {
        let i = at(e.x as usize, (row - f32::from(down > 0.0)) as usize);
        if !g.solid(i) || matches!(g.matter(i).made, Made::Frozen | Made::Crystal) { continue; }
        let Some(sort) = suited(g, sorts, e.x, down > 0.0) else { continue };
        for _ in 0..3 + (9.0 * e.flow) as usize {
            let off = (6.0 + 22.0 * e.flow) * (rng.unit() - rng.unit());
            let x = (e.x + off).clamp(3.0, W as f32 - 4.0);
            let Some(y) = (-12..=12i32).map(|d| row as i32 + d).find(|y| { let (y, on) = (*y, *y - down as i32); y > 2 && on > 2 && y < H as i32 - 3 && on < H as i32 - 3 && g.open(at(x as usize, y as usize)) && g.solid(at(x as usize, on as usize)) }) else { continue };
            let near = 1.0 - (off / (6.0 + 22.0 * e.flow)).abs();
            let tall = (LARGEST_FED_BY_A_SEEP_CELLS * e.flow.sqrt() * near * rng.range(0.35, 1.0)).min(SHARE_OF_A_FALL_A_GROWTH_MAY_FILL * (e.floor - e.ceiling));
            if tall < 1.5 { continue; }
            sprigs.push(Sprig { x, y: (y - down as i32) as f32 + 0.5, up: (0.0, down), tall, sort, shape: SHAPES_PER_SORT + (rng.unit() * LARGE_SHAPES_PER_SORT as f32) as usize % LARGE_SHAPES_PER_SORT, face: false });
        }
    }
}

impl Small {
    pub fn plant_of(&self, s: &Sprig) -> crate::brush::Plant {
        const HARDNESS_OF_THE_STIFFEST_SMALL_PLANT: f32 = 0.5;
        const STIFFEST_HABIT: f32 = 5.0;
        crate::brush::Plant::of_sprig(s, &self.shapes[s.sort][s.shape], HARDNESS_OF_THE_STIFFEST_SMALL_PLANT * self.sorts[s.sort].habit.stiff / STIFFEST_HABIT)
    }

    pub fn settle(g: &Ground, foliage: &[Foliage], (x0, y0): (usize, usize)) -> Self {
        let mut rng = Rng::new(g.seed ^ 0x510);
        let sorts = Sort::of_world(&mut rng);
        let shapes = sorts.iter().map(|s| (0..SHAPES_PER_SORT + LARGE_SHAPES_PER_SORT).map(|k| shape(s, if k < SHAPES_PER_SORT { 1 } else { 6 }, &mut rng)).collect()).collect();
        let spots = spots(g);
        let held = spread(g.seed, &sorts, &spots);
        let mut sprigs = vec![];
        for (s, (sort, k)) in spots.iter().zip(&held).filter(|(_, (_, k))| *k > WEAKEST_THAT_STANDS) {
            let mut rng = Rng::of_place(g.seed ^ 0x511 ^ (s.face as u64) << 40 ^ ((s.up.1 > 0.0) as u64) << 41, (s.x, s.y));
            let t = &sorts[*sort];
            let apart = t.tall_cells * t.close;
            let room = if s.face { (BLOCK_CELLS as f32 / apart).sq() } else { BLOCK_CELLS as f32 / apart };
            let many = (room.min(3.0) + rng.unit()) as usize;
            for _ in 0..many {
                let along = BLOCK_CELLS as f32 * (rng.unit() - 0.5);
                let (x, y) = if s.face { (s.x + along, s.y + BLOCK_CELLS as f32 * (rng.unit() - 0.5)) } else { (s.x - s.up.1 * along, s.y + s.up.0 * along) };
                let tall = t.tall_cells * k.min(1.0) * (1.0 + HEIGHT_ADDED_BY_A_SEEP * s.fed) * 4.0f32.powf(rng.unit() * rng.unit() - 0.35);
                let turned = if t.hangs { 0.7 } else { -0.7 };
                let up = (s.up.0 + 0.5 * (rng.unit() - 0.5), s.up.1 + if s.up.1 * turned > -0.3 { turned } else { 0.0 });
                let l = up.0.hypot(up.1).max(1e-3);
                sprigs.push(Sprig { x, y, up: (up.0 / l, up.1 / l), tall, sort: *sort, shape: (rng.unit() * SHAPES_PER_SORT as f32) as usize % SHAPES_PER_SORT, face: s.face });
            }
        }
        let kept = MOST_SPRIGS as f32 / sprigs.len().max(1) as f32;
        if kept < 1.0 { sprigs.retain(|s| Rng::of_place(g.seed ^ 0x514, (s.x, s.y)).unit() < kept); }
        for e in &g.seep.exits { fed_by(g, e, &sorts, &mut Rng::of_place(g.seed ^ 0x515, (e.x, e.ceiling)), &mut sprigs); }
        sprigs.sort_by(|a, b| b.tall.total_cmp(&a.tall));
        let seen = |t: &Twig| Twig { x: t.x - x0 as f32, y: t.y - y0 as f32, ..*t };
        let inside = |t: &Twig| t.x > -20.0 && t.y > -20.0 && t.x < W as f32 + 20.0 && t.y < H as f32 + 20.0;
        let foliage = foliage.iter().map(|f| Foliage { leaf: f.leaf, twigs: f.twigs.iter().map(seen).filter(inside).collect() }).collect();
        let strands = crate::curtain::hang(g, &sorts);
        Small { sorts, shapes, sprigs, foliage, strands }
    }

    pub fn tell(&self) -> String {
        let mut each = vec![0; self.sorts.len()];
        for s in &self.sprigs { each[s.sort] += 1; }
        let tall: Vec<f32> = self.sprigs.iter().map(|s| s.tall).collect();
        let at = |f: f32| tall.get((tall.len() as f32 * f) as usize).copied().unwrap_or(0.0);
        format!("{} sprigs of {} sorts, tallest {:.1}, middle {:.1}, a tenth under {:.1} cells; {} leafy twigs", tall.len(), each.iter().filter(|n| **n > 20).count(), at(0.0), at(0.5), at(0.9), self.foliage.iter().map(|f| f.twigs.len()).sum::<usize>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grown(seed: u64) -> &'static Ground { crate::tests::plain_ground(seed) }

    #[test]
    fn small_life_covers_every_world_in_several_sorts() {
        for seed in [5, 28, 405, 521] {
            let small = &grown(seed).small;
            let mut each = vec![0; small.sorts.len()];
            for s in &small.sprigs { each[s.sort] += 1; }
            assert!(small.sprigs.len() > 400 && each.iter().filter(|n| **n > 20).count() >= 3, "seed {seed}: {}", small.tell());
        }
    }

    #[test]
    fn neighbours_are_mostly_of_one_sort() {
        let small = &grown(405).small;
        let near = |a: &Sprig, b: &Sprig| (a.x - b.x).hypot(a.y - b.y) < 5.0;
        let (mut kin, mut all) = (0, 0);
        for a in small.sprigs.iter().step_by(17) { for b in small.sprigs.iter().filter(|b| near(a, b)) { all += 1; kin += usize::from(a.sort == b.sort); } }
        assert!(2 * kin > all, "{kin} of {all}");
    }
}
