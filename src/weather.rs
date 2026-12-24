use crate::rng::{noise, Rng};
use crate::sky::{Now, Sky};

pub const PLACES: usize = 96;
pub const PLACE_METRES: f32 = 60_000.0;
const STEP_HOURS: f32 = 0.5;
const STORM_METRES_PER_SECOND: f32 = 0.9 * PLACE_METRES / (STEP_HOURS * 3600.0);
const COOLING_PER_KILOMETRE: f32 = 6.5;
const SOIL_HOLDS_MM: f32 = 60.0;
const CLOUD_FLOATS_MM: f32 = 0.5;
const MM_CONDENSED_WARMS: f32 = 0.8;
const AIR_COLUMN_COOLING_PER_KILOMETRE: f32 = 2.0;
const SEA_WARMS_SLOWER: f32 = 30.0;
const CLOUD_TOWERS_ABOVE_MM_PER_STEP: f32 = 4.0;
const SALT_WATER_FREEZES_CELSIUS: f32 = -1.8;
const ICE_WARMS_SLOWER: f32 = 4.0;
const ICE_COVERS_ALL_AT_MM: f32 = 250.0;
const ICE_MM_SQUARED_PER_COLD_DEGREE_HOUR: f32 = 51.0;
const THINNEST_ICE_MM: f32 = 30.0;
const ICE_MELTS_MM_PER_WARM_DEGREE_HOUR: f32 = 0.35;
const FRONTS_AROUND: f32 = 5.0;
const FRONTS_TRAVEL_METRES_PER_SECOND: f32 = 9.0;

#[derive(Clone, Debug)]
pub struct Region {
    pub sea: [bool; PLACES],
    pub height_kilometres: [f32; PLACES],
    pub home: usize,
    pub latitude_radians: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    pub ground_warmer_than_sky_alone: f32,
    pub air_warmer_than_sky_alone: f32,
    pub vapour_mm: f32,
    pub cloud_mm: f32,
    pub soil_mm: f32,
    pub snow_mm: f32,
    pub ice_on_standing_water_mm: f32,
    pub wind_metres_per_second: f32,
    pub falls_mm_per_hour: f32,
    pub falls_as_snow: f32,
    pub runs_off_mm_per_hour: f32,
}

#[derive(Clone, Debug)]
pub struct Weather {
    pub region: Region,
    pub places: [Place; PLACES],
    pub hour: f64,
    pub from_sea_mm: f64,
    pub run_off_mm: f64,
    usual_sunlight: f32,
    seed: u64,
}

pub fn full_air_mm(celsius: f32) -> f32 { 10.0 * (0.06 * celsius.clamp(-80.0, 60.0)).exp() }
pub fn cloud_cover(cloud_mm: f32) -> f32 { 1.0 - (-cloud_mm / 0.3).exp() }
fn heat_kept_low(condensed_mm: f32) -> f32 {
    let tower = condensed_mm.max(0.0) / CLOUD_TOWERS_ABOVE_MM_PER_STEP;
    MM_CONDENSED_WARMS * condensed_mm / (1.0 + tower * tower)
}
fn ice_cover(ice_mm: f32) -> f32 { (ice_mm / ICE_COVERS_ALL_AT_MM).min(1.0) }
fn sea_slowness(ice_mm: f32) -> f32 { SEA_WARMS_SLOWER + (ICE_WARMS_SLOWER - SEA_WARMS_SLOWER) * ice_cover(ice_mm) }
fn after(i: usize) -> usize { (i + 1) % PLACES }
fn before(i: usize) -> usize { (i + PLACES - 1) % PLACES }

impl Region {
    pub fn born(seed: u64, wet: f32) -> Self {
        let mut rng = Rng::new(seed ^ 0x3EA7);
        let latitude_radians = (rng.range(-1.0, 1.0) * 1.35) as f64;
        let rises: [f32; PLACES] = std::array::from_fn(|i| {
            let turn = i as f32 / PLACES as f32 * std::f32::consts::TAU;
            let (x, y) = (turn.cos(), turn.sin());
            0.7 * noise(seed ^ 0x5EA, 9.0 + 1.6 * x, 9.0 + 1.6 * y) + 0.3 * noise(seed ^ 0x5EB, 30.0 + 6.0 * x, 30.0 + 6.0 * y)
        });
        let mut sorted = rises;
        sorted.sort_by(f32::total_cmp);
        let shore = sorted[((0.15 + 0.6 * wet) * (PLACES - 1) as f32) as usize];
        let sea: [bool; PLACES] = std::array::from_fn(|i| rises[i] < shore);
        let height_kilometres = std::array::from_fn(|i| 9.0 * (rises[i] - shore).max(0.0));
        let start = (rng.unit() * PLACES as f32) as usize % PLACES;
        let home = (0..PLACES).map(|k| (start + k) % PLACES).find(|i| !sea[*i]).unwrap_or(start);
        Region { sea, height_kilometres, home, latitude_radians }
    }
}

impl Weather {
    pub fn start(seed: u64, region: Region, hour: f64) -> Self {
        let land = Place { vapour_mm: 4.0, soil_mm: 0.4 * SOIL_HOLDS_MM, ..Default::default() };
        let places = std::array::from_fn(|i| if region.sea[i] { Place { soil_mm: 0.0, ..land } } else { land });
        Weather { region, places, hour, from_sea_mm: 0.0, run_off_mm: 0.0, usual_sunlight: 0.2, seed }
    }

    pub fn until(&mut self, sky: &Sky, hour: f64) {
        while self.hour + STEP_HOURS as f64 <= hour {
            let now = sky.at(self.hour, self.region.latitude_radians);
            self.step(&now);
        }
    }

    pub fn celsius(&self, now: &Now, i: usize) -> f32 {
        now.day_mean_celsius + self.places[i].ground_warmer_than_sky_alone - COOLING_PER_KILOMETRE * self.region.height_kilometres[i]
    }

    pub fn water_held_mm(&self) -> f64 {
        let here: f64 = self.places.iter().map(|p| (p.vapour_mm + p.cloud_mm + p.soil_mm + p.snow_mm) as f64).sum();
        here + self.run_off_mm - self.from_sea_mm
    }

    pub fn step(&mut self, now: &Now) {
        self.warm(now);
        self.blow();
        self.carry();
        self.wet_and_dry(now);
        self.freeze_standing_water(now);
        self.hour += STEP_HOURS as f64;
    }

    fn warm(&mut self, now: &Now) {
        self.usual_sunlight += (now.sunlight - self.usual_sunlight) * STEP_HOURS / 48.0;
        for i in 0..PLACES {
            let sea = self.region.sea[i];
            let p = &mut self.places[i];
            let (cover, white) = (cloud_cover(p.cloud_mm), if sea { ice_cover(p.ice_on_standing_water_mm) } else { (p.snow_mm / 10.0).min(1.0) });
            let taken_beyond_usual = now.sunlight * (1.0 - 0.65 * cover) * (1.0 - 0.6 * white) - 0.7 * self.usual_sunlight;
            let (slowness, hours_to_share) = if sea { (sea_slowness(p.ice_on_standing_water_mm), 10.0) } else { (1.0, 4.0) };
            let to_air = (p.ground_warmer_than_sky_alone - p.air_warmer_than_sky_alone) / hours_to_share;
            let lost = p.ground_warmer_than_sky_alone / 14.0 * (1.0 - 0.45 * cover);
            p.ground_warmer_than_sky_alone += STEP_HOURS * (2.2 * taken_beyond_usual - lost - to_air) / slowness;
            p.air_warmer_than_sky_alone += STEP_HOURS * (to_air - p.air_warmer_than_sky_alone / 36.0);
        }
    }

    fn wind_from_elsewhere(&self) -> [f32; PLACES] {
        let latitude = self.region.latitude_radians.abs() as f32;
        let belt = -7.0 * (3.0 * latitude).cos();
        let places_travelled = self.hour * 3600.0 * (FRONTS_TRAVEL_METRES_PER_SECOND * belt.signum() / PLACE_METRES) as f64;
        let front_lives = (self.hour / 60.0) as f32;
        let strength = 36.0 * (0.25 + 0.75 * latitude.sin());
        std::array::from_fn(|i| {
            let along = ((i as f64 - places_travelled) / PLACES as f64).rem_euclid(1.0) as f32 * FRONTS_AROUND;
            let (one, next) = (along.floor(), (along.floor() + 1.0) % FRONTS_AROUND);
            let u = along - one;
            let u = u * u * (3.0 - 2.0 * u);
            let front = |k: f32| noise(self.seed ^ 0x71D ^ ((k as u64) << 20), front_lives, 0.0);
            belt + strength * (front(one) * (1.0 - u) + front(next) * u - 0.5)
        })
    }

    fn blow(&mut self) {
        let elsewhere = self.wind_from_elsewhere();
        let warmth = self.places.map(|p| p.air_warmer_than_sky_alone);
        for i in 0..PLACES {
            let push = elsewhere[i] + 1.6 * (warmth[after(i)] - warmth[i]);
            let rubbed = push / (1.0 + push.abs() / STORM_METRES_PER_SECOND);
            let wind = &mut self.places[i].wind_metres_per_second;
            *wind += (rubbed - *wind) * STEP_HOURS / 6.0;
        }
    }

    fn carry(&mut self) {
        const TURNS: usize = 2;
        let share: [f32; PLACES] = std::array::from_fn(|i| self.places[i].wind_metres_per_second * STEP_HOURS * 3600.0 / PLACE_METRES / TURNS as f32);
        for _ in 0..TURNS {
            let from = self.places;
            let crossing = |i: usize, part: fn(&Place) -> f32| share[i] * part(&from[if share[i] > 0.0 { i } else { after(i) }]);
            for i in 0..PLACES {
                let p = &mut self.places[i];
                p.vapour_mm += crossing(before(i), |p| p.vapour_mm) - crossing(i, |p| p.vapour_mm);
                p.cloud_mm += crossing(before(i), |p| p.cloud_mm) - crossing(i, |p| p.cloud_mm);
                let heaped_up = share[before(i)] - share[i];
                p.air_warmer_than_sky_alone += crossing(before(i), |p| p.air_warmer_than_sky_alone) - crossing(i, |p| p.air_warmer_than_sky_alone) - heaped_up * from[i].air_warmer_than_sky_alone;
            }
        }
        let warmth = self.places.map(|p| p.air_warmer_than_sky_alone);
        for i in 0..PLACES {
            self.places[i].air_warmer_than_sky_alone += 0.22 * (warmth[before(i)] + warmth[after(i)] - 2.0 * warmth[i]) - STEP_HOURS * 1.5 * self.meeting(i);
        }
    }

    fn meeting(&self, i: usize) -> f32 { self.places[before(i)].wind_metres_per_second - self.places[i].wind_metres_per_second }

    fn cooled_by_rising(&self, i: usize) -> f32 {
        let through = self.places[before(i)].wind_metres_per_second + self.places[i].wind_metres_per_second;
        let height = &self.region.height_kilometres;
        let uphill = height[i] - height[if through > 0.0 { before(i) } else { after(i) }];
        (0.9 * self.meeting(i) + 0.15 * uphill.max(0.0) * through.abs() / 2.0).clamp(0.0, 14.0)
    }

    fn freeze_standing_water(&mut self, now: &Now) {
        for i in 0..PLACES {
            let above_freezing = self.celsius(now, i) - if self.region.sea[i] { SALT_WATER_FREEZES_CELSIUS } else { 0.0 };
            let ice = &mut self.places[i].ice_on_standing_water_mm;
            let grows = 0.5 * ICE_MM_SQUARED_PER_COLD_DEGREE_HOUR * (-above_freezing).max(0.0) / ice.max(THINNEST_ICE_MM);
            *ice = (*ice + STEP_HOURS * (grows - ICE_MELTS_MM_PER_WARM_DEGREE_HOUR * above_freezing.max(0.0))).max(0.0);
        }
    }

    fn wet_and_dry(&mut self, now: &Now) {
        let rising: [f32; PLACES] = std::array::from_fn(|i| self.cooled_by_rising(i));
        for i in 0..PLACES {
            let (celsius, sea) = (self.celsius(now, i), self.region.sea[i]);
            let p = &mut self.places[i];
            let air_celsius = now.day_mean_celsius + p.air_warmer_than_sky_alone - AIR_COLUMN_COOLING_PER_KILOMETRE * self.region.height_kilometres[i];

            let thirst = (1.0 - p.vapour_mm / full_air_mm(celsius)).max(0.0);
            let (stock, damp) = if sea { (f32::MAX, 1.0 - 0.95 * ice_cover(p.ice_on_standing_water_mm)) } else { (p.soil_mm, p.soil_mm / SOIL_HOLDS_MM) };
            let dries = (STEP_HOURS * 0.022 * full_air_mm(celsius) * thirst * damp * (1.0 + 0.25 * p.wind_metres_per_second.abs())).min(stock);
            p.vapour_mm += dries;
            if sea { self.from_sea_mm += dries as f64; } else { p.soil_mm -= dries; }
            p.ground_warmer_than_sky_alone -= MM_CONDENSED_WARMS * dries / if sea { sea_slowness(p.ice_on_standing_water_mm) } else { 1.0 };

            let holds = 0.92 * full_air_mm(air_celsius - rising[i]);
            let clouds = if p.vapour_mm > holds { 0.5 * (p.vapour_mm - holds) } else { -(0.3 * (holds - p.vapour_mm)).min(0.4 * p.cloud_mm) };
            p.vapour_mm -= clouds;
            p.cloud_mm += clouds;
            p.air_warmer_than_sky_alone += heat_kept_low(clouds);

            let falls = 0.35 * (p.cloud_mm - CLOUD_FLOATS_MM).max(0.0);
            let frozen = ((1.5 - celsius) / 3.0).clamp(0.0, 1.0);
            p.cloud_mm -= falls;
            p.falls_mm_per_hour = falls / STEP_HOURS;
            p.falls_as_snow = frozen;
            if sea {
                self.from_sea_mm -= falls as f64;
                continue;
            }

            let melts = (STEP_HOURS * 0.15 * celsius.max(0.0)).min(p.snow_mm);
            p.snow_mm += falls * frozen - melts;
            p.soil_mm += falls * (1.0 - frozen) + melts;
            let runs = (p.soil_mm - SOIL_HOLDS_MM).max(0.0);
            p.soil_mm -= runs;
            p.runs_off_mm_per_hour = runs / STEP_HOURS;
            self.run_off_mm += runs as f64;
        }
    }
}
