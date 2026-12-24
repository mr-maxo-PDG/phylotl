//! What a body is made of inside, and how that lets it move. No part is placed: each grows by `adapt`
//! where its own work is done and wastes away where it is not.
use crate::body::{Body, Life, Node};
use crate::ground::{at, Cell, Ground, H, W};
use crate::law::{adapt, Powers, Rates};
use crate::rng::hash;
use crate::wind::{Wind, ROUND_SECONDS};
use std::f32::consts::TAU;

/// Moves what the net carries; breaks down matter; holds what is kept back; ripens young.
pub const PUMP: usize = 0;
pub const GUT: usize = 1;
pub const SAC: usize = 2;
pub const POD: usize = 3;

#[derive(Clone, Copy, Default, Debug)]
pub struct Inside {
    /// Share of the section that is bone or wood, 0..1.
    pub hard: f32,
    /// How far this place has given way and become a joint, 0..1.
    pub flex: f32,
    /// Section area of the tissue that moves the joint beyond, in cells squared.
    pub brawn: f32,
    /// Section area of each organ seated here, in cells squared.
    pub organ: [f32; 4],
}

impl Inside {
    /// Room these parts need, as an area; the limb is as thick as what it holds.
    pub fn room(&self) -> f32 { 0.6 * self.brawn + 1.15 * self.organ.iter().sum::<f32>() }
}

/// For every node the best score within `hops` links of it.
fn best(n: &[Node], order: &[u32], score: &[f32], hops: usize) -> Vec<f32> {
    let mut a = score.to_vec();
    for _ in 0..hops {
        let b = a.clone();
        for &i in order { for &c in &n[i as usize].link { a[i as usize] = a[i as usize].max(b[c as usize]); } }
    }
    a
}

/// One round of growth inside. `bend` is what each node holds up, `par` its neighbour toward the hub.
pub fn settle(b: &mut Body, order: &[u32], par: &[u32], bend: &[f32], r: &Rates) {
    let len = b.n.len();
    let t = b.t;
    let vary = |i: usize, k: i64| 0.75 + 0.5 * hash(0x0C6A ^ b.born.0.to_bits() as u64, i as i64, k);
    let mut food = vec![0.0f32; len];
    for &i in order.iter().rev() {
        let i = i as usize;
        food[i] += b.n[i].dead;
        let p = par[i] as usize;
        if p != i { food[p] += food[i] * if b.walk.is_some() { 1.02 } else { 1.0 }; }
    }
    let ripe = (b.store / (r.seed_at * (0.15 + 0.85 * t.size))).clamp(0.0, 1.5);
    let mut work = [vec![0.0f32; len], vec![0.0f32; len], vec![0.0f32; len], vec![0.0f32; len]];
    let mut strain = vec![0.0f32; len];
    for &i in order {
        let i = i as usize;
        let n = &b.n[i];
        work[PUMP][i] = n.flux;
        // Two organs cannot fill one place; the gut takes the next best beside the pump.
        work[GUT][i] = food[i] * if n.inner.organ[PUMP] > 0.15 { 0.1 } else { 1.0 };
        work[SAC][i] = n.fat * ((t.hoard - 0.35) * 3.0).clamp(0.0, 1.0) * vary(i, 1);
        if n.air && n.run > 0.0 && n.link.len() == 1 && t.stiff > 0.3 { work[POD][i] = ripe * vary(i, 2); }
        if n.air && n.link.len() == 2 {
            // Where a limb leaves a stem it is pulled hardest.
            let off = n.link.iter().any(|c| b.n[*c as usize].link.len() > 2);
            strain[i] = bend[i] / ((n.r / b.s).cube() + 0.3) * vary(i, 3) * if off { 1.6 } else { 1.0 } * (1.0 + n.inner.flex);
        }
    }
    let span = |r0: f32| (((3.0 + 8.0 * t.reach + 1.5 * r0) * (1.6 - t.form.beat) / r.step) as usize).max(2);
    for (k, hops, least, most) in [(PUMP, 14, 0.12, 14.0), (GUT, 18, 0.05, 16.0), (SAC, 2 + (6.0 * t.reach) as usize, 0.25, 9.0), (POD, 3, 0.35, 5.0)] {
        // A seat already grown is easier to keep than to move.
        let score: Vec<f32> = (0..len).map(|i| { let o = b.n[i].inner.organ[k]; work[k][i] * (1.0 + 0.6 * o / (o + 0.5)) }).collect();
        let top = best(&b.n, order, &score, hops);
        for &i in order {
            let i = i as usize;
            let seat = score[i] > least && score[i] >= top[i];
            let o = &mut b.n[i].inner.organ[k];
            *o = adapt(*o, if seat { work[k][i] } else { 0.0 }, r.organ_gain, r.organ_gamma, r.organ_decay).min(most);
        }
    }
    let girth = b.n[b.hub as usize].r / b.s;
    let top = best(&b.n, order, &strain, span(girth));
    // Without hard parts there is nothing for a joint to divide; heartwood hardly gives at all.
    let gate = (t.stiff / 0.2).min(1.0) * (1.25 - t.stiff);
    for &i in order {
        let i = i as usize;
        let seat = strain[i] > 0.05 && strain[i] >= top[i];
        let q = &mut b.n[i].inner;
        q.flex = adapt(q.flex, if seat { gate } else { 0.0 }, r.organ_gain, 1.0, r.organ_decay).min(1.0);
        q.hard = adapt(q.hard, bend[i] * t.stiff * (1.0 - q.flex), r.organ_gain * 0.5, 0.5, r.organ_decay).min(1.0);
    }
    let mut pull = vec![0.0f32; len];
    for &i in order {
        let (mut a, f) = (i as usize, b.n[i as usize].inner.flex);
        if f < 0.1 { continue; }
        for share in [0.45, 1.0, 0.6] { pull[a] = pull[a].max(f * share * (b.n[a].r / b.n[a].s).sq().min(9.0) * (0.10 + 0.75 * (1.0 - t.stiff))); a = par[a] as usize; }
    }
    for &i in order {
        let q = &mut b.n[i as usize].inner;
        q.brawn = adapt(q.brawn, pull[i as usize], r.organ_decay, 1.0, r.organ_decay);
    }
}

/// The same body with every link drawn as a curve through its nodes. The first nodes are the old ones.
pub fn fine(b: &Body, parts: usize) -> Body {
    let mut f = b.clone();
    f.n.iter_mut().for_each(|n| n.link.clear());
    // A link leaves a node along the line its two ends make; at a fork each goes its own way.
    let lean = |i: usize, to: usize| {
        let n = &b.n[i];
        let (dx, dy) = (b.n[to].x - n.x, b.n[to].y - n.y);
        match n.link.iter().find(|c| **c as usize != to) {
            Some(c) if n.link.len() == 2 => { let a = &b.n[*c as usize]; ((b.n[to].x - a.x) * 0.5, (b.n[to].y - a.y) * 0.5) }
            _ => (dx, dy),
        }
    };
    for i in 0..b.n.len() { if !b.n[i].alive { continue; } for &c in b.n[i].link.iter().filter(|c| **c as usize > i) {
        let j = c as usize;
        let (p, q, a, z) = (&b.n[i], &b.n[j], lean(i, j), lean(j, i));
        let mut last = i;
        for k in 1..=parts {
            let to = if k == parts { j } else {
                let t = k as f32 / parts as f32;
                let (t2, t3) = (t * t, t * t * t);
                let (h0, h1, h2, h3) = (2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2);
                let mix = |a: f32, b: f32| a + (b - a) * t;
                let mut m = p.clone();
                m.link.clear();
                m.x = h0 * p.x + h1 * a.0 + h2 * q.x - h3 * z.0;
                m.y = h0 * p.y + h1 * a.1 + h2 * q.y - h3 * z.1;
                (m.r, m.way, m.flux, m.fat) = (mix(p.r, q.r), mix(p.way, q.way), mix(p.flux, q.flux), mix(p.fat, q.fat));
                (m.inner.hard, m.inner.flex, m.inner.brawn) = (mix(p.inner.hard, q.inner.hard), mix(p.inner.flex, q.inner.flex), mix(p.inner.brawn, q.inner.brawn));
                m.air = p.air && q.air;
                m.s = mix(p.s, q.s);
                (m.back, m.belly, m.up) = (mix(p.back, q.back), mix(p.belly, q.belly), (mix(p.up.0, q.up.0), mix(p.up.1, q.up.1)));
                f.n.push(m);
                f.n.len() - 1
            };
            f.n[last].link.push(to as u32);
            f.n[to].link.push(last as u32);
            last = to;
        }
    } }
    f
}

const HALVINGS_TO_FIND_ROOM: usize = 7;
const LEAST_PUMP_THAT_BEATS: f32 = 0.05;
const SWELL_OF_THE_SOFTEST_BODY: f32 = 0.16;
const SHARE_OF_BEAT_TO_REACH_THE_FARTHEST_PART: f32 = 0.3;
const STEPS_THAT_FIND_THIN_ROCK: usize = 6;

impl Life {
    /// Every body as it stands at `t`, 0..1 of one slow round of the wind that ends where it began.
    pub fn sway(&self, g: &Ground, t: f32) -> Life { self.blown(g, &Wind::of(g, ROUND_SECONDS), t * ROUND_SECONDS) }

    pub fn blown(&self, g: &Ground, wind: &Wind, sec: f32) -> Life {
        Life { bodies: self.bodies.iter().enumerate().map(|(i, b)| if b.alive { b.sway(g, wind, sec, i) } else { b.clone() }).collect(), tick: self.tick, wind: self.wind, lay: Default::default(), shut: vec![] }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Throb { pub heart: usize, pub hz: f32, pub swell: f32 }

#[derive(Clone, Copy)]
enum Felt { Now, Extreme { gust: f32, stroke: f32 } }

impl Body {
    /// Limbs held at one end only turn at every node by load over what resists it, so they give most at their joints.
    fn sway(&self, g: &Ground, wind: &Wind, sec: f32, who: usize) -> Body {
        if self.walk.is_some() { let mut b = self.stride_at(g, sec); b.pulse(wind, sec, who); return b; }
        let mut b = self.clone();
        let len = b.n.len();
        let mut deg: Vec<usize> = b.n.iter().map(|n| if n.alive { n.link.len() } else { 0 }).collect();
        let held: Vec<bool> = b.n.iter().map(|n| !n.air || n.run == 0.0).collect();
        // Taking loose ends off until none is left leaves what is gripped at both ends, which stays put.
        let mut free: Vec<usize> = (0..len).filter(|i| deg[*i] == 1 && !held[*i]).collect();
        let (mut on, mut gone, mut k) = (vec![usize::MAX; len], vec![false; len], 0);
        while k < free.len() {
            let i = free[k];
            k += 1;
            gone[i] = true;
            let Some(p) = b.n[i].link.iter().map(|c| *c as usize).find(|c| !gone[*c]) else { continue };
            on[i] = p;
            deg[p] -= 1;
            if deg[p] == 1 && !held[p] { free.push(p); }
        }
        let (mut m, mut mx, mut my) = (vec![0.0f32; len], vec![0.0f32; len], vec![0.0f32; len]);
        for &i in &free {
            let n = &self.n[i];
            let a = (n.r / self.s).sq() + (0.8 * n.fringe + n.inner.organ[POD]) * (n.s / self.s).sq();
            m[i] += a; mx[i] += a * n.x; my[i] += a * n.y;
            if on[i] != usize::MAX { let p = on[i]; m[p] += m[i]; mx[p] += mx[i]; my[p] += my[i]; }
        }
        let mut turn = vec![0.0f32; len];
        let s = self.t.stiff;
        // A branch turns as one: where any of it would meet rock, all of it turns less.
        let mut branch: Vec<Vec<usize>> = vec![];
        let mut whose = vec![usize::MAX; len];
        for &i in free.iter().rev().filter(|i| on[**i] != usize::MAX) {
            if whose[on[i]] == usize::MAX { branch.push(vec![]); whose[i] = branch.len() - 1; } else { whose[i] = whose[on[i]]; }
            branch[whose[i]].push(i);
        }
        for limb in &branch { let mut bent_by = |k: f32, felt: Felt| limb.iter().all(|&i| {
            let p = on[i];
            let (n, o) = (&self.n[i], &self.n[p]);
            let c = at((n.x as usize).clamp(1, W - 2), (n.y as usize).clamp(1, H - 2));
            let wet = g.cell[c] == Cell::Water;
            // The larger a thing is, the less of its own weight the wind is.
            let gust = self.s.max(0.5).powf(-0.6) * (if let Felt::Extreme { gust, .. } = felt { gust } else { wind.push(n.x, sec) }) * if wet { 0.9 } else { 1.0 - 0.9 * g.shut[c] };
            let weight = if wet { -0.12 } else { 0.40 };
            let (cx, cy) = ((mx[i] - m[i] * o.x) / self.s, (my[i] - m[i] * o.y) / self.s);
            let load = (cx * weight - cy * gust) / ((n.r / self.s).cube() * 9.0 + 2.0 * (n.s / self.s).cube());
            // The joint is in the node behind: what turns is the limb beyond it.
            let give = 0.010 + 0.10 * (1.0 - s).sq() + 0.34 * o.inner.flex * (1.15 - s) + if wet { 0.05 } else { 0.0 };
            // Limbs with something to pull on move by themselves, one after another along the body.
            let own = 0.45 * o.inner.flex * (1.0 - s).sq() * if let Felt::Extreme { stroke, .. } = felt { stroke } else { (TAU * wind.stroke(self.s) * sec + 0.30 * n.way / self.s + who as f32).sin() };
            let bend = 0.7 * give * load / (1.0 + load.abs()) + own;
            let a = turn[p] + bend * k;
            let (dx, dy) = (n.x - o.x, n.y - o.y);
            let (x, y) = (b.n[p].x + dx * a.cos() - dy * a.sin(), b.n[p].y + dx * a.sin() + dy * a.cos());
            let (x, y) = if k == 0.0 { (x.clamp(3.0, W as f32 - 4.0), y.clamp(3.0, H as f32 - 5.0)) } else { (x, y) };
            if k > 0.0 && !(x > 3.0 && y > 3.0 && x < W as f32 - 4.0 && y < H as f32 - 5.0 && g.open(at(x as usize, y as usize))) { return false; }
            turn[i] = a;
            let d = n.dir;
            let q = &mut b.n[i];
            q.x = x;
            q.y = y;
            q.dir = (d.0 * a.cos() - d.1 * a.sin(), d.0 * a.sin() + d.1 * a.cos());
            true
        });
            let mut room = 1.0f32;
            for gust in wind.weakest_and_strongest_push() { for stroke in [-1.0, 1.0] {
                let steps = STEPS_THAT_FIND_THIN_ROCK as f32;
                let clear = (1..=STEPS_THAT_FIND_THIN_ROCK).take_while(|k| bent_by(*k as f32 / steps, Felt::Extreme { gust, stroke })).count();
                room = room.min(clear as f32 / steps);
            } }
            if bent_by(room, Felt::Now) { continue; }
            let (mut fits, mut meets_rock) = (0.0f32, room);
            for _ in 0..HALVINGS_TO_FIND_ROOM {
                let half = 0.5 * (fits + meets_rock);
                if bent_by(half, Felt::Now) { fits = half; } else { meets_rock = half; }
            }
            bent_by(fits, Felt::Now);
        }
        b.pulse(wind, sec, who);
        b
    }

    pub fn throb(&self, wind: &Wind) -> Option<Throb> {
        let area = |i: usize| self.n[i].inner.organ[PUMP] * self.n[i].s.sq();
        let heart = (0..self.n.len()).filter(|i| self.n[*i].alive && self.n[*i].air && self.n[*i].inner.organ[PUMP] > LEAST_PUMP_THAT_BEATS).max_by(|a, b| area(*a).total_cmp(&area(*b)))?;
        let pump = self.n[heart].inner.organ[PUMP];
        Some(Throb { heart, hz: wind.beat(pump, self.n[heart].s), swell: SWELL_OF_THE_SOFTEST_BODY * (1.0 - self.t.stiff) * pump.min(1.0).sqrt() })
    }

    fn pulse(&mut self, wind: &Wind, sec: f32, who: usize) {
        let Some(Throb { heart, hz, swell }) = self.throb(wind) else { return };
        let mut far = vec![f32::MAX; self.n.len()];
        let (mut line, mut k, mut farthest) = (vec![heart], 0, 1.0f32);
        far[heart] = 0.0;
        while k < line.len() {
            let i = line[k];
            k += 1;
            for c in self.n[i].link.iter().map(|c| *c as usize) {
                if far[c] < f32::MAX || !self.n[c].alive { continue; }
                far[c] = far[i] + (self.n[c].x - self.n[i].x).hypot(self.n[c].y - self.n[i].y);
                farthest = farthest.max(far[c]);
                line.push(c);
            }
        }
        for i in line {
            let n = &mut self.n[i];
            let v = 1.0 + swell * (TAU * (hz * sec - SHARE_OF_BEAT_TO_REACH_THE_FARTHEST_PART * far[i] / farthest) + who as f32 * 2.4).sin();
            if n.air { n.r *= v; }
            n.inner.organ[PUMP] *= v * v;
        }
    }
}
