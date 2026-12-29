use crate::ground::{at, Ground, H, N, W};
use crate::history::person_cells_at;
use crate::sealed::Shut;
use crate::small::{Small, Sprig};
use std::collections::{BTreeMap, BTreeSet};

const FOOD_SPREADS_PERSON_HEIGHTS_A_SECOND: f32 = 2.0;
const SECONDS_TO_GROW_UP: f32 = 2.5;
const SPILL_REACHES_PERSON_HEIGHTS_FOR_A_PERSON_SQUARE: f32 = 1.6;

struct Fed { sprig: Sprig, tall_before: f32, starts: f32 }

/// The world's small plants, grown again by their own rule where the spilled food lies.
pub struct Bloom { untouched: Vec<Sprig>, fed: Vec<Fed> }

pub(crate) fn under(s: &Sprig) -> usize { at((s.x.max(0.0) as usize).min(W - 1), (s.y.max(0.0) as usize).min(H - 1)) }

fn place_of(s: &Sprig) -> (u32, u32) { (s.x.to_bits(), s.y.to_bits()) }

/// Food soaks through the rubble of the broken stretch and as far beyond as there is food for.
fn fed_by_the_spill(opened: &Ground, s: &Shut, mouth: (f32, f32)) -> Ground {
    let person = person_cells_at(opened.zoom);
    let broken: Vec<usize> = s.way_in().cells.iter().copied().filter(|i| ((i % W) as f32 - mouth.0).hypot((i / W) as f32 - mouth.1) <= person).collect();
    let steps = crate::body::steps_through_the_open(opened, &broken);
    let reach = SPILL_REACHES_PERSON_HEIGHTS_FOR_A_PERSON_SQUARE * s.held.food.sqrt() * person;
    let mut fed = opened.clone();
    for i in (W + 1..N - W - 1).filter(|i| opened.solid(*i)) {
        let nearest = [i - 1, i + 1, i - W, i + W].into_iter().map(|n| steps[n]).min().unwrap_or(u32::MAX);
        fed.seep.fed[i] = fed.seep.fed[i].max(1.0 - nearest as f32 / reach.max(1.0));
    }
    fed
}

impl Bloom {
    pub fn of(before: &Ground, opened: &Ground, s: &Shut, mouth: (f32, f32), breaks_away: &BTreeSet<usize>) -> Self {
        let fed = &fed_by_the_spill(opened, s, mouth);
        let was: BTreeMap<(u32, u32), f32> = before.small.sprigs.iter().filter(|s| before.solid(under(s)) && !breaks_away.contains(&under(s))).map(|s| (place_of(s), s.tall)).collect();
        let speed = FOOD_SPREADS_PERSON_HEIGHTS_A_SECOND * person_cells_at(before.zoom);
        let fed: Vec<Fed> = Small::settle(fed, &[], (0, 0)).sprigs.into_iter()
            .filter(|s| fed.seep.fed[under(s)] > before.seep.fed[under(s)])
            .map(|sprig| Fed { tall_before: was.get(&place_of(&sprig)).copied().unwrap_or(0.0), starts: (sprig.x - mouth.0).hypot(sprig.y - mouth.1) / speed, sprig })
            .filter(|f| f.sprig.tall > f.tall_before).collect();
        let grows_on: BTreeSet<(u32, u32)> = fed.iter().map(|f| place_of(&f.sprig)).collect();
        Bloom { untouched: before.small.sprigs.iter().filter(|s| before.solid(under(s)) && (breaks_away.contains(&under(s)) || !grows_on.contains(&place_of(s)))).copied().collect(), fed }
    }

    pub fn at(&self, since: f32, broke_away: &BTreeSet<usize>) -> Vec<Sprig> {
        let grown = self.fed.iter().map(|f| Sprig { tall: f.tall_before + (f.sprig.tall - f.tall_before) * ((since - f.starts) / SECONDS_TO_GROW_UP).clamp(0.0, 1.0), ..f.sprig });
        self.untouched.iter().filter(|s| !broke_away.contains(&under(s))).copied().chain(grown.filter(|s| s.tall > 0.0)).collect()
    }

    pub fn cells_grown(&self) -> f32 { self.fed.iter().map(|f| f.sprig.tall - f.tall_before).sum() }
}
