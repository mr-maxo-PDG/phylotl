use crate::body::{Form, Life};
use crate::follow::Way;
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::homeward::{bent_home, beside_its_own_way, round_and_round, steps_to_turn, there_and_back};
use crate::law::Powers;
use crate::rng::Rng;
use crate::sea::Sea;
use crate::seep::cells_from;
use crate::brush::Mover;
use crate::touch::Passer;
use crate::wind::Wind;
use std::f32::consts::TAU;

const STEP_SECONDS: f32 = 1.0 / 30.0;
const STEPS_BEFORE_START: usize = 120;
const STEPS_BETWEEN_LOOKS_AT_OTHERS: usize = 6;
const MOST_TURNED_IN_A_STEP: f32 = 0.35;
const LEVEL_SWIMMING: f32 = 0.62;
const STEPS_KEPT_AFTER_THE_END: usize = 2;
const STEPS_LOOKED_EACH_WAY: usize = 4;
const SHARE_OF_THE_WAVE_THAT_IS_TRAVEL: f32 = 0.69;
const MOST_BENT_OVER_ITS_WAY: f32 = 0.8;
const DRAWN_HOME_OVER_DRAWN_TO_FOOD: f32 = 2.5;
const AFRAID_ON_THE_WAY_HOME: f32 = 0.4;
const SLOWEST_THAT_HAS_A_HEADING_CELLS_A_SECOND: f32 = 0.2;
const MOST_SWIMMERS: usize = 900;
const MOST_IN_ONE_LINE: usize = 240;
const SMALLEST_WATER_WITH_SWIMMERS_CELLS: usize = 60;
const SHORTEST_CELLS: f32 = 1.3;
const LONGEST_CELLS: f32 = 130.0;
const LONGEST_BEHIND_CELLS: f32 = 900.0;
const LINES_IN_A_LAYER_BEHIND: usize = 12;
const SHARE_OF_A_LAYER_BEHIND_SWIMMERS_FILL: f32 = 0.05;
const SILHOUETTE_OVER_ITS_SQUARE: f32 = 0.18;
const MOST_SWIMMERS_IN_A_LAYER_BEHIND: usize = 900;
const SWIMMERS_FED_BY_A_CELL_OF_SEA: f32 = 0.006;
const SWIMMERS_FED_BY_A_CELL_OF_POOL: f32 = 0.022;
const EACH_LONGER_ONE_EATS_AS_MUCH_AS_ITS_LENGTH_TO_THE: f32 = 1.5;
const SOFTEST_KIN: f32 = 0.45;
const HUNTER_OVER_PREY: f32 = 3.2;
const FASTEST_FLEES: f32 = 2.4;
const LONGEST_THAT_SLIPS_BETWEEN_STEMS_CELLS: f32 = 5.0;

#[derive(Clone, Debug)]
pub struct Line { pub form: Form, pub long: f32, pub deep_over_long: f32, pub winds: f32, pub jets: f32, pub together: f32, pub pale: f32, pub eats_growth: f32, water: usize }

#[derive(Clone, Copy, Debug, Default)]
pub struct Swimmer { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub curve: f32, pub strokes: f32 }

#[derive(Clone, Copy, Debug)]
pub struct One { pub line: usize, pub long: f32, pub luck: f32, shoal: usize }

#[derive(Clone, Default)]
pub struct Shoals { pub lines: Vec<Line>, pub each: Vec<One>, pub far: Vec<Vec<Far>>, frames: Vec<Vec<Swimmer>>, ways: Vec<Way>, comes_round: bool }

#[derive(Clone, Copy, Debug)]
pub struct Far { pub one: One, middle: (f32, f32), wide: f32, ahead: f32, way: f32 }

impl Far {
    pub const SPOTS_IN_A_ROUND: usize = 32;

    pub fn way(&self, line: &Line, round: f32) -> Way {
        Way::new((0..=Self::SPOTS_IN_A_ROUND).map(|k| { let s = self.at(line, round * k as f32 / Self::SPOTS_IN_A_ROUND as f32, round); (s.x, s.y) }).collect(), true)
    }

    pub fn at(&self, line: &Line, sec: f32, round: f32) -> Swimmer {
        const FLATNESS_OF_A_ROUND: f32 = 0.30;
        let turn = self.way * TAU * sec / round + self.ahead;
        let speed = TAU * self.wide / round;
        Swimmer { x: self.middle.0 + self.wide * turn.cos(), y: self.middle.1 + FLATNESS_OF_A_ROUND * self.wide * turn.sin(), vx: -self.way * speed * turn.sin(), vy: self.way * FLATNESS_OF_A_ROUND * speed * turn.cos(), curve: 0.0, strokes: (line.strokes_per_second(self.one.long, speed) * round).round().max(1.0) * sec / round }
    }
}


impl Line {
    pub fn easy_speed(&self, long: f32) -> f32 {
        const USUAL_DEPTH_OF_A_BODY_OVER_ITS_LENGTH: f32 = 0.2;
        const SLOWED_BY_A_DEEP_BODY: f32 = 0.35;
        7.0 * long.powf(0.32) * (USUAL_DEPTH_OF_A_BODY_OVER_ITS_LENGTH / self.deep_over_long).powf(SLOWED_BY_A_DEEP_BODY)
    }

    pub fn wave_over_long(&self) -> f32 { 1.0 - 0.45 * self.winds }

    pub fn easy_turn(&self, long: f32) -> f32 {
        const EASY_TURN_OVER_TIGHTEST: f32 = 2.2;
        const TIGHTEST_EASY_TURN_OVER_LONG: f32 = 0.15;
        long * (EASY_TURN_OVER_TIGHTEST * self.cuts_corners_over_long()).max(TIGHTEST_EASY_TURN_OVER_LONG)
    }

    pub fn cuts_corners_over_long(&self) -> f32 { (0.04 + 0.85 * self.deep_over_long).clamp(0.065, 0.47) * (1.0 - 0.6 * self.winds) }

    pub fn strokes_per_second(&self, long: f32, speed: f32) -> f32 {
        const MOST_STROKES_PER_SECOND: f32 = 7.0;
        (speed / (SHARE_OF_THE_WAVE_THAT_IS_TRAVEL * self.wave_over_long() * long)).min(MOST_STROKES_PER_SECOND) * (1.0 - 0.6 * self.jets)
    }

    fn born(kin: &[Form], water: usize, long: f32, in_the_dark: f32, rng: &mut Rng) -> Self {
        let own = Form::born(rng);
        let form = if kin.is_empty() { own } else {
            let k = kin[(rng.unit() * kin.len() as f32) as usize % kin.len()];
            let near = |a: f32, b: f32| (a + 0.30 * (b - a)).clamp(0.0, 1.0);
            Form { will: k.will, coil: near(k.coil, own.coil), lift: near(k.lift, own.lift), spread: near(k.spread, own.spread), blade: near(k.blade, own.blade), tuft: near(k.tuft, own.tuft), cut: near(k.cut, own.cut), tip: near(k.tip, own.tip), beat: near(k.beat, own.beat), hue: near(k.hue, own.hue), glow: near(k.glow, own.glow) }
        };
        let winds = (2.0 * (form.coil - 0.5)).abs();
        Line {
            form, long, water, winds,
            deep_over_long: (0.10 + 0.42 * form.spread.sq() + 0.10 * form.lift) * (1.0 - 0.6 * winds),
            jets: ((form.tuft + form.blade - 1.05) * 2.2).clamp(0.0, 1.0) * (1.0 - winds),
            together: rng.unit().sqrt(),
            pale: in_the_dark,
            eats_growth: rng.unit(),
        }
    }
}

fn kin_of(life: &Life) -> Vec<Form> { life.bodies.iter().filter(|b| b.alive && b.t.stiff < SOFTEST_KIN).map(|b| b.t.form).collect() }

fn slope(f: &[f32], x: f32, y: f32) -> (f32, f32) {
    let v = |dx: f32, dy: f32| f[at(((x + dx).max(0.0) as usize).min(W - 1), ((y + dy).max(0.0) as usize).min(H - 1))];
    let (a, b) = (v(2.0, 0.0) - v(-2.0, 0.0), v(0.0, 2.0) - v(0.0, -2.0));
    let l = a.hypot(b).max(1e-3);
    (a / l, b / l)
}

fn turned_toward(from: (f32, f32), to: (f32, f32), luck: f32) -> f32 {
    const NEARLY_BEHIND: f32 = 3.0;
    let turn = (from.0 * to.1 - from.1 * to.0).atan2(from.0 * to.0 + from.1 * to.1);
    if turn.abs() > NEARLY_BEHIND { turn.abs() * if luck < 0.5 { 1.0 } else { -1.0 } } else { turn }
}

struct WayHome { toward: (f32, f32), hurry: f32 }

#[derive(Clone, Copy)]
struct Landmark { x: f32, y: f32, from_there: f32 }

fn in_sight(off: &[f32], a: (f32, f32), b: (f32, f32), room: f32) -> bool {
    const CELLS_BETWEEN_LOOKS: f32 = 2.0;
    let many = ((a.0 - b.0).hypot(a.1 - b.1) / CELLS_BETWEEN_LOOKS).ceil().max(1.0) as usize;
    (1..=many).all(|k| { let t = k as f32 / many as f32; wet(off, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, room) })
}

fn earliest_in_sight(frames: &[Vec<Swimmer>], n: usize, now: &Swimmer, off: &[f32]) -> Landmark {
    const STEPS_BETWEEN_MARKS: usize = 8;
    let (mut from_there, mut last) = (0.0, frames[0][n]);
    for frame in frames.iter().step_by(STEPS_BETWEEN_MARKS) {
        let mark = frame[n];
        from_there += (mark.x - last.x).hypot(mark.y - last.y);
        if in_sight(off, (now.x, now.y), (mark.x, mark.y), 0.5) { return Landmark { x: mark.x, y: mark.y, from_there }; }
        last = mark;
    }
    Landmark { x: last.x, y: last.y, from_there }
}

fn way_home(now: &Swimmer, start: &Swimmer, mark: Landmark, off: &[f32], long: f32, easy: f32, seconds_left: f32) -> Option<WayHome> {
    const RUN_UP_OVER_ITS_LENGTH: f32 = 0.8;
    const SHARE_OF_THE_TIME_NEEDED_WHEN_IT_TURNS_FOR_HOME: f32 = 0.7;
    const SLOWEST_AND_FASTEST_ON_THE_WAY: [f32; 2] = [0.5, 1.8];
    let far = |x: f32, y: f32| (x - now.x).hypot(y - now.y);
    let v = start.vx.hypot(start.vy).max(1e-3);
    let run_up = RUN_UP_OVER_ITS_LENGTH * long + 3.0;
    let gate = (start.x - run_up * start.vx / v, start.y - run_up * start.vy / v);
    let sees_the_start = mark.from_there == 0.0;
    let by_the_gate = sees_the_start && seconds_left * easy > 1.3 * run_up && wet(off, gate.0, gate.1, 0.5);
    let (toward, left_to_go) = if by_the_gate { (gate, far(gate.0, gate.1) + run_up) } else { ((mark.x, mark.y), far(mark.x, mark.y) + mark.from_there) };
    if left_to_go < SHARE_OF_THE_TIME_NEEDED_WHEN_IT_TURNS_FOR_HOME * easy * seconds_left { return None; }
    let [slowest, fastest] = SLOWEST_AND_FASTEST_ON_THE_WAY;
    Some(WayHome { toward, hurry: (left_to_go / (easy * seconds_left)).clamp(slowest, fastest) })
}

fn back_into_the_water(off: &[f32], (x, y): (f32, f32), was: (f32, f32)) -> (f32, f32) {
    const HALVINGS: usize = 6;
    if wet(off, x, y, 0.5) { return (x, y); }
    let (mut dry, mut in_water) = (1.0f32, 0.0f32);
    for _ in 0..HALVINGS {
        let half = 0.5 * (dry + in_water);
        if wet(off, was.0 + (x - was.0) * half, was.1 + (y - was.1) * half, 0.5) { in_water = half; } else { dry = half; }
    }
    (was.0 + (x - was.0) * in_water, was.1 + (y - was.1) * in_water)
}

struct Place { cells: Vec<usize>, meals: Vec<(f32, f32)> }

struct Shoal { line: usize, needs_clear: f32, goal: (f32, f32), wait: f32 }

fn livelier_where_the_swell_reaches(sea: &Sea, wind: &Wind, (x, y): (f32, f32)) -> f32 {
    const IN_STILL_WATER: f32 = 0.55;
    const ADDED_IN_THE_FULL_SWELL: f32 = 0.70;
    let i = at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1));
    let Some(w) = (sea.water_of[i] as usize).checked_sub(1) else { return IN_STILL_WATER };
    IN_STILL_WATER + ADDED_IN_THE_FULL_SWELL * wind.share_of_the_swell_left(sea.waters[w].open, sea.deep[i])
}

fn clear_water_a_shoal_needs(many: usize, long: f32) -> f32 {
    const MOST_IT_WAITS_FOR_CELLS: f32 = 24.0;
    if many < 2 { return 0.0; }
    (0.35 * room_kept_by_each(long) * (many as f32).sqrt()).min(MOST_IT_WAITS_FOR_CELLS)
}

fn room_kept_by_each(long: f32) -> f32 { 1.2 * long + 3.0 }

impl Shoals {
    pub fn settle(g: &Ground, sea: &Sea, life: &Life, secs: f32, comes_round: bool, others: impl Fn(f32) -> Vec<Passer>) -> Self {
        let mut s = Shoals { comes_round, ..Default::default() };
        if sea.is_dry() { return s; }
        let mut rng = Rng::new(g.seed ^ 0x54A);
        let off = cells_from(|i| g.cell[i] != Cell::Water);
        let kin = kin_of(life);
        let mut places: Vec<Place> = sea.waters.iter().map(|_| Place { cells: vec![], meals: vec![] }).collect();
        for i in 0..N { if sea.water_of[i] > 0 { places[sea.water_of[i] as usize - 1].cells.push(i); } }
        for h in sea.holders.iter().filter(|h| h.host.is_none() && h.tall > 5.0) {
            let (x, y) = (h.x + 0.5 * h.tall * h.up.0, h.y + 0.5 * h.tall * h.up.1);
            let i = at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1));
            if sea.water_of[i] > 0 { places[sea.water_of[i] as usize - 1].meals.push((x, y)); }
        }
        let mut order: Vec<usize> = (0..sea.waters.len()).filter(|w| sea.waters[*w].cells >= SMALLEST_WATER_WITH_SWIMMERS_CELLS).collect();
        order.sort_by_key(|w| std::cmp::Reverse(sea.waters[*w].cells));
        let mut shoals = vec![];
        let mut start = vec![];
        for w in order {
            let water = &sea.waters[w];
            let widest = places[w].cells.iter().map(|i| off[*i]).fold(0.0, f32::max);
            let longest = (1.5 * widest).min(LONGEST_CELLS * g.zoom.powf(-0.3).clamp(0.6, 1.5));
            if longest < SHORTEST_CELLS { continue; }
            let many = (1.0 + (water.cells as f32 / 90.0).ln().max(0.0) * rng.range(0.7, 1.15)) as usize;
            for k in 0..many.max(1) {
                let size = (k as f32 + rng.unit()) / many.max(1) as f32;
                let long = SHORTEST_CELLS * (longest / SHORTEST_CELLS).powf(size);
                let line = Line::born(&kin, w, long, 1.0 - water.open.clamp(0.0, 1.0), &mut rng);
                let per_cell = if water.in_rock || water.open < 0.2 { SWIMMERS_FED_BY_A_CELL_OF_POOL } else { SWIMMERS_FED_BY_A_CELL_OF_SEA };
                let fed = (per_cell * water.cells as f32 * water.carries / long.powf(EACH_LONGER_ONE_EATS_AS_MUCH_AS_ITS_LENGTH_TO_THE) * rng.range(0.4, 1.7) + rng.unit()) as usize;
                let fed = fed.min(MOST_IN_ONE_LINE).min(MOST_SWIMMERS.saturating_sub(s.each.len()));
                let in_a_shoal = 1 + (fed as f32 * line.together * rng.range(0.3, 1.0)) as usize;
                let n = s.lines.len();
                s.lines.push(line);
                for i in 0..fed {
                    if i % in_a_shoal == 0 { let needs_clear = clear_water_a_shoal_needs(in_a_shoal.min(fed - i), long); shoals.push(Shoal { line: n, needs_clear, goal: s.goal(n, needs_clear, &places, &off, &mut rng), wait: rng.range(0.0, 4.0) }); }
                    let shoal = shoals.len() - 1;
                    let from = shoals[shoal].goal;
                    let long = long * (0.28 * (rng.unit() + rng.unit() - 1.0)).exp();
                    let (x, y) = (0..12).map(|_| (from.0 + 2.2 * long * rng.range(-2.0, 2.0), from.1 + 1.4 * long * rng.range(-2.0, 2.0))).find(|(x, y)| wet(&off, *x, *y, 0.8)).unwrap_or(from);
                    let way = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                    s.each.push(One { line: n, long, luck: rng.unit(), shoal });
                    start.push(Swimmer { x, y, vx: way * s.lines[n].easy_speed(long), vy: 0.0, curve: 0.0, strokes: 0.0 });
                }
            }
        }
        let steps = (secs / STEP_SECONDS).round().max(1.0) as usize;
        s.swim(start, shoals, steps, &places, &off, (sea, &Wind::of(g, crate::wind::ROUND_SECONDS)), others, &mut rng);
        s.join_the_ends(&off);
        s.go_round_behind(g, sea, &kin, if comes_round { secs } else { crate::wind::ROUND_SECONDS });
        s
    }

    fn go_round_behind(&mut self, g: &Ground, sea: &Sea, kin: &[Form], round: f32) {
        let mut rng = Rng::new(g.seed ^ 0x54B);
        for side in &sea.far_sides {
            let mut far = vec![];
            if let Some(water) = side.cells.first().map(|i| sea.water_of[*i] as usize - 1) { for k in 0..LINES_IN_A_LAYER_BEHIND {
                let size = (k as f32 + rng.unit()) / LINES_IN_A_LAYER_BEHIND as f32;
                let long = SHORTEST_CELLS * (LONGEST_BEHIND_CELLS * side.smaller / SHORTEST_CELLS).powf(size);
                self.lines.push(Line::born(kin, water, long, 0.0, &mut rng));
                let (line, together) = (self.lines.len() - 1, self.lines[self.lines.len() - 1].together);
                let fed = SHARE_OF_A_LAYER_BEHIND_SWIMMERS_FILL * side.cells.len() as f32 * sea.waters[water].carries / LINES_IN_A_LAYER_BEHIND as f32 / (SILHOUETTE_OVER_ITS_SQUARE * long.sq());
                let fed = ((fed * rng.range(0.5, 1.6) + rng.unit()) as usize).min(MOST_SWIMMERS_IN_A_LAYER_BEHIND.saturating_sub(far.len()));
                let in_a_shoal = 1 + (fed as f32 * together * rng.range(0.1, 0.6)) as usize;
                let (mut middle, mut ahead, mut way, mut wide) = ((0.0, 0.0), 0.0, 1.0, 1.0);
                for n in 0..fed {
                    if n % in_a_shoal == 0 {
                        let i = side.cells[(rng.unit() * side.cells.len() as f32) as usize % side.cells.len()];
                        middle = ((i % W) as f32, (i / W) as f32);
                        ahead = rng.range(0.0, TAU);
                        way = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                        wide = self.lines[line].easy_speed(long / side.smaller) * side.smaller * round / TAU;
                    }
                    let spread = 0.9 * long * (in_a_shoal as f32).sqrt();
                    let off = |rng: &mut Rng| rng.unit() + rng.unit() - 1.0;
                    let at = if in_a_shoal > 1 { (middle.0 + spread * off(&mut rng), middle.1 + 0.6 * spread * off(&mut rng)) } else { middle };
                    let one = One { line, long: long * (0.25 * off(&mut rng)).exp(), luck: rng.unit(), shoal: 0 };
                    far.push(Far { one, middle: at, wide: wide * rng.range(0.9, 1.1), ahead: ahead + 0.25 * off(&mut rng), way });
                }
            } }
            self.far.push(far);
        }
    }

    fn goal(&self, line: usize, needs_clear: f32, places: &[Place], off: &[f32], rng: &mut Rng) -> (f32, f32) {
        let l = &self.lines[line];
        let p = &places[l.water];
        if !p.meals.is_empty() && rng.unit() < 0.35 + 0.6 * l.eats_growth {
            let (x, y) = p.meals[(rng.unit() * p.meals.len() as f32) as usize % p.meals.len()];
            if wet(off, x, y, (0.3 * l.long).min(6.0).max(needs_clear)) { return (x, y); }
        }
        let i = (0..24).map(|_| p.cells[(rng.unit() * p.cells.len() as f32) as usize % p.cells.len()]).max_by(|a, b| { let clear = |i: usize| off[i].min((0.5 * l.long).max(needs_clear)); clear(*a).total_cmp(&clear(*b)) }).expect("a water has cells");
        ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5)
    }

    fn swim(&mut self, mut now: Vec<Swimmer>, mut shoals: Vec<Shoal>, steps: usize, places: &[Place], off: &[f32], (sea, wind): (&Sea, &Wind), others: impl Fn(f32) -> Vec<Passer>, rng: &mut Rng) {
        let mut stems = vec![0.0f32; N];
        for h in sea.holders.iter().filter(|h| h.host.is_none() && h.tall > 12.0) { for d in 0..(0.8 * h.tall) as usize {
            let (x, y) = (h.x + d as f32 * h.up.0, h.y + d as f32 * h.up.1);
            if x > 0.0 && y > 0.0 && x < W as f32 && y < H as f32 { stems[at(x as usize, y as usize)] += 1.0; }
        } }
        let stems = crate::history::blur(&stems, W, H, 5);
        let last = STEPS_BEFORE_START + steps + if self.comes_round { 0 } else { STEPS_KEPT_AFTER_THE_END };
        let mut passing = vec![];
        let mut marks: Vec<Landmark> = vec![];
        for k in 0..=last {
            let sec = (k as f32 - STEPS_BEFORE_START as f32) * STEP_SECONDS;
            let seconds_left = if self.comes_round && k > STEPS_BEFORE_START { Some((last - k + 1) as f32 * STEP_SECONDS) } else { None };
            if k % STEPS_BETWEEN_LOOKS_AT_OTHERS == 0 { passing = others(sec.max(0.0)); }
            for shoal in &mut shoals {
                shoal.wait -= STEP_SECONDS;
                if shoal.wait < 0.0 { shoal.goal = self.goal(shoal.line, shoal.needs_clear, places, off, rng); shoal.wait = rng.range(2.0, 6.0) * self.lines[shoal.line].long.powf(0.2); }
            }
            let was = now.clone();
            if seconds_left.is_some() && (marks.is_empty() || k % STEPS_BETWEEN_LOOKS_AT_OTHERS == 0) { marks = was.iter().enumerate().map(|(n, p)| earliest_in_sight(&self.frames, n, p, off)).collect(); }
            let mut lively = vec![(0.0f32, 0.0f32); shoals.len()];
            for (p, one) in was.iter().zip(&self.each) { let l = &mut lively[one.shoal]; *l = (l.0 + livelier_where_the_swell_reaches(sea, wind, (p.x, p.y)), l.1 + 1.0); }
            for (n, p) in now.iter_mut().enumerate() {
                let home = seconds_left.map(|left| (self.frames[0][n], left));
                let (one, line) = (self.each[n], &self.lines[self.each[n].line]);
                let easy = line.easy_speed(one.long) * (0.8 + 0.4 * one.luck) * lively[one.shoal].0 / lively[one.shoal].1.max(1.0);
                let near = room_kept_by_each(one.long);
                let (mut away, mut with, mut middle, mut kin) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32), (0.0f32, 0.0f32), 0.0f32);
                let mut flees = 0.0f32;
                for (o, q) in was.iter().enumerate() {
                    let other = self.each[o];
                    if o == n || (other.shoal != one.shoal && other.long < HUNTER_OVER_PREY * one.long) { continue; }
                    let (dx, dy) = (p.x - q.x, p.y - q.y);
                    let d = dx.hypot(dy).max(0.05);
                    if other.shoal == one.shoal {
                        if d > 5.0 * near { continue; }
                        if d < near { let k = 1.0 - d / near; away.0 += 1.8 * k * dx / d; away.1 += 1.8 * k * dy / d; }
                        with.0 += q.vx; with.1 += q.vy; middle.0 += q.x; middle.1 += q.y; kin += 1.0;
                    } else if d < 0.9 * other.long + 6.0 {
                        let k = 1.0 - d / (0.9 * other.long + 6.0);
                        flees = flees.max(k);
                        away.0 += 4.0 * k * dx / d; away.1 += 4.0 * k * dy / d;
                    }
                }
                for q in &passing {
                    let (dx, dy) = (p.x - q.x, p.y - q.y);
                    let (d, reach) = (dx.hypot(dy).max(0.05), 3.0 * q.half_wide + 8.0);
                    if d < reach && q.half_wide > 0.2 * one.long { let k = 1.0 - d / reach; flees = flees.max(k); away.0 += 4.0 * k * dx / d; away.1 += 4.0 * k * dy / d; }
                }
                let way_home = home.and_then(|(start, left)| way_home(p, &start, marks[n], off, one.long, easy, left));
                if way_home.is_some() { away = (away.0 * AFRAID_ON_THE_WAY_HOME, away.1 * AFRAID_ON_THE_WAY_HOME); }
                let goal = way_home.as_ref().map_or(shoals[one.shoal].goal, |w| w.toward);
                let (gx, gy) = (goal.0 - p.x, goal.1 - p.y);
                let l = gx.hypot(gy).max(1.0);
                let pull = (l / (2.0 * one.long + 8.0)).min(1.0);
                let drawn = if way_home.is_some() { DRAWN_HOME_OVER_DRAWN_TO_FOOD } else { 1.0 };
                let mut want = (0.75 * drawn * pull * gx / l + away.0, 0.75 * drawn * pull * gy / l + away.1);
                if kin > 0.0 {
                    let v = with.0.hypot(with.1).max(1e-3);
                    let (mx, my) = (middle.0 / kin - p.x, middle.1 / kin - p.y);
                    let m = mx.hypot(my).max(1.0);
                    let keeps_together = line.together * (1.0 - flees).max(0.0).sq() / drawn;
                    want = (want.0 + keeps_together * (0.8 * with.0 / v + 0.5 * mx / m), want.1 + keeps_together * (0.8 * with.1 / v + 0.5 * my / m));
                }
                let i = at((p.x.max(0.0) as usize).min(W - 1), (p.y.max(0.0) as usize).min(H - 1));
                let margin = 0.45 * one.long + 2.5;
                if off[i] < margin { let (a, b) = slope(off, p.x, p.y); let k = 3.0 * (1.0 - off[i] / margin); want = (want.0 + k * a, want.1 + k * b); }
                if one.long > LONGEST_THAT_SLIPS_BETWEEN_STEMS_CELLS && stems[i] > 0.02 { let (a, b) = slope(&stems, p.x, p.y); let k = (9.0 * stems[i]).min(0.9); want = (want.0 - k * a, want.1 - k * b); }
                let (vx, vy) = (p.vx, p.vy);
                let v = vx.hypot(vy).max(1e-3);
                want = (want.0 + 0.5 * vx / v + 0.35 * rng.range(-1.0, 1.0), want.1 + 0.35 * rng.range(-1.0, 1.0));
                let w = want.0.hypot(want.1).max(1e-3);
                let jet = 1.0 + line.jets * 0.8 * (TAU * (p.strokes + one.luck)).sin();
                let hurry = way_home.as_ref().map_or(1.0, |w| w.hurry);
                let speed = easy * hurry * (0.55 + 0.45 * w.min(1.6)) * (1.0 + (FASTEST_FLEES - 1.0) * flees) * jet;
                let quick = (0.13 * one.long.powf(-0.35) * (1.0 + 2.0 * flees)).min(0.4);
                let going = v + (speed - v) * quick;
                let most = (going / line.easy_turn(one.long) * STEP_SECONDS * (1.0 + 1.5 * flees)).min(MOST_TURNED_IN_A_STEP);
                let heading = vy.atan2(vx) + turned_toward((vx, vy), (want.0, LEVEL_SWIMMING * want.1), one.luck).clamp(-most, most);
                (p.vx, p.vy) = (going * heading.cos(), going * heading.sin());
                p.strokes += line.strokes_per_second(one.long, p.vx.hypot(p.vy)) * STEP_SECONDS;
                let turned = (vx * p.vy - vy * p.vx) / (v * p.vx.hypot(p.vy).max(1e-3));
                p.curve += (turned / STEP_SECONDS * one.long / easy.max(1.0) - p.curve) * 0.15;
                p.curve = p.curve.clamp(-0.9, 0.9);
                let (x, y) = (p.x + p.vx * STEP_SECONDS, p.y + p.vy * STEP_SECONDS);
                let room = (0.12 * one.long).min(4.0);
                if wet(off, x, y, room) || (wet(off, x, y, 0.5) && off[at(x as usize, y as usize)] > off[i]) { (p.x, p.y) = (x, y); } else {
                    let heading = p.vy.atan2(p.vx) + turned_toward((p.vx, p.vy), slope(off, p.x, p.y), one.luck).clamp(-MOST_TURNED_IN_A_STEP, MOST_TURNED_IN_A_STEP);
                    (p.vx, p.vy) = (0.5 * easy * heading.cos(), 0.5 * easy * heading.sin());
                }
            }
            if k >= STEPS_BEFORE_START { self.frames.push(now.clone()); }
        }
    }

    fn join_the_ends(&mut self, off: &[f32]) {
        let (many, comes_round) = (self.frames.len().saturating_sub(1), self.comes_round);
        self.ways.clear();
        if many < 2 * STEPS_LOOKED_EACH_WAY { return; }
        for (n, one) in self.each.iter().enumerate() {
            let mut at: Vec<(f32, f32)> = self.frames.iter().map(|f| (f[n].x, f[n].y)).collect();
            if comes_round {
                let line = &self.lines[one.line];
                let in_water = |p: (f32, f32)| wet(off, p.0, p.1, 0.5);
                at = bent_home(&at, MOST_BENT_OVER_ITS_WAY, in_water).or_else(|| round_and_round(&at, 1.5 * one.long + 6.0, 0.5 * line.easy_turn(one.long), in_water)).unwrap_or_else(|| {
                    let turn = 2.0 * line.easy_turn(one.long);
                    let slows = steps_to_turn(std::f32::consts::FRAC_PI_2 * turn / line.easy_speed(one.long) / STEP_SECONDS, many);
                    let plain = there_and_back(many, slows).into_iter().enumerate().map(|(k, step)| {
                        let (n, t) = (step as usize, step.fract());
                        let next = at[(n + 1).min(many)];
                        let (x, y) = (at[n].0 + (next.0 - at[n].0) * t, at[n].1 + (next.1 - at[n].1) * t);
                        (x, y, turn * beside_its_own_way(k, many, slows))
                    }).collect::<Vec<_>>();
                    let beside = |side: f32| -> Vec<(f32, f32)> { plain.iter().map(|(x, y, a)| back_into_the_water(off, (*x, y + side * a), (*x, *y))).collect() };
                    let kept = |way: &[(f32, f32)]| way.iter().zip(&plain).map(|(w, p)| (w.1 - p.1).abs()).sum::<f32>();
                    let (up, down) = (beside(-1.0), beside(1.0));
                    if kept(&up) >= kept(&down) { up } else { down }
                });
                at.truncate(many);
            }
            let long = at.len() as isize;
            let nearby = |k: usize, d: isize| { let k = k as isize + d; if comes_round { k.rem_euclid(long) as usize } else { k.clamp(0, long - 1) as usize } };
            let reach = STEPS_LOOKED_EACH_WAY as isize;
            let share = 1.0 / (2 * reach + 1) as f32;
            let eased: Vec<(f32, f32)> = (0..at.len()).map(|k| {
                let middle = (-reach..=reach).map(|d| at[nearby(k, d)]).fold((0.0, 0.0), |s, p| (s.0 + share * p.0, s.1 + share * p.1));
                back_into_the_water(off, middle, at[k])
            }).collect();
            self.ways.push(Way::new(eased.iter().copied().chain(eased.first().copied().filter(|_| comes_round)).collect(), comes_round));
            let mut strokes = 0.0;
            let mut heading = (self.frames[0][n].vx, self.frames[0][n].vy);
            for k in 0..eased.len() {
                let (a, b) = (eased[nearby(k, -1)], eased[nearby(k, 1)]);
                let (vx, vy) = ((b.0 - a.0) / (2.0 * STEP_SECONDS), (b.1 - a.1) / (2.0 * STEP_SECONDS));
                let speed = vx.hypot(vy);
                if speed > SLOWEST_THAT_HAS_A_HEADING_CELLS_A_SECOND { heading = (vx, vy); }
                let s = &mut self.frames[k][n];
                (s.x, s.y, s.vx, s.vy, s.strokes) = (eased[k].0, eased[k].1, heading.0, heading.1, strokes);
                strokes += self.lines[one.line].strokes_per_second(one.long, speed) * STEP_SECONDS;
            }
            if comes_round {
                let whole = strokes.round() / strokes.max(1e-6);
                for frame in &mut self.frames { frame[n].strokes *= whole; }
                let mut end = self.frames[0][n];
                end.strokes = strokes.round();
                self.frames[many][n] = end;
            }
        }
    }

    pub fn lies(&self, n: usize, sec: f32) -> Option<(&Way, f32)> {
        self.ways.get(n).map(|way| (way, way.run_at(sec / STEP_SECONDS)))
    }

    pub fn at(&self, sec: f32) -> Vec<Swimmer> {
        if self.each.is_empty() { return vec![]; }
        let step = (sec / STEP_SECONDS).clamp(0.0, self.frames.len() as f32 - 1.01);
        let (k, t) = (step as usize, step.fract());
        self.frames[k].iter().zip(&self.frames[k + 1]).map(|(a, b)| between(a, b, t)).collect()
    }

    pub fn passers(&self, sec: f32) -> Vec<Passer> {
        const PLACES_ALONG_A_LONG_BODY: usize = 4;
        const LONG_ENOUGH_TO_PUSH_ALL_ALONG_CELLS: f32 = 9.0;
        self.at(sec).iter().zip(&self.each).flat_map(|(s, one)| {
            let half_wide = 0.5 * one.long * self.lines[one.line].deep_over_long + 0.15;
            let v = s.vx.hypot(s.vy).max(1e-3);
            let places = if one.long > LONG_ENOUGH_TO_PUSH_ALL_ALONG_CELLS { PLACES_ALONG_A_LONG_BODY } else { 1 };
            (0..places).map(move |k| { let back = one.long * (k as f32 / places as f32 - if places > 1 { 0.4 } else { 0.0 }); Passer { x: s.x - back * s.vx / v, y: s.y - back * s.vy / v, vx: s.vx, vy: s.vy, half_wide } }).collect::<Vec<_>>()
        }).collect()
    }

    pub fn movers(&self, sec: f32) -> Vec<Mover> {
        self.at(sec).iter().zip(&self.each).flat_map(|(s, one)| {
            const THINNEST_AT_NOSE_AND_TAIL: f32 = 0.25;
            let half_deep = 0.5 * one.long * self.lines[one.line].deep_over_long + 0.15;
            let v = s.vx.hypot(s.vy).max(1e-3);
            let places = (0.8 * one.long / half_deep).ceil().max(1.0) as usize;
            (0..=places).map(move |k| {
                let share = k as f32 / places as f32;
                let back = one.long * (share - 0.4);
                let half_wide = half_deep * (4.0 * share * (1.0 - share)).max(THINNEST_AT_NOSE_AND_TAIL);
                Mover { x: s.x - back * s.vx / v, y: s.y - back * s.vy / v, vx: s.vx, vy: s.vy, half_wide, half_wide_of_the_whole: (0.25 * one.long * half_deep * half_deep).cbrt() }
            }).collect::<Vec<_>>()
        }).collect()
    }

    pub fn in_rock(&self, sea: &Sea, one: &One) -> bool { sea.waters[self.lines[one.line].water].in_rock }

    pub fn tell(&self) -> String {
        let mut each = vec![0; self.lines.len()];
        for o in &self.each { each[o.line] += 1; }
        format!("{:?} swim behind, {} swim in {} lines: {}", self.far.iter().map(Vec::len).collect::<Vec<_>>(), self.each.len(), each.iter().filter(|n| **n > 0).count(), self.lines.iter().zip(&each).filter(|(_, n)| **n > 0).map(|(l, n)| format!("{n} of {:.1}", l.long)).collect::<Vec<_>>().join(", "))
    }
}

fn wet(off: &[f32], x: f32, y: f32, room: f32) -> bool { x > 2.0 && y > 2.0 && x < W as f32 - 2.0 && y < H as f32 - 2.0 && off[at(x as usize, y as usize)] > room }

fn between(a: &Swimmer, b: &Swimmer, t: f32) -> Swimmer {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Swimmer { x: m(a.x, b.x), y: m(a.y, b.y), vx: m(a.vx, b.vx), vy: m(a.vy, b.vy), curve: m(a.curve, b.curve), strokes: m(a.strokes, b.strokes) }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn sea_world(seed: u64) -> (Ground, Sea, Life) {
        let g = crate::tests::plain_ground(seed).clone();
        let (sea, life) = (Sea::settle(&g), Life::seed(&g, seed, 40));
        (g, sea, life)
    }

    pub fn a_world_with_a_wide_sea() -> &'static (Ground, Sea, Life) {
        static WIDE: std::sync::OnceLock<(Ground, Sea, Life)> = std::sync::OnceLock::new();
        WIDE.get_or_init(find_a_world_with_a_wide_sea)
    }

    fn find_a_world_with_a_wide_sea() -> (Ground, Sea, Life) {
        const WORLDS_WITH_OPEN_WATER: [u64; 6] = [215, 182, 198, 197, 195, 236];
        const ENOUGH_SWIMMERS: usize = 60;
        WORLDS_WITH_OPEN_WATER.into_iter().map(sea_world).find(|(g, sea, life)| Shoals::settle(g, sea, life, 1.0, false, |_| vec![]).each.len() >= ENOUGH_SWIMMERS).expect("a world with a wide sea")
    }

    #[test]
    fn swimmers_stay_in_their_own_water_and_come_round() {
        let (g, sea, life) = a_world_with_a_wide_sea();
        let s = Shoals::settle(g, sea, life, 4.0, true, |_| vec![]);
        assert!(s.each.len() > 20, "{}", s.tell());
        for frame in &s.frames { for (p, one) in frame.iter().zip(&s.each) {
            assert_eq!(sea.water_of[at(p.x as usize, p.y as usize)] as usize, s.lines[one.line].water + 1, "{} cells long at {},{}", one.long, p.x, p.y);
        } }
        for (a, b) in s.at(0.0).iter().zip(&s.at(4.0)) { assert!((a.x - b.x).hypot(a.y - b.y) < 0.5); }
    }

    #[test]
    fn swimmers_swim_home_and_are_never_dragged_there() {
        const SECS: f32 = 8.0;
        const LOOKS_A_SECOND: usize = 15;
        let (g, sea, life) = a_world_with_a_wide_sea();
        let s = Shoals::settle(g, sea, life, SECS, true, |_| vec![]);
        let looks: Vec<Vec<Swimmer>> = (0..=SECS as usize * LOOKS_A_SECOND).map(|k| s.at(k as f32 / LOOKS_A_SECOND as f32)).collect();
        let went = |n: usize, from: usize, to: usize| (from * LOOKS_A_SECOND..to * LOOKS_A_SECOND).map(|k| (looks[k + 1][n].x - looks[k][n].x).hypot(looks[k + 1][n].y - looks[k][n].y)).sum::<f32>() / (to - from) as f32;
        let against = |n: usize| looks.windows(2).filter(|l| { let (a, b) = (&l[0][n], &l[1][n]); (b.x - a.x) * (a.vx + b.vx) + (b.y - a.y) * (a.vy + b.vy) < -0.02 }).count();
        let backwards: usize = (0..s.each.len()).map(against).sum();
        assert!(backwards * 500 < s.each.len() * looks.len(), "{backwards} steps backwards");
        let mut faster: Vec<f32> = (0..s.each.len()).map(|n| went(n, 6, 8) / went(n, 0, 6).max(0.5)).collect();
        faster.sort_by(f32::total_cmp);
        let (half, tenth) = (faster[faster.len() / 2], faster[faster.len() * 9 / 10]);
        assert!(half < 1.25 && tenth < 1.8, "half go home {half} times as fast, a tenth over {tenth}");
    }

    #[test]
    fn a_shoal_parts_round_a_large_body() {
        let (g, sea, life) = a_world_with_a_wide_sea();
        let alone = Shoals::settle(g, sea, life, 3.0, false, |_| vec![]);
        let crowd = alone.at(1.5);
        let small: Vec<usize> = (0..crowd.len()).filter(|n| alone.each[*n].long < 5.0).collect();
        let near = |a: &Swimmer, (x, y): (f32, f32)| (a.x - x).hypot(a.y - y) < 14.0;
        let middle = small.iter().map(|n| (crowd[*n].x, crowd[*n].y)).max_by_key(|c| small.iter().filter(|n| near(&crowd[**n], *c)).count()).expect("small swimmers");
        let parted = Shoals::settle(g, sea, life, 3.0, false, move |_| vec![Passer { x: middle.0, y: middle.1, vx: 0.0, vy: 0.0, half_wide: 8.0 }]);
        let close = |s: &Shoals| { let c = s.at(1.5); small.iter().filter(|n| near(&c[**n], middle)).count() };
        assert!(close(&parted) * 2 <= close(&alone), "{} near it, {} without it", close(&parted), close(&alone));
    }

    #[test]
    fn shoals_behind_swim_and_come_round() {
        let (g, sea, life) = a_world_with_a_wide_sea();
        let s = Shoals::settle(g, sea, life, 1.0, false, |_| vec![]);
        assert!(s.far.len() == sea.far_sides.len() && s.far.iter().all(|layer| layer.len() > 20), "{}", s.tell());
        let round = crate::wind::ROUND_SECONDS;
        for f in s.far.iter().flatten() {
            let [a, b, later] = [0.0, round, 1.0].map(|sec| f.at(&s.lines[f.one.line], sec, round));
            assert!((a.x - b.x).hypot(a.y - b.y) < 0.1 && (a.x - later.x).hypot(a.y - later.y) > 0.01);
        }
    }

    #[test]
    fn a_large_shoal_heads_for_water_with_room_for_it() {
        let (g, sea, life) = a_world_with_a_wide_sea();
        let s = Shoals::settle(g, sea, life, 1.0, false, |_| vec![]);
        let off = cells_from(|i| g.cell[i] != Cell::Water);
        let mut shoals = std::collections::BTreeMap::<usize, Vec<usize>>::new();
        for (n, one) in s.each.iter().enumerate() { shoals.entry(one.shoal).or_default().push(n); }
        let large: Vec<&Vec<usize>> = shoals.values().filter(|all| all.len() >= 60).collect();
        assert!(!large.is_empty(), "{}", s.tell());
        let now = s.at(0.5);
        for all in large {
            let mut clear: Vec<f32> = all.iter().map(|n| off[at(now[*n].x as usize, now[*n].y as usize)]).collect();
            clear.sort_by(f32::total_cmp);
            assert!(clear[all.len() / 2] > 5.0, "half of {} swimmers have only {} cells of clear water", all.len(), clear[all.len() / 2]);
        }
    }

    #[test]
    fn a_slender_body_swims_quicker_than_a_deep_one_of_its_length() {
        let (_, _, life) = a_world_with_a_wide_sea();
        let line = Line::born(&kin_of(life), 0, 10.0, 0.0, &mut Rng::new(5));
        let speed = |deep_over_long: f32| Line { deep_over_long, ..line.clone() }.easy_speed(10.0);
        assert!(speed(0.08) > 1.5 * speed(0.5));
    }

    #[test]
    fn tails_beat_by_the_distance_swum_and_a_whole_number_of_times_in_a_round() {
        let (g, sea, life) = a_world_with_a_wide_sea();
        let s = Shoals::settle(g, sea, life, 4.0, true, |_| vec![]);
        let end = s.at(4.0);
        assert!(end.iter().all(|p| (p.strokes - p.strokes.round()).abs() < 0.02));
        assert!(s.at(0.0).iter().all(|p| p.strokes.abs() < 1e-3) && end.iter().filter(|p| p.strokes > 0.5).count() * 2 > end.len());
    }

    #[test]
    fn the_small_are_many_and_the_large_are_few() {
        let (g, sea, life) = a_world_with_a_wide_sea();
        let s = Shoals::settle(g, sea, life, 1.0, false, |_| vec![]);
        let (small, large) = (s.each.iter().filter(|o| o.long < 6.0).count(), s.each.iter().filter(|o| o.long > 18.0).count());
        assert!(small > 5 * large, "{small} small, {large} large");
    }
}
