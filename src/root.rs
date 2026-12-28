use crate::growth::{grow, Habit};
use crate::history::{Canvas, Made, CH, CW};
use crate::law::Powers;
use crate::rng::{fbm, noise, Rng};
use crate::small::{Foliage, Leaf, Twig};
use crate::traffic::{cell, node, settle_lazy, smoothed, way_from, Hub, Places, Used, Ways};
use std::collections::BTreeMap;

const SHARE_OF_WORLDS_WITH_STOCKS: f32 = 0.8;
const MOST_STOCKS: f32 = 3.0;
const SHARE_OF_WORLDS_WITH_A_GIANT: f32 = 0.6;
const THINNEST_CELLS: f32 = 8.0;
const THINNEST_GIANT_CELLS: f32 = 90.0;
const BORNE_SOLID_AT_THE_STRONGEST_PULL_CELLS: f32 = 240.0;
const BORNE_BY_A_TUBE_OVER_SOLID: f32 = 3.0;
const STRONGEST_PULL: f32 = 1.5;
const THICKEST_OVER_CANVAS: f32 = 0.62;
const MOST_HOLLOW: f32 = 0.84;
const FINEST_CELLS: f32 = 1.0;
const SHARE_OF_STOCKS_LONG_DEAD: f32 = 0.2;
const SHARE_OF_SHOOTS_THAT_DIE_FIRST: f32 = 0.3;
const SHARE_OF_LIVING_WITH_ROTTEN_HEARTS: f32 = 0.35;
const THINNEST_THAT_ROTS_HOLLOW_CELLS: f32 = 14.0;
const HOLLOW_OVER_WOOD: f32 = 0.5;
const TIP_OVER_ITS_LIMB: f32 = 0.22;
const NARROWEST_HOLLOW_CELLS: f32 = 1.8;
const THICKNESS_KEPT_WHEN_FLOW_PARTS: f32 = 0.62;
const PULLS_THAT_ROUND_A_BEND: usize = 26;
const BARK_HARDNESS: f32 = 0.92;
const MOST_LIMBS: usize = 900;
const SHARE_OF_STOCKS_IN_LEAF: f32 = 0.85;
const GIRTH_WAVE_CELLS: f32 = 46.0;
const LEAST_SHARE_FOR_ONE_LIMB_TO_RUN_INTO_THE_NEXT: f32 = 0.5;
const ROW_A_LIMB_LEAVES_THE_CANVAS: f32 = 9.0;
const CELLS_FROM_A_FOOT_TO_FULL_MEANDER: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Growing, Snag, Fallen }

#[derive(Clone, Copy, Debug)]
pub struct Shoot { pub foot: usize, pub thick_cells: f32, pub stage: Stage }

#[derive(Clone, Debug)]
pub struct Stock {
    pub thick_cells: f32,
    pub shoots: Vec<Shoot>,
    pub tips: usize,
    pub wide_over_thick: f32,
    pub deep_over_thick: f32,
    pub gathers: f32,
    pub winds: f32,
    pub dear: Ways,
    pub tall_over_thick: f32,
    pub crown_over_thick: f32,
    pub crown_low: f32,
    pub twigs: usize,
    pub rotten: bool,
    pub hollow: f32,
    pub rootlets: Habit,
    pub leaf: Option<Leaf>,
}

impl Stock {
    pub fn born(thick: f32, middle: f32, rng: &mut Rng) -> Self {
        let long_dead = rng.unit() < SHARE_OF_STOCKS_LONG_DEAD;
        let many = 1 + (6.0 * rng.unit() * rng.unit().max(0.3)) as usize;
        let apart = thick * rng.range(1.8, 5.0) + 14.0;
        let shoots = (0..many).map(|k| {
            let age = if k == 0 { 1.0 } else { rng.range(0.12, 0.9) };
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let foot = middle + side * k.div_ceil(2) as f32 * apart * rng.range(0.7, 1.3);
            let dies = long_dead || rng.unit() < SHARE_OF_SHOOTS_THAT_DIE_FIRST * age;
            let stage = if !dies { Stage::Growing } else if rng.unit() < 0.5 { Stage::Snag } else { Stage::Fallen };
            Shoot { foot: foot.clamp(24.0, CW as f32 - 24.0) as usize, thick_cells: (thick * age).max(5.0), stage }
        }).collect();
        let mut dear = |most: f32| 1.0 + most * rng.unit().sq();
        let dear = Ways { along: dear(1.2), upright: dear(0.8), slanting: dear(0.6) };
        Stock {
            thick_cells: thick,
            shoots,
            tips: 18 + (44.0 * rng.unit()) as usize,
            wide_over_thick: rng.range(2.5, 9.0),
            deep_over_thick: rng.range(2.0, 9.0),
            gathers: rng.range(0.45, 0.9),
            winds: rng.range(0.5, 1.5),
            dear,
            tall_over_thick: rng.range(4.0, 11.0),
            crown_over_thick: rng.range(1.5, 5.5),
            crown_low: rng.range(0.25, 0.7),
            twigs: 14 + (50.0 * rng.unit()) as usize,
            hollow: HOLLOW_OVER_WOOD,
            rotten: long_dead || rng.unit() < SHARE_OF_LIVING_WITH_ROTTEN_HEARTS,
            rootlets: Habit { greed: rng.range(0.4, 2.2), stiff: rng.range(0.5, 3.0), pulse_sites: 0, joins: false, lattice: 0.0, step_cells: 3.0, ..Habit::born(rng) },
            leaf: (rng.unit() < SHARE_OF_STOCKS_IN_LEAF).then(|| Leaf::born(thick, rng)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limb { pub a: (f32, f32), pub b: (f32, f32), pub r: f32 }

struct Stretch { a: (f32, f32), b: (f32, f32), r: f32, far_r: f32, along: f32 }

fn cells_round(s: &Stretch, r: f32) -> impl Iterator<Item = (usize, f32, f32)> {
    let (a, b) = (s.a, s.b);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy).max(1e-3);
    let span = |p: f32, q: f32, most: usize| ((p.min(q) - r).max(0.0) as usize, ((p.max(q) + r).max(0.0) as usize).min(most - 1));
    let ((x0, x1), (y0, y1)) = (span(a.0, b.0, CW), span(a.1, b.1, CH));
    (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y))).filter_map(move |(x, y)| {
        let (px, py) = (x as f32 - a.0, y as f32 - a.1);
        let way = ((px * dx + py * dy) / (long * long)).clamp(0.0, 1.0);
        let off = (px - dx * way).hypot(py - dy * way);
        let side = if px * dy - py * dx < 0.0 { -1.0 } else { 1.0 };
        (off <= r).then_some((y * CW + x, side * off, way * long))
    })
}

struct Wood<'a> { c: &'a mut Canvas, kind: u8, hollow: f32, inside: Vec<f32>, stretches: Vec<(Stretch, bool)> }

impl Wood<'_> {
    fn lay(&mut self, s: Stretch, hollow: bool) {
        let seed = self.c.seed;
        let long = (s.b.0 - s.a.0).hypot(s.b.1 - s.a.1).max(1e-3);
        for (i, off, way) in cells_round(&s, 1.12 * s.r.max(s.far_r)) {
            let r = (s.r + (s.far_r - s.r) * way / long) * (0.9 + 0.22 * noise(seed ^ 0x700, (s.along + way) / GIRTH_WAVE_CELLS, 0.0));
            if off.abs() > r { continue; }
            let deep = r - off.abs();
            if deep <= self.inside[i] { continue; }
            self.inside[i] = deep;
            let c = &mut *self.c;
            (c.mat[i], c.wall[i], c.lay[i], c.along[i]) = (self.kind, self.kind, off, s.along + way);
        }
        self.stretches.push((s, hollow));
    }

    fn rot(&mut self) {
        for (s, hollow) in std::mem::take(&mut self.stretches) {
            let r = self.hollow * s.r * (0.6 + 0.7 * noise(self.c.seed ^ 0x701, s.along / (1.5 * s.r + 8.0), s.a.1 / 40.0));
            if !hollow || r < NARROWEST_HOLLOW_CELLS { continue; }
            for (i, _, _) in cells_round(&s, r) { if self.c.mat[i] == self.kind { self.c.mat[i] = 0; } }
        }
    }

    fn open(&mut self, at: (f32, f32), to: (f32, f32), r: f32) {
        for (i, _, _) in cells_round(&Stretch { a: at, b: to, r, far_r: r, along: 0.0 }, r) { if self.c.mat[i] == self.kind { self.c.mat[i] = 0; } }
    }

    fn lay_network(&mut self, used: &Used, held: &[usize], start: usize, thick: f32, all: f32, hollow: bool, enters: impl Fn(f32, f32) -> bool) -> Vec<(usize, (f32, f32), f32)> {
        let places = meandering(self.c.seed, smoothed(used, PULLS_THAT_ROUND_A_BEND, held, &enters), held, thick, enters);
        let way = way_from(used, &places, start);
        let thins = thinning_to_the_tips(used, &places);
        let r = |f: f32| (0.5 * thick * (f / all).min(1.0).powf(THICKNESS_KEPT_WHEN_FLOW_PARTS)).max(FINEST_CELLS);
        let mut met: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
        let girth: Vec<f32> = used.iter().map(|(link, f)| (r(*f) * thins.get(link).copied().unwrap_or(1.0)).max(FINEST_CELLS)).collect();
        for ((a, b), r) in used.keys().zip(&girth) { for n in [a, b] { met.entry(*n).or_default().push(*r); } }
        let run_into = |n: &usize, r: f32| {
            let mut beside = met[n].clone();
            beside.remove(beside.iter().position(|o| *o == r).expect("its own girth"));
            let next = beside.into_iter().min_by(|a, b| (a / r).ln().abs().total_cmp(&(b / r).ln().abs())).unwrap_or(r);
            if next.min(r) > LEAST_SHARE_FOR_ONE_LIMB_TO_RUN_INTO_THE_NEXT * next.max(r) { 0.5 * (next + r) } else { r }
        };
        for ((a, b), r) in used.keys().zip(&girth) {
            let (near, far) = if way.get(a) <= way.get(b) { (a, b) } else { (b, a) };
            self.lay(Stretch { a: places[near], b: places[far], r: run_into(near, *r), far_r: run_into(far, *r), along: way.get(near).copied().unwrap_or(0.0) }, hollow);
        }
        met.iter().filter(|(n, links)| links.len() == 1 && !held.contains(n)).map(|(n, links)| (*n, places[n], links[0])).collect()
    }
}

fn meandering(seed: u64, places: Places, held: &[usize], thick: f32, enters: impl Fn(f32, f32) -> bool) -> Places {
    let feet: Vec<(f32, f32)> = held.iter().filter_map(|n| places.get(n).copied()).collect();
    let long = 40.0 + 1.1 * thick;
    let off = |x: f32, y: f32, s: u64| 0.42 * long * (2.0 * noise(seed ^ s, x / long, y / long) - 1.0) + 9.0 * (2.0 * noise(seed ^ s ^ 0x40, x / 22.0, y / 22.0) - 1.0);
    places.iter().map(|(n, (x, y))| {
        let free = feet.iter().map(|f| ((f.0 - x).hypot(f.1 - y) / CELLS_FROM_A_FOOT_TO_FULL_MEANDER).min(1.0)).fold(1.0, f32::min);
        let to = (x + free * off(*x, *y, 0x741), y + free * off(*x, *y, 0x742));
        let (x, y) = if enters(to.0, to.1) { to } else { (*x, *y) };
        (*n, (x, if y < ROW_A_LIMB_LEAVES_THE_CANVAS { -0.6 * thick - 4.0 } else { y }))
    }).collect()
}

fn thinning_to_the_tips(used: &Used, places: &Places) -> BTreeMap<(usize, usize), f32> {
    let mut beside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (a, b) in used.keys() { beside.entry(*a).or_default().push(*b); beside.entry(*b).or_default().push(*a); }
    let mut thins = BTreeMap::new();
    for tip in beside.iter().filter(|(_, o)| o.len() == 1).map(|(n, _)| *n) {
        let (mut run, mut from, mut at) = (vec![], usize::MAX, tip);
        while let Some(to) = beside[&at].iter().copied().find(|o| *o != from).filter(|_| at == tip || beside[&at].len() == 2) {
            let (p, q) = (places[&at], places[&to]);
            run.push(((at.min(to), at.max(to)), (p.0 - q.0).hypot(p.1 - q.1)));
            (from, at) = (at, to);
        }
        let long: f32 = run.iter().map(|l| l.1).sum::<f32>().max(1.0);
        let mut gone = 0.0;
        for (link, step) in run { gone += step; thins.insert(link, TIP_OVER_ITS_LIMB + (1.0 - TIP_OVER_ITS_LIMB) * (gone / long).sqrt()); }
    }
    thins
}

fn water_reached(c: &Canvas, tops: &[usize], who: &Stock, rng: &mut Rng) -> Vec<usize> {
    let (wide, deep) = ((who.wide_over_thick * who.thick_cells).max(60.0), (who.deep_over_thick * who.thick_cells).max(50.0));
    (0..who.tips * 6).filter_map(|_| {
        let s = who.shoots[(rng.unit() * who.shoots.len() as f32) as usize % who.shoots.len()];
        let x = s.foot as f32 + wide * (rng.unit() - 0.5) * (0.4 + rng.unit());
        if !(6.0..CW as f32 - 6.0).contains(&x) { return None; }
        let y = tops[x as usize] as f32 + 8.0 + deep * rng.unit().powf(0.8);
        (y < CH as f32 - 4.0 && c.mat[y as usize * CW + x as usize] != 0).then(|| node(x, y))
    }).take(who.tips).collect()
}

fn send_down(wood: &mut Wood, who: &Stock, tops: &[usize], rng: &mut Rng) {
    let seed = wood.c.seed;
    let salt = 0x710 + who.shoots[0].foot as u64;
    let sites = water_reached(wood.c, tops, who, rng);
    if sites.len() < 6 { return; }
    let feet: Vec<usize> = who.shoots.iter().map(|s| node(s.foot as f32, tops[s.foot] as f32 + 3.0)).collect();
    let hubs: Vec<Hub> = who.shoots.iter().zip(&feet).map(|(s, at)| Hub { at: *at, weight: (s.thick_cells / who.thick_cells).powf(1.0 / THICKNESS_KEPT_WHEN_FLOW_PARTS) }).collect();
    let canvas = &*wood.c;
    let used = settle_lazy(&who.dear, &sites, &hubs, who.gathers, |n| {
        let i = cell(n);
        let (x, y) = (i % CW, i / CW);
        if y < tops[x] { return 0.0; }
        let uneven = (0.35 + 1.3 * fbm(seed ^ salt, x as f32 / 60.0, y as f32 / 60.0)).powf(2.0 * who.winds);
        uneven * canvas.of(i).map_or(0.12, |m| (-1.4 * m.hard).exp())
    });
    let below = |x: f32, y: f32| x > 1.0 && x < CW as f32 - 2.0 && y < CH as f32 - 1.0 && y > tops[x as usize] as f32;
    let hollow = who.rotten && who.thick_cells > THINNEST_THAT_ROTS_HOLLOW_CELLS;
    let ends = wood.lay_network(&used, &feet, feet[0], who.thick_cells, sites.len() as f32, hollow, below);
    for (_, at, r) in ends {
        let links = grow(at, &who.rootlets, 10 + (26.0 * rng.unit()) as usize, (0.5 * r).clamp(0.8, 3.0), below, rng);
        let widest = links.iter().map(|l| l.r).fold(1e-6, f32::max);
        for l in &links { wood.lay(Stretch { a: l.a, b: l.b, r: (r * l.r / widest).max(0.8), far_r: (r * l.r / widest).max(0.8), along: 0.0 }, false); }
    }
}

fn light_reached(who: &Stock, s: &Shoot, top: f32, rng: &mut Rng) -> Vec<usize> {
    let (tall, half) = (who.tall_over_thick * s.thick_cells, 0.5 * (who.crown_over_thick * s.thick_cells).max(16.0));
    (0..who.twigs).filter_map(|_| {
        let round = std::f32::consts::PI * rng.unit();
        let out = rng.unit().powf(0.35);
        let (low, high) = (tall * who.crown_low, tall);
        let (x, up) = (s.foot as f32 + half * out * round.cos(), low + (high - low) * out * round.sin());
        ((4.0..CW as f32 - 4.0).contains(&x) && top - up > -0.6 * CH as f32).then(|| node(x, (top - up).max(3.0)))
    }).collect()
}

fn send_up(wood: &mut Wood, who: &Stock, s: &Shoot, tops: &[usize], rng: &mut Rng) -> usize {
    let seed = wood.c.seed;
    let top = tops[s.foot] as f32;
    let foot = node(s.foot as f32, top + 3.0);
    let sites = light_reached(who, s, top, rng);
    let wave = 50.0f32.max(0.9 * s.thick_cells);
    let used = settle_lazy(&Ways { along: 1.6, upright: 1.0, slanting: 1.0 }, &sites, &[Hub { at: foot, weight: 1.0 }], who.gathers, |n| {
        let i = cell(n);
        let (x, y) = (i % CW, i / CW);
        let by_the_foot = x.abs_diff(s.foot) < 8 && (y as f32) < top + 8.0;
        if y >= tops[x] && !by_the_foot { return 0.0; }
        (0.4 + 1.2 * fbm(seed ^ 0x720, x as f32 / wave, y as f32 / wave)).powf(1.6 * who.winds)
    });
    let hollow = who.rotten && s.thick_cells > THINNEST_THAT_ROTS_HOLLOW_CELLS;
    let in_the_air = |x: f32, y: f32| x > 1.0 && y > 1.0 && x < CW as f32 - 2.0 && y < tops[x as usize] as f32;
    let ends = wood.lay_network(&used, &[foot], foot, s.thick_cells, sites.len() as f32, hollow, |x, y| x > 1.0 && y > 1.0 && x < CW as f32 - 2.0 && y < CH as f32 - 2.0);
    let mut twigs = vec![];
    for (_, at, r) in ends.iter().filter(|e| e.1.1 > 6.0) {
        let links = grow(*at, &Habit { sinks: -who.rootlets.sinks, ..who.rootlets }, 8 + (16.0 * rng.unit()) as usize, r.clamp(0.8, 2.6), in_the_air, rng);
        let widest = links.iter().map(|l| l.r).fold(1e-6, f32::max);
        for l in &links { wood.lay(Stretch { a: l.a, b: l.b, r: (r * l.r / widest).max(0.8), far_r: (r * l.r / widest).max(0.8), along: 0.0 }, false); }
        twigs.extend(links.iter().map(|l| Twig { x: l.b.0, y: l.b.1, turn: (l.b.1 - l.a.1).atan2(l.b.0 - l.a.0) }));
    }
    if let Some(leaf) = who.leaf { wood.c.foliage.push(Foliage { leaf, twigs }); }
    ends.len()
}

fn break_off(wood: &mut Wood, s: &Shoot, tops: &[usize], tall: f32, rng: &mut Rng) {
    let (x, top, r) = (s.foot as f32, tops[s.foot] as f32, 0.5 * s.thick_cells);
    let lean = rng.range(-0.2, 0.2);
    let (before, walls) = (wood.c.mat.clone(), wood.c.wall.clone());
    let pieces = 8;
    let at = |k: usize| { let t = k as f32 / pieces as f32; (x + lean * tall * t * t, top + 3.0 - (tall + r) * t) };
    for k in 0..pieces { wood.lay(Stretch { a: at(k), b: at(k + 1), r: r * (1.12 - 0.3 * k as f32 / pieces as f32), far_r: r * (1.12 - 0.3 * (k + 1) as f32 / pieces as f32), along: (tall + r) * k as f32 / pieces as f32 }, r > 0.5 * THINNEST_THAT_ROTS_HOLLOW_CELLS); }
    for i in 0..CW * CH {
        let (a, b) = ((i % CW) as f32, (i / CW) as f32);
        let jagged = top - tall + 0.9 * r * (2.0 * fbm(wood.c.seed ^ 0x730, a / (0.35 * r + 2.0), 0.0) - 0.6);
        if b < jagged && (a - x).abs() < 2.0 * r + 0.2 * tall && before[i] != wood.c.mat[i] { (wood.c.mat[i], wood.c.wall[i], wood.inside[i]) = (before[i], walls[i], 0.0); }
    }
}

fn fell(wood: &mut Wood, who: &Stock, s: &Shoot, tops: &[usize], rng: &mut Rng) {
    let r = 0.5 * s.thick_cells;
    break_off(wood, s, tops, r * rng.range(0.5, 1.4), rng);
    let way = if (s.foot as f32) < 0.5 * CW as f32 { 1.0 } else { -1.0 };
    let long = (0.6 * who.tall_over_thick * s.thick_cells).max(30.0);
    let from = s.foot as f32 + way * 1.7 * r;
    let to = (from + way * long).clamp(8.0, CW as f32 - 8.0);
    let ground = |x: f32| tops[x.clamp(0.0, CW as f32 - 1.0) as usize] as f32;
    let (mut a, mut b) = (ground(from) - 0.75 * r, ground(to) - 0.45 * r);
    let parts = 24;
    let thin = |t: f32| r * (0.95 - 0.45 * t);
    for _ in 0..200 {
        let sunk: Vec<(f32, f32)> = (0..=parts).map(|k| { let t = k as f32 / parts as f32; (t, a + (b - a) * t + 0.6 * thin(t) - ground(from + (to - from) * t)) }).collect();
        let (t, by) = sunk.into_iter().fold((0.0, 0.0), |m, s| if s.1 > m.1 { s } else { m });
        if by < 1.0 { break; }
        a -= 0.5 * by * (1.0 - t) + 0.1;
        b -= 0.5 * by * t + 0.1;
    }
    let at = |t: f32| (from + (to - from) * t, a + (b - a) * t);
    let hollow = r > 0.5 * THINNEST_THAT_ROTS_HOLLOW_CELLS;
    for k in 0..parts {
        let (t, u) = (k as f32 / parts as f32, (k + 1) as f32 / parts as f32);
        wood.lay(Stretch { a: at(t), b: at(u), r: thin(t), far_r: thin(u), along: t * long }, hollow);
    }
    for _ in 0..2 + (4.0 * rng.unit()) as usize {
        let t = rng.range(0.35, 0.95);
        let (p, reach) = (at(t), thin(t) * rng.range(1.5, 3.2));
        let turn = rng.range(0.5, 1.3);
        let limb = |u: f32| (p.0 + way * reach * u * (turn - 0.5 * u).cos(), p.1 - reach * u * (turn - 0.5 * u).sin());
        for k in 0..6 { let u = k as f32 / 6.0; wood.lay(Stretch { a: limb(u), b: limb(u + 1.0 / 6.0), r: thin(t) * (0.36 - 0.30 * u), far_r: thin(t) * (0.31 - 0.30 * u), along: u * reach }, false); }
    }
    if hollow { let p = at(0.0); wood.open((p.0 - way * 1.5 * r, p.1), p, 0.55 * r); let q = at(1.0); wood.open(q, (q.0 + way * r, q.1), 0.4 * r); }
}

pub fn raise(c: &mut Canvas, who: &Stock, kind: u8, rng: &mut Rng) -> usize {
    let tops = c.ground_tops();
    let mut wood = Wood { c, kind, hollow: who.hollow, inside: vec![0.0; CW * CH], stretches: vec![] };
    send_down(&mut wood, who, &tops, rng);
    let mut limbs = 0;
    for s in &who.shoots {
        match s.stage {
            Stage::Growing => if limbs < MOST_LIMBS { limbs += send_up(&mut wood, who, s, &tops, rng); },
            Stage::Snag => break_off(&mut wood, s, &tops, s.thick_cells * rng.range(1.4, 4.0), rng),
            Stage::Fallen => fell(&mut wood, who, s, &tops, rng),
        }
    }
    let limbs: Vec<Limb> = wood.stretches.iter().map(|(s, _)| Limb { a: s.a, b: s.b, r: 0.5 * (s.r + s.far_r) }).collect();
    wood.c.limbs.extend(limbs);
    wood.rot();
    for s in &who.shoots {
        let rotten = who.rotten || s.stage != Stage::Growing;
        if !rotten || s.thick_cells < THINNEST_THAT_ROTS_HOLLOW_CELLS { continue; }
        let (r, y) = (0.5 * s.thick_cells, tops[s.foot] as f32 - 0.35 * s.thick_cells);
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        wood.open((s.foot as f32, y), (s.foot as f32 + side * 2.0 * r, y + 0.2 * r), (0.3 * r).max(NARROWEST_HOLLOW_CELLS));
    }
    who.shoots.len()
}

fn thickest_borne(pull: f32, tube: f32) -> f32 {
    let solid = BORNE_SOLID_AT_THE_STRONGEST_PULL_CELLS * (STRONGEST_PULL / pull).powf(1.5);
    (solid * (1.0 + (BORNE_BY_A_TUBE_OVER_SOLID - 1.0) * tube)).min(THICKEST_OVER_CANVAS * CW as f32)
}

pub fn overgrow(c: &mut Canvas, land: &crate::land::Land, seed: u64) -> usize {
    let mut rng = Rng::new(seed ^ 0x700D);
    if rng.unit() > SHARE_OF_WORLDS_WITH_STOCKS || c.kinds.len() > 250 { return 0; }
    let dyed = [[138.0, 96.0, 62.0], [112.0, 70.0, 84.0], [168.0, 146.0, 108.0], [84.0, 92.0, 78.0], [150.0, 78.0, 54.0]][(rng.unit() * 5.0) as usize % 5];
    let kind = c.add_kind(Made::Root, dyed.map(|v| v * rng.range(0.85, 1.12)), BARK_HARDNESS);
    let many = 1 + (MOST_STOCKS * rng.unit()) as usize;
    let giant = rng.unit() < SHARE_OF_WORLDS_WITH_A_GIANT;
    let tops = c.ground_tops();
    let pull = land.gravity();
    (0..many).map(|k| {
        let least = if k == 0 && giant { THINNEST_GIANT_CELLS } else { THINNEST_CELLS };
        let tube = if k == 0 { rng.unit() } else { 0.0 };
        let most = if k == 0 { thickest_borne(pull, tube) } else { 0.4 * BORNE_SOLID_AT_THE_STRONGEST_PULL_CELLS };
        let thick = least * (most / least).powf(rng.unit());
        let dry = |x: f32| tops[x as usize] < c.level;
        let middle = (0..12).map(|_| CW as f32 * rng.range(0.15, 0.85)).find(|x| dry(*x)).unwrap_or(0.5 * CW as f32);
        let mut who = Stock::born(thick, middle, &mut rng);
        if thick > BORNE_SOLID_AT_THE_STRONGEST_PULL_CELLS { who.rotten = true; }
        who.hollow = HOLLOW_OVER_WOOD + (MOST_HOLLOW - HOLLOW_OVER_WOOD) * tube;
        raise(c, &who, kind, &mut rng)
    }).sum()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn planted(seed: u64, stages: &[Stage], rotten: bool) -> (Canvas, u8, Stock) {
        let mut c = crate::tests::plain_canvas(seed).clone();
        let kind = c.add_kind(Made::Root, [120.0; 3], BARK_HARDNESS);
        let mut rng = Rng::new(9);
        let mut who = Stock::born(60.0, 0.5 * CW as f32, &mut rng);
        who.rotten = rotten;
        who.shoots = stages.iter().enumerate().map(|(k, stage)| Shoot { foot: CW / 4 * (k + 1), thick_cells: 60.0, stage: *stage }).collect();
        raise(&mut c, &who, kind, &mut rng);
        (c, kind, who)
    }

    pub fn overgrown(seed: u64) -> &'static Canvas {
        static OVERGROWN: crate::tests::GrownOnce<Canvas> = crate::tests::GrownOnce::new();
        OVERGROWN.world(seed, || { let mut c = crate::tests::plain_canvas(seed).clone(); overgrow(&mut c, &crate::land::Land::born(seed), seed); c })
    }

    fn joined_to(c: &Canvas, kind: u8, start: usize) -> Vec<bool> {
        let (mut seen, mut stack) = (vec![false; CW * CH], vec![start]);
        while let Some(i) = stack.pop() {
            if i < CW || i + CW >= CW * CH || seen[i] || c.mat[i] != kind { continue; }
            seen[i] = true;
            stack.extend([i - 1, i + 1, i - CW, i + CW]);
        }
        seen
    }

    #[test]
    fn several_shoots_stand_on_one_root_network() {
        for seed in [521, 833, 28] {
            let tops = crate::tests::plain_canvas(seed).tops();
            let (c, kind, who) = planted(seed, &[Stage::Growing; 3], false);
            let foot = |s: &Shoot| (tops[s.foot] + 4) * CW + s.foot;
            let one = joined_to(&c, kind, foot(&who.shoots[0]));
            assert!(who.shoots.iter().all(|s| one[foot(s)]), "seed {seed}: the shoots stand on separate roots");
        }
    }

    #[test]
    fn a_growing_shoot_rises_and_a_fallen_one_lies_on_the_land() {
        const LEVEL_ROW: usize = 480;
        let above = |stage: Stage| {
            let mut c = crate::tests::plain_canvas(521).clone();
            let kind = c.add_kind(Made::Root, [120.0; 3], BARK_HARDNESS);
            for i in 0..CW * CH { c.mat[i] = u8::from(i / CW >= LEVEL_ROW); }
            let mut rng = Rng::new(9);
            let who = Stock { shoots: vec![Shoot { foot: CW / 4, thick_cells: 40.0, stage }], ..Stock::born(40.0, 0.25 * CW as f32, &mut rng) };
            raise(&mut c, &who, kind, &mut rng);
            (0..CW * LEVEL_ROW).find(|i| c.mat[*i] == kind).map_or(0, |i| LEVEL_ROW - i / CW)
        };
        let (growing, fallen) = (above(Stage::Growing), above(Stage::Fallen));
        assert!(growing > 150 && 2 * fallen < growing, "rises {growing} cells, lies {fallen} high");
    }

    #[test]
    fn light_worlds_and_hollow_stems_bear_more() {
        assert!(thickest_borne(0.5, 0.0) > 3.0 * thickest_borne(1.5, 0.0));
        assert!(thickest_borne(1.5, 1.0) > 2.0 * thickest_borne(1.5, 0.0));
    }

    #[test]
    fn trunks_grow_by_the_gravity_they_are_given_and_not_by_the_seed_s_own() {
        let wood = |seed: u64, pull: f32| {
            let land = crate::land::Land { pull, ..crate::land::Land::born(seed) };
            let mut c = crate::tests::plain_canvas(seed).clone();
            let bare = c.kinds.len();
            overgrow(&mut c, &land, seed);
            let kind = c.kinds.len() as u8;
            if c.kinds.len() == bare { 0 } else { c.mat.iter().zip(&c.wall).filter(|(m, w)| **m == kind || **w == kind).count() }
        };
        let (light, heavy) = crate::tests::in_many_worlds(12, |seed| (wood(seed, 0.0), wood(seed, 1.0)))
            .into_iter()
            .fold((0usize, 0usize), |(l, h), (_, (a, b))| (l + a, h + b));
        assert!(light as f32 > 1.3 * heavy as f32, "{light} cells of wood in light worlds, {heavy} in heavy ones");
    }

    #[test]
    fn some_worlds_hold_wood_thicker_than_a_hundred_cells() {
        let widest = |seed: u64| { let c = overgrown(seed); let kind = c.kinds.len() as u8; let tops = c.ground_tops(); (0..CW).map(|x| x + (tops[x].min(CH - 9) + 8) * CW).filter(|i| c.mat[*i] == kind || c.wall[*i] == kind).count() };
        let wide = crate::tests::in_many_worlds(12, widest).into_iter().filter(|(_, w)| *w > 100).count();
        assert!(wide >= 3, "{wide} of 12 worlds");
    }
}
