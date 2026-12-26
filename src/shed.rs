use crate::body::Life;
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::rng::{hash, Rng};
use crate::stand::lives_on_light;
use crate::wind::{metres_per_cell, Wind};

const STEPS_PER_SECOND: f32 = 15.0;
const LONGEST_FALL_SECONDS: f32 = 24.0;
const REST_SECONDS: f32 = 2.5;
const MOST_IN_ONE_ROUND: usize = 2400;
const SHED_EACH_SECOND_FOR_LIGHT_TAKEN: f32 = 26.0;
const SHED_EACH_SECOND_BY_A_TWIG: f32 = 0.12;
const AIR_METRES_PER_SECOND_IN_A_FRESH_BREEZE: f32 = 3.5;
const SHARE_OF_THE_WIND_NEAR_THE_GROUND: f32 = 0.45;
const MOST_OF_A_GUSTS_SPEED: f32 = 0.6;
const SMALLEST_CELLS: f32 = 1.3;
const LARGEST_CELLS: f32 = 7.0;
const SIDEWAYS_FOR_EACH_CELL_FALLEN: f32 = 1.1;

pub struct Flake { pub path: Vec<(f32, f32)>, pub leaves_at: f32, pub long_cells: f32, pub hue: f32, pub spin: f32, pub lands: bool }

#[derive(Clone, Copy)]
pub struct Afloat { pub x: f32, pub y: f32, pub turn: f32, pub shown: f32 }

pub struct Shed { pub flakes: Vec<Flake>, round_seconds: f32 }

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

struct Source { x: f32, y: f32, rate: f32, hue: f32, long: f32 }

fn sources(g: &Ground, life: &Life) -> Vec<Source> {
    let mut all: Vec<Source> = life.bodies.iter().filter(|b| b.alive && lives_on_light(&b.t)).flat_map(|b| {
        b.n.iter().filter(|n| n.alive && n.air && n.light > 0.0).map(|n| Source { x: n.x, y: n.y, rate: n.light * SHED_EACH_SECOND_FOR_LIGHT_TAKEN, hue: b.t.form.hue, long: 0.55 + 0.45 * b.s.sqrt() })
    }).collect();
    for f in &g.small.foliage { for t in &f.twigs { all.push(Source { x: t.x, y: t.y, rate: SHED_EACH_SECOND_BY_A_TWIG, hue: f.leaf.hue, long: f.leaf.long_cells }); } }
    all.retain(|s| s.x > 2.0 && s.x < W as f32 - 3.0 && s.y > 2.0 && s.y < H as f32 - 3.0);
    all
}

impl Shed {
    pub fn of(g: &Ground, life: &Life, wind: &Wind, seed: u64, round_seconds: f32) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EAF);
        let from = sources(g, life);
        let rate: f32 = from.iter().map(|s| s.rate).sum();
        let count = ((rate * round_seconds) as usize).min(MOST_IN_ONE_ROUND);
        let flakes = (0..count).map(|_| {
            let mut roll = rng.unit() * rate;
            let s = from.iter().find(|s| { roll -= s.rate; roll <= 0.0 }).unwrap_or(&from[from.len() - 1]);
            let (leaves_at, long_cells) = (rng.unit() * round_seconds, (1.7 * s.long * rng.range(0.6, 1.3)).clamp(SMALLEST_CELLS, LARGEST_CELLS));
            let (path, lands) = fall(g, wind, (s.x, s.y), leaves_at, &mut rng);
            Flake { path, leaves_at, long_cells, hue: (s.hue + rng.range(-0.05, 0.05)).clamp(0.0, 1.0), spin: rng.range(-2.6, 2.6), lands }
        }).collect();
        Shed { flakes, round_seconds }
    }

    pub fn at(&self, sec: f32) -> Vec<(&Flake, Afloat)> {
        let mut seen = Vec::new();
        for f in &self.flakes {
            let falls = (f.path.len() - 1) as f32 / STEPS_PER_SECOND;
            let whole = falls + if f.lands { REST_SECONDS } else { 0.0 };
            let mut age = (sec - f.leaves_at).rem_euclid(self.round_seconds);
            while age < whole {
                let along = age.min(falls) * STEPS_PER_SECOND;
                let k = (along as usize).min(f.path.len() - 1);
                let (a, b, u) = (f.path[k], f.path[(k + 1).min(f.path.len() - 1)], along - k as f32);
                seen.push((f, Afloat { x: a.0 + (b.0 - a.0) * u, y: a.1 + (b.1 - a.1) * u, turn: f.spin * age.min(falls), shown: ((whole - age) / 0.8).min(age / 0.3).clamp(0.0, 1.0) }));
                age += self.round_seconds;
            }
        }
        seen
    }

    pub fn tell(&self) -> String {
        let landed = self.flakes.iter().filter(|f| f.lands).count();
        format!("{} leaves shed in a round, {landed} come to rest", self.flakes.len())
    }
}

fn fall(g: &Ground, wind: &Wind, from: (f32, f32), leaves_at: f32, rng: &mut Rng) -> (Vec<(f32, f32)>, bool) {
    let m = metres_per_cell(g);
    let sinks = rng.range(0.45, 1.3) * g.land.gravity().sqrt() / m;
    let (sway, beat, phase) = (rng.range(0.15, 0.6) / m, rng.range(2.0, 5.0), rng.range(0.0, 6.28));
    let blown = rng.range(0.6, 1.4) * SHARE_OF_THE_WIND_NEAR_THE_GROUND * AIR_METRES_PER_SECOND_IN_A_FRESH_BREEZE / m;
    let fastest = MOST_OF_A_GUSTS_SPEED * wind.slowest_gust_cells_per_second();
    let carried = |air: f32| blown * air / (1.0 + blown * air / fastest);
    let (mut x, mut y) = from;
    let mut path = vec![from];
    for k in 0..(LONGEST_FALL_SECONDS * STEPS_PER_SECOND) as usize {
        let age = k as f32 / STEPS_PER_SECOND;
        let flutter = (beat * age + phase).sin();
        let (dx, dy) = ((carried(wind.at(x, leaves_at + age)) + sway * flutter) / STEPS_PER_SECOND, sinks * (1.15 - 0.5 * flutter * flutter) / STEPS_PER_SECOND);
        let pieces = dx.hypot(dy).ceil().max(1.0) as usize;
        for _ in 0..pieces {
            (x, y) = (x + dx / pieces as f32, y + dy / pieces as f32);
            if x < 1.0 || y < 1.0 || x >= W as f32 - 1.0 || y >= H as f32 - 1.0 { return (path, false); }
            let i = at(x as usize, y as usize);
            if g.solid(i) || g.cell[i] == Cell::Water { path.push((x, y)); return (path, true); }
        }
        path.push((x, y));
    }
    (path, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Canvas;
    use crate::land::Land;
    use crate::law::Rates;

    #[test]
    fn shed_leaves_ride_the_wind_down_and_a_film_of_them_closes_on_itself() {
        let r = Rates::default();
        let mut g = Ground::make(833, &r, Land::born(833), &Canvas::make(833));
        let mut life = Life::seed(&g, 833, 160);
        for _ in 0..12 { life.step(&mut g, &r, 833); }
        let shed = Shed::of(&g, &life, &Wind::of(&g, 8.0), 833, 8.0);
        assert!(shed.flakes.len() > 40, "{}", shed.flakes.len());
        let end = |f: &Flake| f.path[f.path.len() - 1];
        assert!(shed.flakes.iter().filter(|f| f.path.len() > 8).all(|f| end(f).1 > f.path[0].1));
        let drift: f32 = shed.flakes.iter().map(|f| end(f).0 - f.path[0].0).sum();
        assert!(drift > 0.0, "{drift}");
        let (first, last) = (shed.at(0.0), shed.at(8.0));
        assert_eq!(first.len(), last.len());
        assert!(first.iter().zip(&last).all(|(a, b)| (a.1.x - b.1.x).hypot(a.1.y - b.1.y) < 0.05));
    }

    #[test]
    fn leaves_never_ride_one_gust_into_a_column() {
        const WORLDS: u64 = 40;
        const MOST_WORLDS_OVER_THE_LIMIT: usize = 1;
        let worst = crate::tests::in_many_worlds(WORLDS, |seed| {
            let r = Rates::default();
            let mut g = Ground::make(seed, &r, Land::born(seed), &Canvas::make(seed));
            let mut life = Life::seed(&g, seed, 160);
            for _ in 0..40 { life.step(&mut g, &r, seed); }
            let shed = Shed::of(&g, &life, &Wind::of(&g, 8.0), seed, 8.0);
            (0..8).map(|sec| {
                let mut across = vec![0usize; W / 3 + 1];
                for (f, a) in shed.at(sec as f32) { if (a.x - f.path[0].0).abs() > 40.0 { across[a.x as usize / 3] += 1; } }
                (across.iter().copied().max().unwrap_or(0), across.iter().sum::<usize>())
            }).max_by_key(|w| w.0).expect("a second")
        });
        println!("world, most drifting leaves in 3 cells, all drifting: {worst:?}");
        let limit = |all: usize| 12 + all / 25;
        let over: Vec<_> = worst.iter().filter(|(_, (most, all))| *most >= limit(*all)).collect();
        assert!(worst.iter().any(|(_, (_, all))| *all > 200) && over.len() <= MOST_WORLDS_OVER_THE_LIMIT, "{over:?}");
        assert!(worst.iter().all(|(_, (most, all))| *most < 2 * limit(*all)), "{over:?}");
    }

    #[test]
    fn wear_lands_on_solid_ground_and_downwind() {
        let g = Ground::make(5, &Rates::default(), Land::born(5), &Canvas::make(5));
        let open: Vec<usize> = (0..N / 2).step_by(997).filter(|i| g.cell[*i] == Cell::Air && i % W > 4 && i % W < W / 2).collect();
        let lands: Vec<(usize, usize)> = open.iter().map(|i| (*i, where_wear_lands(&g, 1.0, *i))).filter(|(_, l)| g.solid(*l)).collect();
        assert!(lands.len() * 2 > open.len(), "{} of {}", lands.len(), open.len());
        assert!(lands.iter().all(|(i, l)| l % W >= i % W));
        assert!(lands.iter().any(|(i, l)| l % W > i % W + 5));
    }
}
