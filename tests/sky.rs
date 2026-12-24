#[allow(dead_code)]
#[path = "../src/rng.rs"]
mod rng;
#[allow(dead_code)]
#[path = "../src/sky.rs"]
mod sky;
use sky::{Globe, Path, Sky};
use std::f64::consts::PI;

fn ours(tilt: f64, moon_start: f64) -> Sky {
    let star = Globe { mass: 332_946.0, radius: 109.1, round: None, path: Path::default() };
    let world = Globe { mass: 1.0, radius: 1.0, round: Some(0), path: Path { far: 23_455.0, oval: 0.0167, hours: 8766.0, ..Default::default() } };
    let moon = Globe { mass: 0.0123, radius: 0.2727, round: Some(1), path: Path { far: 60.27, start_at: moon_start, hours: 655.7, ..Default::default() } };
    Sky::of(vec![star, world, moon], 1.0, 24.0, tilt.to_radians(), 1.0)
}

fn born(s: u64) -> Sky { let u = |k| rng::hash(s, k, 7); Sky::born(s, u(1), 0.5 + u(2)) }
fn near(a: f64, b: f64, by: f64, what: &str) { assert!((a - b).abs() <= by, "{what}: {a}, should be {b}"); }

#[test]
fn our_own_days_and_seasons_come_out_right() {
    let s = ours(23.44, 0.0);
    let lat = 51.5f64.to_radians();
    let day = |season| s.at(s.when(season, 0.0), lat).daylight_hours as f64;
    near(day(0.25), 16.4, 0.2, "midsummer day in hours");
    near(day(0.75), 7.6, 0.2, "midwinter day in hours");
    near(day(0.0), 12.0, 0.1, "equinox day in hours");
    near((s.at(s.when(0.25, 0.0), lat).sun[1] as f64).asin().to_degrees(), 90.0 - 51.5 + 23.4, 0.3, "midsummer noon height");
    for k in 1..12 { near(s.at(s.when(k as f64 / 12.0, 0.0), lat).season as f64, k as f64 / 12.0, 0.005, "season asked for"); }
}

#[test]
fn noon_stays_noon_all_year_though_the_stars_turn_once_more() {
    for s in [ours(23.44, 0.0), born(3), born(4)] {
        for k in 0..40 {
            let whole_days = (s.year_hours() / s.day_hours * k as f64 / 40.0).floor();
            let east = s.at(whole_days * s.day_hours, 0.0).sun[0];
            assert!(east.abs() < 0.75, "day {whole_days}: the sun stands {east} to the east at noon");
        }
    }
}

#[test]
fn our_own_warmth_is_about_right_and_lags_the_sun() {
    let s = ours(23.44, 0.0);
    let mean = |lat: f64| (0..24).map(|k| s.at(s.when(k as f64 / 24.0, 0.25), lat.to_radians()).heat_celsius as f64).sum::<f64>() / 24.0;
    println!("yearly warmth at 0, 51.5 and 90 degrees: {:.1} {:.1} {:.1}", mean(0.0), mean(51.5), mean(90.0));
    near(mean(0.0), 27.0, 6.0, "equator");
    near(mean(51.5), 9.0, 8.0, "mid latitude");
    near(mean(90.0), -18.0, 14.0, "pole");
    let lat = 51.5f64.to_radians();
    let warmest = |of: &dyn Fn(usize) -> f64, n: usize| (0..n).max_by(|a, b| of(*a).total_cmp(&of(*b))).unwrap();
    let part = warmest(&|k| s.at(s.when(k as f64 / 48.0, 0.0), lat).heat_celsius as f64, 48);
    assert!((13..=18).contains(&part), "warmest at {part} of 48; midsummer is 12");
    let noon = s.when(0.25, 0.0);
    let half = warmest(&|k| s.at(noon + k as f64 * 0.5 - 6.0, lat).heat_celsius as f64, 36);
    assert!((13..=22).contains(&half), "warmest at half hour {half}; noon is 12");
}

#[test]
fn tides_grow_when_sun_and_moon_line_up() {
    let mut s = ours(23.44, 0.0);
    let high = |s: &Sky, from: f64| (0..100).map(|k| s.at(from + k as f64 * 0.25, 0.0).tide).fold(f32::MIN, f32::max) as f64;
    let days: Vec<f64> = (0..30).map(|d| high(&s, d as f64 * 24.0)).collect();
    let (most, least) = (days.iter().cloned().fold(0.0, f64::max), days.iter().cloned().fold(9.0, f64::min));
    println!("highest tide of a day, over a month: {least:.2} to {most:.2}");
    assert!(most > 1.25 && most < 1.65, "highest tide of the month {most}");
    assert!(least < 0.85 * most, "tides hardly vary: {least} to {most}");
    s.globes.truncate(2);
    let equinox = s.when(0.0, 0.0);
    near(high(&s, equinox), 0.46, 0.05, "tide of the sun alone");
}

#[test]
fn a_moon_before_the_sun_hides_it_and_a_full_moon_stands_opposite() {
    let now = ours(0.0, PI).at(0.0, 0.0);
    assert!(now.eclipsed > 0.85 && now.sunlight < 0.15, "hidden {} light {}", now.eclipsed, now.sunlight);
    let m = &ours(0.0, 0.0).seen(12.0, 0.0)[0];
    assert!(m.lit > 0.98 && m.dir[1] > 0.95, "at midnight a full moon stands high: lit {} up {}", m.lit, m.dir[1]);
    near(m.bright as f64, 1.0, 0.12, "light of our full moon");
}

#[test]
fn low_sun_is_red_and_dusk_fades() {
    let s = ours(23.44, 0.0);
    let at = |past| s.at(s.when(0.0, past), 0.0);
    let (noon, low, dusk, night) = (at(0.0), at(0.24), at(0.27), at(0.5));
    assert!(noon.beam[2] > 0.75 && low.beam[0] > 3.0 * low.beam[2], "noon {:?} low {:?}", noon.beam, low.beam);
    assert!(noon.skylight > low.skylight && low.skylight > dusk.skylight && dusk.skylight > 0.0 && night.skylight < 1e-6);
    assert!(at(-0.2).sun[0] > 0.5 && at(0.2).sun[0] < -0.5, "the sun rises in the east");
}

#[test]
fn every_seed_gives_a_sky_that_holds_together() {
    let (mut moons, mut warm, mut days) = ([0; 4], vec![], vec![]);
    for seed in 0..400 {
        let s = born(seed);
        moons[s.globes.iter().filter(|g| g.round == Some(1)).count()] += 1;
        for g in &s.globes[1..] {
            assert!(g.path.far * (1.0 - g.path.oval) > 2.0 * s.globes[g.round.unwrap()].radius, "seed {seed}: a globe grazes what it circles");
            assert!(g.mass < 0.01 * s.globes[0].mass && g.mass > 0.0 && g.radius > 0.0);
        }
        for around in [0, 1] {
            let mut v: Vec<_> = s.globes[1..].iter().filter(|g| g.round == Some(around)).map(|g| (g.path.far * (1.0 - g.path.oval), g.path.far * (1.0 + g.path.oval))).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(v.windows(2).all(|w| w[0].1 < w[1].0), "seed {seed}: paths cross {v:?}");
        }
        for (k, lat) in [-1.5, -0.8, 0.0, 0.6, 1.5].into_iter().enumerate() {
            let n = s.at(s.when(k as f64 / 5.0, 0.13 * k as f64), lat);
            let all = [n.sun[0], n.sun[1], n.sun[2], n.sun_wide_radians, n.sunlight, n.skylight, n.moonlight, n.heat_celsius, n.daylight_hours, n.tide, n.eclipsed];
            assert!(all.iter().all(|v| v.is_finite()), "seed {seed}: {n:?}");
            assert!((0.0..=1.0).contains(&n.eclipsed) && n.sunlight >= 0.0 && n.daylight_hours >= 0.0 && n.daylight_hours <= s.day_hours as f32 + 0.01);
            assert!(n.tide.abs() < 60.0, "seed {seed}: tide {}", n.tide);
        }
        warm.push((0..12).map(|k| s.at(s.when(k as f64 / 12.0, 0.25), 0.6).heat_celsius).sum::<f32>() / 12.0);
        days.push(s.year_hours() / s.day_hours);
    }
    warm.sort_by(f32::total_cmp);
    days.sort_by(f64::total_cmp);
    println!("moons {moons:?}; yearly warmth at 34 degrees {:.0} {:.0} {:.0}; days in a year {:.0} {:.0} {:.0}", warm[0], warm[200], warm[399], days[0], days[200], days[399]);
    assert!(moons.iter().all(|m| *m > 20), "{moons:?}");
    assert!(warm[0] > -30.0 && warm[399] < 60.0, "warmth from {} to {}", warm[0], warm[399]);
    assert!(days[399] > 5.0 * days[0]);
}

#[test]
fn same_seed_same_sky_and_prints_a_sign_to_compare_builds() {
    let sign = || (0..60).fold(0u64, |h, seed| {
        let s = born(seed);
        let n = s.at(s.when(0.3, 0.2) + 1000.0 * s.year_hours(), 0.7);
        format!("{n:?}{:?}", s.seen(5.0, 0.7)).bytes().fold(h, |h, b| rng::mix(h ^ b as u64))
    });
    let a = sign();
    assert_eq!(a, sign());
    println!("sign {a:016x}");
    for s in 1..7 { println!("seed {s}: {}", born(s).tell()); }
}
