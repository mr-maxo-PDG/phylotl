use crate::ground::{Cell, Ground, N};
use crate::history::Made;
use crate::rng::Rng;
use std::f32::consts::TAU;

pub const ROUND_SECONDS: f32 = 8.0;

pub fn metres_per_cell(g: &Ground) -> f32 { 1.7 / crate::history::person_cells_at(g.zoom) }

#[derive(Clone)]
pub struct Wind {
    pub force: f32,
    pub round_seconds: f32,
    parts: Vec<[f32; 4]>,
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
        Wind { force, round_seconds, parts }
    }

    pub fn at(&self, x: f32, sec: f32) -> f32 {
        let u: f32 = self.parts.iter().map(|p| p[1] * (TAU * p[0] * sec - x * p[3] + p[2]).sin()).sum();
        0.5 * self.force * (0.8 * u).exp()
    }

    pub fn slowest_gust_cells_per_second(&self) -> f32 { self.parts.iter().map(|p| TAU * p[0] / p[3]).fold(f32::INFINITY, f32::min) }

    pub fn weakest_and_strongest_push(&self) -> [f32; 2] {
        const GUST_RARELY_PASSED: f32 = 1.6;
        [-GUST_RARELY_PASSED, GUST_RARELY_PASSED].map(|u| 1.25 * 0.5 * self.force * (0.8 * u).exp() - 0.35 * self.force)
    }

    pub fn push(&self, x: f32, sec: f32) -> f32 { 1.25 * self.at(x, sec) - 0.35 * self.force }

    fn whole(&self, hz: f32) -> f32 { if self.round_seconds > 0.0 { (hz * self.round_seconds).round().max(1.0) / self.round_seconds } else { hz } }

    pub fn beat(&self, area: f32, s: f32) -> f32 { self.whole((1.1 * (area.sqrt() * s).max(0.05).powf(-0.45)).min(1.6)) }
    pub fn stroke(&self, s: f32) -> f32 { self.whole(0.26 * s.max(0.2).powf(-0.4)) }
}
