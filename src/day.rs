use crate::land::Land;
use crate::rng::hash;
use crate::sky::{Now, Seen, Sky};
use crate::weather::{cloud_cover, Region, Weather};

const USUAL_SUNLIGHT: f32 = 0.5;
const USUAL_SKYLIGHT: f32 = 0.09;
const EYE_OPENS: f32 = 0.72;
const DAYS_TO_SETTLE: f64 = 40.0;
const FRESH_BREEZE_METRES_PER_SECOND: f32 = 9.0;

#[derive(Clone, Debug)]
pub struct Day {
    pub sun: [f32; 3],
    pub sky: [f32; 3],
    pub sun_up: f32,
    pub sun_east: f32,
    pub cover: f32,
    pub night: f32,
    pub stars: f32,
    pub falls_mm_per_hour: f32,
    pub falls_as_snow: f32,
    pub snow_mm: f32,
    pub ice_on_standing_water_mm: f32,
    pub wind_in_fresh_breezes: Option<f32>,
    pub moons: Vec<Seen>,
}

impl Default for Day {
    fn default() -> Self {
        Day { sun: [1.0; 3], sky: [1.0; 3], sun_up: 0.72, sun_east: -0.5, cover: 0.3, night: 0.0, stars: 0.0, falls_mm_per_hour: 0.0, falls_as_snow: 0.0, snow_mm: 0.0, ice_on_standing_water_mm: 0.0, wind_in_fresh_breezes: None, moons: vec![] }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wanted { Any, Clear, Cloud, Rain, Snow, Moon }

impl Wanted {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name { "any" => Wanted::Any, "clear" => Wanted::Clear, "cloud" => Wanted::Cloud, "rain" => Wanted::Rain, "snow" => Wanted::Snow, "moon" => Wanted::Moon, _ => return None })
    }

    fn met(self, d: &Day) -> bool {
        match self {
            Wanted::Any => true,
            Wanted::Clear => d.cover < 0.15 && d.falls_mm_per_hour < 0.01,
            Wanted::Cloud => d.cover > 0.6 && d.falls_mm_per_hour < 0.05,
            Wanted::Rain => d.falls_mm_per_hour > 0.4 && d.falls_as_snow < 0.3,
            Wanted::Moon => d.stars > 0.6 && d.moons.iter().any(|m| m.wide_radians > 0.004 && m.lit > 0.3 && m.dir[1] > 0.25 && m.dir[0].abs() < 0.8),
            Wanted::Snow => d.falls_mm_per_hour > 0.05 && d.falls_as_snow > 0.7,
        }
    }
}

impl Day {
    pub fn of(w: &Weather, now: &Now, moons: Vec<Seen>) -> Self {
        let p = &w.places[w.region.home];
        let cover = cloud_cover(p.cloud_mm);
        let direct = now.sunlight * (1.0 - 0.92 * cover) / USUAL_SUNLIGHT;
        let spread = (now.skylight * (1.0 - 0.35 * cover) + 0.16 * now.sunlight * cover + 0.0016 * now.moonlight * (1.0 - 0.8 * cover) + 0.0007) / USUAL_SKYLIGHT;
        let opened = (0.6 * direct + 0.4 * spread).powf(-EYE_OPENS);
        let top = now.beam[0].max(now.beam[1]).max(now.beam[2]).max(1e-6);
        let night = (1.0 - (now.sun[1] + 0.12) / 0.20).clamp(0.0, 1.0);
        let grey = cover * (1.0 - night);
        let colour_of_spread = [1.0 - 0.02 * grey, 1.0, 1.0 - 0.10 * night - 0.10 * grey];
        Day {
            sun: now.beam.map(|b| (direct * opened).min(1.5) * b / top),
            sky: colour_of_spread.map(|c| (spread * opened).min(1.3) * c),
            sun_up: now.sun[1],
            sun_east: now.sun[0],
            cover,
            night,
            stars: night * (1.0 - cover),
            falls_mm_per_hour: p.falls_mm_per_hour,
            falls_as_snow: p.falls_as_snow,
            snow_mm: p.snow_mm,
            ice_on_standing_water_mm: p.ice_on_standing_water_mm,
            wind_in_fresh_breezes: Some((p.wind_metres_per_second.abs() / FRESH_BREEZE_METRES_PER_SECOND).clamp(0.12, 2.2)),
            moons,
        }
    }

    pub fn born(seed: u64, land: &Land, season: Option<f64>, past_noon: Option<f64>, wanted: Wanted) -> (Self, String) {
        let sky = Sky::born(seed, land.star, land.gravity());
        let region = Region::born(seed, land.wet);
        let latitude = region.latitude_radians;
        let season = season.unwrap_or(hash(seed ^ 0x5EA5, 0, 0) as f64);
        let past_noon = past_noon.unwrap_or(-0.16 + 0.32 * hash(seed ^ 0x5EA5, 1, 0) as f64);
        let first = sky.when(season, past_noon);
        let mut w = Weather::start(seed, region, first - DAYS_TO_SETTLE * 24.0);
        let days_to_look = (0.12 * sky.year_hours() / sky.day_hours).clamp(1.0, 90.0) as usize;
        let shifts: &[f64] = if wanted == Wanted::Any { &[0.0] } else { &[-0.08, -0.04, 0.0, 0.04, 0.08] };
        let mut best = None;
        for look in 0..days_to_look * shifts.len() {
            let hour = first + ((look / shifts.len()) as f64 + shifts[look % shifts.len()]) * sky.day_hours;
            w.until(&sky, hour);
            let now = sky.at(hour, latitude);
            let d = Day::of(&w, &now, sky.seen(hour, latitude));
            let met = wanted.met(&d);
            if met || best.is_none() {
                let told = format!(
                    "{}; latitude {:.0}, season {:.2}, {:.0} C ({:.0} C by the sky alone), cloud {:.2}, wind {:.1} m/s, falls {:.2} mm/h ({:.0}% snow), snow lying {:.0} mm of water, ice on standing water {:.0} mm{}",
                    sky.tell(), latitude.to_degrees(), now.season, w.celsius(&now, w.region.home), now.day_mean_celsius, d.cover, w.places[w.region.home].wind_metres_per_second.abs(), d.falls_mm_per_hour, 100.0 * d.falls_as_snow, d.snow_mm, d.ice_on_standing_water_mm,
                    if met { "" } else { "; the weather asked for did not come" },
                );
                best = Some((d, told));
            }
            if met { break; }
        }
        best.expect("at least one day is looked at")
    }

    pub fn tint(&self, c: [f32; 3]) -> [f32; 3] { [0, 1, 2].map(|k| c[k] * (0.55 * self.sky[k] + 0.45 * self.sun[k].max(0.55 * self.sky[k]))) }
}
