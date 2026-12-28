use crate::body::Life;
use crate::brush::Mover;
use crate::ground::{Ground, H, W};
use crate::law::Powers;
use std::f32::consts::TAU;

const PATCH_CELLS: usize = 5;
const PW: usize = W / PATCH_CELLS + 1;
const PH: usize = H / PATCH_CELLS + 1;
pub const LOOKS_PER_SECOND: f32 = 15.0;
const STEPS_PER_LOOK: usize = 2;
const SPRINGS_BACK_TIMES_A_SECOND: f32 = 0.75;
const SHARE_OF_SWING_LOST: f32 = 0.30;
const REACH_OVER_ITS_SIZE: f32 = 1.5;
const LEAST_REACH_CELLS: f32 = 3.0;
const SPEED_THAT_HALF_SWEEPS_CELLS_PER_SECOND: f32 = 9.0;
const STRONGEST_PUSH: f32 = 1.7;
const SHARE_PUSHED_ASIDE: f32 = 0.55;

#[derive(Clone, Copy, Debug)]
pub struct Passer { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub half_wide: f32 }

#[derive(Clone, Default)]
pub struct Touch { looks: Vec<Vec<[f32; 2]>>, round_seconds: Option<f32> }

fn pressed(passers: &[Passer]) -> Vec<[f32; 2]> {
    let mut push = vec![[0.0f32; 2]; PW * PH];
    for p in passers {
        let reach = REACH_OVER_ITS_SIZE * p.half_wide + LEAST_REACH_CELLS;
        let speed = p.vx.hypot(p.vy);
        let sweeps = speed / (speed + SPEED_THAT_HALF_SWEEPS_CELLS_PER_SECOND);
        let bulk = p.half_wide / (p.half_wide + 1.0);
        let (from, to) = (|v: f32| ((v - reach).max(0.0) / PATCH_CELLS as f32) as usize, |v: f32, most: usize| (((v + reach).max(0.0) / PATCH_CELLS as f32) as usize + 1).min(most - 1));
        for b in from(p.y)..=to(p.y, PH) { for a in from(p.x)..=to(p.x, PW) {
            let (dx, dy) = ((a * PATCH_CELLS) as f32 - p.x, (b * PATCH_CELLS) as f32 - p.y);
            let off = dx.hypot(dy);
            let near = (1.0 - (off / (reach + 0.5 * PATCH_CELLS as f32)).sq()).max(0.0);
            let k = STRONGEST_PUSH * bulk * near;
            let q = &mut push[b * PW + a];
            q[0] += k * (sweeps * p.vx / speed.max(1e-3) + SHARE_PUSHED_ASIDE * dx / off.max(1.0));
            q[1] += k * (sweeps * p.vy / speed.max(1e-3) + SHARE_PUSHED_ASIDE * dy / off.max(1.0));
        } }
    }
    push.iter_mut().flatten().for_each(|v| *v = v.clamp(-STRONGEST_PUSH, STRONGEST_PUSH));
    push
}

pub fn walkers(g: &Ground, life: &Life, sec: f32) -> Vec<Passer> {
    const FRAMES_BETWEEN_TWO_LOOKS: usize = 3;
    const NODES_FOR_EACH_PASSER: usize = 3;
    life.bodies.iter().filter(|b| b.alive && b.walk.is_some()).flat_map(|b| {
        let (was, is, apart_seconds) = b.strides_apart(g, sec, FRAMES_BETWEEN_TWO_LOOKS);
        is.n.iter().zip(&was.n).filter(|(n, _)| n.alive && n.air).step_by(NODES_FOR_EACH_PASSER).map(|(n, o)| Passer { x: n.x, y: n.y, vx: (n.x - o.x) / apart_seconds, vy: (n.y - o.y) / apart_seconds, half_wide: n.r }).collect::<Vec<_>>()
    }).collect()
}

pub fn walking_bodies(g: &Ground, life: &Life, sec: f32) -> Vec<Mover> {
    const FRAMES_BETWEEN_TWO_LOOKS: usize = 2;
    life.bodies.iter().filter(|b| b.alive && b.walk.is_some()).flat_map(|b| {
        let (was, is, apart_seconds) = b.strides_apart(g, sec, FRAMES_BETWEEN_TWO_LOOKS);
        let half_wide_of_the_whole = is.n.iter().filter(|n| n.alive).map(|n| 0.25 * n.r.cube()).sum::<f32>().cbrt();
        is.n.iter().zip(&was.n).filter(|(n, _)| n.alive && n.air).map(|(n, o)| Mover { x: n.x, y: n.y, vx: (n.x - o.x) / apart_seconds, vy: (n.y - o.y) / apart_seconds, half_wide: n.r, half_wide_of_the_whole }).collect::<Vec<_>>()
    }).collect()
}

impl Touch {
    pub fn of(secs: f32, comes_round: bool, passing: impl Fn(f32) -> Vec<Passer>) -> Self {
        let many = (secs * LOOKS_PER_SECOND).round().max(1.0) as usize;
        let step = 1.0 / (LOOKS_PER_SECOND * STEPS_PER_LOOK as f32);
        let pull = (TAU * SPRINGS_BACK_TIMES_A_SECOND).sq();
        let drag = 2.0 * SHARE_OF_SWING_LOST * TAU * SPRINGS_BACK_TIMES_A_SECOND;
        let pushes: Vec<Vec<[f32; 2]>> = (0..many).map(|k| pressed(&passing(k as f32 / LOOKS_PER_SECOND))).collect();
        let (mut lean, mut speed) = (vec![[0.0f32; 2]; PW * PH], vec![[0.0f32; 2]; PW * PH]);
        let mut looks = vec![];
        let mut advance = |push: &[[f32; 2]]| -> Vec<[f32; 2]> {
            for _ in 0..STEPS_PER_LOOK { for i in 0..PW * PH { for k in 0..2 {
                speed[i][k] += step * (pull * (push[i][k] - lean[i][k]) - drag * speed[i][k]);
                lean[i][k] += step * speed[i][k];
            } } }
            lean.clone()
        };
        for push in &pushes { advance(push); }
        for push in &pushes { looks.push(advance(push)); }
        Touch { looks, round_seconds: comes_round.then_some(many as f32 / LOOKS_PER_SECOND) }
    }

    pub fn at(&self, x: f32, y: f32, sec: f32) -> (f32, f32) {
        if self.looks.is_empty() { return (0.0, 0.0); }
        let many = self.looks.len();
        let look = LOOKS_PER_SECOND * self.round_seconds.map_or(sec, |r| sec.rem_euclid(r));
        let (k, t) = (look.max(0.0) as usize, look.max(0.0).fract());
        let (now, next) = if self.round_seconds.is_some() { (k % many, (k + 1) % many) } else { (k.min(many - 1), (k + 1).min(many - 1)) };
        let (x, y) = ((x / PATCH_CELLS as f32).clamp(0.0, PW as f32 - 1.001), (y / PATCH_CELLS as f32).clamp(0.0, PH as f32 - 1.001));
        let i = y as usize * PW + x as usize;
        let (u, v) = (x.fract(), y.fract());
        let part = |look: usize, k: usize| {
            let f = &self.looks[look];
            (f[i][k] * (1.0 - u) + f[i + 1][k] * u) * (1.0 - v) + (f[i + PW][k] * (1.0 - u) + f[i + PW + 1][k] * u) * v
        };
        let [a, b] = [0, 1].map(|k| part(now, k) * (1.0 - t) + part(next, k) * t);
        (a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_passing(vx: f32) -> Touch {
        Touch::of(4.0, false, move |sec| vec![Passer { x: 300.0 + vx * (sec - 1.0), y: 200.0, vx, vy: 0.0, half_wide: 3.0 }])
    }

    #[test]
    fn what_is_passed_leans_along_and_then_comes_back() {
        let touch = one_passing(40.0);
        let lean = |sec: f32| touch.at(300.0, 200.0, sec).0;
        assert!(lean(0.0).abs() < 0.02, "leaned before it came: {}", lean(0.0));
        let most = (0..30).map(|k| lean(1.0 + 0.03 * k as f32)).fold(0.0, f32::max);
        assert!(most > 0.25, "leaned only {most}");
        assert!(lean(3.9).abs() < 0.25 * most, "still leans {} of {most}", lean(3.9));
    }

    #[test]
    fn it_leans_the_other_way_for_one_going_the_other_way_and_not_at_all_far_off() {
        let (right, left) = (one_passing(40.0), one_passing(-40.0));
        assert!(right.at(300.0, 200.0, 1.2).0 > 0.1 && left.at(300.0, 200.0, 1.2).0 < -0.1);
        assert_eq!(right.at(300.0, 400.0, 1.2), (0.0, 0.0));
    }

    #[test]
    fn a_round_ends_where_it_began() {
        let round = Touch::of(4.0, true, |sec| { let a = TAU * sec / 4.0; vec![Passer { x: 300.0 + 30.0 * a.cos(), y: 200.0 + 30.0 * a.sin(), vx: -47.0 * a.sin(), vy: 47.0 * a.cos(), half_wide: 3.0 }] });
        for k in 0..12 { let at = (270.0 + 5.0 * k as f32, 200.0); let (a, b) = (round.at(at.0, at.1, 0.0), round.at(at.0, at.1, 3.9999)); assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.03, "{a:?} {b:?}"); }
    }

    #[test]
    fn nothing_passing_bends_nothing() { assert_eq!(Touch::default().at(10.0, 10.0, 1.0), (0.0, 0.0)); }
}
