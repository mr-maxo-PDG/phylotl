use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::{blur, person_cells_at, Made};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

const STRENGTH_TICKS: f32 = 256.0;
const OPEN_CRACK: f32 = 0.03;
const SHARE_OF_STRENGTH_LEFT_ALONG_A_CRACK: f32 = 0.35;
const STRENGTH_OF_LOOSE_GROUND: f32 = 0.05;
const STRENGTH_SPENT_ON_AN_OPEN_CELL: f32 = 0.05;
const PUSH_OF_EACH_CELL_OF_WATER_ABOVE: f32 = 0.25;
const LEAST_HOLLOW_IN_PERSON_SQUARES: f32 = 0.25;
const HALF_WIDTH_A_PERSON_NEEDS_OVER_HEIGHT: f32 = 0.35;
const SHARE_OPEN_WHERE_A_PERSON_FITS: f32 = 0.985;

const LEAST_HELD_IN_PERSON_SQUARES: f32 = 2.0;
const LEAST_STRENGTH_OF_THE_WALL: f32 = 3.0;
const THINNEST_WALL_CELLS: usize = 4;
const MOST_ROCK_A_SIGN_PASSES_IN_PERSON_HEIGHTS: f32 = 5.0;
pub const FARTHEST_A_THREAD_TELLS_IN_PERSON_HEIGHTS: f32 = 8.0;
const GATHERED_IN_EACH_AGE: f32 = 2.0;
const THINNEST_THREAD_THAT_CARRIES: f32 = 0.22;
const SIGNS_REACH_ROUND_THE_MOUTH_IN_PERSON_HEIGHTS: f32 = 1.3;

#[derive(Clone, Copy, Debug, Default)]
pub struct Store { pub water: f32, pub food: f32, pub light: f32 }

impl Store {
    pub fn person_squares(&self) -> f32 { self.water + self.food + self.light }
}

#[derive(Clone, Debug)]
pub struct Way { pub cells: Vec<usize>, pub strength: f32, pub long_cells: usize, pub into_water: bool }

#[derive(Clone, Debug)]
pub struct Shut { pub cells: Vec<usize>, pub middle: (f32, f32), pub room: f32, pub held: Store, pub weakest: Way, pub toward_a_person: Option<Way>, pub along_a_thread: Option<f32> }

impl Shut {
    pub fn way_in(&self) -> &Way { self.toward_a_person.as_ref().unwrap_or(&self.weakest) }

    /// Closed hollows parted only by dripstone look like one.
    pub fn looks_like_one_with(&self, g: &Ground) -> Vec<usize> {
        let shut = crate::body::shut_in(g);
        let mut met = vec![false; N];
        let (mut all, mut k) = (self.cells.clone(), 0);
        for i in &all { met[*i] = true; }
        while k < all.len() { let i = all[k]; k += 1; for n in beside(i) { if !met[n] && (shut[n] || g.cell[n] == Cell::Drip) { met[n] = true; all.push(n); } } }
        all.retain(|i| g.open(*i));
        all
    }

    pub fn as_a_person_digs_to_it(&self, g: &Ground) -> Self {
        let mut dug_to = self.clone();
        if let Some(dry) = dug_from_dry_ground(g, self) { dug_to.toward_a_person = Some(dry); }
        dug_to
    }
}

pub fn beside(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % W, i / W);
    [(x > 0).then(|| i - 1), (x + 1 < W).then(|| i + 1), (y > 0).then(|| i - W), (y + 1 < H).then(|| i + W)].into_iter().flatten()
}

fn withstands(g: &Ground, i: usize) -> f32 {
    let whole = match g.cell[i] { Cell::Loose => STRENGTH_OF_LOOSE_GROUND, _ => 0.1 + g.matter(i).hard };
    whole * if g.k[i] > OPEN_CRACK { SHARE_OF_STRENGTH_LEFT_ALONG_A_CRACK } else { 1.0 }
}

/// Rock gives where it is weak against what presses on it, and water presses hardest at its lowest.
fn weakest_way(g: &Ground, from: &[usize], ends: impl Fn(usize) -> bool) -> Option<Way> {
    let (mut best, mut came_from) = (vec![u64::MAX; N], vec![usize::MAX; N]);
    let mut from_here = vec![false; N];
    for i in from { from_here[*i] = true; }
    let lowest = from.iter().filter(|i| g.cell[**i] == Cell::Water).map(|i| i / W).max();
    let short_of_the_most_push = |i: usize| lowest.map_or(0, |low| (low.saturating_sub(i / W) as f32 * PUSH_OF_EACH_CELL_OF_WATER_ABOVE * STRENGTH_TICKS) as u64);
    for i in from { best[*i] = short_of_the_most_push(*i); }
    let mut next: BinaryHeap<Reverse<(u64, usize)>> = from.iter().map(|i| Reverse((best[*i], *i))).collect();
    while let Some(Reverse((cost, i))) = next.pop() {
        if cost > best[i] { continue; }
        if ends(i) {
            let whole = std::iter::successors(Some(i), |i| Some(came_from[*i]).filter(|c| *c != usize::MAX));
            let whole: Vec<usize> = whole.collect();
            let long_cells = whole.iter().filter(|i| !from_here[**i]).count();
            let into_water = whole.iter().any(|i| !from_here[*i] && g.cell[*i] == Cell::Water);
            let cells: Vec<usize> = whole.into_iter().filter(|i| g.solid(*i)).collect();
            return Some(Way { strength: cells.iter().map(|i| withstands(g, *i)).sum(), cells, long_cells, into_water });
        }
        for n in beside(i) {
            let then = if g.open(n) { cost + (STRENGTH_SPENT_ON_AN_OPEN_CELL * STRENGTH_TICKS) as u64 } else { cost + (withstands(g, n) * STRENGTH_TICKS) as u64 + 1 };
            if then < best[n] { (best[n], came_from[n]) = (then, i); next.push(Reverse((then, n))); }
        }
    }
    None
}

pub fn a_person_gets_to(g: &Ground) -> Vec<bool> {
    let open: Vec<f32> = (0..N).map(|i| f32::from(g.open(i))).collect();
    let half = (HALF_WIDTH_A_PERSON_NEEDS_OVER_HEIGHT * person_cells_at(g.zoom)).max(1.0) as usize;
    let fits: Vec<bool> = blur(&open, W, H, half).iter().map(|v| *v > SHARE_OPEN_WHERE_A_PERSON_FITS).collect();
    let mut gets = vec![false; N];
    let mut line: Vec<usize> = (0..N).filter(|i| fits[*i] && (!g.under[*i] || i % W == 0 || i % W == W - 1)).collect();
    for i in &line { gets[*i] = true; }
    while let Some(i) = line.pop() { for n in beside(i) { if fits[n] && !gets[n] { gets[n] = true; line.push(n); } } }
    gets
}

fn filled(comes_in: f32, strength: f32, time_shut: f32, room_cells: f32) -> f32 { let kept = GATHERED_IN_EACH_AGE * comes_in * strength * time_shut; kept / (kept + room_cells) }

fn middling(g: &Ground, cells: &[usize]) -> f32 {
    let mut times: Vec<f32> = cells.iter().map(|i| g.time_as_it_is[*i]).collect();
    times.sort_by(f32::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

fn way_out_along_threads(g: &Ground, rim: &BTreeSet<usize>, in_reach: &[bool]) -> Option<f32> {
    let cell = |p: (f32, f32)| at((p.0 as usize).min(W - 1), (p.1 as usize).min(H - 1));
    let knot = |t: &crate::net::Thread, p: (f32, f32)| (t.kind, (p.0 * 4.0).round() as i32, (p.1 * 4.0).round() as i32);
    let carries = |t: &crate::net::Thread| t.r > THINNEST_THREAD_THAT_CARRIES;
    let mut meets: std::collections::BTreeMap<(usize, i32, i32), Vec<usize>> = Default::default();
    for (n, t) in g.net.threads.iter().enumerate().filter(|(_, t)| carries(t)) { for p in [t.a, t.b] { meets.entry(knot(t, p)).or_default().push(n); } }
    let mut best = vec![u64::MAX; g.net.threads.len()];
    let mut next = BinaryHeap::new();
    let long = |n: usize| { let t = &g.net.threads[n]; ((t.a.0 - t.b.0).hypot(t.a.1 - t.b.1) * STRENGTH_TICKS) as u64 };
    for (n, t) in g.net.threads.iter().enumerate().filter(|(_, t)| carries(t)) { if [t.a, t.b].iter().any(|p| rim.contains(&cell(*p))) { best[n] = long(n); next.push(Reverse((best[n], n))); } }
    while let Some(Reverse((so_far, n))) = next.pop() {
        if so_far > best[n] { continue; }
        let t = &g.net.threads[n];
        if [t.a, t.b].iter().any(|p| in_reach[cell(*p)] && !rim.contains(&cell(*p))) { return Some(so_far as f32 / STRENGTH_TICKS); }
        for p in [t.a, t.b] { for m in &meets[&knot(t, p)] {
            let then = so_far + long(*m);
            if then < best[*m] { best[*m] = then; next.push(Reverse((then, *m))); }
        } }
    }
    None
}

pub fn shut_places(g: &Ground) -> Vec<Shut> {
    let shut = crate::body::shut_in(g);
    let gets = a_person_gets_to(g);
    let person = person_cells_at(g.zoom);
    let in_reach: Vec<bool> = blur(&gets.iter().map(|v| f32::from(*v)).collect::<Vec<_>>(), W, H, (HALF_WIDTH_A_PERSON_NEEDS_OVER_HEIGHT * person) as usize + 2).iter().map(|v| *v > 0.0).collect();
    let drains: BTreeSet<usize> = g.seep.pools.iter().map(|p| p.i).collect();
    let mut seen = vec![false; N];
    let mut found = vec![];
    for first in 0..N {
        if seen[first] || !shut[first] { continue; }
        seen[first] = true;
        let (mut cells, mut k) = (vec![first], 0);
        while k < cells.len() { let i = cells[k]; k += 1; for n in beside(i) { if !seen[n] && shut[n] { seen[n] = true; cells.push(n); } } }
        let all = cells.len() as f32;
        if all < LEAST_HOLLOW_IN_PERSON_SQUARES * person * person || cells.iter().any(|i| drains.contains(i)) { continue; }
        let rim: BTreeSet<usize> = cells.iter().flat_map(|i| beside(*i)).filter(|i| g.solid(*i)).collect();
        let Some(weakest) = weakest_way(g, &cells, |i| g.open(i) && !shut[i]) else { continue };
        let carried: f32 = g.net.threads.iter().filter(|t| [t.a, t.b].iter().any(|p| rim.contains(&at((p.0 as usize).min(W - 1), (p.1 as usize).min(H - 1))))).map(|t| t.r * t.r).sum();
        let glowing = rim.iter().filter(|i| g.matter(**i).made == Made::Crystal && g.gleam[**i] > 0.0).count() as f32;
        let room = all / person / person;
        let wet = cells.iter().filter(|i| g.cell[**i] == Cell::Water).count() as f32 / all;
        let dry = 1.0 - wet;
        let toward_a_person = weakest_way(g, &cells, |i| gets[i]);
        let time_shut = middling(g, &cells).min(middling(g, &weakest.cells));
        let along_a_thread = way_out_along_threads(g, &rim, &in_reach);
        let held_back_from_air = toward_a_person.as_ref().is_some_and(|w| !w.into_water);
        let held = Store { water: if held_back_from_air { room * wet } else { 0.0 }, food: room * dry * filled(carried, weakest.strength, time_shut, all), light: room * dry * filled(glowing, weakest.strength, time_shut, all) };
        let middle = cells.iter().fold((0.0, 0.0), |m, i| (m.0 + (i % W) as f32 / all, m.1 + (i / W) as f32 / all));
        found.push(Shut { cells, middle, room, held, weakest, toward_a_person, along_a_thread });
    }
    found
}

pub fn the_sealed_place(g: &Ground) -> Option<Shut> {
    let person = person_cells_at(g.zoom);
    let is_noticed = |s: &Shut| s.toward_a_person.as_ref().is_some_and(|w| w.long_cells as f32 <= MOST_ROCK_A_SIGN_PASSES_IN_PERSON_HEIGHTS * person) || s.along_a_thread.is_some_and(|long| long <= FARTHEST_A_THREAD_TELLS_IN_PERSON_HEIGHTS * person);
    let holds = |s: &Shut| s.held.person_squares() >= LEAST_HELD_IN_PERSON_SQUARES && s.weakest.strength >= LEAST_STRENGTH_OF_THE_WALL && s.weakest.cells.len() >= THINNEST_WALL_CELLS;
    shut_places(g).into_iter().filter(|s| holds(s) && is_noticed(s)).max_by(|a, b| a.held.person_squares().total_cmp(&b.held.person_squares()))
}

/// Whoever digs keeps out of water where there is a dry way.
fn dug_from_dry_ground(g: &Ground, s: &Shut) -> Option<Way> {
    let gets = a_person_gets_to(g);
    let mut kept_out = g.clone();
    let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
    for i in (0..N).filter(|i| g.cell[*i] == Cell::Water && !inside.contains(i)) { kept_out.cell[i] = Cell::Rock; }
    weakest_way(&kept_out, &s.cells, |i| gets[i] && g.cell[i] == Cell::Air).filter(|w| w.cells.iter().all(|i| g.solid(*i)))
}

/// What leaks through the wall, a little at a time, for as long as it has been shut.
pub fn show_signs(g: &mut Ground, s: &Shut) {
    let reach = SIGNS_REACH_ROUND_THE_MOUTH_IN_PERSON_HEIGHTS * person_cells_at(g.zoom);
    let all = s.held.person_squares();
    let share = |v: f32| (v / all).sqrt();
    let mouth = s.way_in().cells[0];
    let (mx, my) = ((mouth % W) as f32, (mouth / W) as f32);
    for y in (my - reach).max(1.0) as usize..=((my + reach) as usize).min(H - 2) { for x in (mx - reach).max(1.0) as usize..=((mx + reach) as usize).min(W - 2) {
        let i = at(x, y);
        let near = 1.0 - (x as f32 - mx).hypot(y as f32 - my) / reach;
        if near <= 0.0 { continue; }
        g.gleam[i] = g.gleam[i].max(0.5 * near * share(s.held.light));
        if !g.solid(i) { continue; }
        let feeds = near * share(s.held.water + s.held.food);
        g.seep.fed[i] = g.seep.fed[i].max(feeds);
        g.water_cap[i] = g.water_cap[i].max(near * share(s.held.water));
        g.water[i] = g.water_cap[i];
        g.dead_cap[i] = g.dead_cap[i].max(1.6 * near * share(s.held.food));
        g.dead[i] = g.dead[i].max(g.dead_cap[i]);
    } }
    for i in &s.way_in().cells {
        g.flux[*i] = g.flux[*i].max(0.02 * share(s.held.water));
        g.gleam[*i] = g.gleam[*i].max(0.6 * share(s.held.light));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{shut_in, Life};
    use crate::{land::Land, law::Rates, release::Release};

    const WORLDS_WITH_A_SEALED_PLACE: [u64; 4] = [9, 50, 204, 271];

    static FINISHED: crate::tests::GrownOnce<(Ground, Rates)> = crate::tests::GrownOnce::new();

    fn finished(seed: u64) -> &'static (Ground, Rates) { FINISHED.world(seed, || finish(seed)) }

    fn finish(seed: u64) -> (Ground, Rates) {
        let mut r = Rates::default();
        let land = Land::born(seed);
        land.bend(&mut r);
        let year = crate::climate::Climate::of(seed, &land);
        year.bend(&mut r);
        let mut c = crate::tests::plain_canvas(seed).clone();
        c.latest_age(&year.latest_age());
        crate::root::overgrow(&mut c, &land, seed);
        crate::den::settle_diggers(&mut c, seed);
        c.clear_crumbs();
        c.let_shut_water_out();
        c.clear_crumbs();
        (Ground::make(seed, &r, land, &c), r)
    }

    #[test]
    fn a_sealed_place_is_closed_and_nothing_that_lives_free_is_born_in_it() {
        let worlds = std::thread::scope(|t| WORLDS_WITH_A_SEALED_PLACE.map(|s| t.spawn(move || (s, finished(s)))).map(|h| h.join().expect("world")));
        for (seed, (g, _)) in worlds {
            let s = g.sealed.as_ref().unwrap_or_else(|| panic!("world {seed} has none"));
            let shut = shut_in(g);
            let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
            assert!(s.cells.iter().all(|i| shut[*i]), "world {seed}: a way in");
            assert!(s.cells.iter().flat_map(|i| beside(*i)).all(|n| g.solid(n) || inside.contains(&n)), "world {seed}: its rim has a gap");
            let born = Life::seed(g, seed, 150).bodies.iter().filter(|b| b.n.iter().any(|n| inside.contains(&at(n.x as usize, n.y as usize)))).count();
            assert_eq!(born, 0, "world {seed}");
        }
    }

    #[test]
    fn sleepers_stay_inside_and_none_stirs_before_the_break() {
        let (g, r) = finished(50);
        let s = g.sealed.as_ref().expect("a sealed place");
        let asleep = Life::shut_in_with(g, s, r);
        let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
        assert!(!asleep.bodies.is_empty(), "nothing lived on what came in");
        for b in &asleep.bodies {
            assert!(b.dormant());
            assert!(b.n.iter().filter(|n| n.alive && g.open(at(n.x as usize, n.y as usize))).all(|n| inside.contains(&at(n.x as usize, n.y as usize))), "one is outside");
        }
    }

    const BREAKS_AT_SECOND: f32 = 1.0;
    const SECONDS: f32 = 6.0;

    fn dug_to_and_broken(seed: u64) -> &'static (Shut, Release) {
        static BROKEN: crate::tests::GrownOnce<(Shut, Release)> = crate::tests::GrownOnce::new();
        BROKEN.world(seed, || {
            let (g, _) = finished(seed);
            let s = g.sealed.as_ref().expect("a sealed place").as_a_person_digs_to_it(g);
            let broken = Release::of(g, &s, BREAKS_AT_SECOND, SECONDS);
            (s, broken)
        })
    }

    fn asleep(seed: u64) -> &'static Life {
        static ASLEEP: crate::tests::GrownOnce<Life> = crate::tests::GrownOnce::new();
        ASLEEP.world(seed, || { let (g, r) = finished(seed); Life::shut_in_with(g, &dug_to_and_broken(seed).0, r) })
    }

    fn cells_reached_outside(seed: u64, frames: usize, breaks: bool) -> usize {
        let (g, r) = finished(seed);
        let (s, broken) = dug_to_and_broken(seed);
        let ground = if breaks { broken.ground_at(g, s, SECONDS, &[]) } else { g.clone() };
        let led_to = crate::body::steps_through_the_open(&ground, &s.cells);
        let last = asleep(seed).grown_free(&ground, s, broken.mouth, r, frames).pop().expect("a frame");
        let alive = || last.bodies.iter().filter(|b| b.alive);
        let born_where_it_leads = |b: &crate::body::Body| { let i = at(b.born.0 as usize, b.born.1 as usize); led_to[i] < u32::MAX || beside(i).into_iter().any(|n| led_to[n] < u32::MAX) };
        assert!(alive().all(born_where_it_leads), "world {seed}: one was born past the rock");
        let in_air = alive().flat_map(|b| &b.n).filter(|n| n.alive).map(|n| at(n.x as usize, n.y as usize)).filter(|i| ground.open(*i));
        let (through_the_wall, through_the_rock): (Vec<usize>, Vec<usize>) = in_air.filter(|i| !s.cells.contains(i)).partition(|i| led_to[*i] < u32::MAX);
        println!("world {seed}, broken {breaks}: {} parts out through the wall, {} through the rock", through_the_wall.len(), through_the_rock.len());
        through_the_wall.len()
    }

    #[test]
    fn a_plant_on_fallen_rubble_grows_from_nothing_and_never_springs_up_whole() {
        const WHILE_ALL_STILL_GROW: f32 = 1.5;
        const SECONDS_TO_GROW_UP: f32 = 2.5;
        let (g, _) = finished(50);
        let (s, broken) = dug_to_and_broken(50);
        let broke_away = broken.broke_away_by(SECONDS);
        let bloom = crate::bloom::Bloom::of(g, &broken.ground_at(g, s, SECONDS, &[]), s, broken.mouth, &broke_away);
        let has_new_ground = |i: usize| !g.solid(i) || broke_away.contains(&i);
        let place = |p: &crate::small::Sprig| (p.x.to_bits(), p.y.to_bits());
        let grown: std::collections::BTreeMap<(u32, u32), f32> = bloom.at(1e3, &broke_away).iter().map(|p| (place(p), p.tall)).collect();
        let sec = BREAKS_AT_SECOND + WHILE_ALL_STILL_GROW;
        let lies: BTreeSet<usize> = broken.at(sec).rubble.iter().map(|b| b.0).collect();
        assert!(g.small.sprigs.iter().any(|p| { let foot = crate::bloom::under(p); has_new_ground(foot) && lies.contains(&foot) }), "no rubble came to lie where a plant had been");
        for p in bloom.at(WHILE_ALL_STILL_GROW, &broken.broke_away_by(sec)) {
            if !has_new_ground(crate::bloom::under(&p)) { continue; }
            assert!(p.tall <= 1.001 * grown[&place(&p)] * WHILE_ALL_STILL_GROW / SECONDS_TO_GROW_UP, "one stands {:.1} cells tall at once", p.tall);
        }
    }

    #[test]
    fn what_was_asleep_gets_out_only_through_the_broken_wall() {
        const FRAMES: usize = 200;
        const WORLDS_WHERE_SLEEPERS_GROW_OUT: [u64; 3] = [7, 185, 361];
        let (closed, broken) = std::thread::scope(|t| {
            let closed = t.spawn(|| cells_reached_outside(185, FRAMES, false));
            let broken = WORLDS_WHERE_SLEEPERS_GROW_OUT.map(|seed| t.spawn(move || cells_reached_outside(seed, FRAMES, true)));
            (closed.join().expect("world"), broken.map(|h| h.join().expect("world")))
        });
        println!("reached outside: closed {closed}, broken {broken:?}");
        assert_eq!(closed, 0, "one got out of a closed place");
        assert!(broken.iter().all(|cells| *cells > 0), "nothing came out: {broken:?}");
    }

    #[test]
    fn hollows_parted_only_by_dripstone_look_like_one_and_nothing_open_to_the_world_does() {
        let (g, _) = finished(204);
        let s = g.sealed.as_ref().expect("a sealed place");
        let (seen, shut) = (s.looks_like_one_with(g), shut_in(g));
        assert!(seen.len() > s.cells.len(), "nothing beyond the dripstone");
        assert!(seen.iter().all(|i| shut[*i]), "it runs into the open");
    }

    #[test]
    fn a_bigger_store_changes_more_round_the_mouth() {
        const TIMES_AS_MUCH: f32 = 6.0;
        std::thread::scope(|t| for seed in [7u64, 9, 204] { t.spawn(move || {
            let (g, _) = finished(seed);
            let (s, broken) = dug_to_and_broken(seed);
            let change = |held: &Shut, broken: &Release| {
                let opened = broken.ground_at(g, held, SECONDS, &[]);
                let bloom = crate::bloom::Bloom::of(g, &opened, held, broken.mouth, &broken.broke_away_by(SECONDS));
                (broken.wall.len(), bloom.cells_grown(), crate::surge::Surge::of(g, held).cells_of_thread_still_lit(SECONDS - BREAKS_AT_SECOND))
            };
            let mut less = s.clone();
            less.held.food *= 1.0 / TIMES_AS_MUCH;
            let (small, big) = (change(&less, &Release::of(g, &less, BREAKS_AT_SECOND, SECONDS)), change(s, broken));
            println!("world {seed}: wall, plants, lit thread {small:?} -> {big:?}");
            assert!(big.0 > small.0 && big.1 > small.1 && big.2 > small.2, "world {seed}: {small:?} -> {big:?}");
        }); });
    }
}
