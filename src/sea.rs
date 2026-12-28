use crate::body::Form;
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::growth::{grow, Habit};
use crate::history::Made;
use crate::law::{adapt, Powers};
use crate::rng::{fbm, hash, noise, Rng};
use crate::small::off_the_surface;
use crate::swing::{self, Round, Stem};
use crate::touch::Touch;
use crate::wind::Wind;
use std::collections::{HashMap, VecDeque};
use std::f32::consts::TAU;

const FEWEST_CELLS_THAT_HOLD_LIFE: usize = 24;
const ROUNDS_OF_SETTLING: usize = 60;
const STEEPEST_SILT: f32 = 0.22;
const STEEPEST_GRIT: f32 = 0.55;
const LARGEST_STEP_BETWEEN_FLOORS: usize = 9;
const MOST_OF_THE_ROOM_SILT_FILLS: f32 = 0.30;
const DEPTH_A_SURGE_REACHES_CELLS: f32 = 45.0;
const SURGE_LEFT_IN_THE_DEEP: f32 = 0.30;
const SURGE_IN_A_POOL: f32 = 0.10;
const PATCH_CELLS: usize = 3;
const A_STAND_IS_WIDE_CELLS: f32 = 38.0;
const FOOD_THAT_MAKES_A_FULL_STAND: f32 = 1.1;
const YOUNGEST_OVER_FULL_SIZE: f32 = 0.20;
const OLDEST_OVER_FULL_SIZE: f32 = 1.30;
const FEWEST_SORTS: usize = 22;
const SORTS_HELD_BY_THE_SURFACE: usize = 5;
const LOOSE_SORTS: usize = 16;
const SORTS_ADDED_BY_CHANCE: f32 = 6.0;
const DRAWS_PER_SORT: usize = 16;
const SHORTEST_CELLS: f32 = 1.1;
const TALLEST_CELLS: f32 = 330.0;
const SMALLEST_LOOSE_CELLS: f32 = 2.0;
const LARGEST_LOOSE_CELLS: f32 = 130.0;
const LARGEST_LOOSE_BEHIND_CELLS: f32 = 700.0;
const SHARE_OF_THE_WATER_LOOSE_LIFE_FILLS: f32 = 0.30;
const SHARE_OF_EACH_LAYER_BEHIND_LOOSE_LIFE_FILLS: f32 = 0.45;
const SILHOUETTE_OVER_ITS_SQUARE: f32 = 0.25;
const MOST_LOOSE_IN_A_LAYER: usize = 9_000;
const MOST_TRIES_OVER_EVENLY_SPREAD: f32 = 8.0;
const HEIGHT_FOOD_RISES_FROM_THE_FLOOR_CELLS: f32 = 80.0;
const SMALL_LIFE_STAYS_BEHIND_CELLS: f32 = 9.0;
const CLOUDS_OF_FOOD_ARE_WIDE_CELLS: f32 = 110.0;
const SWARMS_ARE_WIDE_CELLS: f32 = 46.0;
const SWARMS_ARE_LONGER_THAN_HIGH: f32 = 2.4;
const SHELTER_REACHES_CELLS: f32 = 12.0;
const DRAWN_BY_CURRENT_WHEN_TINY: f32 = 3.0;
const DRAWN_BY_CURRENT_WHEN_LARGE: f32 = 0.5;
const RANKS_ON_A_FAR_SLOPE: usize = 7;
const UNDERSTORY_CELLS: f32 = 26.0;
const TURF_CELLS: f32 = 6.0;
const SHARE_OF_THE_WATER_A_STAND_FILLS: f32 = 0.86;
const ROUNDS_OF_SPREADING: usize = 12;
const WEAKEST_THAT_STANDS: f32 = 0.16;
const GROWTH_FROM_A_FULL_MEAL: f32 = 2.7;
const DRIFT_THAT_SINKS_TO_STILL_WATER: f32 = 0.60;
const SHAPES_PER_SORT: usize = 8;
const MOST_HOLDERS: usize = 6_000;
const MOST_RIDERS: usize = 3_000;
const SMALLEST_WATER_WITH_LOOSE_LIFE_CELLS: usize = 400;
const SHORTEST_HOST_CELLS: f32 = 14.0;
const LARGEST_RIDER_OVER_ITS_HOST: f32 = 0.24;
const MOST_SITES_IN_ONE_SHAPE: f32 = 320.0;
const SHALLOWEST_SEA_WITH_A_FAR_SIDE_CELLS: f32 = 40.0;
const TURN_OF_THE_MOST_SUPPLE: f32 = 3.4;
const FARTHEST_LEAN: f32 = 0.9;
const WATER_METRES_A_SECOND_OF_ONE_PUSH: f32 = 0.65;
const HALF_AS_QUICK_THIS_CLOSE_TO_THE_FLOOR_CELLS: f32 = 30.0;
const THINNEST_STEM_CELLS: f32 = 0.13;
const MOST_AT_ONCE: usize = 6;

#[derive(Clone, Debug, Default)]
pub struct Water { pub cells: usize, pub open: f32, pub carries: f32, pub surface: usize, pub in_rock: bool }

#[derive(Clone, Copy, Debug)]
pub struct Floor { pub x: usize, pub y: usize, pub water: usize, pub room: f32, pub deep: f32, pub piled: f32, pub fine: f32, pub feeds: f32, pub beside: [Option<u32>; 2] }

impl Floor { pub fn top(&self) -> f32 { self.y as f32 - self.piled } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End { Bare, Bead, Fringe, Blade, Cup }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold { Ground, Surface, Loose }

#[derive(Clone, Copy, Debug)]
pub struct Sort { pub hold: Hold, pub bulk: f32, pub beats: f32, pub together: f32, pub habit: Habit, pub form: Form, pub tall_cells: f32, pub stony: f32, pub strand: f32, pub eats_drift: f32, pub holds_rock: f32, pub close: f32, pub stout: f32, pub end: End, pub leafy: f32, pub leaf_over_tall: f32, pub own_light: f32 }

impl Sort {
    fn born(hold: Hold, size: f32, lime: f32, night: f32, rng: &mut Rng) -> Self {
        let strand = rng.unit();
        let stony = (0.55 * lime + rng.unit() - 0.45 * strand).clamp(0.0, 1.0) * if hold == Hold::Ground { 1.0 } else { 0.35 };
        let mut habit = Habit::born(rng);
        habit.greed += 2.2 * strand.sq();
        habit.stiff += 5.0 * strand.sq();
        habit.sinks = -rng.range(0.5, 1.6) - 1.8 * strand;
        habit.curl *= 1.0 - 0.8 * strand;
        habit.lattice *= stony;
        let (least, most) = match hold { Hold::Ground => (SHORTEST_CELLS, TALLEST_CELLS), Hold::Surface => (4.0, 0.5 * TALLEST_CELLS), Hold::Loose => (SMALLEST_LOOSE_CELLS, LARGEST_LOOSE_CELLS) };
        let massive = if hold == Hold::Ground { 0.15 } else { 0.55 };
        Sort {
            hold, bulk: if rng.unit() < massive { rng.range(0.35, 1.0) } else { 0.0 }, beats: rng.unit(), together: rng.unit(),
            habit, form: Form::born(rng), stony, strand,
            tall_cells: least * (most / least).powf(size) * (1.0 - 0.45 * stony),
            eats_drift: rng.unit(), holds_rock: (0.65 * stony + 0.6 * rng.unit()).min(1.0),
            close: rng.range(0.10, 0.5) + 0.35 * (1.0 - strand),
            stout: (0.5 + 1.3 * stony) * 2.4f32.powf(rng.unit() - 0.4),
            end: [End::Bare, End::Bead, End::Fringe, End::Blade, End::Cup][(rng.unit() * 5.0) as usize % 5],
            leafy: ((rng.unit() - 0.25) * 1.4).max(0.0) * (1.0 - 0.8 * stony),
            leaf_over_tall: 0.02 + 0.10 * rng.unit().sq(),
            own_light: 0.0,
        }.that_lives_in_the_dark(night)
    }

    fn unlike(&self, o: &Self) -> f32 {
        self.habit.unlike(&o.habit) + 2.4 * (self.form.hue - o.form.hue).abs() + 1.2 * (self.strand - o.strand).abs() + 1.2 * (self.stony - o.stony).abs()
            + 1.5 * (self.bulk - o.bulk).abs() + 0.8 * (self.eats_drift - o.eats_drift).abs() + 0.8 * (self.leafy - o.leafy).abs() + 0.7 * f32::from(self.end != o.end)
    }

    fn of_world(seed: u64, lime: f32, night: f32) -> Vec<Self> {
        let mut rng = Rng::new(seed ^ 0x5EA);
        let many = FEWEST_SORTS + (SORTS_ADDED_BY_CHANCE * rng.unit()) as usize;
        let mut sorts: Vec<Sort> = vec![];
        for (hold, k, many) in [(Hold::Ground, many), (Hold::Surface, SORTS_HELD_BY_THE_SURFACE), (Hold::Loose, LOOSE_SORTS)].into_iter().flat_map(|(hold, many)| (0..many).map(move |k| (hold, k, many))) {
            let size = (k as f32 + rng.unit()) / many as f32;
            let apart = |s: &Sort| sorts.iter().map(|o| s.unlike(o)).fold(f32::MAX, f32::min);
            let next = (0..DRAWS_PER_SORT).map(|_| Sort::born(hold, size, lime, night, &mut rng)).max_by(|a, b| apart(a).total_cmp(&apart(b))).expect("at least one draw");
            sorts.push(next);
        }
        sorts
    }

    fn that_lives_in_the_dark(self, night: f32) -> Self { Sort { own_light: (((self.form.glow - 0.45 + 0.40 * night) * 2.0).max(0.0) * self.eats_drift.max(0.8 * night)).min(1.0), ..self } }

    pub fn supple(&self) -> f32 { (1.0 - self.stony).sq() * (0.35 + 0.65 * self.strand) }

    fn food(&self, s: &Spot) -> f32 {
        let carried = s.light * (1.0 - self.eats_drift) + s.drift * self.eats_drift * (1.0 + 0.5 * self.own_light * (1.0 - s.light));
        let holds = if s.silt { 1.05 - self.holds_rock } else { 0.15 + 0.85 * self.holds_rock };
        let faces = if s.up.1 < -0.2 { 1.0 } else if self.tall_cells < 0.5 * UNDERSTORY_CELLS { 0.4 + 0.6 * self.holds_rock } else if s.up.1 > 0.2 { 0.9 * self.strand } else { 0.35 * self.holds_rock };
        GROWTH_FROM_A_FULL_MEAL * s.feeds * carried * holds * faces
    }
}

#[derive(Clone, Copy, Debug)]
struct Spot { x: f32, y: f32, up: (f32, f32), room: f32, silt: bool, feeds: f32, light: f32, drift: f32, water: usize, patch: usize }

#[derive(Clone, Debug, Default)]
pub struct Shape { pub from: Vec<u16>, pub at: Vec<(f32, f32)>, pub r: Vec<f32>, pub ends: Vec<bool>, pub braces: Vec<(u16, u16)> }

impl Shape {
    fn grown(sort: &Sort, tall: f32, rng: &mut Rng) -> Self {
        let most = ((8.0 + 1.6 * tall * (1.3 - 0.8 * sort.strand)) * rng.range(0.7, 1.2)).clamp(6.0, MOST_SITES_IN_ONE_SHAPE) as usize;
        let all_round = sort.hold == Hold::Loose && sort.bulk == 0.0;
        let links = grow((0.0, 0.0), &sort.habit, most, 1.0, |_, y| all_round || y < 0.0, rng);
        let far = links.iter().map(|l| if all_round { 2.0 * l.b.0.hypot(l.b.1) } else { (0.8 * l.b.0.abs()).max(-l.b.1) }).fold(1.0, f32::max);
        let key = |p: (f32, f32)| (p.0.to_bits(), p.1.to_bits());
        let mut site = HashMap::from([(key((0.0, 0.0)), 0u16)]);
        let mut s = Shape { from: vec![0], at: vec![(0.0, 0.0)], r: vec![links.first().map_or(0.1, |l| l.r) / far], ends: vec![false], braces: vec![] };
        for l in &links {
            let from = site[&key(l.a)];
            if let Some(met) = site.get(&key(l.b)) { s.braces.push((from, *met)); continue; }
            site.insert(key(l.b), s.at.len() as u16);
            s.from.push(from);
            s.at.push((l.b.0 / far, l.b.1 / far));
            s.r.push(l.r / far);
            s.ends.push(true);
        }
        for i in 1..s.from.len() { let from = s.from[i] as usize; s.ends[from] = false; }
        s
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Holder { pub x: f32, pub y: f32, pub up: (f32, f32), pub tall: f32, pub sort: usize, pub shape: usize, pub host: Option<(u32, u16)>, pub near_the_eye: bool, pub in_rock: bool, pub luck: f32, pub nth: u32 }

impl Holder {
    fn wanders(&self, sort: &Sort, round: f32, sec: f32) -> (f32, f32) {
        let rounds = self.rounds(sort, round);
        let far = (1.2 + 0.9 * self.tall.sqrt()) / rounds.sqrt();
        let turn = TAU * (sec * rounds / round + self.luck);
        (far * turn.cos(), 0.35 * far * turn.sin() - 0.05 * sort.beats * self.tall * self.beat(round, sec).sin())
    }

    fn rounds(&self, sort: &Sort, round: f32) -> f32 {
        const ROUNDS_OF_THE_SMALLEST_IN_EIGHT_SECONDS: f32 = 5.0;
        const FEWER_THE_LARGER: f32 = 0.4;
        const SLOWEST_AND_QUICKEST_OF_A_SIZE: [f32; 2] = [0.6, 1.6];
        const SLOWED_BY_A_STONY_BODY: f32 = 0.5;
        let [slow, quick] = SLOWEST_AND_QUICKEST_OF_A_SIZE;
        let own = slow + (quick - slow) * 0.5 * (sort.beats + another_luck(self.luck));
        let rounds = ROUNDS_OF_THE_SMALLEST_IN_EIGHT_SECONDS * self.tall.max(1.0).powf(-FEWER_THE_LARGER) * own * (1.0 - SLOWED_BY_A_STONY_BODY * sort.stony);
        (rounds * round / crate::wind::ROUND_SECONDS).round().max(1.0)
    }

    pub fn beat(&self, round: f32, sec: f32) -> f32 { TAU * (sec * whole_beats(self.tall, round) / round + another_luck(self.luck)) }
}

fn another_luck(luck: f32) -> f32 { (luck * 97.31).fract() }

pub fn whole_beats(tall: f32, round: f32) -> f32 { (round * 1.1 / tall.max(1.0).powf(0.35)).round().max(1.0) }

pub fn round_of(wind: &Wind) -> f32 { if wind.round_seconds > 0.0 { wind.round_seconds } else { crate::wind::ROUND_SECONDS } }

#[derive(Clone, Copy, Debug)]
pub struct Bubble { pub x: f32, pub from: f32, pub to: f32, pub r: f32, every: f32, luck: f32 }

impl Bubble {
    fn cells_per_second(&self) -> f32 { 16.0 * (self.r / 0.3).sqrt() }

    pub fn seconds_to_the_top(&self) -> f32 { (self.from - self.to) / self.cells_per_second() }

    pub fn first_and_every(&self, round: f32) -> (f32, f32) {
        let every = round / (round / self.every).round().max(1.0);
        (self.luck * every, every)
    }

    pub fn rising(&self, sec: f32, round: f32) -> Vec<(f32, f32, f32)> {
        let (first, every) = self.first_and_every(round);
        let takes = self.seconds_to_the_top();
        let since = (sec - first).rem_euclid(every);
        (0..(takes / every).ceil() as usize).map(|k| since + k as f32 * every).filter(|t| *t < takes).map(|t| {
            let up = t * self.cells_per_second();
            (self.x + (0.4 + 0.02 * up).min(1.6) * (TAU * (1.3 * t + self.luck)).sin(), self.from - up, self.r * (1.0 + 0.004 * up))
        }).collect()
    }
}

#[derive(Clone, Default)]
pub struct FarSide { pub away: f32, pub smaller: f32, pub row: Vec<f32>, pub holders: Vec<Holder>, pub loose: Vec<Holder>, pub cells: Vec<usize> }

#[derive(Clone, Default)]
pub struct Sea { pub water_of: Vec<u16>, pub waters: Vec<Water>, pub floors: Vec<Floor>, pub deep: Vec<f32>, pub sorts: Vec<Sort>, pub shapes: Vec<Shape>, pub holders: Vec<Holder>, pub loose: Vec<Holder>, pub feeds: [f32; 5], pub far_sides: Vec<FarSide>, pub bubbles: Vec<Bubble>, pub silt: [f32; 3] }

#[derive(Clone, Default)]
pub struct Pose { pub at: Vec<(f32, f32)>, pub turn: Vec<f32> }

pub struct Sway<'a> { pub wind: &'a Wind, pub touch: &'a Touch, pub leans: &'a Leans, pub sec: f32 }

#[derive(Clone, Default)]
pub struct Leans { of_each: Vec<Lean>, comes_round: bool }

#[derive(Clone, Default)]
struct Lean { over_time: Vec<f32>, tip_follows_after_seconds: f32 }

impl Leans {
    pub fn of(g: &Ground, sea: &Sea, wind: &Wind, secs: f32) -> Self {
        let comes_round = wind.round_seconds > 0.0;
        let many = (secs * swing::LOOKS_PER_SECOND).round().max(1.0) as usize;
        let (untouched, upright) = (Touch::default(), Leans::default());
        let near = sea.holders.iter().chain(&sea.loose).map(|h| (h, 1.0));
        let far = sea.far_sides.iter().flat_map(|side| side.holders.iter().chain(&side.loose).map(|h| (h, side.smaller)));
        let all: Vec<(&Holder, f32)> = near.chain(far).collect();
        let metres = crate::wind::metres_per_cell(g);
        let share = all.len().div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get()).min(MOST_AT_ONCE)).max(1);
        let lean = |(h, smaller): &(&Holder, f32)| {
            let touch = if *smaller < 1.0 { &untouched } else { &*wind.touch };
            sea.lean(h, *smaller, metres, comes_round, many, &|sec| Sway { wind, touch, leans: &upright, sec })
        };
        let of_each = std::thread::scope(|t| {
            let parts: Vec<_> = all.chunks(share).map(|part| t.spawn(|| part.iter().map(lean).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().expect("every stem leans")).collect()
        });
        Leans { of_each, comes_round }
    }

    fn at(&self, h: &Holder, share_of_the_way: f32, sec: f32) -> f32 {
        self.of_each.get(h.nth as usize).map_or(0.0, |l| swing::at(&l.over_time, sec - share_of_the_way * l.tip_follows_after_seconds, self.comes_round))
    }
}

fn gather_waters(g: &Ground) -> (Vec<u16>, Vec<Water>) {
    let mut of = vec![0u16; N];
    let mut waters = vec![];
    let mut in_rock = vec![false; N];
    for p in &g.seep.pools { in_rock[p.i] = true; }
    for first in 0..N {
        if of[first] != 0 || g.cell[first] != Cell::Water { continue; }
        let id = waters.len() as u16 + 1;
        let (mut line, mut w) = (VecDeque::from([first]), Water { surface: first / W, in_rock: in_rock[first], ..Default::default() });
        let (mut wet_ground, mut touches) = (0.0f32, 0.0f32);
        of[first] = id;
        while let Some(i) = line.pop_front() {
            w.cells += 1;
            w.open += 1.0 - g.shut[i].min(1.0);
            let (x, y) = (i % W, i / W);
            for (ok, n) in [(x > 0, i.wrapping_sub(1)), (x + 1 < W, i + 1), (y > 0, i.wrapping_sub(W)), (y + 1 < H, i + W)] {
                if !ok { continue; }
                if g.solid(n) { wet_ground += g.matter(n).feed; touches += 1.0; }
                if of[n] == 0 && g.cell[n] == Cell::Water { of[n] = id; line.push_back(n); }
            }
        }
        w.open /= w.cells as f32;
        let washed_in = 0.45 + 0.75 * g.land.wet;
        let dissolved = 0.6 + wet_ground / touches.max(1.0);
        w.carries = (washed_in * dissolved * if w.in_rock { 0.7 } else { 1.0 }).min(1.5);
        waters.push(w);
        if waters.len() == u16::MAX as usize - 1 { break; }
    }
    (of, waters)
}

pub fn depths(g: &Ground) -> Vec<f32> {
    let mut deep = vec![0.0f32; N];
    for i in W..N { if g.cell[i] == Cell::Water && g.cell[i - W] == Cell::Water { deep[i] = deep[i - W] + 1.0; } }
    for y in 0..H { let mut x = 0; while x < W {
        let a = x;
        while x < W && g.cell[at(x, y)] == Cell::Water { x += 1; }
        let most = (a..x).map(|q| deep[at(q, y)]).fold(0.0, f32::max);
        for q in a..x { deep[at(q, y)] = most; }
        x += 1;
    } }
    deep
}

fn floors(g: &Ground, of: &[u16], waters: &[Water], deep: &[f32]) -> Vec<Floor> {
    let mut floors = vec![];
    let mut on = vec![u32::MAX; N];
    for x in 0..W { for y in 2..H {
        let i = at(x, y);
        if !g.solid(i) || g.cell[i - W] != Cell::Water { continue; }
        let water = of[i - W] as usize - 1;
        if waters[water].cells < FEWEST_CELLS_THAT_HOLD_LIFE { continue; }
        let room = (1..=y).take_while(|d| g.cell[i - d * W] == Cell::Water).count() as f32;
        on[i] = floors.len() as u32;
        let m = g.matter(i);
        floors.push(Floor { x, y, water, room, deep: deep[i - W], piled: 0.0, fine: 0.5, feeds: m.feed, beside: [None; 2] });
    } }
    for f in &mut floors { for (side, x) in [(0, f.x.checked_sub(1)), (1, Some(f.x + 1).filter(|x| *x < W))] {
        let Some(x) = x else { continue };
        f.beside[side] = (0..=LARGEST_STEP_BETWEEN_FLOORS).flat_map(|d| [f.y.saturating_sub(d), (f.y + d).min(H - 1)]).map(|y| on[at(x, y)]).find(|n| *n != u32::MAX);
    } }
    floors
}

fn surge(open: f32, deep: f32) -> f32 { (SURGE_LEFT_IN_THE_DEEP + (1.0 - SURGE_LEFT_IN_THE_DEEP) * (-deep / DEPTH_A_SURGE_REACHES_CELLS).exp()) * open.max(SURGE_IN_A_POOL) }

fn richness(seed: u64, x: f32, y: f32) -> f32 { (0.15 + 1.9 * (fbm(seed ^ 0x5EB, x / 120.0, y / 90.0) - 0.2)).clamp(0.05, 1.5) }

fn settle_silt(g: &Ground, waters: &[Water], floors: &mut [Floor]) {
    let mut rng = Rng::new(g.seed ^ 0x5EC);
    let world_drops_cells = 5.0 + 26.0 * rng.unit() * g.zoom.clamp(0.5, 1.4);
    let falls: Vec<f32> = floors.iter().map(|f| {
        let still = 1.0 - 0.75 * surge(waters[f.water].open, f.deep);
        world_drops_cells * still * waters[f.water].carries * (0.35 + 0.8 * richness(g.seed ^ 1, f.x as f32, f.y as f32)) / ROUNDS_OF_SETTLING as f32
    }).collect();
    for _ in 0..ROUNDS_OF_SETTLING {
        for (f, more) in floors.iter_mut().zip(&falls) { f.piled += more; }
        for _ in 0..2 {
            let mut moved = vec![0.0f32; floors.len()];
            for (n, f) in floors.iter().enumerate() {
                let steepest = STEEPEST_SILT + (STEEPEST_GRIT - STEEPEST_SILT) * g.matter(at(f.x, f.y)).hard;
                for side in f.beside {
                    match side {
                        Some(o) => {
                            let over = floors[o as usize].top() - f.top() - steepest;
                            if over > 0.0 { let slides = (0.35 * over).min(0.45 * f.piled); moved[n] -= slides; moved[o as usize] += slides; }
                        }
                        None if f.x > 0 && f.x + 1 < W => moved[n] -= 0.10 * f.piled,
                        None => {}
                    }
                }
            }
            for (f, m) in floors.iter_mut().zip(moved) { f.piled = (f.piled + m).clamp(0.0, MOST_OF_THE_ROOM_SILT_FILLS * f.room); }
        }
    }
    for f in floors.iter_mut() {
        let moved_by_water = surge(waters[f.water].open, f.deep);
        f.fine = (1.05 - 0.9 * moved_by_water + 0.04 * f.piled).clamp(0.0, 1.0);
        let brought = f.fine * (0.12 * f.piled).min(0.6) * waters[f.water].carries;
        f.feeds = ((0.12 + 0.75 * f.feeds + brought) * (0.25 + 1.1 * richness(g.seed ^ 2, f.x as f32, f.y as f32))).min(1.4);
    }
}

fn spots(g: &Ground, of: &[u16], waters: &[Water], deep: &[f32], floors: &[Floor]) -> Vec<Spot> {
    let across = W / PATCH_CELLS;
    let silted: HashMap<usize, &Floor> = floors.iter().map(|f| (at(f.x, f.y), f)).collect();
    let mut taken = vec![false; across * (H / PATCH_CELLS + 1) + across];
    let mut out = vec![];
    for i in 3 * W..N - 3 * W {
        let (x, y) = (i % W, i / W);
        if !g.solid(i) || x < 3 || x + 3 >= W { continue; }
        let Some(open) = [i - W, i - 1, i + 1, i + W].into_iter().find(|n| g.cell[*n] == Cell::Water) else { continue };
        let water = of[open] as usize - 1;
        let patch = y / PATCH_CELLS * across + (x / PATCH_CELLS).min(across - 1);
        if waters[water].cells < FEWEST_CELLS_THAT_HOLD_LIFE || taken[patch] { continue; }
        let floor = silted.get(&i);
        let piled = floor.map_or(0.0, |f| f.piled);
        if piled <= 1.0 && matches!(g.matter(i).made, Made::Frozen) { continue; }
        let up = if piled > 1.0 { (0.0, -1.0) } else { off_the_surface(g, x as f32 + 0.5, y as f32 + 0.5, 3) };
        if up == (0.0, 0.0) { continue; }
        taken[patch] = true;
        let away = |d: usize| { let (a, b) = (x as f32 + 0.5 + up.0 * d as f32, y as f32 + 0.5 + up.1 * d as f32 - piled); a > 1.0 && b > 1.0 && a < W as f32 - 1.0 && b < H as f32 - 1.0 && g.cell[at(a as usize, b as usize)] == Cell::Water };
        let room = (2..200).take_while(|d| away(*d)).count() as f32 + 1.0;
        let bare = (0.10 + 0.8 * g.matter(i).feed) * (0.3 + 1.0 * richness(g.seed ^ 2, x as f32, y as f32));
        let w = &waters[water];
        let drift = w.carries * (0.25 + 0.75 * richness(g.seed ^ 3, x as f32, y as f32)) * (DRIFT_THAT_SINKS_TO_STILL_WATER + 0.7 * surge(w.open, deep[open]));
        out.push(Spot { x: x as f32 + 0.5, y: y as f32 + 0.5 - piled, up, room, silt: piled > 1.0, feeds: 0.18 + floor.map_or(bare, |f| f.feeds), light: (1.25 * g.light[open]).min(1.0), drift, water, patch });
    }
    out
}

#[derive(Clone, Copy)]
struct Held { sort: usize, holds: f32, vigour: f32 }

fn spread(seed: u64, tier: u64, sorts: &[Sort], in_tier: &[usize], spots: &[Spot]) -> Vec<Held> {
    let many = in_tier.len();
    let across = W / PATCH_CELLS;
    let place: HashMap<usize, usize> = spots.iter().enumerate().map(|(n, s)| (s.patch, n)).collect();
    let beside: Vec<Vec<usize>> = spots.iter().map(|s| (0..9).filter(|k| *k != 4).filter_map(|k| (s.patch + k / 3 * across + k % 3).checked_sub(across + 1)).filter_map(|p| place.get(&p).copied()).collect()).collect();
    let patchy = |k: usize, s: &Spot| {
        let stand = fbm(seed ^ 0x5ED ^ (k as u64) << 8, s.x / A_STAND_IS_WIDE_CELLS, s.y / A_STAND_IS_WIDE_CELLS);
        (0.30 + 6.0 * (stand - 0.38)).clamp(0.02, 1.7)
    };
    let food: Vec<f32> = spots.iter().flat_map(|s| in_tier.iter().map(move |k| sorts[*k].food(s) * patchy(*k, s))).collect();
    let mut k: Vec<f32> = (0..food.len()).map(|i| food[i] * hash(seed ^ 0x5EE ^ tier, (spots[i / many].patch * many + i % many) as i64, 0).sq().sq()).collect();
    for _ in 0..ROUNDS_OF_SPREADING {
        let was = k.clone();
        for (n, near) in beside.iter().enumerate() {
            let mut all = 0.0;
            for s in 0..many {
                let i = n * many + s;
                let from_beside = near.iter().map(|o| was[o * many + s]).sum::<f32>() / near.len().max(1) as f32;
                k[i] = adapt(was[i], food[i] * (was[i] + 1.2 * from_beside), 1.1, 1.4, 0.12);
                all += k[i];
            }
            if all > 1.0 { for s in 0..many { k[n * many + s] /= all; } }
        }
    }
    (0..spots.len()).map(|n| (0..many).map(|s| Held { sort: in_tier[s], holds: k[n * many + s], vigour: (food[n * many + s] / FOOD_THAT_MAKES_A_FULL_STAND).clamp(0.0, 1.0) }).fold(Held { sort: in_tier[0], holds: 0.0, vigour: 0.0 }, |m, v| if v.holds > m.holds { v } else { m })).collect()
}

struct Grower { rng: Rng, shapes: Vec<Shape>, shared: HashMap<usize, Vec<usize>> }

impl Grower {
    fn shape(&mut self, sort: usize, sorts: &[Sort], tall: f32) -> usize {
        if tall > UNDERSTORY_CELLS { self.shapes.push(Shape::grown(&sorts[sort], tall, &mut self.rng)); return self.shapes.len() - 1; }
        let ready = self.shared.get(&sort).map_or(0, Vec::len);
        if ready < SHAPES_PER_SORT {
            self.shapes.push(Shape::grown(&sorts[sort], tall.max(4.0), &mut self.rng));
            self.shared.entry(sort).or_default().push(self.shapes.len() - 1);
            return self.shapes.len() - 1;
        }
        self.shared[&sort][(self.rng.unit() * ready as f32) as usize % ready]
    }
}

fn stand(g: &Ground, sorts: &[Sort], waters: &[Water], spots: &mut [Spot], grower: &mut Grower) -> Vec<Holder> {
    let mut holders: Vec<Holder> = vec![];
    for (tier, (least, most)) in [(UNDERSTORY_CELLS, f32::MAX), (TURF_CELLS, UNDERSTORY_CELLS), (0.0, TURF_CELLS)].into_iter().enumerate() {
        let in_tier: Vec<usize> = (0..sorts.len()).filter(|k| sorts[*k].hold == Hold::Ground && (least..most).contains(&sorts[*k].tall_cells)).collect();
        if in_tier.is_empty() { continue; }
        let held = spread(g.seed, tier as u64, sorts, &in_tier, spots);
        let mut order: Vec<usize> = (0..spots.len()).filter(|n| held[*n].holds > WEAKEST_THAT_STANDS).collect();
        order.sort_by(|a, b| hash(g.seed ^ 0x5EF, spots[*a].patch as i64, tier as i64).total_cmp(&hash(g.seed ^ 0x5EF, spots[*b].patch as i64, tier as i64)));
        let first = holders.len();
        for n in order {
            let (s, Held { sort, vigour, .. }) = (spots[n], held[n]);
            let t = &sorts[sort];
            let age = grower.rng.unit().powf(2.1 - 1.2 * vigour);
            let tall = (t.tall_cells * YOUNGEST_OVER_FULL_SIZE * (OLDEST_OVER_FULL_SIZE / YOUNGEST_OVER_FULL_SIZE).powf(age) * (0.55 + 0.45 * vigour)).min(SHARE_OF_THE_WATER_A_STAND_FILLS * s.room);
            if tall < 0.8 { continue; }
            let apart = (t.close * (1.7 * (0.16f32).powf(vigour)) * grower.rng.range(0.5, 1.6)).max(0.05);
            let crowded = holders[first..].iter().any(|h| { let room = (apart * h.tall.min(tall)).max(0.8); (h.x - s.x).abs() < room && (h.x - s.x).hypot(h.y - s.y) < room });
            if crowded || holders.len() >= MOST_HOLDERS { continue; }
            let around = if tier == 2 { 1 + (grower.rng.unit() * 2.6) as usize } else { 1 };
            for _ in 0..around {
                let along = if tier == 2 { PATCH_CELLS as f32 * (grower.rng.unit() - 0.5) } else { 0.0 };
                let tilt = 0.35 * (grower.rng.unit() - 0.5);
                let up = (s.up.0 * 0.7 + tilt, s.up.1 * 0.7 - if s.up.1 < 0.3 { 0.45 * (1.0 - t.stony) + 0.1 } else { 0.0 });
                let l = up.0.hypot(up.1).max(1e-3);
                let shape = grower.shape(sort, sorts, tall);
                holders.push(Holder { x: s.x - s.up.1 * along, y: s.y + s.up.0 * along + 0.4, up: (up.0 / l, up.1 / l), tall: tall * if around > 1 { grower.rng.range(0.6, 1.2) } else { 1.0 }, sort, shape, host: None, near_the_eye: grower.rng.unit() < 0.18, in_rock: waters[s.water].in_rock, luck: grower.rng.unit(), nth: 0 });
            }
        }
        for s in spots.iter_mut() {
            let shaded: f32 = holders[first..].iter().filter(|h| (h.x - s.x).abs() < 0.35 * h.tall && h.tall > TURF_CELLS).map(|h| 0.10 + 0.25 * sorts[h.sort].leafy).sum::<f32>();
            s.light *= (-shaded).exp();
        }
    }
    holders
}

fn ride(sorts: &[Sort], holders: &mut Vec<Holder>, grower: &mut Grower) {
    let (mut next, own) = (0, holders.len());
    while next < holders.len() && holders.len() < own + MOST_RIDERS {
        let host = holders[next];
        next += 1;
        if host.tall < SHORTEST_HOST_CELLS { continue; }
        let fits: Vec<usize> = (0..sorts.len()).filter(|k| sorts[*k].hold == Hold::Ground && sorts[*k].tall_cells < LARGEST_RIDER_OVER_ITS_HOST * host.tall && *k != host.sort).collect();
        if fits.is_empty() { continue; }
        let settled = [0, 1].map(|_| fits[(grower.rng.unit() * fits.len() as f32) as usize % fits.len()]);
        let bare = grower.rng.unit();
        for site in 1..grower.shapes[host.shape].at.len() {
            let u = -grower.shapes[host.shape].at[site].1;
            let grown_over = (1.15 - u) * (1.0 - bare) * 0.55;
            if grower.rng.unit() > grown_over { continue; }
            let sort = settled[usize::from(grower.rng.unit() < 0.3)];
            let tall = (sorts[sort].tall_cells * grower.rng.range(0.4, 1.1)).min(LARGEST_RIDER_OVER_ITS_HOST * host.tall);
            let shape = grower.shape(sort, sorts, tall);
            let side = if grower.rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let up = (side * grower.rng.range(0.5, 1.0), -grower.rng.range(0.1, 0.8));
            let l = up.0.hypot(up.1);
            holders.push(Holder { x: host.x, y: host.y, up: (up.0 / l, up.1 / l), tall, sort, shape, host: Some((next as u32 - 1, site as u16)), near_the_eye: host.near_the_eye, in_rock: host.in_rock, luck: grower.rng.unit(), nth: 0 });
        }
    }
}

fn far_sides(g: &Ground, water_of: &[u16], waters: &[Water], floors: &[Floor], sorts: &[Sort], grower: &mut Grower) -> Vec<FarSide> {
    let Some((id, sea)) = waters.iter().enumerate().filter(|(_, w)| w.open > 0.45).max_by_key(|(_, w)| w.cells) else { return vec![] };
    let mut deep: Vec<f32> = floors.iter().filter(|f| f.water == id).map(|f| f.deep).collect();
    if deep.is_empty() { return vec![]; }
    deep.sort_by(f32::total_cmp);
    let usual = deep[deep.len() * 9 / 10];
    if usual < SHALLOWEST_SEA_WITH_A_FAR_SIDE_CELLS { return vec![]; }
    let standing: Vec<usize> = (0..sorts.len()).filter(|k| sorts[*k].hold == Hold::Ground && sorts[*k].tall_cells > 4.0).collect();
    if standing.is_empty() { return vec![]; }
    [(3u64, 0.80, 0.16, 0.58), (2, 0.64, 0.30, 0.78), (1, 0.46, 0.52, 1.00)].map(|(nth, away, smaller, sinks)| {
        let row: Vec<f32> = (0..W).map(|x| sea.surface as f32 + usual * (sinks + 0.55 * (fbm(g.seed ^ 0x5F0 ^ nth, x as f32 / (240.0 * smaller), nth as f32) - 0.5) + 0.05 * (fbm(g.seed ^ 0x5F1, x as f32 / 9.0, nth as f32) - 0.5))).collect();
        let mut holders = vec![];
        for rank in 0..RANKS_ON_A_FAR_SLOPE {
        let down = smaller * 9.0 * (rank as f32).powf(1.5);
        let mut x = 2.0f32;
        while x < W as f32 - 2.0 {
            let rich = (0.25 + richness(g.seed ^ 0x5F2 ^ nth, x / smaller.sqrt(), 40.0 * nth as f32 + down)) * sea.carries;
            let kind = (fbm(g.seed ^ 0x5F3 ^ nth, x / (150.0 * smaller), 0.0) * 1.6 * standing.len() as f32) as usize % standing.len();
            let sort = if grower.rng.unit() < 0.7 { standing[kind] } else { standing[(grower.rng.unit() * standing.len() as f32) as usize % standing.len()] };
            let y = row[x as usize] + down * grower.rng.range(0.8, 1.2);
            let tall = (sorts[sort].tall_cells * smaller * grower.rng.range(0.5, 1.2)).min(0.85 * (y - sea.surface as f32));
            x += (0.6 + sorts[sort].close * tall * 0.7) * grower.rng.range(0.6, 1.5) * (1.6 - rich.min(1.2)) * (1.0 + 0.35 * rank as f32);
            if grower.rng.unit() > rich * 1.1 || tall < 0.9 { continue; }
            let shape = grower.shape(sort, sorts, tall.min(UNDERSTORY_CELLS));
            holders.push(Holder { x, y: y + 0.4, up: (0.0, -1.0), tall, sort, shape, host: None, near_the_eye: false, in_rock: false, luck: grower.rng.unit(), nth: 0 });
        }
        }
        let cells = (0..N).filter(|i| water_of[*i] as usize == id + 1 && g.shut[*i] <= 0.5 && ((i / W) as f32) < row[i % W]).collect();
        FarSide { away, smaller, row, holders, loose: vec![], cells }
    }).into()
}

struct Plenty<'a> { g: &'a Ground, waters: &'a [Water], water_of: &'a [u16], deep: &'a [f32], rises: Vec<f32>, off: Vec<f32>, clouds: u64 }

impl<'a> Plenty<'a> {
    fn of(g: &'a Ground, waters: &'a [Water], water_of: &'a [u16], deep: &'a [f32], floors: &[Floor]) -> Self {
        let mut rises = vec![0.0f32; N];
        for f in floors { for up in 1..=(f.room as usize).min(f.y) { rises[at(f.x, f.y - up)] = f.feeds * (-(up as f32) / HEIGHT_FOOD_RISES_FROM_THE_FLOOR_CELLS).exp(); } }
        Plenty { g, waters, water_of, deep, rises, off: crate::seep::cells_from(|i| g.cell[i] != Cell::Water), clouds: g.seed ^ 0x5F6 }
    }

    fn at(&self, i: usize, eats_drift: f32) -> f32 {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let w = &self.waters[self.water_of[i] as usize - 1];
        let cloud = (0.35 + 2.6 * (fbm(self.clouds, x / CLOUDS_OF_FOOD_ARE_WIDE_CELLS, y / (0.6 * CLOUDS_OF_FOOD_ARE_WIDE_CELLS)) - 0.30)).clamp(0.08, 1.4);
        let light = (1.25 * self.g.light[i]).min(1.0);
        let drift = 0.45 + 0.55 * self.rises[i].min(1.0) + 0.25 * surge(w.open, self.deep[i]);
        ((0.2 + 0.8 * w.carries) * cloud * (light * (1.0 - eats_drift) + drift * eats_drift)).min(1.0)
    }

    fn gathers(&self, i: usize, tall: f32) -> f32 {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let bent = 30.0 * (noise(self.clouds ^ 1, x / 90.0, y / 60.0) - 0.5);
        let swarm = fbm(self.clouds ^ 2, (x + bent) / (SWARMS_ARE_WIDE_CELLS * SWARMS_ARE_LONGER_THAN_HIGH.sqrt()), (y + bent) / (SWARMS_ARE_WIDE_CELLS / SWARMS_ARE_LONGER_THAN_HIGH.sqrt()));
        let sheltered = 0.45 * (-self.off[i] / SHELTER_REACHES_CELLS).exp();
        let brought_together = (0.45 + 4.6 * (swarm - 0.47) + sheltered).clamp(0.02, 1.0);
        let large = ((tall / SMALLEST_LOOSE_CELLS).ln() / (0.5 * LARGEST_LOOSE_CELLS / SMALLEST_LOOSE_CELLS).ln()).clamp(0.0, 1.0);
        brought_together.powf(DRAWN_BY_CURRENT_WHEN_TINY + (DRAWN_BY_CURRENT_WHEN_LARGE - DRAWN_BY_CURRENT_WHEN_TINY) * large)
    }
}

fn set_adrift(plenty: &Plenty, cells: &[usize], (smaller, largest, share): (f32, f32, f32), sorts: &[Sort], grower: &mut Grower) -> Vec<Holder> {
    let loose: Vec<usize> = (0..sorts.len()).filter(|k| sorts[*k].hold == Hold::Loose).collect();
    let mut out = vec![];
    if cells.is_empty() { return out; }
    let deepest = cells.iter().map(|i| plenty.deep[*i]).fold(0.0, f32::max);
    for k in &loose {
        let s = &sorts[*k];
        let ladder = (s.tall_cells / SMALLEST_LOOSE_CELLS).ln() / (LARGEST_LOOSE_CELLS / SMALLEST_LOOSE_CELLS).ln();
        let usual = (SMALLEST_LOOSE_CELLS * (largest * smaller / SMALLEST_LOOSE_CELLS).powf(ladder.clamp(0.0, 1.0))).max(SMALLEST_LOOSE_CELLS);
        if usual > 0.9 * deepest { continue; }
        let tries = (share / loose.len() as f32 * cells.len() as f32 / (SILHOUETTE_OVER_ITS_SQUARE * usual.sq()) + grower.rng.unit()) as usize;
        let sampled = cells.iter().step_by(1 + cells.len() / 2000);
        let (fed, gathered) = sampled.fold((0.0f32, 0.0f32), |(a, b), i| { let p = plenty.at(*i, s.eats_drift); (a + p, b + p * plenty.gathers(*i, usual)) });
        let tries = (tries as f32 * (fed / gathered.max(1e-6)).min(MOST_TRIES_OVER_EVENLY_SPREAD)) as usize;
        let in_a_group = 1 + (0.25 * tries as f32 * s.together.cube() * grower.rng.unit()).min(60.0) as usize;
        let mut middle = 0;
        for n in 0..tries {
            if out.len() >= MOST_LOOSE_IN_A_LAYER { break; }
            if n % in_a_group == 0 { middle = cells[(grower.rng.unit() * cells.len() as f32) as usize % cells.len()]; }
            let wide = if in_a_group > 1 { usual * 1.1 * (in_a_group as f32).sqrt() } else { 0.0 };
            let (x, y) = ((middle % W) as f32 + 0.5 + wide * (grower.rng.unit() + grower.rng.unit() - 1.0), (middle / W) as f32 + 0.5 + 0.7 * wide * (grower.rng.unit() + grower.rng.unit() - 1.0));
            if x < 0.0 || y < 0.0 || x >= W as f32 || y >= H as f32 { continue; }
            let i = at(x as usize, y as usize);
            if plenty.water_of[i] != plenty.water_of[middle] || grower.rng.unit() > plenty.at(i, s.eats_drift) * plenty.gathers(i, usual) { continue; }
            let tall = usual * (0.45 * (grower.rng.unit() + grower.rng.unit() - 1.0)).exp();
            let tilt = 0.7 * (grower.rng.unit() - 0.5);
            let shape = grower.shape(*k, sorts, tall);
            out.push(Holder { x, y, up: (tilt.sin(), tilt.cos()), tall, sort: *k, shape, host: None, near_the_eye: grower.rng.unit() < if tall < SMALL_LIFE_STAYS_BEHIND_CELLS { 0.06 } else { 0.18 }, in_rock: plenty.waters[plenty.water_of[i] as usize - 1].in_rock, luck: grower.rng.unit(), nth: 0 });
        }
    }
    out.sort_by(|a, b| b.tall.total_cmp(&a.tall));
    out
}

fn hang_from_the_surface(g: &Ground, plenty: &Plenty, sorts: &[Sort], grower: &mut Grower) -> Vec<Holder> {
    let hung: Vec<usize> = (0..sorts.len()).filter(|k| sorts[*k].hold == Hold::Surface).collect();
    let mut out: Vec<Holder> = vec![];
    for i in W..N - W {
        if g.cell[i] != Cell::Water || g.cell[i - W] != Cell::Air || plenty.waters[plenty.water_of[i] as usize - 1].open < 0.2 { continue; }
        let (x, y) = ((i % W) as f32 + 0.5, (i / W) as f32);
        let room = (0..H - i / W).take_while(|d| g.cell[i + d * W] == Cell::Water).count() as f32;
        for k in &hung {
            let s = &sorts[*k];
            let raft = (4.0 * (fbm(g.seed ^ 0x5F7 ^ (*k as u64) << 8, x / 70.0, 0.0) - 0.46)).clamp(0.0, 1.0);
            if grower.rng.unit() > raft * plenty.at(i, 0.5 * s.eats_drift) * 2.2 / (1.0 + 0.45 * s.tall_cells) { continue; }
            let tall = (s.tall_cells * grower.rng.range(0.25, 1.2)).min(0.9 * room);
            if tall < 2.0 { continue; }
            let tilt = 0.25 * (grower.rng.unit() - 0.5);
            let shape = grower.shape(*k, sorts, tall);
            out.push(Holder { x, y: y + 0.2, up: (tilt.sin(), tilt.cos()), tall, sort: *k, shape, host: None, near_the_eye: grower.rng.unit() < 0.35, in_rock: false, luck: grower.rng.unit(), nth: 0 });
        }
    }
    out
}

fn bubbles(g: &Ground, waters: &[Water], floors: &[Floor], holders: &[Holder], sorts: &[Sort]) -> Vec<Bubble> {
    const MOST_THAT_BUBBLE: usize = 60;
    const LEAST_RISE_CELLS: f32 = 8.0;
    let mut rng = Rng::new(g.seed ^ 0x5F5);
    let mut out = vec![];
    let mut let_go = |x: f32, y: f32, often: f32, rng: &mut Rng| {
        if x < 2.0 || x > W as f32 - 3.0 || y < 2.0 || y > H as f32 - 2.0 || g.cell[at(x as usize, y as usize)] != Cell::Water { return; }
        let rises = (0..y as usize).take_while(|d| g.cell[at(x as usize, y as usize - d)] == Cell::Water).count() as f32;
        if rises > LEAST_RISE_CELLS && out.len() < MOST_THAT_BUBBLE { out.push(Bubble { x, from: y, to: y - rises + 1.0, r: 0.16 + 0.42 * rng.unit().cube(), every: often * rng.range(0.6, 1.8), luck: rng.unit() }); }
    };
    for h in holders.iter().filter(|h| h.host.is_none() && h.tall > 10.0) {
        let (x, y) = (h.x + 0.6 * h.tall * h.up.0, h.y + 0.6 * h.tall * h.up.1);
        let lit = g.light[at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1))];
        if rng.unit() < 0.35 * lit * (1.0 - sorts[h.sort].eats_drift) { let_go(x, y, 2.6, &mut rng); }
    }
    for f in floors.iter().filter(|f| f.piled > 2.0) { if rng.unit() < 0.012 * f.fine * f.feeds * waters[f.water].carries { let_go(f.x as f32 + 0.5, f.top() - 1.0, 1.3, &mut rng); } }
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Unevenness { pub many: usize, pub distances: f32, pub sizes: f32 }

pub fn unevenness(stand: &[(f32, f32, f32)]) -> Unevenness {
    if stand.len() < 8 { return Unevenness { many: stand.len(), ..Default::default() }; }
    let nearest: Vec<f32> = stand.iter().enumerate().map(|(n, a)| stand.iter().enumerate().filter(|(o, _)| *o != n).map(|(_, b)| (a.0 - b.0).hypot(a.1 - b.1)).fold(f32::MAX, f32::min)).collect();
    let spread = |v: &[f32]| { let mean = v.iter().sum::<f32>() / v.len() as f32; (v.iter().map(|x| (x - mean).sq()).sum::<f32>() / v.len() as f32).sqrt() / mean.max(1e-6) };
    Unevenness { many: stand.len(), distances: spread(&nearest), sizes: spread(&stand.iter().map(|s| s.2).collect::<Vec<_>>()) }
}

impl Sea {
    pub fn standing(&self) -> Vec<(f32, f32, f32)> { self.holders.iter().filter(|h| h.host.is_none() && self.sorts[h.sort].tall_cells > TURF_CELLS).map(|h| (h.x, h.y, h.tall)).collect() }

    pub fn settle(g: &Ground) -> Self {
        let (water_of, waters) = gather_waters(g);
        if waters.iter().all(|w| w.cells < FEWEST_CELLS_THAT_HOLD_LIFE) { return Sea::default(); }
        let deep = depths(g);
        let mut floors = floors(g, &water_of, &waters, &deep);
        if floors.is_empty() { return Sea::default(); }
        settle_silt(g, &waters, &mut floors);
        let under: Vec<&crate::history::Matter> = floors.iter().map(|f| g.matter(at(f.x, f.y))).collect();
        let mean = |of: &dyn Fn(&crate::history::Matter) -> f32| under.iter().map(|m| of(m)).sum::<f32>() / under.len() as f32;
        let lime = mean(&|m| m.solv);
        let silt = [0, 1, 2].map(|k| 0.55 * mean(&|m| m.tone[k]) + 0.25 * [104.0, 92.0, 74.0][k] + 0.20 * g.liquid[k]);
        let sorts = Sort::of_world(g.seed, lime, 1.0 - g.day.sky[1].clamp(0.0, 1.0));
        let mut spots = spots(g, &water_of, &waters, &deep, &floors);
        let mut grower = Grower { rng: Rng::new(g.seed ^ 0x5F4), shapes: vec![], shared: HashMap::new() };
        let mut holders = stand(g, &sorts, &waters, &mut spots, &mut grower);
        ride(&sorts, &mut holders, &mut grower);
        let mut far_sides = far_sides(g, &water_of, &waters, &floors, &sorts, &mut grower);
        let bubbles = bubbles(g, &waters, &floors, &holders, &sorts);
        let plenty = Plenty::of(g, &waters, &water_of, &deep, &floors);
        holders.extend(hang_from_the_surface(g, &plenty, &sorts, &mut grower));
        let near: Vec<usize> = (0..N).filter(|i| water_of[*i] > 0 && waters[water_of[*i] as usize - 1].cells >= SMALLEST_WATER_WITH_LOOSE_LIFE_CELLS).collect();
        let mut loose = set_adrift(&plenty, &near, (1.0, LARGEST_LOOSE_CELLS, SHARE_OF_THE_WATER_LOOSE_LIFE_FILLS), &sorts, &mut grower);
        for side in &mut far_sides { side.loose = set_adrift(&plenty, &side.cells, (side.smaller, LARGEST_LOOSE_BEHIND_CELLS, SHARE_OF_EACH_LAYER_BEHIND_LOOSE_LIFE_FILLS), &sorts, &mut grower); }
        let sampled: Vec<usize> = near.iter().step_by(37).copied().collect();
        let mean = |of: &dyn Fn(usize) -> f32| sampled.iter().map(|i| of(*i)).sum::<f32>() / sampled.len().max(1) as f32;
        let feeds = [mean(&|i| waters[water_of[i] as usize - 1].carries), mean(&|i| plenty.rises[i]), mean(&|i| g.light[i]), mean(&|i| surge(waters[water_of[i] as usize - 1].open, deep[i])), mean(&|i| plenty.at(i, 0.5))];
        drop(plenty);
        let everything = holders.iter_mut().chain(&mut loose).chain(far_sides.iter_mut().flat_map(|side| side.holders.iter_mut().chain(&mut side.loose)));
        everything.enumerate().for_each(|(nth, h)| h.nth = nth as u32);
        Sea { bubbles, water_of, waters, floors, deep, sorts, shapes: grower.shapes, holders, loose, far_sides, silt, feeds }
    }

    pub fn is_dry(&self) -> bool { self.waters.is_empty() }

    pub fn buries(&self, x: f32, y: f32) -> bool {
        const DEEP_ENOUGH_TO_HIDE_A_SPRIG_CELLS: f32 = 1.5;
        self.floors.iter().any(|f| f.x == x as usize && f.y.abs_diff(y as usize) <= 1 && f.piled > DEEP_ENOUGH_TO_HIDE_A_SPRIG_CELLS)
    }

    pub fn flow(&self, x: f32, y: f32, m: &Sway) -> (f32, f32) {
        let i = at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1));
        let Some(w) = (self.water_of[i] as usize).checked_sub(1).map(|w| &self.waters[w]) else { return m.touch.at(x, y, m.sec) };
        const STEADY_CURRENT_METRES_A_SECOND: f32 = 0.10;
        let (across, down) = m.wind.swell(x, w.open, self.deep[i], m.sec);
        let steady = STEADY_CURRENT_METRES_A_SECOND * m.wind.share_of_the_swell_left(w.open, self.deep[i]);
        let (a, b) = m.touch.at(x, y, m.sec);
        ((steady + across) / WATER_METRES_A_SECOND_OF_ONE_PUSH + 1.6 * a, down / WATER_METRES_A_SECOND_OF_ONE_PUSH + 1.6 * b)
    }

    fn lean<'a>(&self, h: &Holder, smaller: f32, metres: f32, comes_round: bool, many: usize, moment: &dyn Fn(f32) -> Sway<'a>) -> Lean {
        const SHARE_OF_A_SWING_FROM_FOOT_TO_TIP: f32 = 0.12;
        const LATEST_A_TIP_FOLLOWS_SECONDS: f32 = 0.8;
        let (shape, sort) = (&self.shapes[h.shape], &self.sorts[h.sort]);
        let thick = shape.r.iter().fold(0.0f32, |a, b| a.max(*b)) * h.tall * sort.stout;
        let thick = thick.clamp(THINNEST_STEM_CELLS, 0.35 + 0.055 * h.tall);
        let tall = h.tall / smaller;
        let slowed = tall / (tall + HALF_AS_QUICK_THIS_CLOSE_TO_THE_FLOOR_CELLS);
        let stem = Stem::of(tall * metres, thick / smaller * metres, sort.stony, Round::Water, slowed * WATER_METRES_A_SECOND_OF_ONE_PUSH);
        let (x, y) = h.host.map_or((h.x, h.y), |(host, site)| self.at_rest(&self.holders[host as usize], site as usize));
        let (x, y) = ((x + 0.6 * h.tall * h.up.0) / smaller, y + 0.6 * h.tall * h.up.1);
        let give = TURN_OF_THE_MOST_SUPPLE * sort.supple();
        let pushes: Vec<f32> = (0..many).map(|k| { let (fx, fy) = self.flow(x, y, &moment(k as f32 / swing::LOOKS_PER_SECOND)); h.up.0 * fy - h.up.1 * fx }).collect();
        Lean {
            over_time: stem.leans(&pushes, FARTHEST_LEAN, comes_round, |f| { let q = give * (f.push - f.held_back) / FARTHEST_LEAN; FARTHEST_LEAN * q / (1.0 + q.abs()) }),
            tip_follows_after_seconds: (SHARE_OF_A_SWING_FROM_FOOT_TO_TIP / stem.swings_per_second).min(LATEST_A_TIP_FOLLOWS_SECONDS),
        }
    }

    fn carried_by_the_swell_cells(&self, x: f32, y: f32, m: &Sway) -> f32 {
        let i = at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1));
        (self.water_of[i] as usize).checked_sub(1).map_or(0.0, |w| m.wind.carried_by_the_swell_cells(x, self.waters[w].open, self.deep[i], m.sec))
    }

    fn at_rest(&self, h: &Holder, site: usize) -> (f32, f32) {
        let (foot, end) = (self.shapes[h.shape].at[0], self.shapes[h.shape].at[site]);
        let (dx, dy) = (if h.luck < 0.5 { foot.0 - end.0 } else { end.0 - foot.0 }, end.1 - foot.1);
        let (s, c) = h.up.0.atan2(-h.up.1).sin_cos();
        (h.x + h.tall * (dx * c - dy * s), h.y + h.tall * (dx * s + dy * c))
    }

    fn pose(&self, h: &Holder, (x, y, turned): (f32, f32, f32), m: &Sway) -> Pose {
        let shape = &self.shapes[h.shape];
        let up = h.up.0.atan2(-h.up.1) + turned;
        let mirrored = if h.luck < 0.5 { -1.0 } else { 1.0 };
        let mut p = Pose { at: Vec::with_capacity(shape.at.len()), turn: Vec::with_capacity(shape.at.len()) };
        let mut way: Vec<f32> = Vec::with_capacity(shape.at.len());
        p.at.push((x, y));
        p.turn.push(up);
        way.push(0.0);
        let given = m.wind.brush.turns_in_water(h.nth, m.sec);
        let mut given_up_to = vec![0.0f32; shape.at.len()];
        for i in 1..shape.at.len() {
            let from = shape.from[i] as usize;
            let (dx, dy) = (mirrored * (shape.at[i].0 - shape.at[from].0), shape.at[i].1 - shape.at[from].1);
            way.push((way[from] + dx.hypot(dy)).min(1.0));
            given_up_to[i] = given_up_to[from] + given.get(i).copied().unwrap_or(0.0);
            let turn = up + m.leans.at(h, way[i], m.sec) * (1.0 - (1.0 - way[i]).sq()) + given_up_to[i];
            let (s, c) = turn.sin_cos();
            p.at.push((p.at[from].0 + h.tall * (dx * c - dy * s), p.at[from].1 + h.tall * (dx * s + dy * c)));
            p.turn.push(turn);
        }
        p
    }

    pub fn gives_way<'a>(&self, g: &Ground, traffic: &crate::brush::Traffic, moment: &(dyn Fn(f32) -> Sway<'a> + Sync)) -> Vec<(u32, crate::brush::Given)> {
        let metres = crate::wind::metres_per_cell(g);
        let standing: Vec<&Holder> = self.holders.iter().filter(|h| h.host.is_none()).collect();
        crate::brush::each_pushed(&standing, |h| {
            let (shape, sort) = (&self.shapes[h.shape], &self.sorts[h.sort]);
            let at = |sec: f32| self.pose(h, (h.x, h.y, 0.0), &moment(sec)).at;
            let half_wide = shape.r.iter().map(|r| (r * h.tall * sort.stout).clamp(THINNEST_STEM_CELLS, 0.35 + 0.055 * h.tall)).collect();
            traffic.pushes(&crate::brush::Plant { at: at(0.0), from: shape.from.iter().map(|f| *f as usize).collect(), half_wide, hard: sort.stony, in_water: true }, metres, at)
        }).into_iter().zip(&standing).filter_map(|(given, h)| given.map(|given| (h.nth, given))).collect()
    }

    pub fn poses(&self, m: &Sway) -> Vec<Pose> {
        let mut poses: Vec<Pose> = Vec::with_capacity(self.holders.len());
        for h in &self.holders {
            let from = h.host.map_or((h.x, h.y, 0.0), |(host, site)| { let p: &Pose = &poses[host as usize]; (p.at[site as usize].0, p.at[site as usize].1, p.turn[site as usize]) });
            poses.push(self.pose(h, from, m));
        }
        poses
    }

    pub fn far_poses(&self, side: &FarSide, m: &Sway) -> Vec<Pose> {
        side.holders.iter().map(|h| self.pose(h, (h.x, h.y, 0.0), m)).collect()
    }

    pub fn loose_poses(&self, loose: &[Holder], smaller: f32, m: &Sway) -> Vec<Pose> {
        const LEANS_AS_IT_WANDERS: f32 = 0.25;
        let untouched = Touch::default();
        let m = &Sway { touch: if smaller < 1.0 { &untouched } else { m.touch }, ..*m };
        let round = round_of(m.wind);
        loose.iter().map(|h| {
            let (a, b) = h.wanders(&self.sorts[h.sort], round, m.sec);
            let a = a + smaller * self.carried_by_the_swell_cells(h.x / smaller, h.y, m);
            let pushed = m.touch.at(h.x, h.y, m.sec);
            let light = 3.0 / (1.0 + 0.1 * h.tall);
            self.pose(h, (h.x + a * smaller.sqrt() + light * pushed.0, h.y + b * smaller.sqrt() + light * pushed.1, LEANS_AS_IT_WANDERS * (TAU * (m.sec / round + h.luck)).sin()), m)
        }).collect()
    }

    pub fn tell(&self) -> String {
        if self.is_dry() { return "no water to live in".into(); }
        let mut each = vec![0; self.sorts.len()];
        for h in &self.holders { each[h.sort] += 1; }
        let mut tall: Vec<f32> = self.holders.iter().map(|h| h.tall).collect();
        tall.sort_by(f32::total_cmp);
        let of = |v: &[f32], share: f32| v.get(((v.len() as f32 - 1.0).max(0.0) * share) as usize).copied().unwrap_or(0.0);
        let mut piled: Vec<f32> = self.floors.iter().map(|f| f.piled).collect();
        piled.sort_by(f32::total_cmp);
        let is_bare = |f: &&Floor| !self.holders.iter().any(|h| h.host.is_none() && (h.x - f.x as f32).abs() < 4.0 && (h.y - f.top()).abs() < 5.0);
        let bare = self.floors.iter().filter(is_bare).count();
        const OPEN_TO_THE_SKY: f32 = 0.45;
        let open: usize = self.waters.iter().filter(|w| w.open > OPEN_TO_THE_SKY).map(|w| w.cells).sum();
        let at_sea: Vec<&Floor> = self.floors.iter().filter(|f| self.waters[f.water].open > OPEN_TO_THE_SKY && self.waters[f.water].cells > 2000).collect();
        let bare_at_sea = 100.0 * at_sea.iter().filter(|f| is_bare(f)).count() as f32 / at_sea.len().max(1) as f32;
        format!("open water {open} cells, {bare_at_sea:.0}% of its floor bare; {} waters, largest {} cells, {} floors under silt {:.1} / {:.1} / {:.1} deep, {:.0}% of them bare; carries {:.2}, food from below {:.2}, light {:.2}, current {:.2}, plenty {:.2}; {} loose here and {:?} behind, {} stand and {} ride, of {} sorts, tall {:.1} / {:.1} / {:.1} / {:.0}", self.waters.len(), self.waters.iter().map(|w| w.cells).max().unwrap_or(0), self.floors.len(), of(&piled, 0.1), of(&piled, 0.5), of(&piled, 0.9), 100.0 * bare as f32 / self.floors.len() as f32,
            self.feeds[0], self.feeds[1], self.feeds[2], self.feeds[3], self.feeds[4], self.loose.len(), self.far_sides.iter().map(|f| f.loose.len()).collect::<Vec<_>>(), self.holders.iter().filter(|h| h.host.is_none()).count(), self.holders.iter().filter(|h| h.host.is_some()).count(), each.iter().filter(|n| **n > 0).count(), of(&tall, 0.1), of(&tall, 0.5), of(&tall, 0.9), of(&tall, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seas() -> Vec<&'static (Ground, Sea)> {
        static SEAS: crate::tests::GrownOnce<(Ground, Sea)> = crate::tests::GrownOnce::new();
        std::thread::scope(|t| [181u64, 473, 521, 811, 20, 48, 215].map(|seed| t.spawn(move || SEAS.world(seed, || { let g = crate::tests::plain_ground(seed).clone(); let sea = Sea::settle(&g); (g, sea) }))).into_iter().map(|h| h.join().expect("world")).filter(|(_, s)| !s.is_dry()).collect())
    }

    fn widest() -> &'static (Ground, Sea) { seas().into_iter().max_by_key(|(_, s)| s.waters.iter().filter(|w| w.open > 0.45).map(|w| w.cells).sum::<usize>()).expect("a sea") }

    fn thirds_by_plenty(g: &Ground, sea: &Sea) -> [f32; 2] {
        let plenty = Plenty::of(g, &sea.waters, &sea.water_of, &sea.deep, &sea.floors);
        let mut cells: Vec<(f32, usize)> = (0..N).filter(|i| sea.water_of[*i] > 0 && sea.waters[sea.water_of[*i] as usize - 1].cells >= SMALLEST_WATER_WITH_LOOSE_LIFE_CELLS).map(|i| (plenty.at(i, 0.5), i)).collect();
        cells.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut richer = vec![0u8; N];
        for (n, (_, i)) in cells.iter().enumerate() { richer[*i] = (3 * n / cells.len()) as u8 + 1; }
        [1, 3].map(|third| sea.loose.iter().filter(|h| richer[at(h.x as usize, h.y as usize)] == third).map(|h| h.tall.sq()).sum::<f32>())
    }

    #[test]
    fn open_water_far_from_any_rock_is_lived_in_at_every_depth() {
        const FAR_CELLS: f32 = 20.0;
        let (g, sea) = widest();
        let off = crate::seep::cells_from(|i| g.cell[i] != Cell::Water);
        let far: Vec<&Holder> = sea.loose.iter().filter(|h| off[at(h.x as usize, h.y as usize)] > FAR_CELLS).collect();
        let deepest = far.iter().map(|h| sea.deep[at(h.x as usize, h.y as usize)]).fold(0.0, f32::max);
        for third in 0..3 {
            let lives = far.iter().filter(|h| (3.0 * sea.deep[at(h.x as usize, h.y as usize)] / deepest).min(2.9) as usize == third).count();
            assert!(lives > 20, "seed {}: {lives} in the {third}. third of the depth", g.seed);
        }
    }

    #[test]
    fn loose_life_is_thicker_where_food_and_light_are() {
        let (poor, rich) = seas().iter().map(|(g, sea)| thirds_by_plenty(g, sea)).fold((0.0, 0.0), |(a, b), [p, r]| (a + p, b + r));
        assert!(rich > 1.8 * poor, "{rich} on the richest third, {poor} on the poorest");
    }

    #[test]
    fn small_loose_life_outnumbers_large_and_both_are_there() {
        let (_, sea) = widest();
        let (small, large) = (sea.loose.iter().filter(|h| h.tall < 5.0).count(), sea.loose.iter().filter(|h| h.tall > 40.0).count());
        assert!(large > 0 && small > 10 * large, "{small} small, {large} large");
    }

    #[test]
    fn loose_life_is_back_where_it_was_when_the_wind_comes_round() {
        let (g, sea) = widest();
        let wind = Wind::of(g, crate::wind::ROUND_SECONDS);
        let some: Vec<Holder> = sea.loose.iter().step_by(40).copied().collect();
        let at = |sec: f32| sea.loose_poses(&some, 1.0, &Sway { wind: &wind, touch: &Touch::default(), leans: &Leans::default(), sec });
        for (a, b) in at(0.0).iter().zip(at(crate::wind::ROUND_SECONDS)) { for (p, q) in a.at.iter().zip(&b.at) { assert!((p.0 - q.0).hypot(p.1 - q.1) < 0.05); } }
        assert!(at(0.0).iter().zip(at(0.9)).all(|(a, b)| (a.at[0].0 - b.at[0].0).hypot(a.at[0].1 - b.at[0].1) > 0.1));
    }

    #[test]
    fn what_hangs_from_the_surface_is_under_open_sky() {
        for (g, sea) in seas() { for h in sea.holders.iter().filter(|h| sea.sorts[h.sort].hold == Hold::Surface) {
            assert!(g.cell[at(h.x as usize, h.y as usize - 1)] == Cell::Air && h.up.1 > 0.9, "seed {} at {},{}", g.seed, h.x, h.y);
        } }
    }

    #[test]
    fn silt_lies_deeper_in_hollows_than_on_steps_and_never_fills_the_water() {
        for (g, sea) in seas() {
            assert!(sea.floors.iter().all(|f| f.piled <= MOST_OF_THE_ROOM_SILT_FILLS * f.room + 1e-3), "seed {}", g.seed);
            let steep = |f: &&Floor| f.beside.iter().any(Option::is_none);
            let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
            let (edges, flats) = (mean(sea.floors.iter().filter(steep).map(|f| f.piled).collect()), mean(sea.floors.iter().filter(|f| !steep(f)).map(|f| f.piled).collect()));
            assert!(flats > edges, "seed {}: {flats} on flats, {edges} on edges", g.seed);
        }
    }

    #[test]
    fn growth_is_denser_where_the_floor_feeds_it() {
        let (mut rich, mut poor) = ((0.0f32, 0u32), (0.0f32, 0u32));
        for (_, sea) in seas() {
            let mut floors: Vec<&Floor> = sea.floors.iter().collect();
            floors.sort_by(|a, b| a.feeds.total_cmp(&b.feeds));
            let fifth = floors.len() / 5;
            let stands = |f: &Floor| sea.holders.iter().filter(|h| h.host.is_none() && (h.x - f.x as f32).abs() < 3.0 && (h.y - f.top()).abs() < 4.0).map(|h| h.tall).sum::<f32>();
            for f in &floors[..fifth] { poor.0 += stands(f); poor.1 += 1; }
            for f in &floors[floors.len() - fifth..] { rich.0 += stands(f); rich.1 += 1; }
        }
        let (rich, poor) = (rich.0 / rich.1 as f32, poor.0 / poor.1 as f32);
        assert!(rich > 1.5 * poor, "{rich} on the richest fifth, {poor} on the poorest");
    }

    #[test]
    fn what_stands_carries_smaller_growth_and_sizes_span_many_scales() {
        let mut carried = 0;
        for (_, sea) in seas() {
            for h in &sea.holders { if let Some((host, _)) = h.host { carried += 1; assert!(h.tall <= LARGEST_RIDER_OVER_ITS_HOST * sea.holders[host as usize].tall * 1.001); } }
        }
        assert!(carried > 100, "{carried}");
    }

    #[test]
    fn a_push_bends_the_supple_and_leaves_the_stony() {
        let (g, sea) = seas().into_iter().max_by_key(|(_, s)| s.holders.len()).expect("a sea");
        let (wind, upright) = (Wind::of(g, crate::wind::ROUND_SECONDS), Leans::default());
        let moved = |h: &Holder| {
            let passing = Touch::of(2.0, false, |_| vec![crate::touch::Passer { x: h.x, y: h.y - 0.6 * h.tall, vx: 60.0, vy: 0.0, half_wide: 6.0 }]);
            let at = |touch: &Touch| {
                let mut leans = Leans { of_each: vec![Lean::default(); h.nth as usize + 1], comes_round: false };
                leans.of_each[h.nth as usize] = sea.lean(h, 1.0, crate::wind::metres_per_cell(g), false, 30, &|sec| Sway { wind: &wind, touch, leans: &upright, sec });
                sea.pose(h, (h.x, h.y, 0.0), &Sway { wind: &wind, touch, leans: &leans, sec: 1.5 }).at
            };
            at(&passing).iter().zip(at(&Touch::default())).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).fold(0.0, f32::max) / h.tall
        };
        let mut tall: Vec<&Holder> = sea.holders.iter().filter(|h| h.host.is_none() && sea.sorts[h.sort].hold == Hold::Ground && h.tall > 8.0 && h.x > 40.0 && h.x < W as f32 - 40.0).collect();
        tall.sort_by(|a, b| sea.sorts[a.sort].supple().total_cmp(&sea.sorts[b.sort].supple()));
        let (stony, supple) = (tall[0], tall[tall.len() - 1]);
        assert!(moved(supple) > 0.08 && moved(supple) > 2.0 * moved(stony), "supple {} stony {}", moved(supple), moved(stony));
    }
}
