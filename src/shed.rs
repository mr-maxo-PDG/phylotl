use crate::blade::{borne_by, Blade, Leafage};
use crate::body::{Body, Life, Node};
use crate::flow::Flow;
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::law::Powers;
use crate::organ::POD;
use crate::rng::{hash, Rng};
use crate::small::{off_the_surface, Sort, Sprig, Tip};
use crate::stand::bears_blades;
use crate::wind::{metres_per_cell, Wind};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

const STEPS_PER_SECOND: f32 = 15.0;
const LONGEST_FALL_SECONDS: f32 = 90.0;
const HANGS_LOOSE_SECONDS: f32 = 0.7;
const REST_SECONDS: f32 = 10.0;
const FADES_SECONDS: f32 = 2.0;
const MOST_IN_ONE_ROUND: usize = 2400;
const POSES_IN_A_ROUND: usize = 24;
const AIR_METRES_PER_SECOND_IN_A_FRESH_BREEZE: f32 = 3.5;
const SHARE_OF_THE_WIND_NEAR_THE_GROUND: f32 = 0.45;
const MOST_OF_A_GUSTS_SPEED: f32 = 0.6;
const SIDEWAYS_FOR_EACH_CELL_FALLEN: f32 = 1.1;

const LEAVES_LET_GO_EACH_SECOND_BY_A_DRY_TWIG: f32 = 0.45;
const SHARE_OF_ITS_BLADES_A_DRY_LIMB_LETS_GO_EACH_SECOND: f32 = 0.03;
const LIGHTEST_AND_HEAVIEST_OF_ONE_SORT: (f32, f32) = (0.6, 1.6);
const GLIDES_AT_MOST_FOR_EACH_CELL_FALLEN: f32 = 0.55;
const PODS_LET_GO_EACH_SECOND: f32 = 0.05;
const TIPS_LET_GO_EACH_SECOND_BY_A_DRY_SPRIG: f32 = 0.006;
const SHORTEST_SPRIG_THAT_SHEDS_CELLS: f32 = 4.0;
const DOWN_LET_GO_EACH_SECOND_BY_A_FRUIT_ONE_CELL_TALL: f32 = 0.05;

const AIR_KG_PER_CUBIC_METRE: f32 = 1.2;
const WATER_KG_PER_CUBIC_METRE: f32 = 1000.0;
const DRY_TISSUE: f32 = 480.0;
const SOAKED_TISSUE: f32 = 1090.0;
const RIPE_TISSUE: f32 = 1140.0;
const DOWNY_TISSUE: f32 = 0.12;
const THINNEST_LEAF_KG_PER_SQUARE_METRE: f32 = 0.045;
const STORE_IN_A_FULL_LEAF_KG_PER_SQUARE_METRE: f32 = 0.25;
const PETAL_KG_PER_SQUARE_METRE: f32 = 0.05;
const DRAG_OF_A_PLATE: f32 = 1.2;
const DRAG_OF_A_BALL: f32 = 0.5;
const INERTIA_WHERE_A_PLATE_STARTS_TO_TUMBLE: f32 = 0.33;
const BEATS_FOR_EACH_LENGTH_FALLEN: f32 = 0.16;
const FASTEST_TURNS_PER_SECOND: f32 = 1.8;
const WIDEST_SWING_RADIANS: f32 = 0.85;
const LENGTHS_SWUNG_TO_EACH_SIDE: f32 = 0.9;
const METRES_PER_SECOND_SQUARED: f32 = 9.8;

#[derive(Clone, Copy, Debug)]
pub struct Part { pub tip: Tip, pub blade: Option<Blade>, pub long_cells: f32, pub wide_over_long: f32, pub kg_per_square_metre: f32, pub kg_per_cubic_metre: f32, pub grew_on: GrewOn, pub cut: f32 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GrewOn { Limb { leaves: Leafage, roll: f32 }, Pod { hue: f32 }, Tree { hue: f32, roll: f32 }, Meadow { hue: f32, beat: f32, blade: f32 }, Web { hue: f32 } }

impl GrewOn {
    fn meadow(sort: &Sort) -> Self { GrewOn::Meadow { hue: sort.form.hue, beat: sort.form.beat, blade: sort.form.blade } }

    pub fn hue(&self) -> f32 {
        match *self {
            GrewOn::Limb { leaves, roll } => leaves.hue_of_one(roll),
            GrewOn::Pod { hue } => (hue + 0.12).fract(),
            GrewOn::Tree { hue, roll } => (hue + 0.12 * (roll - 0.5)).clamp(0.0, 1.0),
            GrewOn::Meadow { hue, beat, .. } => (hue + 0.22 + 0.5 * beat).fract(),
            GrewOn::Web { hue } => hue,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fall { Swings, Tumbles, Drops }

#[derive(Clone, Copy)]
pub struct Pose { pub x: f32, pub y: f32, pub turn: f32, pub faces: f32 }

pub struct Flake { pub bearer: Bearer, pub part: Part, pub path: Vec<Pose>, pub leaves_at: f32, pub lands: bool }

pub struct Seen<'a> { pub flake: &'a Flake, pub pose: Pose, pub cover: f32, pub dried: f32 }

impl Flake {
    pub fn lies_still_at(&self, pose: &Pose) -> bool { let end = self.path[self.path.len() - 1]; self.lands && (end.x, end.y) == (pose.x, pose.y) }
}

pub struct Shed { pub flakes: Vec<Flake>, round_seconds: f32, metres_per_cell: f32 }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Bearer { Limb(usize, usize), Tree(usize), Meadow(usize), MakesMore }

struct Source { bearer: Bearer, borne: f32, on: Option<(usize, usize)>, part: Part, x: f32, y: f32, turn: f32, rate: f32, uneven: f32 }

pub fn where_wear_lands(g: &Ground, wind: f32, from: usize) -> usize {
    let slant = SIDEWAYS_FOR_EACH_CELL_FALLEN * wind * hash(g.seed ^ 0x5ED, from as i64, 0) / g.land.gravity().sqrt();
    let (mut i, mut aside) = (from, 0.0);
    while i + W < N - 2 * W && !g.solid(i) {
        aside += slant;
        let step = aside as usize;
        aside -= step as f32;
        if i % W + step >= W - 2 { break; }
        i += W + step;
    }
    i
}

impl Part {
    fn flat(&self) -> bool { matches!(self.tip, Tip::Blade | Tip::Star | Tip::Bare | Tip::Cap) }

    fn metres_per_second_in(&self, medium: f32, metres_per_cell: f32, gravity: f32) -> f32 {
        let thick = if self.flat() { self.kg_per_square_metre / self.kg_per_cubic_metre } else { self.long_cells * metres_per_cell * 2.0 / 3.0 };
        let drag = if self.flat() { DRAG_OF_A_PLATE } else { DRAG_OF_A_BALL };
        let heavier = if medium > AIR_KG_PER_CUBIC_METRE { self.kg_per_cubic_metre - medium } else { self.kg_per_cubic_metre };
        heavier.signum() * (2.0 * heavier.abs() * thick * METRES_PER_SECOND_SQUARED * gravity / (medium * drag)).sqrt()
    }

    pub fn fall_in(&self, medium: f32, metres_per_cell: f32) -> Fall {
        if !self.flat() { return Fall::Drops; }
        let inertia = PI / 32.0 * self.kg_per_square_metre / (self.long_cells * metres_per_cell * medium);
        if inertia > INERTIA_WHERE_A_PLATE_STARTS_TO_TUMBLE { Fall::Tumbles } else { Fall::Swings }
    }
}

fn medium_at(g: &Ground, x: f32, y: f32) -> f32 { if g.cell[at(x as usize, y as usize)] == Cell::Water { WATER_KG_PER_CUBIC_METRE } else { AIR_KG_PER_CUBIC_METRE } }

fn inside(x: f32, y: f32) -> bool { x > 2.0 && x < W as f32 - 3.0 && y > 2.0 && y < H as f32 - 3.0 }

fn leaf_kg_per_square_metre(store: f32) -> f32 { THINNEST_LEAF_KG_PER_SQUARE_METRE + STORE_IN_A_FULL_LEAF_KG_PER_SQUARE_METRE * store.sq() }

fn blade_of(g: &Ground, b: &Body, n: &Node, wet: bool, roll: impl Fn(i64) -> f32) -> Part {
    let blade = Blade::on(b, n, g.light[at(n.x as usize, n.y as usize)].min(1.0), wet, roll(0));
    Part { tip: Tip::Blade, blade: Some(blade), long_cells: blade.long_cells, wide_over_long: 2.0 * blade.half_wide_cells / blade.long_cells, kg_per_square_metre: leaf_kg_per_square_metre(b.t.hoard), kg_per_cubic_metre: if wet { SOAKED_TISSUE } else { DRY_TISSUE }, grew_on: GrewOn::Limb { leaves: Leafage::of(b), roll: roll(1) }, cut: b.t.form.cut }
}

fn head_of(sort: &Sort, sprig: &Sprig, wet: bool) -> Part {
    let size = sprig.head_cells(sort);
    let (long_over_size, wide_over_long) = match sort.tip { Tip::Blade | Tip::Bare => (3.2, 0.47), Tip::Star => (3.4, 1.0), Tip::Cap => (3.6, 0.56), Tip::Bead => (2.0, 1.0) };
    let tissue = if wet { SOAKED_TISSUE } else if sort.tip == Tip::Bead { RIPE_TISSUE } else { DRY_TISSUE };
    Part { tip: sort.tip, blade: None, long_cells: long_over_size * size, wide_over_long, kg_per_square_metre: PETAL_KG_PER_SQUARE_METRE, kg_per_cubic_metre: tissue, grew_on: GrewOn::meadow(sort), cut: sort.form.cut }
}

fn sources(g: &Ground, life: &Life, flow: &Flow) -> Vec<Source> {
    let mut all: Vec<Source> = vec![];
    let wet = |x: f32, y: f32| inside(x, y) && medium_at(g, x, y) == WATER_KG_PER_CUBIC_METRE;
    for (i, b) in life.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.walk.is_none()) {
        for (k, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air && inside(n.x, n.y)) {
            let dry = flow.dry_in(i, k);
            let turn = n.dir.1.atan2(n.dir.0);
            if bears_blades(b, n) {
                let roll = |salt: i64| hash(g.seed ^ 0x5EB ^ (i as u64) << 32, k as i64, salt);
                all.push(Source { bearer: Bearer::Limb(i, k), borne: borne_by(b, n, wet(n.x, n.y)) as f32, on: Some((i, k)), part: blade_of(g, b, n, wet(n.x, n.y), roll), x: n.x, y: n.y, turn, rate: SHARE_OF_ITS_BLADES_A_DRY_LIMB_LETS_GO_EACH_SECOND * borne_by(b, n, wet(n.x, n.y)) as f32 * dry.sq(), uneven: 0.15 });
            }
            let pod = n.inner.organ[POD];
            if pod > 0.15 {
                all.push(Source { bearer: Bearer::MakesMore, borne: f32::INFINITY, on: Some((i, k)), part: Part { tip: Tip::Bead, blade: None, long_cells: 0.8 * pod.sqrt() * n.s.powf(0.6), wide_over_long: 0.8, kg_per_square_metre: 0.0, kg_per_cubic_metre: RIPE_TISSUE, grew_on: GrewOn::Pod { hue: b.t.form.hue }, cut: 0.0 }, x: n.x, y: n.y, turn, rate: PODS_LET_GO_EACH_SECOND * pod.min(1.0), uneven: 0.2 });
            }
        }
    }
    for (tree, f) in g.small.foliage.iter().enumerate() { for (k, t) in f.twigs.iter().enumerate() {
        let roll = |salt: i64| hash(g.seed ^ 0x5EC, k as i64, salt);
        let leaf = Part { tip: Tip::Blade, blade: None, long_cells: f.leaf.long_cells * (0.55 + 0.75 * roll(0)), wide_over_long: f.leaf.wide_over_long, kg_per_square_metre: leaf_kg_per_square_metre(1.0 - f.leaf.hang), kg_per_cubic_metre: DRY_TISSUE, grew_on: GrewOn::Tree { hue: f.leaf.hue, roll: roll(1) }, cut: f.leaf.cut };
        all.push(Source { bearer: Bearer::Tree(tree), borne: f.leaf.each, on: None, part: leaf, x: t.x, y: t.y, turn: t.turn, rate: LEAVES_LET_GO_EACH_SECOND_BY_A_DRY_TWIG * f.leaf.each * flow.dry_at((t.x, t.y)).cube(), uneven: 0.0 });
    } }
    for s in g.small.sprigs.iter().filter(|s| s.tall > SHORTEST_SPRIG_THAT_SHEDS_CELLS && !s.face) {
        let (sort, heads) = (&g.small.sorts[s.sort], &g.small.shapes[s.sort][s.shape].tips);
        if sort.tip == Tip::Bare { continue; }
        let dry = 1.0 - g.water_cap[at((s.x.max(1.0) as usize).min(W - 2), (s.y.max(1.0) as usize).min(H - 2))].min(1.0);
        for (x, y, turn) in heads {
            let (px, py) = s.place((*x, *y), 0.0);
            all.push(Source { bearer: Bearer::Meadow(s.sort), borne: 1.0, on: None, part: head_of(sort, s, wet(px, py)), x: px, y: py, turn: turn + s.up.0.atan2(-s.up.1), rate: TIPS_LET_GO_EACH_SECOND_BY_A_DRY_SPRIG * dry / heads.len() as f32, uneven: 0.0 });
        }
    }
    for (n, f) in g.net.fruits.iter().enumerate() {
        let (x, y) = f.stalk(g.seed, n, 1.0);
        let down = Part { tip: Tip::Bead, blade: None, long_cells: 0.35 + 0.004 * f.size, wide_over_long: 1.0, kg_per_square_metre: 0.0, kg_per_cubic_metre: DOWNY_TISSUE, grew_on: GrewOn::Web { hue: g.net.kinds[f.kind].form.hue }, cut: 0.0 };
        let head = 0.22 * f.size;
        for side in [-1.0, -0.3, 0.3, 1.0] { all.push(Source { bearer: Bearer::MakesMore, borne: f32::INFINITY, on: None, part: down, x: x + side * head, y: y + 0.2 * head, turn: 0.0, rate: 0.25 * DOWN_LET_GO_EACH_SECOND_BY_A_FRUIT_ONE_CELL_TALL * f.size, uneven: 0.3 }); }
    }
    all.retain(|s| s.rate > 0.0 && inside(s.x, s.y) && g.open(at(s.x as usize, s.y as usize)));
    all
}

struct Swaying { poses: Vec<Life>, round_seconds: f32 }

impl Swaying {
    fn of(g: &Ground, life: &Life, wind: &Wind, round_seconds: f32) -> Self {
        let swings = life.swings(g, wind, round_seconds);
        Swaying { poses: (0..POSES_IN_A_ROUND).map(|k| swings.at(k as f32 * round_seconds / POSES_IN_A_ROUND as f32)).collect(), round_seconds }
    }

    fn at(&self, from: &Source, sec: f32) -> (f32, f32) {
        let Some((body, node)) = from.on else { return (from.x, from.y) };
        let along = (sec / self.round_seconds).rem_euclid(1.0) * POSES_IN_A_ROUND as f32;
        let place = |k: usize| { let n = &self.poses[k % POSES_IN_A_ROUND].bodies[body].n[node]; (n.x, n.y) };
        let (a, b, u) = (place(along as usize), place(along as usize + 1), along.fract());
        (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
    }
}

impl Shed {
    pub fn of(g: &Ground, life: &Life, flow: &Flow, wind: &Wind, seed: u64, round_seconds: f32) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EAF);
        let from = sources(g, life, flow);
        let swaying = Swaying::of(g, life, wind, round_seconds);
        let rate: f32 = from.iter().map(|s| s.rate).sum();
        let count = ((rate * round_seconds) as usize).min(MOST_IN_ONE_ROUND);
        let mut left: BTreeMap<Bearer, f32> = BTreeMap::new();
        for s in &from { *left.entry(s.bearer).or_default() += s.borne; }
        let flakes = (0..count).filter_map(|_| {
            let mut roll = rng.unit() * rate;
            let s = from.iter().find(|s| { roll -= s.rate; roll <= 0.0 }).unwrap_or(&from[from.len() - 1]);
            let leaves_at = rng.unit() * round_seconds;
            let times = rng.range(1.0 - s.uneven, 1.0 + s.uneven);
            let part = Part { long_cells: s.part.long_cells * times, blade: s.part.blade.map(|b| b.grown(times)), kg_per_square_metre: s.part.kg_per_square_metre * rng.range(LIGHTEST_AND_HEAVIEST_OF_ONE_SORT.0, LIGHTEST_AND_HEAVIEST_OF_ONE_SORT.1), ..s.part };
            let (path, lands) = fall(g, wind, &swaying, &part, s, leaves_at, &mut rng);
            let flake = Flake { bearer: s.bearer, part, path, leaves_at, lands };
            let still_borne = left.get_mut(&s.bearer)?;
            let taken = (Self::seconds_seen(&flake) / round_seconds).ceil();
            if *still_borne < taken { return None; }
            *still_borne -= taken;
            Some(flake)
        }).collect();
        Shed { flakes, round_seconds, metres_per_cell: metres_per_cell(g) }
    }

    pub fn at(&self, sec: f32) -> Vec<Seen<'_>> {
        let mut seen = Vec::new();
        for f in &self.flakes {
            let (falls, whole) = (Self::seconds_in_the_air(f), Self::seconds_seen(f));
            let mut age = (sec - f.leaves_at).rem_euclid(self.round_seconds);
            while age < whole {
                let along = age.min(falls) * STEPS_PER_SECOND;
                let k = (along as usize).min(f.path.len() - 1);
                let (a, b, u) = (f.path[k], f.path[(k + 1).min(f.path.len() - 1)], along - k as f32);
                let mix = |a: f32, b: f32| a + (b - a) * u;
                let cover = (age / 0.3).min(if f.lands { (whole - age) / FADES_SECONDS } else { 1.0 }).clamp(0.0, 1.0);
                seen.push(Seen { flake: f, pose: Pose { x: mix(a.x, b.x), y: mix(a.y, b.y), turn: mix(a.turn, b.turn), faces: mix(a.faces, b.faces) }, cover, dried: ((age - falls) / REST_SECONDS).clamp(0.0, 1.0) });
                age += self.round_seconds;
            }
        }
        seen
    }

    fn seconds_seen(f: &Flake) -> f32 { Self::seconds_in_the_air(f) + if f.lands { REST_SECONDS } else { 0.0 } }

    fn seconds_in_the_air(f: &Flake) -> f32 { (f.path.len() - 1) as f32 / STEPS_PER_SECOND }

    pub fn tell(&self) -> String {
        let of = |fall: Fall| self.flakes.iter().filter(|f| f.part.fall_in(AIR_KG_PER_CUBIC_METRE, self.metres_per_cell) == fall).count();
        let shapes: Vec<String> = [Tip::Blade, Tip::Star, Tip::Cap, Tip::Bead].iter().map(|tip| {
            let mut own: Vec<&Flake> = self.flakes.iter().filter(|f| f.part.tip == *tip).collect();
            let aloft = own.iter().map(|f| Self::seconds_in_the_air(f)).sum::<f32>() / self.round_seconds;
            own.sort_by(|a, b| a.part.long_cells.total_cmp(&b.part.long_cells));
            let middle = own.get(own.len() / 2).map_or(0.0, |f| f.part.long_cells);
            format!("{} {tip:?} {middle:.1} cells long, {aloft:.0} aloft at once", own.len())
        }).collect();
        let mut hundred: Vec<f32> = self.flakes.iter().filter(|f| f.part.tip == Tip::Blade && f.lands).filter_map(|f| {
            let loose = (HANGS_LOOSE_SECONDS * STEPS_PER_SECOND) as usize;
            let (from, to) = (f.path.get(loose)?, f.path.last()?);
            (to.y - from.y > 20.0).then(|| 100.0 * (Self::seconds_in_the_air(f) - loose as f32 / STEPS_PER_SECOND) / (to.y - from.y))
        }).collect();
        hundred.sort_by(f32::total_cmp);
        let tenth = |k: usize| hundred.get(hundred.len() * k / 10).copied().unwrap_or(0.0);
        let falls = format!("{} blades fell over 20 cells, 100 cells in {:.1} / {:.1} / {:.1} s", hundred.len(), tenth(1), tenth(5), tenth(9));
        format!("{} parts shed in a round: {} swing, {} tumble, {} drop or drift; {} come to rest; {}; {falls}", self.flakes.len(), of(Fall::Swings), of(Fall::Tumbles), of(Fall::Drops), self.flakes.iter().filter(|f| f.lands).count(), shapes.join("; "))
    }
}

fn lying_on(g: &Ground, x: f32, y: f32) -> f32 {
    let (nx, ny) = off_the_surface(g, x, y, 3);
    if (nx, ny) == (0.0, 0.0) { 0.0 } else { nx.atan2(-ny) }
}

fn fall(g: &Ground, wind: &Wind, swaying: &Swaying, part: &Part, from: &Source, leaves_at: f32, rng: &mut Rng) -> (Vec<Pose>, bool) {
    let (m, gravity) = (metres_per_cell(g), g.land.gravity());
    let blown = SHARE_OF_THE_WIND_NEAR_THE_GROUND * AIR_METRES_PER_SECOND_IN_A_FRESH_BREEZE / m;
    let fastest = MOST_OF_A_GUSTS_SPEED * wind.slowest_gust_cells_per_second();
    let (phase, way, roll) = (rng.range(0.0, TAU), if rng.unit() < 0.5 { -1.0 } else { 1.0 }, rng.range(0.10, 0.35));
    let glides = rng.range(-GLIDES_AT_MOST_FOR_EACH_CELL_FALLEN, GLIDES_AT_MOST_FOR_EACH_CELL_FALLEN);
    let ((mut x, mut y), mut aside) = (swaying.at(from, leaves_at), 0.0f32);
    let (mut along, mut down) = (0.0f32, 0.0f32);
    let mut path = vec![];
    for k in 0..(HANGS_LOOSE_SECONDS * STEPS_PER_SECOND) as usize {
        let age = k as f32 / STEPS_PER_SECOND;
        (x, y) = swaying.at(from, leaves_at + age);
        path.push(Pose { x, y, turn: from.turn + 0.35 * (age / HANGS_LOOSE_SECONDS) * (TAU * 2.6 * age + phase).sin(), faces: 0.8 });
    }
    if !inside(x, y) { return (path, false); }
    let let_go = path.len() as f32 / STEPS_PER_SECOND;
    for k in 0..(LONGEST_FALL_SECONDS * STEPS_PER_SECOND) as usize {
        let (step, age) = (1.0 / STEPS_PER_SECOND, k as f32 / STEPS_PER_SECOND);
        let medium = medium_at(g, x, y);
        let steady = part.metres_per_second_in(medium, m, gravity) / m;
        let settles = (step * METRES_PER_SECOND_SQUARED * gravity / (steady.abs() * m).max(0.05)).min(1.0);
        let sheltered = 1.0 - 0.9 * g.shut[at(x as usize, y as usize)];
        let air = if medium > AIR_KG_PER_CUBIC_METRE { 0.0 } else { let v = blown * sheltered * wind.at(x, leaves_at + let_go + age); v / (1.0 + v / fastest) };
        along += (air - along) * settles;
        down += (steady - down) * settles;
        let turns = (BEATS_FOR_EACH_LENGTH_FALLEN * steady.abs() / part.long_cells).min(FASTEST_TURNS_PER_SECOND);
        let swing = TAU * turns * age + phase;
        let loose = (age / 0.6).min(1.0);
        let (next_aside, turn, drops) = match part.fall_in(medium, m) {
            Fall::Swings => (glides * steady.abs() * age + LENGTHS_SWUNG_TO_EACH_SIDE * part.long_cells * swing.sin(), -WIDEST_SWING_RADIANS * swing.sin(), 0.75 + 0.5 * swing.cos().sq()),
            Fall::Tumbles => (way * 0.45 * steady.abs() * age, way * swing, 1.0 - 0.25 * (2.0 * swing).cos()),
            Fall::Drops => (0.0, from.turn, 1.0),
        };
        if k == 0 { aside = next_aside; }
        let (dx, dy) = (along * step + (next_aside - aside) * loose, down * drops * step);
        aside = next_aside;
        let turn = if part.fall_in(medium, m) == Fall::Tumbles { from.turn + turn - way * phase } else { from.turn + (turn - from.turn) * loose };
        let faces = 0.22 + 0.78 * (TAU * roll * turns.max(0.3) * age + phase).sin().abs();
        let pieces = dx.hypot(dy).ceil().max(1.0) as usize;
        for _ in 0..pieces {
            let (nx, ny) = (x + dx / pieces as f32, y + dy / pieces as f32);
            if nx < 1.0 || ny < 1.0 || nx >= W as f32 - 1.0 || ny >= H as f32 - 1.0 { return (path, false); }
            let i = at(nx as usize, ny as usize);
            let floats = medium < WATER_KG_PER_CUBIC_METRE && g.cell[i] == Cell::Water && part.kg_per_cubic_metre < WATER_KG_PER_CUBIC_METRE;
            if g.solid(i) || floats {
                path.push(Pose { x: nx, y: ny, turn: if floats { 0.0 } else { lying_on(g, nx, ny) }, faces: 0.5 });
                return (path, true);
            }
            (x, y) = (nx, ny);
        }
        path.push(Pose { x, y, turn, faces });
    }
    (path, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::law::Rates;

    struct Shedding { bodies: usize, from: Vec<Source>, shed: Shed }

    static WORLDS: crate::tests::GrownOnce<Shedding> = crate::tests::GrownOnce::new();

    fn world(seed: u64) -> &'static Shedding {
        use crate::flow::tests::{grow, world, SEEDS_KEPT_WHOLE};
        WORLDS.world(seed, || if SEEDS_KEPT_WHOLE.contains(&seed) { shed_by(world(seed)) } else { shed_by(&grow(seed)) })
    }

    fn shed_by((g, life, _, flow): &crate::flow::tests::Joined) -> Shedding {
        Shedding { bodies: life.bodies.len(), from: sources(g, life, flow), shed: Shed::of(g, life, flow, &Wind::of(g, 8.0), g.seed, 8.0) }
    }

    const CELL_METRES: f32 = 0.03;

    fn blade(long_cells: f32, kg_per_square_metre: f32) -> Part { Part { tip: Tip::Blade, blade: None, long_cells, wide_over_long: 0.4, kg_per_square_metre, kg_per_cubic_metre: DRY_TISSUE, grew_on: GrewOn::Web { hue: 0.0 }, cut: 0.0 } }

    #[test]
    fn shed_parts_ride_the_wind_down_and_a_film_of_them_closes_on_itself() {
        let Shedding { shed, .. } = world(5);
        println!("{}", shed.tell());
        assert!(shed.flakes.len() > 20, "{}", shed.flakes.len());
        let end = |f: &Flake| f.path[f.path.len() - 1];
        let dry: Vec<&Flake> = shed.flakes.iter().filter(|f| f.path.len() > 20 && f.part.kg_per_cubic_metre == DRY_TISSUE).collect();
        assert!(dry.iter().all(|f| end(f).y > f.path[0].y));
        let drift: f32 = dry.iter().map(|f| end(f).x - f.path[0].x).sum();
        assert!(drift > 0.0, "{drift}");
        let (first, last) = (shed.at(0.0), shed.at(8.0));
        assert_eq!(first.len(), last.len());
        assert!(first.iter().zip(&last).all(|(a, b)| (a.pose.x - b.pose.x).hypot(a.pose.y - b.pose.y) < 0.05));
    }

    #[test]
    fn leaves_in_the_air_never_ride_one_gust_into_a_column() {
        const WORLDS: u64 = 40;
        const MOST_WORLDS_OVER_THE_LIMIT: usize = 1;
        let worst = crate::tests::in_many_worlds(WORLDS, |seed| {
            let Shedding { shed, .. } = world(seed);
            (0..8).map(|sec| {
                let mut across = vec![0usize; W / 3 + 1];
                for Seen { flake, pose, .. } in shed.at(sec as f32) { if !flake.lies_still_at(&pose) && (pose.x - flake.path[0].x).abs() > 40.0 { across[pose.x as usize / 3] += 1; } }
                (across.iter().copied().max().unwrap_or(0), across.iter().sum::<usize>())
            }).max_by_key(|w| w.0).expect("a second")
        });
        println!("world, most drifting parts in 3 cells, all drifting: {worst:?}");
        let limit = |all: usize| 12 + all / 25;
        let over: Vec<_> = worst.iter().filter(|(_, (most, all))| *most >= limit(*all)).collect();
        assert!(worst.iter().any(|(_, (_, all))| *all > 40) && over.len() <= MOST_WORLDS_OVER_THE_LIMIT, "{over:?}");
        assert!(worst.iter().all(|(_, (most, all))| *most < 2 * limit(*all)), "{over:?}");
    }

    #[test]
    fn a_blade_lets_go_only_where_one_grows() {
        let (g, life, _, _) = crate::flow::tests::world(5);
        let from = &world(5).from;
        let blades: Vec<(usize, usize)> = from.iter().filter(|s| s.part.tip == Tip::Blade).filter_map(|s| s.on).collect();
        assert!(!blades.is_empty() && blades.iter().all(|(b, n)| life.bodies[*b].n[*n].fringe > 0.06 && bears_blades(&life.bodies[*b], &life.bodies[*b].n[*n])));
        let swaying = Swaying::of(g, life, &Wind::of(g, 8.0), 8.0);
        for s in from.iter().filter(|s| s.on.is_some()) { let (a, z) = (swaying.at(s, 0.0), swaying.at(s, 8.0)); assert!((a.0 - z.0).hypot(a.1 - z.1) < 0.01); }
    }

    #[test]
    fn what_falls_and_lies_is_never_more_than_its_bearer_bore() {
        let seen: usize = crate::tests::in_many_worlds(16, |seed| {
            let Shedding { from, shed, .. } = world(seed);
            let mut bore: BTreeMap<Bearer, f32> = BTreeMap::new();
            for s in from { *bore.entry(s.bearer).or_default() += s.borne; }
            (0..8).map(|sec| {
                let mut gone: BTreeMap<Bearer, f32> = BTreeMap::new();
                for s in shed.at(sec as f32) { *gone.entry(s.flake.bearer).or_default() += 1.0; }
                for (bearer, many) in &gone { assert!(*many <= bore[bearer], "world {seed}: {bearer:?} lost {many} of {}", bore[bearer]); }
                gone.keys().filter(|b| matches!(b, Bearer::Limb(..))).count()
            }).sum::<usize>()
        }).into_iter().map(|w| w.1).sum();
        assert!(seen > 100, "{seen}");
    }

    #[test]
    fn leaves_fall_from_the_whole_width_of_a_crown() {
        let spread = |x: &[f32]| { let mean = x.iter().sum::<f32>() / x.len() as f32; (x.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / x.len() as f32).sqrt() };
        let crowns: Vec<f32> = crate::tests::in_many_worlds(24, |seed| {
            let Shedding { bodies, from, shed } = world(seed);
            (0..*bodies).filter_map(|body| {
                let limbs: Vec<f32> = from.iter().filter(|s| matches!(s.bearer, Bearer::Limb(b, _) if b == body)).map(|s| s.x).collect();
                let fell: Vec<f32> = shed.flakes.iter().filter(|f| matches!(f.bearer, Bearer::Limb(b, _) if b == body)).map(|f| f.path[0].x).collect();
                (limbs.len() > 7 && fell.len() > 11 && spread(&limbs) > 3.0).then(|| spread(&fell) / spread(&limbs))
            }).collect::<Vec<_>>()
        }).into_iter().flat_map(|w| w.1).collect();
        let wide = crowns.iter().filter(|c| **c > 0.5).count();
        println!("{wide} of {} crowns shed over at least half their width", crowns.len());
        assert!(crowns.len() > 5 && wide * 10 >= crowns.len() * 8, "{crowns:?}");
    }

    #[test]
    fn weight_and_shape_alone_decide_how_a_part_comes_down() {
        let falls = |p: Part| p.fall_in(AIR_KG_PER_CUBIC_METRE, CELL_METRES);
        assert_eq!(falls(blade(4.0, 0.06)), Fall::Swings);
        assert_eq!(falls(blade(1.0, 0.30)), Fall::Tumbles);
        let speed = |p: Part| p.metres_per_second_in(AIR_KG_PER_CUBIC_METRE, CELL_METRES, 1.0);
        let pod = Part { tip: Tip::Bead, kg_per_cubic_metre: RIPE_TISSUE, ..blade(2.0, 0.0) };
        let down = Part { kg_per_cubic_metre: DOWNY_TISSUE, ..pod };
        assert_eq!(falls(pod), Fall::Drops);
        assert!(speed(down) < 0.5 * speed(blade(4.0, 0.06)) && speed(blade(4.0, 0.06)) < 0.3 * speed(pod));
    }

    #[test]
    fn a_large_leaf_falls_no_faster_than_a_small_one_of_the_same_stuff() {
        let speed = |cells: f32| blade(cells, leaf_kg_per_square_metre(0.3)).metres_per_second_in(AIR_KG_PER_CUBIC_METRE, CELL_METRES, 1.0);
        assert_eq!(speed(2.0), speed(20.0));
        assert!((0.5..1.5).contains(&speed(4.0)), "{} metres a second", speed(4.0));
    }

    #[test]
    fn dry_tissue_floats_and_ripe_tissue_sinks() {
        let in_water = |p: Part| p.metres_per_second_in(WATER_KG_PER_CUBIC_METRE, CELL_METRES, 1.0);
        assert!(in_water(blade(4.0, 0.1)) < 0.0 && in_water(Part { kg_per_cubic_metre: SOAKED_TISSUE, ..blade(4.0, 0.1) }) > 0.0);
    }

    #[test]
    fn a_sprig_drops_the_same_head_it_bears() {
        let mut g = crate::tests::plain_ground(833).clone();
        let mut life = Life::seed(&g, 833, 20);
        life.step(&mut g, &Rates::default(), 833);
        let from = sources(&g, &life, &Flow::of(&g, &life, &[]));
        let bears = |s: &Source| g.small.sprigs.iter().any(|p| {
            let sort = &g.small.sorts[p.sort];
            sort.tip == s.part.tip && GrewOn::meadow(sort) == s.part.grew_on && g.small.shapes[p.sort][p.shape].tips.iter().any(|t| { let q = p.place((t.0, t.1), 0.0); (q.0 - s.x).hypot(q.1 - s.y) < 0.01 })
        });
        let heads: Vec<&Source> = from.iter().filter(|s| s.on.is_none() && matches!(s.part.tip, Tip::Star | Tip::Cap)).step_by(7).collect();
        assert!(heads.iter().all(|s| bears(s)), "{} heads", heads.len());
    }

    #[test]
    fn wear_lands_on_solid_ground_and_downwind() {
        let g = crate::tests::plain_ground(5);
        let open: Vec<usize> = (0..N / 2).step_by(997).filter(|i| g.cell[*i] == Cell::Air && i % W > 4 && i % W < W / 2).collect();
        let lands: Vec<(usize, usize)> = open.iter().map(|i| (*i, where_wear_lands(g, 1.0, *i))).filter(|(_, l)| g.solid(*l)).collect();
        assert!(lands.len() * 2 > open.len(), "{} of {}", lands.len(), open.len());
        assert!(lands.iter().all(|(i, l)| l % W >= i % W));
        assert!(lands.iter().any(|(i, l)| l % W > i % W + 5));
    }
}
