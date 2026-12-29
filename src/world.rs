use crate::brush::{Brush, Mover, Traffic};
use crate::climate::Climate;
use crate::day::{Day, Wanted};
use crate::fly::{Flight, Flock};
use crate::ground::{Ground, H, W};
use crate::history::Canvas;
use crate::land::Land;
use crate::law::Rates;
use crate::wind::{Wind, ROUND_SECONDS};
use crate::{body::Life, den, flow::{self, Flow}, pixels, root, sea, sea::Sea, shed::Shed, shoal::Shoals, surge::Surge, touch};
#[cfg(feature = "default_look")]
use crate::{draw, miniature, sea_look::Under};

const ELDER_SEED: u64 = 0xE1DE;

#[derive(Clone, Debug)]
pub struct Recipe {
    pub seed: u64,
    pub land: Land,
    pub rates: Rates,
    pub bodies: usize,
    pub weathered: bool,
}

impl Recipe {
    pub fn of_seed(seed: u64) -> Self {
        Recipe { seed, land: Land::born(seed), rates: Rates::default(), bodies: 150, weathered: true }
    }
}

#[derive(Clone)]
pub struct World {
    pub seed: u64,
    pub rates: Rates,
    pub year: Option<Climate>,
    pub ground: Ground,
    pub life: Life,
    pub elder: Life,
    pub supply: [f32; 9],
    pub ticks: usize,
    pub tale: Vec<String>,
}

impl World {
    pub fn grow(recipe: &Recipe) -> Self {
        let (seed, land, mut rates, mut tale) = (recipe.seed, recipe.land, recipe.rates.clone(), vec![]);
        land.bend(&mut rates);
        let year = recipe.weathered.then(|| Climate::of(seed, &land));
        if let Some(year) = &year {
            year.bend(&mut rates);
            tale.push(year.tell());
        }
        tale.push(format!("land {}", land.list().iter().map(|(k, v)| format!("{k} {v:.2}")).collect::<Vec<_>>().join(", ")));

        let mut canvas = Canvas::make(seed);
        if let Some(year) = &year {
            tale.push(weather_the_canvas(&mut canvas, year, &land, seed));
            tale.push(format!("its latest age {:.2?}", year.latest_age()));
        }
        tale.push(canvas.tell());

        let mut ground = Ground::make(seed, &rates, land, &canvas);
        ground.year = year.as_ref().map(|y| y.year());
        tale.push(format!("{}; {}; {}", ground.small.tell(), ground.crawl.tell(), ground.seep.tell()));
        if year.is_some() { tale.push(format!("weather took {} cells of rock and laid down {}", ground.weathered[0], ground.weathered[1])); }

        let mut past = ground.clone();
        let mut elder = Life::seed(&past, seed ^ ELDER_SEED, recipe.bodies / 2);
        for tick in 0..rates.elder as usize { elder.step(&mut past, &rates_at(&rates, &year, tick), seed ^ ELDER_SEED); }
        ground.bury(&elder.bodies, &rates, seed);
        tale.push(format!("{} fossils", ground.fossils.len()));

        let life = Life::seed(&ground, seed, recipe.bodies);
        World { seed, rates, year, ground, life, elder, supply: canvas.supply, ticks: 0, tale }
    }

    pub fn turn_the_weather(&mut self, land: Land) {
        assert_eq!(land.gravity(), self.ground.land.gravity(), "the weather cannot turn a world's gravity");
        let year = Climate::of(self.seed, &land);
        self.rates.water_refill *= land.soil_refill() / self.ground.land.soil_refill();
        self.ground.turn_to(land, year.year());
        self.year = Some(year);
    }

    pub fn rates_at(&self, tick: usize) -> Rates { rates_at(&self.rates, &self.year, tick) }

    pub fn step(&mut self) {
        self.life.step(&mut self.ground, &rates_at(&self.rates, &self.year, self.ticks), self.seed);
        self.ticks += 1;
    }

    pub fn scene(&self, moment: &Moment) -> Scene {
        let (mut ground, mut life) = (self.ground.clone(), self.life.clone());
        let (day, told) = Day::born(self.seed, &ground.land, moment.season, moment.past_noon, moment.weather);
        ground.day = day;
        #[cfg(feature = "default_look")]
        if let Some(year) = &self.year { ground.waters = crate::waters::Waters::of(ground.liquid, self.seed, &self.supply, year); }
        ground.crystals_fade_with_the_day();
        let far = self.elder.sway(&ground, 0.0);
        let flock = Flock::settle(&ground, &life, self.seed);
        let long = if moment.each_walks_its_own_round { life.set_out_each_in_its_own_round(&ground, self.seed, moment.seconds) } else { life.set_out(&ground, self.seed, moment.seconds); moment.seconds };
        let mut wind = Wind::of(&ground, moment.wind_round_seconds * long / moment.seconds);
        let flight = flock.fly(&ground, &wind, self.seed, long, wind.round_seconds > 0.0);
        let joints = flow::join(&mut ground, &life);
        let flow = Flow::in_a_round(&ground, &life, &joints, if wind.round_seconds > 0.0 { long } else { 0.0 });
        let shed = Shed::of(&ground, &life, &flow, &wind, self.seed, long);
        let sea = Sea::settle(&ground);
        ground.small.sprigs.retain(|s| !sea.buries(s.x, s.y));
        let walking = |sec: f32| touch::walkers(&ground, &life, sec);
        let shoals = Shoals::settle(&ground, &sea, &life, long, wind.round_seconds > 0.0, &walking);
        if wind.round_seconds > 0.0 {
            let flying = |sec: f32| flight.at(sec).into_iter().map(|f| touch::Passer { x: f.x, y: f.y, vx: f.vx, vy: f.vy, half_wide: 0.2 * f.s });
            wind.touch = std::sync::Arc::new(touch::Touch::of(long, true, |sec| shoals.passers(sec).into_iter().chain(walking(sec)).chain(flying(sec)).collect()));
        }
        let leans = sea::Leans::of(&ground, &sea, &wind, long);
        if wind.round_seconds > 0.0 {
            const HALF_WIDTH_OF_A_FLYER_OVER_ITS_SPAN: f32 = 0.2;
            let flying = |sec: f32| flight.at(sec).into_iter().map(|f| { let half_wide = HALF_WIDTH_OF_A_FLYER_OVER_ITS_SPAN * f.s; Mover { x: f.x, y: f.y, vx: f.vx, vy: f.vy, half_wide, half_wide_of_the_whole: half_wide } });
            let traffic = Traffic::of(long, true, |sec| shoals.movers(sec).into_iter().chain(touch::walking_bodies(&ground, &life, sec)).chain(flying(sec)).collect());
            let in_water = sea.gives_way(&ground, &traffic, &|sec| sea::Sway { wind: &wind, touch: &wind.touch, leans: &leans, sec });
            wind.brush = std::sync::Arc::new(Brush::of(&ground, &life, &traffic, in_water));
        }
        let tale = vec![told, flow.tell(), shed.tell(), format!("{}; {}", sea.tell(), shoals.tell()), wind.brush.tell()];
        let leak = ground.sealed.as_ref().map(|s| Surge::of(&ground, s));
        Scene { ground, life, far, wind, flock, flight, shed, flow, leak, sea, shoals, leans, seconds: long, tale, backdrop: Default::default() }
    }
}

fn rates_at(rates: &Rates, year: &Option<Climate>, tick: usize) -> Rates {
    year.as_ref().map_or_else(|| rates.clone(), |y| y.rates(rates, tick))
}

pub fn weather_the_canvas(canvas: &mut Canvas, year: &Climate, land: &Land, seed: u64) -> String {
    canvas.latest_age(&year.latest_age());
    let told = format!("{} woody shoots, {} dens", root::overgrow(canvas, land, seed), den::settle_diggers(canvas, seed));
    canvas.clear_crumbs();
    canvas.let_shut_water_out();
    canvas.clear_crumbs();
    told
}

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub season: Option<f64>,
    pub past_noon: Option<f64>,
    pub weather: Wanted,
    pub wind_round_seconds: f32,
    pub seconds: f32,
    pub each_walks_its_own_round: bool,
}

impl Default for Moment {
    fn default() -> Self {
        Moment { season: None, past_noon: None, weather: Wanted::Any, wind_round_seconds: 0.0, seconds: ROUND_SECONDS, each_walks_its_own_round: false }
    }
}

pub struct Scene {
    pub ground: Ground,
    pub life: Life,
    pub far: Life,
    pub wind: Wind,
    pub flock: Flock,
    pub flight: Flight,
    pub shed: Shed,
    pub flow: Flow,
    pub leak: Option<Surge>,
    pub sea: Sea,
    pub shoals: Shoals,
    pub leans: sea::Leans,
    pub seconds: f32,
    pub tale: Vec<String>,
    pub backdrop: std::sync::OnceLock<crate::sheet::Backdrop>,
}

impl Scene {
    #[cfg(feature = "default_look")]
    pub fn picture(&self, sec: f32) -> Picture {
        let mut picture = self.picture_of(&self.ground, &self.life.blown(&self.ground, &self.wind, sec), sec);
        if let Some(leak) = &self.leak { leak.draw_leak(&self.ground, sec, self.wind.round_seconds, &mut picture.pixels); }
        picture
    }

    pub const OLD_WOOD_BEHIND_A_HOLLOW: u8 = 31;

    #[cfg(feature = "default_look")]
    fn is_old_wood_behind_a_hollow(&self, what: crate::sheet::What, cell: usize) -> bool {
        let middle = ((cell % W) as f32 + 0.5, (cell / W) as f32 + 0.5);
        what == crate::sheet::What::Cave && crate::sheet::kind_of(&self.ground, draw::bed_of_the_wall_behind(&self.ground, middle)) == crate::sheet::What::Wood
    }

    #[cfg(not(feature = "default_look"))]
    fn is_old_wood_behind_a_hollow(&self, _: crate::sheet::What, _: usize) -> bool { false }

    pub fn what_is_where(&self) -> Picture {
        const NO_BODY: usize = 0;
        let posed = self.life.blown(&self.ground, &self.wind, 0.0);
        let sheet = crate::sheet::Sheet::of(self, &posed, 0.0);
        let pixels = (0..W * H).map(|cell| {
            let p = crate::sheet::middle_of_cell(cell);
            let body = sheet.body_at(p).map_or(NO_BODY, |nth| nth + 1);
            let what = sheet.spots[p].what;
            let kind = if self.is_old_wood_behind_a_hollow(what, cell) { Self::OLD_WOOD_BEHIND_A_HOLLOW } else { what as u8 };
            [kind, (body >> 8) as u8, body as u8]
        }).collect();
        Picture { pixels, wide: W, high: H }
    }

    pub fn picture_in(&self, look: crate::look::Look, sec: f32) -> Picture {
        let posed = self.life.blown(&self.ground, &self.wind, sec);
        let pixels = look.paint(&self.ground, &crate::sheet::Sheet::of(self, &posed, sec));
        Picture { pixels, wide: W * crate::look::PIXELS_PER_CELL, high: H * crate::look::PIXELS_PER_CELL }
    }

    pub fn sway(&self, sec: f32) -> sea::Sway<'_> { sea::Sway { wind: &self.wind, touch: &self.wind.touch, leans: &self.leans, sec } }

    #[cfg(feature = "default_look")]
    pub fn picture_of(&self, g: &Ground, posed: &Life, sec: f32) -> Picture {
        let long = self.seconds;
        let lines: Vec<usize> = self.flock.flyers.iter().map(|f| f.line).collect();
        let under = Under { sea: &self.sea, shoals: &self.shoals, moment: self.sway(sec) };
        let (mut pixels, covered) = draw::render_and_tell_covered(g, posed, &self.far, &|x| self.wind.push(x, sec), Some(&under));
        let unlit = pixels.clone();
        miniature::meals(g, &self.flow, posed, sec, &mut pixels);
        draw::keep_light_behind_what_covers_it(&mut pixels, &unlit, &covered);
        miniature::crawlers(g, &g.crawl, sec, long, &mut pixels);
        miniature::drops(g, sec, long, &mut pixels);
        miniature::shed(g, &self.shed, sec, &mut pixels);
        draw::flyers(g, &self.flight.at(sec), &lines, &mut pixels);
        draw::falling(g, self.wind.force, sec, long, &mut pixels);
        Picture { pixels, wide: W * draw::OUT, high: H * draw::OUT }
    }
}

pub struct Picture {
    pub pixels: Vec<[u8; 3]>,
    pub wide: usize,
    pub high: usize,
}

impl Picture {
    pub fn png(&self) -> Vec<u8> { pixels::png(&self.pixels, self.wide, self.high, 1) }
}

#[cfg(all(test, feature = "default_look"))]
mod tests {
    use super::*;

    const A_HAIR: f32 = 0.004;
    const WORLD_WITH_A_SEALED_PLACE: u64 = 9;

    fn pixels_changed(a: &Picture, b: &Picture) -> usize {
        a.pixels.iter().zip(&b.pixels).filter(|(p, q)| (0..3).any(|k| p[k].abs_diff(q[k]) > 24)).count()
    }

    fn most_changed(a: &Picture, b: &Picture) -> Vec<((usize, usize), usize)> {
        let (fine, mut tiles) = (a.wide / W, std::collections::BTreeMap::new());
        for (i, (p, q)) in a.pixels.iter().zip(&b.pixels).enumerate() {
            if (0..3).any(|k| p[k].abs_diff(q[k]) > 24) { *tiles.entry((i % a.wide / fine / 40 * 40, i / a.wide / fine / 40 * 40)).or_insert(0) += 1; }
        }
        let mut all: Vec<_> = tiles.into_iter().collect();
        all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        all.truncate(6);
        all
    }

    #[test]
    fn whatever_repeats_fits_a_round_of_eight_seconds_and_one_of_sixteen() {
        const FEW: usize = 300;
        const WHERE_A_BEAT_OF_THE_LEAK_STARTS: [f32; 2] = [1.0 / 3.0, 1.0 / 5.0];
        let mut grown = World::grow(&Recipe::of_seed(WORLD_WITH_A_SEALED_PLACE));
        for _ in 0..60 { grown.step(); }
        for round in [8.0, 16.0] {
            let scene = grown.scene(&Moment { wind_round_seconds: round, seconds: round, each_walks_its_own_round: true, ..Moment::default() });
            let round = scene.wind.round_seconds;
            assert!(scene.leak.is_some(), "this world has no leak to test");
            let a_hair_before = |sec: f32| pixels_changed(&scene.picture(sec - A_HAIR), &scene.picture(sec.rem_euclid(round)));
            let within = [0.23, 0.41, 0.83, WHERE_A_BEAT_OF_THE_LEAK_STARTS[0], WHERE_A_BEAT_OF_THE_LEAK_STARTS[1]].map(|share| a_hair_before(share * round)).into_iter().max().unwrap_or(0);
            let at_the_end = a_hair_before(round);
            assert!(at_the_end <= 2 * within + FEW, "in {round} s: {at_the_end} pixels jump at the end, {within} inside the round, most in {:?}", most_changed(&scene.picture(round - A_HAIR), &scene.picture(0.0)));
        }
    }
}
