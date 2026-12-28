//! Bodies. No plant type and no animal type: a body is a net of nodes that takes in, carries, stores,
//! holds itself up, sheds and moves. Only the four numbers in `Traits` differ at birth.
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::growth::Habit;
use crate::law::{adapt, Rates};
use crate::law::Powers;
use crate::organ::{settle, Inside};
use crate::rng::{hash, noise, Rng};
use crate::hunt::Chase;
use crate::warmth::{Year, DORMANT_UPKEEP};
use crate::shed::where_wear_lands;
use crate::stand::{in_the_open, lives_on_light, where_a_seed_lands, young_round, Standing};
use crate::walk::{Lay, Walk, LIMB_PARTS};

/// Each 0..1. No code asks what kind of thing a body is; it only reads these.
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    /// 0 soft, recoverable, holds a surface; 1 stiff, stands clear, never recovered.
    pub stiff: f32,
    /// How far a limb runs before it forks.
    pub reach: f32,
    /// How much of its intake it keeps, as swollen tissue.
    pub hoard: f32,
    /// 0 lives on light, 1 on dead and living matter.
    pub taste: f32,
    /// How big it gets before it puts everything into young.
    pub size: f32,
    pub warm: f32,
    pub range: f32,
    pub form: Form,
    pub habit: Habit,
}

/// Habits of growth a line keeps, each 0..1. They say how it grows, never what it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Form {
    /// How far it follows its own habit over what pulls at it. The habits below count for nothing at 0.
    pub will: f32,
    /// Turn per step: 0.5 straight, the ends wind one way or the other.
    pub coil: f32,
    /// 0 hangs, 1 climbs.
    pub lift: f32,
    /// Angle a side shoot leaves at.
    pub spread: f32,
    /// One wide surface against many small ones, how it gathers at the tips, how deep its edge is cut, where it is widest.
    pub blade: f32, pub tuft: f32, pub cut: f32, pub tip: f32,
    /// Swelling that comes round again along a limb.
    pub beat: f32,
    pub hue: f32,
    /// Light it makes of its own, past the middle; it pays only where there is no other.
    pub glow: f32,
}

impl Form {
    pub fn born(rng: &mut Rng) -> Self {
        let mut u = || rng.unit();
        Form { will: u().sqrt(), coil: u(), lift: u(), spread: u(), blade: u(), tuft: u(), cut: u(), tip: u(), beat: u(), hue: u(), glow: u() }
    }
}

const DRAWS_PER_LATER_FOUNDER: usize = 32;
const FEWEST_LINES: f32 = 14.0;
const LINES_ADDED_BY_THE_VASTEST_LAND: f32 = 10.0;
const LINES_ADDED_BY_CHANCE: f32 = 6.0;
const HABITATS: usize = 6;
const PROVINCE_CELLS: f32 = 210.0;
const MOST_BODIES: usize = 700;
const DRAWS_FOR_THE_RAREST: usize = 400;
const LEAST_HALL_HALF_WIDTH_CELLS: usize = 26;

/// The few lines a world starts from. All its life is kin to one of them, so two worlds share no crowd.
fn founders(seed: u64, vast: f32, year: Option<&Year>) -> Vec<(Traits, f32)> {
    let mut rng = Rng::new(seed ^ 0xF0DE);
    let n = (FEWEST_LINES + LINES_ADDED_BY_THE_VASTEST_LAND * vast + LINES_ADDED_BY_CHANCE * rng.unit()) as usize;
    let first = fitted_to_role(0, Traits::born(&mut rng));
    let mut lines = vec![(first, commonness(&first, &mut rng))];
    for role in 1..n {
        let line = (0..DRAWS_PER_LATER_FOUNDER)
            .map(|_| fitted_to_role(role, Traits::born(&mut rng)))
            .map(|t| (nearest_kin(&t, &lines), t))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("at least one draw").1;
        lines.push((line, commonness(&line, &mut rng)));
    }
    if let Some(year) = year { for (k, (t, _)) in lines.iter_mut().enumerate() { t.suited_to(year.season_for(k, &mut rng)); } }
    lines
}

fn fitted_to_role(role: usize, mut t: Traits) -> Traits {
    // One line must be able to live on light and one on what that line drops, or nothing follows.
    if role == 0 { t.taste *= 0.35; t.stiff = 0.55 + 0.45 * t.stiff; t.size = 0.80 + 0.20 * t.size; }
    if role == 1 { t.taste = 0.65 + 0.35 * t.taste; t.form.glow = 0.62 + 0.38 * t.form.glow; }
    // And one that lives in what the tall ones let through.
    if role == 2 { t.taste *= 0.4; t.stiff = 0.35 + 0.4 * t.stiff; t.size *= 0.16; t.reach *= 0.5; }
    if role == 3 { t.taste *= 0.35; t.stiff = 0.45 + 0.45 * t.stiff; t.size = 0.65 + 0.25 * t.size; }
    if role == 4 || role == 5 { t.taste = 0.70 + 0.30 * t.taste; t.stiff *= 0.5; }
    if role > 3 { t.size = ((role * 5 % 7) as f32 + t.size) / 7.0; }
    t
}

pub fn shut_in(g: &Ground) -> Vec<bool> {
    let (mut shut, mut seen) = (vec![false; N], vec![false; N]);
    for first in 0..N {
        if seen[first] || !g.open(first) { continue; }
        let (mut hollow, mut next, mut goes_on) = (vec![first], 0, false);
        seen[first] = true;
        while next < hollow.len() {
            let i = hollow[next];
            next += 1;
            let (x, y) = (i % W, i / W);
            goes_on |= !g.under[i] || x == 0 || x == W - 1 || y == 0 || y == H - 1;
            let near = [(x > 0).then(|| i - 1), (x + 1 < W).then(|| i + 1), (y > 0).then(|| i - W), (y + 1 < H).then(|| i + W)];
            for n in near.into_iter().flatten() { if !seen[n] && g.open(n) { seen[n] = true; hollow.push(n); } }
        }
        if !goes_on { for i in hollow { shut[i] = true; } }
    }
    shut
}

fn vastness(zoom: f32) -> f32 { (-(zoom / 1.2).ln() / 2.8).clamp(0.0, 1.0) }

fn habitat(g: &Ground, i: usize) -> usize {
    if g.cell[i - W] == Cell::Water { return 2; }
    if g.under[i - W] && g.open(i - W) { return 3; }
    if g.under[i + W] && g.open(i + W) { return 4; }
    if !g.open(i - W) { return 5; }
    usize::from(g.light[i - W] < 0.25)
}

fn at_home(seed: u64, line: usize, habitat: usize, x: f32) -> f32 {
    let own = (line + (hash(seed ^ 0x40D, 0, 0) * HABITATS as f32) as usize) % HABITATS;
    let suits = |h: usize| if h == own { 1.0 } else { 0.92 * hash(seed ^ 0x40E, line as i64, h as i64) };
    let province = noise(seed ^ 0x40F ^ (line as u64) << 9, x / PROVINCE_CELLS, line as f32 * 7.3);
    (0.04 + suits(habitat).cube().sq()) * (0.10 + (1.8 * province).cube())
}

fn rarest(lines: &[(Traits, f32)], rng: &mut Rng) -> Traits {
    let draws = (0..DRAWS_FOR_THE_RAREST).map(|_| Traits::born(rng)).map(|t| (nearest_kin(&t, lines), t));
    let mut t = draws.max_by(|a, b| a.0.total_cmp(&b.0)).expect("at least one draw").1;
    (t.size, t.taste, t.hoard) = (0.85 + 0.15 * t.size, 0.75 + 0.25 * t.taste, 0.6 + 0.4 * t.hoard);
    t.form.glow = 0.85 + 0.15 * t.form.glow;
    t.form.will = 0.8 + 0.2 * t.form.will;
    t
}

fn middle_of_the_largest_hall(g: &Ground) -> Option<(f32, f32)> {
    let hollow: Vec<f32> = (0..N).map(|i| f32::from(g.under[i] && g.open(i))).collect();
    let room = crate::history::blur(&hollow, W, H, LEAST_HALL_HALF_WIDTH_CELLS);
    let widest = crate::history::blur(&room, W, H, 2 * LEAST_HALL_HALF_WIDTH_CELLS);
    let i = (0..N).filter(|i| room[*i] > 0.97).max_by(|a, b| widest[*a].total_cmp(&widest[*b]))?;
    let floor = (i / W..H - 6).find(|y| g.solid(at(i % W, *y)))?;
    Some(((i % W) as f32 + 0.5, floor as f32 + 0.5))
}

fn tall_light_lines(lines: &[(Traits, f32)]) -> Vec<usize> {
    (0..lines.len()).filter(|i| { let t = &lines[*i].0; t.size > 0.6 && t.taste < 0.4 && t.stiff > 0.4 }).collect()
}

fn commonness(t: &Traits, rng: &mut Rng) -> f32 {
    // The smaller a thing is, the more of them there are.
    (0.3 + 0.7 * rng.unit()) * (1.30 - t.size) * 1.3
}

fn nearest_kin(t: &Traits, lines: &[(Traits, f32)]) -> f32 {
    lines.iter().map(|(other, _)| t.unlikeness(other)).fold(f32::INFINITY, f32::min)
}

const SAG_OF_A_SINKING_HABIT: f32 = 0.35;
const MIDDLE_STEP_CELLS: f32 = 2.6;

impl Traits {
    fn outline(&self) -> [f32; 9] {
        let f = &self.form;
        let shown = |habit: f32| 0.5 + (habit - 0.5) * f.will;
        [self.stiff, self.reach, self.hoard, shown(f.coil), shown(f.lift), shown(f.spread), shown(f.blade), shown(f.tuft), shown(f.beat)]
    }
    pub fn unlikeness(&self, other: &Self) -> f32 {
        self.outline().iter().zip(other.outline()).map(|(a, b)| (a - b).sq()).sum::<f32>().sqrt()
    }
    fn born(rng: &mut Rng) -> Self { Traits { stiff: rng.unit(), reach: rng.unit(), hoard: rng.unit(), taste: rng.unit(), size: rng.unit().sqrt() * rng.unit(), warm: rng.unit(), range: rng.unit(), form: Form::born(rng), habit: Habit::default() }.with_a_habit_of_its_own() }
    fn with_a_habit_of_its_own(self) -> Self { Traits { habit: Habit::born(&mut Rng::new(self.form.hue.to_bits() as u64)), ..self } }
    fn child(self, rng: &mut Rng, drift: f32) -> Self {
        let mut d = |v: f32| (v + rng.range(-1.0, 1.0) * drift).clamp(0.0, 1.0);
        let (stiff, reach, hoard, taste, size, f) = (d(self.stiff), d(self.reach), d(self.hoard), d(self.taste), d(self.size), self.form);
        let (warm, range) = (d(self.warm), d(self.range));
        let form = Form { will: d(f.will), coil: d(f.coil), lift: d(f.lift), spread: d(f.spread), blade: d(f.blade), tuft: d(f.tuft), cut: d(f.cut), tip: d(f.tip), beat: d(f.beat), hue: d(f.hue), glow: d(f.glow) };
        Traits { stiff, reach, hoard, taste, size, warm, range, form, habit: self.habit }
    }
}

#[derive(Clone)]
pub struct Node {
    pub x: f32, pub y: f32,
    pub link: Vec<u32>,
    pub k: f32, pub flux: f32, pub r: f32,
    pub dir: (f32, f32),
    /// Length of tissue since the last cell that touches ground.
    pub run: f32,
    /// Length of limb behind this node.
    pub way: f32,
    pub light: f32, pub water: f32, pub dead: f32,
    /// Exchange surface this node has opened.
    pub fringe: f32,
    /// Store held here.
    pub fat: f32,
    pub debt: f32, pub age: f32, pub alive: bool, pub air: bool,
    pub inner: Inside,
    /// How large it is built here: every length at this node goes by it. Roots and side shoots are built smaller.
    pub s: f32,
    pub limb: bool, pub far: bool,
    pub back: f32, pub belly: f32,
    pub up: (f32, f32),
    pub grew: Option<Rest>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rest { pub x: f32, pub y: f32, pub r: f32, pub mirrored: bool }

impl Node {
    pub fn new(x: f32, y: f32, link: Vec<u32>, dir: (f32, f32), run: f32, air: bool, s: f32) -> Self {
        Node { x, y, link, way: 0.0, k: 0.05, flux: 0.0, r: 0.5 * s, dir, run, light: 0.0, water: 0.0, dead: 0.0, fringe: 0.0, fat: 0.0, debt: 0.0, age: 0.0, alive: true, air, inner: Inside::default(), s, limb: false, far: false, back: 1.0, belly: 1.0, up: (0.0, -1.0), grew: None }
    }

    pub fn rest(&self) -> Rest { self.grew.unwrap_or(Rest { x: self.x, y: self.y, r: self.r, mirrored: false }) }
}

#[derive(Clone)]
pub struct Body {
    pub ticks: u32,
    /// Size at the stem, `Node::s` at its largest. What is carried and held is counted in units of it.
    pub s: f32,
    pub n: Vec<Node>,
    pub hub: u32,
    pub t: Traits,
    pub store: f32,
    pub born: (f32, f32),
    pub alive: bool,
    pub price: [f32; 3],
    pub path: Vec<(f32, f32)>,
    pub count: usize,
    pub intake: [f32; 3],
    /// Generations since the first seeding.
    pub line: u32,
    /// What the ground it started in is mixed from, and that mix's colour: it is built of this.
    pub mix: [f32; 9],
    pub tone: [f32; 3],
    pub loose: f32,
    pub walk: Option<Box<Walk>>,
    pub jaw: f32,
    pub guard: f32,
    pub chase: Chase,
    pub flesh_eaten: f32,
    pub eaten_by: Option<usize>,
    pub vigour: f32,
    pub patience: f32,
    pub hardy: f32,
}

#[derive(Clone)]
pub struct Life { pub bodies: Vec<Body>, pub tick: u32, pub lay: Lay, pub wind: f32, pub shut: Vec<bool> }

#[derive(Clone, Copy, Default)]
struct Pull { v: (f32, f32), sum: f32, best: f32, to: (f32, f32) }


fn size_at_the_stem(t: &Traits) -> f32 { let d = Rates::default(); d.tiny * (d.giant / d.tiny).powf(t.size.clamp(0.0, 1.0)) }

fn cell(x: f32, y: f32) -> usize { at((x.max(1.0) as usize).min(W - 2), (y.max(1.0) as usize).min(H - 3)) }
pub fn touching(g: &Ground, i: usize) -> bool {
    [i - 1, i + 1, i - W, i + W, i - W - 1, i - W + 1, i + W - 1, i + W + 1].iter().any(|n| g.solid(*n))
}

impl Life {
    pub fn seed(g: &Ground, seed: u64, count: usize) -> Self {
        let mut bodies: Vec<Body> = Vec::new();
        // Off the ground's own seed: the generation before is kin to this one.
        let vast = vastness(g.zoom);
        let lines = founders(g.seed, vast, g.year.as_ref());
        let count = (count as f32 * (1.0 + 0.7 * vast)) as usize;
        Self::seed_the_rarest(g, &lines, &mut bodies);
        let shut = shut_in(g);
        let tall = tall_light_lines(&lines);
        for tries in 0..count * 4000 {
            if bodies.len() >= count { break; }
            let mut rng = Rng::new(seed ^ 0xB0D1 ^ (tries as u64 + 1) << 20);
            let (x, y) = (rng.range(8.0, W as f32 - 8.0), rng.range(8.0, H as f32 - 8.0));
            let i = cell(x, y);
            // Bare rock and ice are settled through their cracks, thinly.
            if g.cell[i] != Cell::Loose && !(g.enter(i) && g.open(i - W) && rng.unit() < 0.35) { continue; }
            let buried = !g.open(i - W);
            if shut[i - W] { continue; }
            if !buried && !g.under[i - W] && rng.unit() < 0.5 { continue; }
            if buried && rng.unit() > 0.12 { continue; }
            if bodies.iter().any(|b| (b.born.0 - x).hypot(b.born.1 - y) < 4.0) { continue; }
            // Every line lands everywhere; the light and the dark each keep mostly those that can use them.
            let lit = (g.light[i - W] * 2.5).min(1.0);
            let fit: Vec<f32> = lines.iter().enumerate().map(|(k, (t, w))| w * at_home(g.seed, k, habitat(g, i), x) * (0.05 + lit * (1.0 - t.taste) + (1.0 - lit) * t.taste * (0.6 + 0.6 * t.form.glow)).cube()).collect();
            let mut roll = rng.unit() * fit.iter().sum::<f32>();
            // The largest lines are set first, turn about, where there is light and soil, or the small would leave them no room.
            let large = bodies.len() < 3 + (count as f32 * 0.03) as usize;
            if large && (lit < 0.6 || g.cell[i] != Cell::Loose) && tries < count * 400 { continue; }
            let who = if large { tall[bodies.len() % tall.len()] } else { fit.iter().position(|f| { roll -= f; roll <= 0.0 }).unwrap_or(0) };
            let mut t = lines[who].0.child(&mut rng, 0.07);
            // Nothing that needs light or a stiff stem gets a start inside the ground.
            if buried { t.stiff *= 0.3; t.taste = 0.5 + 0.5 * t.taste; }
            let new = Body::new(g, x, y, t, 5.0, 0);
            // Two of a size need room between them; the small stand in among the large.
            if bodies.iter().any(|b| (b.born.0 - x).hypot(b.born.1 - y) < 11.0 * b.s.min(new.s)) { continue; }
            bodies.push(new);
        }
        // Caves are settled for themselves, floor and roof, as far as there is room.
        let room = (0..N).filter(|i| g.under[*i] && g.open(*i) && !shut[*i]).count();
        let most = bodies.len() + (room / 380).min(count);
        for tries in 0..count * 3000 {
            if bodies.len() >= most { break; }
            let mut rng = Rng::new(seed ^ 0xCA7E ^ (tries as u64 + 1) << 20);
            let (x, y) = (rng.range(8.0, W as f32 - 8.0), rng.range(8.0, H as f32 - 8.0));
            let i = cell(x, y);
            let free = |n: usize| g.open(n) && g.under[n] && !shut[n];
            let (floor, roof) = (free(i - W), free(i + W));
            if g.open(i) || floor == roof || bodies.iter().any(|b| (b.born.0 - x).hypot(b.born.1 - y) < 9.0) { continue; }
            let dark: Vec<f32> = lines.iter().enumerate().map(|(k, (t, w))| w * at_home(g.seed, k, habitat(g, i), x) * (0.05 + t.taste * (0.6 + 0.6 * t.form.glow)).cube()).collect();
            let mut roll = rng.unit() * dark.iter().sum::<f32>();
            let who = dark.iter().position(|f| { roll -= f; roll <= 0.0 }).unwrap_or(0);
            let mut t = lines[who].0.child(&mut rng, 0.07);
            // A cave feeds nothing as large as the open does.
            t.size *= 0.70;
            t.taste = 0.5 + 0.5 * t.taste;
            // Picking over what drips down takes soft tissue; a stem is only of use to what hangs or stands clear.
            t.stiff *= if rng.unit() < 0.6 { 0.35 } else { 0.75 };
            let mut body = Body::new(g, x, y, t, 7.0, 0);
            // From a roof everything starts, and goes on, downward.
            if roof { body.t.form.lift = 0.0; body.n[1] = Node::new(x, y + 1.2, vec![0], (0.0, 1.0), 0.0, true, body.s); }
            bodies.push(body);
        }
        let wind = crate::wind::Wind::of(g, 0.0).force;
        let grown: Vec<Standing> = bodies.iter().map(Body::standing).collect();
        for s in young_round(g, wind, &grown, count, size_at_the_stem, |t, rng| t.child(rng, 0.05)) { bodies.push(Body::new(g, s.x, s.y, s.traits, 5.0, 1)); }
        Life { bodies, tick: 0, lay: Lay::default(), wind, shut }
    }

    fn seed_the_rarest(g: &Ground, lines: &[(Traits, f32)], bodies: &mut Vec<Body>) {
        const PARTNERS: usize = 14;
        const STORE_OF_THE_RAREST: f32 = 60.0;
        let mut rng = Rng::new(g.seed ^ 0x4A2E);
        let Some((x, y)) = middle_of_the_largest_hall(g) else { return };
        let host = rarest(lines, &mut rng);
        let mut partner = rarest(&[(host, 0.0)], &mut rng);
        (partner.size, partner.form.hue) = (0.10 + 0.12 * rng.unit(), (host.form.hue + 0.5).fract());
        bodies.push(Body::new(g, x, y, host, STORE_OF_THE_RAREST, 0));
        for _ in 0..PARTNERS * 40 {
            if bodies.len() > PARTNERS { break; }
            let px = (x + rng.range(-70.0, 70.0)).clamp(9.0, W as f32 - 9.0);
            let from = (y as usize).saturating_sub(40).max(8);
            let Some(py) = (from..(y as usize + 40).min(H - 8)).find(|v| g.solid(at(px as usize, *v)) && g.open(at(px as usize, *v - 1))) else { continue };
            if bodies.iter().any(|b| (b.born.0 - px).hypot(b.born.1 - py as f32) < 5.0) { continue; }
            bodies.push(Body::new(g, px, py as f32 + 0.5, partner.child(&mut rng, 0.05), 7.0, 0));
        }
    }

    pub fn step(&mut self, g: &mut Ground, r: &Rates, seed: u64) {
        self.tick += 1;
        if self.tick % 8 == 1 { self.cast_shade(g); self.shine(g); g.relight(); g.skin(r); }
        for i in 0..N { g.water[i] += (g.water_cap[i] - g.water[i]) * r.water_refill; g.dead[i] += (g.dead_cap[i] - g.dead[i]).max(0.0) * r.dead_refill; }
        if let Some(year) = g.year { for b in self.bodies.iter_mut().filter(|b| b.alive) {
            let hub = &b.n[b.hub as usize];
            let sheltered = !hub.air || g.under[cell(hub.x, hub.y)];
            b.feel(year.celsius_at(self.tick, sheltered), r);
        } }
        self.feed(g, r);
        for b in self.bodies.iter_mut().filter(|b| b.alive) { b.carry(g, r); b.pose(g, r); }
        self.roam(g, r, seed);
        self.grow(g, r, seed);
        self.breed(g, r, seed);
    }

    /// A body with more store than it can use casts some of it off as a new body, slightly different.
    fn breed(&mut self, g: &Ground, r: &Rates, seed: u64) {
        let mut young = Vec::new();
        for b in self.bodies.iter_mut().filter(|b| b.alive) {
            let grown = 0.15 + 0.85 * b.t.size;
            if b.dormant() || b.store < r.seed_at * grown || b.count < 8 { continue; }
            let mut rng = Rng::of_place(seed ^ (self.tick as u64) << 20, b.born);
            if rng.unit() > 0.05 { continue; }
            let h = &b.n[b.hub as usize];
            let (x, y) = (h.x + rng.range(-1.0, 1.0) * r.seed_range * b.s.max(1.0).sqrt(), h.y + rng.range(-1.0, 1.0) * r.seed_range * b.s.max(1.0).sqrt());
            if x < 8.0 || y < 8.0 || x > W as f32 - 8.0 || y > H as f32 - 8.0 { continue; }
            let sheds_on_the_wind = b.walk.is_none() && lives_on_light(&b.t) && in_the_open(g, b.born.0, b.born.1);
            let (x, y) = if sheds_on_the_wind { match where_a_seed_lands(g, self.wind, &b.standing(), &mut rng) { Some(l) => (l.0, l.1 - 1.0), None => continue } } else { (x, y) };
            let mut c = cell(x, y);
            if !g.open(c) || self.shut[c] { continue; }
            while c + W < N - 3 * W && g.open(c) { c += W; }
            if !g.enter(c) { continue; }
            b.store -= r.seed_cost * grown;
            let mut child = Body::new(g, (c % W) as f32 + 0.5, (c / W) as f32 + 0.5, b.t.child(&mut rng, r.drift), r.seed_cost * 0.6 * grown.max(0.4), b.line + 1);
            (child.jaw, child.guard) = (0.85 * b.jaw, 0.85 * b.guard);
            child.loose = if b.walk.is_some() { 1.5 } else { 0.0 };
            young.push(child);
        }
        for y in young {
            let near = self.bodies.iter().filter(|b| b.alive).any(|b| { let h = &b.n[b.hub as usize]; (h.x - y.born.0).hypot(h.y - y.born.1) < 2.0 + 9.0 * y.s.min(b.s) });
            if !near && self.bodies.iter().filter(|b| b.alive).count() < MOST_BODIES { self.bodies.push(y); }
        }
    }

    fn shine(&self, g: &mut Ground) {
        let mut lamp = vec![0.0f32; N];
        let mut any = false;
        for b in self.bodies.iter().filter(|b| b.alive && b.t.form.glow > 0.5) {
            for n in b.n.iter().filter(|n| n.alive && n.air) {
                let i = cell(n.x, n.y);
                let v = b.lit(n) * g.shut[i].max(0.25);
                if v > 0.0 { lamp[i] += v; any = true; }
            }
        }
        if !any { g.lamp.fill(0.0); return; }
        g.lamp = crate::history::blur(&lamp, W, H, 9).iter().map(|v| (v * 26.0).min(0.42)).collect();
    }

    fn cast_shade(&self, g: &mut Ground) {
        g.shade.iter_mut().for_each(|v| *v = 0.0);
        for n in self.bodies.iter().filter(|b| b.alive).flat_map(|b| b.n.iter()).filter(|n| n.alive && n.air) {
            let c = cell(n.x, n.y);
            let e = n.s.clamp(1.0, 6.0) as i64;
            for dy in -e..=e { for dx in -e..=e {
                let i = c as i64 + dx + dy * W as i64;
                if dx * dx + dy * dy > e * e || i < 0 || i >= N as i64 || !g.open(i as usize) { continue; }
                g.shade[i as usize] = (g.shade[i as usize] + 0.09 + 0.08 * n.fringe).min(0.85);
            } }
        }
    }

    fn feed(&mut self, g: &mut Ground, r: &Rates) {
        let wind = self.wind;
        for b in self.bodies.iter_mut().filter(|b| b.alive) {
            if b.dormant() { b.lie_dormant(r); continue; }
            let mut s = [0.0f32; 3];
            let mouth = b.walk.as_ref().map(|w| (w.trunk[0], w.eaten));
            for (ni, n) in b.n.iter_mut().enumerate().filter(|(_, n)| n.alive) {
                if let Some((mouth, eaten)) = mouth {
                    (n.light, n.water, n.dead) = (0.0, 0.0, if ni as u32 == mouth { eaten } else { 0.0 });
                    n.fringe = adapt(n.fringe, n.dead, r.fringe_gain, r.body_gamma, r.fringe_decay).min(1.0);
                    s[2] += n.dead;
                    continue;
                }
                let c = cell(n.x, n.y);
                let thin = (0.75 + 0.5 * n.fringe) / (1.0 + (n.r / n.s).sq());
                // A blade has to be held open to the light, so soft tissue takes little of it.
                n.light = if n.air { g.light[c] * r.light_gain * thin * (0.10 + 0.90 * b.t.stiff) * (1.25 * (1.0 - b.t.taste)).min(1.0) } else { 0.0 };
                if n.light > 0.0 {
                    let f = where_wear_lands(g, wind, c);
                    g.dead[f] = (g.dead[f] + n.light * r.wear).min(3.0);
                }
                n.water = if g.cell[c] == Cell::Water { r.water_gain * thin * 0.5 } else { 0.0 };
                n.dead = 0.0;
                // A large end draws on ground as far round it as it is large, and so takes less water from each spot.
                // Food is taken in full: a large body that never emptied its place would never leave it.
                // Only through what lies in or on it, not across the air.
                let e = if n.air && n.run > 0.0 { 1.0 } else { (n.s * 1.5).max(1.0) };
                let far = |dx: f32, dy: f32| if e < 2.0 { (c as i64 + dx as i64 + dy as i64 * W as i64) as usize } else { let q = cell(n.x + dx * e, n.y + dy * e); if g.solid(q) == g.solid(c) || n.air { q } else { c } };
                for i in [c, far(-1.0, 0.0), far(1.0, 0.0), far(0.0, 1.0), far(0.0, -1.0)] {
                    let w = g.water[i] * r.water_gain * thin * 0.4;
                    g.water[i] -= w * 0.5 / e;
                    n.water += w;
                    let d = g.dead[i] * r.dead_gain * thin * 0.2 * b.t.taste * (1.0 - 0.6 * b.t.stiff);
                    g.dead[i] -= d;
                    n.dead += d;
                    // A body of light-eating tissue has no mouth, so its own ground cover is safe from it.
                    let f = g.film[i] * r.graze * thin * b.t.taste * b.t.taste * (1.0 - b.t.stiff);
                    g.film[i] -= f;
                    n.dead += f;
                }
                n.fringe = adapt(n.fringe, n.light + n.water + n.dead, r.fringe_gain, r.body_gamma, r.fringe_decay).min(1.0);
                // Soil that is pushed at long enough stays open behind the body that pushed.
                if g.cell[c] == Cell::Loose && b.t.stiff < 0.3 && g.solid(c - W) && c > 4 * W {
                    g.dug[c] = adapt(g.dug[c], n.r * (1.0 - b.t.stiff), r.dig, r.body_gamma, 0.0);
                    if g.dug[c] > r.open_at { g.cell[c] = Cell::Air; g.under[c] = true; }
                }
                if g.cell[c] == Cell::Loose { g.worked[c] = g.worked[c].max(1.0 - b.t.stiff * 1.6); }
                if g.cell[c] == Cell::Rock {
                    g.k[c] = adapt(g.k[c], n.r, r.wedge, r.body_gamma, 0.0);
                    if g.k[c] > r.open_at { g.cell[c] = Cell::Loose; }
                }
                s[0] += n.light;
                s[1] += n.water;
                s[2] += n.dead;
            }
            // Light is worth nothing without water and the reverse, so the scarcer one is dearer.
            let t = s[0] + s[1] + 1e-6;
            let want = [2.0 * s[1] / t, 2.0 * s[0] / t, 1.0];
            for k in 0..3 { b.price[k] += 0.1 * (want[k].clamp(0.12, 1.9) - b.price[k]); }
            b.intake = s;
            b.store += (s[0].min(s[1]) * 2.0 + s[2]) * if b.walk.is_some() { 1.0 } else { b.vigour };
        }
    }

    fn grow(&mut self, g: &Ground, r: &Rates, seed: u64) {
        // The large look much further, so they are kept in wider buckets of their own.
        const WIDE: [usize; 3] = [6, 20, 60];
        #[derive(Clone, Copy)]
        struct BNode { x: f32, y: f32, s: f32, bi: u16, ni: u32 }
        let level = |s: f32| if s <= 0.8 { 0 } else if s <= 2.4 { 1 } else { 2 };
        let place = |l: usize, x: f32, y: f32| (y as usize / WIDE[l]) * (W / WIDE[l] + 1) + x as usize / WIDE[l];
        let mut buckets: [Vec<Vec<BNode>>; 3] = WIDE.map(|b| vec![Vec::new(); (W / b + 1) * (H / b + 1)]);
        let mut level_max_s = [0.0f32; 3];
        for (bi, b) in self.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.walk.is_none()) {
            for (ni, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive) {
                let l = level(n.s);
                if n.s > level_max_s[l] { level_max_s[l] = n.s; }
                buckets[l][place(l, n.x, n.y)].push(BNode { x: n.x, y: n.y, s: n.s, bi: bi as u16, ni: ni as u32 });
            }
        }
        let mut pull: Vec<Vec<Pull>> = self.bodies.iter().map(|b| vec![Pull::default(); b.n.len()]).collect();
        let sp = 4usize;
        let e = seed ^ (self.tick as u64 / 40) << 8;
        let bw = WIDE.map(|w| W / w + 1);
        for gy in 1..H / sp - 1 { for gx in 1..W / sp - 1 {
            let mx = (gx as f32 + hash(e, gx as i64, gy as i64)) * sp as f32;
            let my = (gy as f32 + hash(e ^ 5, gx as i64, gy as i64)) * sp as f32;
            let i = cell(mx, my);
            let air = g.open(i);
            if !air && !g.enter(i) { continue; }
            let mut best = (r.reach, None);
            'levels: for l in 0..3 {
                if level_max_s[l] == 0.0 { continue; }
                let (w, c) = (WIDE[l] as f32, best.0 * level_max_s[l]);
                let (a, z) = (((mx - c).max(0.0) / w) as usize, ((mx + c).min(W as f32 - 1.0) / w) as usize);
                let (ya, yz) = (((my - c).max(0.0) / w) as usize, ((my + c).min(H as f32 - 1.0) / w) as usize);
                let stride = bw[l];
                for by in ya..=yz {
                    let row_off = by * stride;
                    for bx in a..=z {
                        let list = &buckets[l][row_off + bx];
                        if list.is_empty() { continue; }
                        for bn in list {
                            let max_d = best.0 * bn.s;
                            let dx = bn.x - mx;
                            if dx.abs() >= max_d { continue; }
                            let dy = bn.y - my;
                            if dy.abs() >= max_d { continue; }
                            if dx * dx + dy * dy > max_d * max_d * 1.0001 { continue; }
                            // Near is judged against how large the limb is built.
                            let d = dx.hypot(dy) / bn.s;
                            if d < best.0 {
                                best = (d, Some((bn.bi, bn.ni)));
                                if d < r.clear { break 'levels; }
                            }
                        }
                    }
                }
            }
            let (d, Some((bi, ni))) = best else { continue };
            if d < r.clear { continue; }
            let b = &self.bodies[bi as usize];
            let n = &b.n[ni as usize];
            // A root stays one; let up into the light it would lie on the ground as a second stem.
            if air && !n.air && b.t.stiff > 0.35 { continue; }
            let d = d * n.s;
            let steps = 5.max((d / 3.0) as usize);
            let clear = (1..steps).all(|s| {
                let t = s as f32 / steps as f32;
                let c = cell(n.x + (mx - n.x) * t, n.y + (my - n.y) * t);
                g.open(c) || g.enter(c)
            });
            if !clear { continue; }
            let near = [i, i - 1, i + 1, i - W, i + W].iter().map(|n| g.dead[*n] + g.film[*n] * (1.0 - b.t.stiff)).fold(0.0, f32::max);
            let food = near * b.t.taste * (1.0 - 0.6 * b.t.stiff) * b.price[2] * 2.0;
            let s = food + if air { r.cast * b.t.taste * b.t.taste * b.t.stiff * b.t.stiff } else { 0.0 } + if air { g.light[i] * g.light[i] * b.price[0] * (1.25 * (1.0 - b.t.taste)).min(1.0) } else { g.water[i] * b.price[1] * 0.8 };
            if s < 0.03 { continue; }
            let u = ((mx - n.x) / d, (my - n.y) / d);
            let near = s * n.s / d;
            let p = &mut pull[bi as usize][ni as usize];
            p.v = (p.v.0 + u.0 * s, p.v.1 + u.1 * s);
            p.sum += s;
            if near > p.best { p.best = near; p.to = u; }
        } }
        for (bi, b) in self.bodies.iter_mut().enumerate().filter(|(_, b)| b.alive && b.walk.is_none() && !b.dormant()) {
            let mut c: Vec<(f32, u32)> = pull[bi].iter().enumerate().filter(|(i, p)| p.sum > 0.0 && !b.forks_near(*i as u32, r)).map(|(i, p)| (p.sum, i as u32)).collect();
            let (low, high) = c.iter().fold((f32::MAX, f32::MIN), |(l, h), (field, _)| (l.min(*field), h.max(*field)));
            let habit = b.t.habit;
            for (field, node) in &mut c { *field = hash(seed ^ 0x6A7 ^ crate::rng::key_of_place(b.born), *node as i64, self.tick as i64).max(1e-6).ln() / habit.odds(*field, low, high, b.n.len()); }
            c.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            for (_, ni) in c.into_iter().take(1 + (b.count as f32 / r.crew) as usize) {
                if b.store < r.build * 2.0 + b.count as f32 * (r.upkeep * b.s.powf(-r.thrift) * 12.0 + r.keep * (1.0 - b.t.stiff).cube()) { break; }
                if b.forks_near(ni, r) || b.count as f32 > r.small * (r.large / r.small).powf(b.t.size) { continue; }
                let p = pull[bi][ni as usize];
                let (nx, ny, nd, nrun, ns, nair) = { let n = &b.n[ni as usize]; (n.x, n.y, n.dir, n.run, n.s, n.air) };
                // Pulls that cancel leave no direction, so the tip takes the best one instead of stalling between them.
                let p = if p.v.0.hypot(p.v.1) > 0.45 * p.sum { p.v } else { p.to };
                let l = p.0.hypot(p.1).max(1e-4);
                let j = (hash(seed ^ 91, ni as i64, self.tick as i64) - 0.5) * 0.5;
                let (f, side) = (b.t.form, b.n[ni as usize].link.len() > 1);
                // In the open a limb has room for its own habit; underground it goes where there is a way.
                let will = if b.n[ni as usize].air { f.will } else { 0.0 };
                // Water bears the weight, so nothing there has to branch to hold itself up: it runs for the light and sways.
                let (swim, way) = (g.cell[cell(nx, ny)] == Cell::Water, b.n[ni as usize].way / b.s);
                // Some lines stay one strap; others put out a whorl at every even stretch of stem.
                let even = f.spread > 0.5 && (way / r.step) as i64 % (3 + (6.0 * f.beat) as i64) == 0;
                if swim && side && way > 7.0 && b.t.taste < 0.6 && !even { continue; }
                let will = if swim { will.max(0.8) } else { will };
                let turn = if side { (0.35 + 1.1 * f.spread) * if nd.0 * p.1 - nd.1 * p.0 < 0.0 { -1.0 } else { 1.0 } } else {
                    // A great stem cannot afford to lean: its own weight would bring it down.
                    (2.0 * f.coil - 1.0).cube() * 0.55 * (1.0 - b.t.stiff * (0.3 * ns).min(1.0))
                };
                let turn = if side || !nair { turn } else { turn + habit.curl * will * (1.0 - 0.6 * b.t.stiff) };
                let turn = if swim && !side { 0.30 * (way / 6.5 + bi as f32).sin() } else { turn };
                let lift = if swim { 1.3 } else { f.lift + (0.9 - f.lift).max(0.0) * b.t.stiff * (0.15 * ns).min(1.0) };
                let own = (nd.0 * turn.cos() - nd.1 * turn.sin(), nd.0 * turn.sin() + nd.1 * turn.cos() - 0.5 * (lift - 0.4) + SAG_OF_A_SINKING_HABIT * habit.sinks * (1.0 - 0.7 * b.t.stiff));
                let (a, h) = (1.0 - 0.72 * will, 1.5 * will);
                let (dx, dy) = (a * p.0 / l + nd.0 * r.persist * a - nd.1 * j + own.0 * h, a * p.1 / l + nd.1 * r.persist * a + nd.0 * j + own.1 * h);
                let l = dx.hypot(dy).max(1e-4);
                let (dx, dy) = if nair && !swim { let a = habit.squared_to_lattice(dy.atan2(dx)); (a.cos(), a.sin()) } else { (dx / l, dy / l) };
                // Side shoots are built smaller, and a limb a little finer the further it runs, down to a twig.
                let fine = if nair { (ns * if side { r.taper } else { 0.985 }).max(b.s.min(0.9)) } else { ns };
                let step = r.step * fine * if nair && !swim { (habit.step_cells / MIDDLE_STEP_CELLS).sqrt() } else { 1.0 } * if nair { 1.0 - 0.45 * b.hardy.min(1.0) } else { 1.0 };
                // A blocked tip slides round what blocks it.
                let spot = [0.0f32, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5].iter().find_map(|t| {
                    let (dx, dy) = (dx * t.cos() - dy * t.sin(), dx * t.sin() + dy * t.cos());
                    if dx * p.0 + dy * p.1 <= -0.7 * will * p.0.hypot(p.1) { return None; }
                    let (x, y) = (nx + dx * step, ny + dy * step);
                    if x < 3.0 || y < 3.0 || x > W as f32 - 4.0 || y > H as f32 - 5.0 { return None; }
                    let c = cell(x, y);
                    let air = g.open(c);
                    if !air && !g.enter(c) { return None; }
                    if air && !nair && b.t.stiff > 0.35 { return None; }
                    let cuts = (step / 2.0) as usize;
                    if (1..cuts).any(|q| { let t = q as f32 / cuts as f32; let c = cell(nx + (x - nx) * t, ny + (y - ny) * t); !g.open(c) && !g.enter(c) }) { return None; }
                    // Out of the water it would have to carry itself, and it has nothing to do it with.
                    if swim && g.cell[c] == Cell::Air && f.lift < 0.72 { return None; }
                    // Soft tissue cannot leave a surface; stiff tissue can stand clear of it.
                    let run = if !air || touching(g, c) { 0.0 } else { nrun + step };
                    // Water carries what is in it, so even soft tissue stands there.
                    let float = if g.cell[c] == Cell::Water { 70.0 } else { 0.0 };
                    (run <= 2.0 + float + r.stand * b.s * b.t.stiff * b.t.stiff).then_some((x, y, dx, dy, air, run))
                });
                let Some((x, y, dx, dy, air, run)) = spot else { continue };
                let l = level(ns);
                let crowd = buckets[l][place(l, x, y)].iter().any(|bn| bn.bi as usize == bi && bn.ni != ni && {
                    (bn.x - x).hypot(bn.y - y) < 0.75 * step
                });
                if crowd { continue; }
                b.store -= r.build * (0.5 + b.t.stiff);
                let id = b.n.len() as u32;
                b.n[ni as usize].link.push(id);
                let way = b.n[ni as usize].way + step;
                // What goes into the ground there is much finer than the stem.
                let fine = if air == nair { fine } else if air { b.s } else { b.s.min(b.s.powf(0.25)) };
                b.n.push(Node { way, ..Node::new(x, y, vec![ni], (dx, dy), run, air, fine) });
            }
        }
    }
}

impl Body {
    pub fn standing(&self) -> Standing { Standing { x: self.born.0, y: self.born.1, size: self.s, age: 1.0, traits: self.t } }

    fn new(g: &Ground, x: f32, y: f32, t: Traits, store: f32, line: u32) -> Self {
        let m = g.matter(cell(x, y));
        let s = size_at_the_stem(&t);
        let n = vec![Node::new(x, y, vec![1], (0.0, 1.0), 0.0, false, s.powf(0.25).min(s)), Node::new(x, y - 1.2, vec![0], (0.0, -1.0), 0.0, true, s)];
        Body { ticks: 0, s, n, hub: 0, t, store, born: (x, y), alive: true, price: [1.0; 3], path: vec![(x, y)], count: 2, intake: [0.0; 3], line, mix: m.mix, tone: m.tone, loose: 0.0, walk: None, jaw: 0.05, guard: 0.0, chase: Chase::default(), flesh_eaten: 0.0, eaten_by: None, vigour: 1.0, patience: 1.0, hardy: 0.0 }
    }

    /// Light a node gives off: tips and feeding surfaces only.
    pub fn lit(&self, n: &Node) -> f32 { ((self.t.form.glow - 0.5) * 2.0).max(0.0) * if n.limb { 0.0 } else if self.walk.is_some() { if n.link.len() == 1 { 0.30 } else { 0.05 } } else if n.link.len() == 1 { 1.0 } else if self.t.stiff < 0.3 { 0.45 } else { 0.10 } }

    /// A side shoot needs a clear run of limb either way; a tip may always go on.
    fn forks_near(&self, a: u32, r: &Rates) -> bool {
        if self.n[a as usize].link.len() < 2 { return false; }
        let far = ((r.fork_min + (r.fork_max - r.fork_min) * self.t.reach * self.t.reach) / r.step) as u32;
        let mut stack = vec![(a, a, 0u32)];
        while let Some((i, from, d)) = stack.pop() {
            let l = &self.n[i as usize].link;
            if l.len() > 2 { return true; }
            if d < far { stack.extend(l.iter().filter(|c| **c != from).map(|c| (*c, i, d + 1))); }
        }
        false
    }

    /// Soft tissue between grips pulls straight and pushes up, so a body with long limbs rides above the ground.
    fn pose(&mut self, g: &Ground, r: &Rates) {
        let loose = (1.0 - self.t.stiff / 0.5).max(0.0);
        if loose == 0.0 || self.walk.is_some() { return; }
        let old: Vec<(f32, f32)> = self.n.iter().map(|n| (n.x, n.y)).collect();
        let most = 2.0 + (r.stand * self.t.stiff * self.t.stiff + 14.0 * self.t.reach) * self.s;
        for i in 0..self.n.len() {
            let n = &self.n[i];
            if !n.alive || !n.air || n.link.len() < 2 { continue; }
            let m = n.link.len() as f32;
            let (sx, sy) = n.link.iter().fold((0.0, 0.0), |s, c| (s.0 + old[*c as usize].0, s.1 + old[*c as usize].1));
            let c = cell(n.x, n.y);
            let clear = (1..90).take_while(|q| c + q * W < N && !g.solid(c + q * W)).count() as f32;
            let up = if clear < most { r.lift * (0.3 + self.t.reach) } else { 0.0 };
            let (dx, dy) = ((sx / m - n.x) * r.tension * loose, (sy / m - n.y) * r.tension * loose - up * loose * self.s);
            let l = dx.hypot(dy).max(1e-6);
            let s = l.min(0.35 * self.s) / l;
            let (x, y) = (n.x + dx * s, n.y + dy * s);
            if x < 3.0 || y < 3.0 || x > W as f32 - 4.0 || y > H as f32 - 5.0 || !g.open(cell(x, y)) { continue; }
            // A joint may not be drawn away from its neighbour, or limbs tear into long straight threads.
            if n.link.iter().any(|c| { let o = old[*c as usize]; let d = (o.0 - x).hypot(o.1 - y); d > 2.0 * r.step * n.s && d > (o.0 - n.x).hypot(o.1 - n.y) }) { continue; }
            let n = &mut self.n[i];
            n.x = x;
            n.y = y;
        }
    }

    /// Carry intake to the hub, strengthen what carried it, move the hub to the balance point, shed what does not pay.
    fn carry(&mut self, g: &mut Ground, r: &Rates) {
        if self.dormant() { return; }
        let n = self.n.len();
        let mut order = Vec::with_capacity(self.count + 8);
        let mut par = vec![u32::MAX; n];
        order.push(self.hub);
        par[self.hub as usize] = self.hub;
        let mut h = 0;
        while h < order.len() {
            let a = order[h];
            h += 1;
            for &c in &self.n[a as usize].link { if par[c as usize] == u32::MAX { par[c as usize] = a; order.push(c); } }
        }
        self.count = order.len();
        let (mut val, mut cost, mut mass, mut mx) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
        let mut upkeep = 0.0;
        let cheap = self.s.powf(-r.thrift) * self.pace_of_life();
        let mut holds = vec![0.0f32; n];
        let keeps = (0.15 + 1.5 * self.t.hoard + 0.8 * self.hardy) * (0.25 + 0.75 * (1.0 - self.t.stiff));
        let walks = self.walk.is_some();
        let stout = if walks { 1.0 } else { self.t.habit.girth() };
        let long = self.trunk_long().max(self.s);
        let slimmed = self.walk.as_ref().map_or(1.0, |w| self.slimmed_to_roll(w));
        let kept: Vec<f32> = (0..=16).map(|k| slimmed * self.girth_held(long, k as f32 / 16.0)).collect();
        let held_in = |way: f32| kept[((way / long * 16.0) as usize).min(16)];
        let limbs = self.n.iter().filter(|n| n.alive && n.limb).count() / LIMB_PARTS;
        let borne = self.n.iter().filter(|n| n.alive && !n.limb).map(|n| (n.r / self.s).sq()).sum::<f32>() / limbs.max(1) as f32;
        let flow = self.n.iter().filter(|n| n.alive).map(|n| n.flux).sum::<f32>().max(1e-6);
        // The widest neighbour, so a stem flares where it meets the ground instead of stopping at it.
        let wide: Vec<f32> = self.n.iter().map(|n| n.link.iter().map(|c| self.n[*c as usize].r).fold(0.0, f32::max)).collect();
        for &a in order.iter().rev() {
            let i = a as usize;
            let nd = &mut self.n[i];
            nd.age += 1.0;
            val[i] += nd.light * self.price[0] + nd.water * self.price[1] + nd.dead * self.price[2];
            let u = (r.upkeep + r.upkeep_r * nd.r / nd.s) * cheap;
            // A tip held up in the open pays its way in young, not in food.
            if nd.air && nd.link.len() == 1 && !walks { val[i] += 9.0 * r.upkeep * r.cast * self.t.taste * self.t.taste * self.t.stiff; }
            upkeep += u;
            cost[i] += u;
            if nd.air { let m = (nd.r / self.s).sq(); mass[i] += m; mx[i] += m * nd.x / self.s; }
            nd.flux = val[i];
            nd.k = adapt(nd.k, nd.flux, r.body_gain, r.body_gamma, r.body_decay);
            let bend = if nd.air && g.cell[cell(nd.x, nd.y)] != Cell::Water { (mx[i] - mass[i] * nd.x / self.s).abs() + 1.5 * mass[i] } else { 0.0 };
            let bend = if !walks { bend } else if nd.limb { borne } else { 1.5 * mass[i].min(4.0) };
            holds[i] = bend;
            let ground = !nd.air || nd.run == 0.0;
            let squeeze = if ground { r.root_girth + (1.0 - r.root_girth) * (1.0 - self.t.stiff).sq() } else { 1.0 };
            let held = (self.store.max(0.0) * squeeze.sq() * keeps * r.swell * nd.flux / flow).min(40.0);
            nd.fat += (held - nd.fat) * 0.1;
            let want = (r.girth * stout * nd.k.sqrt() * squeeze).hypot((0.6 * held).sqrt()).hypot(nd.inner.room().sqrt() * squeeze).max((bend * r.load).cbrt() * self.t.stiff).max(if ground { wide[i] / nd.s * r.flare } else { 0.0 });
            let want = if nd.limb { want.max((bend * r.load * 5.0).cbrt() * (0.45 + self.t.stiff)) } else { want };
            let want = if walks && !nd.limb { want.min(held_in(nd.way) / nd.s) } else { want };
            // A joint is drawn in where limbs are soft enough to swing on it.
            let want = (want * (1.0 - 0.45 * nd.inner.flex * (1.0 - self.t.stiff))).max(0.5);
            let was = nd.r / nd.s;
            if want > was {
                let up = (want - was).min(0.04);
                let c = ((was + up).sq() - was * was) * r.build * 0.5;
                if self.store > c { self.store -= c; nd.r += up * nd.s; }
            } else { nd.r += (want * nd.s - nd.r) * 0.05 * (1.0 - self.t.stiff).sq().max(if ground { 0.3 } else { 0.0 }); }
            let p = par[i] as usize;
            if p != i { val[p] += val[i]; cost[p] += cost[i]; mass[p] += mass[i]; mx[p] += mx[i]; }
        }
        self.store -= upkeep;
        self.ticks += 1;
        if self.ticks % 6 == 0 { settle(self, &order, &par, &holds, r); }
        if walks { self.store = self.store.min(self.most_it_can_keep()); self.keep_trail(); return; }
        // The hub walks toward the heavier side, so nothing marks one end of a body as its root.
        let total = val[self.hub as usize].max(1e-6);
        let old = self.hub;
        if let Some(c) = self.n[old as usize].link.iter().copied().find(|c| val[*c as usize] > 0.5 * total) { self.hub = c; }
        let poor = if self.store < 0.0 { 1.6 } else { 1.0 };
        for &a in &order[1..] {
            let i = a as usize;
            // val and cost were summed toward the old hub, so the branch the hub just entered is not judged this tick.
            if !self.n[i].alive || a == self.hub { continue; }
            let nd = &mut self.n[i];
            nd.debt = if val[i] < cost[i] * poor { nd.debt + 1.0 } else { (nd.debt - 2.0).max(0.0) };
            let wait = self.patience * r.patience * (0.25 + 0.75 * self.t.stiff);
            if nd.debt < wait || nd.age < wait * 1.5 { continue; }
            let p = par[i];
            self.n[p as usize].link.retain(|c| *c != a);
            let mut stack = vec![(a, p)];
            while let Some((a, from)) = stack.pop() {
                let nd = &mut self.n[a as usize];
                nd.alive = false;
                for c in std::mem::take(&mut nd.link) { if c != from { stack.push((c, a)); } }
                let m = ((nd.r / nd.s).sq() + 0.3) * 0.5;
                self.store += m * (1.0 - self.t.stiff) * r.build;
                let mut c = cell(nd.x, nd.y);
                while c + W < N - 2 * W && !g.solid(c) { c += W; }
                g.dead[c] = (g.dead[c] + m * self.t.stiff * 0.5).min(3.0);
            }
        }
        let held = self.n.iter().any(|n| n.alive && { let c = cell(n.x, n.y); g.solid(c) || touching(g, c) });
        let hub = &self.n[self.hub as usize];
        if !held || !hub.alive || self.store < -6.0 || (self.count < 3 && hub.age > 200.0) { self.alive = false; }
        self.store = self.store.min(self.most_it_can_keep());
        self.keep_trail();
    }

    fn most_it_can_keep(&self) -> f32 { (30.0 + self.count as f32 * 0.4) * (0.4 + 1.2 * self.t.hoard) }

    fn lie_dormant(&mut self, r: &Rates) {
        self.intake = [0.0; 3];
        self.ticks += 1;
        self.store -= self.count as f32 * r.upkeep * self.s.powf(-r.thrift) * DORMANT_UPKEEP;
        for n in &mut self.n { n.fringe *= 0.9; }
        if self.store < -6.0 { self.alive = false; }
    }

    fn keep_trail(&mut self) {
        let (hub, l) = (&self.n[self.hub as usize], self.path[self.path.len() - 1]);
        if (l.0 - hub.x).hypot(l.1 - hub.y) > 3.0 * self.s { self.path.push((hub.x, hub.y)); }
    }
}

pub fn steps_through_the_open(g: &Ground, from: &[usize]) -> Vec<u32> {
    let mut steps = vec![u32::MAX; N];
    for i in from { steps[*i] = 0; }
    let mut next: std::collections::VecDeque<usize> = from.iter().copied().collect();
    while let Some(i) = next.pop_front() {
        if i < W || i >= N - W { continue; }
        for n in [i - 1, i + 1, i - W, i + W] { if g.open(n) && steps[n] == u32::MAX { steps[n] = steps[i] + 1; next.push_back(n); } }
    }
    steps
}

/// Let out, the food lies thickest where the wall broke and thinner the further it has run from there, in and out.
pub fn food_run_out(opened: &Ground, s: &crate::sealed::Shut, mouth: (f32, f32)) -> Ground {
    const FOOD_ON_A_CELL_NEAR_THE_MOUTH: f32 = 1.6;
    const SPILLS_PERSON_HEIGHTS_FOR_A_PERSON_SQUARE: f32 = 1.2;
    let mut own = opened.clone();
    let inside: std::collections::BTreeSet<usize> = s.cells.iter().copied().collect();
    let rim: Vec<usize> = (W + 1..N - W - 1).filter(|i| own.solid(*i) && [i - 1, i + 1, i - W, i + W].iter().any(|n| inside.contains(n))).collect();
    lay_food_on(&mut own, &rim, s.held.food);
    for i in &rim { (own.dead[*i], own.dead_cap[*i]) = (0.0, 0.0); }
    let from_the_mouth = |i: usize| ((i % W) as f32 - mouth.0).hypot((i / W) as f32 - mouth.1);
    let led_to = steps_through_the_open(opened, &s.cells);
    let at_the_mouth = (0..N).filter(|i| led_to[*i] < u32::MAX).min_by(|a, b| from_the_mouth(*a).total_cmp(&from_the_mouth(*b))).into_iter().collect::<Vec<_>>();
    let steps_from_the_mouth = steps_through_the_open(opened, &at_the_mouth);
    let deepest = s.cells.iter().map(|i| steps_from_the_mouth[*i]).filter(|steps| *steps < u32::MAX).max().unwrap_or(0) as f32;
    let runs = deepest.max(SPILLS_PERSON_HEIGHTS_FOR_A_PERSON_SQUARE * s.held.food.sqrt() * crate::history::person_cells_at(opened.zoom));
    for i in W + 1..N - W - 1 {
        if !own.solid(i) { continue; }
        let steps = [i - 1, i + 1, i - W, i + W].iter().map(|n| steps_from_the_mouth[*n]).min().unwrap_or(u32::MAX);
        let left_here = FOOD_ON_A_CELL_NEAR_THE_MOUTH * (1.0 - steps as f32 / runs.max(1.0));
        if left_here > 0.0 { (own.dead[i], own.dead_cap[i]) = (own.dead[i].max(left_here), own.dead_cap[i].max(left_here)); }
    }
    own
}

fn lay_food_on(own: &mut Ground, rim: &[usize], food: f32) {
    const CRACK_A_ROOT_FITS: f32 = 0.05;
    const MOST_FOOD_ON_A_CELL: f32 = 3.0;
    const DAMP_OF_A_CLOSED_WALL: f32 = 0.3;
    let each = (food * crate::history::person_cells_at(own.zoom).sq() / rim.len().max(1) as f32).min(MOST_FOOD_ON_A_CELL);
    for i in rim { (own.k[*i], own.dead_cap[*i], own.dead[*i], own.water_cap[*i]) = (own.k[*i].max(CRACK_A_ROOT_FITS), each, each, own.water_cap[*i].max(DAMP_OF_A_CLOSED_WALL)); }
}

impl Life {
    /// The world's own kinds, left in a closed hollow for as long as its wall has held, on what its walls let in.
    pub fn shut_in_with(g: &Ground, s: &crate::sealed::Shut, r: &Rates) -> Self {
        const TICKS_FOR_EACH_STRENGTH_OF_WALL: f32 = 45.0;
        const FEWEST_TICKS: f32 = 160.0;
        const MOST_TICKS: f32 = 520.0;
        Self::shut_in_for(g, s, r, (TICKS_FOR_EACH_STRENGTH_OF_WALL * s.weakest.strength).clamp(FEWEST_TICKS, MOST_TICKS) as usize)
    }

    pub fn shut_in_for(g: &Ground, s: &crate::sealed::Shut, r: &Rates, ticks: usize) -> Self {
        const ROOM_CELLS_FOR_EACH_START: usize = 380;
        const TRIES_PER_START: usize = 400;
        const STORE_AT_THE_START: f32 = 7.0;
        let seed = g.seed ^ 0x5EA1ED;
        let mut own = g.clone();
        let mut inside = vec![false; N];
        for i in &s.cells { inside[*i] = true; }
        let rim: Vec<usize> = (W + 1..N - W - 1).filter(|i| !inside[*i] && [i - 1, i + 1, i - W, i + W].iter().any(|n| inside[*n])).collect();
        for i in (0..N).filter(|i| !inside[*i]) { (own.cell[i], own.k[i], own.dead[i], own.dead_cap[i], own.film[i]) = (Cell::Rock, 0.0, 0.0, 0.0, 0.0); }
        lay_food_on(&mut own, &rim, s.held.food);
        let lines = founders(g.seed, vastness(g.zoom), g.year.as_ref());
        let starts = 1 + s.cells.len() / ROOM_CELLS_FOR_EACH_START;
        let mut bodies: Vec<Body> = vec![];
        for tries in 0..starts * TRIES_PER_START {
            if bodies.len() >= starts || rim.is_empty() || s.held.food <= 0.0 { break; }
            let mut rng = Rng::new(seed ^ (tries as u64 + 1) << 20);
            let i = rim[(rng.unit() * rim.len() as f32) as usize % rim.len()];
            let (x, y) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
            let (floor, roof) = (inside[i - W], inside[i + W]);
            if floor == roof || bodies.iter().any(|b| (b.born.0 - x).hypot(b.born.1 - y) < 9.0) { continue; }
            let dark: Vec<f32> = lines.iter().map(|(t, w)| w * (0.05 + t.taste * (0.6 + 0.6 * t.form.glow)).cube()).collect();
            let mut roll = rng.unit() * dark.iter().sum::<f32>();
            let who = dark.iter().position(|f| { roll -= f; roll <= 0.0 }).unwrap_or(0);
            let mut t = lines[who].0.child(&mut rng, 0.07);
            (t.taste, t.stiff) = (0.5 + 0.5 * t.taste, 0.35 * t.stiff);
            let mut body = Body::new(&own, x, y, t, STORE_AT_THE_START, 0);
            if roof { body.t.form.lift = 0.0; body.n[1] = Node::new(x, y + 1.2, vec![0], (0.0, 1.0), 0.0, true, body.s); }
            bodies.push(body);
        }
        let mut life = Life { bodies, tick: 0, lay: Lay::default(), wind: 0.0, shut: inside.iter().map(|i| !i).collect() };
        for _ in 0..ticks { life.step(&mut own, r, seed); }
        life.bodies.retain(|b| b.alive);
        life.bodies.iter_mut().for_each(|b| b.vigour = 0.0);
        life
    }

    pub fn woken(&self, g: &Ground, seconds: f32) -> Self {
        let mut awake = Life { bodies: self.bodies.clone(), tick: self.tick, lay: Lay::default(), wind: self.wind, shut: vec![] };
        awake.bodies.iter_mut().for_each(|b| b.vigour = 1.0);
        awake.set_out(g, g.seed ^ 0x5EA1ED, seconds);
        awake
    }

    /// Let out, they grow by the same rules as anything free, on what was shut in with them.
    pub fn grown_free(&self, opened: &Ground, s: &crate::sealed::Shut, mouth: (f32, f32), r: &Rates, frames: usize) -> Vec<Life> {
        const STORE_FROM_A_PERSON_SQUARE_HELD: f32 = 400.0;
        const TICKS_EACH_FRAME: usize = 3;
        const PARTS_OF_A_LIMB_THAT_IS_OUT: usize = 2;
        const YOUNG_CARRY_PERSON_HEIGHTS_A_SECOND: f32 = 2.0;
        let inside: std::collections::BTreeSet<usize> = s.cells.iter().copied().collect();
        let mut own = food_run_out(opened, s, mouth);
        own.year = None;
        let mut life = Life { bodies: self.bodies.iter().filter(|b| b.walk.is_none()).cloned().collect(), tick: self.tick, lay: Lay::default(), wind: self.wind, shut: vec![false; N] };
        for b in &mut life.bodies { b.vigour = 1.0; }
        let steps_from_the_hollow = steps_through_the_open(opened, &s.cells);
        let carried_each_frame = YOUNG_CARRY_PERSON_HEIGHTS_A_SECOND * crate::history::person_cells_at(opened.zoom) / 30.0;
        let slept_as: Vec<usize> = life.bodies.iter().map(|b| b.count).collect();
        let mut left = STORE_FROM_A_PERSON_SQUARE_HELD * (s.held.food + s.held.light);
        (0..frames).map(|frame| {
            life.shut = steps_from_the_hollow.iter().map(|steps| *steps as f32 > carried_each_frame * frame as f32).collect();
            for _ in 0..TICKS_EACH_FRAME {
                for b in life.bodies.iter_mut().filter(|b| b.alive) {
                    let eaten = (b.most_it_can_keep() - b.store).clamp(0.0, left);
                    (b.store, left) = (b.store + eaten, left - eaten);
                }
                let out: Vec<bool> = life.bodies.iter().map(|b| b.alive && b.n.iter().filter(|n| n.alive && n.air && !inside.contains(&cell(n.x, n.y))).count() >= PARTS_OF_A_LIMB_THAT_IS_OUT).collect();
                for (k, b) in life.bodies.iter_mut().enumerate() {
                    b.patience = if left > 0.0 && (out[k] || slept_as.get(k).is_some_and(|parts| b.count <= *parts)) { f32::INFINITY } else { 1.0 };
                }
                life.step(&mut own, r, opened.seed ^ 0x5EA1ED);
            }
            Life { bodies: life.bodies.clone(), tick: life.tick, lay: Lay::default(), wind: life.wind, shut: vec![] }
        }).collect()
    }

    pub fn walkers(&self) -> Life { Life { bodies: self.bodies.iter().filter(|b| b.walk.is_some()).cloned().collect(), tick: self.tick, lay: Lay::default(), wind: self.wind, shut: vec![] } }

    pub fn light_they_make(&self, g: &Ground, awake: f32) -> Vec<f32> {
        const LEFT_WHILE_ASLEEP: f32 = 0.12;
        let mut own = Ground { lamp: vec![0.0; N], ..g.clone() };
        self.shine(&mut own);
        own.lamp.iter().map(|v| v * (LEFT_WHILE_ASLEEP + (1.0 - LEFT_WHILE_ASLEEP) * awake)).collect()
    }

    pub fn beside(mut self, others: Life) -> Life { self.bodies.extend(others.bodies); self }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closest_pair(seed: u64) -> f32 {
        let lines = founders(seed, 0.5, None);
        (1..lines.len()).map(|i| nearest_kin(&lines[i].0, &lines[..i])).fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn each_habitat_has_many_kinds_of_its_own() {
        const SHARE_THAT_MAKES_A_KIND_COMMON: f32 = 0.03;
        let kinds_in = |habitat: usize, seed: u64| {
            let lines = founders(seed, 1.0, None);
            let share: Vec<f32> = (0..lines.len()).map(|k| (0..20).map(|x| at_home(seed, k, habitat, x as f32 * W as f32 / 20.0)).sum()).collect();
            let all = share.iter().sum::<f32>();
            share.iter().enumerate().filter(|(_, s)| **s > SHARE_THAT_MAKES_A_KIND_COMMON * all).map(|(k, _)| k).collect::<Vec<_>>()
        };
        for seed in 0..30 {
            let (light, cave) = (kinds_in(0, seed), kinds_in(3, seed));
            assert!(light.len() >= 5 && cave.len() >= 5, "seed {seed}: {} kinds in the light, {} on cave floors", light.len(), cave.len());
            assert!(cave.iter().filter(|k| !light.contains(k)).count() * 3 >= cave.len(), "seed {seed}: the cave only repeats the open land");
        }
    }

    #[test]
    fn a_small_change_in_the_ground_moves_nothing_far_away() {
        const PATCH_CELLS: usize = 12;
        const FAR_CELLS: f32 = 90.0;
        for seed in [521, 58] {
            let as_it_was = crate::tests::plain_ground(seed);
            let mut changed = as_it_was.clone();
            let before = Life::seed(as_it_was, seed, 160);
            let middle = before.bodies[20].born;
            for dy in 0..PATCH_CELLS { for dx in 0..PATCH_CELLS { changed.cell[cell(middle.0 + dx as f32 - 6.0, middle.1 + dy as f32 - 6.0)] = Cell::Air; } }
            let after = Life::seed(&changed, seed, 160);
            let far = |l: &Life| l.bodies.iter().map(|b| b.born).filter(|b| (b.0 - middle.0).hypot(b.1 - middle.1) > FAR_CELLS).collect::<Vec<_>>();
            let (old, new) = (far(&before), far(&after));
            let stayed = old.iter().filter(|b| new.contains(b)).count();
            println!("seed {seed}: {stayed} of {} far bodies stayed", old.len());
            assert!(old.len() > 40 && stayed as f32 > 0.93 * old.len() as f32, "seed {seed}: {stayed} of {}", old.len());
        }
    }

    #[test]
    fn one_more_body_leaves_the_far_ones_growing_as_before() {
        const TICKS: usize = 40;
        const FAR_CELLS: f32 = 220.0;
        for seed in [521, 58, 18] {
            let grown_with = |one_more: bool| {
                let r = Rates::default();
                let mut g = crate::tests::plain_ground(seed).clone();
                let mut life = Life::seed(&g, seed, 160);
                let near = life.bodies[20].born;
                if one_more { let t = life.bodies[20].t; life.bodies.insert(0, Body::new(&g, near.0 + 7.0, near.1, t, 7.0, 0)); }
                for _ in 0..TICKS { life.step(&mut g, &r, seed); }
                life.bodies.iter().filter(|b| (b.born.0 - near.0).hypot(b.born.1 - near.1) > FAR_CELLS).map(|b| (b.born, b.n.len(), b.alive)).collect::<Vec<_>>()
            };
            let (old, new) = (grown_with(false), grown_with(true));
            let same = old.iter().filter(|b| new.contains(b)).count();
            println!("seed {seed}: {same} of {} far bodies grew the same", old.len());
            assert!(old.len() > 40 && same as f32 > 0.93 * old.len() as f32, "seed {seed}: {same} of {}", old.len());
        }
    }

    fn drained(seed: u64) -> &'static Ground {
        static DRAINED: crate::tests::GrownOnce<Ground> = crate::tests::GrownOnce::new();
        DRAINED.world(seed, || {
            let mut c = crate::tests::plain_canvas(seed).clone();
            c.let_shut_water_out();
            Ground::make(seed, &Rates::default(), crate::land::Land::born(seed), &c)
        })
    }

    #[test]
    fn nothing_is_born_in_a_hollow_with_no_way_out() {
        for seed in [405, 473] {
            let g = drained(seed);
            let shut = shut_in(g);
            let born = Life::seed(g, seed, 160).bodies.iter().filter(|b| { let i = cell(b.born.0, b.born.1); let grows_down = b.n[1].y > b.born.1; if g.open(i + W) && (grows_down || !g.open(i - W)) { shut[i + W] } else { shut[i - W] } }).count();
            assert_eq!(born, 0, "seed {seed}");
        }
    }

    #[test]
    fn no_young_land_in_a_hollow_with_no_way_out() {
        const TICKS: usize = 150;
        let r = Rates::default();
        let mut g = drained(405).clone();
        let shut = shut_in(&g);
        let mut life = Life::seed(&g, 405, 160);
        for _ in 0..TICKS { life.step(&mut g, &r, 405); }
        let young: Vec<usize> = life.bodies.iter().filter(|b| b.line > 0).map(|b| cell(b.born.0, b.born.1)).collect();
        assert!(young.len() > 20 && young.iter().all(|i| !shut[i - W]), "{} young, {} of them shut in", young.len(), young.iter().filter(|i| shut[*i - W]).count());
    }

    #[test]
    fn no_world_founds_two_lines_that_look_alike() {
        let alike: Vec<_> = (0..2000).filter(|s| closest_pair(*s) < 0.45).collect();
        assert!(alike.is_empty(), "{} of 2000 worlds, first {:?}", alike.len(), alike.first());
    }

    #[test]
    fn a_world_of_four_lines_or_more_has_two_kinds_of_giant() {
        for lines in (0..2000).map(|s| founders(s, 0.5, None)) {
            let tall = tall_light_lines(&lines);
            assert_eq!(tall[0], 0);
            assert!(lines.len() < 4 || tall.contains(&3));
        }
    }

    #[test]
    fn a_world_founds_six_to_ten_lines_from_tiny_to_giant() {
        for lines in (0..2000).map(|s| founders(s, 0.5, None)) {
            let most = FEWEST_LINES + LINES_ADDED_BY_THE_VASTEST_LAND + LINES_ADDED_BY_CHANCE;
            assert!((FEWEST_LINES..=most).contains(&(lines.len() as f32)));
            let size = |pick: fn(f32, f32) -> f32, from: f32| lines.iter().map(|l| l.0.size).fold(from, pick);
            assert!(size(f32::max, 0.0) - size(f32::min, 1.0) > 0.6);
        }
    }
}
