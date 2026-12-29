use phylotl::{body, climate, day, ear, ground, history, land, law, motion, organ, pixels, sound, tone, wind};
use phylotl::{world, Look, Moment, Picture, Recipe, Scene, World};
use ground::{Cell, H, W};
use std::time::Instant;

#[cfg(feature = "default_look")]
mod film;

#[cfg(feature = "default_look")]
const USAGE: &str = "phylotl --seed N --ticks T --out DIR [--snap t1,t2] [--bodies N] [--set rate=value]... [--land trait=0..1,...] [--then STEPS:trait=0..1,...] [--figure CELLS] [--season 0..1] [--time SHARE_OF_DAY_PAST_NOON] [--look glass] [--map] [--weather any|clear|cloud|rain|snow|moon] [--climate] [--unweathered] [--frames N] [--plate] [--sound SECONDS [--ear X,Y|STEM] [--stems] [--shown LEFT,TOP,WIDE,HIGH] [--breaks SEC,X,Y,CELLS,CELLS_A_SECOND,fluid|frontFULL|HARDNESS/...|FILE] [--break SECOND [--moments s1,s2]]] | --rates";

#[cfg(not(feature = "default_look"))]
const USAGE: &str = "phylotl --seed N --ticks T --out DIR [--snap t1,t2] [--bodies N] [--set rate=value]... [--land trait=0..1,...] [--then STEPS:trait=0..1,...] [--figure CELLS] [--season 0..1] [--time SHARE_OF_DAY_PAST_NOON] [--look glass] [--map] [--weather any|clear|cloud|rain|snow|moon] [--climate] [--unweathered] [--frames N] [--sound SECONDS [--ear X,Y|STEM] [--stems] [--shown LEFT,TOP,WIDE,HIGH] [--breaks SEC,X,Y,CELLS,CELLS_A_SECOND,fluid|frontFULL|HARDNESS/...|FILE]] | --rates";

const STEPS_TO_FULL_GROWTH: u32 = 1000;

fn tell_growth(steps: u32) -> String {
    if steps == STEPS_TO_FULL_GROWTH { format!("grown {steps} steps") } else { format!("grown {steps} steps, NOT the usual {STEPS_TO_FULL_GROWTH}") }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mut seed, mut ticks, mut out, mut snap, mut bodies) = (1u64, STEPS_TO_FULL_GROWTH, ".".to_string(), vec![], 150usize);
    let mut r = law::Rates::default();
    let mut laid: Vec<(String, f32)> = vec![];
    let (mut season, mut past_noon, mut wanted, mut climate, mut weathered) = (None, None, day::Wanted::Any, false, true);
    let (mut secs, mut ear, mut stems) = (0.0f32, String::new(), false);
    let (mut i, mut grey, mut figure, mut frames) = (0, false, 0.0f32, 0usize);
    #[cfg(feature = "default_look")]
    let (mut plate, mut shapes) = (false, false);
    #[cfg(feature = "default_look")]
    let (mut breaks_at, mut moments): (Option<f32>, Vec<f32>) = (None, vec![]);
    let mut tell = false;
    let mut look: Option<Look> = None;
    let mut map = false;
    let (mut then_ticks, mut then_laid): (u32, Vec<(String, f32)>) = (0, vec![]);
    let mut shown = sound::Shown::whole();
    let mut given: Vec<sound::Given> = vec![];
    while i < a.len() {
        if a[i] == "--grey" { grey = true; i += 1; continue; }
        if a[i] == "--tell" { tell = true; i += 1; continue; }
        #[cfg(feature = "default_look")]
        if a[i] == "--shapes" { shapes = true; i += 1; continue; }
        if a[i] == "--map" { map = true; i += 1; continue; }
        #[cfg(feature = "default_look")]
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
            #[cfg(feature = "default_look")]
            "--break" => breaks_at = Some(v.parse().expect("second the wall breaks")),
            #[cfg(feature = "default_look")]
            "--moments" => moments = v.split(',').map(|s| s.parse::<f32>().expect("second")).collect(),
            "--breaks" => for one in std::fs::read_to_string(&v).unwrap_or(v).split(['/', '\n']).map(str::trim).filter(|l| !l.is_empty()) {
                let p: Vec<&str> = one.split(',').collect();
                let n = |k: usize| p[k].parse::<f32>().expect("second,x,y,cells,cells a second,fluid or hardness");
                given.push(sound::Given { sec: n(0), x: n(1), y: n(2), cells: n(3), cells_per_second: n(4), what: if p[5] == "fluid" { sound::Gives::Fluid } else if let Some(full) = p[5].strip_prefix("front") { sound::Gives::Front { full: full.parse().expect("how full, 0 to 1") } } else { sound::Gives::Rock { hard: n(5) } } });
            },
            "--shown" => { let c: Vec<f32> = v.split(',').map(|s| s.parse().expect("left,top,wide,high in cells")).collect(); shown = sound::Shown { left: c[0], top: c[1], wide: c[2], high: c[3] }; }
            "--season" => season = Some(v.parse().expect("season 0..1")),
            "--time" => past_noon = Some(v.parse().expect("share of a day past noon")),
            "--weather" => wanted = day::Wanted::named(&v).expect("any, clear, cloud, rain, snow or moon"),
            "--look" => look = Some(Look::named(&v).unwrap_or_else(|| panic!("no look named {v}"))),
            "--frames" => frames = v.parse().expect("frames of one round of wind"),
            "--bodies" => bodies = v.parse().expect("bodies"),
            "--snap" => snap = v.split(',').map(|s| s.parse::<u32>().expect("snap")).collect(),
            "--then" => {
                let (n, traits) = v.split_once(':').expect("steps:trait=0..1,... with the traits left out for the same weather");
                then_ticks = n.parse().expect("steps");
                then_laid = traits.split(',').filter(|p| !p.is_empty()).map(|p| { let (k, x) = p.split_once('=').expect("trait=0..1"); (k.to_string(), x.parse().expect("number")) }).collect();
            }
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
    let mut land = land::Land::born(seed);
    for (k, x) in &laid { assert!(land.set(k, *x), "no land trait named {k}"); }
    if grey {
        let mut c = history::Canvas::make(seed);
        if weathered { println!("seed {seed}: {}", world::weather_the_canvas(&mut c, &climate::Climate::of(seed, &land), &land, seed)); }
        println!("seed {seed}: {}", c.explored().tell());
        let (x, y) = c.frame(W, H);
        let rooms = c.caverns(x, y, W, H);
        let show = |r: &(usize, usize, usize)| format!("{} cells {} wide {} high", r.0, r.1, r.2);
        let unrest: Vec<String> = (0..9).map(|k| format!("{:.1}", c.restless(x + k * (W - 1) / 8))).collect();
        println!("seed {seed}: {}; restless {}; caverns {}, largest {}", c.tell(), unrest.join(" "), rooms.len(), rooms.first().map_or("none".into(), show));
        std::fs::write(format!("{out}/s{seed}.png"), pixels::png(&c.grey(x, y, W, H), W, H, 1)).expect("write png");
        return;
    }
    if climate { println!("seed {seed}: {}", day::Day::born(seed, &land, season, past_noon, wanted).1); println!("seed {seed}: {}", climate::Climate::of(seed, &land).tell()); return; }
    let mut grown = World::grow(&Recipe { seed, land, rates: r, bodies, weathered });
    for line in &grown.tale { println!("seed {seed}: {line}"); }
    let cave = (0..W * H).filter(|i| grown.ground.under[*i] && matches!(grown.ground.cell[*i], Cell::Air | Cell::Water)).count();
    let gs = t.elapsed().as_secs_f32();
    for _ in 0..ticks {
        grown.step();
        if snap.contains(&grown.life.tick) { snapped(&grown, look, figure, &format!("{out}/s{seed}_t{}.png", grown.life.tick)); }
    }
    println!("seed {seed}: {}", tell_growth(ticks));
    if then_ticks > 0 {
        let mut turned = grown.ground.land;
        for (k, x) in &then_laid { assert!(turned.set(k, *x), "no land trait named {k}"); }
        let there: Vec<usize> = (0..grown.life.bodies.len()).filter(|b| grown.life.bodies[*b].alive).collect();
        let parts = |w: &World| w.life.bodies.iter().filter(|b| b.alive).map(|b| b.count).sum::<usize>();
        let before = parts(&grown);
        grown.turn_the_weather(turned);
        println!("seed {seed}: the weather turns; {}", grown.year.as_ref().expect("a year").tell());
        for _ in 0..then_ticks { grown.step(); }
        let lived = there.iter().filter(|b| grown.life.bodies[**b].alive).count();
        println!("seed {seed}: {then_ticks} steps after the turn: {lived} of {} still alive, {} born since, {before} parts then and {} now", there.len(), grown.life.bodies.iter().skip(there.last().map_or(0, |b| b + 1)).filter(|b| b.alive).count(), parts(&grown));
    }
    let seconds = if secs > 0.0 { secs } else { wind::ROUND_SECONDS };
    #[cfg(feature = "default_look")]
    let each_walks_its_own_round = breaks_at.is_none();
    #[cfg(not(feature = "default_look"))]
    let each_walks_its_own_round = true;
    let scene = grown.scene(&Moment { season, past_noon, weather: wanted, wind_round_seconds: if frames == 0 { 0.0 } else { seconds }, seconds, each_walks_its_own_round });
    let rounds = scene.seconds / seconds;
    let (secs, frames) = (secs * rounds, (frames as f32 * rounds).round() as usize);
    for line in &scene.tale { println!("seed {seed}: {line}"); }
    #[cfg(feature = "default_look")]
    if let Some(breaks_at) = breaks_at { film::film_the_break(&grown, &scene, breaks_at, secs, &moments, &out); return; }
    let (g, life, wind, r) = (&scene.ground, &scene.life, &scene.wind, &grown.rates);
    if !tell {
    let picture = |sec: f32| drawn(&scene, look, sec);
    let mut still = picture(0.0);
    if figure > 4.0 { pixels::figures(g, figure, &mut still.pixels); }
    std::fs::write(format!("{out}/s{seed}.png"), still.png()).expect("write png");
    if map {
        std::fs::write(format!("{out}/m{seed}.png"), scene.what_is_where().png()).expect("write map");
        std::fs::write(format!("{out}/m{seed}.txt"), tell_bodies(life)).expect("write bodies");
    }
    if secs > 0.0 { let motion = motion::Motion::of(g, life, wind, secs); hear(&sound::World { sea: Some(&scene.sea), shoals: Some(&scene.shoals), given: &given, shown, ..sound::World::of(g, life, &scene.flock, &scene.flight, wind, &motion) }, seed, secs, &ear, stems, &out); }
    std::thread::scope(|s| for lane in 0..3 { let (scene, out, picture) = (&scene, &out, &picture); s.spawn(move || for k in (lane..frames).step_by(3) {
        std::fs::write(format!("{out}/s{seed}_f{k:02}.png"), picture(scene.wind.round_seconds * k as f32 / frames as f32).png()).expect("write png");
    }); });
    }
    #[cfg(feature = "default_look")]
    if shapes { let (px, w, h) = phylotl::draw::growths(seed); std::fs::write(format!("{out}/n{seed}.png"), pixels::png(&px, w, h, 1)).expect("write png"); }
    #[cfg(feature = "default_look")]
    if shapes { let (px, w, h) = phylotl::draw::shapes(g, life); std::fs::write(format!("{out}/k{seed}.png"), pixels::png(&px, w, h, 1)).expect("write png"); }
    #[cfg(feature = "default_look")]
    if plate { let (px, w, h) = phylotl::draw::plate(g, life); std::fs::write(format!("{out}/p{seed}.png"), pixels::png(&px, w, h, 1)).expect("write png"); }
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

fn tell_bodies(life: &body::Life) -> String {
    let told = life.bodies.iter().enumerate().filter(|(_, b)| b.alive).map(|(nth, b)| {
        let (walked, swims, leg_pairs) = b.walk.as_ref().map_or((-1.0, false, 0), |w| (w.walked, w.swims, w.limbs.len()));
        let [light, water, dead] = b.intake;
        format!("{},{},{},{},{},{},{walked:.0},{swims},{leg_pairs},{:.1},{:.1},{light:.3},{water:.3},{dead:.3}\n", nth + 1, b.line, b.count, b.t.stiff > 0.3, b.t.taste, b.s, b.flesh_eaten, b.store)
    });
    std::iter::once("number_in_map,generations_since_the_first,parts,stiff,taste_0_light_1_dead_matter,size,cells_walked_or_minus_1_if_rooted,swims,leg_pairs,flesh_eaten,store,last_step_light,last_step_water,last_step_dead_matter\n".to_string()).chain(told).collect()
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
        let takes = w.takes(&e, &near, secs);
        println!("seed {seed}: {}", sound::tell_shares(&takes));
        let mut parts = sound::arrive(&e, &takes, seed);
        sound::balance(&mut parts, &takes);
        sound::hold_swimmers_under_the_water(&mut parts, &takes);
        let mix: Vec<[f32; 2]> = (0..parts[0].len()).map(|i| parts.iter().fold([0.0; 2], |s, p| [s[0] + p[i][0], s[1] + p[i][1]])).collect();
        let gain = sound::level(&mix);
        let name = format!("{out}/s{seed}{}", if like.is_some() { format!("_{one}") } else { String::new() });
        std::fs::write(format!("{name}.wav"), tone::wav(&sound::finish(&mix, gain))).expect("write wav");
        for (p, s) in parts.iter().zip(sound::STEMS).filter(|(p, _)| stems && p.iter().any(|v| v[0] != 0.0 || v[1] != 0.0)) {
            std::fs::write(format!("{name}.{s}.wav"), tone::wav(&sound::finish_as_part_of(&mix, p, gain))).expect("write wav");
        }
        println!("seed {seed}: gain {gain:.2}, loudness by stem: {}", parts.iter().zip(sound::STEMS).map(|(p, s)| format!("{s} {:.4}", tone::loudness(p))).collect::<Vec<_>>().join(", "));
    }
}


#[cfg(feature = "default_look")]
fn drawn(scene: &Scene, look: Option<Look>, sec: f32) -> Picture { look.map_or_else(|| scene.picture(sec), |l| scene.picture_in(l, sec)) }

#[cfg(not(feature = "default_look"))]
fn drawn(scene: &Scene, look: Option<Look>, sec: f32) -> Picture { scene.picture_in(look.unwrap_or(Look::Glass), sec) }

fn snapped(grown: &World, look: Option<Look>, figure: f32, path: &str) {
    #[cfg(feature = "default_look")]
    if look.is_none() { film::save(&grown.ground, &grown.life, &grown.elder, figure, path); return; }
    let mut still = drawn(&grown.scene(&Moment::default()), look, 0.0);
    if figure > 4.0 { pixels::figures(&grown.ground, figure, &mut still.pixels); }
    std::fs::write(path, still.png()).expect("write png");
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_world_grown_for_other_than_the_usual_steps_says_so() {
        assert!(!super::tell_growth(super::STEPS_TO_FULL_GROWTH).contains("NOT"));
        assert!(super::tell_growth(60).contains("60 steps, NOT the usual"));
    }
}
