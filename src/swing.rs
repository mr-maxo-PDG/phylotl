use crate::law::Powers;
use std::f32::consts::{PI, TAU};

pub const LOOKS_PER_SECOND: f32 = 15.0;
const STEPS_PER_LOOK: usize = 2;
const SOFTEST_STIFFNESS_OVER_DENSITY: f32 = 3.0e4;
const HARDEST_STIFFNESS_OVER_DENSITY: f32 = 1.0e7;
const SHARE_OF_CRITICAL_BRAKING_IN_THE_STEM_ITSELF: f32 = 0.15;
const SHARE_OF_A_STEMS_WEIGHT_FELT_AT_ITS_TIP: f32 = 0.25;
const PUSH_MEETS_A_STEM_AT_THIS_SHARE_OF_ITS_LENGTH: f32 = 0.6;
const SLOWEST_SWINGS_PER_SECOND: f32 = 0.03;
const QUICKEST_SWINGS_PER_SECOND: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub enum Round { Air, Water }

#[derive(Clone, Copy, Debug)]
pub struct Stem { pub swings_per_second: f32, pub push_lost_per_radian_a_second: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Felt { pub push: f32, pub held_back: f32, pub look: usize, pub lean: f32 }

pub fn stiffness_over_density(hard: f32) -> f32 { SOFTEST_STIFFNESS_OVER_DENSITY * (HARDEST_STIFFNESS_OVER_DENSITY / SOFTEST_STIFFNESS_OVER_DENSITY).powf(hard.clamp(0.0, 1.0)) }

impl Stem {
    pub fn of(long_metres: f32, radius_metres: f32, hard: f32, round: Round, metres_a_second_of_one_push: f32) -> Self {
        let water_carried_along = match round { Round::Air => 0.0, Round::Water => 1.0 };
        let spring = 3.0 * stiffness_over_density(hard) * 0.25 * PI * radius_metres.sq().sq() / long_metres.powi(3);
        let weight = SHARE_OF_A_STEMS_WEIGHT_FELT_AT_ITS_TIP * PI * radius_metres.sq() * long_metres * (1.0 + water_carried_along);
        Stem {
            swings_per_second: ((spring / weight).sqrt() / TAU).clamp(SLOWEST_SWINGS_PER_SECOND, QUICKEST_SWINGS_PER_SECOND),
            push_lost_per_radian_a_second: PUSH_MEETS_A_STEM_AT_THIS_SHARE_OF_ITS_LENGTH * long_metres / metres_a_second_of_one_push,
        }
    }

    pub fn leans(&self, pushes: &[f32], farthest: f32, comes_round: bool, lean_under: impl Fn(Felt) -> f32) -> Vec<f32> {
        let step = 1.0 / (LOOKS_PER_SECOND * STEPS_PER_LOOK as f32);
        let own = TAU * self.swings_per_second;
        let (pull, brake) = (own.sq() * step, 2.0 * SHARE_OF_CRITICAL_BRAKING_IN_THE_STEM_ITSELF * own * step);
        let holds = 1.0 + pull * step + brake;
        let many = pushes.len();
        let (mut lean, mut speed) = (lean_under(Felt { push: pushes[0], held_back: 0.0, look: 0, lean: 0.0 }), 0.0f32);
        let mut leans: Vec<f32> = Vec::with_capacity(many);
        let (mut rounds, mut look) = (0, 0);
        while look < many {
            if comes_round && look == 0 {
                let settled = leans.first().is_some_and(|first| (lean - first).abs() < SAME_LEAN);
                if settled || rounds > MOST_ROUNDS_TO_SETTLE { break; }
                rounds += 1;
                leans.clear();
            }
            leans.push(lean);
            let (now, next) = (pushes[look % many], if comes_round { pushes[(look + 1) % many] } else { pushes[(look + 1).min(many - 1)] });
            for part in 0..STEPS_PER_LOOK {
                let push = now + (next - now) * (part as f32 + 1.0) / STEPS_PER_LOOK as f32;
                let speed_if_drawn_to = |to: f32| (speed + pull * (to - lean)) / holds;
                let (mut slow, mut fast) = (speed_if_drawn_to(-farthest), speed_if_drawn_to(farthest));
                for _ in 0..HALVINGS_TO_FIND_THE_SPEED {
                    let v = 0.5 * (slow + fast);
                    if speed_if_drawn_to(lean_under(Felt { push, held_back: self.push_lost_per_radian_a_second * v, look, lean })) > v { slow = v; } else { fast = v; }
                }
                speed = 0.5 * (slow + fast);
                lean += step * speed;
            }
            look += 1;
            if comes_round && look == many { look = 0; }
        }
        let left_over = if comes_round { lean - leans[0] } else { 0.0 };
        leans.iter().enumerate().map(|(k, l)| l - left_over * k as f32 / many as f32).collect()
    }
}

const HALVINGS_TO_FIND_THE_SPEED: usize = 10;
const SAME_LEAN: f32 = 5e-4;
const MOST_ROUNDS_TO_SETTLE: usize = 12;

pub fn at(leans: &[f32], sec: f32, comes_round: bool) -> f32 {
    let many = leans.len();
    if many == 0 { return 0.0; }
    let look = sec * LOOKS_PER_SECOND;
    let look = if comes_round { look.rem_euclid(many as f32) } else { look.clamp(0.0, many as f32 - 1.0) };
    let k = (look as usize).min(many - 1);
    let next = if comes_round { (k + 1) % many } else { (k + 1).min(many - 1) };
    leans[k] + (leans[next] - leans[k]) * look.fract()
}

pub fn speeds(leans: &[f32], comes_round: bool) -> Vec<f32> {
    let many = leans.len();
    (0..many).map(|k| {
        let (was, is) = if comes_round { ((k + many - 1) % many, (k + 1) % many) } else { (k.saturating_sub(1), (k + 1).min(many - 1)) };
        let looks = if comes_round { 2 } else { (is - was).max(1) };
        (leans[is] - leans[was]) * LOOKS_PER_SECOND / looks as f32
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOST: f32 = 0.9;
    fn eases(f: Felt) -> f32 { let q = 3.0 * (f.push - f.held_back); MOST * q / (1.0 + q.abs()) }
    fn swell(every: f32) -> Vec<f32> { (0..120).map(|k| (TAU * k as f32 / LOOKS_PER_SECOND / every).sin()).collect() }
    fn widest(leans: &[f32]) -> f32 { leans.iter().fold(0.0f32, |a, b| a.max(b.abs())) }

    #[test]
    fn a_longer_stem_swings_slower_and_a_thicker_one_quicker() {
        let hz = |long: f32, thick: f32| Stem::of(long, thick, 0.3, Round::Water, 0.35).swings_per_second;
        assert!(hz(2.0, 0.05) > 2.0 * hz(6.0, 0.05) && hz(4.0, 0.10) > 1.5 * hz(4.0, 0.05));
    }

    #[test]
    fn a_long_stem_hardly_answers_a_quick_swell_and_follows_a_slow_one() {
        let stem = Stem::of(6.0, 0.12, 0.2, Round::Water, 0.35);
        let (quick, slow) = (widest(&stem.leans(&swell(1.0), MOST, true, eases)), widest(&stem.leans(&swell(8.0), MOST, true, eases)));
        assert!(slow > 3.0 * quick, "{slow} under a slow swell, {quick} under a quick one");
    }

    #[test]
    fn no_tip_outruns_the_water_that_pushes_it() {
        let long = 3.0;
        let struck: Vec<f32> = (0..120).map(|k| if (30..60).contains(&k) { 1.0 } else { -1.0 }).collect();
        let leans = Stem::of(long, 0.3, 0.2, Round::Water, 0.35).leans(&struck, MOST, false, eases);
        let fastest = leans.windows(2).map(|w| (w[1] - w[0]).abs() * LOOKS_PER_SECOND * long * PUSH_MEETS_A_STEM_AT_THIS_SHARE_OF_ITS_LENGTH).fold(0.0, f32::max);
        assert!(fastest < 1.3 * 2.0 * 0.35, "{fastest} metres a second");
    }

    #[test]
    fn a_stem_is_where_it_was_when_the_round_ends() {
        let leans = Stem::of(2.0, 0.04, 0.3, Round::Water, 0.35).leans(&swell(4.0), MOST, true, eases);
        assert!((at(&leans, 0.0, true) - at(&leans, 8.0, true)).abs() < 1e-4);
        let largest_step = leans.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!((leans[119] - leans[0]).abs() <= 1.2 * largest_step);
    }
}
