use crate::body::{Body, Life};
use crate::ground::{at, Ground};
use crate::law::{adapt, Rates};
use crate::rng::Rng;

const TICKS_BEFORE_GIVING_UP: u32 = 7;
const TICKS_OF_REST_AFTER: u32 = 18;
const STORE_KEPT_FOR_THE_WAY_BACK: f32 = 3.0;
pub const ALIKE_ENOUGH_TO_BE_KIN: f32 = 0.42;

#[derive(Clone, Copy, Debug)]
pub struct Urge { pub x: f32, pub y: f32, pub away: bool }

#[derive(Clone, Copy, Debug, Default)]
pub struct Chase { pub quarry: Option<usize>, pub ticks: u32, pub rest: u32 }

impl Body {
    fn strength(&self) -> f32 { self.s * (0.55 + 1.3 * self.jaw) }

    fn toughness(&self) -> f32 { self.s * (0.45 + 1.4 * self.t.stiff + 0.9 * self.guard) }

    fn holds_at_most(&self) -> f32 { (30.0 + self.count as f32 * 0.4) * (0.4 + 1.2 * self.t.hoard) }

    fn could_eat(&self, other: &Body) -> bool {
        self.strength() > other.toughness() && self.t.taste > 0.35 && self.t.unlikeness(&other.t) > ALIKE_ENOUGH_TO_BE_KIN
    }

    fn mouth(&self) -> Option<(f32, f32, f32)> { self.walk.as_ref().map(|w| { let m = &self.n[w.trunk[0] as usize]; (m.x, m.y, m.r) }) }

    fn sees_as_far_as(&self, g: &Ground) -> f32 {
        let (Some(w), Some((x, y, _))) = (&self.walk, self.mouth()) else { return 0.0 };
        let light = g.light[at(x as usize, y as usize)].min(1.0);
        self.s.sqrt() * (90.0 * w.eye * light).max(14.0 * (0.4 + w.feeler))
    }

    fn nearest_part(&self, x: f32, y: f32) -> (f32, f32, f32) {
        self.n.iter().filter(|n| n.alive).map(|n| (((n.x - x).hypot(n.y - y) - n.r).max(0.0), n.x, n.y)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::MAX, x, y))
    }
}

impl Life {
    pub fn urges(&mut self, g: &Ground, seed: u64) -> Vec<Option<Urge>> {
        let mut urges = vec![None; self.bodies.len()];
        let movers: Vec<usize> = (0..self.bodies.len()).filter(|i| self.bodies[*i].alive && self.bodies[*i].walk.is_some() && !self.bodies[*i].dormant()).collect();
        let mut chases: Vec<(usize, Chase)> = vec![];
        for &who in &movers {
            let b = &self.bodies[who];
            let mut c = b.chase;
            c.rest = c.rest.saturating_sub(1);
            let ((x, y, _), sight) = (b.mouth().expect("movers have mouths"), b.sees_as_far_as(g));
            let mut rng = Rng::new(seed ^ 0x4A07 ^ (self.tick as u64) << 24 ^ who as u64);
            let worth_it = |i: usize| { let o = &self.bodies[i]; o.alive && b.could_eat(o) };
            let full = b.store > 0.95 * b.holds_at_most();
            if c.quarry.is_some_and(|q| !worth_it(q) || full || b.store < STORE_KEPT_FOR_THE_WAY_BACK || c.ticks > TICKS_BEFORE_GIVING_UP) { c = Chase { rest: TICKS_OF_REST_AFTER, ..Default::default() }; }
            let hungry = (2.0 * STORE_KEPT_FOR_THE_WAY_BACK..0.75 * b.holds_at_most()).contains(&b.store);
            if c.quarry.is_none() && c.rest == 0 && hungry && rng.unit() < 0.04 + b.jaw {
                c.quarry = (0..self.bodies.len()).filter(|i| *i != who && worth_it(*i))
                    .map(|i| (i, self.bodies[i].nearest_part(x, y).0)).filter(|(_, d)| *d < sight)
                    .map(|(i, d)| { let o = &self.bodies[i]; (i, (o.s / b.s) * (o.s / b.s) * (o.store.max(0.0) + 0.2 * o.count as f32) / (6.0 + d)) })
                    .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|(i, _)| i);
                c.ticks = 0;
            }
            if let Some(q) = c.quarry {
                c.ticks += 1;
                let (_, tx, ty) = self.bodies[q].nearest_part(x, y);
                urges[who] = Some(Urge { x: tx, y: ty, away: false });
            }
            chases.push((who, c));
        }
        for &(who, c) in &chases { if let Some(q) = c.quarry {
            let (prey, hunter) = (&self.bodies[q], &self.bodies[who]);
            let (Some((x, y, _)), Some((hx, hy, _))) = (prey.mouth(), hunter.mouth()) else { continue };
            if (x - hx).hypot(y - hy) < prey.sees_as_far_as(g) { urges[q] = Some(Urge { x: hx, y: hy, away: true }); }
        } }
        for (who, c) in chases { self.bodies[who].chase = c; }
        urges
    }

    pub fn bites(&mut self, g: &mut Ground, r: &Rates) {
        for who in 0..self.bodies.len() {
            if !self.bodies[who].alive || self.bodies[who].walk.is_none() || self.bodies[who].dormant() { continue; }
            let quarry = self.bodies[who].chase.quarry;
            let mut flesh = 0.0;
            if let Some(q) = quarry.filter(|q| self.bodies[*q].alive) {
                let (hunter, prey) = (&self.bodies[who], &self.bodies[q]);
                let (x, y, wide) = hunter.mouth().expect("hunters have mouths");
                if prey.nearest_part(x, y).0 < wide + 1.5 * hunter.s + 1.0 {
                    let scale = (prey.s / hunter.s) * (prey.s / hunter.s);
                    let need = hunter.need(r);
                    let held = (prey.store + 6.0 + 0.10 * prey.count as f32).max(0.0);
                    let taken = (r.fill * need / scale).min(held * (0.22 + 0.5 * hunter.jaw)).max(0.0);
                    flesh = (taken * scale).min(r.fill * need) / need.max(1e-5);
                    let gain = flesh * need;
                    let prey = &mut self.bodies[q];
                    prey.store -= taken + 0.1;
                    prey.guard = adapt(prey.guard, 1.0, r.guard_gain, 1.0, 0.0).min(1.0);
                    if prey.store < -5.0 { prey.fall(g); prey.eaten_by = Some(who); }
                    let hunter = &mut self.bodies[who];
                    hunter.chase.ticks = 0;
                    if !self.bodies[q].alive { self.bodies[who].chase = Chase { rest: 4, ..Default::default() }; }
                    self.bodies[who].walk.as_mut().expect("hunters walk").eaten += gain;
                    self.bodies[who].flesh_eaten += gain;
                }
            }
            let b = &mut self.bodies[who];
            b.jaw = adapt(b.jaw, flesh, r.jaw_gain, 0.7, r.jaw_decay).min(1.0);
            b.guard = adapt(b.guard, 0.0, 0.0, 1.0, r.guard_decay);
        }
    }
}
