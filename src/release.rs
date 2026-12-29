use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::person_cells_at;
use crate::law::Powers;
use crate::rng::{hash, noise};
use crate::sealed::{beside, Shut};
use crate::wind::metres_per_cell;
use std::collections::BTreeSet;

pub const FRAMES_PER_SECOND: usize = 30;
const HALF_WIDTH_OF_A_BREAK_OVER_PERSON: f32 = 0.18;
const NARROWEST_HALF_BREAK_OVER_PERSON: f32 = 0.22;
const WIDEST_HALF_BREAK_OVER_PERSON: f32 = 1.0;
const SECONDS_FOR_THE_WALL_TO_GIVE: f32 = 0.7;
const MOST_CELLS_PER_STEP: f32 = 0.9;
const STEPS_PER_FRAME: usize = 8;
const SPEED_KEPT_AFTER_A_KNOCK: f32 = 0.25;
const WEIGHT_OF_ROCK_OVER_WATER: f32 = 2.6;
const HEAD_LOST_BY_EACH_CELL_IN_THE_OPEN: f32 = 2.0;
const DUST_FROM_A_BROKEN_CELL: f32 = 1.0;
const DUST_THAT_SETTLES_EACH_FRAME: f32 = 0.012;
const LIGHT_SPREADS_TIMES_PER_FRAME: usize = 10;
const DUST_SPREADS_TIMES_PER_FRAME: usize = 3;
const LEAST_WORTH_KEEPING: f32 = 0.0005;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stuff { Fluid, Rubble }

#[derive(Clone, Copy, Debug)]
struct Bit { x: f32, y: f32, across: f32, down: f32, stuff: Stuff, bed: u16, side: f32 }

impl Bit {
    fn resting_at(g: &Ground, i: usize, stuff: Stuff) -> Self {
        let side = if hash(g.seed ^ 0x5EB, i as i64, 0) < 0.5 { 1.0 } else { -1.0 };
        Bit { x: (i % W) as f32 + 0.5, y: (i / W) as f32 + 0.5, across: 0.0, down: 0.0, stuff, bed: g.bed[i], side }
    }
    fn cell(&self) -> usize { at(self.x as usize, self.y as usize) }
}

#[derive(Clone, Copy, Debug)]
pub struct Happening { pub second: f32, pub x: f32, pub y: f32, pub stuff: Stuff, pub cells: f32, pub hard: f32, pub cells_per_second: f32 }

#[derive(Clone, Default)]
pub struct Moment { pub gone: usize, pub fluid: Vec<usize>, pub rubble: Vec<(usize, u16)>, pub dust: Vec<(usize, f32)>, pub light: Vec<(usize, f32)>, pub broken_now: usize, pub poured_now: usize }

pub struct Release { pub pool: Vec<usize>, pub dug: Vec<usize>, pub wall: Vec<usize>, pub mouth: (f32, f32), pub moments: Vec<Moment>, pub happenings: Vec<Happening> }

const NOTHING: u32 = u32::MAX;
const ROCK: u32 = u32::MAX - 1;
const CELLS_OF_RUBBLE_MOVED_BY_EACH_CELL_OF_HEAD: f32 = 1.5;

struct Falling { taken_by: Vec<u32>, bits: Vec<Bit>, head: Vec<f32>, pressed: Vec<f32>, met_in: Vec<u32>, walled_in: Vec<bool>, steps: u32, pull: f32 }

impl Falling {
    fn free(&self, x: f32, y: f32) -> bool {
        x >= 1.0 && y >= 1.0 && x < W as f32 - 1.0 && y < H as f32 - 1.0 && self.taken_by[at(x as usize, y as usize)] == NOTHING
    }

    fn go(&mut self, k: usize, x: f32, y: f32) -> bool {
        let from = self.bits[k].cell();
        if x < 1.0 || y < 1.0 || x >= W as f32 - 1.0 || y >= H as f32 - 1.0 { return false; }
        let to = at(x as usize, y as usize);
        if from != to {
            if !self.free(x, y) { return false; }
            self.taken_by[from] = NOTHING;
            self.taken_by[to] = k as u32;
        }
        (self.bits[k].x, self.bits[k].y) = (x, y);
        true
    }

    fn is_fluid(&self, i: usize) -> bool { self.taken_by[i] < ROCK && self.bits[self.taken_by[i] as usize].stuff == Stuff::Fluid }

    fn head_past(&self, head: f32, from: usize, to: usize) -> f32 {
        let deeper = (to / W) as f32 - (from / W) as f32;
        head + deeper - if self.walled_in[to] { 0.0 } else { HEAD_LOST_BY_EACH_CELL_IN_THE_OPEN }
    }

    fn push(&mut self, i: usize, across: f32, down: f32, head: f32, seconds: f32) {
        let (gain, speed) = (self.pull * head * seconds, self.speed_under(head));
        let b = &mut self.bits[self.taken_by[i] as usize];
        let gain = if b.stuff == Stuff::Rubble { gain / WEIGHT_OF_ROCK_OVER_WATER } else { gain };
        if across * b.across + down * b.down < speed { b.across += across * gain; b.down += down * gain; }
    }

    /// Water leaves an opening as fast as its depth there drives it, and the surface sinks by as much.
    fn press_out(&mut self, seconds: f32) {
        self.head.fill(0.0);
        for k in 0..self.bits.len() {
            let first = self.bits[k].cell();
            if self.met_in[first] == self.steps || !self.walled_in[first] || !self.is_fluid(first) { continue; }
            self.met_in[first] = self.steps;
            let (mut joined, mut next) = (vec![first], 0);
            while next < joined.len() {
                let i = joined[next];
                next += 1;
                for n in [i - 1, i + 1, i - W, i + W] { if self.met_in[n] != self.steps && self.walled_in[n] && self.is_fluid(n) { self.met_in[n] = self.steps; joined.push(n); } }
            }
            joined.sort_unstable();
            let top = joined[0] / W;
            let mut from_the_surface = joined.clone().into_iter();
            for i in &joined { self.head[self.taken_by[*i] as usize] = (i / W - top) as f32; }
            next = 0;
            while next < joined.len() {
                let i = joined[next];
                next += 1;
                let here = self.head[self.taken_by[i] as usize];
                for (n, across, down) in [(i + W, 0.0, 1.0), (i - 1, -1.0, 0.0), (i + 1, 1.0, 0.0), (i - W, 0.0, -1.0)] {
                    let there = self.head_past(here, i, n);
                    if there < 1.0 || self.met_in[n] == self.steps || !self.is_fluid(n) { continue; }
                    self.met_in[n] = self.steps;
                    self.head[self.taken_by[n] as usize] = there;
                    self.push(n, across, down, there, seconds);
                    joined.push(n);
                }
            }
            for i in joined.iter().rev() {
                for (n, across, down) in [(i - 1, -1.0, 0.0), (i + 1, 1.0, 0.0), (i + W, 0.0, 1.0), (i - W, 0.0, -1.0)] {
                    if self.taken_by[*i] == NOTHING { break; }
                    let there = self.head_past(self.head[self.taken_by[*i] as usize], *i, n);
                    if there < 1.0 || self.taken_by[n] == ROCK { continue; }
                    let speed = self.speed_under(there);
                    if self.taken_by[n] != NOTHING {
                        if self.is_fluid(n) { continue; }
                        self.push(n, across, down, there, seconds);
                        self.pressed[n] += speed * seconds;
                        if across != 0.0 && self.pressed[n] >= 1.0 { self.pressed[n] = 0.0; self.shoves_rubble(self.taken_by[*i] as usize, across); }
                        continue;
                    }
                    self.pressed[n] += speed * seconds;
                    if self.pressed[n] < 1.0 { continue; }
                    self.pressed[n] -= 1.0;
                    let Some(up) = from_the_surface.next().filter(|up| up / W < n / W && self.is_fluid(*up)) else { break };
                    let who = self.taken_by[up];
                    (self.taken_by[up], self.taken_by[n]) = (NOTHING, who);
                    self.head[who as usize] = 0.0;
                    let b = &mut self.bits[who as usize];
                    (b.x, b.y, b.across, b.down) = ((n % W) as f32 + 0.5, (n / W) as f32 + 0.5, across * speed, down * speed);
                }
            }
        }
    }

    /// The tunnel is dug before anyone stands at the wall, so what it let run has run.
    fn come_to_rest(&mut self) {
        const LONGEST_SECONDS: usize = 90;
        const STEPS_PER_SECOND: usize = FRAMES_PER_SECOND * STEPS_PER_FRAME;
        const CELLS_SUNK_IN_A_SECOND_WHEN_AT_REST: usize = 4;
        let depths = |f: &Self| f.bits.iter().map(|b| b.cell() / W).sum::<usize>();
        for _ in 0..LONGEST_SECONDS {
            let before = depths(self);
            for _ in 0..STEPS_PER_SECOND { self.step(1.0 / STEPS_PER_SECOND as f32); }
            if depths(self).abs_diff(before) <= CELLS_SUNK_IN_A_SECOND_WHEN_AT_REST { break; }
        }
        for b in &mut self.bits { (b.across, b.down) = (0.0, 0.0); }
    }

    fn speed_under(&self, head_cells: f32) -> f32 { (2.0 * self.pull * head_cells).sqrt() }

    fn add(&mut self, b: Bit) {
        self.taken_by[b.cell()] = self.bits.len() as u32;
        self.bits.push(b);
        self.head.push(0.0);
    }

    fn shoves_rubble(&mut self, k: usize, side: f32) -> bool {
        let from = self.bits[k].cell();
        let on = |d: usize| if side > 0.0 { from + d } else { from - d };
        let most = (CELLS_OF_RUBBLE_MOVED_BY_EACH_CELL_OF_HEAD * self.head[k]) as usize;
        let room = from % W;
        let most = most.min(if side > 0.0 { W - 2 - room } else { room - 1 });
        let is_rubble = |by: u32| by < ROCK && self.bits[by as usize].stuff == Stuff::Rubble;
        let Some(end) = (1..=most).find(|d| !is_rubble(self.taken_by[on(*d)])) else { return false };
        if end == 1 || self.taken_by[on(end)] != NOTHING { return false; }
        for d in (0..end).rev() {
            let who = self.taken_by[on(d)] as usize;
            self.bits[who].x += side;
            self.taken_by[on(d + 1)] = who as u32;
        }
        self.taken_by[from] = NOTHING;
        true
    }

    fn hand_on_speed(&mut self, k: usize, x: f32, y: f32) {
        let met = if self.free(x, y) { NOTHING } else { self.taken_by[at((x as usize).min(W - 1), (y as usize).min(H - 1))] };
        let across = self.bits[k].across;
        self.bits[k].across *= SPEED_KEPT_AFTER_A_KNOCK;
        if met >= ROCK || met as usize == k { return; }
        let handed = across * (1.0 - SPEED_KEPT_AFTER_A_KNOCK) / if self.bits[met as usize].stuff == Stuff::Rubble { WEIGHT_OF_ROCK_OVER_WATER } else { 1.0 };
        self.bits[met as usize].across += handed;
    }

    fn step(&mut self, seconds: f32) {
        let fastest = MOST_CELLS_PER_STEP / seconds;
        let mut lowest_first: Vec<usize> = (0..self.bits.len()).collect();
        lowest_first.sort_by_key(|k| std::cmp::Reverse((self.bits[*k].cell(), *k)));
        self.steps += 1;
        self.press_out(seconds);
        lowest_first.sort_by_key(|k| std::cmp::Reverse((self.bits[*k].cell(), *k)));
        for k in lowest_first {
            let b = self.bits[k];
            if self.head[k] >= 1.0 && self.walled_in[b.cell()] { (self.bits[k].across, self.bits[k].down) = (0.0, 0.0); continue; }
            let down = (b.down + self.pull * seconds).clamp(-fastest, fastest);
            let across = b.across.clamp(-fastest, fastest);
            self.bits[k].down = down;
            if self.go(k, b.x + across * seconds, b.y + down * seconds) { continue; }
            self.hand_on_speed(k, b.x + across * seconds, b.y);
            if self.go(k, b.x, b.y + down * seconds) { continue; }
            self.bits[k].down = 0.0;
            if let Some(s) = [b.side, -b.side].into_iter().find(|s| self.free(b.x + s, b.y + 1.0) && self.free(b.x + s, b.y)) {
                self.go(k, b.x + s, b.y + 1.0);
                (self.bits[k].across, self.bits[k].side) = (0.0, s);
                continue;
            }
            self.bits[k].across = 0.0;
            if b.stuff == Stuff::Rubble { continue; }
            let runs = self.speed_under(0.5 + self.head[k]).min(fastest);
            if !self.go(k, b.x + b.side * runs * seconds, b.y) && !self.shoves_rubble(k, b.side) { self.bits[k].side = -b.side; }
        }
    }
}

fn half_break_cells(held: f32, person: f32) -> f32 { (HALF_WIDTH_OF_A_BREAK_OVER_PERSON * held.sqrt()).clamp(NARROWEST_HALF_BREAK_OVER_PERSON, WIDEST_HALF_BREAK_OVER_PERSON) * person }

/// Whoever breaks in has dug as far as the last stretch, and only that gives way.
fn last_stretch(g: &Ground, s: &Shut) -> usize { s.way_in().cells.len().saturating_sub(person_cells_at(g.zoom) as usize) }

fn dug_before(g: &Ground, s: &Shut) -> Vec<usize> {
    const HALF_A_TUNNEL_OVER_PERSON: f32 = 0.55;
    let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
    let holds_it_shut = |i: &usize| beside(*i).any(|n| inside.contains(&n) || beside(n).any(|m| inside.contains(&m)));
    hollowed(g, &s.way_in().cells[..last_stretch(g, s)], HALF_A_TUNNEL_OVER_PERSON * person_cells_at(g.zoom)).into_iter().filter(|i| !holds_it_shut(i)).collect()
}

fn wall_that_gives(g: &Ground, s: &Shut) -> Vec<usize> {
    let dug: BTreeSet<usize> = dug_before(g, s).into_iter().collect();
    let half = half_break_cells(s.held.person_squares(), person_cells_at(g.zoom));
    let mut wall: Vec<usize> = hollowed(g, &s.way_in().cells[last_stretch(g, s)..], half).into_iter().filter(|i| !dug.contains(i)).collect();
    let struck = s.way_in().cells[last_stretch(g, s)];
    wall.sort_by_key(|i| ((((i % W) as f32 - (struck % W) as f32).hypot((i / W) as f32 - (struck / W) as f32) / ragged(g, *i) * 64.0) as usize, *i));
    wall
}

const LEAST_RAGGED: f32 = 0.72;
const MOST_RAGGED: f32 = 1.17;

fn ragged(g: &Ground, i: usize) -> f32 { LEAST_RAGGED + (MOST_RAGGED - LEAST_RAGGED) * noise(g.seed ^ 0x5EA, (i % W) as f32 / 2.6, (i / W) as f32 / 2.6) }

/// Water outside that lies against what is dug or gives way.
fn water_at_the_wall(g: &Ground, s: &Shut, dug: &[usize], wall: &[usize]) -> Vec<usize> {
    let mut met = vec![false; N];
    for i in &s.cells { met[*i] = true; }
    let (mut pool, mut k) = (vec![], 0);
    let mut wets = |from: usize, pool: &mut Vec<usize>| for n in beside(from) { if !met[n] && g.cell[n] == Cell::Water { met[n] = true; pool.push(n); } };
    for i in dug.iter().chain(wall) { wets(*i, &mut pool); }
    while k < pool.len() { let i = pool[k]; k += 1; wets(i, &mut pool); }
    pool.sort_unstable();
    pool
}

fn hollowed(g: &Ground, way: &[usize], half: f32) -> Vec<usize> {
    let (mut met, mut out) = (vec![false; N], vec![]);
    let far = half * MOST_RAGGED;
    for i in way {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        for b in (y - far).max(2.0) as usize..=((y + far) as usize).min(H - 3) { for a in (x - far).max(2.0) as usize..=((x + far) as usize).min(W - 3) {
            let n = at(a, b);
            if g.solid(n) && !met[n] && (n == *i || (a as f32 - x).hypot(b as f32 - y) <= half * ragged(g, n)) { met[n] = true; out.push(n); }
        } }
    }
    out
}

fn even_out(open: &[bool], field: &mut [f32]) {
    const SHARE_PASSED_ON: f32 = 0.24;
    let was = field.to_vec();
    for i in W + 1..N - W - 1 {
        if !open[i] || i % W == 0 || i % W >= W - 2 { continue; }
        for n in [i + 1, i + W] { if open[n] { let passed = SHARE_PASSED_ON * (was[i] - was[n]); field[i] -= passed; field[n] += passed; } }
    }
}

fn kept(field: &[f32]) -> Vec<(usize, f32)> { field.iter().copied().enumerate().filter(|(_, v)| *v > LEAST_WORTH_KEEPING).collect() }

impl Release {
    pub fn of(g: &Ground, s: &Shut, breaks_at: f32, seconds: f32) -> Self {
        let person = person_cells_at(g.zoom);
        let pull = 9.8 * g.land.gravity() / metres_per_cell(g);
        let (dug, wall) = (dug_before(g, s), wall_that_gives(g, s));
        let mouth = s.way_in().cells[last_stretch(g, s)];
        let place = |i: usize| ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
        let toward = (place(mouth).0 - s.middle.0, place(mouth).1 - s.middle.1);
        let toward = { let long = toward.0.hypot(toward.1).max(1.0); (toward.0 / long, toward.1 / long) };
        let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
        let mut taken_by: Vec<u32> = (0..N).map(|i| if g.cell[i] == Cell::Air { NOTHING } else { ROCK }).collect();
        for i in &dug { taken_by[*i] = NOTHING; }
        let bits: Vec<Bit> = s.cells.iter().filter(|i| g.cell[**i] == Cell::Water).map(|i| Bit::resting_at(g, *i, Stuff::Fluid)).collect();
        let (top, low) = bits.iter().fold((f32::MAX, 0.0f32), |(t, l), b| (t.min(b.y), l.max(b.y)));
        let pushed_out_by_the_water = if bits.is_empty() { 0.0 } else { (2.0 * pull * 0.5 * (low - top + 1.0)).sqrt() };
        let pool = water_at_the_wall(g, s, &dug, &wall);
        for i in &pool { taken_by[*i] = NOTHING; }
        let mut f = Falling { taken_by, bits: vec![], head: vec![], pressed: vec![0.0; N], met_in: vec![0; N], walled_in: vec![false; N], steps: 0, pull };
        for i in &pool { f.add(Bit::resting_at(g, *i, Stuff::Fluid)); }
        for i in pool.iter().chain(&dug) { f.walled_in[*i] = true; }
        if !pool.is_empty() && !dug.is_empty() { f.come_to_rest(); }
        let outside: BTreeSet<usize> = f.bits.iter().map(Bit::cell).collect();
        for b in bits { f.add(b); }
        for i in s.cells.iter().chain(&wall).chain(&outside) { f.walled_in[*i] = true; }
        let mut open: Vec<bool> = (0..N).map(|i| g.open(i)).collect();
        for i in &dug { open[*i] = true; }
        let (mut light, mut dust) = (vec![0.0f32; N], vec![0.0f32; N]);
        for i in &s.cells { light[*i] = s.held.light * person.sq() / s.cells.len() as f32; }
        let (mut gone, mut poured) = (0, 0usize);
        let (mut moments, mut happenings) = (vec![], vec![]);
        for frame in 0..=(seconds * FRAMES_PER_SECOND as f32) as usize {
            let now = frame as f32 / FRAMES_PER_SECOND as f32;
            let (gone_before, poured_before) = (gone, poured);
            while gone < wall.len() && breaks_at + SECONDS_FOR_THE_WALL_TO_GIVE * gone as f32 / wall.len() as f32 <= now {
                let i = wall[gone];
                f.add(Bit { across: toward.0 * pushed_out_by_the_water, down: toward.1 * pushed_out_by_the_water, ..Bit::resting_at(g, i, Stuff::Rubble) });
                open[i] = true;
                dust[i] += DUST_FROM_A_BROKEN_CELL;
                gone += 1;
            }
            if gone > gone_before {
                let i = wall[gone - 1];
                happenings.push(Happening { second: now, x: place(i).0, y: place(i).1, stuff: Stuff::Rubble, cells: (gone - gone_before) as f32, hard: g.matter(i).hard, cells_per_second: (pull * person).sqrt() });
            }
            if gone > 0 {
                for _ in 0..STEPS_PER_FRAME { f.step(1.0 / (FRAMES_PER_SECOND * STEPS_PER_FRAME) as f32); }
                if s.held.light > 0.0 { for _ in 0..LIGHT_SPREADS_TIMES_PER_FRAME { even_out(&open, &mut light); } }
                for _ in 0..DUST_SPREADS_TIMES_PER_FRAME { even_out(&open, &mut dust); }
                dust.iter_mut().for_each(|d| *d *= 1.0 - DUST_THAT_SETTLES_EACH_FRAME);
                let went_through = |(k, b): (usize, &Bit)| b.stuff == Stuff::Fluid && !if k < pool.len() { &outside } else { &inside }.contains(&b.cell());
                poured = poured.max(f.bits.iter().enumerate().filter(|b| went_through(*b)).count());
                if poured > poured_before {
                    let stands_over_the_mouth = f.bits.iter().filter(|b| b.stuff == Stuff::Fluid && (inside.contains(&b.cell()) || outside.contains(&b.cell()))).map(|b| (mouth / W) as f32 - b.y).fold(0.0, f32::max);
                    happenings.push(Happening { second: now, x: place(mouth).0, y: place(mouth).1, stuff: Stuff::Fluid, cells: (poured - poured_before) as f32, hard: 0.0, cells_per_second: (2.0 * pull * stands_over_the_mouth.max(1.0)).sqrt() });
                }
            }
            moments.push(Moment {
                gone,
                fluid: f.bits.iter().filter(|b| b.stuff == Stuff::Fluid).map(Bit::cell).collect(),
                rubble: f.bits.iter().filter(|b| b.stuff == Stuff::Rubble).map(|b| (b.cell(), b.bed)).collect(),
                dust: kept(&dust), light: kept(&light), broken_now: gone - gone_before, poured_now: poured - poured_before,
            });
        }
        Release { pool, dug, wall, mouth: place(mouth), moments, happenings }
    }

    pub fn at(&self, sec: f32) -> &Moment { &self.moments[((sec * FRAMES_PER_SECOND as f32).round() as usize).min(self.moments.len() - 1)] }

    pub fn broke_away_by(&self, sec: f32) -> BTreeSet<usize> { self.dug.iter().chain(&self.wall[..self.at(sec).gone]).copied().collect() }

    pub fn ground_at(&self, g: &Ground, s: &Shut, sec: f32, lamps_inside: &[f32]) -> Ground {
        const LAMP_OF_FULL_LIGHT: f32 = 0.9;
        let m = self.at(sec);
        let mut now = g.clone();
        for i in s.cells.iter().filter(|i| g.cell[**i] == Cell::Water).chain(&self.dug).chain(&self.wall[..m.gone]) { (now.cell[*i], now.under[*i]) = (Cell::Air, true); }
        let fell_away = self.broke_away_by(sec);
        for t in &mut now.net.threads {
            let middle = at((0.5 * (t.a.0 + t.b.0)).clamp(0.0, W as f32 - 1.0) as usize, (0.5 * (t.a.1 + t.b.1)).clamp(0.0, H as f32 - 1.0) as usize);
            if fell_away.contains(&middle) { (t.b, t.r) = (t.a, 0.0); }
        }
        for i in &self.pool { now.cell[*i] = Cell::Air; }
        for i in &m.fluid { now.cell[*i] = Cell::Water; }
        self.carry_its_colour(g, m, &mut now);
        for (i, bed) in &m.rubble { (now.cell[*i], now.bed[*i], now.depth[*i]) = (Cell::Loose, *bed, 0.5); }
        for (i, v) in &m.light { now.lamp[*i] = (now.lamp[*i] + LAMP_OF_FULL_LIGHT * v).min(LAMP_OF_FULL_LIGHT); }
        for (lamp, inside) in now.lamp.iter_mut().zip(lamps_inside) { *lamp = (*lamp + inside).min(LAMP_OF_FULL_LIGHT); }
        now.relight();
        now
    }
}

impl Release {
    /// Water that seeped out of coloured rock keeps its colour wherever it runs.
    fn carry_its_colour(&self, g: &Ground, m: &Moment, now: &mut Ground) {
        const FARTHEST_WALL_THAT_SHADES_IT: usize = 8;
        let coloured: std::collections::BTreeMap<usize, crate::seep::Wet> = g.seep.pools.iter().map(|w| (w.i, *w)).collect();
        let moved: BTreeSet<usize> = self.pool.iter().copied().collect();
        now.seep.pools.retain(|w| !moved.contains(&w.i));
        for (from, i) in self.pool.iter().zip(&m.fluid) {
            let Some(was) = coloured.get(from) else { continue };
            let under_line = (1..=i / W).take_while(|d| now.cell[i - d * W] == Cell::Water).count() as f32;
            let off_the_wall = (1..FARTHEST_WALL_THAT_SHADES_IT).find(|d| [i.saturating_sub(*d), i + d, i.saturating_sub(d * W), i + d * W].iter().any(|n| *n < N && now.solid(*n))).unwrap_or(FARTHEST_WALL_THAT_SHADES_IT) as f32;
            now.seep.pools.push(crate::seep::Wet { i: *i, under_line, off_the_wall, ..*was });
        }
        now.seep.pools.sort_unstable_by_key(|w| w.i);
    }
}

#[cfg(feature = "default_look")]
/// Light gathered in crystal, seen in the air it pours through.
pub fn draw_light(g: &Ground, m: &Moment, px: &mut [[u8; 3]]) {
    use crate::pixels::OUT;
    const BRIGHTNESS_SEEN: f32 = 0.45;
    const STRONGEST: f32 = 0.7;
    const PALE: [f32; 3] = [255.0, 250.0, 236.0];
    if m.gone == 0 || m.light.is_empty() { return; }
    let mut held = vec![0.0f32; N];
    for (i, v) in &m.light { held[*i] = v.powf(BRIGHTNESS_SEEN); }
    let soft = crate::history::blur(&held, W, H, 3);
    for (p, c) in px.iter_mut().enumerate() {
        let i = at((p % (W * OUT)) / OUT, p / (W * OUT) / OUT);
        let lit = if g.solid(i) { 0.35 } else { 1.0 } * (STRONGEST * soft[i]).min(STRONGEST);
        if lit > LEAST_WORTH_KEEPING { for k in 0..3 { c[k] = (c[k] as f32 + (PALE[k] - c[k] as f32).max(0.0) * lit) as u8; } }
    }
}

#[cfg(feature = "default_look")]
pub fn draw_dust(g: &Ground, m: &Moment, px: &mut [[u8; 3]]) {
    use crate::pixels::OUT;
    const HAZE_OF_FULL_DUST: f32 = 0.85;
    const HAZE_OVER_A_PIECE: f32 = 0.35;
    let mut thick = vec![0.0f32; N];
    for (i, v) in &m.dust { thick[*i] = *v; }
    let tone = m.rubble.first().map_or([150.0; 3], |(_, bed)| g.kinds[(*bed).max(1) as usize - 1].tone);
    for (p, c) in px.iter_mut().enumerate() {
        let (x, y) = ((p % (W * OUT)) as f32 / OUT as f32, (p / (W * OUT)) as f32 / OUT as f32);
        let i = at(x as usize, y as usize);
        if thick[i] <= LEAST_WORTH_KEEPING { continue; }
        let drift = 0.55 + 0.9 * noise(g.seed ^ 0x5ED, x / 5.0, y / 4.0);
        let seen = if g.solid(i) { HAZE_OVER_A_PIECE } else { 1.0 };
        let haze = seen * (HAZE_OF_FULL_DUST * (1.0 - (-6.0 * thick[i] * drift).exp())).min(HAZE_OF_FULL_DUST);
        let lit = 0.45 + 0.75 * g.light[i].min(1.0);
        for k in 0..3 { c[k] = (c[k] as f32 * (1.0 - haze) + tone[k] * lit * haze).min(255.0) as u8; }
    }
}

#[cfg(feature = "default_look")]
pub fn shake(m: &Moment, person: f32, frame: usize, px: &mut Vec<[u8; 3]>) {
    use crate::pixels::OUT;
    const PIXELS_FOR_A_PERSON_SQUARE_BROKEN_AT_ONCE: f32 = 40.0;
    const MOST_PIXELS: f32 = 7.0;
    let hard = (PIXELS_FOR_A_PERSON_SQUARE_BROKEN_AT_ONCE * (m.broken_now as f32 + 0.3 * m.poured_now as f32) / person.sq()).min(MOST_PIXELS);
    if hard < 1.0 { return; }
    let (dx, dy) = ((hard * (frame as f32 * 2.4).sin()) as i32, (hard * (frame as f32 * 3.1).cos()) as i32);
    let (w, h) = ((W * OUT) as i32, (H * OUT) as i32);
    let was = px.clone();
    for (p, c) in px.iter_mut().enumerate() {
        let (x, y) = ((p as i32 % w + dx).clamp(0, w - 1), (p as i32 / w + dy).clamp(0, h - 1));
        *c = was[(y * w + x) as usize];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sealed::shut_places;

    const WIDE: usize = 70;
    const HIGH: usize = 50;

    fn a_hollow_beside_a_cave_full_of(what: Cell) -> (Ground, Shut) { a_hollow_behind(10, what) }

    fn a_hollow_behind(rock_cells: usize, what: Cell) -> (Ground, Shut) {
        const TOP_OF_THE_GROUND: usize = 250;
        const SEED: u64 = 9;
        let mut g = crate::tests::plain_ground(SEED).clone();
        (g.seep, g.net) = Default::default();
        for i in 0..N { let deep = i / W > TOP_OF_THE_GROUND; (g.cell[i], g.under[i], g.k[i]) = (if deep { Cell::Rock } else { Cell::Air }, deep, 0.0); }
        let mut fill = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>, what: Cell| for y in ys { for x in xs.clone() { g.cell[at(x, y)] = what; } };
        fill(500..700, 300..420, Cell::Air);
        fill(570..640, TOP_OF_THE_GROUND..300, Cell::Air);
        fill(500 - rock_cells - WIDE..500 - rock_cells, 320..320 + HIGH, what);
        let s = shut_places(&g).into_iter().max_by_key(|s| s.cells.len()).expect("the hollow just made");
        assert_eq!(s.cells.len(), WIDE * HIGH);
        (g, s)
    }

    #[test]
    fn every_cell_of_water_and_rock_is_still_there_after_the_break() {
        let (g, s) = a_hollow_beside_a_cave_full_of(Cell::Water);
        for m in &Release::of(&g, &s, 0.2, 3.0).moments {
            assert_eq!((m.fluid.len(), m.rubble.len()), (WIDE * HIGH, m.gone));
            let places: BTreeSet<usize> = m.fluid.iter().copied().chain(m.rubble.iter().map(|b| b.0)).collect();
            assert_eq!(places.len(), m.fluid.len() + m.rubble.len(), "two lie in one place");
        }
    }

    #[test]
    fn nothing_moves_before_the_break_and_what_is_heard_adds_up_to_what_got_out() {
        let (g, s) = a_hollow_beside_a_cave_full_of(Cell::Water);
        let r = Release::of(&g, &s, 0.5, 5.0);
        let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
        let left = |sec: f32| r.at(sec).fluid.iter().filter(|i| inside.contains(i)).count();
        assert_eq!(left(0.4), s.cells.len());
        assert!(left(5.0) * 4 < s.cells.len() * 3, "{} of {} still inside; by second {:?}", left(5.0), s.cells.len(), [0.6, 1.0, 1.5, 2.0, 3.0, 4.0].map(left));
        let heard: f32 = r.happenings.iter().filter(|h| h.stuff == Stuff::Fluid).map(|h| h.cells).sum();
        assert_eq!(heard as usize, r.moments.iter().map(|m| m.poured_now).sum::<usize>());
        assert!(heard as usize >= s.cells.len() - left(5.0));
    }

    #[test]
    fn a_pool_against_the_wall_runs_into_the_hollow_and_its_surface_sinks_by_as_much() {
        const FLOOR: usize = 345;
        const DEEP: usize = 40;
        let (mut g, _) = a_hollow_beside_a_cave_full_of(Cell::Air);
        for y in FLOOR - DEEP..FLOOR { for x in 500..700 { g.cell[at(x, y)] = Cell::Water; } }
        for y in FLOOR..420 { for x in 500..700 { g.cell[at(x, y)] = Cell::Rock; } }
        let s = shut_places(&g).into_iter().max_by_key(|s| s.cells.len()).expect("the hollow just made");
        let r = Release::of(&g, &s, 0.2, 4.0);
        let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
        let came_in = |m: &Moment| m.fluid.iter().filter(|i| inside.contains(i)).count();
        let last = r.moments.last().expect("moments");
        assert_eq!((r.pool.len(), came_in(&r.moments[0])), (DEEP * 200, 0));
        assert!(r.moments.iter().all(|m| m.fluid.len() == DEEP * 200), "water was made or lost");
        assert!(came_in(last) > 100, "only {} cells came in", came_in(last));
        let after = r.ground_at(&g, &s, 4.0, &[]);
        let left = r.pool.iter().filter(|i| after.cell[**i] == Cell::Water).count();
        assert!(left + came_in(last) <= DEEP * 200, "{left} left and {} came in", came_in(last));
        g.seep.pools = r.pool.iter().map(|i| crate::seep::Wet { i: *i, under_line: 0.0, deepest: 1.0, off_the_wall: 1.0, tint: [90.0; 3] }).collect();
        let coloured = r.ground_at(&g, &s, 4.0, &[]);
        assert_eq!(coloured.seep.pools.iter().map(|w| w.i).collect::<BTreeSet<_>>(), last.fluid.iter().copied().collect(), "colour stayed where the water no longer is");
    }

    #[test]
    fn a_lake_dug_through_from_below_has_run_down_before_the_wall_gives() {
        const ROCK_CELLS: usize = 70;
        let (mut g, _) = a_hollow_behind(ROCK_CELLS, Cell::Air);
        for y in 300..420 { for x in 500..700 { g.cell[at(x, y)] = if y < 310 { Cell::Air } else { Cell::Water }; } }
        let s = shut_places(&g).into_iter().max_by_key(|s| s.cells.len()).expect("the hollow just made");
        let r = Release::of(&g, &s, 0.5, 1.0);
        let at_first: BTreeSet<usize> = r.moments[0].fluid.iter().copied().collect();
        assert_eq!(at_first.len(), r.pool.len());
        let surface = at_first.iter().map(|i| i / W).min().unwrap_or(0);
        let dry = r.dug.iter().filter(|i| **i / W > surface + 1 && !at_first.contains(i)).count();
        assert!(!r.dug.is_empty() && dry * 20 <= r.dug.len(), "{dry} of {} dug cells are dry below the surface", r.dug.len());
    }

    #[test]
    fn a_tunnel_that_runs_along_the_hollow_does_not_open_it_before_the_wall_gives() {
        const ROCK_CELLS: usize = 70;
        let (g, mut s) = a_hollow_behind(ROCK_CELLS, Cell::Air);
        let (left, top) = (500 - ROCK_CELLS - WIDE, 320);
        let mut way = s.way_in().clone();
        way.cells = (left..500).rev().map(|x| at(x, top - 3)).collect();
        s.toward_a_person = Some(way);
        let r = Release::of(&g, &s, 0.5, 1.0);
        let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
        assert!(!r.dug.is_empty() && r.dug.iter().all(|i| beside(*i).all(|n| !inside.contains(&n))), "the tunnel touches the hollow");
    }

    #[test]
    fn a_break_is_as_ragged_as_the_rock_and_never_cut_off_straight() {
        let (g, mut s) = a_hollow_beside_a_cave_full_of(Cell::Air);
        s.held.food = 100.0;
        let wall = wall_that_gives(&g, &s);
        let half = half_break_cells(s.held.person_squares(), person_cells_at(g.zoom));
        let way = &s.way_in().cells[last_stretch(&g, &s)..];
        let from_the_way = |i: usize| way.iter().map(|w| ((i % W) as f32 - (w % W) as f32).hypot((i / W) as f32 - (w / W) as f32)).fold(f32::MAX, f32::min);
        assert!(wall.iter().any(|i| from_the_way(*i) > half), "nothing gave way beyond the plain half width");
        let (left, right) = (way.iter().map(|i| i % W).min().unwrap_or(0), way.iter().map(|i| i % W).max().unwrap_or(0));
        let edge: BTreeSet<usize> = (left..=right).filter_map(|x| wall.iter().filter(|i| *i % W == x).map(|i| i / W).min()).collect();
        assert!(edge.len() > 2, "its upper edge is straight: {edge:?}");
    }

    #[test]
    fn a_deep_place_is_dug_to_and_only_the_last_stretch_gives_way() {
        const ROCK_CELLS: usize = 70;
        let (g, s) = a_hollow_behind(ROCK_CELLS, Cell::Air);
        let r = Release::of(&g, &s, 0.5, 1.5);
        let before = r.ground_at(&g, &s, 0.3, &[]);
        assert!(r.dug.iter().all(|i| before.cell[*i] == Cell::Air) && r.wall.iter().all(|i| before.solid(*i)));
        let column = |i: usize| i % W;
        assert!(r.wall.iter().all(|i| column(*i) + 2 * person_cells_at(g.zoom) as usize > column(s.way_in().cells[0]) - ROCK_CELLS && column(*i) < 500 - ROCK_CELLS + 2 * person_cells_at(g.zoom) as usize));
        assert!(r.dug.iter().any(|i| column(*i) == 499), "the tunnel does not start in the cave");
    }

    #[test]
    fn light_let_out_is_neither_made_nor_lost() {
        let (g, mut s) = a_hollow_beside_a_cave_full_of(Cell::Air);
        s.held.light = 5.0;
        let r = Release::of(&g, &s, 0.1, 1.5);
        let sum = |m: &Moment| m.light.iter().map(|l| l.1).sum::<f32>();
        let (first, last) = (sum(&r.moments[0]), sum(&r.moments[45]));
        assert!((first - last).abs() < 0.05 * first, "{first} became {last}");
    }

    #[test]
    fn a_small_store_makes_a_small_break() {
        let (g, mut s) = a_hollow_beside_a_cave_full_of(Cell::Air);
        let mut broken = |held: f32| { s.held.food = held; wall_that_gives(&g, &s).len() };
        let (small, large) = (broken(2.0), broken(20.0));
        assert!(large > 2 * small, "{small} against {large}");
    }
}
