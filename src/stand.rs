use crate::body::Traits;
use crate::ground::{at, Cell, Ground, H, W};
use crate::law::{Powers, Rates};
use crate::rng::Rng;

const GENERATIONS: usize = 3;
const MOST_TASTE_FOR_THE_DEAD_IN_A_LIGHT_LIVER: f32 = 0.5;
const MOST_TASTE_FOR_THE_DEAD_WITH_BLADES: f32 = 0.62;
const CROWN_CELLS_FOR_ITS_SIZE: f32 = 10.0;
const LOWEST_CROWN_CELLS: f32 = 12.0;
const SIDEWAYS_FOR_EACH_CELL_FALLEN: f32 = 1.5;
const ROOM_BETWEEN_KIN_FOR_THEIR_SIZE: f32 = 4.5;
const LEAST_ROOM_CELLS: f32 = 4.0;
const DARKEST_START: f32 = 0.30;
const EDGE: usize = 8;
const SEEDS_FROM_ONE_PARENT: usize = 40;
const MOST_YOUNG_OF_ONE_PARENT: usize = 5;

#[derive(Clone, Copy)]
pub struct Standing { pub x: f32, pub y: f32, pub size: f32, pub age: f32, pub traits: Traits }

pub fn bears_blades(b: &crate::body::Body, n: &crate::body::Node) -> bool {
    n.air && b.t.taste < MOST_TASTE_FOR_THE_DEAD_WITH_BLADES && n.fringe > 0.06 && n.light > n.dead && n.light > 0.004 && n.rest().r / n.s <= 1.5 && (b.t.form.tuft <= 0.6 || n.link.len() < 2)
}

pub fn lives_on_light(t: &Traits) -> bool { t.taste < MOST_TASTE_FOR_THE_DEAD_IN_A_LIGHT_LIVER }

pub fn in_the_open(g: &Ground, x: f32, y: f32) -> bool {
    let above = at(x as usize, y as usize) - W;
    g.open(above) && !g.under[above] && g.cell[above] != Cell::Water
}

pub fn where_a_seed_lands(g: &Ground, wind: f32, from: &Standing, rng: &mut Rng) -> Option<(f32, f32)> {
    let crown = LOWEST_CROWN_CELLS + CROWN_CELLS_FOR_ITS_SIZE * from.size;
    let lightness = 0.25 + 1.5 * rng.unit().sq();
    let slant = SIDEWAYS_FOR_EACH_CELL_FALLEN * lightness * wind / g.land.gravity().sqrt();
    let sway = rng.range(-0.35, 0.35);
    let (mut x, mut y) = (from.x, from.y - crown);
    let step = 1.0 / (1.0 + slant.abs());
    loop {
        x += (slant + sway) * step;
        y += step;
        if x < EDGE as f32 || x >= (W - EDGE) as f32 || y >= (H - EDGE) as f32 { return None; }
        if y < EDGE as f32 { continue; }
        let i = at(x as usize, y as usize);
        if g.cell[i] == Cell::Water { return None; }
        if g.open(i) { continue; }
        let takes_root = g.enter(i) && in_the_open(g, x, y) && g.light[i - W] > DARKEST_START;
        return takes_root.then_some((x.floor() + 0.5, y.floor() + 0.5));
    }
}

fn trait_for_times_as_large(times: f32) -> f32 { let r = Rates::default(); times.ln() / (r.giant / r.tiny).ln() }

fn has_room(new: &Standing, all: &[Standing]) -> bool {
    all.iter().all(|o| (o.x - new.x).hypot(o.y - new.y) > LEAST_ROOM_CELLS.max(ROOM_BETWEEN_KIN_FOR_THEIR_SIZE * o.size.min(new.size)))
}

pub fn young_round(g: &Ground, wind: f32, grown: &[Standing], most: usize, size_of: impl Fn(&Traits) -> f32, child: impl Fn(&Traits, &mut Rng) -> Traits) -> Vec<Standing> {
    let mut all = grown.to_vec();
    let mut parents: Vec<Standing> = grown.iter().filter(|p| lives_on_light(&p.traits) && in_the_open(g, p.x, p.y)).copied().collect();
    for _ in 0..GENERATIONS {
        let mut born = Vec::new();
        let mut rooted = vec![0usize; parents.len()];
        for round in 0..SEEDS_FROM_ONE_PARENT {
            for (k, p) in parents.iter().enumerate() {
                if rooted[k] == MOST_YOUNG_OF_ONE_PARENT { continue; }
                if all.len() >= grown.len() + most { return all.split_off(grown.len()); }
                let mut rng = Rng::of_place(g.seed ^ 0x57A2D ^ (round as u64 + 1) << 20, (p.x, p.y));
                let Some((x, y)) = where_a_seed_lands(g, wind, p, &mut rng) else { continue };
                let age = p.age * rng.range(0.45, 0.85);
                let mut traits = child(&p.traits, &mut rng);
                traits.size = (traits.size + trait_for_times_as_large(age / p.age)).max(0.0);
                let new = Standing { x, y, size: size_of(&traits), age, traits };
                if has_room(&new, &all) { all.push(new); born.push(new); rooted[k] += 1; }
            }
        }
        parents = born;
    }
    all.split_off(grown.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Life;

    fn world(seed: u64) -> (Ground, Life) {
        let g = crate::tests::plain_ground(seed).clone();
        let life = Life::seed(&g, seed, 160);
        (g, life)
    }

    #[test]
    fn seeds_land_downwind_and_farther_in_a_stronger_wind() {
        let (g, life) = world(5);
        let parents: Vec<Standing> = life.bodies.iter().map(|b| b.standing()).filter(|p| lives_on_light(&p.traits) && in_the_open(&g, p.x, p.y)).collect();
        assert!(!parents.is_empty());
        let mean = |wind: f32| {
            let mut rng = Rng::new(9);
            let far: Vec<f32> = parents.iter().flat_map(|p| (0..40).filter_map(|_| where_a_seed_lands(&g, wind, p, &mut rng).map(|l| l.0 - p.x)).collect::<Vec<_>>()).collect();
            far.iter().sum::<f32>() / far.len() as f32
        };
        let (weak, strong) = (mean(0.3), mean(1.2));
        assert!(weak > 0.0 && strong > 1.5 * weak, "{weak} {strong}");
    }

    #[test]
    fn the_young_stand_in_the_open_with_room_and_smaller_than_the_first() {
        for seed in [5, 405, 521] {
            let (g, life) = world(seed);
            let young: Vec<Standing> = life.bodies.iter().filter(|b| b.line > 0).map(|b| b.standing()).collect();
            let first: Vec<Standing> = life.bodies.iter().filter(|b| b.line == 0).map(|b| b.standing()).filter(|p| lives_on_light(&p.traits) && in_the_open(&g, p.x, p.y)).collect();
            assert!(young.len() > first.len(), "seed {seed}: {} young of {}", young.len(), first.len());
            assert!(young.iter().all(|y| in_the_open(&g, y.x, y.y)), "seed {seed}");
            for (i, a) in young.iter().enumerate() { for b in &young[..i] { assert!((a.x - b.x).hypot(a.y - b.y) > LEAST_ROOM_CELLS, "seed {seed}"); } }
            let mean = |v: &[Standing]| v.iter().map(|s| s.traits.size).sum::<f32>() / v.len() as f32;
            assert!(mean(&young) < mean(&first), "seed {seed}");
        }
    }
}
