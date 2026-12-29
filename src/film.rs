use phylotl::ground::{Ground, H, W};
use phylotl::{bloom, body, draw, history, pixels, release, surge, Scene, World};

const SECONDS_TO_WAKE: f32 = 2.5;
const RENDER_LANES: usize = 5;

pub fn film_the_break(grown: &World, scene: &Scene, breaks_at: f32, secs: f32, moments: &[f32], out: &str) {
    let (seed, g, life, wind) = (grown.seed, &scene.ground, &scene.life, &scene.wind);
    let Some(s) = g.sealed.as_ref().map(|s| s.as_a_person_digs_to_it(g)) else { println!("seed {seed}: no sealed place"); return };
    let asleep = body::Life::shut_in_with(g, &s, &grown.rates_at(0));
    let release = release::Release::of(g, &s, breaks_at, secs);
    let opened = release.ground_at(g, &s, secs, &[]);
    let fed = body::food_run_out(&opened, &s, release.mouth);
    let awake = asleep.woken(&fed, secs).walkers();
    let bloom = bloom::Bloom::of(g, &opened, &s, release.mouth, &release.broke_away_by(secs));
    let growing = asleep.grown_free(&opened, &s, release.mouth, &grown.rates_at(0), ((secs - breaks_at).max(0.0) * release::FRAMES_PER_SECOND as f32) as usize + 1);
    let surge = surge::Surge::of(g, &s);
    println!("seed {seed}: small plants grew {:.0} cells, {:.0} cells of thread still lit at the end", bloom.cells_grown(), surge.cells_of_thread_still_lit(secs - breaks_at));
    println!("seed {seed}: {}; grew from {:?} to {:?} parts", surge.tell(), asleep.bodies.iter().map(|b| b.count).collect::<Vec<_>>(), growing.last().map(|l| l.bodies.iter().map(|b| b.count).collect::<Vec<_>>()));
    println!("seed {seed}: sealed at {:.0},{:.0}, room {:.1}, {:?}, {} cells of wall, mouth {:.0},{:.0}", s.middle.0, s.middle.1, s.room, s.held, release.wall.len(), release.mouth.0, release.mouth.1);
    println!("seed {seed}: sleepers {:?}", asleep.bodies.iter().map(|b| (b.count, (b.s * 10.0) as i32, b.walk.is_some())).collect::<Vec<_>>());
    std::fs::write(format!("{out}/b{seed}_breaks.txt"), what_is_heard(g, &release, &surge, breaks_at, secs)).expect("write breaks");
    let (across, down) = s.looks_like_one_with(g).iter().fold(([W, 0], [H, 0]), |(a, d), i| ([a[0].min(i % W), a[1].max(i % W)], [d[0].min(i / W), d[1].max(i / W)]));
    println!("seed {seed}: the hollow is seen in {} {} {} {}, a person is {:.0} cells", across[0], down[0], across[1], down[1], history::person_cells_at(g.zoom));
    let whole: Vec<f32> = (0..release.moments.len()).map(|k| k as f32 / release::FRAMES_PER_SECOND as f32).collect();
    let shown = if moments.is_empty() { &whole } else { moments };
    let person = history::person_cells_at(g.zoom);
    std::thread::scope(|t| for lane in 0..RENDER_LANES { let (g, s, life, asleep, awake, growing, surge, bloom, release, wind, out) = (g, &s, life, &asleep, &awake, &growing, &surge, &bloom, &release, wind, out); t.spawn(move || for sec in shown.iter().skip(lane).step_by(RENDER_LANES) {
        let waking = ((sec - breaks_at) / SECONDS_TO_WAKE).clamp(0.0, 1.0);
        let still = release.ground_at(g, s, *sec, &[]);
        let held = if *sec < breaks_at { asleep.blown(&still, wind, 0.0) } else { let since = sec - breaks_at; growing[((since * release::FRAMES_PER_SECOND as f32) as usize).min(growing.len() - 1)].blown(&still, wind, *sec).beside(awake.blown(&still, wind, since)) };
        let (mut now, m, frame) = (release.ground_at(g, s, *sec, &held.light_they_make(&still, waking).iter().zip(surge.lamps(g, sec - breaks_at)).map(|(a, b)| a + b).collect::<Vec<_>>()), release.at(*sec), (sec * release::FRAMES_PER_SECOND as f32).round() as usize);
        if *sec >= breaks_at { now.small.sprigs = bloom.at(sec - breaks_at, &release.broke_away_by(*sec)); }
        let mut px = scene.picture_of(&now, &life.blown(g, wind, *sec).beside(held), *sec).pixels;
        if *sec < breaks_at { surge.draw_leak(&now, *sec, 0.0, &mut px); } else { surge.draw(&now, sec - breaks_at, &mut px); }
        release::draw_light(&now, m, &mut px);
        release::draw_dust(&now, m, &mut px);
        release::shake(m, person, frame, &mut px);
        std::fs::write(format!("{out}/b{seed}_{frame:04}.png"), pixels::png(&px, W * pixels::OUT, H * pixels::OUT, 1)).expect("write png");
    }); });
}

fn what_is_heard(g: &Ground, release: &release::Release, surge: &surge::Surge, breaks_at: f32, secs: f32) -> String {
    let frame = 1.0 / release::FRAMES_PER_SECOND as f32;
    let given = release.happenings.iter().map(|h| {
        let what = match h.stuff { release::Stuff::Rubble => format!("{:.2}", h.hard), release::Stuff::Fluid => "fluid".into() };
        format!("{:.3},{:.0},{:.0},{:.0},{:.0},{what}\n", h.second, h.x, h.y, h.cells, h.cells_per_second)
    });
    let frames = ((secs - breaks_at).max(0.0) / frame) as usize;
    let front = (0..frames).filter_map(|k| {
        let since = k as f32 * frame;
        let (x, y, cells) = surge.front(g, since, since + frame)?;
        Some(format!("{:.3},{x:.0},{y:.0},{cells:.0},{:.0},front{:.2}\n", breaks_at + since, cells / frame, surge.fullness(since)))
    });
    given.chain(front).collect()
}

pub fn save(g: &Ground, l: &body::Life, elder: &body::Life, figure: f32, p: &str) {
    let mut px = draw::render(g, &l.sway(g, 0.0), &elder.sway(g, 0.0), &|_| 0.0);
    if figure > 4.0 { pixels::figures(g, figure, &mut px); }
    std::fs::write(p, pixels::png(&px, W * pixels::OUT, H * pixels::OUT, 1)).expect("write png");
}
