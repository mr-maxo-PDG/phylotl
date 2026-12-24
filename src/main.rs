mod body;
mod climate;
mod crawl;
mod day;
mod den;
mod draw;
mod ear;
mod flow;
mod fly;
mod ground;
mod history;
mod skin;
mod warmth;
mod warren;
mod growth;
mod motion;
mod hunt;
mod land;
mod net;
mod organ;
mod lattice;
mod miniature;
mod law;
mod rng;
mod seep;
mod shed;
mod root;
#[allow(dead_code)]
mod sky;
mod small;
mod sound;
mod stand;
mod tone;
mod traffic;
mod walk;
#[allow(dead_code)]
mod weather;
mod wind;

use ground::{Cell, Ground, H, W};
use std::time::Instant;

const USAGE: &str = "phylotl --seed N --ticks T --out DIR [--snap t1,t2] [--bodies N] [--set rate=value]... [--land trait=0..1,...] [--figure CELLS] [--season 0..1] [--time SHARE_OF_DAY_PAST_NOON] [--weather any|clear|cloud|rain|snow|moon] [--climate] [--unweathered] [--frames N] [--plate] [--sound SECONDS [--ear X,Y|STEM] [--stems]] | --rates";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mut seed, mut ticks, mut out, mut snap, mut bodies) = (1u64, 1000u32, ".".to_string(), vec![], 150usize);
    let mut r = law::Rates::default();
    let mut laid: Vec<(String, f32)> = vec![];
    let (mut season, mut past_noon, mut wanted, mut climate, mut weathered) = (None, None, day::Wanted::Any, false, true);
    let (mut secs, mut ear, mut stems) = (0.0f32, String::new(), false);
    let (mut i, mut grey, mut figure, mut frames, mut plate, mut shapes) = (0, false, 0.0f32, 0usize, false, false);
    let mut tell = false;
    while i < a.len() {
        if a[i] == "--grey" { grey = true; i += 1; continue; }
        if a[i] == "--tell" { tell = true; i += 1; continue; }
        if a[i] == "--shapes" { shapes = true; i += 1; continue; }
        if a[i] == "--plate" { plate = true; i += 1; continue; }
        if a[i] == "--unweathered" { weathered = false; i += 1; continue; }
        if a[i] == "--climate" { climate = true; i += 1; continue; }
        if a[i] == "--stems" { stems = true; i += 1; continue; }
        if a[i] == "--rates" { for (k, v) in r.list() { println!("{k} = {v}"); } return; }
        let v = a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--seed" => seed = v.parse().expect("seed"),
            "--ticks" => ticks = v.parse().expect("ticks"),
            "--out" => out = v,
            "--figure" => figure = v.parse().expect("height in cells"),
            "--sound" => secs = v.parse().expect("seconds"),
            "--ear" => ear = v,
            "--season" => season = Some(v.parse().expect("season 0..1")),
            "--time" => past_noon = Some(v.parse().expect("share of a day past noon")),
            "--weather" => wanted = day::Wanted::named(&v).expect("any, clear, cloud, rain, snow or moon"),
            "--frames" => frames = v.parse().expect("frames of one round of wind"),
            "--bodies" => bodies = v.parse().expect("bodies"),
            "--snap" => snap = v.split(',').map(|s| s.parse::<u32>().expect("snap")).collect(),
            "--land" => for p in v.split(',') {
                let (k, x) = p.split_once('=').expect("trait=0..1");
                laid.push((k.to_string(), x.parse().expect("number")));
            },
            "--set" => {
                let (k, x) = v.split_once('=').expect("rate=value");
                assert!(r.set(k, x.parse().expect("number")), "no rate named {k}");
            }
            "--help" => { println!("{USAGE}"); return; }
            o => panic!("unknown option {o}\n{USAGE}"),
        }
        i += 2;
    }
    std::fs::create_dir_all(&out).expect("out dir");
    let t = Instant::now();
    if grey {
        let mut c = history::Canvas::make(seed);
        if weathered { c.latest_age(&climate::Climate::of(seed, &land::Land::born(seed)).latest_age()); println!("seed {seed}: {} woody shoots, {} dens", root::overgrow(&mut c, seed), den::settle_diggers(&mut c, seed)); c.clear_crumbs(); c.let_shut_water_out(); c.clear_crumbs(); }
        println!("seed {seed}: {}", c.explored().tell());
        let (x, y) = c.frame(W, H);
        let rooms = c.caverns(x, y, W, H);
        let show = |r: &(usize, usize, usize)| format!("{} cells {} wide {} high", r.0, r.1, r.2);
        let unrest: Vec<String> = (0..9).map(|k| format!("{:.1}", c.restless(x + k * (W - 1) / 8))).collect();
        println!("seed {seed}: {}; restless {}; caverns {}, largest {}", c.tell(), unrest.join(" "), rooms.len(), rooms.first().map_or("none".into(), show));
        std::fs::write(format!("{out}/s{seed}.png"), draw::png(&c.grey(x, y, W, H), W, H, 1)).expect("write png");
        return;
    }
    let mut land = land::Land::born(seed);
    for (k, x) in &laid { assert!(land.set(k, *x), "no land trait named {k}"); }
    if climate { println!("seed {seed}: {}", day::Day::born(seed, &land, season, past_noon, wanted).1); println!("seed {seed}: {}", climate::Climate::of(seed, &land).tell()); return; }
    land.bend(&mut r);
    let year = weathered.then(|| climate::Climate::of(seed, &land));
    if let Some(year) = &year { year.bend(&mut r); println!("seed {seed}: {}", year.tell()); }
    let rates_at = |tick: usize| year.as_ref().map_or_else(|| r.clone(), |y| y.rates(&r, tick));
    println!("seed {seed}: land {}", land.list().iter().map(|(k, v)| format!("{k} {v:.2}")).collect::<Vec<_>>().join(", "));
    let mut c = history::Canvas::make(seed);
    if let Some(year) = &year { c.latest_age(&year.latest_age()); println!("seed {seed}: {} woody shoots, {} dens", root::overgrow(&mut c, seed), den::settle_diggers(&mut c, seed)); c.clear_crumbs(); c.let_shut_water_out(); c.clear_crumbs(); println!("seed {seed}: its latest age {:.2?}", year.latest_age()); }
    println!("seed {seed}: {}", c.tell());
    let mut g = Ground::make(seed, &r, land, &c);
    g.year = year.as_ref().map(|y| y.year());
    println!("seed {seed}: {}; {}; {}", g.small.tell(), g.crawl.tell(), g.seep.tell());
    if weathered { println!("seed {seed}: weather took {} cells of rock and laid down {}", g.weathered[0], g.weathered[1]); }
        let cave = (0..W * H).filter(|i| g.under[*i] && matches!(g.cell[*i], Cell::Air | Cell::Water)).count();
    let gs = t.elapsed().as_secs_f32();
    // An earlier generation on the same land: its dead are the fossils, its living stand in the slices behind and in front.
    let mut past = g.clone();
    let mut elder = body::Life::seed(&past, seed ^ 0xE1DE, bodies / 2);
    for tick in 0..r.elder as usize { elder.step(&mut past, &rates_at(tick), seed ^ 0xE1DE); }
    g.bury(&elder.bodies, &r, seed);
    println!("seed {seed}: {} fossils", g.fossils.len());
    let mut life = body::Life::seed(&g, seed, bodies);
    for tick in 0..ticks {
        life.step(&mut g, &rates_at(tick as usize), seed);
        if snap.contains(&life.tick) { save(&g, &life, &elder, figure, &format!("{out}/s{seed}_t{}.png", life.tick)); }
    }
    let (day, told) = day::Day::born(seed, &g.land, season, past_noon, wanted);
    println!("seed {seed}: {told}");
    g.day = day;
    g.crystals_fade_with_the_day();
    let far = elder.sway(&g, 0.0);
    let wind = wind::Wind::of(&g, if frames == 0 { 0.0 } else if secs > 0.0 { secs } else { wind::ROUND_SECONDS });
    let flock = fly::Flock::settle(&g, &life, seed);
    let long = if secs > 0.0 { secs } else { wind::ROUND_SECONDS };
    life.set_out(&g, seed, long);
    let flight = flock.fly(&g, &wind, seed, long, wind.round_seconds > 0.0);
    let lines: Vec<usize> = flock.flyers.iter().map(|f| f.line).collect();
    let shed = shed::Shed::of(&g, &life, &wind, seed, long);
    println!("seed {seed}: {}", shed.tell());
    let flow = flow::Flow::of(&g.net, long);
    if !tell {
    let paint = |life: &body::Life, sec: f32| { let mut px = draw::render(&g, life, &far, &|x| wind.push(x, sec)); miniature::meals(&g, &flow, sec, &mut px); miniature::crawlers(&g, &g.crawl, sec, long, &mut px); miniature::drops(&g, sec, long, &mut px); miniature::shed(&g, &shed, sec, &mut px); draw::flyers(&g, &flight.at(sec), &lines, &mut px); draw::falling(&g, wind.force, sec, long, &mut px); px };
    let mut px = paint(&life.blown(&g, &wind, 0.0), 0.0);
    if figure > 4.0 { draw::figures(&g, figure, &mut px); }
    std::fs::write(format!("{out}/s{seed}.png"), draw::png(&px, W * draw::OUT, H * draw::OUT, 1)).expect("write png");
    if secs > 0.0 { let motion = motion::Motion::of(&g, &life, &wind, secs); hear(&sound::World { g: &g, life: &life, flock: &flock, flight: &flight, wind: &wind, motion: &motion }, seed, secs, &ear, stems, &out); }
    std::thread::scope(|s| for lane in 0..3 { let (g, life, out, wind, paint) = (&g, &life, &out, &wind, &paint); s.spawn(move || for k in (lane..frames).step_by(3) {
        let sec = wind.round_seconds * k as f32 / frames as f32;
        let px = paint(&life.blown(g, wind, sec), sec);
        std::fs::write(format!("{out}/s{seed}_f{k:02}.png"), draw::png(&px, W * draw::OUT, H * draw::OUT, 1)).expect("write png");
    }); });
    }
    if shapes { let (px, w, h) = draw::growths(seed); std::fs::write(format!("{out}/n{seed}.png"), draw::png(&px, w, h, 1)).expect("write png"); }
    if shapes { let (px, w, h) = draw::shapes(&g, &life); std::fs::write(format!("{out}/k{seed}.png"), draw::png(&px, w, h, 1)).expect("write png"); }
    if plate { let (px, w, h) = draw::plate(&g, &life); std::fs::write(format!("{out}/p{seed}.png"), draw::png(&px, w, h, 1)).expect("write png"); }
    let mut tall: Vec<f32> = life.bodies.iter().filter(|b| b.alive && b.count > 5).map(|b| { let y = |f: fn(f32, f32) -> f32, z: f32| b.n.iter().filter(|n| n.alive && n.air).map(|n| n.y).fold(z, f); y(f32::max, 0.0) - y(f32::min, H as f32) }).filter(|t| *t > 0.0).collect();
    tall.sort_by(f32::total_cmp);
    if !tall.is_empty() { let q = |f: f32| tall[((tall.len() - 1) as f32 * f) as usize]; println!("seed {seed}: heights in cells: least {:.1}, a tenth {:.1}, half {:.1}, nine tenths {:.1}, most {:.0}", q(0.0), q(0.1), q(0.5), q(0.9), q(1.0)); }
    let made = |k: usize| life.bodies.iter().filter(|b| b.alive).flat_map(|b| &b.n).filter(|n| n.alive && n.inner.organ[k] > 0.15).count();
    let joints = life.bodies.iter().filter(|b| b.alive).flat_map(|b| &b.n).filter(|n| n.alive && n.inner.flex > 0.3).count();
    println!("seed {seed}: joints {joints}, pumps {}, guts {}, sacs {}, pods {}", made(organ::PUMP), made(organ::GUT), made(organ::SAC), made(organ::POD));
    // Tissue in the ground as a share of it, from node girth and spacing.
    let soil = g.cell.iter().filter(|c| **c == Cell::Loose).count() as f32;
    let root = |stiff: bool| 100.0 / soil * life.bodies.iter().filter(|b| b.alive && (b.t.stiff > 0.3) == stiff).flat_map(|b| &b.n)
        .filter(|n| n.alive && g.cell[ground::at(n.x as usize, n.y as usize)] == Cell::Loose).map(|n| 2.0 * n.r * r.step).sum::<f32>();
    println!("seed {seed}: soil {:.1}% of cells, {:.0}% of it roots, {:.0}% soft bodies", 100.0 * soil / (W * H) as f32, root(true), root(false));
    println!("seed {seed}: {} that had let go have died", life.bodies.iter().filter(|b| !b.alive && b.walk.is_some()).count());
    let alive: Vec<_> = life.bodies.iter().filter(|b| b.alive).collect();
    let mut sizes: Vec<f32> = alive.iter().map(|b| b.s).collect();
    sizes.sort_by(f32::total_cmp);
    if !sizes.is_empty() { println!("seed {seed}: life {} bodies of {} nodes, {} dormant, mean hardy {:.2}, best at {:.0} C on average, sizes {:.2} / {:.2} / {:.2}", alive.len(), alive.iter().map(|b| b.count).sum::<usize>(), alive.iter().filter(|b| b.dormant()).count(), alive.iter().map(|b| b.hardy).sum::<f32>() / alive.len() as f32, alive.iter().map(|b| b.t.best_celsius()).sum::<f32>() / alive.len() as f32, sizes[0], sizes[sizes.len() / 2], sizes[sizes.len() - 1]); }
    let hunters = life.bodies.iter().filter(|b| b.alive && b.jaw > 0.25).count();
    println!("seed {seed}: {} have eaten flesh, {hunters} live with strong jaws, {} with spines, {} were eaten", life.bodies.iter().filter(|b| b.flesh_eaten > 0.0).count(), life.bodies.iter().filter(|b| b.alive && b.guard > 0.2).count(), life.bodies.iter().filter(|b| b.eaten_by.is_some()).count());
    let walkers: Vec<_> = life.bodies.iter().filter(|b| b.alive).filter_map(|b| b.walk.as_ref().map(|w| (b, w))).collect();
    println!("seed {seed}: {} of {} bodies let go of the ground, {} swim, {} have legs; {}", walkers.len(), life.bodies.iter().filter(|b| b.alive).count(), walkers.iter().filter(|(_, w)| w.swims).count(), walkers.iter().filter(|(_, w)| !w.limbs.is_empty()).count(),
        walkers.iter().map(|(b, w)| { let m = &b.n[w.trunk[0] as usize]; format!("{:?} [{:.0},{:.0} size {:.1} stiff {:.2} trunk {} pairs {} leg {:.0} walked {:.0} store {:.0} eye {:.2} feeler {:.2} jaw {:.2} guard {:.2} flesh {:.0}]", w.manner, m.x, m.y, b.s, b.t.stiff, w.trunk.len(), w.limbs.len(), w.limbs.iter().map(|l| l.long).fold(0.0, f32::max), w.walked, b.store, w.eye, w.feeler, b.jaw, b.guard, b.flesh_eaten) }).collect::<Vec<_>>().join(" "));
    let inside = life.bodies.iter().filter(|b| b.alive && b.n.iter().all(|n| !n.alive || !n.air || g.under[ground::at(n.x as usize, n.y as usize)])).count();
    println!("seed {seed}: {} cells of burrow dug, {inside} of {} bodies wholly underground", g.dug.iter().filter(|d| **d > r.open_at).count(), life.bodies.iter().filter(|b| b.alive).count());
    println!("seed {seed}: cave {:.1}% of cells, ground {gs:.1}s, life {:.1}s", 100.0 * cave as f32 / (W * H) as f32, t.elapsed().as_secs_f32() - gs);
    for (i, b) in life.bodies.iter().enumerate() {
        let live: Vec<_> = b.n.iter().filter(|n| n.alive).collect();
        let up = live.iter().filter(|n| n.air).map(|n| b.born.1 - n.y).fold(0.0, f32::max);
        let down = live.iter().filter(|n| !n.air).map(|n| n.y - b.born.1).fold(0.0, f32::max);
        let girth = live.iter().map(|n| n.r).fold(0.0, f32::max);
        let h = &b.n[b.hub as usize];
        println!(
            "  {i:2} gen {} stiff {:.2} reach {:.2} hoard {:.2} taste {:.2} {} nodes {:4} up {up:5.1} down {down:5.1} girth {girth:.1} hub moved {:5.1} trail {:3} at ({:.0},{:.0}) light {:.2} water {:.2} dead {:.2} store {:.1}",
            b.line, b.t.stiff, b.t.reach, b.t.hoard, b.t.taste, if b.alive { "live" } else { "dead" }, live.len(), (h.x - b.born.0).hypot(h.y - b.born.1), b.path.len(),
            b.born.0, b.born.1, b.intake[0], b.intake[1], b.intake[2], b.store
        );
    }
}

fn hear(w: &sound::World, seed: u64, secs: f32, ear: &str, stems: bool, out: &str) {
    let (g, flock) = (w.g, w.flock);
    let all = w.voices();
    for one in if ear.is_empty() { vec![""] } else { ear.split('/').collect() } {
        let like = sound::STEMS.iter().position(|s| *s == one);
        let (x, y) = one.split_once(',').map(|(x, y)| (x.parse().expect("ear x"), y.parse().expect("ear y"))).unwrap_or_else(|| w.place(&all, like));
        let e = ear::Ear::new(g, x, y);
        let near = w.choose(&e, &all);
        println!("seed {seed}: {} flyers at {} sites; {}", flock.flyers.len(), flock.sites.len(), w.tell(&e, &near));
        let parts = sound::arrive(&e, &w.takes(&e, &near, secs), seed);
        let mix: Vec<[f32; 2]> = (0..parts[0].len()).map(|i| parts.iter().fold([0.0; 2], |s, p| [s[0] + p[i][0], s[1] + p[i][1]])).collect();
        let gain = sound::level(&mix);
        let name = format!("{out}/s{seed}{}", if like.is_some() { format!("_{one}") } else { String::new() });
        std::fs::write(format!("{name}.wav"), tone::wav(&sound::finish(&mix, gain))).expect("write wav");
        for (p, s) in parts.iter().zip(sound::STEMS).filter(|(p, _)| stems && p.iter().any(|v| v[0] != 0.0 || v[1] != 0.0)) {
            std::fs::write(format!("{name}.{s}.wav"), tone::wav(&sound::finish(p, gain))).expect("write wav");
        }
        println!("seed {seed}: gain {gain:.2}, loudness by stem: {}", parts.iter().zip(sound::STEMS).map(|(p, s)| format!("{s} {:.4}", tone::loudness(p))).collect::<Vec<_>>().join(", "));
    }
}

fn save(g: &Ground, l: &body::Life, elder: &body::Life, figure: f32, p: &str) {
    let mut px = draw::render(g, &l.sway(g, 0.0), &elder.sway(g, 0.0), &|_| 0.0);
    if figure > 4.0 { draw::figures(g, figure, &mut px); }
    std::fs::write(p, draw::png(&px, W * draw::OUT, H * draw::OUT, 1)).expect("write png");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, stiff: Option<f32>) -> (Ground, body::Life) { crowd(seed, stiff, 8) }

    fn crowd(seed: u64, stiff: Option<f32>, bodies: usize) -> (Ground, body::Life) { sized(seed, stiff, bodies, None) }

    fn sized(seed: u64, stiff: Option<f32>, bodies: usize, size: Option<f32>) -> (Ground, body::Life) {
        let mut r = law::Rates::default();
        let land = land::Land::born(seed);
        land.bend(&mut r);
        let mut g = Ground::make(seed, &r, land, &history::Canvas::make(seed));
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
            let g = Ground::make(seed, &law::Rates::default(), land::Land::born(seed), &history::Canvas::make(seed));
            let mut wide: Vec<f32> = g.net.threads.iter().map(|t| t.r).collect();
            wide.sort_by(f32::total_cmp);
            let (half, most) = (wide[wide.len() / 2], wide[wide.len() - 1]);
            assert!(most > 1.6 && most > 3.0 * half, "seed {seed}: thickest {most}, half are under {half}");
            let astray = g.net.threads.iter().filter(|t| t.r < 0.3 && g.open(ground::at(t.b.0 as usize, t.b.1 as usize))).count();
            assert!(astray * 20 < wide.len(), "seed {seed}: {astray} of {} fine threads end in the open", wide.len());
        }
    }

    #[test]
    fn worlds_hold_three_to_six_networks_that_keep_apart() {
        let nets: Vec<_> = std::thread::scope(|t| [521, 473, 811, 833, 837, 541].map(|seed| t.spawn(move || Ground::make(seed, &law::Rates::default(), land::Land::born(seed), &history::Canvas::make(seed)).net)).map(|h| h.join().expect("world")).into());
        let many: Vec<usize> = nets.iter().map(|n| n.kinds.len()).collect();
        assert!(many.iter().all(|n| (3..=6).contains(n)) && many.iter().any(|n| *n > 3), "{many:?}");
        for net in nets.iter().filter(|n| n.kinds.len() > 1) {
            let ground_of = |kind: usize| net.threads.iter().filter(|t| t.kind == kind && t.r > 0.6).map(|t| (t.a.0 as i32 / 8, t.a.1 as i32 / 8)).collect::<std::collections::BTreeSet<_>>();
            let (one, other) = (ground_of(0), ground_of(1));
            let shared = one.intersection(&other).count();
            assert!(shared * 3 < one.len().min(other.len()).max(12), "{shared} places shared of {} and {}", one.len(), other.len());
        }
    }

    #[test]
    fn networks_fruit_above_ground_and_the_fruits_range_from_small_to_great() {
        let sizes: Vec<Vec<f32>> = std::thread::scope(|t| [521, 473, 811, 833, 837, 541].map(|seed| t.spawn(move || {
            let g = Ground::make(seed, &law::Rates::default(), land::Land::born(seed), &history::Canvas::make(seed));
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
        let c = history::Canvas::make(521);
        let made = |rain: f32, frost: f32| Ground::make(521, &law::Rates { rain_wear: rain, frost_wear: frost, ..Default::default() }, land, &c);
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

    #[test]
    fn crystals_of_one_colour_still_look_different_by_material() {
        let crystal = |g: &Ground| -> Vec<usize> { (0..ground::N).filter(|i| g.solid(*i) && g.matter(*i).made == history::Made::Crystal).collect() };
        let (mut g, life) = [405, 473, 426, 701, 718].into_iter().map(|seed| sized(seed, None, 1, None)).find(|w| crystal(&w.0).len() > 400).expect("a world with crystals in view");
        let cells = crystal(&g);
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
            let canvas = history::Canvas::make(seed);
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

    fn herds() -> Vec<(Ground, body::Life)> {
        std::thread::scope(|t| [521, 482, 422, 833, 405].map(|s| t.spawn(move || { let mut w = crowd(s, None, 90); w.1.set_out(&w.0, s, 4.0); w })).into_iter().map(|h| h.join().expect("world")).collect())
    }

    #[test]
    fn soft_bodies_move_in_several_manners() {
        let mut seen = std::collections::BTreeMap::new();
        for (_, life) in &herds() { for w in life.bodies.iter().filter(|b| b.alive).filter_map(|b| b.walk.as_ref()) { *seen.entry(w.manner).or_insert(0) += 1; } }
        println!("{seen:?}");
        let all: i32 = seen.values().sum();
        assert!(seen.len() >= 4, "{seen:?}");
        assert!(seen.values().all(|many| *many as f32 <= 0.6 * all as f32), "one manner is most of them: {seen:?}");
    }

    #[test]
    fn only_supple_eaters_of_matter_let_go_and_planted_feet_stay_put() {
        let (mut free, mut legs, mut still, mut all) = (0, 0, 0, 0);
        for (g, life) in &herds() {
            for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
                let w = b.walk.as_ref().expect("walks");
                free += 1;
                legs += !w.limbs.is_empty() as u32;
                assert!(b.t.stiff < law::Rates::default().rooted && b.t.taste > 0.2, "stiff {} taste {} let go", b.t.stiff, b.t.taste);
                assert!(!w.swims || w.limbs.is_empty(), "a swimmer grew legs");
                assert!(w.turns() <= 2, "turned {} times in four seconds", w.turns());
                for k in 0..90 {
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
    fn eyes_grow_in_light_and_feelers_in_the_dark() {
        let (mut lit, mut dark) = (vec![], vec![]);
        for (g, life) in &herds() {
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
        for (g, life) in &herds() {
            for b in walkers_on_ground(life).filter(|b| b.walk.as_ref().expect("walks").manner != walk::Manner::Rolls) {
                for k in (0..90).step_by(6).filter(|k| !b.walk.as_ref().expect("walks").turning(*k)) {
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

    #[test]
    fn a_turn_never_tips_a_back_further_into_the_ground_than_it_was_at_either_end() {
        let (mut tipped, mut turns) = (0, 0);
        for (g, life) in &herds() {
            for b in walkers_on_ground(life) {
                let frames: Vec<usize> = (0..90).filter(|k| b.walk.as_ref().expect("walks").turning(*k)).collect();
                for turn in frames.chunk_by(|a, z| a + 1 == *z).filter(|turn| turn.len() > 2 && turn[0] > 0 && turn[turn.len() - 1] < 89 && [turn[0], turn[turn.len() - 1]].iter().all(|k| lies_stretched_out(g, b, *k))) {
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
    fn skin_forks_where_more_flows_through_it_and_walkers_of_one_world_differ_in_outline() {
        let (mut fed, mut starved, mut outlines) = (vec![], vec![], vec![]);
        for (_, life) in &herds() {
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
        for (_, life) in &herds() {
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
            let mut r = law::Rates::default();
            let land = land::Land::born(521);
            land.bend(&mut r);
            let mut g = Ground::make(521, &r, land, &history::Canvas::make(521));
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

    #[test]
    fn same_seed_same_picture() {
        let (a, b) = (run(3, None), run(3, None));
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
        let all: Vec<_> = [401, 402, 412].map(|s| crowd(s, Some(0.7), 18)).into();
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
        let mut r = law::Rates::default();
        r.drift = 0.0;
        let land = land::Land::born(seed);
        land.bend(&mut r);
        let mut g = Ground::make(seed, &r, land, &history::Canvas::make(seed));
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
        let (base, long, full) = (pool(t), pool(body::Traits { reach: 1.0, ..t }), pool(body::Traits { hoard: 1.0, ..t }));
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
        for w in [401, 402, 412] {
        let (g, l) = crowd(w, Some(0.5), 40);
        let (a, b) = (l.sway(&g, 0.0), l.sway(&g, 0.5));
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
}
