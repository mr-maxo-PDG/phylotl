use crate::body::Life;
use crate::ground::Ground;
use crate::wind::{metres_per_cell, Wind};

pub const LOOKS_PER_SECOND: f32 = 20.0;
const LANES: usize = 4;

#[derive(Clone, Default)]
pub struct Motion { looks: Vec<Vec<Vec<f32>>> }

impl Motion {
    pub fn of(g: &Ground, life: &Life, wind: &Wind, secs: f32) -> Self {
        let many = (secs * LOOKS_PER_SECOND).ceil() as usize + 1;
        let swings = life.swings(g, wind, (many + 1) as f32 / LOOKS_PER_SECOND);
        let places = |look: usize| -> Vec<Vec<(f32, f32)>> { swings.at(look as f32 / LOOKS_PER_SECOND).bodies.iter().map(|b| b.n.iter().map(|n| (n.x, n.y)).collect()).collect() };
        let places = &places;
        let mut seen: Vec<(usize, Vec<Vec<(f32, f32)>>)> = std::thread::scope(|t| {
            let lanes: Vec<_> = (0..LANES).map(|lane| t.spawn(move || (lane..many + 1).step_by(LANES).map(|k| (k, places(k))).collect::<Vec<_>>())).collect();
            lanes.into_iter().flat_map(|h| h.join().expect("motion lane")).collect()
        });
        seen.sort_by_key(|s| s.0);
        let metres_a_second = metres_per_cell(g) * LOOKS_PER_SECOND;
        let looks = seen.windows(2).map(|two| two[0].1.iter().zip(&two[1].1).zip(&life.bodies).map(|((was, is), b)| {
            if b.walk.is_some() { return vec![0.0; was.len()]; }
            was.iter().zip(is).map(|(p, q)| (q.0 - p.0).hypot(q.1 - p.1) * metres_a_second).collect()
        }).collect()).collect();
        Motion { looks }
    }

    #[cfg(test)]
    pub fn sharpest_jump(&self) -> f32 {
        self.looks.windows(3).flat_map(|w| (0..w[1].len()).flat_map(move |b| (0..w[1][b].len()).map(move |n| w[1][b][n] - w[0][b][n].max(w[2][b][n])))).fold(0.0, f32::max)
    }

    pub fn mean_speeds(&self, parts: &[(usize, usize, f32)]) -> Vec<f32> {
        let weight = parts.iter().map(|p| p.2).sum::<f32>().max(1e-9);
        self.looks.iter().map(|look| parts.iter().map(|(who, node, w)| look[*who][*node] * w).sum::<f32>() / weight).collect()
    }
}

pub fn speed_at(speeds: &[f32], sec: f32) -> f32 {
    if speeds.is_empty() { return 0.0; }
    let place = (sec * LOOKS_PER_SECOND).clamp(0.0, speeds.len() as f32 - 1.0);
    let (one, next) = (speeds[place as usize], speeds[(place as usize + 1).min(speeds.len() - 1)]);
    one + (next - one) * place.fract()
}
