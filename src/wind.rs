use crate::ground::{Cell, Ground, N};
use crate::history::Made;
use crate::rng::Rng;
use crate::touch::Touch;
use std::f32::consts::{PI, TAU};

pub const ROUND_SECONDS: f32 = 8.0;

pub fn metres_per_cell(g: &Ground) -> f32 { 1.7 / crate::history::person_cells_at(g.zoom) }

#[derive(Clone)]
pub struct Wind {
    pub force: f32,
    pub round_seconds: f32,
    pub touch: std::sync::Arc<Touch>,
    pub brush: std::sync::Arc<crate::brush::Brush>,
    parts: Vec<[f32; 4]>,
    metres_per_cell: f32,
}

impl Wind {
    pub fn of(g: &Ground, round_seconds: f32) -> Self {
        let mut rng = Rng::new(g.seed ^ 0x317D);
        let rock = g.cell.iter().filter(|c| **c == Cell::Rock).count().max(1);
        let blown = (0..N).filter(|i| g.cell[*i] == Cell::Rock && g.matter(*i).made == Made::Blown).count();
        let force = g.day.wind_in_fresh_breezes.unwrap_or(0.55 + 0.5 * g.land.star + (1.2 * blown as f32 / rock as f32).min(0.6));
        let speed = 3.5 * force / metres_per_cell(g);
        let mut parts: Vec<[f32; 4]> = (0..9).map(|k| {
            let long = 1.7 * 1.42f32.powf(k as f32 + rng.range(-0.4, 0.4));
            let f = if round_seconds > 0.0 { (round_seconds / long).round().max(1.0) / round_seconds } else { 1.0 / long };
            [f, long.powf(0.4), rng.range(0.0, TAU), TAU / (long * speed)]
        }).collect();
        let sum = parts.iter().map(|p| p[1] * p[1] * 0.5).sum::<f32>().sqrt();
        parts.iter_mut().for_each(|p| p[1] *= 0.75 / sum);
        Wind { force, round_seconds, touch: Default::default(), brush: Default::default(), parts, metres_per_cell: metres_per_cell(g) }
    }

    pub fn at(&self, x: f32, sec: f32) -> f32 {
        let u: f32 = self.parts.iter().map(|p| p[1] * (TAU * p[0] * sec - x * p[3] + p[2]).sin()).sum();
        0.5 * self.force * (0.8 * u).exp()
    }

    pub fn slowest_gust_cells_per_second(&self) -> f32 { self.parts.iter().map(|p| TAU * p[0] / p[3]).fold(f32::INFINITY, f32::min) }

    pub fn push(&self, x: f32, sec: f32) -> f32 { 1.25 * self.at(x, sec) - 0.35 * self.force }

    /// Metres a second the water goes to and fro as waves pass over it, rightwards and downwards.
    pub fn swell(&self, x: f32, open: f32, deep: f32, sec: f32) -> (f32, f32) {
        const DOWN_OVER_ACROSS: f32 = 0.18;
        let across: f32 = self.waves().iter().map(|w| w.speed * w.left_at(deep) * (TAU * sec / w.period - w.way * w.turns_per_cell * x).sin()).sum();
        let across = open.max(SWELL_IN_A_POOL) * across;
        (across, DOWN_OVER_ACROSS * across)
    }

    pub fn carried_by_the_swell_cells(&self, x: f32, open: f32, deep: f32, sec: f32) -> f32 {
        let metres: f32 = self.waves().iter().map(|w| -w.speed * w.period / TAU * w.left_at(deep) * (TAU * sec / w.period - w.way * w.turns_per_cell * x).cos()).sum();
        open.max(SWELL_IN_A_POOL) * metres / self.metres_per_cell
    }

    pub fn share_of_the_swell_left(&self, open: f32, deep: f32) -> f32 {
        let (left, whole) = self.waves().iter().fold((0.0, 0.0), |(left, whole), w| (left + w.speed * w.left_at(deep), whole + w.speed));
        open.max(SWELL_IN_A_POOL) * left / whole
    }

    fn waves(&self) -> [Wave; 3] {
        const WAVE_METRES_HIGH_IN_A_FRESH_BREEZE: f32 = 1.2;
        const PERIOD_SHARE_OF_THE_HEIGHT_AND_WAY: [[f32; 3]; 3] = [[4.1, 1.0, 1.0], [2.3, 0.32, 1.0], [8.0, 0.45, -1.0]];
        const METRES_PER_SECOND_SQUARED: f32 = 9.81;
        let round = if self.round_seconds > 0.0 { self.round_seconds } else { ROUND_SECONDS };
        let raised = WAVE_METRES_HIGH_IN_A_FRESH_BREEZE * (0.56 + 0.44 * self.force.min(1.6));
        PERIOD_SHARE_OF_THE_HEIGHT_AND_WAY.map(|[period, share, way]| {
            let period = round / (round / period).round().max(1.0);
            Wave { period, way, speed: PI * raised * share / period, turns_per_cell: (TAU / period).powi(2) / METRES_PER_SECOND_SQUARED * self.metres_per_cell }
        })
    }

    fn whole(&self, hz: f32) -> f32 { if self.round_seconds > 0.0 { (hz * self.round_seconds).round().max(1.0) / self.round_seconds } else { hz } }

    pub fn beat(&self, area: f32, s: f32) -> f32 { self.whole((1.1 * (area.sqrt() * s).max(0.05).powf(-0.45)).min(1.6)) }
    pub fn stroke(&self, s: f32) -> f32 { self.whole(0.26 * s.max(0.2).powf(-0.4)) }
}

const SWELL_IN_A_POOL: f32 = 0.10;

struct Wave { period: f32, way: f32, speed: f32, turns_per_cell: f32 }

impl Wave {
    fn left_at(&self, deep: f32) -> f32 { (-deep * self.turns_per_cell).exp() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wind() -> Wind { Wind::of(crate::tests::plain_ground(48), ROUND_SECONDS) }

    #[test]
    fn a_quick_wave_fades_sooner_with_depth_than_a_slow_one() {
        let waves = wind().waves();
        let left = |period: f32| waves.iter().min_by(|a, b| (a.period - period).abs().total_cmp(&(b.period - period).abs())).expect("a wave").left_at(40.0);
        assert!(left(2.5) < left(4.0) && left(4.0) < left(8.0), "{} {} {}", left(2.5), left(4.0), left(8.0));
    }

    #[test]
    fn the_swell_carries_water_as_far_as_its_speed_says() {
        let wind = wind();
        let step = 0.01;
        let went = wind.carried_by_the_swell_cells(100.0, 1.0, 10.0, 1.0 + step) - wind.carried_by_the_swell_cells(100.0, 1.0, 10.0, 1.0);
        let speed = wind.swell(100.0, 1.0, 10.0, 1.0 + 0.5 * step).0;
        assert!((went * wind.metres_per_cell / step - speed).abs() < 0.02, "{went} cells, {speed} metres a second");
    }
}
