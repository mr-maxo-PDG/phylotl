#[allow(dead_code)]
#[path = "../src/rng.rs"]
mod rng;
#[allow(dead_code)]
#[path = "../src/sky.rs"]
mod sky;
#[allow(dead_code)]
#[path = "../src/weather.rs"]
mod weather;
use sky::{Globe, Path, Sky};
use weather::{cloud_cover, full_air_mm, Region, Weather, PLACES};

fn sky(tilt_degrees: f64, shine: f64) -> Sky {
    let star = Globe { mass: 332_946.0, radius: 109.1, round: None, path: Path::default() };
    let world = Globe { mass: 1.0, radius: 1.0, round: Some(0), path: Path { far: 23_455.0, hours: 8766.0, ..Default::default() } };
    Sky::of(vec![star, world], shine, 24.0, tilt_degrees.to_radians(), 1.0)
}

fn half_sea(latitude_degrees: f64) -> Region {
    Region { sea: std::array::from_fn(|i| i < PLACES / 2), height_kilometres: [0.0; PLACES], home: 70, latitude_radians: latitude_degrees.to_radians() }
}

#[derive(Default, Debug)]
struct Sums {
    falls_mm: Vec<f64>,
    snow_mm: Vec<f64>,
    cloud: f64,
    heat: f64,
    coldest: f32,
    hottest: f32,
    wind: f64,
    strongest: f32,
    wettest_hour: f32,
}

fn watch(w: &mut Weather, sky: &Sky, settle_days: usize, days: usize) -> Sums {
    w.until(sky, w.hour + settle_days as f64 * 24.0);
    let mut s = Sums { falls_mm: vec![0.0; PLACES], snow_mm: vec![0.0; PLACES], coldest: 999.0, hottest: -999.0, ..Default::default() };
    let steps = days * 48;
    for _ in 0..steps {
        let now = sky.at(w.hour, w.region.latitude_radians);
        w.step(&now);
        for (i, p) in w.places.iter().enumerate() {
            s.falls_mm[i] += p.falls_mm_per_hour as f64 * 0.5;
            s.snow_mm[i] += (p.falls_mm_per_hour * p.falls_as_snow) as f64 * 0.5;
            s.strongest = s.strongest.max(p.wind_metres_per_second.abs());
            s.wettest_hour = s.wettest_hour.max(p.falls_mm_per_hour);
        }
        let (home, heat) = (&w.places[w.region.home], w.celsius(&now, w.region.home));
        s.cloud += cloud_cover(home.cloud_mm) as f64 / steps as f64;
        s.heat += heat as f64 / steps as f64;
        s.wind += home.wind_metres_per_second.abs() as f64 / steps as f64;
        s.coldest = s.coldest.min(heat);
        s.hottest = s.hottest.max(heat);
    }
    s
}

fn all(v: &[f64]) -> f64 { v.iter().sum() }

#[test]
fn water_is_moved_but_never_made_or_lost() {
    let sky = sky(23.4, 1.0);
    let mut w = Weather::start(5, half_sea(40.0), 0.0);
    let had = w.water_held_mm();
    w.until(&sky, 24.0 * 120.0);
    assert!(w.places.iter().all(|p| p.vapour_mm >= 0.0 && p.cloud_mm >= 0.0 && p.soil_mm >= 0.0 && p.snow_mm >= 0.0));
    assert!((w.water_held_mm() - had).abs() < 0.5, "had {had}, now {}", w.water_held_mm());
}

#[test]
fn no_sun_stops_the_rain_and_no_water_never_starts_it() {
    let lit = all(&watch(&mut Weather::start(5, half_sea(20.0), 0.0), &sky(23.4, 1.0), 60, 60).falls_mm);
    let dark = all(&watch(&mut Weather::start(5, half_sea(20.0), 0.0), &sky(23.4, 0.001), 60, 60).falls_mm);
    let mut desert = Weather::start(5, Region { sea: [false; PLACES], ..half_sea(20.0) }, 0.0);
    desert.places.iter_mut().for_each(|p| { p.soil_mm = 0.0; p.vapour_mm = 0.5; });
    let dry = all(&watch(&mut desert, &sky(23.4, 1.0), 10, 60).falls_mm);
    assert!(lit > 500.0, "a lit world rains {lit} mm over all its places");
    assert!(dark < 0.02 * lit, "dark {dark} against {lit}");
    assert!(dry < 0.001 * lit, "dry {dry} against {lit}");
}

#[test]
fn a_leaning_world_has_seasons_and_an_upright_one_has_none() {
    let summer_over_winter = |tilt: f64| {
        let sky = sky(tilt, 1.0);
        let heat = |season: f64| {
            let hour = sky.when(season, 0.0);
            watch(&mut Weather::start(5, half_sea(50.0), hour - 24.0 * 40.0), &sky, 40, 20).heat
        };
        heat(0.35) - heat(0.85)
    };
    let (leaning, upright) = (summer_over_winter(23.4), summer_over_winter(0.0));
    assert!(leaning > 8.0, "summer is {leaning} warmer than winter");
    assert!(upright.abs() < 3.0, "without a lean the same dates differ by {upright}");
}

#[test]
fn the_side_of_a_range_that_meets_the_wind_is_wetter() {
    let mut region = half_sea(48.0);
    for (i, h) in region.height_kilometres.iter_mut().enumerate() { *h = (2.4 - 0.6 * (i as f32 - 70.0).abs()).max(0.0); }
    let (mut windward, mut lee) = (0.0, 0.0);
    for seed in 0..4 {
        let s = watch(&mut Weather::start(seed, region.clone(), 0.0), &sky(23.4, 1.0), 40, 80);
        windward += all(&s.falls_mm[66..70]);
        lee += all(&s.falls_mm[71..75]);
    }
    println!("windward {windward:.0} mm, lee {lee:.0} mm");
    assert!(windward > 1.4 * lee && lee > 0.01 * windward, "windward {windward} mm, lee {lee} mm");
}

#[test]
fn no_storm_sits_in_one_place_and_starves_the_rest() {
    for latitude in [0.0, 25.0, 50.0, 75.0] {
        let s = watch(&mut Weather::start(5, half_sea(latitude), 0.0), &sky(23.4, 1.0), 40, 60);
        let (most, mean) = (s.falls_mm.iter().copied().fold(0.0, f64::max), all(&s.falls_mm) / PLACES as f64);
        assert!(most < 15.0 * mean, "at {latitude} one place gets {} times its share", most / mean);
        assert!(all(&s.falls_mm[48..]) > 0.0, "no water ever reaches the land at {latitude}");
    }
}

#[test]
fn the_same_world_has_the_same_weather() {
    let run = || {
        let mut w = Weather::start(9, Region::born(9, 0.5), 0.0);
        w.until(&sky(23.4, 1.0), 24.0 * 50.0);
        format!("{:?}", w.places)
    };
    assert_eq!(run(), run());
}

#[test]
fn a_year_by_latitude_stays_within_what_air_can_do() {
    let sky = sky(23.4, 1.0);
    let mut wrong = vec![];
    for latitude in [0.0, 25.0, 50.0, 75.0] {
        for season in [0.25, 0.75] {
            let hour = sky.when(season, 0.0);
            let s = watch(&mut Weather::start(5, half_sea(latitude), hour - 24.0 * 40.0), &sky, 40, 40);
            let land_mm_per_day = |v: &[f64]| all(&v[48..]) / 48.0 / 40.0;
            println!("lat {latitude:>2} season {season}: {:.0}..{:.0} C mean {:.0}, cloud {:.2}, wind {:.1} strongest {:.0} m/s, land falls {:.1} of it snow {:.1} mm/day, wettest hour {:.1} mm",
                s.coldest, s.hottest, s.heat, s.cloud, s.wind, s.strongest, land_mm_per_day(&s.falls_mm), land_mm_per_day(&s.snow_mm), s.wettest_hour);
            if s.strongest >= 26.0 { wrong.push(format!("wind hits its limit at {latitude}: {}", s.strongest)); }
            if land_mm_per_day(&s.falls_mm) > 9.0 { wrong.push(format!("{} mm a day at {latitude}", land_mm_per_day(&s.falls_mm))); }
            if s.heat > 34.0 { wrong.push(format!("mean {} C at {latitude}", s.heat)); }
            if s.coldest < -80.0 || s.hottest > 60.0 { wrong.push(format!("{} to {} C at {latitude}", s.coldest, s.hottest)); }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn rain_that_falls_and_dries_again_makes_no_heat() {
    for (tilt, latitude, shine) in [(43.0, 64.0, 1.0), (57.0, 62.0, 1.0), (6.0, 33.0, 1.15), (57.0, 62.0, 1.15)] {
        let sky = sky(tilt, shine);
        let hour = sky.when(0.28, 0.0);
        let sky_alone = sky.at(hour, f64::to_radians(latitude)).day_mean_celsius;
        let mut wet = Weather::start(5, half_sea(latitude), hour - 24.0 * 40.0);
        wet.places.iter_mut().for_each(|p| p.soil_mm = 60.0);
        let s = watch(&mut wet, &sky, 40, 20);
        println!("tilt {tilt} lat {latitude} shine {shine}: sky alone {sky_alone:.0} C, mean {:.0}, hottest {:.0}, wettest hour {:.1} mm", s.heat, s.hottest, s.wettest_hour);
        assert!(s.heat < sky_alone as f64 + 12.0, "tilt {tilt} latitude {latitude}: {} C under a sky that gives {sky_alone}", s.heat);
        assert!(s.wettest_hour < 0.2 * full_air_mm(sky_alone), "tilt {tilt} latitude {latitude}: {} mm in an hour from air that holds {}", s.wettest_hour, full_air_mm(sky_alone));
    }
}

#[test]
fn a_sea_freezes_in_polar_winter_and_melts_in_the_tropics() {
    let sky = sky(23.4, 1.0);
    let winter = sky.when(0.75, 0.0);
    let sea_after = |latitude: f64, frozen_mm: f32| {
        let mut w = Weather::start(5, half_sea(latitude), winter - 24.0 * 60.0);
        for p in &mut w.places[..PLACES / 2] { p.ice_on_standing_water_mm = frozen_mm; }
        w.until(&sky, winter);
        let now = sky.at(w.hour, w.region.latitude_radians);
        let celsius = (0..PLACES / 2).map(|i| w.celsius(&now, i)).sum::<f32>() / 48.0;
        (w.places[24].ice_on_standing_water_mm, celsius, w.from_sea_mm)
    };
    let (polar, tropic) = (sea_after(75.0, 0.0), sea_after(0.0, 500.0));
    println!("polar {polar:?} tropic {tropic:?}");
    assert!(polar.0 > 200.0 && polar.0 < 4000.0 && tropic.0 == 0.0);
}

#[test]
fn a_sea_that_enters_spring_under_ice_stays_colder_and_gives_less_water() {
    let sky = sky(23.4, 1.0);
    let spring = sky.when(0.08, 0.0);
    let month_after = |frozen_mm: f32| {
        let mut w = Weather::start(5, half_sea(60.0), spring);
        for p in &mut w.places[..PLACES / 2] { p.ice_on_standing_water_mm = frozen_mm; }
        let mut celsius = 0.0;
        for _ in 0..30 * 48 {
            let now = sky.at(w.hour, w.region.latitude_radians);
            w.step(&now);
            celsius += (0..PLACES / 2).map(|i| w.celsius(&now, i)).sum::<f32>() / 48.0 / (30.0 * 48.0);
        }
        (celsius, w.from_sea_mm, w.places[24].ice_on_standing_water_mm)
    };
    let (open, capped) = (month_after(0.0), month_after(3000.0));
    println!("open {open:?} capped {capped:?}");
    assert!(open.2 == 0.0 && capped.2 > 0.0, "the open sea froze or the frozen one melted: {open:?} {capped:?}");
    assert!(capped.0 < open.0 - 0.5, "under ice {} C, open {} C", capped.0, open.0);
    assert!(capped.1 < open.1, "under ice {} mm, open {} mm", capped.1, open.1);
}
