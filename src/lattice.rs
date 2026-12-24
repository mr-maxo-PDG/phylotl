use crate::rng::{hash, Rng};

const MOST_FACES: usize = 8;
const HOLLOWS_FROM_HURRY: f32 = 0.45;
const BRANCHES_FROM_HURRY: f32 = 0.80;
const STEPS_IN_A_HOLLOW: f32 = 5.0;

type Faces = [(f32, f32); MOST_FACES];

#[derive(Clone, Copy, Debug)]
pub struct Lattice {
    pub turn_deg_and_reach: Faces,
    pub folds: f32,
    pub twin_deg: f32,
    pub hurries_itself: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fed { Slowly, Fast, Faster }

const SQUARE: Lattice = Lattice { turn_deg_and_reach: [(0., 1.), (90., 1.), (180., 1.), (270., 1.), (45., 1.42), (135., 1.42), (225., 1.42), (315., 1.42)], folds: 4.0, twin_deg: 45.0, hurries_itself: 0.10 };
const SQUARE_WITH_CUT_CORNERS: Lattice = Lattice { turn_deg_and_reach: [(0., 1.), (90., 1.), (180., 1.), (270., 1.), (45., 1.12), (135., 1.12), (225., 1.12), (315., 1.12)], folds: 4.0, twin_deg: 45.0, hurries_itself: -0.15 };
const SIX_SIDED_PRISM: Lattice = Lattice { turn_deg_and_reach: [(90., 0.15), (270., 0.15), (0., 1.05), (180., 1.05), (38., 0.80), (322., 0.80), (142., 0.80), (218., 0.80)], folds: 6.0, twin_deg: 84.5, hurries_itself: -0.10 };
const SIX_SIDED_PLATE: Lattice = Lattice { turn_deg_and_reach: [(0., 1.), (60., 1.), (120., 1.), (180., 1.), (240., 1.), (300., 1.), (30., 1.16), (210., 1.16)], folds: 6.0, twin_deg: 60.0, hurries_itself: 0.25 };
const LEANING_BLOCK: Lattice = Lattice { turn_deg_and_reach: [(0., 1.), (75., 0.8), (180., 1.), (255., 0.8), (37., 1.3), (217., 1.3), (127., 1.5), (307., 1.5)], folds: 2.0, twin_deg: 105.0, hurries_itself: 0.0 };
const EIGHT_FACED: Lattice = Lattice { turn_deg_and_reach: [(35.3, 0.8), (144.7, 0.8), (215.3, 0.8), (324.7, 0.8), (0., 1.3), (90., 1.3), (180., 1.3), (270., 1.3)], folds: 4.0, twin_deg: 70.5, hurries_itself: 0.0 };
const STEEP_DOUBLE_PYRAMID: Lattice = Lattice { turn_deg_and_reach: [(70., 0.42), (110., 0.42), (250., 0.42), (290., 0.42), (0., 0.92), (180., 0.92), (45., 0.80), (315., 0.80)], folds: 2.0, twin_deg: 90.0, hurries_itself: 0.0 };
const BRANCHING_METAL: Lattice = Lattice { hurries_itself: 0.50, twin_deg: 60.0, ..SQUARE };

const OF_STUFF: [Lattice; 9] = [SIX_SIDED_PRISM, SQUARE_WITH_CUT_CORNERS, LEANING_BLOCK, SIX_SIDED_PLATE, SQUARE, EIGHT_FACED, BRANCHING_METAL, STEEP_DOUBLE_PYRAMID, SIX_SIDED_PLATE];

impl Lattice {
    pub fn of(mix: &[f32; 9], seed: u64) -> Self {
        let leads = (0..9).max_by(|a, b| mix[*a].total_cmp(&mix[*b])).unwrap_or(0);
        let mut l = OF_STUFF[leads];
        for (i, (turn, reach)) in l.turn_deg_and_reach.iter_mut().enumerate() {
            let pair = *turn as i64 % 180;
            *reach *= if i < 4 { 0.62 * 2.6f32.powf(hash(seed, pair, 1)) } else { 0.85 * 1.5f32.powf(hash(seed, pair, 1)) };
        }
        l
    }

    pub fn fed(&self, hurry: f32) -> Fed {
        let h = hurry + self.hurries_itself;
        if h > BRANCHES_FROM_HURRY { Fed::Faster } else if h > HOLLOWS_FROM_HURRY { Fed::Fast } else { Fed::Slowly }
    }

    fn outness_and_nearness_to_a_corner(&self, along: f32, across: f32) -> (f32, f32) {
        let (mut first, mut second) = (0.0f32, 0.0f32);
        for (turn, reach) in self.turn_deg_and_reach {
            let (s, c) = turn.to_radians().sin_cos();
            let v = (along * c + across * s) / reach;
            if v > first { (first, second) = (v, first); } else if v > second { second = v; }
        }
        (first, (second / first.max(1e-6)).min(1.0))
    }

    pub fn holds(&self, along: f32, across: f32, hollow: f32) -> bool {
        let (out, corner) = self.outness_and_nearness_to_a_corner(along, across);
        let notch = (hollow * (1.0 - corner) * STEPS_IN_A_HOLLOW).round() / STEPS_IN_A_HOLLOW;
        out <= 1.0 - notch
    }

    pub fn reach_toward(&self, turn: f32) -> f32 { 1.0 / self.outness_and_nearness_to_a_corner(turn.cos(), turn.sin()).0.max(1e-3) }

    pub fn widest(&self) -> f32 { (0..36).map(|k| self.reach_toward((k as f32 * 10.0).to_radians())).fold(0.0, f32::max) }
}

#[derive(Clone, Copy, Debug)]
pub struct Arm { pub from: (f32, f32), pub turn: f32, pub long: f32, pub half: f32 }

impl Arm {
    pub fn across_and_along(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (dx, dy, (s, c)) = (x - self.from.0, y - self.from.1, self.turn.sin_cos());
        let (t, w) = (dx * c + dy * s, dy * c - dx * s);
        let half = self.half * ((self.long - t) / (3.0 * self.half)).min(1.0);
        (t >= 0.0 && t <= self.long && w.abs() <= half).then(|| (8.0 * w / self.half, t))
    }
}

pub fn branch(from: (f32, f32), turn: f32, long: f32, folds: f32, rng: &mut Rng) -> Vec<Arm> {
    const LEAST_ARM_CELLS: f32 = 3.0;
    const FORKS_OF_FORKS: usize = 2;
    let fork = std::f32::consts::TAU / folds.max(4.0);
    let apart = rng.range(0.10, 0.20);
    let mut arms = vec![];
    let mut line = vec![(Arm { from, turn, long, half: (0.035 * long).clamp(0.8, 4.0) }, 0)];
    while let Some((arm, depth)) = line.pop() {
        arms.push(arm);
        if depth >= FORKS_OF_FORKS { continue; }
        let gap = (apart * arm.long).max(5.0);
        let mut t = gap * 1.5;
        while t < arm.long * 0.94 {
            let at = (arm.from.0 + arm.turn.cos() * t, arm.from.1 + arm.turn.sin() * t);
            for side in [-1.0, 1.0] {
                let long = 0.62 * (arm.long - t) * rng.range(0.6, 1.1);
                if long > LEAST_ARM_CELLS { line.push((Arm { from: at, turn: arm.turn + side * fork, long, half: (0.6 * arm.half).max(0.7) }, depth + 1)); }
            }
            t += gap;
        }
    }
    arms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(l: &Lattice, hollow: f32) -> usize { (0..14400).filter(|i| l.holds((i % 120) as f32 / 30.0 - 2.0, (i / 120) as f32 / 30.0 - 2.0, hollow)).count() }

    #[test]
    fn a_square_lattice_repeats_each_quarter_turn_and_a_six_sided_one_each_sixth() {
        let differs = |l: &Lattice, deg: f32| (0..36).map(|k| { let t = (k as f32 * 10.0).to_radians(); (l.reach_toward(t) - l.reach_toward(t + deg.to_radians())).abs() }).fold(0.0, f32::max);
        assert!(differs(&SQUARE, 90.0) < 0.01 && differs(&SQUARE, 60.0) > 0.1);
        let mut plate = SIX_SIDED_PLATE;
        for (_, reach) in &mut plate.turn_deg_and_reach[6..] { *reach = 9.0; }
        assert!(differs(&plate, 60.0) < 0.01 && differs(&plate, 90.0) > 0.1);
    }

    #[test]
    fn faster_feeding_goes_from_flat_faces_to_hollow_ones_to_branches() {
        assert_eq!([0.1, 0.5, 0.9].map(|h| SQUARE.fed(h)), [Fed::Slowly, Fed::Fast, Fed::Faster]);
        assert!(cells(&SQUARE, 0.85) * 10 < cells(&SQUARE, 0.0) * 9);
        assert!(SQUARE.holds(0.97, 0.97, 0.85) && !SQUARE.holds(0.97, 0.0, 0.85));
    }

    #[test]
    fn branches_leave_their_stem_only_along_the_lattice() {
        for folds in [4.0f32, 6.0] {
            let step = std::f32::consts::TAU / folds;
            let arms = branch((0.0, 0.0), 0.3, 90.0, folds, &mut Rng::new(2));
            assert!(arms.len() > 20);
            assert!(arms.iter().all(|a| { let k = (a.turn - 0.3) / step; (k - k.round()).abs() < 1e-3 }));
        }
    }

    #[test]
    fn worlds_give_one_lattice_many_habits() {
        let mut salt = [0.0; 9];
        salt[4] = 1.0;
        let stretch: Vec<f32> = (0..20).map(|s| { let l = Lattice::of(&salt, s); l.reach_toward(0.0) / l.reach_toward(std::f32::consts::FRAC_PI_2) }).collect();
        assert!(stretch.iter().any(|v| *v > 1.5) && stretch.iter().any(|v| *v < 0.67), "{stretch:.2?}");
    }
}
