//! A world is a history: matter, and the episodes that worked on it in the order they came.
//! Everything happens on a canvas larger than the view; the view is chosen afterwards, where most took shape.
use crate::lattice::{branch, Fed, Lattice};
use crate::law::{adapt, Powers};
use crate::rng::{fbm, hash, noise, Rng};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

pub const CW: usize = 1440;
pub const CH: usize = 840;
const CN: usize = CW * CH;
/// Routes, growth and wear run on every second cell.
const RW: usize = CW / 2;
const RH: usize = CH / 2;
const RN: usize = RW * RH;
/// Slow flow runs on every fourth.
const QW: usize = CW / 4;
const QH: usize = CH / 4;
const QUIETS_EACH_AGE: f32 = 0.45;
const BEND_OF_A_RESTLESS_AGE: f32 = 0.20;
const BEND_BY_RISING_MELT: f32 = 0.12;
const WIDEST_ROOM_CELLS: f32 = 420.0;
const GREAT_ROOMS: usize = 3;
const PERSON_CELLS_WHERE_THE_LAND_IS_VAST: f32 = 13.3;
const WAIT_THAT_KEEPS_A_NOOK_OUT_OF_ITS_HALL: f32 = 30.0;
const FARTHEST_ZOOM: f32 = 0.07;
const NEAREST_ZOOM: f32 = 2.6;
const LEAN_TOWARD_FAR_VIEWS: f32 = 1.9;
const MOST_OF_THE_ROCK_HALLS_TAKE: f32 = 0.15;
const MOST_OF_THE_ROCK_NOOKS_TAKE: f32 = 0.16;
const LEAST_CELLS_THAT_FALL_WHOLE: usize = 1_500;
const LEAST_HALF_WIDTH_OF_A_ROOM_OVER_PERSON: f32 = 0.35;
const FEWEST_CELLS_SEEN_FROM_AFAR: usize = 900;
const PERSON_CELLS_AT_ZOOM_ONE: f32 = 19.0;
const PERSON_GROWS_WITH_ZOOM: f32 = 0.326;
const HALF_WIDTH_A_PERSON_NEEDS_OVER_HEIGHT: f32 = 0.35;
const HALF_WIDTH_OF_A_HALL_OVER_PERSON: f32 = 2.5;
const SHARE_OPEN_WHERE_A_PERSON_FITS: f32 = 0.985;
const LEAST_HOLLOW_LET_OUT_OVER_PERSON_SQUARED: f32 = 1.0;
const MOST_OF_THE_ROOM_A_CRYSTAL_TAKES: f32 = 0.45;
const SHARE_OF_SHOOTS_LEFT_WHEN_THEY_BRANCH: f32 = 0.22;
const SHARE_OF_WORLDS_WHOSE_CAVES_GROW_CRYSTAL: f32 = 0.4;
const HALF_WIDTH_OF_A_SHAFT_THAT_CHOKES_CELLS: f32 = 7.0;
const TALLEST_PILE_OVER_ITS_WIDTH: f32 = 0.7;
const CARVING_HELD_OFF_BY_UNREST: f32 = 0.85;

/// What matter is mixed from. Everything a rock does follows from its shares of these.
pub const STUFF: [&str; 9] = ["silica", "iron", "lime", "clay", "salt", "carbon", "copper", "sulfur", "ice"];
/// hard, dissolves, weight, creeps, leaks, feeds, and colour.
pub const NATURE: [[f32; 9]; 9] = [
    [0.95, 0.02, 2.6, 0.02, 0.30, 0.10, 206., 198., 188.],
    [0.75, 0.05, 3.4, 0.05, 0.20, 0.20, 134., 56., 36.],
    [0.60, 0.65, 2.5, 0.08, 0.40, 0.50, 214., 204., 178.],
    [0.18, 0.02, 2.3, 0.35, 0.05, 0.60, 94., 92., 100.],
    [0.15, 1.00, 1.8, 1.00, 0.02, 0.00, 230., 184., 176.],
    [0.25, 0.05, 1.6, 0.30, 0.50, 1.00, 36., 34., 38.],
    [0.42, 0.20, 3.0, 0.10, 0.20, 0.05, 46., 134., 112.],
    [0.20, 0.30, 2.0, 0.30, 0.30, 0.05, 214., 178., 50.],
    [0.22, 0.45, 0.9, 0.90, 0.02, 0.00, 172., 204., 222.],
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Glass { pub bends_light: f32, pub darkens_per_cell: f32 }

const GLASS: [Glass; 9] = [
    Glass { bends_light: 1.54, darkens_per_cell: 0.03 },
    Glass { bends_light: 2.90, darkens_per_cell: 1.60 },
    Glass { bends_light: 1.60, darkens_per_cell: 0.07 },
    Glass { bends_light: 1.56, darkens_per_cell: 0.60 },
    Glass { bends_light: 1.54, darkens_per_cell: 0.04 },
    Glass { bends_light: 2.40, darkens_per_cell: 1.80 },
    Glass { bends_light: 1.80, darkens_per_cell: 0.34 },
    Glass { bends_light: 2.00, darkens_per_cell: 0.12 },
    Glass { bends_light: 1.31, darkens_per_cell: 0.02 },
];

impl Glass {
    fn mixed(mix: &[f32; 9]) -> Self {
        let of = |part: fn(&Glass) -> f32| (0..9).map(|i| mix[i] * part(&GLASS[i])).sum::<f32>();
        Glass { bends_light: of(|g| g.bends_light), darkens_per_cell: of(|g| g.darkens_per_cell) }
    }
    pub fn mirrors(&self) -> f32 { ((self.bends_light - 1.0) / (self.bends_light + 1.0)).sq() }
}

/// How a body of matter came to be, which sets its grain.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Made { Deep, Settled, Blown, Melt, Grown, Frozen, Crystal, Vein, Root }

#[derive(Clone, Debug)]
pub struct Matter { pub mix: [f32; 9], pub made: Made, pub flow: f32, pub hard: f32, pub solv: f32, pub rho: f32, pub creep: f32, pub leak: f32, pub feed: f32, pub tone: [f32; 3], pub glass: Glass, pub lattice: Lattice, pub milk: f32 }

impl Matter {
    fn new(mix: [f32; 9], made: Made, flow: f32) -> Self {
        let sum: f32 = mix.iter().sum::<f32>().max(1e-6);
        let mix = mix.map(|v| v / sum);
        let of = |k: usize| (0..9).map(|i| mix[i] * NATURE[i][k]).sum::<f32>();
        // Cooling and crystal growth weld grains that settling only stacks.
        let weld = match made { Made::Melt | Made::Deep | Made::Crystal | Made::Vein => 0.35, Made::Grown => 0.15, _ => 0.0 };
        Matter { glass: Glass::mixed(&mix), lattice: Lattice::of(&mix, 0), milk: 0.0, made, flow, hard: (of(0) * (1.0 - 0.3 * flow) + weld).min(1.0), solv: of(1), rho: of(2), creep: of(3) * (1.0 - weld), leak: of(4), feed: of(5), tone: { let c = [of(6), of(7), of(8)]; let grey = (c[0] + c[1] + c[2]) / 3.0; c.map(|v| v + (grey * 1.04 - v) * 0.30) }, mix }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Settle, Blow, Melt, Cut, Dissolve, Rise, Fold, Break, Grow, Wear, Freeze, Gas, Crystal, Flood }
pub const ACTS: [Act; 14] = [Act::Settle, Act::Blow, Act::Melt, Act::Cut, Act::Dissolve, Act::Rise, Act::Fold, Act::Break, Act::Grow, Act::Wear, Act::Freeze, Act::Gas, Act::Crystal, Act::Flood];

#[cfg_attr(test, derive(Clone))]
pub struct Canvas {
    pub seed: u64,
    /// 0 is open, else one more than the place in `kinds`.
    pub mat: Vec<u8>,
    /// Where a grain was in the pile when it was laid: height through it, and way along it. Bending carries both.
    pub lay: Vec<f32>,
    pub along: Vec<f32>,
    pub kinds: Vec<Matter>,
    pub story: Vec<(Act, f32)>,
    /// Row the liquid stands at; past the bottom when there is none.
    pub level: usize,
    /// Size of things on the page: small is a mountain range, large is a hand's breadth of wall.
    pub zoom: f32,
    pub supply: [f32; 9],
    pub wall: Vec<u8>,
    pub unrest: Vec<f32>,
    pub foliage: Vec<crate::small::Foliage>,
    pub limbs: Vec<crate::root::Limb>,
    stirred: Vec<f32>,
    was_open: Vec<bool>,
    changed_in: Vec<u8>,
    /// What the source is giving now; it wanders, so neighbours in a pile are kin.
    vein: [f32; 9],
}

#[inline]
fn c(x: usize, y: usize) -> usize { y * CW + x }

#[derive(Clone, Copy, Debug, Default)]
pub struct Explored { pub person_cells: f32, pub persons_wide: f32, pub persons_high: f32, pub share_in_the_largest: f32, pub sealed: usize, pub share_sealed: f32, pub share_that_is_hall: f32 }

impl Explored {
    pub fn tell(&self) -> String {
        format!("a person is {:.1} cells; largest cave {:.0} persons wide, {:.0} high, {:.2} of all; {} sealed holding {:.2}; {:.2} is hall", self.person_cells, self.persons_wide, self.persons_high, self.share_in_the_largest, self.sealed, self.share_sealed, self.share_that_is_hall)
    }
}

pub struct Hollow { pub hidden: Vec<usize>, pub sealed: bool }

fn beside(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % CW, i / CW);
    [(x > 0).then(|| i - 1), (x + 1 < CW).then(|| i + 1), (y > 0).then(|| i - CW), (y + 1 < CH).then(|| i + CW)].into_iter().flatten()
}

fn joined(mut cells: Vec<usize>, met: &mut [bool], goes: impl Fn(usize) -> bool) -> Vec<usize> {
    for i in &cells { met[*i] = true; }
    let mut next = 0;
    while next < cells.len() {
        let i = cells[next];
        next += 1;
        let x = i % CW;
        for n in [(x > 0).then(|| i - 1), (x + 1 < CW).then(|| i + 1), i.checked_sub(CW), Some(i + CW).filter(|n| *n < CN)].into_iter().flatten() {
            if !met[n] && goes(n) { met[n] = true; cells.push(n); }
        }
    }
    cells
}

pub fn person_cells_at(zoom: f32) -> f32 { PERSON_CELLS_AT_ZOOM_ONE * zoom.powf(PERSON_GROWS_WITH_ZOOM) }

struct Spare { halls: usize, nooks: usize }

#[derive(Clone, Copy)]
struct Space { x: f32, y: f32, rx: f32, ry: f32 }

const LEAST_ROOF_OVER_WHAT_IS_EATEN_CELLS: usize = 9;

struct Met { eaten: bool, soonest: u64, holds_sideways: f32, holds_up_and_down: f32 }

#[derive(Default)]
struct PlaceHasher(u64);

impl Hasher for PlaceHasher {
    fn finish(&self) -> u64 { self.0 ^ self.0 >> 32 }
    fn write(&mut self, bytes: &[u8]) { for b in bytes { self.write_usize(*b as usize); } }
    fn write_usize(&mut self, place: usize) { self.0 = (self.0 ^ place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15); }
}

struct Front { wide_over_high: f32, floor: f32, lobe_cells: f32, wait_in_the_open: f32 }

impl Canvas {
    pub fn make(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x4157);
        let zoom = FARTHEST_ZOOM * (NEAREST_ZOOM / FARTHEST_ZOOM).powf(rng.unit().powf(LEAN_TOWARD_FAR_VIEWS));
        let common = [1.0, 0.8, 0.9, 0.9, 0.6, 0.5, 0.35, 0.35, 0.3];
        let supply = common.map(|a| a * (0.02 + rng.unit().cube()));
        let mut g = Canvas { seed, mat: vec![0; CN], lay: vec![0.0; CN], along: vec![0.0; CN], kinds: vec![], story: vec![], level: CH, zoom, supply, wall: vec![0; CN], unrest: vec![0.0; CW], foliage: vec![], was_open: vec![true; CN], changed_in: vec![0; CN], limbs: vec![], stirred: vec![0.0; CW], vein: [1.0; 9] };
        let deep: Vec<u8> = (0..3 + (rng.unit() * 5.0) as usize).map(|_| g.kind(&mut rng, Made::Deep, 0.0, 1.0)).collect();
        let (floor, knead, band) = (CH as f32 * rng.range(0.36, 0.70), rng.range(20.0, 110.0), rng.range(16.0, 70.0) * zoom.max(0.6));
        for x in 0..CW {
            let top = floor + (fbm(seed ^ 1, x as f32 / 260.0, 0.0) - 0.5) * 150.0;
            for y in 0..CH { if y as f32 > top {
                let i = c(x, y);
                let (u, v) = (x as f32, y as f32);
                g.lay[i] = v + knead * fbm(seed ^ 2, u / 190.0, v / 120.0);
                let t = g.lay[i] / band + noise(seed ^ 3, u / 210.0, v / 60.0);
                // Now and then a body of something else was caught up in it.
                let knot = fbm(seed ^ 14, u / (90.0 * zoom.max(0.6)), g.lay[i] / (30.0 * zoom.max(0.6)));
                let t = if knot > 0.70 { 900.0 } else { t.floor() };
                g.mat[i] = deep[(hash(seed ^ 4, t as i64, 0) * deep.len() as f32) as usize % deep.len()];
                g.along[i] = u;
            } }
        }
        // Each world leans on a few drivers and hardly knows the others.
        let mut lean: Vec<f32> = ACTS.iter().map(|_| 0.02 + rng.unit().cube()).collect();
        let n = 4 + (rng.unit() * 5.0) as usize;
        let lead = (rng.unit() * n as f32) as usize;
        let mut last = None;
        for e in 0..n {
            // Nothing can be carved, bent or drowned before something has been built.
            let fit = |a: Act| Some(a) != last && (e > 0 || matches!(a, Act::Settle | Act::Blow | Act::Melt | Act::Grow | Act::Freeze));
            let mut pick = rng.unit() * lean.iter().zip(ACTS).filter(|(_, a)| fit(*a)).map(|(l, _)| l).sum::<f32>();
            let act = ACTS.iter().zip(&lean).filter(|(a, _)| fit(**a)).find(|(_, l)| { pick -= **l; pick <= 0.0 }).map_or(Act::Settle, |(a, _)| *a);
            let force = if e == lead { rng.range(0.8, 1.0) } else { rng.range(0.15, 0.65) };
            g.act(act, force, &mut rng);
            // What drove an age is partly spent by it.
            if let Some(i) = ACTS.iter().position(|a| *a == act) { lean[i] *= 0.3; }
            last = Some(act);
        }
        g.remember_walls();
        // Water goes through every rock in the end: it hollows some of it and leaves minerals in the cracks.
        g.seep(&mut rng);
        if rng.unit() < 0.85 { let f = rng.range(0.25, 0.9); g.dissolve(f, &mut rng); }
        g.drop_loose();
        if rng.unit() < SHARE_OF_WORLDS_WHOSE_CAVES_GROW_CRYSTAL {
            let f = rng.range(0.3, 1.0);
            g.remember_walls();
            g.story.push((Act::Crystal, f));
            g.crystal(f, true, &mut rng);
        }
        g.date_what_changed();
        g
    }

    pub fn latest_age(&mut self, drivers: &[(Act, f32)]) {
        let mut rng = Rng::new(self.seed ^ 0x1A7E);
        for (act, force) in drivers {
            let (was, tops_were) = (self.mat.clone(), self.tops());
            self.act(*act, *force, &mut rng);
            if matches!(act, Act::Cut | Act::Wear) { self.spare_restless_ground(&was, &tops_were); }
        }
        self.break_restless_ground(&mut rng);
        self.mellow_quiet_ground(&mut rng);
        self.drop_loose();
        self.slide_loose_ground();
        self.remember_walls();
        self.date_what_changed();
    }

    fn remember_walls(&mut self) {
        for (wall, m) in self.wall.iter_mut().zip(&self.mat) { if *m != 0 { *wall = *m; } }
    }

    pub fn seen_from_afar(&self) -> Vec<u8> {
        let wood: Vec<bool> = std::iter::once(false).chain(self.kinds.iter().map(|m| m.made == Made::Root)).collect();
        let top = self.ground_tops();
        let clear = |i: usize| self.wall[i] == 0 && (self.mat[i] == 0 || (wood[self.mat[i] as usize] && i / CW < top[i % CW]));
        let mut sky = vec![false; CN];
        joined((0..CW).filter(|i| clear(*i)).collect(), &mut sky, clear);
        let mut whole = self.mat.clone();
        for i in 0..CN {
            let hollow = whole[i] == 0 || wood[whole[i] as usize];
            if sky[i] { whole[i] = 0; } else if hollow { whole[i] = if self.wall[i] != 0 { self.wall[i] } else if i >= CW { whole[i - CW] } else { 0 }; }
        }
        let mut met = vec![false; CN];
        for first in 0..CN {
            if met[first] || whole[first] == 0 { continue; }
            let cells = joined(vec![first], &mut met, |i| whole[i] != 0);
            if cells.len() < FEWEST_CELLS_SEEN_FROM_AFAR { for i in cells { whole[i] = 0; } }
        }
        whole
    }

    pub fn act(&mut self, act: Act, f: f32, rng: &mut Rng) {
        self.remember_walls();
        self.story.push((act, f));
        self.vein = [0; 9].map(|_| (4.0 * (rng.unit() - 0.5)).exp());
        let before = matches!(act, Act::Settle | Act::Blow | Act::Melt | Act::Freeze).then(|| self.beds());
        self.stirred.fill(if act == Act::Melt { BEND_BY_RISING_MELT * f } else { 0.0 });
        match act {
            Act::Settle => self.settle(f, false, rng),
            Act::Blow => self.settle(f, true, rng),
            Act::Melt => self.melt(f, rng),
            Act::Cut => self.cut(f, rng),
            Act::Dissolve => self.dissolve(f, rng),
            Act::Rise => self.rise(f, rng),
            Act::Fold => self.fold(f, rng),
            Act::Break => self.breaks(f, rng),
            Act::Grow => self.grow(f, rng),
            Act::Wear => self.wear(f, rng),
            Act::Freeze => self.freeze(f, rng),
            Act::Gas => self.gas(f, rng),
            Act::Crystal => self.crystal(f, false, rng),
            Act::Flood => { let t = self.tops(); let (lo, hi) = (t.iter().min().copied().unwrap_or(0), t.iter().max().copied().unwrap_or(CH)); self.level = (hi as f32 - (hi - lo) as f32 * (0.15 + 0.9 * f)).max(8.0) as usize; }
        }
        let pushed = matches!(act, Act::Rise | Act::Fold | Act::Break | Act::Melt);
        for (u, moved) in self.unrest.iter_mut().zip(&self.stirred) { *u = adapt(*u, if pushed { moved / BEND_OF_A_RESTLESS_AGE } else { 0.0 }, 1.0, 1.0, QUIETS_EACH_AGE); }
        if let Some(b) = before { self.load(&b); }
        if matches!(act, Act::Fold | Act::Break | Act::Rise | Act::Melt | Act::Cut) { self.slump(rng); }
        self.date_what_changed();
    }

    fn date_what_changed(&mut self) {
        let now = self.story.len() as u8;
        for i in 0..CN {
            let open = self.mat[i] == 0;
            if open != self.was_open[i] { (self.was_open[i], self.changed_in[i]) = (open, now); }
        }
    }

    /// Each age lasts as long as it is strong, and counts from the one that last opened or closed the place.
    pub fn time_as_it_is(&self, i: usize) -> f32 {
        let last = if (self.mat[i] == 0) == self.was_open[i] { self.changed_in[i] as usize } else { self.story.len() };
        self.story[last.saturating_sub(1).min(self.story.len() - 1)..].iter().map(|(_, force)| force).sum()
    }

    /// What was laid presses down what it lies on, most under the thickest of it.
    fn load(&mut self, before: &[f32]) {
        let now = self.beds();
        let put: Vec<f32> = (0..CW).map(|x| (before[x] - now[x]).max(0.0)).collect();
        let sag = blur(&put, CW, 1, 80);
        let least = sag.iter().copied().fold(f32::MAX, f32::min);
        self.warp(move |x, y| (x, y - 0.30 * (sag[(x as usize).min(CW - 1)] - least)));
    }

    /// A slope steeper than its matter can stand comes down and lies at the foot as rubble.
    fn slump(&mut self, rng: &mut Rng) {
        let old = self.beds();
        let stand: Vec<f32> = (0..CW).map(|x| self.of(c(x, (old[x] as usize + 2).min(CH - 1))).map_or(0.6, |m| 0.55 + 4.5 * m.hard.cube())).collect();
        let (mut top, mut fell) = (old.clone(), vec![0.0f32; CW]);
        let long = (46.0 * self.zoom.max(0.6)) as usize;
        for (order, d) in [((1..CW).collect::<Vec<_>>(), 1i64), ((0..CW - 1).rev().collect(), -1)] {
            for x in order {
                // Walking this way, `low` is the ground just passed; what stands too high over it is cut back.
                let low = (x as i64 - d) as usize;
                let most = top[low] - stand[x] * (0.7 + 0.6 * noise(self.seed ^ 91, x as f32 / 11.0, 0.0));
                if top[x] >= most { continue; }
                let cut = most - top[x];
                top[x] = most;
                for q in 1..=long { let n = low as i64 - d * q as i64; if n < 0 || n >= CW as i64 { break; } fell[n as usize] += cut * 0.7 * 2.0 * (1.0 - q as f32 / long as f32) / long as f32; }
            }
        }
        for x in 0..CW { for y in old[x] as usize..(top[x] as usize).min(CH) { self.mat[c(x, y)] = 0; } }
        let wide: Vec<f32> = widths_of_floors(&old).iter().zip(widths_of_floors(&top)).map(|(a, b)| a.min(b)).collect();
        let narrowest_near = |x: usize| wide[x.saturating_sub(6)..(x + 7).min(CW)].iter().copied().fold(f32::MAX, f32::min);
        let fell: Vec<f32> = blur(&fell, CW, 1, 6).iter().enumerate().map(|(x, fell)| fell.min(narrowest_near(x) * TALLEST_PILE_OVER_ITS_WIDTH)).collect();
        let fell = blur(&fell, CW, 1, 3);
        if fell.iter().all(|v| *v < 1.5) { return; }
        let rubble = self.kind(rng, Made::Settled, 0.96, 0.3);
        for x in 0..CW {
            for y in (top[x] - fell[x].min(70.0 * self.zoom.max(0.7))).max(2.0) as usize..(top[x] as usize).min(CH) {
                let i = c(x, y);
                if self.mat[i] == 0 { self.mat[i] = rubble; self.lay[i] = top[x] - y as f32; self.along[i] = x as f32; }
            }
        }
    }

    fn let_fall(&mut self, piece: &[usize]) {
        let own: std::collections::HashSet<usize> = piece.iter().copied().collect();
        let room_under = |i: usize| {
            let room = (1..).take_while(|d| i + d * CW < CN && self.mat[i + d * CW] == 0).count();
            (!own.contains(&(i + (room + 1) * CW))).then_some(room)
        };
        let fall = piece.iter().filter_map(|i| room_under(*i)).min().unwrap_or(0);
        if fall == 0 { return; }
        let was: Vec<(u8, f32, f32)> = piece.iter().map(|i| (self.mat[*i], self.lay[*i], self.along[*i])).collect();
        for i in piece { self.mat[*i] = 0; }
        for (i, (mat, lay, along)) in piece.iter().zip(was) { let to = i + fall * CW; (self.mat[to], self.lay[to], self.along[to]) = (mat, lay, along); }
    }

    fn slide_loose_ground(&mut self) {
        const HARDEST_THAT_SLIDES: f32 = 0.55;
        const STEEPEST_STEP_CELLS: usize = 2;
        const MOST_SWEEPS: usize = 4000;
        let slides: Vec<bool> = self.kinds.iter().map(|m| m.made == Made::Frozen || matches!(m.made, Made::Settled | Made::Blown) && m.hard < HARDEST_THAT_SLIDES).collect();
        let mut top = self.tops();
        for sweep in 0..MOST_SWEEPS {
            let mut moved = false;
            for step in 1..CW - 1 {
                let x = if sweep % 2 == 0 { step } else { CW - 1 - step };
                let i = c(x, top[x].min(CH - 1));
                if self.mat[i] == 0 || !slides[self.mat[i] as usize - 1] { continue; }
                let falls = |side: usize| (top[x]..CH).take_while(|y| self.mat[c(side, *y)] == 0).count();
                let (left, right) = (falls(x - 1), falls(x + 1));
                let (low, falls) = if right > left { (x + 1, right) } else { (x - 1, left) };
                if falls <= STEEPEST_STEP_CELLS || top[x] + falls >= CH { continue; }
                let to = c(low, top[x] + falls - 1);
                (self.mat[to], self.lay[to], self.along[to]) = (self.mat[i], self.lay[i], self.along[i]);
                self.mat[i] = 0;
                top[low] = top[low].min(top[x] + falls - 1);
                while top[x] < CH && self.mat[c(x, top[x])] == 0 { top[x] += 1; }
                moved = true;
            }
            if !moved { break; }
        }
    }

    /// Hot water comes up the easiest cracks and leaves what it carried in them.
    fn seep(&mut self, rng: &mut Rng) {
        let m = self.halves();
        let top = self.tops();
        for _ in 0..2 + (rng.unit() * 2.5) as usize {
            let mut k = self.ways(&m, |q| 0.04 + 0.4 * q.leak);
            let mut ends = vec![false; RN];
            for x in 1..RW - 1 { let y = (top[x * 2] / 2 + (rng.range(0.0, 60.0)) as usize).clamp(2, RH - 3); ends[y * RW + x] = true; }
            let from: Vec<usize> = (0..60).map(|_| (RH - 4) * RW + 4 + (rng.unit() * (RW - 9) as f32) as usize).collect();
            let flux = self.route(&mut k, &from, &ends, 0.25, 4, 7.0);
            let vein = self.kind(rng, Made::Vein, 0.0, 1.8);
            self.bore(&flux, rng.range(0.26, 0.56) * self.zoom.sqrt(), vein, false, |q| if q.made == Made::Frozen { 0.0 } else { 0.5 + q.hard });
        }
    }

    /// New matter from what the world has, sorted: `sharp` 0 mixes everything, 2 leaves nearly one thing.
    fn kind(&mut self, rng: &mut Rng, made: Made, flow: f32, sharp: f32) -> u8 {
        for v in &mut self.vein { *v = (v.powf(0.86) * (3.2 * (rng.unit() - 0.5)).exp()).clamp(0.02, 40.0); }
        let mut mix = self.supply;
        for i in 0..9 { mix[i] *= self.vein[i]; }
        match made {
            Made::Frozen => mix = [0.0, 0.0, 0.0, 0.02, 0.0, 0.0, 0.0, 0.0, 1.0],
            Made::Melt | Made::Deep => { for i in [2, 3, 4, 5, 8] { mix[i] *= 0.08; } mix[0] += 0.01; }
            Made::Grown => { for i in [0, 1, 3, 8] { mix[i] *= 0.1; } mix[2] += 0.02; }
            Made::Crystal | Made::Vein => { mix[3] = 0.0; mix[5] = 0.0; mix[1] *= if made == Made::Crystal { 0.6 } else { 0.1 }; mix[0] += 0.01; }
            _ => mix[8] *= 0.05,
        }
        let top = mix.iter().copied().fold(0.0, f32::max).max(1e-9);
        let mut m = Matter::new(mix.map(|v| (v / top).powf(1.0 + sharp)), made, flow);
        m.lattice = Lattice::of(&m.mix, self.seed ^ (self.kinds.len() as u64) << 20);
        if self.kinds.len() < 250 { self.kinds.push(m); }
        self.kinds.len() as u8
    }

    pub fn add_kind(&mut self, made: Made, tone: [f32; 3], hard: f32) -> u8 {
        let living = [0.0, 0.0, 1.0, 0.0, 0.0, 0.4, 0.0, 0.0, 0.0];
        self.kinds.push(Matter { tone, hard, ..Matter::new(living, made, 0.0) });
        self.kinds.len() as u8
    }

    pub fn of(&self, i: usize) -> Option<&Matter> { (self.mat[i] as usize).checked_sub(1).map(|k| &self.kinds[k]) }

    pub fn ground_tops(&self) -> Vec<usize> {
        let ground: Vec<bool> = std::iter::once(false).chain(self.kinds.iter().map(|m| m.made != Made::Root)).collect();
        (0..CW).map(|x| (0..CH).find(|y| ground[self.mat[c(x, *y)] as usize]).unwrap_or(CH)).collect()
    }

    pub fn tops(&self) -> Vec<usize> {
        let mut t = vec![CH; CW];
        for y in (0..CH).rev() { for x in 0..CW { if self.mat[c(x, y)] != 0 { t[x] = y; } } }
        t
    }

    /// Where falling matter comes to rest: it passes thin limbs and buries them.
    fn over_shafts(&self, top: &[f32]) -> Vec<f32> {
        let half = (HALF_WIDTH_OF_A_SHAFT_THAT_CHOKES_CELLS * self.zoom.max(1.0)) as usize;
        most_within(&most_within(top, half, f32::min), half, f32::max)
    }

    fn beds(&self) -> Vec<f32> {
        let least = (9.0 * self.zoom.max(0.8)) as usize;
        let top = (0..CW).map(|x| {
            let mut run = 0;
            for y in 0..CH { if self.mat[c(x, y)] != 0 { run += 1; if run >= least { return (y + 1 - run) as f32; } } else { run = 0; } }
            CH as f32 - 1.0
        }).collect::<Vec<f32>>();
        // A narrow tower does not hold up what falls round it, or the pile would hang off it in curtains.
        let reach = (34.0 * self.zoom.max(1.0)) as usize;
        let top = self.over_shafts(&top);
        most_within(&most_within(&top, reach, f32::max), reach, f32::min)
    }

    fn settle(&mut self, f: f32, wind: bool, rng: &mut Rng) {
        let total = f * rng.range(150.0, 380.0);
        let mut top = self.beds();
        let (mut laid, mut n) = (0.0, 0);
        while laid < total && n < 46 {
            n += 1;
            let flow = if wind { rng.range(0.5, 0.8) } else { rng.unit() };
            let m = self.kind(rng, if wind { Made::Blown } else { Made::Settled }, flow, 0.9);
            let mut thick = (2.0 + 26.0 * rng.unit() * rng.unit()) * self.zoom.max(0.7) * if rng.unit() < 0.14 { 2.6 } else { 1.0 };
            if wind { thick = thick.max(14.0 * self.zoom); }
            laid += thick;
            let (ph, wide) = (rng.range(0.0, 99.0), (300.0 - 240.0 * flow) * self.zoom.max(0.6));
            let mut sum = vec![0.0f32; CW + 1];
            for x in 0..CW { sum[x + 1] = sum[x] + top[x]; }
            let long = rng.range(5.0, 9.0) * thick;
            let old = top.clone();
            for x in 0..CW {
                let (l, h) = (x.saturating_sub(70), (x + 71).min(CW));
                let low = (old[x] - (sum[h] - sum[l]) / (h - l) as f32).max(0.0);
                let add = if wind {
                    // Blown sand climbs a long back and slides down a short face.
                    let u = (x as f32 / long + ph + 0.6 * noise(self.seed ^ 5, x as f32 / long / 2.0, ph)).fract();
                    thick * (0.35 + if u < 0.78 { u / 0.78 } else { (1.0 - u) / 0.22 }) + low * 0.10
                } else { (thick * ((1.6 + 1.6 * flow) * fbm(self.seed ^ n, x as f32 / wide + ph, 3.0) - 0.10 - 0.55 * flow)).max(0.0) + low * (0.42 - 0.30 * flow) };
                top[x] = (old[x] - add).max(2.0);
                for y in top[x] as usize..old[x] as usize {
                    let i = c(x, y);
                    if self.mat[i] != 0 { continue; }
                    self.mat[i] = m;
                    let up = old[x] - y as f32;
                    self.lay[i] = laid + if wind { up * 0.45 + 0.55 * x as f32 } else { up };
                    self.along[i] = x as f32;
                }
            }
        }
    }

    fn way_on_to_the_nearest_end(k: &[f32], from: &[usize], ends: &[bool], up: f32) -> Vec<u32> {
        const DEAREST_STEP: usize = 1 << 13;
        let (mut far, mut next) = (vec![u32::MAX; RN], vec![u32::MAX; RN]);
        let mut waiting: Vec<Vec<u32>> = vec![vec![]; DEAREST_STEP];
        let mut still_waiting = 0usize;
        for i in 0..RN { if ends[i] { far[i] = 0; waiting[0].push(i as u32); still_waiting += 1; } }
        let mut sought = vec![false; RN];
        let mut not_reached = 0usize;
        for i in from { if !sought[*i] { sought[*i] = true; not_reached += 1; } }
        let sides = [(-1i64, 0i64, 1.0f32), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0), (-1, -1, 1.41), (1, -1, 1.41), (-1, 1, 1.41), (1, 1, 1.41)];
        // The search walks back from the end, so a step down here is a step up for what flows.
        let steps = sides.map(|(dx, dy, l)| (dx, dy, l * (1.0 + up * -(dy as f32)).max(0.15) * 64.0));
        let mut d = 0u32;
        while still_waiting > 0 && not_reached > 0 {
            let mut here = std::mem::take(&mut waiting[d as usize % DEAREST_STEP]);
            still_waiting -= here.len();
            here.sort_unstable();
            for i in here.drain(..).map(|i| i as usize) {
                if d > far[i] { continue; }
                if sought[i] { sought[i] = false; not_reached -= 1; }
                let (x, y) = (i % RW, i / RW);
                for (dx, dy, step) in steps {
                    let (a, b) = (x as i64 + dx, y as i64 + dy);
                    if a < 1 || b < 1 || a >= RW as i64 - 1 || b >= RH as i64 - 1 { continue; }
                    let n = b as usize * RW + a as usize;
                    let cost = (step / k[n].max(0.02)) as u32 + 1;
                    debug_assert!((cost as usize) < DEAREST_STEP);
                    if d + cost < far[n] { (far[n], next[n]) = (d + cost, i as u32); waiting[(d + cost) as usize % DEAREST_STEP].push(n as u32); still_waiting += 1; }
                }
            }
            waiting[d as usize % DEAREST_STEP] = here;
            d += 1;
        }
        next
    }

    /// Cheapest ways from many sources to a set of ends; what is carried widens the way, so ways join into trunks.
    fn route(&self, k: &mut [f32], from: &[usize], ends: &[bool], up: f32, rounds: usize, gain: f32) -> Vec<f32> {
        let mut flux = vec![0.0f32; RN];
        for _ in 0..rounds {
            let next = Self::way_on_to_the_nearest_end(k, from, ends, up);
            flux.iter_mut().for_each(|v| *v = 0.0);
            for s in from {
                let (mut i, mut n) = (*s, 0);
                while next[i] != u32::MAX && n < 6000 { flux[i] += 1.0; i = next[i] as usize; n += 1; }
            }
            for i in 0..RN { if flux[i] > 0.0 { k[i] = adapt(k[i], flux[i] / from.len() as f32, gain, 0.5, 0.0); } }
        }
        flux
    }

    fn halves(&self) -> Vec<u8> { (0..RN).map(|i| self.mat[c(i % RW * 2, i / RW * 2)]).collect() }

    /// How easily anything gets through: soft or leaky ground, contacts, and cracks.
    fn ways(&self, m: &[u8], soft: impl Fn(&Matter) -> f32) -> Vec<f32> {
        let sp = 26.0 * self.zoom.max(0.5);
        (0..RN).map(|i| {
            let (x, y) = ((i % RW) as f32, (i / RW) as f32);
            if m[i] == 0 { return 6.0; }
            let q = &self.kinds[m[i] as usize - 1];
            let crack = (noise(self.seed ^ 31, x / sp, y / (sp * 2.4)) - 0.5).abs().min((noise(self.seed ^ 32, x / (sp * 2.0), y / sp) - 0.5).abs());
            let edge = i >= RW && m[i - RW] != m[i];
            soft(q) + if crack < 0.03 { 0.9 } else { 0.0 } + if edge { 0.5 } else { 0.0 } + 0.25 * hash(self.seed ^ 33, x as i64, y as i64)
        }).collect()
    }

    /// Paint a disc of open space (0) or matter wherever a route is busy.
    fn bore(&mut self, flux: &[f32], wide: f32, m: u8, over: bool, fit: impl Fn(&Matter) -> f32) {
        for i in 0..RN {
            if flux[i] <= 0.0 { continue; }
            let (x, y) = ((i % RW * 2) as f32, (i / RW * 2) as f32);
            let Some(q) = self.of(c(x as usize, y as usize)) else { continue };
            let r = wide * flux[i].powf(0.42) * fit(q) * (0.55 + 0.9 * noise(self.seed ^ 34, x / 23.0, y / 19.0));
            if r < 0.8 { continue; }
            for b in (y - r).max(0.0) as usize..=((y + r) as usize).min(CH - 1) { for a in (x - r).max(0.0) as usize..=((x + r) as usize).min(CW - 1) {
                let d = (a as f32 - x).hypot(b as f32 - y);
                let j = c(a, b);
                if d > r || (self.mat[j] == 0 && !over) || self.mat[j] == m { continue; }
                self.mat[j] = m;
                if m != 0 { (self.lay[j], self.along[j]) = (d, y); }
            } }
        }
    }

    /// Heat looks for the easiest way up, sets in the ways it took, and piles where it gets out.
    fn melt(&mut self, f: f32, rng: &mut Rng) {
        let m = self.halves();
        let mut k = self.ways(&m, |q| 0.10 + 0.5 * q.leak + 0.4 * q.creep);
        let mut ends = vec![false; RN];
        let top = self.tops();
        for x in 1..RW - 1 { let y = (top[x * 2] / 2).clamp(2, RH - 3); ends[(y - 1) * RW + x] = true; }
        let hearths = 1 + (rng.unit() * 3.0) as usize;
        let from: Vec<usize> = (0..70).map(|i| {
            let h = hash(self.seed ^ 35, i % hearths as i64, 0) * 0.8 + 0.1;
            let x = ((h + (rng.unit() - 0.5) * 0.30) * RW as f32).clamp(4.0, RW as f32 - 5.0) as usize;
            (RH - 4) * RW + x
        }).collect();
        let flux = self.route(&mut k, &from, &ends, 0.45, 7, 9.0);
        let wide = 1.8 * self.zoom.sqrt() * (0.6 + f);
        let kind = self.kind(rng, Made::Melt, 0.0, 0.8);
        self.bore(&flux, wide, kind, false, |_| 1.0);
        // Iron melt runs thin and flat; silica melt is stiff and piles.
        let stiff = (self.kinds[kind as usize - 1].mix[0] - 0.8 * self.kinds[kind as usize - 1].mix[1]).clamp(0.0, 1.0);
        let slope = 0.05 + 0.85 * stiff.sq() * rng.unit();
        let mut h = self.beds();
        let vents: Vec<(usize, f32)> = (1..RN - RW).filter(|i| ends[*i - 1] || ends[*i + 1] || ends[*i]).filter(|i| flux[*i + RW] > 0.0).map(|i| (i % RW * 2, flux[i + RW].sq())).collect();
        let all: f32 = vents.iter().map(|v| v.1).sum::<f32>().max(1.0);
        let pours = 3 + (f * 9.0) as usize;
        for p in 0..pours {
            let old = h.clone();
            for (vx, share) in &vents {
                for _ in 0..(share / all * f * 15000.0 / pours as f32) as usize {
                    let (mut x, mut n) = (*vx, 0);
                    loop {
                        let (l, r) = (x.saturating_sub(2), (x + 2).min(CW - 1));
                        let n1 = if h[l] > h[r] { l } else { r };
                        if h[n1] - h[x] <= 2.0 * slope * (0.35 + 1.3 * noise(self.seed ^ 36 ^ p as u64, x as f32 / 26.0, 0.0)) || n > 700 { break; }
                        x = n1;
                        n += 1;
                    }
                    h[x] -= 1.6;
                    h[(x + 1).min(CW - 1)] -= 1.6;
                    h[x.saturating_sub(1)] -= 1.6;
                }
            }
            h = blur(&h, CW, 1, 3);
            for x in 0..CW { h[x] = h[x].min(old[x]); }
            let kind = if p % 3 == 2 { self.kind(rng, Made::Melt, 0.0, 0.8) } else { kind };
            for x in 0..CW { for y in (h[x].max(2.0) as usize)..(old[x].max(2.0) as usize) {
                let i = c(x, y);
                if self.mat[i] == 0 { self.mat[i] = kind; self.lay[i] = old[x] - y as f32; self.along[i] = x as f32; }
            } }
            // Between pours it throws ash, thick near the vent and thin far out, so the hill is laced into the land round it.
            if p % 2 == 1 || vents.is_empty() { continue; }
            let ash = self.kind(rng, Made::Blown, 0.25, 0.6);
            let (far, much) = (rng.range(160.0, 520.0), rng.range(3.0, 11.0) * self.zoom.sqrt() * (0.5 + f));
            let base = h.clone();
            for x in 0..CW {
                let near = vents.iter().map(|v| v.0.abs_diff(x)).min().unwrap_or(CW) as f32;
                h[x] = (h[x] - much * (-near / far).exp() * (0.7 + 0.6 * noise(self.seed ^ 92 ^ p as u64, x as f32 / 40.0, 0.0))).max(2.0);
                for y in h[x] as usize..base[x].max(2.0) as usize {
                    let i = c(x, y);
                    if self.mat[i] == 0 { self.mat[i] = ash; self.lay[i] = base[x] - y as f32; self.along[i] = x as f32; }
                }
            }
        }
        // The last of it drains away and leaves the ways hollow.
        // It drains from the top, sets again in places, and swells where it stood longest.
        if rng.unit() < 0.7 {
            let (low, big) = (rng.range(0.25, 1.0) * RH as f32, rng.range(0.4, 0.8));
            let hollow: Vec<f32> = (0..RN).map(|i| {
                let (x, y) = ((i % RW) as f32, (i / RW) as f32);
                let v = fbm(self.seed ^ 97, x / 34.0, y / 26.0);
                if y > low || v < 0.44 { 0.0 } else { flux[i] * (0.15 + 9.0 * (v - 0.44)).min(2.0) }
            }).collect();
            self.bore(&hollow, wide * big, 0, false, |q| if q.made == Made::Melt { 1.0 } else { 0.0 });
        }
    }

    /// Rivers cut down; walls fall back until every bed stands as steep as it can.
    fn cut(&mut self, f: f32, rng: &mut Rng) {
        let mut top: Vec<f32> = self.tops().iter().map(|t| *t as f32).collect();
        let cap = rng.unit();
        for _ in 0..1 + (rng.unit() * (1.0 + 6.0 * f)) as usize {
            let x0 = (rng.unit() * CW as f32) as i64;
            let floor = (top[(x0 as usize).min(CW - 1)] + f * rng.range(60.0, 330.0)).min(CH as f32 - 14.0);
            let half = rng.range(1.0, 46.0);
            for dir in [-1i64, 1] {
                let (mut y, mut left, mut x) = (floor, 0.0f32, x0);
                while x >= 0 && x < CW as i64 {
                    if (x - x0).abs() as f32 > half {
                        left = left.min(0.0) + 1.0;
                        while left > 0.0 && y > 3.0 {
                            let h = self.of(c(x as usize, y as usize)).map_or(0.0, |m| m.hard);
                            left -= 1.0 / ((0.3 + (1.5 + 13.0 * cap) * h.cube()) * (0.5 + noise(self.seed ^ 15, x as f32 / 9.0, y / 12.0)));
                            y -= 1.0;
                        }
                    }
                    if y <= 4.0 { break; }
                    top[x as usize] = top[x as usize].max(y);
                    x += dir;
                }
            }
        }
        for x in 0..CW { for y in 0..(top[x] as usize).min(CH) { self.mat[c(x, y)] = 0; } }
    }

    fn dissolve(&mut self, f: f32, rng: &mut Rng) {
        let top = self.tops();
        let mut rooms: Vec<usize> = vec![];
        for pass in 0..1 + (f * 2.4) as usize {
            let m = self.halves();
            let mut k = self.ways(&m, |q| 0.05 + 1.2 * q.solv + 0.2 * q.leak);
            // Open sky is no way for water, or it would all run off over the land and hollow nothing.
            for i in 0..RN { if i / RW + 1 < top[i % RW * 2] / 2 { k[i] = 0.02; } }
            // Water stands at some depth under the land, and the hollows follow it.
            let land = top.iter().sum::<usize>() as f32 / CW as f32 / 2.0;
            let level = ((land + (RH as f32 - land) * (rng.range(0.15, 0.75) - 0.12 * pass as f32).max(0.08)) as usize).min(RH - 9);
            // The table is not ruled flat: it sags and rises a little with the land.
            let table: Vec<f32> = (0..RW).map(|x| level as f32 + 26.0 * (fbm(self.seed ^ 96 ^ pass as u64, x as f32 / 90.0, 0.0) - 0.5)).collect();
            for i in 0..RN { if m[i] != 0 && ((i / RW) as f32 - table[i % RW]).abs() < 3.0 { k[i] += 1.6; } }
            let mut ends = vec![false; RN];
            let side = if rng.unit() < 0.5 { 2 } else { RW - 3 };
            for y in level.saturating_sub(6)..(level + 6).min(RH - 2) { ends[y * RW + side] = true; }
            // It also sinks away through a few deep places, so ways cross under all of the land.
            for _ in 0..3 + (rng.unit() * 4.0) as usize { ends[level * RW + 4 + (rng.unit() * (RW - 9) as f32) as usize] = true; }
            let from: Vec<usize> = (0..150).map(|_| { let x = 3 + (rng.unit() * (RW - 6) as f32) as usize; (top[x * 2] / 2 + 1).min(RH - 4) * RW + x }).collect();
            let mut flux = self.route(&mut k, &from, &ends, -0.35, 6, 6.0);
            // Falling water only cuts a shaft; it is standing water that eats sideways.
            for i in 0..RN { flux[i] = flux[i].min(24.0) * if (i / RW) as f32 + 9.0 < table[i % RW] { 0.06 } else { 1.0 }; }
            // Water that finds nothing to dissolve only keeps a thread open.
            self.bore(&flux, 2.6 * self.zoom.sqrt() * (0.5 + f), 0, false, |q| 0.25 + 1.6 * q.solv.sqrt());
            // Where most water goes by, the roof comes down until it stands as an arch over its own rubble.
            let busy: Vec<usize> = (0..RN).filter(|i| flux[*i] > 0.0 && m[*i] != 0 && i / RW > top[i % RW * 2] / 2 + 14 && ((i / RW) as f32 - table[i % RW]).abs() < 14.0).collect();
            // Each doubling of size is about as common, and the greatest room is tried first, until one finds the depth it needs.
            let mut great = if pass == 0 { GREAT_ROOMS } else { 0 };
            let rock = self.mat.iter().filter(|m| **m != 0).count() as f32;
            let mut spare = Spare { halls: (rock * MOST_OF_THE_ROCK_HALLS_TAKE) as usize, nooks: (rock * MOST_OF_THE_ROCK_NOOKS_TAKE) as usize };
            for _ in 0..(12.0 + 26.0 * f) as usize {
                if busy.is_empty() || spare.halls == 0 { break; }
                // Ways crowd together where they leave the map, so a place is drawn first and the way nearest it second.
                let (at, dip) = (rng.range(0.06, 0.94) * RW as f32, rng.unit());
                let here: Vec<usize> = busy.iter().copied().filter(|i| ((i % RW) as f32 - at).abs() < 12.0).collect();
                if here.is_empty() { continue; }
                let i = here[(dip * here.len() as f32) as usize % here.len()];
                let (x, y) = ((i % RW * 2) as f32, (i / RW * 2) as f32);
                let soft = self.of(c(x as usize, y as usize)).map_or(0.5, |q| 0.45 + 0.8 * q.solv + 0.4 * (1.0 - q.hard));
                let share = if great > 0 { 0.92 } else { rng.unit().powf(1.5) };
                let restless = self.restless(x as usize);
                let rx = (11.0 * 28.0f32.powf(share) * self.zoom.powf(0.25).max(0.8) * soft * (0.7 + 0.5 * f) * (1.45 - 1.15 * restless)).min(WIDEST_ROOM_CELLS);
                let deep = (y - top[x as usize] as f32) / 1.6;
                if great > 0 && deep < 60.0 { continue; }
                great = great.saturating_sub(1);
                let ry = (rx * rng.range(0.30, 0.85) * (1.0 + 4.0 * restless.sq())).min(deep);
                if y - ry * 1.5 < top[x as usize] as f32 || y + ry > CH as f32 - 4.0 { continue; }
                if rx > LEAST_HALF_WIDTH_OF_A_ROOM_OVER_PERSON * self.person_cells() { rooms.push(i); }
                self.open_spaces_within_spaces(Space { x, y, rx, ry }, &top, &mut spare, rng);
            }
        }
        self.join_rooms(&rooms, rng);
    }

    fn open_spaces_within_spaces(&mut self, first: Space, top: &[usize], spare: &mut Spare, rng: &mut Rng) {
        const PLACES_TRIED_ALONG_A_WALL: usize = 12;
        const LEAST_ROOF_OVER_HALF_HEIGHT: f32 = 0.6;
        let smallest = (0.30 * self.person_cells()).max(4.0);
        let mut waiting = std::collections::VecDeque::from([(first, true)]);
        while let Some((s, hall)) = waiting.pop_front() {
            let took = self.eat_outward(&[c(s.x as usize, s.y as usize)], (2.0 * s.rx * s.ry) as usize, &Front { wide_over_high: s.rx / s.ry, floor: s.y + 0.45 * s.ry, lobe_cells: 0.4 * s.rx.max(s.ry), wait_in_the_open: WAIT_THAT_KEEPS_A_NOOK_OUT_OF_ITS_HALL }, top);
            let left = if hall { &mut spare.halls } else { &mut spare.nooks };
            *left = left.saturating_sub(took);
            if spare.nooks == 0 { return; }
            for _ in 0..3 + (rng.unit() * 6.0) as usize {
                let rx = s.rx * rng.range(0.16, 0.62);
                let ry = (rx * rng.range(0.45, 1.25)).min(s.ry * 0.8);
                if rx.min(ry) < smallest { continue; }
                let weakest = (0..PLACES_TRIED_ALONG_A_WALL).filter_map(|_| {
                    let turn = rng.range(0.0, std::f32::consts::TAU);
let out = turn.sin().min(0.35);
                    let along = |d: usize| (s.x + turn.cos() * d as f32, s.y + out * d as f32);
                    let inside = |(x, y): (f32, f32)| x >= 2.0 && x <= CW as f32 - 3.0 && y >= 1.0 && y <= CH as f32 - 4.0;
                    let wall = (1..(3.0 * s.rx.max(s.ry)) as usize).find(|d| !inside(along(*d)) || self.mat[c(along(*d).0 as usize, along(*d).1 as usize)] != 0)?;
                    let (x, y) = along(wall);
                    if !inside((x, y)) { return None; }
                    if x < 2.0 || x > CW as f32 - 3.0 || y + ry > CH as f32 - 4.0 { return None; }
                    if y - ry * (1.0 + LEAST_ROOF_OVER_HALF_HEIGHT) < top[x as usize] as f32 { return None; }
                    let q = self.of(c(x as usize, y as usize))?;
                    Some((0.2 + q.solv + 0.4 * q.leak + 0.4 * (1.0 - q.hard) + 0.3 * rng.unit(), x, y))
                }).max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, x, y)) = weakest { waiting.push_back((Space { x, y, rx, ry }, false)); }
            }
        }
    }

    fn eat_outward(&mut self, from: &[usize], cells: usize, front: &Front, top: &[usize]) -> usize {
        let mut reached: BinaryHeap<_> = from.iter().map(|i| Reverse((0u64, *i))).collect();
        let mut met: HashMap<usize, Met, BuildHasherDefault<PlaceHasher>> = HashMap::default();
        let mut took = 0;
        while let Some(Reverse((when, i))) = reached.pop() {
            if took >= cells { break; }
            let here = met.entry(i).or_insert(Met { eaten: false, soonest: 0, holds_sideways: 0.0, holds_up_and_down: 0.0 });
            if std::mem::replace(&mut here.eaten, true) { continue; }
            if self.mat[i] != 0 { self.mat[i] = 0; took += 1; }
            let (x, y) = (i % CW, i / CW);
            for (a, b, sideways) in [(x.wrapping_sub(1), y, true), (x + 1, y, true), (x, y - 1, false), (x, y + 1, false)] {
                if a >= CW || b + 4 >= CH || b < top[a] + LEAST_ROOF_OVER_WHAT_IS_EATEN_CELLS { continue; }
                let next = met.entry(c(a, b)).or_insert_with(|| self.meets(a, b, front));
                if next.eaten { continue; }
                let then = when + if sideways { next.holds_sideways } else { next.holds_up_and_down } as u64 + 1;
                if then < next.soonest { next.soonest = then; reached.push(Reverse((then, c(a, b)))); }
            }
        }
        took
    }

    fn meets(&self, x: usize, y: usize, front: &Front) -> Met {
        const RUBBLE_SLOWS_IT: f32 = 7.0;
        const TICKS_PER_UNIT: f32 = 256.0;
        if self.mat[c(x, y)] == 0 { return Met { eaten: false, soonest: u64::MAX, holds_sideways: front.wait_in_the_open * TICKS_PER_UNIT, holds_up_and_down: front.wait_in_the_open * TICKS_PER_UNIT }; }
        let rubble = if y as f32 > front.floor + 9.0 * (noise(self.seed ^ 93, x as f32 / 21.0, front.floor) - 0.5) { RUBBLE_SLOWS_IT } else { 1.0 };
        let holds = self.withstands(x, y, front.lobe_cells);
        Met { eaten: false, soonest: u64::MAX, holds_sideways: holds * rubble * TICKS_PER_UNIT, holds_up_and_down: holds * front.wide_over_high * rubble * TICKS_PER_UNIT }
    }

    fn withstands(&self, x: usize, y: usize, lobe_cells: f32) -> f32 {
        const BED_CELLS: f32 = 7.0;
        let i = c(x, y);
        let Some(q) = self.of(i) else { return 0.0 };
        let (u, v) = (x as f32, y as f32);
        let lobes = fbm(self.seed ^ 95, u / lobe_cells.max(6.0), v / lobe_cells.max(6.0)) - 0.5;
        let grit = noise(self.seed ^ 94, u / 4.0, v / 4.0) - 0.5;
        let bed = noise(self.seed ^ 97 ^ self.mat[i] as u64, self.lay[i] / BED_CELLS, 0.0) - 0.5;
        (0.35 + 0.9 * q.hard + 0.5 * (1.0 - q.solv) - 0.25 * q.leak).max(0.15) * (3.4 * lobes + 1.0 * grit + 2.2 * bed).exp()
    }

    fn join_rooms(&mut self, rooms: &[usize], rng: &mut Rng) {
        const LEVEL_WAYS_OVER_STEEP_ONES: f32 = 2.5;
        const LEAST_PASSAGE_OVER_PERSON: f32 = 0.7;
        const MOST_PASSAGE_OVER_PERSON: f32 = 6.0;
        const WIDEST_PASSAGE_CELLS: f32 = 60.0;
        const LEAST_ROOF_CELLS: usize = 10;
        if rooms.is_empty() { return; }
        let top = self.tops();
        let m = self.halves();
        let deep = rooms.iter().map(|i| i / RW).sum::<usize>() as f32 / rooms.len() as f32;
        let mut k = self.ways(&m, |q| 0.10 + 0.8 * q.solv + 0.3 * q.leak + 0.3 * (1.0 - q.hard));
        for (i, k) in k.iter_mut().enumerate() {
            let (x, y) = (i % RW, i / RW);
            if y * 2 < top[x * 2] + LEAST_ROOF_CELLS { *k = 0.02; }
            if m[i] != 0 { *k *= 1.0 + LEVEL_WAYS_OVER_STEEP_ONES * (-((y as f32 - deep) / 30.0).sq()).exp(); }
        }
        let valley = (6..RW - 6).max_by_key(|x| top[x * 2]).unwrap_or(RW / 2);
        let mut ends = vec![false; RN];
        ends[(top[valley * 2] / 2 + 1).min(RH - 3) * RW + valley] = true;
        let flux = self.route(&mut k, rooms, &ends, 0.0, 4, 8.0);
        let mut eaten = vec![];
        let mut more = 0.0;
        let narrowest = self.person_cells() * LEAST_PASSAGE_OVER_PERSON;
        let wide = narrowest * (MOST_PASSAGE_OVER_PERSON / LEAST_PASSAGE_OVER_PERSON).powf(rng.unit());
        let busiest = flux.iter().copied().fold(1.0, f32::max);
        for i in 0..RN {
            if flux[i] <= 0.0 { continue; }
            let (x, y) = ((i % RW * 2) as f32, (i / RW * 2) as f32);
            let r = ((wide * (flux[i] / busiest).powf(0.4)).max(narrowest) * (0.75 + 0.6 * noise(self.seed ^ 35, x / 60.0, y / 40.0))).min(WIDEST_PASSAGE_CELLS);
            eaten.push(c(x as usize, y as usize));
            more += 2.0 * (r - narrowest).max(0.0) + 0.5 * narrowest;
            let r = r.min(narrowest);
            for b in (y - r).max(1.0) as usize..=((y + 0.7 * r) as usize).min(CH - 3) { for a in (x - r).max(0.0) as usize..=((x + r) as usize).min(CW - 1) {
                let rough = 0.82 + 0.36 * fbm(self.seed ^ 36, a as f32 / 15.0, b as f32 / 9.0);
                if (a as f32 - x).hypot(b as f32 - y) <= r * rough { self.mat[c(a, b)] = 0; }
            } }
        }
        self.eat_outward(&eaten, more as usize, &Front { wide_over_high: 1.3, floor: CH as f32, lobe_cells: 3.0 * wide, wait_in_the_open: 0.12 }, &top);
    }

    /// Slow flow: heavy over light turns over, carrying everything with it.
    fn rise(&mut self, f: f32, rng: &mut Rng) {
        let (mut sx, mut sy): (Vec<f32>, Vec<f32>) = ((0..QW * QH).map(|i| (i % QW) as f32).collect(), (0..QW * QH).map(|i| (i / QW) as f32).collect());
        let hot: Vec<(f32, f32, f32)> = (0..1 + (rng.unit() * 6.0) as usize).map(|_| (rng.unit() * QW as f32, QH as f32 * rng.range(0.85, 1.05), rng.range(6.0, 26.0))).collect();
        let reach = (rng.range(5.0, 13.0) * self.zoom.sqrt()) as usize;
        for _ in 0..(14.0 + 40.0 * f) as usize {
            let mut push = vec![0.0f32; QW * QH];
            let weigh = |i: usize| {
                let (a, b) = (sx[i].clamp(0.0, QW as f32 - 1.0), sy[i].clamp(0.0, QH as f32 - 1.0));
                let q = self.of(c((a * 4.0) as usize, (b * 4.0) as usize));
                let heat: f32 = hot.iter().map(|(x, y, r)| (-((a - x) / r).sq() - ((b - y) / r).sq()).exp()).sum();
                q.map_or((2.0, 0.0), |q| (q.rho - 1.3 * heat, 0.30 + q.creep + heat))
            };
            for y in 1..QH - 1 { for x in 1..QW - 1 {
                let i = y * QW + x;
                let (l, r) = (weigh(i - 1), weigh(i + 1));
                push[i] = (r.0 - l.0) * l.1.min(r.1);
            } }
            let psi = blur(&push, QW, QH, reach.max(2));
            let (mut vx, mut vy, mut top) = (vec![0.0f32; QW * QH], vec![0.0f32; QW * QH], 1e-9f32);
            for y in 1..QH - 1 { for x in 1..QW - 1 {
                let i = y * QW + x;
                vx[i] = -(psi[i + QW] - psi[i - QW]);
                vy[i] = psi[i + 1] - psi[i - 1];
                top = top.max(vx[i].abs()).max(vy[i].abs());
            } }
            let dt = 0.9 / top;
            let (ox, oy) = (sx.clone(), sy.clone());
            for y in 1..QH - 1 { for x in 1..QW - 1 {
                let i = y * QW + x;
                let (a, b) = (x as f32 - vx[i] * dt, y as f32 - vy[i] * dt);
                sx[i] = pick(&ox, a, b);
                sy[i] = pick(&oy, a, b);
            } }
        }
        self.warp(|x, y| (pick(&sx, x / 4.0, y / 4.0) * 4.0, pick(&sy, x / 4.0, y / 4.0) * 4.0));
    }

    fn fold(&mut self, f: f32, rng: &mut Rng) {
        let stiff: Vec<f32> = (0..QW * QH).map(|i| self.of(c(i % QW * 4, i / QW * 4)).map_or(0.05, |m| 0.10 + m.hard * (1.0 - m.creep))).collect();
        let stiff = blur(&stiff, QW, QH, 2);
        let wave = rng.range(26.0, 70.0) * self.zoom.powf(0.3);
        let (r1, r2) = ((wave / 8.0) as usize + 1, (wave / 2.2) as usize + 2);
        let mut w: Vec<f32> = (0..QW * QH).map(|i| fbm(self.seed ^ 41, (i % QW) as f32 / (wave * 0.6), (i / QW) as f32 / (wave * 1.8)) - 0.5).collect();
        for _ in 0..12 {
            let (a, b) = (blur(&w, QW, QH, r1), blur(&w, QW, QH, r2));
            for i in 0..w.len() { w[i] += (a[i] - b[i]) * stiff[i] * 2.2; }
            // Beds lie on each other, so what one does its neighbours must follow.
            w = blur(&w, QW, QH, 2);
            let top = w.iter().fold(1e-6f32, |s, v| s.max(v.abs()));
            w.iter_mut().for_each(|v| *v /= top);
        }
        // Below some depth the ground slides whole and does not fold.
        for i in 0..w.len() { w[i] *= ((QH - i / QW) as f32 / (0.30 * QH as f32)).min(1.0); }
        let steep = |w: &[f32], s: usize| (0..w.len() - s).filter(|i| i % QW + 1 < QW).map(|i| (w[i + s] - w[i]).abs()).fold(1e-6f32, f32::max);
        let tight = f * rng.range(0.5, 1.5);
        let scale = (tight * 4.0 / steep(&w, 1)).min(0.72 * 4.0 / steep(&w, QW));
        w.iter_mut().for_each(|v| *v *= scale);
        let (lean, tilt) = (rng.range(-0.5, 0.5).min(0.75 / tight.max(0.1)).max(-0.75 / tight.max(0.1)), rng.range(-0.22, 0.22) * f);
        let mut worst: Vec<(f32, usize)> = (QW * 4..QW * (QH - 8)).filter(|i| (8..QW - 8).contains(&(i % QW))).map(|i| ((w[i + 1] - w[i]).abs() / 4.0 * stiff[i], i)).collect();
        worst.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut faults: Vec<(f32, f32, f32)> = vec![];
        for (v, i) in worst.iter().take(4000) {
            if *v < 0.36 || faults.len() >= 3 { break; }
            let (x, y) = ((i % QW * 4) as f32, (i / QW * 4) as f32);
            if faults.iter().any(|q| (q.0 - x).abs() < 220.0) { continue; }
            faults.push((x, y, if w[*i + 1] > w[*i] { 1.0 } else { -1.0 }));
        }
        self.warp(|x, y| { let v = pick(&w, x / 4.0, y / 4.0); (x + lean * v, y + v + tilt * (x - CW as f32 / 2.0)) });
        for (x, y, side) in faults { let slip = rng.range(18.0, 60.0) * (0.4 + f); self.slip(x, y, 1.57 + side * rng.range(0.95, 1.2), slip * side); }
    }

    fn breaks(&mut self, f: f32, rng: &mut Rng) {
        for _ in 0..2 + (rng.unit() * 7.0 * f) as usize {
            let (px, py, a, slip) = (rng.unit() * CW as f32, rng.unit() * CH as f32, rng.range(0.5, 2.64), rng.range(-1.0, 1.0) * f * 95.0);
            self.slip(px, py, a, slip);
        }
    }

    /// One side of a break moves along it, most at its middle and less toward its ends and away from it.
    fn slip(&mut self, px: f32, py: f32, a: f32, slip: f32) {
        let (nx, ny, s) = (a.sin(), -a.cos(), self.seed);
        self.warp(move |x, y| {
            let d = (x - px) * nx + (y - py) * ny + 34.0 * (fbm(s ^ 43, x / 85.0, y / 85.0) - 0.5) + 5.0 * (noise(s ^ 44, x / 9.0, y / 9.0) - 0.5);
            if d <= 0.0 { return (x, y); }
            let t = ((x - px) * -ny + (y - py) * nx) / 520.0;
            let v = slip * (-t.sq()).exp() * (-d / 420.0).exp();
            (x - ny * v, y + nx * v)
        });
    }

    fn note_bending(&mut self, back: &impl Fn(f32, f32) -> (f32, f32)) {
        const APART_CELLS: f32 = 16.0;
        const DEPTHS: usize = 6;
        let tops = self.tops();
        let bent: Vec<f32> = (0..CW).map(|x| (0..DEPTHS).map(|k| {
            let y = (tops[x] + 40 * k).min(CH - 1) as f32;
            let (left, right) = (back(x as f32 - APART_CELLS / 2.0, y), back(x as f32 + APART_CELLS / 2.0, y));
            (right.0 - left.0 - APART_CELLS).hypot(right.1 - left.1) / APART_CELLS
        }).sum::<f32>() / DEPTHS as f32).collect();
        for (s, b) in self.stirred.iter_mut().zip(blur(&bent, CW, 1, 45)) { *s += b; }
    }

    pub fn restless(&self, x: usize) -> f32 { let u = self.unrest[x.min(CW - 1)]; u / (0.8 + u) }

    fn spare_restless_ground(&mut self, was: &[u8], tops_were: &[usize]) {
        let now = self.tops();
        for x in 0..CW {
            let carved = now[x].saturating_sub(tops_were[x]) as f32;
            let from = tops_were[x] + (carved * (1.0 - CARVING_HELD_OFF_BY_UNREST * self.restless(x))) as usize;
            for y in from..now[x].min(CH) { self.mat[c(x, y)] = was[c(x, y)]; }
        }
    }

    fn mellow_quiet_ground(&mut self, rng: &mut Rng) {
        const ROUNDED_OVER_CELLS: usize = 22;
        const ROOF_TOO_THICK_TO_WEAR_THROUGH_CELLS: usize = 20;
        const PASSES: usize = 3;
        let soil = self.kind(rng, Made::Settled, 0.96, 0.3);
        let quiet: Vec<f32> = (0..CW).map(|x| 0.5 * (1.0 - self.restless(x)).sq()).collect();
        for _ in 0..PASSES {
            let top = self.tops();
            let ground: Vec<f32> = (0..CN).map(|i| f32::from(self.mat[i] != 0 || i / CW > top[i % CW] + ROOF_TOO_THICK_TO_WEAR_THROUGH_CELLS)).collect();
            let share = blur(&ground, CW, CH, ROUNDED_OVER_CELLS);
            let over = self.over_shafts(&top.iter().map(|t| *t as f32).collect::<Vec<_>>());
            for x in 0..CW {
                if top[x] as f32 > over[x] + ROOF_TOO_THICK_TO_WEAR_THROUGH_CELLS as f32 { continue; }
                for y in top[x]..(top[x] + ROOF_TOO_THICK_TO_WEAR_THROUGH_CELLS).min(CH) { if share[c(x, y)] < quiet[x] { self.mat[c(x, y)] = 0; } }
                if top[x] >= CH || self.mat[c(x, top[x])] == 0 { continue; }
                for y in (1..top[x]).rev() {
                    let i = c(x, y);
                    if share[i] <= 1.0 - quiet[x] { break; }
                    (self.mat[i], self.lay[i], self.along[i]) = (soil, (top[x] - y) as f32, x as f32);
                }
            }
        }
    }

    fn break_restless_ground(&mut self, rng: &mut Rng) {
        const LEAST_RESTLESS_TO_BREAK: f32 = 0.45;
        const APART_CELLS: usize = 260;
        let mut places: Vec<usize> = (40..CW - 40).step_by(10).filter(|x| self.restless(*x) * rng.range(0.85, 1.15) > LEAST_RESTLESS_TO_BREAK).collect();
        for _ in 0..3 {
            if places.is_empty() { break; }
            let x = places[(rng.unit() * places.len() as f32) as usize % places.len()];
            places.retain(|o| o.abs_diff(x) > APART_CELLS);
            let (y, side) = (self.tops()[x] as f32, if rng.unit() < 0.5 { 1.0 } else { -1.0 });
            let throw = (25.0 + 75.0 * rng.unit()) * self.restless(x);
            self.slip(x as f32, y, std::f32::consts::FRAC_PI_2 + side * rng.range(0.05, 0.35), throw * side);
        }
    }

    /// Everything moves; `back` says where the grain now here came from.
    fn warp(&mut self, back: impl Fn(f32, f32) -> (f32, f32)) {
        self.note_bending(&back);
        self.remember_walls();
        let (m, l, a, w) = (self.mat.clone(), self.lay.clone(), self.along.clone(), self.wall.clone());
        for y in 0..CH { for x in 0..CW {
            let (sx, sy) = back(x as f32, y as f32);
            let i = c(x, y);
            if sy < 0.0 { self.mat[i] = 0; continue; }
            // Past the rim the ground carries on mirrored; a clamp would smear it into bars.
            let turn = |v: f32, n: f32| if v < 0.0 { -v } else if v > n { 2.0 * n - v } else { v }.clamp(0.0, n);
            let j = c(turn(sx, CW as f32 - 1.0) as usize, turn(sy, CH as f32 - 1.0) as usize);
            (self.mat[i], self.lay[i], self.along[i], self.wall[i]) = (m[j], l[j], a[j], w[j]);
            // Between grains of one pile the height is blended, or stretched ground shows its steps.
            if j % CW + 1 < CW && j + CW + 1 < CN && [j + 1, j + CW, j + CW + 1].iter().all(|n| m[*n] == m[j] && (l[*n] - l[j]).abs() < 9.0 && (a[*n] - a[j]).abs() < 9.0) {
                let (u, v) = (sx.abs().fract(), sy.fract());
                let mix = |f: &[f32]| (f[j] * (1.0 - u) + f[j + 1] * u) * (1.0 - v) + (f[j + CW] * (1.0 - u) + f[j + CW + 1] * u) * v;
                (self.lay[i], self.along[i]) = (mix(&l), mix(&a));
            }
        } }
    }

    /// Living matter: food comes in from the open to the few places that took hold, and the ways it comes are built up.
    fn grow(&mut self, f: f32, rng: &mut Rng) {
        let top = self.tops();
        let kind = self.kind(rng, Made::Grown, 0.0, 0.8);
        let z = self.zoom.sqrt();
        // Mats first: they thicken where the open side is, so bumps become heads.
        let (rad, dome) = ((rng.range(3.0, 9.0) * z) as usize, rng.unit());
        let mut on = vec![0u16; CN];
        for t in 1..(dome * (4.0 + 16.0 * f)) as u16 {
            let near = blur(&(0..CN).map(|i| (self.mat[i] != 0) as u8 as f32).collect::<Vec<_>>(), CW, CH, rad.max(2));
            for i in 0..CN {
                if self.mat[i] != 0 { continue; }
                let (x, y) = ((i % CW) as f32, (i / CW) as f32);
                if y < 6.0 || near[i] < 0.05 { continue; }
                let head = noise(self.seed ^ 61, x / (13.0 * z * (1.0 + 3.0 * dome)), y / 160.0 + 0.2 * noise(self.seed ^ 62, x / 20.0, y / 20.0));
                if near[i] > 0.62 - 0.52 * head.sq() { on[i] = t; }
            }
            for i in 0..CN { if on[i] == t { self.mat[i] = kind; self.lay[i] = t as f32 * 7.0; self.along[i] = (i % CW) as f32; } }
        }
        let m = self.halves();
        let holds = 1 + (rng.unit().sq() * 26.0) as usize;
        let (tall, fan, lean) = (f * rng.range(60.0, 260.0), rng.range(14.0, 190.0), rng.range(-0.6, 0.6));
        let mut ends = vec![false; RN];
        let mut from = vec![];
        for _ in 0..holds {
            let x = 12.0 + rng.unit() * (RW as f32 - 24.0);
            let y = (top[x as usize * 2] / 2).clamp(6, RH - 4);
            let Some(y) = (3..=y).rev().find(|y| m[y * RW + x as usize] == 0) else { continue };
            ends[y * RW + x as usize] = true;
            let own = rng.range(0.35, 1.0);
            for _ in 0..(rng.range(20.0, 90.0) * own) as usize {
                let u = rng.unit().sqrt();
                let (a, b) = (x + (rng.unit() - 0.5) * fan * own * (0.4 + u) + lean * tall * u * 0.5, y as f32 - tall * own * u);
                if a < 3.0 || b < 3.0 || a > RW as f32 - 4.0 { continue; }
                let j = b as usize * RW + a as usize;
                if m[j] == 0 { from.push(j); }
            }
        }
        if from.is_empty() { return; }
        let grain = rng.range(4.0, 16.0) * z;
        let mut k: Vec<f32> = (0..RN).map(|i| if m[i] != 0 { 0.02 } else { 0.12 + 1.6 * noise(self.seed ^ 63, (i % RW) as f32 / grain, (i / RW) as f32 / grain).cube() + 0.3 * hash(self.seed ^ 64, (i % RW) as i64, (i / RW) as i64) }).collect();
        let flux = self.route(&mut k, &from, &ends, 0.0, 6, 5.0);
        let limb = self.kind(rng, Made::Grown, 0.0, 0.8);
        let thick = rng.range(0.9, 2.6) * z;
        for i in 0..RN {
            if flux[i] <= 0.0 { continue; }
            let (x, y, r) = ((i % RW * 2) as f32, (i / RW * 2) as f32, thick * flux[i].powf(0.44) + 0.6);
            for b in (y - r).max(0.0) as usize..=((y + r) as usize).min(CH - 1) { for a in (x - r).max(0.0) as usize..=((x + r) as usize).min(CW - 1) {
                let (d, j) = ((a as f32 - x).hypot(b as f32 - y), c(a, b));
                if d <= r && self.mat[j] == 0 { self.mat[j] = limb; self.lay[j] = d; self.along[j] = y; }
            } }
        }
    }

    /// Wind takes what is open to it and soft, so soft beds are undercut and hard ones left standing.
    fn wear(&mut self, f: f32, rng: &mut Rng) {
        let mut m = self.halves();
        let mut worn = vec![0.0f32; RN];
        let from = if rng.unit() < 0.5 { 1i64 } else { -1 };
        for t in 0..(50.0 + 130.0 * f) as usize {
            if t % 5 == 0 { self.shed(&mut m); }
            let open = blur(&m.iter().map(|v| (*v == 0) as u8 as f32).collect::<Vec<_>>(), RW, RH, 5);
            let old = m.clone();
            for y in 2..RH - 2 { for x in 2..RW - 2 {
                let i = y * RW + x;
                if old[i] == 0 || !(old[i - 1] == 0 || old[i + 1] == 0 || old[i - RW] == 0 || old[i + RW] == 0) { continue; }
                let windward = old[(i as i64 + from) as usize] == 0;
                let gust = 0.4 + 1.2 * noise(self.seed ^ 51, x as f32 / 24.0, y as f32 / 9.0);
                worn[i] += open[i].sq() * (1.12 - self.kinds[old[i] as usize - 1].hard).max(0.04).sq() * gust * if windward { 1.7 } else { 0.7 };
                if worn[i] > 0.62 { m[i] = 0; }
            } }
        }
        for i in 0..CN { if m[(i / CW / 2) * RW + i % CW / 2] == 0 { self.mat[i] = 0; } }
    }

    fn shed(&self, m: &mut [u8]) {
        let held = held(m, RW, RH);
        for i in 0..RN { if !held[i] { m[i] = 0; } }
    }

    fn drop_loose(&mut self) { self.sort_loose(true); }

    pub fn clear_crumbs(&mut self) { self.sort_loose(false); }

    fn sort_loose(&mut self, large_ones_fall: bool) {
        let mut sorted = held(&self.mat, CW, CH);
        for first in 0..CN {
            if sorted[first] || self.mat[first] == 0 { continue; }
            sorted[first] = true;
            let (mut piece, mut next) = (vec![first], 0);
            while next < piece.len() {
                let i = piece[next];
                next += 1;
                let (x, y) = (i % CW, i / CW);
                let near = [(x > 0).then(|| i - 1), (x + 1 < CW).then(|| i + 1), (y > 0).then(|| i - CW), (y + 1 < CH).then(|| i + CW)];
                for n in near.into_iter().flatten() { if !sorted[n] && self.mat[n] != 0 { sorted[n] = true; piece.push(n); } }
            }
            let goes_on_past_the_side = piece.iter().any(|i| i % CW == 0 || i % CW == CW - 1);
            if piece.len() < LEAST_CELLS_THAT_FALL_WHOLE { for i in piece { self.mat[i] = 0; } } else if large_ones_fall && !goes_on_past_the_side { self.let_fall(&piece); }
        }
    }

    /// Ice fills the lows, stands above them in a broad back, and planes what is under it.
    fn freeze(&mut self, f: f32, rng: &mut Rng) {
        let top = self.beds();
        let ice = self.kind(rng, Made::Frozen, 0.0, 0.0);
        let wide = blur(&top, CW, 1, 110);
        let (hi, thick) = (top.iter().copied().fold(CH as f32, f32::min), f * rng.range(60.0, 260.0));
        for x in 0..CW {
            let back = wide[x] - thick * (0.35 + 0.9 * fbm(self.seed ^ 55, x as f32 / 300.0, 0.0)) + 26.0;
            let deep = (top[x] - back).max(0.0);
            let floor = (top[x] + deep * 0.22).min(CH as f32 - 6.0);
            if back < hi - 160.0 || deep < 4.0 { continue; }
            for y in back.max(3.0) as usize..floor as usize {
                let i = c(x, y);
                self.mat[i] = ice;
                self.lay[i] = (floor - y as f32) / deep * 60.0;
                self.along[i] = x as f32;
            }
        }
    }

    /// Gas swells pockets where the ground gives; one pocket makes the next beside it likelier.
    fn gas(&mut self, f: f32, rng: &mut Rng) {
        let top = self.tops();
        let mut at: Vec<(f32, f32, f32)> = vec![];
        for _ in 0..(14.0 + 420.0 * f.cube()) as usize {
            let r = (2.5 + 36.0 * rng.unit().powf(3.0)) * self.zoom.powf(0.6);
            let (x, y) = if !at.is_empty() && rng.unit() < 0.72 {
                let p = at[(rng.unit() * at.len() as f32) as usize % at.len()];
                let a = rng.range(0.0, 6.28);
                (p.0 + a.cos() * (p.2 + r * 1.04), p.1 + a.sin() * (p.2 + r * 1.04))
            } else { (rng.unit() * CW as f32, CH as f32 * rng.range(0.4, 1.0)) };
            if x < 6.0 || x > CW as f32 - 6.0 || y > CH as f32 - 6.0 || y < top[x as usize] as f32 + r * 0.4 { continue; }
            if at.iter().any(|p| (p.0 - x).hypot(p.1 - y) < (p.2 + r) * 0.93) { continue; }
            at.push((x, y, r));
            for b in (y - r).max(2.0) as usize..((y + r) as usize).min(CH - 3) { for a in (x - r).max(0.0) as usize..=((x + r) as usize).min(CW - 1) {
                let d = (a as f32 - x).hypot((b as f32 - y) * 1.7);
                if d < r * (0.50 + 0.95 * fbm(self.seed ^ 56, a as f32 / r / 1.1 + x, b as f32 / r / 1.1)) { self.mat[c(a, b)] = 0; }
            } }
        }
    }

    fn milky(&mut self, kind: u8) -> u8 {
        let mut m = self.kinds[kind as usize - 1].clone();
        m.milk = 1.0;
        if self.kinds.len() < 250 { self.kinds.push(m); }
        self.kinds.len() as u8
    }

    fn room(open: &[f32], wall: usize) -> f32 {
        const FAR: usize = 110;
        (Self::clear_cells(open, wall, FAR) - 6) as f32 / (FAR - 6) as f32
    }

    fn clear_cells(open: &[f32], wall: usize, far: usize) -> usize {
        let (x, y) = ((wall % CW) as f32, (wall / CW) as f32);
        let (gx, gy) = (open[wall + 2] - open[wall - 2], open[wall + 2 * CW] - open[wall - 2 * CW]);
        let l = gx.hypot(gy).max(1e-4);
        let clear = |d: &usize| {
            let (p, q) = (x + gx / l * *d as f32, y + gy / l * *d as f32);
            p < 1.0 || q < 1.0 || p > CW as f32 - 2.0 || q > CH as f32 - 2.0 || open[c(p as usize, q as usize)] > 0.35
        };
        6 + (6..far).take_while(clear).count()
    }

    /// Straight growth out of a wall into open space, longest where there is most room.
    fn crystal(&mut self, f: f32, only_underground: bool, rng: &mut Rng) {
        let open = blur(&self.mat.iter().map(|v| (*v == 0) as u8 as f32).collect::<Vec<_>>(), CW, CH, 5);
        let clear = [self.kind(rng, Made::Crystal, 0.0, 1.6), self.kind(rng, Made::Crystal, 0.0, 1.6)];
        let milky = clear.map(|k| self.milky(k));
        let long = rng.range(18.0, 95.0) * self.zoom.powf(0.7);
        let old = self.mat.clone();
        let bare = |i: usize| old[i] != 0 && (old[i - 2] == 0 || old[i + 2] == 0 || old[i - 2 * CW] == 0 || old[i + 2 * CW] == 0);
        let top = self.tops();
        let walls: Vec<usize> = (3 * CW..CN - 3 * CW).filter(|i| (3..CW - 3).contains(&(i % CW)) && bare(*i) && (!only_underground || i / CW > top[i % CW] + 12)).collect();
        if walls.is_empty() { return; }
        // Each cluster starts from one point where the water came in: tallest there, dwindling and leaning away from it.
        let mut shoots: Vec<Shoot> = vec![];
        let crust = self.kind(rng, Made::Vein, 0.0, 1.8);
        for _ in 0..4 + (34.0 * f * f) as usize {
            let at = walls[(rng.unit() * walls.len() as f32) as usize % walls.len()];
            let (ax, ay) = ((at % CW) as f32, (at / CW) as f32);
            let room = Self::room(&open, at);
            let long = long * 0.22 * 18.0f32.powf(rng.unit().powf(1.4)) * (0.45 + 0.75 * room);
            let wide = long * rng.range(0.5, 1.5);
            let hurried = room + 0.4 * (rng.unit() - 0.5) < 0.42;
            let m = if hurried { milky } else { clear }[(rng.unit() < 0.3) as usize];
            let fed = self.kinds[m as usize - 1].lattice.fed(0.5 * (1.0 - room) + 0.6 * rng.unit());
            let twins = if rng.unit() < 0.3 { 0.6 } else { 0.0 };
            for i in walls.iter().copied() {
                let (dx, dy) = ((i % CW) as f32 - ax, (i / CW) as f32 - ay);
                let d = dx.hypot(dy) / wide;
                if d > 1.0 { continue; }
                // The rock under a cluster is soaked with the same stuff, so nothing stands on bare stone.
                let soak = (1.0 - d) * (2.0 + 0.09 * long).min(16.0) * (0.5 + noise(self.seed ^ 98, dx / 7.0, dy / 7.0));
                let s = soak as i64;
                for v in -s..=s { for u in -s..=s {
                    let (p, q) = ((i % CW) as i64 + u, (i / CW) as i64 + v);
                    if p < 0 || q < 0 || p >= CW as i64 || q >= CH as i64 || ((u * u + v * v) as f32) > soak * soak { continue; }
                    let j = c(p as usize, q as usize);
                    if old[j] != 0 && self.mat[j] != crust { self.mat[j] = crust; self.lay[j] = (u as f32).hypot(v as f32); self.along[j] = p as f32; }
                } }
                if rng.unit() > (0.30 - 0.20 * room) * (1.0 - 0.5 * d) * if fed == Fed::Faster { SHARE_OF_SHOOTS_LEFT_WHEN_THEY_BRANCH } else { 1.0 } { continue; }
                shoots.push(Shoot { wall: i, len: long * (1.0 - d).powf(1.3) * (0.10 + 1.25 * rng.unit().sq()), lean: dx * 0.9 / wide, kind: m, fed, twinned: rng.unit() < twins });
            }
        }
        // Small ones first, so the great ones stand in front of a floor of them.
        shoots.sort_by(|a, b| a.len.total_cmp(&b.len).then(a.wall.cmp(&b.wall)));
        for Shoot { wall: i, len, lean, kind: m, fed, twinned } in shoots {
            if len < 2.5 { continue; }
            let (x, y) = (i % CW, i / CW);
            let (gx, gy) = (open[i + 2] - open[i - 2], open[i + 2 * CW] - open[i - 2 * CW]);
            let a = gy.atan2(gx) + (rng.unit() - 0.5) * 0.5;
            let a = a.sin().atan2(a.cos() + lean);
            let lattice = self.kinds[m as usize - 1].lattice;
            let len = len.min(MOST_OF_THE_ROOM_A_CRYSTAL_TAKES * Self::clear_cells(&open, i, 400) as f32);
            for a in [a, a + lattice.twin_deg.to_radians()].into_iter().take(1 + usize::from(twinned)) {
                if fed == Fed::Faster { self.stand_branches((x as f32, y as f32), a, len, m, &old, rng); } else { self.stand_block((x as f32, y as f32), a, len, m, fed == Fed::Fast, &old); }
            }
        }
    }

    fn stand_block(&mut self, (x, y): (f32, f32), a: f32, len: f32, m: u8, fast: bool, old: &[u8]) {
        const SHARE_STANDING_CLEAR_OF_THE_WALL: f32 = 0.7;
        const SAME_STUFF_WHATEVER_THE_SHAPE: f32 = 0.05;
        const HOLLOW_WHEN_FED_FAST: f32 = 0.85;
        const LEAST_CELLS_TO_SHOW_A_HOLLOW: f32 = 7.0;
        let l = self.kinds[m as usize - 1].lattice;
        let (tip, side, widest) = (l.reach_toward(0.0), l.reach_toward(std::f32::consts::FRAC_PI_2), l.widest());
        let size = (len * (SAME_STUFF_WHATEVER_THE_SHAPE / (tip * side)).sqrt()).min(len / (tip * (1.0 + SHARE_STANDING_CLEAR_OF_THE_WALL))).min(len / widest);
        let hollow = if fast && size * widest > LEAST_CELLS_TO_SHOW_A_HOLLOW { HOLLOW_WHEN_FED_FAST } else { 0.0 };
        let out = SHARE_STANDING_CLEAR_OF_THE_WALL * tip * size;
        let ((s, c0), e) = (a.sin_cos(), size * widest + 1.0);
        let (mx, my) = (x + c0 * out, y + s * out);
        for q in (my - e).max(1.0) as usize..((my + e).max(1.0) as usize).min(CH - 2) { for p in (mx - e).max(1.0) as usize..((mx + e).max(1.0) as usize).min(CW - 2) {
            let (dx, dy) = (p as f32 - mx, q as f32 - my);
            let (t, w) = (dx * c0 + dy * s, dy * c0 - dx * s);
            let j = c(p, q);
            if old[j] != 0 || !l.holds(t / size, w / size, hollow) { continue; }
            self.mat[j] = m;
            self.lay[j] = (8.0 * w / (size * side)).clamp(-8.0, 8.0);
            self.along[j] = (t + out).max(0.0);
        } }
    }

    fn stand_branches(&mut self, from: (f32, f32), a: f32, len: f32, m: u8, old: &[u8], rng: &mut Rng) {
        const LONGER_THAN_A_BLOCK: f32 = 1.25;
        let folds = self.kinds[m as usize - 1].lattice.folds;
        for arm in branch(from, a, LONGER_THAN_A_BLOCK * len, folds, rng) {
            let (s, c0) = arm.turn.sin_cos();
            let (ex, ey) = (arm.from.0 + c0 * arm.long, arm.from.1 + s * arm.long);
            let (x0, x1, y0, y1) = (arm.from.0.min(ex) - arm.half - 1.0, arm.from.0.max(ex) + arm.half + 1.0, arm.from.1.min(ey) - arm.half - 1.0, arm.from.1.max(ey) + arm.half + 1.0);
            for q in y0.max(1.0) as usize..(y1.max(1.0) as usize).min(CH - 2) { for p in x0.max(1.0) as usize..(x1.max(1.0) as usize).min(CW - 2) {
                let j = c(p, q);
                if old[j] != 0 { continue; }
                let Some((across, along)) = arm.across_and_along(p as f32, q as f32) else { continue };
                (self.mat[j], self.lay[j], self.along[j]) = (m, across, along + (arm.from.0 - from.0).hypot(arm.from.1 - from.1));
            } }
        }
    }

    /// The view: where the most edges and contacts are, among places as open as this world's eye asks for.
    pub fn frame(&self, w: usize, h: usize) -> (usize, usize) {
        let mut rng = Rng::new(self.seed ^ 0xE7E);
        let (open, sky) = (rng.range(0.12, 0.62), 0.12 + rng.unit().sq() * 0.48);
        // Half the time it looks for what is under the land and not for the land.
        let looks_under_the_land = if self.person_cells() < PERSON_CELLS_WHERE_THE_LAND_IS_VAST { 0.8 } else { 0.5 };
        let (open, sky, cave) = if rng.unit() < looks_under_the_land { (0.34 + 0.3 * open, 0.08 + sky * 0.3, 5.0) } else { (open, sky, 2.0) };
        let top = self.ground_tops();
        let cell = 12;
        let (gw, gh) = (CW / cell, CH / cell);
        let mut busy = vec![[0.0f32; 3]; gw * gh];
        for y in 1..CH - 1 { for x in 1..CW - 1 {
            let i = c(x, y);
            let b = &mut busy[(y / cell).min(gh - 1) * gw + (x / cell).min(gw - 1)];
            let (m, n) = (self.mat[i], self.mat[i + CW]);
            if (m == 0) != (n == 0) || (m == 0) != (self.mat[i + 1] == 0) { b[0] += 1.0 } else if m != n { b[0] += 0.25 }
            if m == 0 { b[1] += 1.0; if y < top[x] { b[2] += 1.0; } }
        } }
        let (fw, fh) = (w / cell, h / cell);
        let mut best = (f32::MIN, 0, 0);
        for y in 0..gh - fh - 1 { for x in 6..gw - fw - 6 {
            let mut s = [0.0f32; 3];
            for b in y..y + fh { for a in x..x + fw { for k in 0..3 { s[k] += busy[b * gw + a][k]; } } }
            let n = (w * h) as f32;
            let v = (s[0] / n * 14.0).sqrt() - 2.2 * (s[1] / n - open).abs() - 1.4 * (s[2] / n - sky).abs() + cave * ((s[1] - s[2]) / n).clamp(0.0, 0.40).sqrt();
            if v > best.0 { best = (v, x * cell, y * cell); }
        } }
        (best.1.min(CW - w), best.2.min(CH - h))
    }

    pub fn person_cells(&self) -> f32 { person_cells_at(self.zoom) }

    pub fn hollows_a_person_fits(&self) -> Vec<Hollow> {
        let top = self.tops();
        let hidden = |i: usize| i / CW > top[i % CW];
        let open: Vec<f32> = self.mat.iter().map(|m| f32::from(*m == 0)).collect();
        let fits = blur(&open, CW, CH, (HALF_WIDTH_A_PERSON_NEEDS_OVER_HEIGHT * self.person_cells()) as usize);
        let free = |i: usize| fits[i] > SHARE_OPEN_WHERE_A_PERSON_FITS;
        let (mut seen, mut hollows) = (vec![false; CN], vec![]);
        for first in 0..CN {
            if seen[first] || !free(first) { continue; }
            let mut h = Hollow { hidden: vec![], sealed: true };
            let mut stack = vec![first];
            seen[first] = true;
            while let Some(i) = stack.pop() {
                if hidden(i) { h.hidden.push(i); } else { h.sealed = false; }
                for n in beside(i) { if !seen[n] && free(n) { seen[n] = true; stack.push(n); } }
            }
            if !h.hidden.is_empty() { hollows.push(h); }
        }
        hollows
    }

    pub fn explored(&self) -> Explored {
        let person = self.person_cells();
        let hollows: Vec<Hollow> = self.hollows_a_person_fits().into_iter().filter(|h| h.hidden.len() as f32 > person * person).collect();
        let all = hollows.iter().map(|h| h.hidden.len()).sum::<usize>().max(1) as f32;
        let Some(largest) = hollows.iter().max_by_key(|h| h.hidden.len()) else { return Explored { person_cells: person, ..Explored::default() } };
        let spread = |of: fn(usize) -> usize| { let (low, high) = largest.hidden.iter().fold((usize::MAX, 0), |(l, h), i| (l.min(of(*i)), h.max(of(*i)))); (high - low) as f32 / person };
        let open: Vec<f32> = self.mat.iter().map(|m| f32::from(*m == 0)).collect();
        let hall = blur(&open, CW, CH, (HALF_WIDTH_OF_A_HALL_OVER_PERSON * person) as usize);
        let sealed = || hollows.iter().filter(|h| h.sealed);
        Explored {
            person_cells: person,
            persons_wide: spread(|i| i % CW),
            persons_high: spread(|i| i / CW),
            share_in_the_largest: largest.hidden.len() as f32 / all,
            sealed: sealed().count(),
            share_sealed: sealed().map(|h| h.hidden.len()).sum::<usize>() as f32 / all,
            share_that_is_hall: hollows.iter().flat_map(|h| &h.hidden).filter(|i| hall[**i] > SHARE_OPEN_WHERE_A_PERSON_FITS).count() as f32 / all,
        }
    }

    pub fn let_shut_water_out(&mut self) {
        const TICKS_PER_UNIT: f32 = 256.0;
        const BARK_TURNS_WATER_ASIDE: f32 = 24.0;
        const STEEP_WAYS_COST: f32 = 1.6;
        const EASE_OF_OPEN_WAYS: f32 = 0.12;
        const HALF_WIDTH_OF_A_WAY_OVER_PERSON: f32 = 0.62;
        const EATEN_BESIDE_A_WAY_OVER_PERSON: f32 = 0.7;
        const NOWHERE: usize = usize::MAX;
        let person = self.person_cells();
        let hollows = self.hollows_a_person_fits();
        let sealed: Vec<&Hollow> = hollows.iter().filter(|h| h.sealed && h.hidden.len() as f32 > LEAST_HOLLOW_LET_OUT_OVER_PERSON_SQUARED * person * person).collect();
        if sealed.is_empty() { return; }
        let top = self.tops();
        let (mut came_from, mut best) = (vec![NOWHERE; CN], vec![u64::MAX; CN]);
        let mut reached: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
        let in_the_open = (0..CW).map(|x| c(x, top[x].saturating_sub(1).min(CH - 5)));
        for i in hollows.iter().filter(|h| !h.sealed).flat_map(|h| h.hidden.iter().copied()).chain(in_the_open) { best[i] = 0; reached.push(Reverse((0, i))); }
        while let Some(Reverse((when, i))) = reached.pop() {
            if when > best[i] { continue; }
            for n in beside(i) {
                if n / CW + 4 >= CH || best[n] <= when { continue; }
                let wait = match self.of(n) {
                    None => EASE_OF_OPEN_WAYS,
                    Some(m) if m.made == Made::Root => BARK_TURNS_WATER_ASIDE,
                    Some(_) => self.withstands(n % CW, n / CW, 2.0 * person),
                } * if n / CW == i / CW { 1.0 } else { STEEP_WAYS_COST };
                let then = when + (wait * TICKS_PER_UNIT) as u64 + 1;
                if then < best[n] { (best[n], came_from[n]) = (then, i); reached.push(Reverse((then, n))); }
            }
        }
        let mut way = std::collections::BTreeSet::new();
        for h in sealed {
            let Some(mut i) = h.hidden.iter().copied().min_by_key(|i| (best[*i], *i)) else { continue };
            while came_from[i] != NOWHERE && way.insert(i) { i = came_from[i]; }
        }
        let way: Vec<usize> = way.into_iter().collect();
        let half = HALF_WIDTH_OF_A_WAY_OVER_PERSON * person;
        for i in &way {
            let (x, y) = ((i % CW) as f32, (i / CW) as f32);
            let r = half * (1.0 + 0.8 * noise(self.seed ^ 37, x / (3.0 * person), y / (3.0 * person)));
            for b in (y - r).max(1.0) as usize..=((y + r) as usize).min(CH - 4) { for a in (x - r).max(0.0) as usize..=((x + r) as usize).min(CW - 1) {
                let rough = 0.85 + 0.3 * fbm(self.seed ^ 38, a as f32 / 9.0, b as f32 / 7.0);
                let off = (a as f32 - x).hypot(b as f32 - y);
                let through_bark = self.of(c(a, b)).is_some_and(|m| m.made == Made::Root);
                if off <= if through_bark { half } else { r * rough } { self.mat[c(a, b)] = 0; }
            } }
        }
        let beside_the_way = (EATEN_BESIDE_A_WAY_OVER_PERSON * person * way.len() as f32) as usize;
        self.eat_outward(&way, beside_the_way, &Front { wide_over_high: 1.3, floor: CH as f32, lobe_cells: 2.0 * person, wait_in_the_open: EASE_OF_OPEN_WAYS }, &top);
    }

    pub fn caverns(&self, x0: usize, y0: usize, w: usize, h: usize) -> Vec<(usize, usize, usize)> {
        const LEAST_CELLS: usize = 600;
        let top = self.tops();
        let hollow = |x: usize, y: usize| self.mat[c(x, y)] == 0 && y > top[x];
        let (mut seen, mut rooms) = (vec![false; w * h], vec![]);
        for first in 0..w * h {
            if seen[first] || !hollow(x0 + first % w, y0 + first / w) { continue; }
            let (mut stack, mut cells, mut left, mut right, mut high, mut low) = (vec![first], 0, w, 0, h, 0);
            seen[first] = true;
            while let Some(i) = stack.pop() {
                let (x, y) = (i % w, i / w);
                (cells, left, right, high, low) = (cells + 1, left.min(x), right.max(x), high.min(y), low.max(y));
                let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
                for n in near.into_iter().flatten() { if !seen[n] && hollow(x0 + n % w, y0 + n / w) { seen[n] = true; stack.push(n); } }
            }
            if cells >= LEAST_CELLS { rooms.push((cells, right - left + 1, low - high + 1)); }
        }
        rooms.sort_by(|a, b| b.cmp(a));
        rooms
    }

    /// Shape only: no colour, no light, no life.
    pub fn grey(&self, x0: usize, y0: usize, w: usize, h: usize) -> Vec<[u8; 3]> {
        (0..w * h).map(|i| {
            let j = c(x0 + i % w, y0 + i / w);
            let v = match self.of(j) {
                None => if j / CW >= self.level { 205.0 } else { 238.0 },
                Some(m) => {
                    let edge = [j.saturating_sub(1), (j + 1).min(CN - 1), j.saturating_sub(CW), (j + CW).min(CN - 1)].iter().any(|n| self.mat[*n] == 0);
                    let band = (self.lay[j] / 9.0).rem_euclid(2.0) < 1.0;
                    if edge { 18.0 } else { 60.0 + 95.0 * m.hard + 34.0 * hash(7, self.mat[j] as i64, 0) + if band { 7.0 } else { 0.0 } }
                }
            };
            [v as u8; 3]
        }).collect()
    }

    pub fn tell(&self) -> String {
        let made: Vec<String> = self.story.iter().map(|(a, f)| format!("{a:?} {f:.2}")).collect();
        let mut s: Vec<(usize, f32)> = self.supply.iter().copied().enumerate().collect();
        s.sort_by(|a, b| b.1.total_cmp(&a.1));
        format!("zoom {:.2}, rich in {} and {}: {}", self.zoom, STUFF[s[0].0], STUFF[s[1].0], made.join(" > "))
    }
}

/// What still hangs together with the floor.
fn held(m: &[u8], w: usize, h: usize) -> Vec<bool> {
    let mut on = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).map(|x| (h - 1) * w + x).filter(|i| m[*i] != 0).collect();
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut on[i], true) { continue; }
        let x = i % w;
        if x > 0 && m[i - 1] != 0 && !on[i - 1] { stack.push(i - 1); }
        if x + 1 < w && m[i + 1] != 0 && !on[i + 1] { stack.push(i + 1); }
        if i >= w && m[i - w] != 0 && !on[i - w] { stack.push(i - w); }
        if i + w < w * h && m[i + w] != 0 && !on[i + w] { stack.push(i + w); }
    }
    on
}

fn most_within(f: &[f32], reach: usize, pick: fn(f32, f32) -> f32) -> Vec<f32> {
    (0..f.len()).map(|x| f[x.saturating_sub(reach)..(x + reach + 1).min(f.len())].iter().copied().fold(f[x], pick)).collect()
}

struct Shoot { wall: usize, len: f32, lean: f32, kind: u8, fed: Fed, twinned: bool }

fn widths_of_floors(top: &[f32]) -> Vec<f32> {
    const STEP_THAT_ENDS_A_FLOOR_CELLS: f32 = 14.0;
    let (mut widths, mut from) = (vec![0.0; top.len()], 0);
    for x in 1..=top.len() {
        if x < top.len() && (top[x] - top[x - 1]).abs() < STEP_THAT_ENDS_A_FLOOR_CELLS { continue; }
        widths[from..x].fill((x - from) as f32);
        from = x;
    }
    widths
}

fn pick(f: &[f32], x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, QW as f32 - 1.001), y.clamp(0.0, QH as f32 - 1.001));
    let (a, b) = (x as usize, y as usize);
    let (u, v, i) = (x - a as f32, y - b as f32, b * QW + a);
    (f[i] * (1.0 - u) + f[i + 1] * u) * (1.0 - v) + (f[i + QW] * (1.0 - u) + f[i + QW + 1] * u) * v
}

/// Twice a running mean; the edge value carries on past the edge.
pub fn blur(f: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    const TILE: usize = 32;
    let mut a = f.to_vec();
    let mut hline = vec![0.0f64; w + 1];
    let mut vsums = vec![0.0f64; (h + 1) * TILE];
    for _ in 0..2 {
        if w > 1 {
            for y in 0..h {
                let row = &mut a[y * w..(y + 1) * w];
                hline[0] = 0.0;
                for x in 0..w { hline[x + 1] = hline[x] + row[x] as f64; }
                for x in 0..w {
                    let (lo, hi) = (x.saturating_sub(r), (x + r + 1).min(w));
                    row[x] = ((hline[hi] - hline[lo]) / (hi - lo) as f64) as f32;
                }
            }
        }
        if h > 1 {
            let mut x0 = 0;
            while x0 < w {
                let cols = TILE.min(w - x0);
                vsums[..cols].fill(0.0);
                for y in 0..h {
                    let row = &a[y * w + x0..y * w + x0 + cols];
                    let (prev, next) = vsums.split_at_mut((y + 1) * TILE);
                    let prev_row = &prev[y * TILE..y * TILE + cols];
                    for k in 0..cols { next[k] = prev_row[k] + row[k] as f64; }
                }
                for y in 0..h {
                    let (lo, hi) = (y.saturating_sub(r), (y + r + 1).min(h));
                    let inv = (hi - lo) as f64;
                    let lo_row = &vsums[lo * TILE..lo * TILE + cols];
                    let hi_row = &vsums[hi * TILE..hi * TILE + cols];
                    let out = &mut a[y * w + x0..y * w + x0 + cols];
                    for k in 0..cols { out[k] = ((hi_row[k] - lo_row[k]) / inv) as f32; }
                }
                x0 += cols;
            }
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACE: usize = 300;

    fn eat_asking_the_rock_every_time(land: &mut Canvas, from: &[usize], cells: usize, front: &Front, top: &[usize]) -> usize {
        const LEAST_ROOF_CELLS: usize = 9;
        const RUBBLE_SLOWS_IT: f32 = 7.0;
        const TICKS_PER_UNIT: f32 = 256.0;
        let mut reached: std::collections::BinaryHeap<_> = from.iter().map(|i| std::cmp::Reverse((0u64, *i))).collect();
        let mut seen = std::collections::HashSet::new();
        let mut took = 0;
        while let Some(std::cmp::Reverse((when, i))) = reached.pop() {
            if took >= cells { break; }
            if !seen.insert(i) { continue; }
            if land.mat[i] != 0 { land.mat[i] = 0; took += 1; }
            let (x, y) = (i % CW, i / CW);
            for (a, b, steep) in [(x.wrapping_sub(1), y, 1.0), (x + 1, y, 1.0), (x, y - 1, front.wide_over_high), (x, y + 1, front.wide_over_high)] {
                if a >= CW || b + 4 >= CH || b < top[a] + LEAST_ROOF_CELLS || seen.contains(&c(a, b)) { continue; }
                let rubble = if b as f32 > front.floor + 9.0 * (noise(land.seed ^ 93, a as f32 / 21.0, front.floor) - 0.5) { RUBBLE_SLOWS_IT } else { 1.0 };
                let wait = if land.mat[c(a, b)] == 0 { front.wait_in_the_open } else { land.withstands(a, b, front.lobe_cells) * steep * rubble };
                reached.push(std::cmp::Reverse((when + (wait * TICKS_PER_UNIT) as u64 + 1, c(a, b))));
            }
        }
        took
    }

    #[test]
    fn asking_the_rock_once_eats_the_same_hollow_as_asking_it_every_time() {
        for (wide_over_high, wait_in_the_open) in [(2.3f32, 40.0f32), (0.7, 0.12)] {
            let front = || Front { wide_over_high, floor: 430.0, lobe_cells: 24.0, wait_in_the_open };
            let (mut once, mut every_time) = (flat_block(), flat_block());
            let top = once.tops();
            let from = [c(700, 420), c(760, 400)];
            assert_eq!(once.eat_outward(&from, 9000, &front(), &top), eat_asking_the_rock_every_time(&mut every_time, &from, 9000, &front(), &top));
            assert!(once.mat == every_time.mat);
            assert_eq!(once.eat_outward(&[c(800, 470)], 6000, &front(), &top), eat_asking_the_rock_every_time(&mut every_time, &[c(800, 470)], 6000, &front(), &top));
            assert!(once.mat == every_time.mat);
        }
    }

    fn way_on_by_searching_the_whole_map(k: &[f32], ends: &[bool], up: f32) -> Vec<u32> {
        let (mut far, mut next) = (vec![u32::MAX; RN], vec![u32::MAX; RN]);
        let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        for i in 0..RN { if ends[i] { far[i] = 0; heap.push(Reverse((0, i as u32))); } }
        while let Some(Reverse((d, i))) = heap.pop() {
            let i = i as usize;
            if d > far[i] { continue; }
            let (x, y) = (i % RW, i / RW);
            for (dx, dy, l) in [(-1i64, 0i64, 1.0f32), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0), (-1, -1, 1.41), (1, -1, 1.41), (-1, 1, 1.41), (1, 1, 1.41)] {
                let (a, b) = (x as i64 + dx, y as i64 + dy);
                if a < 1 || b < 1 || a >= RW as i64 - 1 || b >= RH as i64 - 1 { continue; }
                let n = b as usize * RW + a as usize;
                // The search walks back from the end, so a step down here is a step up for what flows.
                let cost = (l * (1.0 + up * -(dy as f32)).max(0.15) * 64.0 / k[n].max(0.02)) as u32 + 1;
                if d + cost < far[n] { far[n] = d + cost; next[n] = i as u32; heap.push(Reverse((d + cost, n as u32))); }
            }
        }
        next
    }

    #[test]
    fn a_search_that_stops_at_the_last_source_finds_the_same_ways_as_one_of_the_whole_map() {
        for (seed, up) in [(3u64, -0.35f32), (11, 0.25), (42, 0.45)] {
            let mut rng = Rng::new(seed);
            let mut k: Vec<f32> = (0..RN).map(|i| if hash(seed, i as i64, 1) < 0.1 { 0.0 } else { 0.05 + 6.0 * noise(seed, (i % RW) as f32 / 30.0, (i / RW) as f32 / 20.0) }).collect();
            for i in 0..RN / 9 { k[i] = 0.02; }
            let mut ends = vec![false; RN];
            for _ in 0..40 { ends[(10 + (rng.unit() * (RH - 20) as f32) as usize) * RW + 4 + (rng.unit() * (RW - 9) as f32) as usize] = true; }
            let from: Vec<usize> = (0..80).map(|_| (10 + (rng.unit() * (RH - 20) as f32) as usize) * RW + 4 + (rng.unit() * (RW - 9) as f32) as usize).collect();
            let (quick, whole) = (Canvas::way_on_to_the_nearest_end(&k, &from, &ends, up), way_on_by_searching_the_whole_map(&k, &ends, up));
            for s in &from {
                let mut i = *s;
                while whole[i] != u32::MAX { assert_eq!(quick[i], whole[i], "seed {seed}"); i = whole[i] as usize; }
                assert_eq!(quick[i], u32::MAX);
            }
        }
    }

    fn flat_block() -> Canvas {
        let mut c = crate::tests::plain_canvas(521).clone();
        for i in 0..CN { c.mat[i] = u8::from(i / CW >= SURFACE); }
        c.wall = c.mat.clone();
        (c.level, c.zoom) = (CH, 1.0);
        c.unrest.fill(0.0);
        c.stirred.fill(0.0);
        c
    }

    fn mean(f: &[f32]) -> f32 { f.iter().sum::<f32>() / f.len() as f32 }

    #[test]
    fn ground_that_bends_is_stirred_and_ground_that_slides_whole_is_not() {
        let (mut slid, mut bent) = (flat_block(), flat_block());
        slid.warp(|x, y| (x + 30.0, y));
        bent.warp(|x, y| (x, y + 30.0 * (x / 40.0).sin()));
        assert!(mean(&slid.stirred) < 0.01 && mean(&bent.stirred) > 0.2, "slid {} bent {}", mean(&slid.stirred), mean(&bent.stirred));
    }

    #[test]
    fn time_rounds_a_quiet_cliff_and_spares_a_restless_one() {
        let changed = |unrest: f32| {
            let mut c = flat_block();
            for y in SURFACE - 80..SURFACE { for x in CW / 2..CW { c.mat[y * CW + x] = 1; } }
            c.unrest.fill(unrest);
            let was = c.mat.clone();
            c.mellow_quiet_ground(&mut Rng::new(1));
            c.mat.iter().zip(&was).filter(|(a, b)| (**a == 0) != (**b == 0)).count()
        };
        let (quiet, restless) = (changed(0.0), changed(8.0));
        assert!(quiet > 400 && restless * 10 < quiet, "quiet {quiet} restless {restless}");
    }

    #[test]
    fn sand_chokes_a_narrow_shaft_and_leaves_the_cavern_under_it_open() {
        let mut c = flat_block();
        for y in SURFACE..520 { c.mat[y * CW + 700] = 0; }
        for y in 420..520 { for x in 600..800 { c.mat[y * CW + x] = 0; } }
        c.mellow_quiet_ground(&mut Rng::new(2));
        c.settle(0.5, true, &mut Rng::new(3));
        assert!((420..520).all(|y| c.mat[y * CW + 700] == 0));
        assert!(c.mat[(SURFACE - 3) * CW + 700] != 0);
    }

    #[test]
    fn a_person_can_travel_far_under_most_land_near_or_vast() {
        const LEAST_PERSONS_WIDE_IN_MOST_WORLDS: f32 = 25.0;
        let mut walks: Vec<f32> = (0..8).map(|seed| crate::tests::plain_canvas(seed).explored().persons_wide).collect();
        walks.sort_by(f32::total_cmp);
        assert!(walks[3] > LEAST_PERSONS_WIDE_IN_MOST_WORLDS, "walks in person heights {walks:.1?}");
    }

    #[test]
    fn no_hollow_a_person_fits_in_stays_sealed() {
        const MOST_LEFT_SEALED: f32 = 0.02;
        for seed in [3, 8, 405, 473] {
            let mut c = crate::tests::plain_canvas(seed).clone();
            c.let_shut_water_out();
            c.clear_crumbs();
            let e = c.explored();
            assert!(e.share_sealed <= MOST_LEFT_SEALED, "seed {seed}: {e:?}");
        }
    }

    #[test]
    fn a_sealed_hall_in_plain_rock_gets_a_way_out() {
        let mut c = flat_block();
        for i in 0..CN { let (x, y) = (i % CW, i / CW); if x.abs_diff(700) < 90 && y.abs_diff(560) < 50 { c.mat[i] = 0; } }
        assert_eq!(c.explored().sealed, 1);
        c.let_shut_water_out();
        assert_eq!(c.explored().sealed, 0);
    }

    #[test]
    fn hollows_come_in_many_sizes_inside_one_cave() {
        let vast = (0..200).map(crate::tests::plain_canvas).filter(|c| c.person_cells() < 10.3 && c.caverns(0, 0, CW, CH).first().is_some_and(|r| r.0 > 20_000)).take(6);
        let (mut nook, mut room, mut hall) = (0, 0, 0);
        for c in vast {
            let open: Vec<f32> = c.mat.iter().map(|m| f32::from(*m == 0)).collect();
            let top = c.tops();
            let fits = |half: usize| { let b = blur(&open, CW, CH, half); (0..CN).filter(|i| b[*i] > 0.985 && i / CW > top[i % CW]).count() };
            (nook, room, hall) = (nook + fits(2), room + fits(12), hall + fits(40));
        }
        const LEAST_SHARE_OF_EACH_SIZE: f32 = 0.15;
        let shares = [nook - room, room - hall, hall].map(|cells| cells as f32 / nook as f32);
        assert!(shares.iter().all(|s| *s > LEAST_SHARE_OF_EACH_SIZE), "nooks, rooms, halls {shares:.2?}");
    }

    #[test]
    fn land_that_loses_its_footing_comes_to_rest_on_the_floor() {
        let mut c = flat_block();
        for i in 0..CN { let (x, y) = (i % CW, i / CW); c.mat[i] = u8::from(y >= 600 || (x.abs_diff(700) < 80 && y.abs_diff(300) < 30)); }
        let before = c.mat.iter().filter(|m| **m != 0).count();
        c.drop_loose();
        assert_eq!(before, c.mat.iter().filter(|m| **m != 0).count());
        assert!((0..CW).all(|x| (c.tops()[x]..CH).all(|y| c.mat[y * CW + x] != 0)), "something still hangs in the air");
    }

    #[test]
    fn loose_sand_does_not_stand_as_a_wall() {
        let mut c = flat_block();
        c.kinds[0].hard = 0.1;
        c.kinds[0].made = Made::Blown;
        for i in 0..CN { c.mat[i] = u8::from(i / CW >= if i % CW < 700 { 600 } else { 500 }); }
        c.slide_loose_ground();
        let top = c.tops();
        assert!(top.windows(2).all(|w| w[0].abs_diff(w[1]) <= 3), "a step is left");
    }

    #[test]
    fn a_hollow_remembers_the_beds_it_was_cut_from() {
        let mut c = flat_block();
        c.act(Act::Dissolve, 0.8, &mut Rng::new(5));
        c.act(Act::Fold, 0.3, &mut Rng::new(6));
        let top = c.tops();
        let hollow: Vec<usize> = (0..CN).filter(|i| c.mat[*i] == 0 && i / CW > top[i % CW]).collect();
        let known = hollow.iter().filter(|i| c.wall[**i] != 0).count();
        assert!(hollow.len() > 1000 && known * 100 >= hollow.len() * 95, "{known} of {}", hollow.len());
        let whole = c.seen_from_afar();
        assert!(hollow.iter().all(|i| c.wall[*i] == 0 || whole[*i] != 0));
    }

    #[test]
    fn from_afar_a_cave_is_closed_and_the_air_under_an_overhang_is_open() {
        let mut c = flat_block();
        let (ground, ledge) = (600, 200..260);
        for i in 0..CN {
            let (x, y) = (i % CW, i / CW);
            let cave = (300..400).contains(&x) && (650..700).contains(&y);
            c.mat[i] = u8::from((y >= ground && !cave) || (ledge.contains(&y) && (400..900).contains(&x)));
            c.wall[i] = 0;
        }
        let whole = c.seen_from_afar();
        assert_eq!(whole[400 * CW + 650], 0, "the ledge has become a pillar");
        assert_ne!(whole[230 * CW + 650], 0, "the ledge is gone");
        assert_ne!(whole[670 * CW + 350], 0, "light shows through a closed cave");
    }
}
