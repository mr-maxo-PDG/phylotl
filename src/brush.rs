use crate::body::Life;
use crate::curtain::Strand;
use crate::ground::{Ground, H, W};
use crate::law::Powers;
use crate::small::{Shape, Sprig, Twig};
use crate::swing::{stiffness_over_density, Round, Stem};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

const LOOKS_PER_SECOND: f32 = 30.0;
const SHARE_OF_CRITICAL_BRAKING: f32 = 0.22;
const QUICKEST_SEEN_SWINGS_PER_SECOND: f32 = 2.2;
const LEANS_ON_WHAT_IT_MEETS_METRES_PER_SECOND_SQUARED: f32 = 5.0;
const FARTHEST_TURN: f32 = 1.35;
const FARTHEST_TURN_OF_ONE_JOINT: f32 = 0.8;
const SLIPS_ROUND_A_BODY_WHEN_CARRIED_THIS_MANY_HALF_WIDTHS: f32 = 4.0;
const SHARE_OF_ITS_HEADING_KEPT_BEYOND_THE_PUSH: f32 = 0.85;
const ROUNDS_TO_CLEAR_EVERY_BODY: usize = 3;
const TILE_CELLS: f32 = 12.0;
const TILES_WIDE: usize = W / TILE_CELLS as usize + 1;
const TILES_HIGH: usize = H / TILE_CELLS as usize + 1;
const PLAIN_TO_SEE_TURN: f32 = 0.1;
const PIECES_OF_A_STRAND: usize = 8;
const HARDNESS_OF_A_LEAF_STALK: f32 = 0.15;
const LEAF_STALK_OVER_LEAF: f32 = 0.03;
const HARDNESS_OF_A_STRAND: f32 = 0.0;
const MOST_THREADS: usize = 4;

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub struct Mover { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub half_wide: f32, pub half_wide_of_the_whole: f32 }

impl Mover {
    fn force_over_density(&self, metres: f32) -> f32 {
        let half = self.half_wide_of_the_whole * metres;
        let speed = self.vx.hypot(self.vy) * metres;
        4.0 * PI * half.cube() * (LEANS_ON_WHAT_IT_MEETS_METRES_PER_SECOND_SQUARED + speed.sq() / (4.0 * half))
    }
}

#[derive(Clone, Debug)]
pub struct Plant { pub at: Vec<Point>, pub from: Vec<usize>, pub half_wide: Vec<f32>, pub hard: f32, pub in_water: bool }

impl Plant {
    pub fn of_sprig(s: &Sprig, shape: &Shape, hard: f32) -> Self {
        let mut plant = Plant { at: vec![s.place((0.0, 0.0), 0.0)], from: vec![0], half_wide: vec![0.0], hard, in_water: false };
        let mut ends = vec![(0.0f32, 0.0f32)];
        for l in &shape.links {
            plant.from.push(ends.iter().position(|e| *e == l.a).unwrap_or(0));
            plant.at.push(s.place(l.b, 0.0));
            plant.half_wide.push(l.r * s.tall);
            ends.push(l.b);
        }
        plant
    }

    pub fn hanging((x, y): Point, long: f32, thick: f32) -> Self {
        let share = |k: usize| k as f32 / PIECES_OF_A_STRAND as f32;
        Plant {
            at: (0..=PIECES_OF_A_STRAND).map(|k| (x, y + long * share(k))).collect(),
            from: (0..=PIECES_OF_A_STRAND).map(|k| k.saturating_sub(1)).collect(),
            half_wide: (0..=PIECES_OF_A_STRAND).map(|k| thick * (1.0 - 0.7 * share(k))).collect(),
            hard: HARDNESS_OF_A_STRAND,
            in_water: false,
        }
    }

    pub fn leaf((x, y): Point, turn: f32, long: f32) -> Self {
        Plant { at: vec![(x, y), (x + long * turn.cos(), y + long * turn.sin())], from: vec![0, 0], half_wide: vec![0.0, LEAF_STALK_OVER_LEAF * long], hard: HARDNESS_OF_A_LEAF_STALK, in_water: false }
    }

    fn reach(&self) -> f32 { self.at.iter().map(|p| (p.0 - self.at[0].0).hypot(p.1 - self.at[0].1)).fold(0.0, f32::max) }

    fn swings_per_second(&self, metres: f32) -> f32 {
        let thick = self.half_wide.iter().fold(1e-3f32, |a, b| a.max(*b));
        let round = if self.in_water { Round::Water } else { Round::Air };
        Stem::of(self.reach().max(0.1) * metres, thick * metres, self.hard, round, 1.0).swings_per_second.min(QUICKEST_SEEN_SWINGS_PER_SECOND)
    }

    fn turn_for_each_push(&self, metres: f32) -> Vec<f32> {
        (0..self.at.len()).map(|i| {
            if i == 0 { return 0.0; }
            let (a, b) = (self.at[self.from[i]], self.at[i]);
            let (long, half) = ((a.0 - b.0).hypot(a.1 - b.1) * metres, self.half_wide[i].max(1e-3) * metres);
            long / (stiffness_over_density(self.hard) * 0.25 * PI * half.sq().sq())
        }).collect()
    }
}

pub fn bent(at: &[Point], from: &[usize], own_turn: &[f32]) -> (Vec<Point>, Vec<f32>) {
    let (mut to, mut turn) = (at.to_vec(), vec![0.0f32; at.len()]);
    for i in 1..at.len() {
        let p = from[i];
        turn[i] = turn[p] + own_turn[i];
        let (s, c) = turn[i].sin_cos();
        let (dx, dy) = (at[i].0 - at[p].0, at[i].1 - at[p].1);
        to[i] = (to[p].0 + dx * c - dy * s, to[p].1 + dx * s + dy * c);
    }
    (to, turn)
}

const MOST_ROUNDS_TO_SETTLE: usize = 6;
const SAME_TURN: f32 = 1e-3;

struct Swinging<'a> { plant: &'a Plant, soft: Vec<f32>, metres: f32, widest: f32, own: f32, turn: Vec<f32>, speed: Vec<f32> }

impl<'a> Swinging<'a> {
    const STEP: f32 = 1.0 / LOOKS_PER_SECOND;

    fn still(plant: &'a Plant, metres: f32, widest: f32) -> Self {
        let none = vec![0.0f32; plant.at.len()];
        Swinging { plant, soft: plant.turn_for_each_push(metres), metres, widest, own: TAU * plant.swings_per_second(metres), turn: none.clone(), speed: none }
    }

    fn swings_back(&mut self) {
        let (own, step) = (self.own, Self::STEP);
        let holds = 1.0 + 2.0 * SHARE_OF_CRITICAL_BRAKING * own * step + (own * step).sq();
        for i in 1..self.turn.len() {
            self.speed[i] = (self.speed[i] - own.sq() * step * self.turn[i]) / holds;
            self.turn[i] += self.speed[i] * step;
        }
    }

    fn gives_way_to(&mut self, bodies: &[&Mover], stood: &[Point]) -> bool {
        let was = self.turn.clone();
        if !give_way(self.plant, stood, &self.soft, bodies, self.metres, &mut self.turn) { return false; }
        carried_no_farther_than(SLIPS_ROUND_A_BODY_WHEN_CARRIED_THIS_MANY_HALF_WIDTHS * self.widest, self.plant, &mut self.turn);
        for i in 1..self.turn.len() { self.speed[i] = slowed_by(self.speed[i], (self.turn[i] - was[i]) / Self::STEP); }
        true
    }
}

fn farthest_apart(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max) }

fn end_where_it_began(looks: &mut [Vec<f32>], one_look_past_the_end: &[f32]) {
    let many = looks.len() as f32;
    let left_over: Vec<f32> = one_look_past_the_end.iter().zip(&looks[0]).map(|(end, first)| end - first).collect();
    for (k, look) in looks.iter_mut().enumerate() {
        for (turn, left) in look.iter_mut().zip(&left_over) { *turn -= left * k as f32 / many; }
    }
}

struct Meeting { child: usize, along: f32, spot: Point, depth: f32, way: Point }

fn out_of_reach(v: f32, a: f32, b: f32, within: f32) -> bool { v < a.min(b) - within || v > a.max(b) + within }

const PARTS_IN_A_BUNCH: usize = 8;

#[derive(Clone, Copy)]
struct Reach { left: f32, right: f32, top: f32, bottom: f32 }

impl Reach {
    const NOWHERE: Reach = Reach { left: f32::MAX, right: f32::MIN, top: f32::MAX, bottom: f32::MIN };

    fn with(self, p: Point, wide: f32) -> Self { Reach { left: self.left.min(p.0 - wide), right: self.right.max(p.0 + wide), top: self.top.min(p.1 - wide), bottom: self.bottom.max(p.1 + wide) } }

    fn meets(&self, m: &Mover) -> bool { m.x > self.left - m.half_wide && m.x < self.right + m.half_wide && m.y > self.top - m.half_wide && m.y < self.bottom + m.half_wide }
}

struct Bent { at: Vec<Point>, turned: Vec<f32>, bunches: Vec<Reach>, whole: Reach }

impl Bent {
    fn of(plant: &Plant, at: &[Point], own_turn: &[f32]) -> Self {
        let (at, turned) = bent(at, &plant.from, own_turn);
        let mut whole = Reach::NOWHERE;
        let bunches = (1..at.len()).step_by(PARTS_IN_A_BUNCH).map(|first| {
            let bunch = (first..(first + PARTS_IN_A_BUNCH).min(at.len())).fold(Reach::NOWHERE, |r, child| r.with(at[plant.from[child]], plant.half_wide[child]).with(at[child], plant.half_wide[child]));
            whole = whole.with((bunch.left, bunch.top), 0.0).with((bunch.right, bunch.bottom), 0.0);
            bunch
        }).collect();
        Bent { at, turned, bunches, whole }
    }
}

fn deepest_ahead(bent: &Bent, plant: &Plant, m: &Mover) -> Option<Meeting> {
    const FALLS_BEHIND: f32 = -0.1;
    let speed = m.vx.hypot(m.vy).max(1e-3);
    if !bent.whole.meets(m) { return None; }
    let at = &bent.at;
    bent.bunches.iter().enumerate().filter(|(_, reach)| reach.meets(m)).flat_map(|(k, _)| 1 + k * PARTS_IN_A_BUNCH..(1 + (k + 1) * PARTS_IN_A_BUNCH).min(at.len())).filter_map(|child| {
        let (a, b) = (at[plant.from[child]], at[child]);
        let touches_within = m.half_wide + plant.half_wide[child];
        if out_of_reach(m.x, a.0, b.0, touches_within) || out_of_reach(m.y, a.1, b.1, touches_within) { return None; }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let along = (((m.x - a.0) * dx + (m.y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        let spot = (a.0 + dx * along, a.1 + dy * along);
        let (nx, ny) = (spot.0 - m.x, spot.1 - m.y);
        let off = nx.hypot(ny);
        let depth = m.half_wide + plant.half_wide[child] - off;
        let way = if off > 1e-3 { (nx / off, ny / off) } else { (m.vx / speed, m.vy / speed) };
        let ahead = (way.0 * m.vx + way.1 * m.vy) / speed;
        (depth > 0.0 && ahead > FALLS_BEHIND).then_some(Meeting { child, along, spot, depth, way })
    }).max_by(|a, b| a.depth.total_cmp(&b.depth))
}

fn give_way(plant: &Plant, at: &[Point], soft: &[f32], bodies: &[&Mover], metres: f32, own_turn: &mut [f32]) -> bool {
    let mut met = false;
    let mut now = Bent::of(plant, at, own_turn);
    for _ in 0..ROUNDS_TO_CLEAR_EVERY_BODY {
        let mut clear = true;
        for m in bodies {
            let Some(hit) = deepest_ahead(&now, plant, m) else { continue };
            let (a, b) = (at[plant.from[hit.child]], at[hit.child]);
            let stood = (a.0 + (b.0 - a.0) * hit.along, a.1 + (b.1 - a.1) * hit.along);
            let carried = (hit.spot.0 - stood.0).hypot(hit.spot.1 - stood.1);
            let holds_on = (1.0 - (carried / (SLIPS_ROUND_A_BODY_WHEN_CARRIED_THIS_MANY_HALF_WIDTHS * m.half_wide_of_the_whole)).sq()).max(0.0);
            (met, clear) = (true, false);
            let mut chain = vec![];
            let mut i = hit.child;
            while i != 0 {
                let joint = now.at[plant.from[i]];
                chain.push((i, metres * ((hit.spot.0 - joint.0) * hit.way.1 - (hit.spot.1 - joint.1) * hit.way.0)));
                i = plant.from[i];
            }
            let moved_by_each_push: f32 = chain.iter().map(|(i, lever)| soft[*i] * lever.sq()).sum();
            if moved_by_each_push <= 0.0 { continue; }
            let bent_so_far = metres * ((hit.spot.0 - stood.0) * hit.way.0 + (hit.spot.1 - stood.1) * hit.way.1).max(0.0);
            let force_to_spare = (m.force_over_density(metres) - bent_so_far / moved_by_each_push).max(0.0);
            let push = holds_on * (hit.depth * metres / moved_by_each_push).min(force_to_spare);
            if push <= 0.0 { continue; }
            let adds: f32 = chain.iter().map(|(i, lever)| push * soft[*i] * lever).sum();
            let room = (FARTHEST_TURN - (now.turned[hit.child] * adds.signum()).max(0.0)).max(0.0);
            let share = (room / adds.abs().max(1e-6)).min(1.0);
            let (mut turned_by, mut on_the_way) = (vec![0.0f32; at.len()], vec![false; at.len()]);
            let mut so_far = 0.0;
            for (i, lever) in chain.iter().rev() {
                let was = own_turn[*i];
                own_turn[*i] = (was + share * push * soft[*i] * lever).clamp(-FARTHEST_TURN_OF_ONE_JOINT, FARTHEST_TURN_OF_ONE_JOINT);
                so_far += own_turn[*i] - was;
                (turned_by[*i], on_the_way[*i]) = (so_far, true);
            }
            for i in (1..at.len()).filter(|i| !on_the_way[*i]) {
                own_turn[i] = (own_turn[i] - SHARE_OF_ITS_HEADING_KEPT_BEYOND_THE_PUSH * turned_by[plant.from[i]]).clamp(-FARTHEST_TURN_OF_ONE_JOINT, FARTHEST_TURN_OF_ONE_JOINT);
            }
            now = Bent::of(plant, at, own_turn);
        }
        if clear { break; }
    }
    met
}

fn carried_no_farther_than(farthest: f32, plant: &Plant, own_turn: &mut [f32]) {
    const LOOKS_AT_IT_AGAIN: usize = 3;
    for _ in 0..LOOKS_AT_IT_AGAIN {
        let now = bent(&plant.at, &plant.from, own_turn).0;
        let most = now.iter().zip(&plant.at).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).fold(0.0, f32::max);
        if most <= farthest { return; }
        for turn in own_turn.iter_mut() { *turn *= farthest / most; }
    }
}

fn slowed_by(speed: f32, push: f32) -> f32 { if speed * push >= 0.0 { speed } else if push.abs() >= speed.abs() { 0.0 } else { speed + push } }

pub struct Traffic { looks: Vec<Vec<Mover>>, on: Vec<Vec<Vec<u32>>>, passed: Vec<bool>, comes_round: bool }

fn tiles((x0, y0): Point, (x1, y1): Point) -> impl Iterator<Item = usize> {
    let across = |v: f32, most: usize| ((v.max(0.0) / TILE_CELLS) as usize).min(most - 1);
    let (left, right, up, down) = (across(x0, TILES_WIDE), across(x1, TILES_WIDE), across(y0, TILES_HIGH), across(y1, TILES_HIGH));
    (up..=down).flat_map(move |b| (left..=right).map(move |a| b * TILES_WIDE + a))
}

impl Traffic {
    pub fn of(secs: f32, comes_round: bool, moving: impl Fn(f32) -> Vec<Mover> + Sync) -> Self {
        let many = (secs * LOOKS_PER_SECOND).round().max(1.0) as usize;
        let numbers: Vec<usize> = (0..many).collect();
        let looks: Vec<Vec<Mover>> = in_threads(&numbers, |k| moving(*k as f32 / LOOKS_PER_SECOND));
        let mut passed = vec![false; TILES_WIDE * TILES_HIGH];
        let on = looks.iter().map(|movers| {
            let mut on = vec![vec![]; TILES_WIDE * TILES_HIGH];
            for (k, m) in movers.iter().enumerate() {
                for t in tiles((m.x - m.half_wide, m.y - m.half_wide), (m.x + m.half_wide, m.y + m.half_wide)) { on[t].push(k as u32); passed[t] = true; }
            }
            on
        }).collect();
        Traffic { looks, on, passed, comes_round }
    }

    fn near(&self, look: usize, (x, y): Point, reach: f32) -> Vec<&Mover> {
        let mut near: Vec<u32> = tiles((x - reach, y - reach), (x + reach, y + reach)).flat_map(|t| self.on[look][t].iter().copied()).collect();
        near.sort_unstable();
        near.dedup();
        near.into_iter().map(|k| &self.looks[look][k as usize]).filter(|m| (m.x - x).hypot(m.y - y) < reach + m.half_wide).collect()
    }

    pub fn pushes(&self, plant: &Plant, metres: f32, stands_at: impl Fn(f32) -> Vec<Point>) -> Option<Given> {
        const SWAY_REACHES_OVER_ITS_LENGTH: f32 = 1.25;
        let (foot, reach) = (plant.at[0], SWAY_REACHES_OVER_ITS_LENGTH * plant.reach() + 0.5);
        if !tiles((foot.0 - reach, foot.1 - reach), (foot.0 + reach, foot.1 + reach)).any(|t| self.passed[t]) { return None; }
        let near: Vec<Vec<&Mover>> = (0..self.looks.len()).map(|look| self.near(look, foot, reach)).collect();
        if near.iter().all(Vec::is_empty) { return None; }
        let widest = near.iter().flatten().map(|m| m.half_wide_of_the_whole).fold(0.0, f32::max);
        let mut swinging = Swinging::still(plant, metres, widest);
        let mut stands: Vec<Option<Vec<Point>>> = vec![None; near.len()];
        let mut look_at = |swinging: &mut Swinging, look: usize| !near[look].is_empty() && {
            let stood = stands[look].get_or_insert_with(|| stands_at(look as f32 / LOOKS_PER_SECOND));
            swinging.gives_way_to(&near[look], stood)
        };
        let mut looks: Vec<Vec<f32>> = Vec::with_capacity(near.len());
        let mut met = false;
        for _ in 0..if self.comes_round { MOST_ROUNDS_TO_SETTLE } else { 1 } {
            let the_round_before = std::mem::take(&mut looks);
            for look in 0..near.len() {
                swinging.swings_back();
                met |= look_at(&mut swinging, look);
                looks.push(swinging.turn.clone());
            }
            if !met { return None; }
            if the_round_before.first().is_some_and(|first| farthest_apart(first, &looks[0]) < SAME_TURN) { break; }
        }
        if self.comes_round {
            swinging.swings_back();
            look_at(&mut swinging, 0);
            end_where_it_began(&mut looks, &swinging.turn);
        }
        Some(Given { looks, comes_round: self.comes_round })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Given { looks: Vec<Vec<f32>>, comes_round: bool }

impl Given {
    pub fn turns(&self, sec: f32) -> Vec<f32> {
        let many = self.looks.len();
        let look = LOOKS_PER_SECOND * sec.max(0.0);
        let (k, t) = (look as usize, look.fract());
        let (now, next) = if self.comes_round { (k % many, (k + 1) % many) } else { (k.min(many - 1), (k + 1).min(many - 1)) };
        self.looks[now].iter().zip(&self.looks[next]).map(|(a, b)| a + (b - a) * t).collect()
    }

    pub fn moves(&self, plant: &Plant, sec: f32) -> (Vec<Point>, Vec<f32>) {
        let (to, turn) = bent(&plant.at, &plant.from, &self.turns(sec));
        (to.iter().zip(&plant.at).map(|(a, b)| (a.0 - b.0, a.1 - b.1)).collect(), turn)
    }

    pub fn most(&self) -> f32 { self.looks.iter().flatten().fold(0.0f32, |a, t| a.max(t.abs())) }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place { kind: u8, x: u32, y: u32, own: u32 }

pub fn place_of_sprig(s: &Sprig) -> Place { Place { kind: 0, x: s.x.to_bits(), y: s.y.to_bits(), own: s.tall.to_bits() } }

pub fn place_of_strand(s: &Strand) -> Place { Place { kind: 1, x: s.x.to_bits(), y: s.y.to_bits(), own: s.long.to_bits() } }

pub fn place_of_twig(t: &Twig) -> Place { Place { kind: 2, x: t.x.to_bits(), y: t.y.to_bits(), own: t.turn.to_bits() } }

#[derive(Clone, Default)]
pub struct Brush { on_land: HashMap<Place, Given>, in_water: HashMap<u32, Given>, on_limbs: HashMap<(usize, usize), Given> }

pub struct Now<'a> { pub brush: &'a Brush, pub sec: f32 }

pub struct Moved { by: Vec<Point>, turn: Vec<f32>, from: Vec<usize> }

impl Now<'_> {
    pub fn moved(&self, place: Place, plant: impl FnOnce() -> Plant) -> Moved {
        let Some(given) = self.brush.on_land.get(&place) else { return Moved { by: vec![], turn: vec![], from: vec![] } };
        let plant = plant();
        let (by, turn) = given.moves(&plant, self.sec);
        Moved { by, turn, from: plant.from }
    }
}

impl Moved {
    pub fn is_still(&self) -> bool { self.by.is_empty() }

    pub fn turn(&self, i: usize) -> f32 { self.turn.get(i).copied().unwrap_or(0.0) }

    pub fn end(&self, i: usize, p: Point) -> Point { self.by.get(i).map_or(p, |d| (p.0 + d.0, p.1 + d.1)) }

    pub fn from_foot_of(&self, i: usize, p: Point) -> Point { self.from.get(i).map_or(p, |f| self.end(*f, p)) }

    pub fn at_share(&self, u: f32) -> Point {
        if self.is_still() { return (0.0, 0.0); }
        let along = u.clamp(0.0, 1.0) * (self.by.len() - 1) as f32;
        let (k, t) = ((along as usize).min(self.by.len() - 2), along - (along as usize).min(self.by.len() - 2) as f32);
        (self.by[k].0 + (self.by[k + 1].0 - self.by[k].0) * t, self.by[k].1 + (self.by[k + 1].1 - self.by[k].1) * t)
    }
}

pub fn each_pushed<T: Sync>(all: &[T], pushed: impl Fn(&T) -> Option<Given> + Sync) -> Vec<Option<Given>> { in_threads(all, pushed) }

fn in_threads<T: Sync, U: Send>(all: &[T], made: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let share = all.len().div_ceil(MOST_THREADS).max(1);
    std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(share).map(|part| { let made = &made; s.spawn(move || part.iter().map(made).collect::<Vec<_>>()) }).collect();
        parts.into_iter().flat_map(|p| p.join().expect("every part is done")).collect()
    })
}

impl Brush {
    pub fn of(g: &Ground, life: &Life, traffic: &Traffic, in_water: Vec<(u32, Given)>) -> Self {
        let metres = crate::wind::metres_per_cell(g);
        let small = &g.small;
        let alone = |plant: Plant| traffic.pushes(&plant, metres, |_| plant.at.clone());
        let free: Vec<&Sprig> = small.sprigs.iter().filter(|s| !s.face).collect();
        let twigs: Vec<(&Twig, f32)> = small.foliage.iter().flat_map(|f| f.twigs.iter().map(move |t| (t, f.leaf.long_cells))).collect();
        let mut on_land = HashMap::new();
        on_land.extend(free.iter().map(|s| place_of_sprig(s)).zip(each_pushed(&free, |s| alone(small.plant_of(s)))).filter_map(|(p, g)| g.map(|g| (p, g))));
        on_land.extend(small.strands.iter().map(place_of_strand).zip(each_pushed(&small.strands, |s| alone(Plant::hanging((s.x, s.y), s.long, s.thick)))).filter_map(|(p, g)| g.map(|g| (p, g))));
        on_land.extend(twigs.iter().map(|(t, _)| place_of_twig(t)).zip(each_pushed(&twigs, |(t, long)| alone(Plant::leaf((t.x, t.y), t.turn, *long)))).filter_map(|(p, g)| g.map(|g| (p, g))));
        let limbs: Vec<((usize, usize), Plant)> = life.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.walk.is_none()).flat_map(|(who, b)| b.branches_as_plants().into_iter().enumerate().map(move |(k, plant)| ((who, k), plant))).collect();
        let on_limbs = limbs.iter().map(|(at, _)| *at).zip(each_pushed(&limbs, |(_, plant)| traffic.pushes(plant, metres, |_| plant.at.clone()))).filter_map(|(at, g)| g.map(|g| (at, g))).collect();
        Brush { on_land, in_water: in_water.into_iter().collect(), on_limbs }
    }

    pub fn given_to_a_limb(&self, body: usize, branch: usize) -> Option<&Given> { self.on_limbs.get(&(body, branch)) }

    pub fn turns_in_water(&self, nth: u32, sec: f32) -> Vec<f32> { self.in_water.get(&nth).map_or(vec![], |g| g.turns(sec)) }

    pub fn tell(&self) -> String {
        let of = |kind: u8| { let all = || self.on_land.iter().filter(move |(p, _)| p.kind == kind); (all().count(), all().filter(|(_, g)| g.most() > PLAIN_TO_SEE_TURN).count()) };
        let (s, h, t) = (of(0), of(1), of(2));
        let w = (self.in_water.len(), self.in_water.values().filter(|g| g.most() > PLAIN_TO_SEE_TURN).count());
        format!("pushed aside, met and plainly: small {} {}, strands {} {}, leaves {} {}, in water {} {}, limbs {} {}", s.0, s.1, h.0, h.1, t.0, t.1, w.0, w.1, self.on_limbs.len(), self.on_limbs.values().filter(|g| g.most() > PLAIN_TO_SEE_TURN).count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRES: f32 = 0.03;

    fn passing_by(half_wide: f32, y: f32) -> Traffic {
        Traffic::of(4.0, false, move |sec| vec![Mover { x: 300.0 + 30.0 * (sec - 1.0), y, vx: 30.0, vy: 0.0, half_wide, half_wide_of_the_whole: half_wide }])
    }

    fn stem(half_wide: f32, hard: f32) -> Plant {
        Plant { at: (0..=6).map(|k| (300.0, 200.0 - 2.0 * k as f32)).collect(), from: (0..=6).map(|k: usize| k.saturating_sub(1)).collect(), half_wide: vec![half_wide; 7], hard, in_water: false }
    }

    fn tip(plant: &Plant, given: &Given, sec: f32) -> f32 { given.moves(plant, sec).0[6].0 }

    #[test]
    fn a_thin_stem_is_carried_ahead_and_swings_back() {
        let plant = stem(0.15, 0.2);
        let given = passing_by(3.0, 192.0).pushes(&plant, METRES, |_| plant.at.clone()).expect("it was met");
        assert_eq!(tip(&plant, &given, 0.2), 0.0);
        let most = (0..30).map(|k| tip(&plant, &given, 0.8 + 0.03 * k as f32)).fold(0.0, f32::max);
        assert!(most > 5.0, "carried only {most}");
        assert!(tip(&plant, &given, 3.9).abs() < 0.1 * most, "still {} off", tip(&plant, &given, 3.9));
    }

    #[test]
    fn a_trunk_stands_and_so_does_what_was_not_met() {
        let trunk = stem(2.5, 1.0);
        assert!(passing_by(1.0, 192.0).pushes(&trunk, METRES, |_| trunk.at.clone()).is_none_or(|g| g.most() < 0.02));
        let thin = stem(0.15, 0.2);
        assert!(passing_by(3.0, 160.0).pushes(&thin, METRES, |_| thin.at.clone()).is_none());
    }

    #[test]
    fn a_heavier_body_pushes_a_stiff_stem_farther() {
        let plant = stem(0.6, 0.8);
        let most = |whole: f32| {
            let traffic = Traffic::of(4.0, false, move |sec| vec![Mover { x: 300.0 + 30.0 * (sec - 1.0), y: 192.0, vx: 30.0, vy: 0.0, half_wide: 1.0, half_wide_of_the_whole: whole }]);
            traffic.pushes(&plant, METRES, |_| plant.at.clone()).map_or(0.0, |g| g.most())
        };
        assert!(most(6.0) > 1.5 * most(0.5), "{} {}", most(6.0), most(0.5));
    }

    #[test]
    fn a_stem_slips_round_a_body_and_is_not_dragged_along() {
        let plant = stem(0.15, 0.2);
        let small = passing_by(0.8, 192.0).pushes(&plant, METRES, |_| plant.at.clone()).expect("it was met");
        let most = (0..120).map(|k| { let d = small.moves(&plant, k as f32 / 30.0).0[4]; d.0.hypot(d.1) }).fold(0.0, f32::max);
        assert!((0.8..4.5).contains(&most), "carried {most}");
    }

    #[test]
    fn a_push_low_on_a_tall_stem_never_throws_its_tip() {
        let plant = Plant { at: (0..=30).map(|k| (300.0, 200.0 - 4.0 * k as f32)).collect(), from: (0..=30).map(|k: usize| k.saturating_sub(1)).collect(), half_wide: vec![0.4; 31], hard: 0.1, in_water: true };
        let given = passing_by(1.5, 185.0).pushes(&plant, METRES, |_| plant.at.clone()).expect("it was met");
        let most = |i: usize| (0..120).map(|k| { let d = given.moves(&plant, k as f32 / 30.0).0[i]; d.0.hypot(d.1) }).fold(0.0, f32::max);
        let (pushed, tip) = (most(4), most(30));
        let farthest = SLIPS_ROUND_A_BODY_WHEN_CARRIED_THIS_MANY_HALF_WIDTHS * 1.5;
        assert!(pushed > 1.5 && tip < 1.05 * farthest, "pushed {pushed}, tip {tip}");
    }

    fn trunk() -> Plant {
        Plant { at: (0..=20).map(|k| (300.0 + 20.0 * k as f32, 200.0)).collect(), from: (0..=20).map(|k: usize| k.saturating_sub(1)).collect(), half_wide: (0..=20).map(|k| 9.0 - 0.3 * k as f32).collect(), hard: 0.6, in_water: false }
    }

    fn end_off(plant: &Plant, given: &Option<Given>, sec: f32) -> f32 { given.as_ref().map_or(0.0, |g| { let d = g.moves(plant, sec).0; let d = d[d.len() - 1]; d.0.hypot(d.1) }) }

    fn farthest_off(plant: &Plant, given: &Option<Given>, from: f32, to: f32) -> f32 { ((from * LOOKS_PER_SECOND) as usize..(to * LOOKS_PER_SECOND) as usize).map(|k| end_off(plant, given, k as f32 / LOOKS_PER_SECOND)).fold(0.0, f32::max) }

    #[test]
    fn many_small_bodies_never_lift_a_trunk_that_one_could_not() {
        let trunk = trunk();
        let below = |many: usize, till: f32| Traffic::of(8.0, false, move |sec| (0..many).map(|k| Mover { x: 690.0 - 2.0 * k as f32, y: if sec < till { 203.0 } else { 400.0 }, vx: 0.0, vy: -1.0, half_wide: 1.5, half_wide_of_the_whole: 1.5 }).collect());
        let most = |many: usize, till: f32| farthest_off(&trunk, &below(many, till).pushes(&trunk, METRES, |_| trunk.at.clone()), 0.0, 8.0);
        let (one_for_an_instant, many_for_the_round) = (most(1, 0.01), most(40, 8.0));
        assert!(one_for_an_instant > 0.0 && many_for_the_round < 1.5 * one_for_an_instant, "{one_for_an_instant} {many_for_the_round}");
    }

    #[test]
    fn a_body_that_leans_for_longer_bends_a_trunk_no_farther() {
        let trunk = trunk();
        let leaning = |till: f32| Traffic::of(8.0, false, move |sec| vec![Mover { x: 690.0, y: if sec < till { 203.0 } else { 400.0 }, vx: 0.0, vy: -1.0, half_wide: 1.5, half_wide_of_the_whole: 1.5 }]);
        let most = |till: f32| farthest_off(&trunk, &leaning(till).pushes(&trunk, METRES, |_| trunk.at.clone()), 0.0, 8.0);
        assert!(most(0.01) > 0.0 && most(8.0) < 1.5 * most(0.01), "an instant {} the round {}", most(0.01), most(8.0));
    }

    #[test]
    fn a_trunk_is_back_in_its_place_once_only_small_bodies_touch_it() {
        let trunk = trunk();
        let pushed_while_small_ones_stay = Traffic::of(8.0, true, |sec| (0..20).map(|k| Mover { x: 690.0 - 2.0 * k as f32, y: 203.0, vx: 0.0, vy: -1.0, half_wide: 1.5, half_wide_of_the_whole: 1.5 })
            .chain([Mover { x: 690.0, y: if sec < 2.0 { 203.0 } else { 400.0 }, vx: 0.0, vy: -1.0, half_wide: 8.0, half_wide_of_the_whole: 8.0 }]).collect());
        let given = pushed_while_small_ones_stay.pushes(&trunk, METRES, |_| trunk.at.clone());
        let (most, last) = (farthest_off(&trunk, &given, 0.0, 3.0), farthest_off(&trunk, &given, 7.0, 8.0));
        assert!(most > 1.0 && last < 0.05 * most, "carried {most}, at last {last}");
    }

    #[test]
    fn it_comes_round_without_a_jump() {
        let plant = stem(0.15, 0.2);
        let traffic = Traffic::of(4.0, true, |sec| { let a = TAU * sec / 4.0; vec![Mover { x: 300.0 + 12.0 * a.cos(), y: 192.0, vx: -19.0 * a.sin(), vy: 0.0, half_wide: 3.0, half_wide_of_the_whole: 3.0 }] });
        let given = traffic.pushes(&plant, METRES, |_| plant.at.clone()).expect("it was met");
        let jump = (tip(&plant, &given, 0.0) - tip(&plant, &given, 3.999)).abs();
        assert!(jump < 0.1, "{jump}");
    }

    #[test]
    fn what_is_still_leaning_at_the_end_is_brought_back_little_by_little() {
        let mut looks: Vec<Vec<f32>> = (0..10).map(|k| vec![0.0, 0.1 * k as f32]).collect();
        end_where_it_began(&mut looks, &[0.0, 1.0]);
        assert!(looks.iter().all(|l| l[1].abs() < 1e-5), "{looks:?}");
    }

    #[test]
    fn a_stem_that_a_body_passes_as_the_round_ends_stands_where_it_began() {
        let plant = stem(0.15, 0.2);
        let traffic = Traffic::of(8.0, true, |sec| { let since = (sec + 0.5).rem_euclid(8.0); vec![Mover { x: 290.0 + 20.0 * since, y: 192.0, vx: 20.0, vy: 0.0, half_wide: 3.0, half_wide_of_the_whole: 3.0 }] });
        let given = traffic.pushes(&plant, METRES, |_| plant.at.clone()).expect("it was met");
        let step = |k: usize| (tip(&plant, &given, k as f32 / LOOKS_PER_SECOND) - tip(&plant, &given, ((k + 1) as f32 / LOOKS_PER_SECOND).rem_euclid(8.0))).abs();
        let many = (8.0 * LOOKS_PER_SECOND) as usize;
        let largest = (0..many - 1).map(step).fold(0.0, f32::max);
        assert!(step(many - 1) <= 1.05 * largest, "{} against {largest}", step(many - 1));
    }
}
