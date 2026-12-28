use crate::ground::{at, Cell, Ground, H, W};
use crate::history::{Made, CW};
use crate::rng::{fbm, hash, Rng};
use crate::small::{off_the_surface, Small, Sprig};
use crate::traffic::{cell, node, settle_lazy, smoothed, way_from, Hub, Ways};
use std::collections::BTreeMap;

const MOST_LINES: f32 = 5.0;
const SHORTEST_CELLS: f32 = 0.8;
const LONGEST_OVER_SHORTEST: f32 = 7.0;
const NEAREST_MEAL_CELLS: f32 = 30.0;
const FARTHEST_MEAL_CELLS: f32 = 380.0;
const FEWEST_MEALS: usize = 5;
const TRIES_AT_A_NEST: usize = 6;
const BODY_LENGTHS_PER_SECOND: f32 = 2.6;
const STILL_ROUND_SECONDS: f32 = 8.0;
const PULLS_ON_A_TRAIL: usize = 6;
const SHARE_OF_PLACES_TAKEN: f32 = 0.72;

#[derive(Clone, Copy, Debug)]
pub struct Step { pub x: f32, pub y: f32, pub up: (f32, f32) }

#[derive(Clone, Debug)]
pub struct Trail { pub steps: Vec<Step>, pub load_hue: f32 }

#[derive(Clone, Debug)]
pub struct Line { pub long_cells: f32, pub parts: usize, pub pairs: usize, pub slim: f32, pub hue: f32, pub apart_over_long: f32, pub trails: Vec<Trail> }

#[derive(Clone, Copy, Debug)]
pub struct Crawler { pub x: f32, pub y: f32, pub up: (f32, f32), pub way: (f32, f32), pub walked: f32, pub load: Option<f32> }

#[derive(Clone, Default)]
pub struct Crawl { pub lines: Vec<Line> }

fn footing_at(g: &Ground, seed: u64, n: usize) -> f32 {
    let i = cell(n);
    let (x, y) = (i % CW, i / CW);
    if x < 4 || y < 4 || x >= W - 5 || y >= H - 5 { return 0.0; }
    let i = at(x, y);
    if !g.solid(i) { return 0.0; }
    let beside_air = (1..=2usize).any(|d| [i - d, i + d, i - d * W, i + d * W].iter().any(|n| g.cell[*n] == Cell::Air));
    if !beside_air && g.matter(i).made != Made::Root { return 0.0; }
    let uneven = 0.5 + fbm(seed ^ 0x522, x as f32 / 16.0, y as f32 / 16.0);
    if beside_air { uneven } else { 0.55 * uneven }
}

fn has_footing(g: &Ground, n: usize) -> bool {
    let i = cell(n);
    let (x, y) = (i % CW, i / CW);
    if x < 4 || y < 4 || x >= W - 5 || y >= H - 5 { return false; }
    let i = at(x, y);
    if !g.solid(i) { return false; }
    (1..=2usize).any(|d| [i - d, i + d, i - d * W, i + d * W].iter().any(|n| g.cell[*n] == Cell::Air)) || g.matter(i).made == Made::Root
}

fn on_the_surface(g: &Ground, (x, y): (f32, f32)) -> Step {
    let up = off_the_surface(g, x, y, 3);
    let solid = |d: f32| g.solid(at((x + up.0 * d).clamp(1.0, W as f32 - 2.0) as usize, (y + up.1 * d).clamp(1.0, H as f32 - 2.0) as usize));
    let out = if up == (0.0, 0.0) { 0.0 } else { (-16..=16).map(|d| 0.25 * d as f32).find(|d| !solid(*d)).unwrap_or(0.0) };
    Step { x: x + up.0 * out, y: y + up.1 * out, up }
}

fn evenly(path: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = vec![];
    for p in path.windows(2) {
        let long = (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1);
        let many = long.ceil().max(1.0) as usize;
        out.extend((0..many).map(|k| { let t = k as f32 / many as f32; (p[0].0 + (p[1].0 - p[0].0) * t, p[0].1 + (p[1].1 - p[0].1) * t) }));
    }
    out
}

fn evened(steps: Vec<Step>) -> Vec<Step> {
    let mean = |k: usize, f: fn(&Step) -> f32| { let s = &steps[k.saturating_sub(2)..(k + 3).min(steps.len())]; s.iter().map(f).sum::<f32>() / s.len() as f32 };
    (0..steps.len()).map(|k| Step { x: mean(k, |s| s.x), y: mean(k, |s| s.y), up: (mean(k, |s| s.up.0), mean(k, |s| s.up.1)) }).collect()
}

fn in_order_of_luck(small: &Small, seed: u64) -> Vec<Sprig> {
    let mut drawn: Vec<([f32; 4], Sprig)> = small.sprigs.iter().map(|s| { let mut rng = Rng::of_place(seed, (s.x, s.y)); ([rng.unit(), rng.unit(), s.x, s.y], *s) }).collect();
    drawn.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("numbers"));
    drawn.into_iter().map(|(_, s)| s).collect()
}

fn trails(g: &Ground, small: &Small, seed: u64) -> Vec<Trail> {
    let mut rng = Rng::new(seed ^ 0x522);
    let on_foot = |x: f32, y: f32| x > 5.0 && y > 5.0 && x < W as f32 - 6.0 && y < H as f32 - 6.0;
    let near_footing = |x: f32, y: f32| (0..25i32).map(|k| (x + (k % 5 - 2) as f32 * 2.0, y + (k / 5 - 2) as f32 * 2.0)).filter(|(a, b)| on_foot(*a, *b)).map(|(a, b)| node(a, b)).find(|n| has_footing(g, *n));
    let by_luck = in_order_of_luck(small, seed ^ 0x521);
    let nest = by_luck[0];
    let Some(hub) = near_footing(nest.x, nest.y) else { return vec![] };
    let many = 8 + (20.0 * rng.unit()) as usize;
    let mut hues = BTreeMap::new();
    for s in by_luck.iter().skip(1).take(many * 30) {
        if hues.len() >= many { break; }
        let far = (s.x - nest.x).hypot(s.y - nest.y);
        if !(NEAREST_MEAL_CELLS..FARTHEST_MEAL_CELLS).contains(&far) { continue; }
        if let Some(n) = near_footing(s.x, s.y).filter(|n| *n != hub) { hues.insert(n, small.sorts[s.sort].form.hue); }
    }
    let sites: Vec<usize> = hues.keys().copied().collect();
    if sites.is_empty() { return vec![]; }
    let used = settle_lazy(&Ways { along: 1.0, upright: 1.0, slanting: 1.0 }, &sites, &[Hub { at: hub, weight: 1.0 }], 0.8, |n| footing_at(g, seed, n));
    let places = smoothed(&used, PULLS_ON_A_TRAIL, &[hub], |x, y| on_foot(x, y) && has_footing(g, node(x, y)));
    if used.is_empty() { return vec![]; }
    let way = way_from(&used, &places, hub);
    let mut beside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (a, b) in used.keys() { beside.entry(*a).or_default().push(*b); beside.entry(*b).or_default().push(*a); }
    sites.iter().filter(|s| way.contains_key(s) && beside.contains_key(s)).filter_map(|site| {
        let (mut path, mut n) = (vec![places[site]], *site);
        while n != hub {
            let next = beside[&n].iter().copied().min_by(|a, b| way[a].total_cmp(&way[b])).filter(|o| way[o] < way[&n])?;
            path.push(places[&next]);
            n = next;
        }
        path.reverse();
        let steps = evened(evenly(&path).into_iter().map(|p| on_the_surface(g, p)).collect());
        (steps.len() > 12).then_some(Trail { steps, load_hue: hues[site] })
    }).collect()
}

impl Crawl {
    pub fn settle(g: &Ground, small: &Small) -> Self {
        let mut rng = Rng::new(g.seed ^ 0x520);
        if small.sprigs.is_empty() { return Crawl::default(); }
        let many = 1 + (MOST_LINES * rng.unit()) as usize;
        let lines = (0..many).filter_map(|k| {
            let mut rng = Rng::new(g.seed ^ 0x520 ^ (k as u64 + 1) << 32);
            let long_cells = SHORTEST_CELLS * LONGEST_OVER_SHORTEST.powf(rng.unit());
            let pairs = if rng.unit() < 0.7 { 2 + (3.0 * rng.unit()) as usize } else { 6 + (14.0 * rng.unit()) as usize };
            let line = Line { long_cells, parts: if pairs > 5 { pairs } else { 2 + (2.0 * rng.unit()) as usize }, pairs, slim: rng.range(0.10, 0.24), hue: rng.unit(), apart_over_long: rng.range(1.5, 6.0), trails: vec![] };
            let trails = (0..TRIES_AT_A_NEST).map(|t| trails(g, small, g.seed ^ ((k * 16 + t) as u64) << 40)).find(|t| t.len() >= FEWEST_MEALS)?;
            Some(Line { trails, ..line })
        }).collect();
        Crawl { lines }
    }

    pub fn wear_down(&self, small: &mut Small) {
        let mut trodden = vec![0.0f32; W * H];
        for l in &self.lines { for s in l.trails.iter().flat_map(|t| &t.steps) {
            let r = 0.8 + 0.4 * l.long_cells;
            let e = r.ceil() as i32;
            for dy in -e..=e { for dx in -e..=e {
                let (x, y) = (s.x as i32 + dx, s.y as i32 + dy);
                if (dx as f32).hypot(dy as f32) <= r && x >= 0 && y >= 0 && x < W as i32 && y < H as i32 { let t = &mut trodden[at(x as usize, y as usize)]; *t = t.max(3.0 * l.long_cells); }
            } }
        } }
        small.sprigs.retain(|s| { let i = at((s.x.max(0.0) as usize).min(W - 1), (s.y.max(0.0) as usize).min(H - 1)); s.tall > trodden[i] });
    }

    pub fn at(&self, seed: u64, sec: f32, round_seconds: f32) -> Vec<(usize, Crawler)> {
        let round = if round_seconds > 0.0 { round_seconds } else { STILL_ROUND_SECONDS };
        let mut seen = vec![];
        for (n, l) in self.lines.iter().enumerate() { for (m, t) in l.trails.iter().enumerate() {
            let there_and_back = 2.0 * (t.steps.len() - 1) as f32;
            let crowd = (l.trails.len() as f32).sqrt();
            let apart = l.long_cells * l.apart_over_long * crowd;
            let speed = BODY_LENGTHS_PER_SECOND * l.long_cells.powf(0.7);
            let passed_each_round = (speed * round / apart).round().max(1.0);
            let places = (there_and_back / apart / passed_each_round).round().max(1.0) * passed_each_round;
            let apart = there_and_back / places;
            for k in 0..places as usize {
                if hash(seed ^ 0x523 ^ (n * 64 + m) as u64, (k % passed_each_round as usize) as i64, 0) > SHARE_OF_PLACES_TAKEN { continue; }
                let walked = (k as f32 + passed_each_round * sec / round) * apart;
                let along = walked.rem_euclid(there_and_back);
                let home = along > 0.5 * there_and_back;
                let along = if home { there_and_back - along } else { along };
                let i = (along as usize).min(t.steps.len() - 2);
                let (a, b, f) = (t.steps[i], t.steps[i + 1], along - i as f32);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let d = dx.hypot(dy).max(1e-3) * if home { -1.0 } else { 1.0 };
                let mix = |p: f32, q: f32| p + (q - p) * f;
                let way = (dx / d, dy / d);
                let lane = if a.up == (0.0, 0.0) { 0.35 * l.long_cells } else { 0.0 };
                seen.push((n, Crawler { x: mix(a.x, b.x) - way.1 * lane, y: mix(a.y, b.y) + way.0 * lane, up: a.up, way, walked, load: home.then_some(t.load_hue) }));
            }
        } }
        seen
    }

    pub fn tell(&self) -> String {
        format!("{} lines of crawlers {}", self.lines.len(), self.lines.iter().map(|l| format!("[{:.1} cells long, {} pairs of legs, {} trails]", l.long_cells, l.pairs, l.trails.len())).collect::<Vec<_>>().join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grown(seed: u64) -> &'static Ground { crate::tests::plain_ground(seed) }

    #[test]
    fn crawlers_come_round_to_where_they_began() {
        let crawl = &grown(405).crawl;
        assert!(!crawl.lines.is_empty());
        let places = |sec: f32| -> Vec<(f32, f32)> { crawl.at(405, sec, 6.0).iter().map(|(_, c)| (c.x, c.y)).collect() };
        let (first, last) = (places(0.0), places(6.0));
        let lost = first.iter().filter(|p| !last.iter().any(|q| (p.0 - q.0).hypot(p.1 - q.1) < 0.7)).count();
        assert!(first.len() > 20 && 50 * lost <= first.len(), "{lost} of {} jump", first.len());
    }

    #[test]
    fn a_new_plant_by_a_pool_leaves_trails_their_nest_and_meals() {
        let (mut all, mut kept) = (0, 0);
        for seed in [521, 42, 405, 57, 473, 811, 833, 541, 36, 25] {
            let g = grown(seed);
            let Some(pool) = g.seep.exits.first() else { continue };
            let nearest = g.small.sprigs.iter().min_by(|a, b| (a.x - pool.x).hypot(a.y - pool.ceiling).total_cmp(&(b.x - pool.x).hypot(b.y - pool.ceiling))).expect("a plant");
            let mut one_more = g.small.clone();
            one_more.sprigs.insert(0, crate::small::Sprig { x: nearest.x + 1.3, ..*nearest });
            let ends = |small: &Small| Crawl::settle(&g, small).lines.iter().flat_map(|l| &l.trails).map(|t| (t.steps[0], t.steps[t.steps.len() - 1])).collect::<Vec<_>>();
            let (old, new) = (ends(&g.small), ends(&one_more));
            let same = |a: &Step, b: &Step| (a.x - b.x).hypot(a.y - b.y) < 8.0;
            all += old.len();
            kept += old.iter().filter(|(nest, meal)| new.iter().any(|(n, m)| same(nest, n) && same(meal, m))).count();
        }
        println!("{kept} of {all} trails keep their nest and meal");
        assert!(all > 60 && kept * 10 >= all * 9, "{kept} of {all}");
    }

    #[test]
    fn crawlers_keep_to_a_surface() {
        let g = grown(405);
        let near_ground = |c: &Crawler| (0..49i32).any(|k| { let (x, y) = (c.x as i32 + k % 7 - 3, c.y as i32 + k / 7 - 3); x >= 0 && y >= 0 && x < W as i32 && y < H as i32 && g.solid(at(x as usize, y as usize)) });
        assert!(g.crawl.at(405, 1.3, 6.0).iter().all(|(_, c)| near_ground(c)));
    }

    #[test]
    fn a_used_trail_is_worn_bare_of_what_is_lower_than_its_walkers() {
        let g = grown(405);
        for l in &g.crawl.lines { for s in l.trails.iter().flat_map(|t| &t.steps) {
            assert!(!g.small.sprigs.iter().any(|p| p.tall < 2.0 * l.long_cells && (p.x - s.x).hypot(p.y - s.y) < 0.3));
        } }
    }
}
