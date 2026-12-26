use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::Made;
use crate::law::Powers;
use crate::rng::{fbm, Rng};
use crate::small::{suited, Sort};
use std::collections::BTreeMap;

const CELLS_DAMP_SPREADS_FROM_THE_STRONGEST_SEEP: f32 = 95.0;
const STEEPEST_CEILING_CELLS: i32 = 6;
const FAINTEST_DAMP_THAT_FEEDS: f32 = 0.06;
const STRANDS_ON_A_SOAKED_CELL: f32 = 1.3;
const SHORTEST_CELLS: f32 = 3.0;
const ADDED_BY_ALL_THE_LUCK_CELLS: f32 = 150.0;
const SHARE_OF_THE_ROOM_BELOW: f32 = 0.62;
const LEAST_ROOM_CELLS: usize = 6;
const MOST_ROOM_CELLS: usize = 200;

#[derive(Clone, Copy, Debug)]
pub struct Strand { pub x: f32, pub y: f32, pub long: f32, pub thick: f32, pub sort: usize, pub luck: f32, pub drinks: [f32; 3] }

#[derive(Clone, Copy, Debug)]
pub struct Damp { pub much: f32, pub tint: [f32; 3] }

fn holds_a_strand(g: &Ground, i: usize) -> bool {
    g.cell[i] == Cell::Air && g.under[i] && g.solid(i - W) && !matches!(g.matter(i - W).made, Made::Frozen | Made::Crystal)
}

pub fn damp_ceiling(g: &Ground) -> BTreeMap<usize, Damp> {
    let mut damp: BTreeMap<usize, Damp> = BTreeMap::new();
    let mut edge: Vec<(usize, f32, [f32; 3])> = vec![];
    for e in &g.seep.exits { edge.push((at(e.x as usize, e.ceiling as usize), e.flow.sqrt(), e.tint)); }
    for f in &g.seep.films { edge.extend(f.path.iter().map(|(x, y)| (at(*x as usize, *y as usize), f.flow.sqrt(), f.tint))); }
    while let Some((i, much, tint)) = edge.pop() {
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        if much < FAINTEST_DAMP_THAT_FEEDS || x < 4 || y < 4 || x > W as i32 - 5 || y > H as i32 - 8 || !holds_a_strand(g, i) || damp.get(&i).is_some_and(|d| d.much >= much) { continue; }
        damp.insert(i, Damp { much, tint });
        for side in [-1, 1] { for step in -STEEPEST_CEILING_CELLS..=STEEPEST_CEILING_CELLS {
            edge.push((at((x + side) as usize, (y + step) as usize), much - (1.0 + 0.5 * step.abs() as f32) / CELLS_DAMP_SPREADS_FROM_THE_STRONGEST_SEEP, tint));
        } }
    }
    damp
}

pub fn hang(g: &Ground, sorts: &[Sort]) -> Vec<Strand> {
    let mut rng = Rng::new(g.seed ^ 0x620);
    damp_ceiling(g).into_iter().filter_map(|(i, Damp { much: damp, tint })| {
        let (x, y) = (i % W, i / W);
        let tuft = (2.2 * fbm(g.seed ^ 0x621, x as f32 / 11.0, y as f32 / 11.0) - 0.35).clamp(0.0, 1.0);
        let (falls, luck, aside) = (rng.unit(), rng.unit(), rng.unit());
        if falls > STRANDS_ON_A_SOAKED_CELL * damp.sqrt() * tuft { return None; }
        let room = (0..MOST_ROOM_CELLS).take_while(|d| i + d * W < N && g.cell[i + d * W] == Cell::Air).count();
        if room < LEAST_ROOM_CELLS { return None; }
        let long = (SHORTEST_CELLS + damp * tuft * (12.0 + ADDED_BY_ALL_THE_LUCK_CELLS * luck.sq())).min(SHARE_OF_THE_ROOM_BELOW * room as f32);
        Some(Strand { x: x as f32 + aside, y: y as f32, long, thick: 0.22 + 0.075 * long.sqrt(), sort: suited(g, sorts, x as f32, true)?, luck, drinks: tint })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{history::Canvas, land::Land, law::Rates};

    #[test]
    fn strands_hang_from_rock_in_free_air_and_longest_where_it_is_wettest() {
        let (mut wet, mut dry, mut worlds) = (vec![], vec![], 0);
        for seed in [1u64, 4, 5, 8, 28, 405, 473, 521] {
            let g = Ground::make(seed, &Rates::default(), Land::born(seed), &Canvas::make(seed));
            let damp = damp_ceiling(&g);
            worlds += usize::from(g.small.strands.len() > 25);
            for s in &g.small.strands {
                let i = at(s.x as usize, s.y as usize);
                assert!(g.solid(i - W) && (0..s.long as usize).all(|d| g.cell[i + d * W] == Cell::Air), "seed {seed} at {},{}", s.x, s.y);
                if damp[&i].much > 0.45 { wet.push(s.long) } else { dry.push(s.long) }
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        println!("{worlds} worlds with curtains, {} wet {:.1} cells, {} drier {:.1}", wet.len(), mean(&wet), dry.len(), mean(&dry));
        assert!(worlds >= 4 && wet.len() > 50 && dry.len() > 50 && mean(&wet) > 1.2 * mean(&dry));
    }
}
