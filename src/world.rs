use crate::climate::Climate;
use crate::day::{Day, Wanted};
use crate::fly::{Flight, Flock};
use crate::ground::{Ground, H, W};
use crate::history::Canvas;
use crate::land::Land;
use crate::law::Rates;
use crate::wind::{Wind, ROUND_SECONDS};
use crate::{body::Life, den, draw, flow::Flow, miniature, root, shed::Shed};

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
            tale.push(weather_the_canvas(&mut canvas, year, seed));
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

    pub fn step(&mut self) {
        self.life.step(&mut self.ground, &rates_at(&self.rates, &self.year, self.ticks), self.seed);
        self.ticks += 1;
    }

    pub fn scene(&self, moment: &Moment) -> Scene {
        let (mut ground, mut life) = (self.ground.clone(), self.life.clone());
        let (day, told) = Day::born(self.seed, &ground.land, moment.season, moment.past_noon, moment.weather);
        ground.day = day;
        ground.crystals_fade_with_the_day();
        let far = self.elder.sway(&ground, 0.0);
        let wind = Wind::of(&ground, moment.wind_round_seconds);
        let flock = Flock::settle(&ground, &life, self.seed);
        let long = moment.seconds;
        life.set_out(&ground, self.seed, long);
        let flight = flock.fly(&ground, &wind, self.seed, long, wind.round_seconds > 0.0);
        let shed = Shed::of(&ground, &life, &wind, self.seed, long);
        let tale = vec![told, shed.tell()];
        let flow = Flow::of(&ground.net, long);
        Scene { ground, life, far, wind, flock, flight, shed, flow, seconds: long, tale }
    }
}

fn rates_at(rates: &Rates, year: &Option<Climate>, tick: usize) -> Rates {
    year.as_ref().map_or_else(|| rates.clone(), |y| y.rates(rates, tick))
}

pub fn weather_the_canvas(canvas: &mut Canvas, year: &Climate, seed: u64) -> String {
    canvas.latest_age(&year.latest_age());
    let told = format!("{} woody shoots, {} dens", root::overgrow(canvas, seed), den::settle_diggers(canvas, seed));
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
}

impl Default for Moment {
    fn default() -> Self {
        Moment { season: None, past_noon: None, weather: Wanted::Any, wind_round_seconds: 0.0, seconds: ROUND_SECONDS }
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
    pub seconds: f32,
    pub tale: Vec<String>,
}

impl Scene {
    pub fn picture(&self, sec: f32) -> Picture {
        self.picture_of(&self.ground, &self.life.blown(&self.ground, &self.wind, sec), sec)
    }

    pub fn picture_of(&self, g: &Ground, posed: &Life, sec: f32) -> Picture {
        let long = self.seconds;
        let lines: Vec<usize> = self.flock.flyers.iter().map(|f| f.line).collect();
        let mut pixels = draw::render(g, posed, &self.far, &|x| self.wind.push(x, sec));
        miniature::meals(g, &self.flow, sec, &mut pixels);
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
    pub fn png(&self) -> Vec<u8> { draw::png(&self.pixels, self.wide, self.high, 1) }
}
