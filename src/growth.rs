use crate::rng::Rng;
use std::f32::consts::TAU;

const WAYS_FROM_EACH_SITE: usize = 10;
const FINEST_CELLS: f32 = 0.13;
const THICKEST_CELLS: f32 = 1.3;
const SHARE_OF_PULSE_FLUSH: f32 = 0.3;
const KNOT_SWELLING: f32 = 1.9;
const GREEDIEST: f32 = 3.2;
const STRONGEST_LATTICE: f32 = 3.5;
const DOWN: f32 = 0.25 * TAU;

#[derive(Clone, Copy, Debug)]
pub struct Habit {
    pub greed: f32,
    pub stiff: f32,
    pub curl: f32,
    pub folds: f32,
    pub lattice: f32,
    pub sinks: f32,
    pub pulse_sites: usize,
    pub step_cells: f32,
    pub taper: f32,
    pub stout: f32,
    pub joins: bool,
    pub plumb: bool,
}

impl Default for Habit {
    fn default() -> Self { Habit { greed: 1.0, stiff: 0.0, curl: 0.0, folds: 6.0, lattice: 0.0, sinks: 0.0, pulse_sites: 0, step_cells: 2.0, taper: 2.5, stout: 1.0, joins: false, plumb: false } }
}

impl Habit {
    pub fn born(rng: &mut Rng) -> Self {
        let folds = [3.0, 4.0, 6.0][(rng.unit() * 3.0) as usize % 3];
        Habit {
            greed: GREEDIEST * rng.unit() * rng.unit(),
            stiff: 5.0 * rng.unit() * rng.unit(),
            curl: 0.5 * (2.0 * rng.unit() - 1.0) * rng.unit(),
            folds,
            lattice: STRONGEST_LATTICE * (2.0 * rng.unit() - 1.0).max(0.0),
            sinks: 1.6 * rng.range(-1.0, 1.0) * rng.unit(),
            pulse_sites: if rng.unit() < 0.35 { 14 + (40.0 * rng.unit()) as usize } else { 0 },
            step_cells: 1.5 + 2.2 * rng.unit(),
            taper: rng.range(1.9, 3.2),
            stout: 0.6 * (4.5f32).powf(rng.unit()),
            joins: rng.unit() < 0.35,
            plumb: false,
        }
    }

    pub fn unlike(&self, o: &Self) -> f32 {
        let off = |a: f32, b: f32, most: f32| ((a - b) / most).abs();
        1.5 * off(self.greed, o.greed, GREEDIEST) + off(self.stiff, o.stiff, 5.0) + off(self.curl, o.curl, 0.5) + off(self.stout, o.stout, 1.8) + off(self.lattice, o.lattice, 3.5) + off(self.sinks, o.sinks, 1.6)
            + off(self.step_cells, o.step_cells, 2.2) + 0.5 * f32::from((self.pulse_sites > 0) != (o.pulse_sites > 0)) + 0.5 * f32::from(self.joins != o.joins)
    }

    fn pull(&self, turn: f32, heading: f32, axis: f32) -> f32 {
        (self.stiff * (turn - heading - self.curl).cos() + self.lattice * (self.folds * (turn - axis)).cos() + self.sinks * turn.sin()).exp()
    }

    pub fn odds(&self, field: f32, low: f32, high: f32, site: usize) -> f32 { (0.02 + 0.98 * (field - low) / (high - low).max(1e-4)).powf(self.greed_at(site)) }

    pub fn squared_to_lattice(&self, turn: f32) -> f32 {
        let each = TAU / self.folds;
        let up = -0.25 * TAU;
        let nearest = up + ((turn - up) / each).round() * each;
        turn + (nearest - turn) * self.lattice / STRONGEST_LATTICE
    }

    pub fn girth(&self) -> f32 { self.stout.sqrt() }

    fn greed_at(&self, site: usize) -> f32 {
        if self.pulse_sites == 0 { self.greed } else if self.flushes(site) { 0.15 * self.greed } else { self.greed + 1.0 }
    }

    fn flushes(&self, site: usize) -> bool { self.pulse_sites > 0 && ((site % self.pulse_sites) as f32) < SHARE_OF_PULSE_FLUSH * self.pulse_sites as f32 }
}

#[derive(Clone, Copy, Debug)]
pub struct Link { pub a: (f32, f32), pub b: (f32, f32), pub r: f32 }

struct Site { x: f32, y: f32, from: usize, heading: f32, bears: f32 }

struct Way { x: f32, y: f32, from: usize, turn: f32, pull: f32, field: f32 }

#[inline]
fn field_of(x: f32, y: f32, site: &Site, step: f32) -> f32 {
    let (dx, dy) = (x - site.x, y - site.y);
    ((dx * dx + dy * dy).sqrt() / step).max(0.5).ln()
}

pub fn grow(from: (f32, f32), habit: &Habit, most: usize, zoom: f32, enters: impl Fn(f32, f32) -> bool, rng: &mut Rng) -> Vec<Link> {
    grow_drawn(from, habit, most, zoom, enters, |_, _| 1.0, rng)
}

pub fn grow_drawn(from: (f32, f32), habit: &Habit, most: usize, zoom: f32, enters: impl Fn(f32, f32) -> bool, draws: impl Fn(f32, f32) -> f32, rng: &mut Rng) -> Vec<Link> {
    let step = habit.step_cells * zoom;
    let min_d2 = (0.75 * step) * (0.75 * step);
    let join_d2 = (1.25 * step) * (1.25 * step);
    let any = rng.range(0.0, TAU);
    let axis = if habit.plumb { DOWN } else { any };
    let mut sites = vec![Site { x: from.0, y: from.1, from: 0, heading: axis, bears: 1.0 }];
    let mut ways: Vec<Way> = vec![];
    let mut joined: Vec<(usize, usize)> = vec![];
    let mut newest = 0;
    let mut odds: Vec<f32> = Vec::new();
    while sites.len() < most {
        let first = rng.range(0.0, TAU);
        for k in 0..WAYS_FROM_EACH_SITE {
            let s = &sites[newest];
            let turn = first + TAU * k as f32 / WAYS_FROM_EACH_SITE as f32;
            let (x, y) = (s.x + step * turn.cos(), s.y + step * turn.sin());
            if !enters(x, y) || sites.iter().enumerate().any(|(i, o)| i != newest && { let (dx, dy) = (o.x - x, o.y - y); dx * dx + dy * dy < min_d2 }) { continue; }
            let pull = if newest == 0 { Habit { stiff: 0.0, ..*habit }.pull(turn, 0.0, axis) } else { habit.pull(turn, s.heading, axis) };
            let field: f32 = sites.iter().map(|o| field_of(x, y, o, step)).sum();
            ways.push(Way { x, y, from: newest, turn, pull: pull * draws(x, y), field });
        }
        if ways.is_empty() { break; }
        let (low, high) = ways.iter().fold((f32::MAX, f32::MIN), |(l, h), w| (l.min(w.field), h.max(w.field)));
        odds.clear();
        let mut total = 0.0f32;
        for w in &ways {
            let o = w.pull * habit.odds(w.field, low, high, sites.len());
            odds.push(o);
            total += o;
        }
        let mut left = rng.unit() * total;
        let taken = odds.iter().position(|o| { left -= o; left <= 0.0 }).unwrap_or(ways.len() - 1);
        let w = ways.swap_remove(taken);
        newest = sites.len();
        sites.push(Site { x: w.x, y: w.y, from: w.from, heading: w.turn, bears: 1.0 });
        if habit.joins {
            let met = (0..newest).find(|i| *i != w.from && sites[*i].from != w.from && { let (dx, dy) = (sites[*i].x - w.x, sites[*i].y - w.y); dx * dx + dy * dy < join_d2 });
            if let Some(met) = met.filter(|i| newest - i > 6) { joined.push((newest, met)); }
        }
        ways.retain(|o| { let (dx, dy) = (o.x - w.x, o.y - w.y); dx * dx + dy * dy >= min_d2 });
        let site = &sites[newest];
        for o in &mut ways { o.field += field_of(o.x, o.y, site, step); }
    }
    for i in (1..sites.len()).rev() { let (bears, from) = (sites[i].bears, sites[i].from); sites[from].bears += bears; }
    let thick = |bears: f32| (FINEST_CELLS * habit.stout * bears.powf(1.0 / habit.taper)).min(THICKEST_CELLS * habit.stout.sqrt()) * zoom.sqrt();
    let knot = |site: usize| if habit.flushes(site) { KNOT_SWELLING } else { 1.0 };
    let mut links: Vec<Link> = sites.iter().enumerate().skip(1).map(|(i, s)| Link { a: (sites[s.from].x, sites[s.from].y), b: (s.x, s.y), r: thick(s.bears) * knot(i) }).collect();
    links.extend(joined.iter().map(|(i, j)| Link { a: (sites[*i].x, sites[*i].y), b: (sites[*j].x, sites[*j].y), r: thick(1.0) }));
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Habit = Habit { greed: 1.0, stiff: 0.0, curl: 0.0, folds: 6.0, lattice: 0.0, sinks: 0.0, pulse_sites: 0, step_cells: 2.0, taper: 2.5, stout: 1.0, joins: false, plumb: false };

    fn grown(habit: Habit, seed: u64) -> Vec<Link> { grow((0.0, 0.0), &habit, 200, 1.0, |_, _| true, &mut Rng::new(seed)) }

    fn mean_over_seeds(habit: Habit, measure: fn(&[Link]) -> f32) -> f32 { (0..12).map(|s| measure(&grown(habit, s))).sum::<f32>() / 12.0 }

    fn reach(links: &[Link]) -> f32 { links.iter().map(|l| l.b.0.hypot(l.b.1)).fold(0.0, f32::max) }

    #[test]
    fn greed_alone_goes_from_a_mat_to_a_bush_to_a_spike() {
        let [mat, bush, spike] = [0.0, 0.5 * GREEDIEST, GREEDIEST].map(|greed| mean_over_seeds(Habit { greed, ..PLAIN }, reach));
        assert!(bush > 1.4 * mat && spike > 1.4 * bush, "reach {mat} {bush} {spike}");
    }

    #[test]
    fn a_strong_lattice_squares_every_turn_and_no_lattice_leaves_it() {
        let turn = 0.4;
        assert_eq!(PLAIN.squared_to_lattice(turn), turn);
        let square = Habit { lattice: STRONGEST_LATTICE, folds: 4.0, ..PLAIN }.squared_to_lattice(turn);
        assert!(square.abs() < 1e-5, "{square}");
    }

    #[test]
    fn a_plumb_lattice_runs_in_shafts_and_galleries() {
        let square = |plumb: bool| mean_over_seeds(Habit { lattice: STRONGEST_LATTICE, folds: 4.0, plumb, ..PLAIN }, |links| {
            let along = links.iter().filter(|l| { let (u, v) = ((l.b.0 - l.a.0).abs(), (l.b.1 - l.a.1).abs()); u.min(v) < 0.4 * u.max(v) }).count();
            along as f32 / links.len() as f32
        });
        assert!(square(true) > 0.8 && square(true) > square(false) + 0.2, "{} {}", square(true), square(false));
    }

    #[test]
    fn a_heavy_habit_grows_down_and_a_light_one_up() {
        let depth = |links: &[Link]| links.iter().map(|l| l.b.1).sum::<f32>() / links.len() as f32;
        assert!(mean_over_seeds(Habit { sinks: 1.6, ..PLAIN }, depth) > 4.0);
        assert!(mean_over_seeds(Habit { sinks: -1.6, ..PLAIN }, depth) < -4.0);
    }

    #[test]
    fn a_curled_habit_winds_to_its_own_side() {
        let turned = |links: &[Link]| links.windows(2).filter(|p| p[1].a == p[0].b).map(|p| {
            let (u, v) = ((p[0].b.0 - p[0].a.0, p[0].b.1 - p[0].a.1), (p[1].b.0 - p[1].a.0, p[1].b.1 - p[1].a.1));
            (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1)
        }).sum::<f32>();
        let curled = |curl: f32| mean_over_seeds(Habit { curl, stiff: 5.0, greed: 2.0, ..PLAIN }, turned);
        assert!(curled(0.5) > 1.0 && curled(-0.5) < -1.0, "{} {}", curled(0.5), curled(-0.5));
    }

    #[test]
    fn only_a_habit_that_joins_makes_loops() {
        assert_eq!(grown(PLAIN, 3).len(), 199);
        assert!(mean_over_seeds(Habit { joins: true, greed: 0.3, ..PLAIN }, |l| l.len() as f32) > 210.0);
    }

    #[test]
    fn nothing_grows_where_it_cannot_enter() {
        let links = grow((0.0, 0.0), &PLAIN, 150, 1.0, |x, _| x < 5.0, &mut Rng::new(9));
        assert!(links.len() > 50 && links.iter().all(|l| l.b.0 < 5.0));
    }
}
