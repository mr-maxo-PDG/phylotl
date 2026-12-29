use crate::*;
use ground::{Cell, Ground, H, W};

#[cfg(feature = "default_look")]
fn run(seed: u64, stiff: Option<f32>) -> (Ground, body::Life) { crowd(seed, stiff, 8) }

fn crowd(seed: u64, stiff: Option<f32>, bodies: usize) -> (Ground, body::Life) { sized(seed, stiff, bodies, None) }

fn bent_rates(seed: u64) -> law::Rates {
    let mut r = law::Rates::default();
    land::Land::born(seed).bend(&mut r);
    r
}

fn sized(seed: u64, stiff: Option<f32>, bodies: usize, size: Option<f32>) -> (Ground, body::Life) { lived_on(plain_ground(seed).clone(), stiff, bodies, size) }

fn lived_on(mut g: Ground, stiff: Option<f32>, bodies: usize, size: Option<f32>) -> (Ground, body::Life) {
    let seed = g.seed;
    let mut r = bent_rates(seed);
    let mut life = body::Life::seed(&g, seed, bodies);
    if let Some(s) = stiff { r.drift = 0.0; life.bodies.iter_mut().for_each(|b| { b.t.stiff = s; b.t.taste = 1.0 - s; }); }
    if let Some(s) = size {
        for b in &mut life.bodies {
            b.t.size = (s / r.tiny).ln() / (r.giant / r.tiny).ln();
            b.n.iter_mut().for_each(|n| { n.r *= s / n.s; n.s = s; });
            b.s = s;
        }
    }
    for _ in 0..240 { life.step(&mut g, &r, seed); }
    (g, life)
}

#[test]
fn busy_cords_are_thick_and_fine_threads_stay_out_of_the_open() {
    for seed in [521, 482, 709] {
        let g = plain_ground(seed);
        let mut wide: Vec<f32> = g.net.threads.iter().map(|t| t.r).collect();
        wide.sort_by(f32::total_cmp);
        let (half, most) = (wide[wide.len() / 2], wide[wide.len() - 1]);
        assert!(most > 1.6 && most > 3.0 * half, "seed {seed}: thickest {most}, half are under {half}");
        let astray = g.net.threads.iter().filter(|t| t.r < 0.3 && g.open(ground::at(t.b.0 as usize, t.b.1 as usize))).count();
        assert!(astray * 20 < wide.len(), "seed {seed}: {astray} of {} fine threads end in the open", wide.len());
    }
}

#[test]
fn ground_shared_by_tests_is_the_ground_a_bent_land_would_make() {
    let seed = 521;
    let (shared, bent) = (plain_ground(seed), Ground::make(seed, &bent_rates(seed), land::Land::born(seed), plain_canvas(seed)));
    assert!(shared.cell == bent.cell && shared.bed == bent.bed && shared.hard == bent.hard && shared.k == bent.k && shared.film == bent.film);
    assert!(shared.water_cap == bent.water_cap && shared.water == bent.water && shared.dead_cap == bent.dead_cap && shared.light == bent.light);
}

pub struct GrownOnce<T: 'static>(std::sync::Mutex<std::collections::BTreeMap<u64, &'static std::sync::OnceLock<T>>>);

impl<T> GrownOnce<T> {
    pub const fn new() -> Self { GrownOnce(std::sync::Mutex::new(std::collections::BTreeMap::new())) }

    pub fn world(&self, seed: u64, grow: impl FnOnce() -> T) -> &'static T {
        let kept: &'static std::sync::OnceLock<T> = self.0.lock().expect("worlds").entry(seed).or_insert_with(|| Box::leak(Box::default()));
        kept.get_or_init(grow)
    }
}

/// Kept for as long as the tests run, so not for tests that walk through dozens of worlds once.
pub fn plain_ground(seed: u64) -> &'static Ground {
    static PLAIN: GrownOnce<Ground> = GrownOnce::new();
    PLAIN.world(seed, || grow_ground(seed, plain_canvas(seed)))
}

pub fn plain_canvas(seed: u64) -> &'static history::Canvas {
    static PLAIN: GrownOnce<history::Canvas> = GrownOnce::new();
    PLAIN.world(seed, || history::Canvas::make(seed))
}

fn grow_ground(seed: u64, canvas: &history::Canvas) -> Ground { Ground::make(seed, &law::Rates::default(), land::Land::born(seed), canvas) }

pub fn in_many_worlds<T: Send>(worlds: u64, of: impl Fn(u64) -> T + Sync) -> Vec<(u64, T)> {
    const AT_ONCE: usize = 8;
    let next = std::sync::atomic::AtomicU64::new(1);
    let (of, next) = (&of, &next);
    let mut all: Vec<(u64, T)> = std::thread::scope(|t| {
        (0..AT_ONCE.min(worlds as usize)).map(|_| t.spawn(move || {
            let mut out = Vec::new();
            loop {
                let s = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if s > worlds { break; }
                out.push((s, of(s)));
            }
            out
        })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().expect("worlds")).collect()
    });
    all.sort_by_key(|(s, _)| *s);
    all
}

#[test]
fn worlds_hold_three_to_six_networks() {
    let nets: Vec<_> = std::thread::scope(|t| [521, 473, 811, 833, 837, 541].map(|seed| t.spawn(move || plain_ground(seed).net.clone())).map(|h| h.join().expect("world")).into());
    let many: Vec<usize> = nets.iter().map(|n| n.kinds.len()).collect();
    assert!(many.iter().all(|n| (3..=6).contains(n)) && many.iter().any(|n| *n > 3), "{many:?}");
}

#[test]
fn networks_share_over_a_third_of_their_ground_in_few_worlds() {
    const WORLDS: u64 = 40;
    const SEEDS_WHOSE_GROUND_OTHER_TESTS_SHARE: std::ops::RangeInclusive<u64> = 1..=WORLDS_WITH_TURNING_WALKERS;
    const MOST_WORLDS_THAT_SHARE_MUCH: usize = 3;
    let crowded = in_many_worlds(WORLDS, |seed| {
        let net = if SEEDS_WHOSE_GROUND_OTHER_TESTS_SHARE.contains(&seed) { plain_ground(seed).net.clone() } else { grow_ground(seed, plain_canvas(seed)).net };
        let ground_of = |kind: usize| net.threads.iter().filter(|t| t.kind == kind && t.r > 0.6).map(|t| (t.a.0 as i32 / 8, t.a.1 as i32 / 8)).collect::<std::collections::BTreeSet<_>>();
        let (one, other) = (ground_of(0), ground_of(1));
        one.intersection(&other).count() * 3 >= one.len().min(other.len()).max(12)
    });
    let much: Vec<u64> = crowded.iter().filter(|(_, much)| *much).map(|(seed, _)| *seed).collect();
    println!("networks share over a third of their ground in worlds {much:?}");
    assert!(much.len() <= MOST_WORLDS_THAT_SHARE_MUCH, "{much:?}");
}

#[test]
fn networks_fruit_above_ground_and_the_fruits_range_from_small_to_great() {
    let sizes: Vec<Vec<f32>> = std::thread::scope(|t| [521, 473, 811, 833, 837, 541].map(|seed| t.spawn(move || {
        let g = plain_ground(seed);
        g.net.fruits.iter().filter(|f| !g.under[ground::at(f.x as usize, f.y as usize)]).map(|f| f.size).collect()
    })).map(|h| h.join().expect("world")).into());
    assert!(sizes.iter().filter(|s| !s.is_empty()).count() >= 5, "{sizes:?}");
    let (least, most) = sizes.iter().flatten().fold((f32::MAX, 0.0f32), |(l, m), s| (l.min(*s), m.max(*s)));
    assert!(most > 5.0 * least, "sizes from {least} to {most}");
}

#[test]
fn climate_picks_the_latest_age() {
    let year = |celsius: f32, damp: f32, falls: f32, runs_off: f32| {
        let part = climate::Part { celsius, damp, falls_mm_per_day: falls, runs_off_mm_per_day: runs_off, ..Default::default() };
        climate::Climate { parts: [part; climate::YEAR_PARTS] }.latest_age().into_iter().map(|a| a.0).collect::<Vec<_>>()
    };
    assert_eq!(year(25.0, 0.7, 10.0, 7.0), [history::Act::Cut]);
    assert_eq!(year(20.0, 0.05, 0.1, 0.0), [history::Act::Wear]);
    assert_eq!(year(-18.0, 0.4, 1.5, 0.0), [history::Act::Freeze]);
    assert_eq!(year(15.0, 0.5, 2.0, 0.0), []);
}

#[test]
fn rain_and_frost_wear_open_rock_and_leave_caves_alone() {
    let land = land::Land::born(521);
    let c = plain_canvas(521);
    let made = |rain: f32, frost: f32| Ground::make(521, &law::Rates { rain_wear: rain, frost_wear: frost, ..Default::default() }, land, c);
    let (whole, rained, frozen) = (made(0.0, 0.0), made(1.0, 0.0), made(0.0, 1.0));
    assert_eq!(whole.weathered, [0, 0]);
    assert!(rained.weathered[0] > 1000 && frozen.weathered[0] > 200, "rain took {:?}, frost {:?}", rained.weathered, frozen.weathered);
    let deep = |g: &Ground| (W * H * 2 / 3..W * H).filter(|i| g.solid(*i)).count();
    assert!(deep(&whole).abs_diff(deep(&rained)) < 400, "weather reached deep rock: {} against {}", deep(&whole), deep(&rained));
}

#[test]
fn a_warm_damp_year_feeds_growth_and_a_frozen_one_starves_it() {
    let year = |warm_enough: f32, damp: f32| climate::Climate { parts: [climate::Part { warm_enough, damp, ..Default::default() }; climate::YEAR_PARTS] };
    let r = law::Rates::default();
    let (lush, bare) = (year(1.0, 0.8).rates(&r, 3), year(0.0, 0.1).rates(&r, 3));
    assert!(lush.film_gain > r.film_gain && bare.film_gain < 0.3 * r.film_gain && bare.film_gain > 0.0);
    assert!(lush.water_refill > 2.0 * bare.water_refill);
}

#[cfg(feature = "default_look")]
#[test]
fn night_darkens_a_world_and_snow_whitens_it() {
    let (mut g, life) = run(422, None);
    let mut seen = |day: day::Day| {
        g.day = day;
        let px = draw::render(&g, &life, &life, &|_| 0.0);
        let bright = px.iter().map(|c| c[0] as f32 + c[1] as f32 + c[2] as f32).sum::<f32>() / px.len() as f32 / 765.0;
        (bright, px.iter().filter(|c| c.iter().all(|v| *v > 225)).count())
    };
    let noon = seen(day::Day::default());
    let night = seen(day::Day { sun: [0.0; 3], sky: [0.15; 3], sun_up: -0.6, night: 1.0, stars: 1.0, ..Default::default() });
    let snowed = seen(day::Day { snow_mm: 80.0, ..Default::default() });
    assert!(night.0 < 0.5 * noon.0, "night {} against noon {}", night.0, noon.0);
    assert!(snowed.1 > noon.1 + 2000, "{} white points with snow, {} without", snowed.1, noon.1);
}

#[cfg(feature = "default_look")]
#[test]
fn crystals_of_one_colour_still_look_different_by_material() {
    let crystal = |g: &Ground| -> Vec<usize> { (0..ground::N).filter(|i| g.solid(*i) && g.matter(*i).made == history::Made::Crystal).collect() };
    const FEWEST_CELLS_OF_CRYSTAL: usize = 400;
    let seed = [405, 473, 426, 701, 718].into_iter().find(|seed| crystal(plain_ground(*seed)).len() > FEWEST_CELLS_OF_CRYSTAL).expect("a world with crystals in view");
    let (mut g, life) = sized(seed, None, 1, None);
    let cells = crystal(&g);
    assert!(cells.len() > FEWEST_CELLS_OF_CRYSTAL, "world {seed} lost its crystals while it was lived in");
    let mut seen = |bends_light: f32, darkens_per_cell: f32, milk: f32| {
        for m in g.kinds.iter_mut().filter(|m| m.made == history::Made::Crystal) {
            (m.glass.bends_light, m.glass.darkens_per_cell, m.milk) = (bends_light, darkens_per_cell, milk);
        }
        draw::render(&g, &life, &life, &|_| 0.0)
    };
    let [clear, milky, dark] = [seen(1.54, 0.03, 0.0), seen(1.54, 0.03, 1.0), seen(2.9, 1.6, 0.0)];
    let apart = |a: &[[u8; 3]], b: &[[u8; 3]]| {
        let side = a.len() / ground::N;
        let step = (side as f32).sqrt() as usize;
        let grey = |p: &[u8; 3]| p.iter().map(|v| *v as f32).sum::<f32>() / 3.0;
        cells.iter().map(|i| { let j = (i / ground::W * step) * ground::W * step + i % ground::W * step; (grey(&a[j]) - grey(&b[j])).abs() }).sum::<f32>() / cells.len() as f32
    };
    assert!(apart(&clear, &milky) > 6.0, "milk changes brightness by {}", apart(&clear, &milky));
    assert!(apart(&clear, &dark) > 12.0, "a dark stuff changes brightness by {}", apart(&clear, &dark));
}

#[test]
fn crystals_with_room_grow_larger_and_clearer_than_crowded_ones() {
    let (mut clear, mut milky) = ((0.0f64, 0u32), (0.0f64, 0u32));
    for seed in [405, 426, 701, 718, 726, 734] {
        let canvas = plain_canvas(seed);
        for (i, m) in canvas.mat.iter().enumerate().filter(|(_, m)| **m != 0) {
            let kind = &canvas.kinds[*m as usize - 1];
            if kind.made != history::Made::Crystal { continue; }
            let side = if kind.milk > 0.0 { &mut milky } else { &mut clear };
            side.0 += canvas.along[i] as f64;
            side.1 += 1;
        }
    }
    assert!(clear.1 > 0 && milky.1 > 0, "clear {} cells, milky {}", clear.1, milky.1);
    let (long, short) = (clear.0 / clear.1 as f64, milky.0 / milky.1 as f64);
    assert!(long > 1.3 * short, "clear crystals reach {long}, milky {short}");
}

fn herds() -> &'static [(Ground, body::Life)] {
    static HERDS: std::sync::OnceLock<Vec<(Ground, body::Life)>> = std::sync::OnceLock::new();
    HERDS.get_or_init(|| std::thread::scope(|t| [521, 482, 422, 833, 405, 473, 18].map(|s| t.spawn(move || { let mut w = crowd(s, None, 90); w.1.set_out(&w.0, s, 8.0); w })).into_iter().map(|h| h.join().expect("world")).collect()))
}

#[test]
fn soft_bodies_move_in_several_manners() {
    let mut seen = std::collections::BTreeMap::new();
    for (_, life) in herds() { for w in life.bodies.iter().filter(|b| b.alive).filter_map(|b| b.walk.as_ref()) { *seen.entry(w.manner).or_insert(0) += 1; } }
    println!("{seen:?}");
    let all: i32 = seen.values().sum();
    assert!(seen.len() >= 4, "{seen:?}");
    assert!(seen.values().all(|many| *many as f32 <= 0.6 * all as f32), "one manner is most of them: {seen:?}");
}

#[test]
fn only_supple_eaters_of_matter_let_go_and_planted_feet_stay_put() {
    let (mut free, mut legs, mut still, mut all) = (0, 0, 0, 0);
    for (g, life) in herds() {
        for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
            let w = b.walk.as_ref().expect("walks");
            free += 1;
            legs += !w.limbs.is_empty() as u32;
            assert!(b.t.stiff < law::Rates::default().rooted && b.t.taste > 0.2, "stiff {} taste {} let go", b.t.stiff, b.t.taste);
            assert!(!w.swims || w.limbs.is_empty(), "a swimmer grew legs");
            assert!(w.turns() <= 2, "turned {} times in eight seconds", w.turns());
            for k in 0..239 {
                let (a, z) = (b.stride_at(g, k as f32 / 30.0), b.stride_at(g, (k + 1) as f32 / 30.0));
                for n in a.n.iter().filter(|n| n.alive) { let i = ground::at(n.x as usize, n.y as usize); assert!(g.open(i) || g.enter(i), "walked into {:?}", g.cell[i]); }
                let went = |i: u32| (a.n[i as usize].x - z.n[i as usize].x).hypot(a.n[i as usize].y - z.n[i as usize].y);
                let trunk = went(b.hub);
                if trunk < 0.05 * b.s || trunk > 3.0 * b.s || w.turning(k) { continue; }
                for foot in w.limbs.iter().flat_map(|l| &l.parts).map(|p| p[p.len() - 1]) { all += 1; still += (went(foot) < 0.35 * trunk) as u32; }
            }
        }
    }
    assert!(free >= 12 && legs >= 6, "{free} let go, {legs} on legs");
    assert!(all > 500 && still as f32 > 0.5 * all as f32, "{still} of {all} feet held still while the body went on");
}

#[test]
fn what_walks_is_back_where_it_set_out_when_the_round_ends() {
    let (mut went, mut all) = (0, 0);
    for (g, life) in herds() {
        let mut life = life.clone();
        life.set_out(g, 7, 8.0);
        for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
            let (first, last) = (b.stride_at(g, 0.0), b.stride_at(g, 8.0));
            let long = b.trunk_long();
            for (a, z) in first.n.iter().zip(&last.n).filter(|(a, _)| a.alive) { assert!((a.x - z.x).hypot(a.y - z.y) < 0.12 * long + 0.5, "{:?} of {long:.0} ends {:.1} away", b.walk.as_ref().map(|w| w.manner), (a.x - z.x).hypot(a.y - z.y)); }
            all += 1;
            went += (0..8).any(|s| { let n = b.stride_at(g, s as f32); (n.n[b.hub as usize].x - first.n[b.hub as usize].x).hypot(n.n[b.hub as usize].y - first.n[b.hub as usize].y) > 0.2 * long }) as u32;
        }
    }
    assert!(went as f32 > 0.3 * all as f32, "only {went} of {all} went anywhere");
}

#[test]
fn a_walk_goes_from_its_last_frame_to_its_first_like_any_other_step() {
    for (g, life) in herds() {
        let mut life = life.clone();
        life.set_out(g, 7, 8.0);
        for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
            let looks: Vec<crate::body::Body> = (0..240).map(|k| b.stride_at(g, k as f32 / 30.0)).collect();
            let step = |from: usize, to: usize| looks[from].n.iter().zip(&looks[to].n).filter(|(a, _)| a.alive).map(|(a, z)| (a.x - z.x).hypot(a.y - z.y)).fold(0.0, f32::max);
            let longest = (0..239).map(|k| step(k, k + 1)).fold(0.0, f32::max);
            assert!(step(239, 0) < 1.1 * longest + 0.2, "{:?} of {:.0} steps {:.1}, else {longest:.1} at most", b.walk.as_ref().map(|w| w.manner), b.trunk_long(), step(239, 0));
        }
    }
}

#[test]
fn what_walks_passes_at_the_same_speed_on_the_first_look_as_a_round_later() {
    for (g, life) in herds() {
        let mut life = life.clone();
        life.set_out(g, 7, 8.0);
        let (first, later) = (crate::touch::walking_bodies(g, &life, 0.0), crate::touch::walking_bodies(g, &life, 8.0));
        for (a, z) in first.iter().zip(&later) { assert!((a.vx - z.vx).hypot(a.vy - z.vy) < 0.2 * a.vx.hypot(a.vy) + 6.0, "{} {} and {} {}", a.vx, a.vy, z.vx, z.vy); }
    }
}

fn farthest_apart(a: &body::Body, z: &body::Body) -> f32 { a.n.iter().zip(&z.n).filter(|(a, _)| a.alive).map(|(a, z)| (a.x - z.x).hypot(a.y - z.y)).fold(0.0, f32::max) }

#[test]
fn each_walker_keeps_the_short_round_if_its_walk_fits_and_every_walk_closes_with_the_world() {
    let (mut short, mut long) = (0, 0);
    for (g, life) in herds() {
        let (mut all_short, mut each_its_own) = (life.clone(), life.clone());
        all_short.set_out(g, 7, 8.0);
        let round = each_its_own.set_out_each_in_its_own_round(g, 7, 8.0);
        assert!(round == 8.0 || round == 16.0, "a world's round of {round} seconds");
        let mut longer_here = 0;
        for (s, b) in all_short.bodies.iter().zip(&each_its_own.bodies).filter(|(_, b)| b.alive && b.walk.is_some()) {
            assert!(farthest_apart(&b.stride_at(g, 0.0), &b.stride_at(g, round)) < 0.05, "does not close");
            let as_before = (0..16).all(|k| farthest_apart(&s.stride_at(g, 0.5 * k as f32), &b.stride_at(g, 0.5 * k as f32)) < 1e-3);
            if as_before {
                short += 1;
                assert!((1..16).all(|k| farthest_apart(&b.stride_at(g, 0.5 * k as f32), &b.stride_at(g, 8.0 + 0.5 * k as f32)) < 0.05), "a short walk does not begin again");
            } else { longer_here += 1; }
        }
        assert_eq!(round > 8.0, longer_here > 0, "the world's round is as long as its longest walk");
        long += longer_here;
    }
    assert!(short > 12 && long > 0, "{short} keep their walk, {long} walk longer");
}

#[test]
fn a_short_walk_is_heard_in_both_halves_of_a_long_round() {
    let mut heard = 0;
    for (g, life) in herds() {
        let mut life = life.clone();
        life.set_out(g, 7, 8.0);
        for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
            let (once, both) = (b.touches(g, 8.0), b.touches(g, 16.0));
            let halves = both.iter().fold([0usize; 2], |mut h, t| { h[(t.sec > 8.0) as usize] += 1; h });
            assert!(halves[1] == once.len() && halves[0] >= once.len(), "{} steps, then {halves:?}", once.len());
            heard += once.len();
        }
    }
    assert!(heard > 50, "only {heard} steps to judge by");
}

#[test]
fn eyes_grow_in_light_and_feelers_in_the_dark() {
    let (mut lit, mut dark) = (vec![], vec![]);
    for (g, life) in herds() {
        for b in life.bodies.iter().filter(|b| b.alive && b.ticks > 90) {
            let Some(w) = &b.walk else { continue };
            let m = &b.n[w.trunk[0] as usize];
            let seen = g.light[ground::at(m.x as usize, m.y as usize)];
            if seen > 0.2 { lit.push((w.eye, w.feeler)); } else if seen < 0.05 { dark.push((w.eye, w.feeler)); }
        }
    }
    assert!(lit.len() > 4 && dark.len() > 2, "too few to judge by: {} lit, {} dark", lit.len(), dark.len());
    let mean = |v: &[(f32, f32)], f: fn(&(f32, f32)) -> f32| v.iter().map(f).sum::<f32>() / v.len() as f32;
    assert!(mean(&lit, |s| s.0) > 1.8 * mean(&dark, |s| s.0), "eyes: lit {} dark {}", mean(&lit, |s| s.0), mean(&dark, |s| s.0));
    assert!(mean(&dark, |s| s.1) > 1.2 * mean(&lit, |s| s.1), "feelers: lit {} dark {}", mean(&lit, |s| s.1), mean(&dark, |s| s.1));
}

fn back_off_the_ground(g: &Ground, b: &body::Body, frame: usize) -> (u32, u32) {
    let now = b.stride_at(g, frame as f32 / 30.0);
    let (mut right, mut all) = (0, 0);
    for i in &now.walk.as_ref().expect("walks").trunk {
        let n = &now.n[*i as usize];
        let solid = |way: f32| (1..=12).filter(|d| { let (x, y) = (n.x + way * n.up.0 * *d as f32, n.y + way * n.up.1 * *d as f32); g.solid(ground::at(x.clamp(1.0, W as f32 - 2.0) as usize, y.clamp(1.0, H as f32 - 2.0) as usize)) }).count();
        let (above, below) = (solid(1.0), solid(-1.0));
        if above != below { all += 1; right += (below > above) as u32; }
    }
    (right, all)
}

fn walkers_on_ground(life: &body::Life) -> impl Iterator<Item = &body::Body> {
    life.bodies.iter().filter(|b| b.alive && b.walk.as_ref().is_some_and(|w| !w.swims))
}

#[test]
fn backs_point_away_from_the_ground_before_and_after_turning() {
    let (mut right, mut all) = (0, 0);
    for (g, life) in herds() {
        for b in walkers_on_ground(life).filter(|b| b.walk.as_ref().expect("walks").manner != walk::Manner::Rolls) {
            for k in (0..239).step_by(6).filter(|k| !b.walk.as_ref().expect("walks").turning(*k)) {
                let back = back_off_the_ground(g, b, k);
                (right, all) = (right + back.0, all + back.1);
            }
        }
    }
    assert!(all > 1000 && right as f32 > 0.9 * all as f32, "{right} of {all} parts of a back point away from the ground");
}

fn lies_stretched_out(g: &Ground, b: &body::Body, frame: usize) -> bool {
    let now = b.stride_at(g, frame as f32 / 30.0);
    let trunk = &now.walk.as_ref().expect("walks").trunk;
    trunk.windows(2).all(|pair| { let (a, z) = (&now.n[pair[0] as usize], &now.n[pair[1] as usize]); (a.x - z.x).hypot(a.y - z.y) > 0.3 * now.s })
}

const WORLDS_WITH_TURNING_WALKERS: u64 = 16;

fn turning_herds() -> &'static [(u64, (Ground, body::Life))] {
    static TURNING: std::sync::OnceLock<Vec<(u64, (Ground, body::Life))>> = std::sync::OnceLock::new();
    TURNING.get_or_init(|| in_many_worlds(WORLDS_WITH_TURNING_WALKERS, |seed| {
        let (g, mut life) = crowd(seed, None, 90);
        life.set_out(&g, seed, 8.0);
        (g, life)
    }))
}

#[test]
fn a_turn_never_tips_a_back_further_into_the_ground_than_it_was_at_either_end() {
    let (mut tipped, mut turns) = (0, 0);
    for (_, (g, life)) in turning_herds() {
        for b in walkers_on_ground(life) {
            let frames: Vec<usize> = (0..239).filter(|k| b.walk.as_ref().expect("walks").turning(*k)).collect();
            for turn in frames.chunk_by(|a, z| a + 1 == *z).filter(|turn| turn.len() > 2 && turn[0] > 0 && turn[turn.len() - 1] < 238 && [turn[0], turn[turn.len() - 1]].iter().all(|k| lies_stretched_out(g, b, *k))) {
                let shares: Vec<f32> = turn.iter().map(|k| back_off_the_ground(g, b, *k)).map(|(right, all)| if all < 4 { 1.0 } else { right as f32 / all as f32 }).collect();
                let worse_end = shares[0].min(shares[shares.len() - 1]);
                turns += 1;
                tipped += shares.iter().any(|share| *share < worse_end - 0.15) as u32;
            }
        }
    }
    println!("{tipped} of {turns} turns");
    assert!(turns > 15 && tipped * 10 < turns, "{tipped} of {turns} turns tip the back into the ground on the way round");
}

#[test]
fn a_crawler_with_no_room_draws_itself_in_and_keeps_its_tail_where_it_lies() {
    let all: Vec<(f32, f32)> = turning_herds().iter().flat_map(|(_, (g, life))| {
        walkers_on_ground(life).filter(|b| !b.dormant() && b.walk.as_ref().is_some_and(|w| w.crawls())).map(move |b| {
            let trunk = &b.walk.as_ref().expect("walks").trunk;
            let end = |sec: f32, i: u32| { let n = &b.stride_at(g, sec).n[i as usize]; (n.x, n.y) };
            let went = |i: u32| { let from = end(0.0, i); (1..8).map(|k| end(k as f32, i)).map(|p| (p.0 - from.0).hypot(p.1 - from.1)).fold(0.0, f32::max) / b.trunk_long() };
            (went(trunk[0]), went(trunk[trunk.len() - 1]))
        })
    }).collect();
    let still = all.iter().filter(|(head, _)| *head < 0.01).count();
    let drawn_in = all.iter().filter(|(head, tail)| *head > 0.05 && *tail < 0.03).count();
    println!("{} crawlers, {still} still, {drawn_in} draw themselves in", all.len());
    assert!(all.len() > 10 && still * 10 < all.len() && drawn_in > 0, "{still} of {} crawlers lie still, {drawn_in} draw themselves in", all.len());
}

#[test]
fn skin_forks_where_more_flows_through_it_and_walkers_of_one_world_differ_in_outline() {
    let (mut fed, mut starved, mut outlines) = (vec![], vec![], vec![]);
    for (_, life) in herds() {
        let walkers: Vec<_> = life.bodies.iter().filter(|b| b.alive && b.ticks > 90 && b.walk.is_some()).collect();
        for s in walkers.iter().flat_map(|b| &b.walk.as_ref().expect("walks").skin.shoots) {
            if s.twigs[0].flux > 0.4 { fed.push(s.twigs.len()); } else if s.twigs[0].flux < 0.1 { starved.push(s.twigs.len()); }
        }
        outlines.push(walkers.iter().map(|b| [b.drawn_out(), b.walk.as_ref().expect("walks").skin.shoots.len() as f32 / 14.0, b.t.form.spread, b.t.stiff]).collect::<Vec<_>>());
    }
    let twigs = |v: &[usize]| v.iter().sum::<usize>() as f32 / v.len().max(1) as f32;
    assert!(fed.len() > 5 && twigs(&fed) > 3.0 * twigs(&starved).max(1.0), "{} fed sprouts of {} twigs, {} starved of {}", fed.len(), twigs(&fed), starved.len(), twigs(&starved));
    for of_one_world in &outlines {
        let apart: Vec<f32> = of_one_world.iter().enumerate().flat_map(|(k, a)| of_one_world[k + 1..].iter().map(move |z| a.iter().zip(z).map(|(p, q)| (p - q) * (p - q)).sum::<f32>().sqrt())).collect();
        let mean = apart.iter().sum::<f32>() / apart.len() as f32;
        println!("walkers of one world are {mean:.2} apart");
        assert!(mean > 0.3, "walkers of one world are only {mean} apart");
    }
}

#[test]
fn none_eat_their_kin_and_only_eaters_of_flesh_grow_strong_jaws() {
    let (mut eaten, mut strong) = (0, 0);
    for (_, life) in herds() {
        for b in &life.bodies {
            if let Some(by) = b.eaten_by {
                let hunter = &life.bodies[by];
                assert!(hunter.t.unlikeness(&b.t) > hunt::ALIKE_ENOUGH_TO_BE_KIN && hunter.walk.is_some());
                eaten += 1;
            }
            if b.jaw > 0.25 { assert!(b.flesh_eaten > 0.0 || b.line > 0, "a jaw of {} never used", b.jaw); strong += 1; }
        }
    }
    assert!(eaten >= 3 && strong >= 2, "{eaten} eaten, {strong} strong jaws");
}

#[test]
fn life_is_strongest_at_its_own_temperature_and_fails_sooner_above_it() {
    let t = body::Traits { stiff: 0.5, reach: 0.5, hoard: 0.5, taste: 0.5, size: 0.5, warm: 0.5, range: 0.0, form: Default::default(), habit: Default::default() };
    let (best, wide) = (t.best_celsius(), body::Traits { range: 1.0, ..t });
    assert!(t.vigour(best, 0.0) > t.vigour(best - 5.0, 0.0) && t.vigour(best - 5.0, 0.0) > t.vigour(best + 5.0, 0.0));
    assert!(t.vigour(best, 0.0) > wide.vigour(best, 0.0) && t.vigour(best - 15.0, 0.0) < wide.vigour(best - 15.0, 0.0));
    assert!(t.vigour(best - 10.0, 1.0) > t.vigour(best - 10.0, 0.0), "hardship did not harden it");
}

#[test]
fn a_frozen_world_and_a_burning_one_both_keep_life_and_grow_their_own() {
    let living = |low: f32, high: f32| {
        let r = bent_rates(521);
        let mut g = plain_ground(521).clone();
        g.year = Some(warmth::Year { celsius: std::array::from_fn(|k| low + (high - low) * (0.5 - 0.5 * (k as f32 * std::f32::consts::TAU / climate::YEAR_PARTS as f32).cos())) });
        let mut life = body::Life::seed(&g, 521, 40);
        for _ in 0..200 { life.step(&mut g, &r, 521); }
        life.bodies.into_iter().filter(|b| b.alive).collect::<Vec<_>>()
    };
    let [cold, hot] = std::thread::scope(|t| [(-24.0, 5.0), (25.0, 60.0)].map(|(a, z)| t.spawn(move || living(a, z))).map(|h| h.join().expect("world")));
    let best = |v: &[body::Body]| v.iter().map(|b| b.t.best_celsius()).sum::<f32>() / v.len().max(1) as f32;
    assert!(cold.len() > 15 && hot.len() > 15, "{} alive in the cold, {} in the heat", cold.len(), hot.len());
    assert!(best(&hot) > best(&cold) + 15.0, "best at {} C in the cold, {} C in the heat", best(&cold), best(&hot));
}

#[cfg(feature = "default_look")]
#[test]
fn same_seed_same_picture() {
    let grown_apart = lived_on(grow_ground(3, &history::Canvas::make(3)), None, 8, None);
    let (a, b) = (run(3, None), grown_apart);
    assert!(draw::render(&a.0, &a.1, &a.1, &|_| 0.0) == draw::render(&b.0, &b.1, &b.1, &|_| 0.0));
}

#[test]
fn tissue_never_enters_whole_rock_and_every_body_is_one_net() {
    let (g, life) = crowd(4, None, 18);
    let mut seen = 0;
    for b in life.bodies.iter().filter(|b| b.alive) {
        for n in b.n.iter().filter(|n| n.alive) {
            let i = ground::at(n.x as usize, n.y as usize);
            assert!(g.open(i) || g.enter(i), "node at {},{} is inside {:?}", n.x, n.y, g.cell[i]);
            seen += 1;
        }
        let on_ground = |n: &body::Node| { let i = ground::at(n.x as usize, n.y as usize); g.solid(i) || body::touching(&g, i) };
        match &b.walk {
            None => assert!(b.n.iter().any(|n| n.alive && on_ground(n)), "a rooted body hangs in the air"),
            Some(w) if w.swims => {}
            Some(_) => assert!(b.share_carried_by_ground(&g) >= 0.5, "a walker hangs in the air at {:.0},{:.0}", b.n[b.hub as usize].x, b.n[b.hub as usize].y),
        }
        let (mut hit, mut stack) = (vec![false; b.n.len()], vec![b.hub]);
        while let Some(a) = stack.pop() { if !std::mem::replace(&mut hit[a as usize], true) { stack.extend(&b.n[a as usize].link); } }
        assert!(b.n.iter().zip(&hit).all(|(n, h)| n.alive == *h));
    }
    assert!(seen > 100, "only {seen} nodes lived, so the checks above proved little");
}

#[test]
fn blades_open_where_light_is_taken_and_the_side_edges_stay_dark() {
    // One world may be too barren to judge by, so three are pooled.
    let all: Vec<_> = std::thread::scope(|t| [401, 402, 412].map(|s| t.spawn(move || crowd(s, Some(0.7), 18))).into_iter().map(|h| h.join().expect("world")).collect());
    let n: Vec<_> = all.iter().flat_map(|w| w.1.bodies.iter().filter(|b| b.alive).flat_map(|b| &b.n).filter(|n| n.alive && n.air && n.age > 60.0)).collect();
    let avg = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let lit: Vec<_> = n.iter().filter(|n| n.light > 0.02).map(|n| n.fringe).collect();
    // A dark part that drinks or eats opens to that instead, so only the idle show what dark does.
    let dim: Vec<_> = n.iter().filter(|n| n.light < 0.005 && n.water + n.dead < 0.01).map(|n| n.fringe).collect();
    assert!(lit.len() > 20 && dim.len() > 20, "too few to judge by: {} lit, {} dim", lit.len(), dim.len());
    let (lit, dim) = (avg(lit), avg(dim));
    assert!(lit > 2.0 * dim && lit > 0.2, "fringe lit {lit} dim {dim}");
    for (g, _) in &all { for y in 1..H { for x in [0, W - 1] { assert!(g.film[ground::at(x, y)] == 0.0); } } }
}

fn with(seed: u64, t: body::Traits) -> Vec<body::Body> {
    let r = law::Rates { drift: 0.0, ..bent_rates(seed) };
    let mut g = plain_ground(seed).clone();
    let mut life = body::Life::seed(&g, seed, 10);
    life.bodies.iter_mut().for_each(|b| b.t = t);
    for _ in 0..300 { life.step(&mut g, &r, seed); }
    life.bodies.into_iter().filter(|b| b.alive && b.count > 8).collect()
}

#[test]
fn reach_spaces_the_forks_and_hoard_fills_the_store() {
    let t = body::Traits { stiff: 0.6, reach: 0.1, hoard: 0.1, taste: 0.1, size: 0.8, warm: 0.4, range: 0.5, form: Default::default(), habit: Default::default() };
    let forks = |v: &[body::Body]| {
        let f: usize = v.iter().flat_map(|b| &b.n).filter(|n| n.alive && n.link.len() > 2).count();
        f as f32 / v.iter().map(|b| b.count).sum::<usize>() as f32
    };
    let fat = |v: &[body::Body]| v.iter().flat_map(|b| &b.n).filter(|n| n.alive).map(|n| n.fat).sum::<f32>() / v.iter().map(|b| b.count).sum::<usize>() as f32;
    // One world may be too barren to judge a trait by, so eight are pooled.
    let pool = |t: body::Traits| std::thread::scope(|q| [401, 402, 403, 404, 405, 406, 407, 412].map(|s| q.spawn(move || with(s, t))).into_iter().flat_map(|h| h.join().expect("world")).collect::<Vec<_>>());
    let [base, long, full] = std::thread::scope(|q| [t, body::Traits { reach: 1.0, ..t }, body::Traits { hoard: 1.0, ..t }].map(|t| q.spawn(move || pool(t))).map(|h| h.join().expect("a pool")));
    assert!(!base.is_empty() && !long.is_empty() && !full.is_empty(), "a kind died out: {} {} {}", base.len(), long.len(), full.len());
    assert!(forks(&base) > 2.0 * forks(&long), "forks per node: short {} long {}", forks(&base), forks(&long));
    assert!(fat(&full) > 2.0 * fat(&base), "store per node: lean {} full {}", fat(&base), fat(&full));
}

#[test]
fn every_episode_can_follow_every_history_at_full_force() {
    for (n, act) in history::ACTS.into_iter().enumerate() {
        let mut c = history::Canvas::make(500 + n as u64);
        c.act(act, 1.0, &mut rng::Rng::new(n as u64));
        let ground = c.mat.iter().filter(|m| **m != 0).count() as f32 / c.mat.len() as f32;
        assert!((0.05..0.98).contains(&ground), "{act:?} left {ground} of the canvas as ground");
        assert!(c.mat.iter().all(|m| *m as usize <= c.kinds.len()));
    }
}

#[test]
fn limbs_turn_most_at_joints_and_never_part_or_enter_the_ground() {
    let (mut at_joint, mut between) = (vec![], vec![]);
    let worlds: Vec<_> = std::thread::scope(|t| [401, 402, 412].map(|w| t.spawn(move || { let (g, l) = crowd(w, Some(0.5), 40); let (a, b) = (l.sway(&g, 0.0), l.sway(&g, 0.5)); (g, l, a, b) })).into_iter().map(|h| h.join().expect("world")).collect());
    for (g, l, a, b) in &worlds {
    for ((o, p), q) in l.bodies.iter().zip(&a.bodies).zip(&b.bodies).filter(|((o, _), _)| o.alive && o.walk.is_none()) {
        for (i, n) in o.n.iter().enumerate().filter(|(_, n)| n.alive) {
            if g.open(ground::at(n.x as usize, n.y as usize)) { assert!(g.open(ground::at(q.n[i].x as usize, q.n[i].y as usize))); }
            for c in n.link.iter().map(|c| *c as usize) {
                let long = |b: &body::Body| (b.n[i].x - b.n[c].x).hypot(b.n[i].y - b.n[c].y);
                assert!((long(q) - long(o)).abs() < 0.05, "a limb went from {} to {}", long(o), long(q));
            }
            if !n.air || n.run == 0.0 || n.link.len() != 2 { continue; }
            let bow = |b: &body::Body| { let (u, w) = (&b.n[n.link[0] as usize], &b.n[n.link[1] as usize]); (b.n[i].y - u.y).atan2(b.n[i].x - u.x) - (w.y - b.n[i].y).atan2(w.x - b.n[i].x) };
            let d = (bow(p) - bow(q)).sin().abs();
            if n.inner.flex > 0.4 { at_joint.push(d) } else if n.inner.flex < 0.05 { between.push(d) }
        }
    } }
    let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    assert!(at_joint.len() > 4 && between.len() > 20, "too few to judge by: {} joints, {} others", at_joint.len(), between.len());
    assert!(avg(&at_joint) > 2.0 * avg(&between), "turn at joints {} between {}", avg(&at_joint), avg(&between));
}

/// Rooting and roaming must come out of stiffness, since no code asks for either.
#[test]
fn soft_bodies_roam_and_stiff_bodies_stand() {
    let steps = |s: f32| {
        // Steps are counted per part, and the small and the large differ in parts, so size is held.
        // Water bears weight, so only standing in air tells the two apart.
        let (mut path, mut n, mut up) = (0, 0, 0.0f32);
        let worlds: Vec<_> = std::thread::scope(|t| [401, 402, 403, 404, 405, 406, 407, 412].map(|w| t.spawn(move || sized(w, Some(s), 18, Some(1.0)))).into_iter().map(|h| h.join().expect("world")).collect());
        for (g, l) in &worlds {
            path += l.bodies.iter().map(|b| b.path.len()).sum::<usize>();
            n += l.bodies.iter().map(|b| b.count).sum::<usize>();
            // Each world's furthest, averaged: a single part left above a falling water line would decide a plain maximum.
            up += l.bodies.iter().flat_map(|b| &b.n).filter(|n| n.alive && g.cell[ground::at(n.x as usize, n.y as usize)] != Cell::Water).map(|n| n.run).fold(0.0, f32::max) / worlds.len() as f32;
        }
        (path as f32 / n as f32, up)
    };
    let (soft, stiff) = (steps(0.05), steps(0.6));
    assert!(soft.0 > 3.0 * stiff.0, "hub steps per node: soft {} stiff {}", soft.0, stiff.0);
    assert!(stiff.1 > 5.0 * soft.1.max(1.0), "free-standing run: soft {} stiff {}", soft.1, stiff.1);
}

fn grown_a_little() -> crate::World {
    let mut w = crate::World::grow(&crate::Recipe::of_seed(405));
    for _ in 0..10 { w.step(); }
    w
}

#[test]
fn weather_that_turns_to_what_it_was_changes_nothing() {
    let (mut turned, mut left_alone) = (grown_a_little(), grown_a_little());
    turned.turn_the_weather(turned.ground.land);
    for w in [&mut turned, &mut left_alone] { for _ in 0..10 { w.step(); } }
    let held = |w: &crate::World| w.life.bodies.iter().map(|b| (b.alive, b.count, b.store)).collect::<Vec<_>>();
    assert!(turned.ground.water_cap == left_alone.ground.water_cap && held(&turned) == held(&left_alone));
}

#[test]
fn a_drier_sky_keeps_the_land_and_everyone_on_it_and_holds_less_water_in_the_soil() {
    let mut w = grown_a_little();
    let (land, wood, living, water) = (w.ground.cell.clone(), w.ground.limbs.len(), w.life.bodies.iter().map(|b| (b.alive, b.count)).collect::<Vec<_>>(), w.ground.water_cap.iter().sum::<f32>());
    w.turn_the_weather(land::Land { wet: 0.0, ..w.ground.land });
    assert!(w.ground.cell == land && w.ground.limbs.len() == wood && w.life.bodies.iter().map(|b| (b.alive, b.count)).collect::<Vec<_>>() == living);
    assert!(w.ground.water_cap.iter().sum::<f32>() < water);
}
