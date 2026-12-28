use crate::body::Form;
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::growth::{self, Habit};
use crate::history::{blur, Made};
use crate::law::{adapt, Powers};
use crate::rng::{hash, Rng, noise};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

const GW: usize = W / 2;
const GH: usize = H / 2;
const GN: usize = GW * GH;
const THICKEST_CORD_CELLS: f32 = 3.2;
const FEWEST_KINDS: usize = 3;
const FOOD_FOR_THREE_KINDS_OVER_FOOD_FOR_TWO: f32 = 1.6;
const MOST_KINDS: usize = 6;
const DRAWS_PER_KIND: usize = 24;
const ROUNDS_TO_SETTLE: usize = 5;
const MOST_FRUITS: usize = 70;
const LEAST_FOOD: usize = 12;
const MOST_PLACES_TO_SURFACE: f32 = 7.0;
const FARTHEST_WORTH_A_MEAL: u32 = 64 * 900;
const FARTHEST_WORTH_SURFACING: u32 = 64 * 9000;
const PLACES_TRIED_PER_SHOOT: usize = 10;
const DEPTH_BELOW_THE_SURFACE_CELLS: usize = 5;
const SMALLEST_SURFACE_FRUIT_CELLS: f32 = 7.0;
const LARGEST_SURFACE_FRUIT_CELLS: f32 = 130.0;
const RICHNESS_OF_WOOD: f32 = 0.55;
const PULLS_TO_DRAW_TAUT: usize = 24;
const ROOM_LEFT_BESIDE_OTHERS: f32 = 0.12;

type Borne = BTreeMap<(usize, usize), f32>;

#[derive(Clone, Default)]
pub struct Net { pub threads: Vec<Thread>, pub fruits: Vec<Fruit>, pub kinds: Vec<Kind> }

#[derive(Clone)]
pub struct Thread { pub a: (f32, f32), pub b: (f32, f32), pub r: f32, pub kind: usize }

#[derive(Clone)]
pub struct Fruit { pub x: f32, pub y: f32, pub off_wall: (f32, f32), pub size: f32, pub kind: usize }

impl Fruit {
    pub fn stalk(&self, seed: u64, n: usize, v: f32) -> (f32, f32) {
        let up = if self.off_wall.1 > 0.4 { 1.0 } else { -1.0 };
        let (lean, tall) = ((hash(seed ^ 0x3EC, n as i64, 1) - 0.5) * 0.8, self.size);
        (self.x + self.off_wall.0 * tall * v * (1.0 - 0.6 * v) + lean * tall * 0.4 * v * v, self.y + self.off_wall.1 * tall * v * (1.0 - 0.6 * v) + up * tall * 0.6 * v * v)
    }

    pub fn thin(&self, form: &Form) -> f32 { (self.size * (0.025 + 0.05 * form.tuft)).max(0.22) }
}

#[derive(Clone, Copy, Debug)]
pub struct Foot { pub at: (f32, f32), pub r: f32, pub reach: f32, pub only: Option<usize>, pub of: usize, pub most_of_one: usize, pub way: (f32, f32) }

#[derive(Clone, Copy, Debug)]
pub struct Tastes { pub caves: f32, pub soil: f32, pub cracks: f32, pub rock: f32, pub wood: f32 }

#[derive(Clone, Copy)]
pub struct Kind { pub form: Form, pub habit: Habit, pub tastes: Tastes, pub gathers: f32, pub hubs: usize, pub winds: f32, pub fruitful: f32, pub many_small: f32 }

impl Kind {
    fn born(rng: &mut Rng) -> Self {
        let form = Form::born(rng);
        let habit = Habit::born(rng);
        let mut taste = || 0.08 + 1.2 * rng.unit().sq();
        let tastes = Tastes { caves: taste(), soil: taste(), cracks: taste(), rock: 0.4 * taste(), wood: taste() };
        Kind { form, habit, tastes, gathers: rng.range(0.30, 0.95), hubs: 1 + (6.0 * rng.unit().sq()) as usize, winds: rng.unit(), fruitful: rng.unit(), many_small: rng.unit() }
    }

    fn unlike(&self, o: &Self) -> f32 {
        let hue = (self.form.hue - o.form.hue).abs();
        let (a, b) = (self.tastes, o.tastes);
        self.habit.unlike(&o.habit) + 3.0 * hue.min(1.0 - hue) + (self.gathers - o.gathers).abs() + (self.many_small - o.many_small).abs() + 0.2 * self.hubs.abs_diff(o.hubs) as f32
            + 0.8 * ((a.caves - b.caves).abs() + (a.soil - b.soil).abs() + (a.cracks - b.cracks).abs() + (a.wood - b.wood).abs())
    }

    fn of_world(rng: &mut Rng) -> Vec<Self> {
        let many = FEWEST_KINDS + ((MOST_KINDS + 1 - FEWEST_KINDS) as f32 * rng.unit()) as usize;
        let mut kinds = vec![Kind::born(rng)];
        while kinds.len() < many {
            let apart = |k: &Kind| kinds.iter().map(|o| k.unlike(o)).fold(f32::MAX, f32::min);
            let next = (0..DRAWS_PER_KIND).map(|_| Kind::born(rng)).max_by(|a, b| apart(a).total_cmp(&apart(b))).expect("at least one draw");
            kinds.push(next);
        }
        kinds
    }
}

fn home(i: usize) -> usize { at((i % GW * 2).clamp(1, W - 2), (i / GW * 2).clamp(1, H - 2)) }
fn spot(x: f32, y: f32) -> usize { at((x.max(1.0) as usize).min(W - 2), (y.max(1.0) as usize).min(H - 2)) }
fn below_open_ground(g: &Ground, i: usize) -> bool { i > (DEPTH_BELOW_THE_SURFACE_CELLS + 3) * W && g.solid(i) && (1..=DEPTH_BELOW_THE_SURFACE_CELLS + 2).any(|d| matches!(g.cell[i - d * W], Cell::Air | Cell::Water) && !g.under[i - d * W]) }
fn beside_cave(g: &Ground, i: usize) -> bool { i > 3 * W && i + 3 * W < N && [i - 2, i + 2, i - 2 * W, i + 2 * W].iter().any(|n| g.open(*n) && g.under[*n]) }

fn food_carried(borne: &Borne, n: usize) -> f32 { borne.iter().filter(|((a, b), _)| *a == n || *b == n).map(|(_, f)| *f).fold(0.0, f32::max) }

impl Net {
    pub fn grow(g: &mut Ground, seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x3E7);
        let kinds = Kind::of_world(&mut rng);
        let food_each = ((90.0 + rng.unit() * 110.0) * (kinds.len() as f32 / FEWEST_KINDS as f32).sqrt() * FOOD_FOR_THREE_KINDS_OVER_FOOD_FOR_TWO / kinds.len() as f32) as usize;
        let mut net = Net { kinds, ..Net::default() };
        let mut held = vec![false; GN];
        for which in 0..net.kinds.len() { net.spread(g, seed ^ (which as u64) << 32, which, food_each, &mut held); }
        net.give_light_and_food(g);
        net
    }

    pub fn grow_toward(&mut self, solid: impl Fn(f32, f32) -> bool, seed: u64, feet: &[Foot]) -> Vec<Option<usize>> {
        const BLOCK_CELLS: f32 = 16.0;
        const PIECE_CELLS: f32 = 1.6;
        const LEAST_SHARE_IN_THE_GROUND: f32 = 0.6;
        const CORDS_TRIED: usize = 24;
        const LEAST_REACH_OVER_A_THICK_CORD: f32 = 4.0;
        const STRAIGHT_OUT_OF_THE_FOOT: f32 = 0.35;
        const ALONG_THE_CORD_IT_JOINS: f32 = 0.35;
        const WANDERS_OVER_LONG: f32 = 0.16;
        const BENDS_ON_THE_WAY: f32 = 2.5;
        const WIDTH_LEFT_WHERE_IT_JOINS: f32 = 0.8;
        let block = |p: (f32, f32)| ((p.0 / BLOCK_CELLS).floor() as i32, (p.1 / BLOCK_CELLS).floor() as i32);
        let mut near: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (n, t) in self.threads.iter().enumerate() { near.entry(block(t.a)).or_default().push(n); }
        let mut grown = vec![];
        let mut kept: BTreeMap<usize, usize> = BTreeMap::new();
        let met = feet.iter().map(|f| {
            if kept.get(&f.of).is_some_and(|k| *k >= f.most_of_one) { return None; }
            let (bx, by) = block(f.at);
            let round = (f.reach / BLOCK_CELLS).ceil() as i32;
            let far = |n: usize| { let t = &self.threads[n]; (t.a.0 - f.at.0).hypot(t.a.1 - f.at.1) - LEAST_REACH_OVER_A_THICK_CORD * t.r };
            let mut close: Vec<(f32, usize)> = (by - round..=by + round).flat_map(|y| (bx - round..=bx + round).map(move |x| (x, y))).filter_map(|b| near.get(&b)).flatten().copied()
                .filter(|n| f.only.is_none_or(|k| k == self.threads[*n].kind) && far(*n) < f.reach).map(|n| (far(n), n)).collect();
            close.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let (r, kind, pieces, on) = close.into_iter().step_by(3).take(CORDS_TRIED).find_map(|(_, best)| {
            let (to, r, kind, cord) = { let t = &self.threads[best]; (t.a, t.r, t.kind, (t.b.0 - t.a.0, t.b.1 - t.a.1)) };
            let (dx, dy) = (to.0 - f.at.0, to.1 - f.at.1);
            let long = dx.hypot(dy);
            let pieces = (long / PIECE_CELLS).ceil().max(1.0) as usize;
            let own = 90.0 * hash(seed ^ 0x3EF, (f.at.0 * 8.0) as i64, (f.at.1 * 8.0) as i64);
            let at = f.at;
            let toward = |(x, y): (f32, f32), cells: f32| { let l = x.hypot(y).max(1e-3); (x / l * cells, y / l * cells) };
            let leaves = toward(f.way, STRAIGHT_OUT_OF_THE_FOOT * long);
            let along_the_cord = if cord.0 * dx + cord.1 * dy > 0.0 { (-cord.0, -cord.1) } else { cord };
            let joins = toward(along_the_cord, ALONG_THE_CORD_IT_JOINS * long);
            let (p, q) = ((at.0 + leaves.0, at.1 + leaves.1), (to.0 + joins.0, to.1 + joins.1));
            let on = move |k: usize| {
                let u = k as f32 / pieces as f32;
                if k == 0 { return at; }
                if k == pieces { return to; }
                let v = 1.0 - u;
                let mix = |a: f32, p: f32, q: f32, b: f32| v * v * v * a + 3.0 * v * v * u * p + 3.0 * v * u * u * q + u * u * u * b;
                let off = WANDERS_OVER_LONG * (std::f32::consts::PI * u).sin() * (2.0 * noise(seed ^ 0x3F0, own + BENDS_ON_THE_WAY * u, 0.5) - 1.0);
                (mix(at.0, p.0, q.0, to.0) - dy * off, mix(at.1, p.1, q.1, to.1) + dx * off)
            };
            let within = (0..=pieces).filter(|k| { let p = on(*k); solid(p.0, p.1) }).count();
            (within as f32 >= LEAST_SHARE_IN_THE_GROUND * pieces as f32).then_some((r, kind, pieces, on))
            })?;
            for k in 0..pieces { grown.push(Thread { a: on(k), b: on(k + 1), r: f.r + (WIDTH_LEFT_WHERE_IT_JOINS * r - f.r) * (k as f32 + 0.5) / pieces as f32, kind }); }
            *kept.entry(f.of).or_default() += 1;
            Some(kind)
        }).collect();
        self.threads.extend(grown);
        met
    }

    fn ease(g: &Ground, seed: u64, kind: &Kind, held: &[bool]) -> Vec<f32> {
        let t = kind.tastes;
        (0..GN).map(|n| {
            let i = home(n);
            let uneven = (0.45 + 1.1 * hash(seed ^ 0x3E8, n as i64, 0)).powf(0.4 + 2.2 * kind.winds);
            let beside_others = if held[n] { ROOM_LEFT_BESIDE_OTHERS } else { 1.0 };
            uneven * beside_others * match g.cell[i] {
                Cell::Air | Cell::Water => 0.0,
                Cell::Loose => t.soil,
                _ if matches!(g.matter(i).made, Made::Frozen | Made::Crystal) => 0.008,
                _ if g.matter(i).made == Made::Root => t.wood,
                _ if beside_cave(g, i) => t.caves,
                _ if g.enter(i) => t.cracks,
                _ => (0.04 + 0.25 * g.matter(i).leak) * (0.4 + t.rock),
            }
        }).collect()
    }

    fn find_food(g: &Ground, kind: &Kind, ease: &[f32], held: &[bool], most: usize, seed: u64) -> Vec<usize> {
        let mut food = vec![];
        for tries in 0..40_000u64 {
            if food.len() >= most { break; }
            let mut rng = Rng::new(seed ^ 0x3EB ^ (tries + 1) << 16);
            let n = (2 + (rng.unit() * (GH - 5) as f32) as usize) * GW + 2 + (rng.unit() * (GW - 5) as f32) as usize;
            if ease[n] <= 0.01 || held[n] { continue; }
            let i = home(n);
            let rich = if g.matter(i).made == Made::Root { RICHNESS_OF_WOOD * kind.tastes.wood.sq() } else if beside_cave(g, i) { 0.1 + 0.9 * kind.tastes.caves } else if g.cell[i] == Cell::Loose { 0.02 + 0.2 * kind.tastes.soil } else { 0.015 + 0.05 * kind.tastes.cracks };
            if rng.unit() < rich { food.push(n); }
        }
        food
    }

    fn places_to_surface(g: &Ground, ease: &[f32], held: &[bool], food: &[usize], rng: &mut Rng) -> Vec<usize> {
        let many = 1 + (MOST_PLACES_TO_SURFACE * rng.unit()) as usize;
        let apart = |a: usize, b: usize| (a % GW).abs_diff(b % GW) + (a / GW).abs_diff(b / GW);
        (0..many).filter_map(|_| {
            let tried: Vec<usize> = (0..PLACES_TRIED_PER_SHOOT).filter_map(|_| {
                let near = food[(rng.unit() * food.len() as f32) as usize % food.len()] % GW;
                let x = (near as f32 + 60.0 * (rng.unit() - 0.5)).clamp(3.0, GW as f32 - 4.0) as usize;
                (3..GH - 3).map(|y| y * GW + x).find(|n| below_open_ground(g, home(*n)) && ease[*n] > 0.0).filter(|n| !held[*n])
            }).collect();
            tried.into_iter().min_by_key(|n| food.iter().map(|f| apart(*f, *n)).min())
        }).collect()
    }

    fn spread(&mut self, g: &Ground, seed: u64, which: usize, most_food: usize, held: &mut [bool]) {
        let kind = self.kinds[which];
        let mut k = Self::ease(g, seed, &kind, held);
        let most_food = (most_food as f32 * (0.35 + 0.65 * kind.many_small) / (kind.hubs as f32).powf(0.35)) as usize;
        let mut food = Self::find_food(g, &kind, &k, held, most_food.max(LEAST_FOOD), seed);
        if food.len() < LEAST_FOOD { return; }
        let surfacing = Self::places_to_surface(g, &k, held, &food, &mut Rng::new(seed ^ 0x3ED));
        food.extend(&surfacing);
        let hub = |round: usize| food[(round % kind.hubs) * food.len() / kind.hubs];
        let mut borne = Borne::new();
        let mut scratch = CarryScratch::new();
        for round in 0..ROUNDS_TO_SETTLE.max(kind.hubs) {
            let flux = Self::carry(&k, &food, &surfacing, hub(round), None, &mut scratch);
            for i in 0..GN { if flux[i] > 0.0 { k[i] = adapt(k[i], flux[i] / food.len() as f32, 3.0, kind.gathers, 0.0); } }
        }
        for round in 0..kind.hubs { Self::carry(&k, &food, &surfacing, hub(round), Some(&mut borne), &mut scratch); }
        let zoom = g.zoom.clamp(0.6, 1.5);
        let places = Self::drawn_taut(g, seed, &borne);
        let share = 3.0 / kind.hubs as f32;
        self.threads.extend(borne.iter().map(|((a, b), f)| Thread { a: places[a], b: places[b], r: ((0.18 + 0.30 * (f * share).sqrt()) * kind.habit.stout.sqrt()).min(THICKEST_CORD_CELLS) * zoom.sqrt(), kind: which }));
        for n in places.keys() { for near in [*n, n + 3, n - 3, n + 3 * GW, n.saturating_sub(3 * GW)] { if near < GN { held[near] = true; } } }
        for n in food.iter().filter(|n| places.contains_key(n)) {
            let mut rng = Rng::of_place(seed ^ 0x3EC, ((*n % GW) as f32, (*n / GW) as f32));
            let sites = 14 + ((1300.0 - 1000.0 * kind.many_small) * rng.unit().cube()) as usize;
            let links = growth::grow(places[n], &kind.habit, sites, zoom, |x, y| Self::eaten_through(g, x, y), &mut rng);
            self.threads.extend(links.iter().map(|l| Thread { a: l.a, b: l.b, r: l.r, kind: which }));
        }
        self.bear_fruit(g, which, &borne, &surfacing, zoom, seed);
    }

    fn drawn_taut(g: &Ground, seed: u64, borne: &Borne) -> BTreeMap<usize, (f32, f32)> {
        let loose = |n: usize| ((n % GW * 2) as f32 + 2.2 * hash(seed ^ 0x3E9, n as i64, 0), (n / GW * 2) as f32 + 2.2 * hash(seed ^ 0x3EA, n as i64, 1));
        let mut node_to_idx: BTreeMap<usize, usize> = BTreeMap::new();
        let mut idx_to_node: Vec<usize> = Vec::new();
        let mut pos: Vec<(f32, f32)> = Vec::new();
        for &(a, b) in borne.keys() {
            for n in [a, b] {
                node_to_idx.entry(n).or_insert_with(|| {
                    let id = idx_to_node.len();
                    idx_to_node.push(n);
                    pos.push(loose(n));
                    id
                });
            }
        }
        let edges: Vec<(usize, usize, f32)> = borne.iter().map(|((a, b), f)| (node_to_idx[a], node_to_idx[b], *f)).collect();
        let mut pulls = vec![(0.0f32, 0.0f32, 0.0f32, 0u32); pos.len()];
        for _ in 0..PULLS_TO_DRAW_TAUT {
            pulls.fill((0.0, 0.0, 0.0, 0));
            for &(ia, ib, f) in &edges {
                let (pa, pb) = (pos[ia], pos[ib]);
                let to_a = &mut pulls[ia];
                *to_a = (to_a.0 + f * pb.0, to_a.1 + f * pb.1, to_a.2 + f, to_a.3 + 1);
                let to_b = &mut pulls[ib];
                *to_b = (to_b.0 + f * pa.0, to_b.1 + f * pa.1, to_b.2 + f, to_b.3 + 1);
            }
            for (idx, &(x, y, f, links)) in pulls.iter().enumerate() {
                if links <= 1 { continue; }
                let p = pos[idx];
                let next = (0.5 * (p.0 + x / f), 0.5 * (p.1 + y / f));
                if Self::eaten_through(g, next.0, next.1) { pos[idx] = next; }
            }
        }
        idx_to_node.into_iter().zip(pos).collect()
    }

    fn eaten_through(g: &Ground, x: f32, y: f32) -> bool {
        x > 3.0 && y > 3.0 && x < W as f32 - 4.0 && y < H as f32 - 4.0 && {
            let i = spot(x, y);
            g.solid(i) && !matches!(g.matter(i).made, Made::Frozen | Made::Crystal)
        }
    }

    fn bear_fruit(&mut self, g: &Ground, which: usize, borne: &Borne, surfacing: &[usize], zoom: f32, seed: u64) {
        let most = self.fruits.len() + (MOST_FRUITS as f32 * (0.15 + 0.85 * self.kinds[which].fruitful)) as usize / self.kinds.len();
        let mut busy: Vec<(f32, usize)> = borne.iter().map(|((a, _), f)| (*f, *a)).filter(|(_, a)| beside_cave(g, home(*a))).collect();
        busy.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let above: Vec<(f32, usize)> = surfacing.iter().map(|n| (food_carried(borne, *n), *n)).filter(|(f, _)| *f > 0.0).collect();
        let most = most + above.len();
        for (f, n, above) in above.into_iter().map(|(f, n)| (f, n, true)).chain(busy.into_iter().map(|(f, n)| (f, n, false))) {
            if self.fruits.len() >= most { break; }
            let (x, y) = ((home(n) % W) as f32 + 0.5, (home(n) / W) as f32 + 0.5);
            let (mut nx, mut ny) = (0.0f32, 0.0f32);
            for dy in -4..=4i32 { for dx in -4..=4i32 { if g.open(spot(x + dx as f32, y + dy as f32)) { nx += dx as f32; ny += dy as f32; } } }
            let l = nx.hypot(ny);
            if l < 6.0 { continue; }
            let (nx, ny) = (nx / l, ny / l);
            let Some(d) = (0..DEPTH_BELOW_THE_SURFACE_CELLS + 3).find(|d| g.open(spot(x + nx * *d as f32, y + ny * *d as f32))) else { continue };
            let (x, y) = (x + nx * d as f32, y + ny * d as f32);
            let room = (1..if above { 200 } else { 40 }).take_while(|d| g.open(spot(x + nx * *d as f32, y + ny * *d as f32))).count() as f32;
            let grown = hash(seed ^ 0x3EE, n as i64, 0);
            let size = if above { SMALLEST_SURFACE_FRUIT_CELLS * (LARGEST_SURFACE_FRUIT_CELLS / SMALLEST_SURFACE_FRUIT_CELLS).powf(grown.powf(1.4)) } else { (2.5 + 42.0 * grown.cube()) * (0.7 + 0.1 * f.sqrt()) * zoom }.min(room * 0.6);
            if size < 2.2 || self.fruits.iter().any(|o| (o.x - x).hypot(o.y - y) < 0.55 * (o.size + size)) { continue; }
            self.fruits.push(Fruit { x, y, off_wall: (nx, ny), size, kind: which });
        }
    }

    fn give_light_and_food(&self, g: &mut Ground) {
        const THINNEST_THAT_FEEDS_CELLS: f32 = 0.45;
        let mut lamp = vec![0.0f32; N];
        for t in self.threads.iter().filter(|t| t.r > THINNEST_THAT_FEEDS_CELLS) {
            let i = spot(t.a.0, t.a.1);
            g.dead[i] = (g.dead[i] + 0.28 * t.r).min(2.5);
            lamp[i] += 0.07 * t.r * g.shut[i];
        }
        for f in &self.fruits { lamp[spot(f.x + f.off_wall.0 * f.size * 0.7, f.y + f.off_wall.1 * f.size * 0.7)] += 0.35 * f.size * g.shut[spot(f.x, f.y)]; }
        for (v, l) in g.gleam.iter_mut().zip(blur(&lamp, W, H, 11)) { *v = (*v + l * 9.0).min(0.55); }
        g.dead_cap = g.dead.clone();
    }

    /// Everything found is carried to one hub by its easiest way; `sum` counts what each link bore.
    fn carry<'a>(k: &[f32], food: &[usize], surfacing: &[usize], hub: usize, mut sum: Option<&mut BTreeMap<(usize, usize), f32>>, sc: &'a mut CarryScratch) -> &'a [f32] {
        for &i in &sc.touched { sc.far[i] = u32::MAX; sc.next[i] = u32::MAX; sc.flux[i] = 0.0; }
        sc.touched.clear();
        sc.heap.clear();
        sc.far[hub] = 0;
        sc.touched.push(hub);
        sc.heap.push(Reverse((0u32, hub as u32)));
        let (mut waiting_food, mut waiting_surf) = (0usize, 0usize);
        for &f in food {
            let tag = if surfacing.contains(&f) { 2u8 } else { 1u8 };
            let prev = sc.wanted[f];
            if prev < tag {
                if prev == 1 { waiting_food -= 1; }
                sc.wanted[f] = tag;
                if tag == 2 { waiting_surf += 1; } else { waiting_food += 1; }
            }
        }
        let max_dist = if waiting_surf == 0 { FARTHEST_WORTH_A_MEAL } else { FARTHEST_WORTH_SURFACING.max(FARTHEST_WORTH_A_MEAL) };
        const STEPS: [(i64, i64, f32); 8] = [(-1, 0, 1.0), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0), (-1, -1, 1.41), (1, -1, 1.41), (-1, 1, 1.41), (1, 1, 1.41)];
        while let Some(Reverse((d, i))) = sc.heap.pop() {
            let i = i as usize;
            if d > sc.far[i] { continue; }
            if d > max_dist { break; }
            if d > FARTHEST_WORTH_A_MEAL && waiting_surf == 0 { break; }
            match sc.wanted[i] {
                1 => { waiting_food -= 1; if waiting_food == 0 && waiting_surf == 0 { break; } }
                2 => { waiting_surf -= 1; if (waiting_food == 0 || d > FARTHEST_WORTH_A_MEAL) && waiting_surf == 0 { break; } }
                _ => {}
            }
            let (ix, iy) = ((i % GW) as i64, (i / GW) as i64);
            for (dx, dy, l) in STEPS {
                let (a, b) = (ix + dx, iy + dy);
                if a < 1 || b < 1 || a >= GW as i64 - 1 || b >= GH as i64 - 1 { continue; }
                let n = b as usize * GW + a as usize;
                let kn = k[n];
                if kn == 0.0 { continue; }
                let cost = d + (l * 64.0 / kn) as u32 + 1;
                if cost < sc.far[n] {
                    if sc.far[n] == u32::MAX { sc.touched.push(n); }
                    sc.far[n] = cost;
                    sc.next[n] = i as u32;
                    sc.heap.push(Reverse((cost, n as u32)));
                }
            }
        }
        for &f in food { sc.wanted[f] = 0; }
        for f in food {
            if sc.far[*f] > if surfacing.contains(f) { FARTHEST_WORTH_SURFACING } else { FARTHEST_WORTH_A_MEAL } { continue; }
            let mut i = *f;
            while sc.next[i] != u32::MAX {
                let n = sc.next[i] as usize;
                sc.flux[i] += 1.0;
                if let Some(s) = sum.as_mut() { *s.entry((i.min(n), i.max(n))).or_insert(0.0) += 1.0; }
                i = n;
            }
        }
        &sc.flux
    }
}

struct CarryScratch {
    far: Vec<u32>,
    next: Vec<u32>,
    wanted: Vec<u8>,
    flux: Vec<f32>,
    touched: Vec<usize>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl CarryScratch {
    fn new() -> Self {
        CarryScratch {
            far: vec![u32::MAX; GN],
            next: vec![u32::MAX; GN],
            wanted: vec![0; GN],
            flux: vec![0.0; GN],
            touched: Vec::with_capacity(8192),
            heap: BinaryHeap::with_capacity(8192),
        }
    }
}
