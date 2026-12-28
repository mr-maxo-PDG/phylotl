type Spot = (f32, f32);

#[derive(Clone, Debug, Default)]
pub struct Way { spots: Vec<Spot>, run: Vec<f32>, closed: bool }

fn apart(a: Spot, b: Spot) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }

fn between(a: Spot, b: Spot, t: f32) -> Spot { (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }

impl Way {
    pub fn new(spots: Vec<Spot>, closed: bool) -> Self {
        let mut run = vec![0.0];
        for w in spots.windows(2) { run.push(run[run.len() - 1] + apart(w[0], w[1])); }
        Way { spots, run, closed }
    }

    pub fn long(&self) -> f32 { self.run.last().copied().unwrap_or(0.0) }

    pub fn run_at(&self, step: f32) -> f32 {
        let step = step.clamp(0.0, self.run.len() as f32 - 1.0);
        let k = (step as usize).min(self.run.len().saturating_sub(2));
        self.run[k] + (self.run[(k + 1).min(self.run.len() - 1)] - self.run[k]) * (step - k as f32)
    }

    pub fn at(&self, run: f32) -> Spot {
        let long = self.long();
        if self.spots.len() < 2 || long < 1e-3 { return self.spots.first().copied().unwrap_or_default(); }
        let last = self.spots.len() - 1;
        if !self.closed && run <= 0.0 { return beyond(self.spots[1], self.spots[0], -run); }
        if !self.closed && run >= long { return beyond(self.spots[last - 1], self.spots[last], run - long); }
        let run = if self.closed { run.rem_euclid(long) } else { run };
        let k = self.run.partition_point(|r| *r <= run).clamp(1, last);
        let step = (self.run[k] - self.run[k - 1]).max(1e-6);
        between(self.spots[k - 1], self.spots[k], ((run - self.run[k - 1]) / step).clamp(0.0, 1.0))
    }

    pub fn softly_at(&self, run: f32, reach: f32) -> Spot {
        const WEIGHTS: [(f32, f32); 5] = [(-1.0, 0.1), (-0.5, 0.2), (0.0, 0.4), (0.5, 0.2), (1.0, 0.1)];
        WEIGHTS.iter().map(|(k, w)| { let p = self.at(run + k * reach); (w * p.0, w * p.1) }).fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1))
    }
}

fn beyond(from: Spot, last: Spot, by: f32) -> Spot {
    let step = apart(from, last).max(1e-6);
    between(from, last, 1.0 + by / step)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner() -> Way { Way::new((0..=20).map(|k| if k <= 10 { (k as f32, 0.0) } else { (10.0, k as f32 - 10.0) }).collect(), false) }

    #[test]
    fn each_part_passes_where_the_head_was() {
        let way = corner();
        assert_eq!(way.at(way.run_at(15.0)), (10.0, 5.0));
        assert_eq!(way.at(way.run_at(15.0) - 8.0), (7.0, 0.0));
    }

    #[test]
    fn a_stiff_body_cuts_the_corner() {
        let way = corner();
        let cut = way.softly_at(10.0, 4.0);
        assert!(cut.0 < 9.5 && cut.1 > 0.5, "{cut:?}");
        assert!(apart(way.softly_at(4.0, 2.0), way.at(4.0)) < 1e-4);
    }

    #[test]
    fn a_closed_way_goes_on_round() {
        let ring = Way::new((0..=40).map(|k| { let a = std::f32::consts::TAU * k as f32 / 40.0; (9.0 * a.cos(), 9.0 * a.sin()) }).collect(), true);
        assert!(apart(ring.at(-3.0), ring.at(ring.long() - 3.0)) < 1e-3);
        assert!(apart(ring.at(ring.long() + 2.0), ring.at(2.0)) < 1e-3);
    }
}
