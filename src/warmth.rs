use crate::body::{Body, Traits};
use crate::climate::{YEAR_PARTS, YEAR_TICKS};
use crate::law::{adapt, Powers, Rates};
use crate::rng::Rng;

const COLDEST_BEST_CELSIUS: f32 = -2.0;
const WARMEST_BEST_CELSIUS: f32 = 52.0;
const NARROWEST_CELSIUS: f32 = 7.0;
const WIDEST_CELSIUS: f32 = 26.0;
const HOT_SIDE_SHARE: f32 = 0.55;
const DORMANT_BELOW: f32 = 0.10;
pub const DORMANT_UPKEEP: f32 = 0.05;

#[derive(Clone, Copy, Debug)]
pub struct Year { pub celsius: [f32; YEAR_PARTS] }

impl Year {
    pub fn mean(&self) -> f32 { self.celsius.iter().sum::<f32>() / YEAR_PARTS as f32 }

    pub fn celsius_at(&self, tick: u32, sheltered: bool) -> f32 {
        if sheltered { return self.mean(); }
        let at = (tick as usize % YEAR_TICKS) as f32 / YEAR_TICKS as f32 * YEAR_PARTS as f32;
        let (one, next) = (self.celsius[at as usize], self.celsius[(at as usize + 1) % YEAR_PARTS]);
        one + (next - one) * at.fract()
    }

    pub fn season_for(&self, line: usize, rng: &mut Rng) -> f32 {
        let part = if line % 3 == 2 { self.mean() } else { self.celsius[(line * 3 + 1) % YEAR_PARTS] };
        part + rng.range(-3.0, 3.0)
    }
}

impl Traits {
    pub fn best_celsius(&self) -> f32 { COLDEST_BEST_CELSIUS + (WARMEST_BEST_CELSIUS - COLDEST_BEST_CELSIUS) * self.warm }

    pub fn suited_to(&mut self, celsius: f32) { self.warm = ((celsius - COLDEST_BEST_CELSIUS) / (WARMEST_BEST_CELSIUS - COLDEST_BEST_CELSIUS)).clamp(0.0, 1.0); }

    pub fn vigour(&self, celsius: f32, hardy: f32) -> f32 {
        let wide = (NARROWEST_CELSIUS + (WIDEST_CELSIUS - NARROWEST_CELSIUS) * self.range) * (1.0 + 0.7 * hardy);
        let off = celsius - self.best_celsius();
        let strongest = 1.40 - 0.60 * self.range;
        strongest * (-(off / if off > 0.0 { HOT_SIDE_SHARE * wide } else { wide }).sq()).exp()
    }
}

impl Body {
    pub fn feel(&mut self, celsius: f32, r: &Rates) {
        self.vigour = self.t.vigour(celsius, self.hardy);
        self.hardy = adapt(self.hardy, 1.0 - self.vigour.min(1.0), r.hardy_gain, 1.0, r.hardy_gain);
    }

    pub fn pace_of_life(&self) -> f32 { 0.25 + 0.75 * self.vigour.min(1.0) }

    pub fn dormant(&self) -> bool { self.vigour < DORMANT_BELOW }
}
