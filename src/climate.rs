use crate::history::Act;
use crate::land::Land;
use crate::law::Rates;
use crate::sky::Sky;
use crate::weather::{Region, Weather};

pub const YEAR_PARTS: usize = 8;
pub const YEAR_TICKS: usize = 40;
const DAYS_TO_SETTLE: f64 = 25.0;
const HOURS_WATCHED: usize = 12 * 24;
const SOIL_FULL_MM: f32 = 60.0;
const LEAST_GROWTH: f32 = 0.18;

#[derive(Clone, Copy, Debug, Default)]
pub struct Part {
    pub celsius: f32,
    pub warm_enough: f32,
    pub damp: f32,
    pub falls_mm_per_day: f32,
    pub runs_off_mm_per_day: f32,
    pub frosts_per_day: f32,
}

#[derive(Clone, Debug)]
pub struct Climate { pub parts: [Part; YEAR_PARTS] }

fn life_works_at(celsius: f32) -> f32 { (celsius / 12.0).clamp(0.0, 1.0) * (1.0 - ((celsius - 38.0) / 14.0).clamp(0.0, 1.0)) }

impl Climate {
    pub fn of(seed: u64, land: &Land) -> Self {
        let (sky, region) = (Sky::born(seed, land.star, land.gravity()), Region::born(seed, land.wet));
        let watch = |k: usize| {
            let from = sky.when(k as f64 / YEAR_PARTS as f64, 0.0);
            let mut w = Weather::start(seed, region.clone(), from - DAYS_TO_SETTLE * 24.0);
            w.until(&sky, from);
            let (mut p, mut was_warm) = (Part::default(), None);
            let share = 1.0 / HOURS_WATCHED as f32;
            for hour in 0..HOURS_WATCHED {
                w.until(&sky, from + hour as f64);
                let (now, here) = (sky.at(w.hour, region.latitude_radians), w.places[region.home]);
                let celsius = w.celsius(&now, region.home);
                p.celsius += celsius * share;
                p.warm_enough += life_works_at(celsius) * share;
                p.damp += here.soil_mm / SOIL_FULL_MM * share;
                p.falls_mm_per_day += here.falls_mm_per_hour * 24.0 * share;
                p.runs_off_mm_per_day += here.runs_off_mm_per_hour * 24.0 * share;
                let warm = celsius > 0.0;
                if was_warm.is_some_and(|w| w != warm) { p.frosts_per_day += 12.0 * share; }
                was_warm = Some(warm);
            }
            p
        };
        let watch = &watch;
        let parts = std::thread::scope(|t| (0..YEAR_PARTS).map(|k| t.spawn(move || watch(k))).collect::<Vec<_>>().into_iter().map(|h| h.join().expect("a part of the year")).collect::<Vec<_>>());
        Climate { parts: parts.try_into().expect("every part of the year") }
    }

    pub fn mean(&self, of: fn(&Part) -> f32) -> f32 { self.parts.iter().map(of).sum::<f32>() / YEAR_PARTS as f32 }

    pub fn latest_age(&self) -> Vec<(Act, f32)> {
        const LEAST_FORCE: f32 = 0.08;
        let (falls, runs_off) = (self.mean(|p| p.falls_mm_per_day), self.mean(|p| p.runs_off_mm_per_day));
        let ice = ((-3.0 - self.mean(|p| p.celsius)) / 25.0).clamp(0.0, 0.6) * falls.min(1.0);
        let rivers = 0.7 * (runs_off / 6.0).min(1.0).sqrt();
        let wind = 0.5 * (1.0 - self.mean(|p| p.damp) / 0.25).max(0.0) * (1.0 - falls / 1.5).max(0.0);
        [(Act::Wear, wind), (Act::Cut, rivers), (Act::Freeze, ice)].into_iter().filter(|(_, force)| *force > LEAST_FORCE).collect()
    }

    pub fn bend(&self, r: &mut Rates) {
        r.rain_wear = (0.35 * self.mean(|p| p.falls_mm_per_day) + self.mean(|p| p.runs_off_mm_per_day)).min(8.0) / 3.0;
        r.frost_wear = (2.0 * self.mean(|p| p.frosts_per_day)).min(1.5);
    }

    pub fn year(&self) -> crate::warmth::Year { crate::warmth::Year { celsius: self.parts.map(|p| p.celsius) } }

    pub fn rates(&self, r: &Rates, tick: usize) -> Rates {
        let at = (tick % YEAR_TICKS) as f32 / YEAR_TICKS as f32 * YEAR_PARTS as f32;
        let (one, next, t) = (self.parts[at as usize], self.parts[(at as usize + 1) % YEAR_PARTS], at.fract());
        let between = |of: fn(&Part) -> f32| of(&one) + (of(&next) - of(&one)) * t;
        let mut now = r.clone();
        let warmth = LEAST_GROWTH + (1.35 - LEAST_GROWTH) * between(|p| p.warm_enough);
        now.film_gain *= warmth;
        now.water_refill *= 0.35 + 1.3 * between(|p| p.damp);
        now
    }

    pub fn tell(&self) -> String {
        let (low, high) = self.parts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.celsius), b.max(p.celsius)));
        format!(
            "climate {low:.0} to {high:.0} C, warm enough {:.0}% of the year, soil {:.0}% full, {:.1} mm a day of which {:.1} runs off, frosts {:.2} a day",
            100.0 * self.mean(|p| p.warm_enough), 100.0 * self.mean(|p| p.damp), self.mean(|p| p.falls_mm_per_day), self.mean(|p| p.runs_off_mm_per_day), self.mean(|p| p.frosts_per_day),
        )
    }
}
