use crate::body::{Body, Life, Node};
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::blur;
use crate::hunt::Urge;
use crate::law::{adapt, Powers, Rates};
use crate::organ::Inside;
use crate::rng::Rng;
use crate::skin::Skin;
use crate::wind::metres_per_cell;
use std::f32::consts::TAU;

const FRAMES_PER_SECOND: f32 = 30.0;
const EDGE: f32 = 5.0;
pub const LIMB_PARTS: usize = 4;
const MOST_PAIRS: usize = 14;
const SHARE_OF_STEP_ON_GROUND: f32 = 0.62;
const MOUTHFUL: f32 = 3.0;
const BUD: f32 = 0.06;
const FEWEST_NODES_TO_WALK: usize = 6;
const LEAST_TASTE_FOR_MATTER_THAT_WALKS: f32 = 0.2;
const BELLY_PARTS_HEARD: usize = 6;
const TURN_SECONDS: f32 = 0.2;
const COIL_THAT_CLOSES_A_RING: f32 = 0.6;
const FEWEST_PARTS_IN_A_RING: usize = 8;
const SPREAD_THAT_GROWS_ARMS: f32 = 0.5;
const MOST_PAIRS_OF_ARMS: f32 = 5.0;
const SHARE_OF_TRUNK_KEPT_BY_ARMS: f32 = 0.45;
const LONGEST_ARM_IN_TRUNKS: f32 = 1.3;
const WAVE_OUTRUNS_BODY: f32 = 2.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct Spot { pub x: f32, pub y: f32, pub off: (f32, f32), pub ground: (f32, f32) }

#[derive(Clone, Default)]
pub struct Lay {
    room: Vec<f32>,
    fare: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct Limb {
    pub at: f32,
    pub long: f32,
    pub parts: [Vec<u32>; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Touch { pub sec: f32, pub node: u32, pub x: f32, pub y: f32, pub carries: f32, pub cells_per_second: f32, pub drags: bool }

struct Gait { high: f32, limb: f32, stride: f32, cycle: f32, wave: f32 }

#[derive(Clone, Copy, Debug, Default)]
struct Moment { way: usize, head: f32, walked: f32, dip: f32, turned: f32 }

#[derive(Clone, Debug, Default)]
struct Course { ways: Vec<Vec<Spot>>, starts: Vec<f32>, moments: Vec<Moment> }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Manner { #[default] Ripples, Rolls, Arms, Legs, Swims }

struct Ripple { long: f32, high: f32 }

#[derive(Clone, Debug)]
pub struct Walk {
    pub manner: Manner,
    side: f32,
    aim: f32,
    pub swims: bool,
    pub trunk: Vec<u32>,
    pub limbs: Vec<Limb>,
    trail: Vec<Spot>,
    grain: f32,
    pub walked: f32,
    pub eaten: f32,
    pub eye: f32,
    pub feeler: f32,
    turned_at: f32,
    pub skin: Skin,
    course: Course,
}

#[derive(Clone, Copy, Debug, Default)]
struct Told { by_eye: f32, by_feeler: f32, light: f32 }

impl Lay {
    pub fn of(g: &Ground) -> Self {
        let mut room: Vec<f32> = (0..N).map(|i| if g.solid(i) { 0.0 } else { 400.0 }).collect();
        for i in W + 1..N - W - 1 { room[i] = room[i].min(room[i - 1] + 1.0).min(room[i - W] + 1.0).min(room[i - W - 1] + 1.414).min(room[i - W + 1] + 1.414); }
        for i in (W + 1..N - W - 1).rev() { room[i] = room[i].min(room[i + 1] + 1.0).min(room[i + W] + 1.0).min(room[i + W + 1] + 1.414).min(room[i + W - 1] + 1.414); }
        let surface = |i: usize| i > W && i < N - W && g.solid(i) && (g.open(i - W) || g.open(i + W) || g.open(i - 1) || g.open(i + 1));
        let skin: Vec<bool> = (0..N).map(surface).collect();
        let food: Vec<f32> = (0..N).map(|i| if skin[i] { g.dead[i] + g.film[i] } else { 0.0 }).collect();
        let bare: Vec<f32> = skin.iter().map(|s| *s as u8 as f32).collect();
        let (food, bare) = (blur(&food, W, H, 14), blur(&bare, W, H, 14));
        Lay { room: blur(&room, W, H, 1), fare: food.iter().zip(&bare).map(|(f, b)| f / b.max(0.004)).collect() }
    }

    fn fare_toward(&self, from: &Spot, side: f32, reach: f32) -> f32 {
        let (tx, ty) = (-from.off.1 * side, from.off.0 * side);
        let mut most = 0.0f32;
        for far in [0.5f32, 1.0] {
            for up in [-0.5f32, -0.25, 0.0, 0.25, 0.5] {
                let (x, y) = (from.x + (tx * far + from.off.0 * up) * reach, from.y + (ty * far + from.off.1 * up) * reach);
                if inside_view(x, y) { most = most.max(self.fare[at(x as usize, y as usize)] * if self.room(x, y) < 14.0 { 1.0 } else { 0.0 }); }
            }
        }
        most
    }

    pub fn is_empty(&self) -> bool { self.room.is_empty() }

    fn room(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.clamp(1.0, W as f32 - 2.01) - 0.5, y.clamp(1.0, H as f32 - 2.01) - 0.5);
        let (i, fx, fy) = (at(x as usize, y as usize), x.fract(), y.fract());
        let r = &self.room;
        (r[i] * (1.0 - fx) + r[i + 1] * fx) * (1.0 - fy) + (r[i + W] * (1.0 - fx) + r[i + W + 1] * fx) * fy
    }

    fn off(&self, x: f32, y: f32, wide: f32) -> Option<(f32, f32)> {
        let (dx, dy) = (self.room(x + wide, y) - self.room(x - wide, y), self.room(x, y + wide) - self.room(x, y - wide));
        let l = dx.hypot(dy);
        (l > 0.15 * wide).then(|| (dx / l, dy / l))
    }

    fn below(&self, g: &Ground, x: f32, y: f32, off: (f32, f32), high: f32) -> (f32, f32) {
        let mut d = 0.0;
        while d < 1.7 * high + 1.0 {
            let (nx, ny) = (x - off.0 * (d + 0.5), y - off.1 * (d + 0.5));
            if !inside_view(nx, ny) || !g.open(at(nx as usize, ny as usize)) { return (x - off.0 * d, y - off.1 * d); }
            d += 0.5;
        }
        (x - off.0 * 1.1 * high, y - off.1 * 1.1 * high)
    }

    fn spot(&self, g: &Ground, x: f32, y: f32, high: f32) -> Option<Spot> {
        let off = self.off(x, y, 1.0 + 0.2 * high)?;
        Some(Spot { x, y, off, ground: self.below(g, x, y, off, high) })
    }

    fn stand(&self, g: &Ground, x: f32, y: f32, high: f32) -> Option<Spot> {
        let reach = 14i64;
        let (cx, cy) = (x as i64, y as i64);
        let near = (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
            .filter(|(dx, dy)| inside_view((cx + dx) as f32, (cy + dy) as f32) && g.open(at((cx + dx) as usize, (cy + dy) as usize)))
            .min_by_key(|(dx, dy)| (dx * dx + dy * dy, *dy, *dx))?;
        let (mut x, mut y) = ((cx + near.0) as f32 + 0.5, (cy + near.1) as f32 + 0.5);
        for _ in 0..80 {
            let gap = high - self.room(x, y);
            if gap.abs() < 0.2 { break; }
            let off = self.off(x, y, 1.0)?;
            let step = gap.clamp(-0.5, 0.5);
            (x, y) = (x + off.0 * step, y + off.1 * step);
        }
        (inside_view(x, y) && self.room(x, y) > 0.7 * high && g.open(at(x as usize, y as usize))).then(|| self.spot(g, x, y, high)).flatten()
    }

    fn along(&self, g: &Ground, from: &Spot, side: f32, step: f32, high: f32, grip: f32) -> Option<Spot> {
        let (mut x, mut y) = (from.x - from.off.1 * side * step, from.y + from.off.0 * side * step);
        for _ in 0..2 {
            let off = self.off(x, y, 1.0 + 0.2 * high)?;
            let gap = (high - self.room(x, y)).clamp(-step, step);
            (x, y) = (x + off.0 * gap, y + off.1 * gap);
        }
        let went = (x - from.x).hypot(y - from.y);
        if !inside_view(x, y) || went < 0.3 * step || self.room(x, y) < 0.6 * high || !g.open(at(x as usize, y as usize)) { return None; }
        let next = self.spot(g, x, y, high)?;
        (-next.off.1 >= grip).then_some(next)
    }

    fn afloat(&self, g: &Ground, from: &Spot, aim: &mut f32, step: f32, high: f32, veer: f32) -> Option<Spot> {
        for turn in [0.0f32, 0.12, -0.12, 0.3, -0.3, 0.6, -0.6, 1.0, -1.0] {
            let a = *aim + veer * step + turn;
            let (dx, dy) = (a.cos(), 0.75 * a.sin());
            let (x, y) = (from.x + dx * step, from.y + dy * step);
            let ahead = (x + dx * 2.5 * high, y + dy * 2.5 * high);
            let wet = |x: f32, y: f32| inside_view(x, y) && g.cell[at(x as usize, y as usize)] == Cell::Water;
            if !wet(x, y) || !wet(ahead.0, ahead.1) || !wet(x, y - high) || self.room(x, y) < high { continue; }
            *aim = a;
            let off = if dx >= 0.0 { (dy, -dx) } else { (-dy, dx) };
            let l = off.0.hypot(off.1).max(1e-3);
            let off = (off.0 / l, off.1 / l);
            return Some(Spot { x, y, off, ground: (x - off.0 * high, y - off.1 * high) });
        }
        None
    }
}

fn inside_view(x: f32, y: f32) -> bool { x > EDGE && y > EDGE && x < W as f32 - EDGE && y < H as f32 - EDGE }

fn clear(g: &Ground, p: (f32, f32)) -> bool { inside_view(p.0, p.1) && g.open(at(p.0 as usize, p.1 as usize)) }

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

fn between(way: &[Spot], place: f32) -> Spot {
    let place = place.clamp(0.0, way.len() as f32 - 1.001).max(0.0);
    let (a, b, t) = (&way[place as usize], &way[(place as usize + 1).min(way.len() - 1)], place.fract());
    let off = (mix(a.off.0, b.off.0, t), mix(a.off.1, b.off.1, t));
    Spot { x: mix(a.x, b.x, t), y: mix(a.y, b.y, t), off, ground: (mix(a.ground.0, b.ground.0, t), mix(a.ground.1, b.ground.1, t)) }
}

impl Life {
    pub fn roam(&mut self, g: &mut Ground, r: &Rates, seed: u64) {
        if self.tick % 8 == 1 || self.lay.is_empty() { self.lay = Lay::of(g); }
        let urges = self.urges(g, seed);
        let (lay, tick) = (&self.lay, self.tick as u64);
        let stand: Vec<(usize, f32, f32, f32)> = self.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.walk.is_some()).map(|(who, b)| { let h = &b.n[b.hub as usize]; (who, h.x, h.y, 0.5 * b.trunk_long()) }).collect();
        for (who, b) in self.bodies.iter_mut().enumerate().filter(|(_, b)| b.alive && !b.dormant()) {
            let mut rng = Rng::new(seed ^ 0x3A1C ^ tick << 24 ^ who as u64);
            if b.walk.is_some() { b.travel(g, lay, r, &mut rng, urges[who], &|x, y, half| stand.iter().any(|o| o.0 != who && (o.1 - x).hypot(o.2 - y) < o.3 + half)); if b.store < -6.0 { b.fall(g); } } else { b.strain(g, lay, r, &mut rng); }
        }
        self.bites(g, r);
    }

    pub fn set_out(&mut self, g: &Ground, seed: u64, seconds: f32) {
        let lay = Lay::of(g);
        for (who, b) in self.bodies.iter_mut().enumerate().filter(|(_, b)| b.alive && b.walk.is_some()) {
            b.plan(g, &lay, &mut Rng::new(seed ^ 0x90A7 ^ (who as u64) << 20), seconds);
        }
    }
}

impl Body {
    fn spacing(&self) -> f32 { 1.9 * self.s }

    pub fn girth_held(&self, long: f32, u: f32) -> f32 { long * (mix(0.200, 0.055, self.drawn_out()) + 0.075 * self.t.hoard) * (0.30 + 0.70 * (std::f32::consts::PI * (0.10 + 0.85 * u)).sin()) }

    pub fn trunk_long(&self) -> f32 { self.walk.as_ref().map_or(0.0, |w| w.trunk.len() as f32 * self.spacing()) }

    fn girth_of_trunk(&self, w: &Walk) -> f32 { w.trunk.iter().map(|i| self.n[*i as usize].r).sum::<f32>() / w.trunk.len() as f32 }

    fn ride(&self, w: &Walk) -> f32 {
        let girth = self.girth_of_trunk(w).max(0.4 * self.s);
        let long = w.limbs.iter().map(|l| l.long).fold(0.0, f32::max);
        let belly = w.trunk.iter().map(|i| self.n[*i as usize].belly).fold(0.0, f32::max).clamp(0.8, 1.6);
        let hangs = 1.05 * girth * belly;
        if w.manner == Manner::Rolls { self.ring(w) + girth } else if w.limbs.is_empty() { hangs.max(0.8) } else { (0.75 * hangs + long * (0.80 - 0.45 * self.t.form.spread)).max(0.8) }
    }

    #[cfg(test)]
    pub fn share_carried_by_ground(&self, g: &Ground) -> f32 {
        let w = self.walk.as_ref().expect("a walker");
        let reach = self.ride(w) + 1.5;
        let far = reach.ceil() as i64;
        let carried = |n: &Node| (-far..=far).flat_map(|dy| (-far..=far).map(move |dx| (dx, dy))).filter(|(dx, dy)| ((dx * dx + dy * dy) as f32).sqrt() <= reach).any(|(dx, dy)| {
            let (x, y) = (n.x as i64 + dx, n.y as i64 + dy);
            x >= 0 && y >= 0 && x < W as i64 && y < H as i64 && g.solid(at(x as usize, y as usize))
        });
        w.trunk.iter().filter(|i| carried(&self.n[**i as usize])).count() as f32 / w.trunk.len() as f32
    }

    fn manner(&self, w: &Walk, r: &Rates) -> Manner {
        let coiled = 2.0 * (self.t.form.coil - 0.5).abs();
        if w.swims { Manner::Swims } else if self.t.stiff >= r.slack { Manner::Legs } else if coiled > COIL_THAT_CLOSES_A_RING && w.trunk.len() >= FEWEST_PARTS_IN_A_RING { Manner::Rolls } else if coiled <= COIL_THAT_CLOSES_A_RING && self.t.form.spread > SPREAD_THAT_GROWS_ARMS { Manner::Arms } else { Manner::Ripples }
    }

    pub fn slimmed_to_roll(&self, w: &Walk) -> f32 { if w.manner == Manner::Rolls { mix(0.32, 0.95, self.t.hoard.sq()) } else { 1.0 } }

    fn ring(&self, w: &Walk) -> f32 { w.trunk.len() as f32 * self.spacing() / TAU }

    fn ripple(&self, w: &Walk) -> Ripple {
        let whole = w.trunk.len() as f32 * self.spacing();
        let waves = mix(0.7, 2.8, self.t.form.beat);
        let looping = ((1.5 - waves) / 0.8).clamp(0.0, 1.0);
        Ripple { long: whole / waves, high: mix(0.6 * self.girth_of_trunk(w), 0.32 * whole / waves, looping) }
    }

    fn grip(&self, manner: Manner) -> f32 { if manner == Manner::Rolls { return 0.62; } let heavy = ((self.s - 0.7) / 2.0).clamp(0.0, 1.0); mix(-1.1, 0.62, heavy) }

    fn strain(&mut self, g: &Ground, lay: &Lay, r: &Rates, rng: &mut Rng) {
        let need = self.need(r);
        let stays = self.intake[0].min(self.intake[1]) * 2.0 + self.intake[2] - need;
        let hub = &self.n[self.hub as usize];
        let i = at((hub.x as usize).clamp(1, W - 2), (hub.y as usize).clamp(1, H - 2));
        let moves = (lay.fare[i] * self.bite(r) * MOUTHFUL * self.s.sqrt().max(1.0)).min(r.fill * need) - 1.3 * need;
        let supple = ((r.rooted - self.t.stiff) / r.rooted).max(0.0);
        self.loose = adapt(self.loose, 0.32 * (moves - stays) / need.max(1e-4) * supple, r.loosen, 1.0, r.loosen_decay);
        if self.loose < 1.0 || self.count < FEWEST_NODES_TO_WALK || self.t.taste <= LEAST_TASTE_FOR_MATTER_THAT_WALKS { return; }
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let (x, y, wet) = (hub.x, hub.y, [i, i - W, i - 1, i + 1].iter().any(|i| g.cell[*i] == Cell::Water));
        let high = if wet { 2.0 * self.s.max(0.6) } else { (1.2 * self.s).max(0.8) };
        let grain = (0.35 * self.s).clamp(0.3, 1.2);
        let Some(first) = lay.stand(g, x, y, high) else { self.loose = 0.5; return };
        if !wet && -first.off.1 < self.grip(Manner::Ripples) { self.loose = 0.5; return; }
        let mut trail = vec![first];
        let mut aim = if side > 0.0 { 0.0 } else { std::f32::consts::PI };
        let parts = (self.count / 7).clamp(4, 24);
        let want = (parts as f32 * self.spacing() / grain) as usize + 2;
        while trail.len() < want {
            let last = trail[trail.len() - 1];
            let next = if wet { lay.afloat(g, &last, &mut aim, grain, high, 0.0) } else { lay.along(g, &last, side, grain, high, self.grip(Manner::Ripples)) };
            let Some(next) = next else { break };
            trail.push(next);
        }
        let parts = parts.min(((trail.len() - 1) as f32 * grain / self.spacing()) as usize);
        if parts < 4 { self.loose = 0.5; return; }
        let given = self.n.iter().filter(|n| n.alive && !n.air).count();
        self.store += given as f32 * r.build * 0.3 * (1.0 - self.t.stiff);
        let wide = self.n.iter().filter(|n| n.alive && n.air).map(|n| n.r).fold(0.0, f32::max).clamp(0.6 * self.s, 1.6 * self.s);
        let bare = |k: usize| Node { r: wide * if k == 0 { 0.7 } else { 1.0 }, k: 1.0, inner: Inside::default(), ..Node::new(x, y, vec![], (side, 0.0), 1.0, true, self.s) };
        self.n = (0..parts).map(bare).collect();
        self.walk = Some(Box::new(Walk { manner: if wet { Manner::Swims } else { Manner::Ripples }, side, aim, swims: wet, trunk: (0..parts as u32).collect(), limbs: vec![], trail, grain, walked: 0.0, eaten: 0.0, eye: BUD, feeler: BUD, turned_at: 0.0, skin: Skin { stretch: 0.5, ..Default::default() }, course: Course::default() }));
        self.hub = 1;
        self.wire();
        self.settle_into_stride(g);
    }

    pub fn need(&self, r: &Rates) -> f32 { self.count as f32 * r.upkeep * 1.5 * self.s.powf(-r.thrift) * self.pace_of_life() }

    fn bite(&self, r: &Rates) -> f32 { r.bite * self.vigour * self.t.taste * (1.0 - 0.75 * self.jaw) * (1.0 - 0.6 * self.t.stiff) }

    fn graze(&self, g: &mut Ground, at_x: f32, at_y: f32, r: &Rates) -> f32 {
        let wide = (0.8 * self.s).clamp(1.0, 5.0);
        let (e, share) = (wide as i64, self.bite(r));
        let (mut taken, mut cells) = (0.0f32, 0.0f32);
        for dy in -e..=e { for dx in -e..=e {
            let (x, y) = (at_x + dx as f32, at_y + dy as f32);
            if (dx * dx + dy * dy) as f32 > wide * wide || !inside_view(x, y) { continue; }
            let i = at(x as usize, y as usize);
            if !g.solid(i) { continue; }
            let (dead, film) = (g.dead[i] * share, g.film[i] * share);
            g.dead[i] -= dead;
            g.film[i] -= film;
            taken += dead + film;
            cells += 1.0;
        } }
        taken / cells.max(1.0) * MOUTHFUL
    }

    pub fn fall(&mut self, g: &mut Ground) {
        self.alive = false;
        for n in self.n.iter().filter(|n| n.alive) {
            let mut i = at((n.x as usize).clamp(1, W - 2), (n.y as usize).clamp(1, H - 3));
            while i + W < N - W && !g.solid(i) { i += W; }
            g.dead[i] = (g.dead[i] + 0.5 * n.r.sq()).min(3.0);
        }
    }

    fn sense(&self, g: &Ground, lay: &Lay, w: &Walk) -> Told {
        let head = w.trail[w.trail.len() - 1];
        let light = if clear(g, (head.x, head.y)) { g.light[at(head.x as usize, head.y as usize)].min(1.0) } else { 0.0 };
        let (smells, sees) = (12.0 * self.s.sqrt() * (1.0 + 2.0 * w.feeler), 60.0 * self.s.sqrt() * (0.3 + w.eye));
        let differ = |reach: f32| lay.fare_toward(&head, w.side, reach) - lay.fare_toward(&head, -w.side, reach);
        Told { by_eye: differ(sees) * light, by_feeler: differ(smells), light }
    }

    fn grow_senses(&self, w: &mut Walk, told: &Told, r: &Rates) {
        let sight = w.eye / (w.eye + 0.3);
        w.eye = adapt(w.eye, told.by_eye.abs() + 0.25 * told.light, r.sense_gain, 0.5, r.sense_decay).min(1.0);
        w.feeler = adapt(w.feeler, told.by_feeler.abs() * (1.0 - 1.3 * sight * told.light.min(1.0)).max(0.0) + 0.45 * (1.0 - told.light), r.sense_gain, 0.5, r.sense_decay).min(1.4);
    }

    fn travel(&mut self, g: &mut Ground, lay: &Lay, r: &Rates, rng: &mut Rng, urge: Option<Urge>, taken: &dyn Fn(f32, f32, f32) -> bool) {
        let half = 0.5 * self.trunk_long();
        let mut w = self.walk.take().expect("only what let go travels");
        let fill = r.fill * self.need(r);
        let long = w.limbs.iter().map(|l| l.long).fold(0.0, f32::max);
        let pace = (1.1 * self.s.sqrt() + 0.35 * long + if w.swims { 1.5 * self.s.sqrt() } else { 0.0 }).max(1.5) * if urge.is_some() { 1.7 } else { 1.0 };
        let high = if w.swims { 2.0 * self.s.max(0.6) } else { self.ride(&w) };
        let veer = 0.06 * rng.range(-1.0, 1.0) / self.s.sqrt();
        let told = self.sense(g, lay, &w);
        self.grow_senses(&mut w, &told, r);
        let behind_is_better = -(told.by_eye * w.eye / (w.eye + 0.3) + told.by_feeler * w.feeler / (w.feeler + 0.3));
        let head = w.trail[w.trail.len() - 1];
        if let Some(u) = urge {
            let ahead = ((u.x - head.x) * -head.off.1 + (u.y - head.y) * head.off.0) * w.side > 0.0;
            if ahead == u.away && w.walked - w.turned_at > 0.4 * w.trunk.len() as f32 * self.spacing() { w.turn_round(self.spacing()); }
        } else if behind_is_better > r.turn_for && w.walked - w.turned_at > 1.5 * w.trunk.len() as f32 * self.spacing() { w.turn_round(self.spacing()); }
        let steps = (pace / w.grain).ceil() as usize;
        let (mut went, mut blocked, mut since) = (0, false, 1.0f32);
        w.eaten = 0.0;
        for _ in 0..steps {
            if since >= 1.0 && w.eaten < fill && urge.is_none() { let below = w.trail[w.trail.len() - 1].ground; w.eaten += self.graze(g, below.0, below.1, r); since = 0.0; }
            if let Some(u) = urge.filter(|u| !u.away) {
                let last = w.trail[w.trail.len() - 1];
                if (u.x - last.x).hypot(u.y - last.y) < 1.6 * self.s + 1.0 { break; }
            } else if w.eaten >= fill && urge.is_none() {
                w.eaten = fill;
                let last = w.trail[w.trail.len() - 1];
                if !taken(last.x, last.y, half) { break; }
            }
            let last = w.trail[w.trail.len() - 1];
            let Some(next) = (if w.swims { let mut aim = w.aim; let n = lay.afloat(g, &last, &mut aim, w.grain, high, veer); w.aim = aim; n } else { lay.along(g, &last, w.side, w.grain, high, self.grip(w.manner)) }) else { blocked = true; break };
            w.trail.push(next);
            went += 1;
            since += w.grain;
        }
        let moved = went as f32 * w.grain;
        w.walked += moved;
        self.store -= moved * r.tread * self.count as f32 / self.s * if urge.is_some() { 2.5 } else { 1.0 };
        let keep = ((w.trunk.len() + 14) as f32 * self.spacing() / w.grain) as usize + 4;
        if w.trail.len() > keep { let cut = w.trail.len() - keep; w.trail.drain(..cut); }
        if blocked || (w.eaten < 0.2 * fill && rng.unit() < 0.005) { w.turn_round(self.spacing()); }
        self.shape(&mut w, r, moved);
        self.grow_skin(g, &mut w, r, moved);
        self.walk = Some(w);
        self.wire();
        self.settle_into_stride(g);
    }

    fn shape(&mut self, w: &mut Walk, r: &Rates, moved: f32) {
        w.manner = self.manner(w, r);
        let arms = w.manner == Manner::Arms;
        let (s, t) = (self.s, self.t);
        let part = r.build * (0.5 + t.stiff);
        let grown = r.tiny * (r.giant / r.tiny).powf((t.size + 0.28).min(1.0));
        let full = 0.5 * (30.0 + self.count as f32 * 0.4) * (0.4 + 1.2 * t.hoard);
        if self.store > full.min(12.0) && s < grown {
            let by = 1.0 + r.swells * (1.0 - s / grown);
            self.store -= part * self.count as f32 * (by.sq() - 1.0) * 2.0;
            self.s *= by;
            for n in &mut self.n { n.s *= by; n.r *= by; }
            for l in &mut w.limbs { l.long *= by; }
        }
        let s = self.s;
        let spare = 4.0 * part + self.count as f32 * r.upkeep * 4.0;
        let most = 4 + ((r.small * (r.large / r.small).powf(t.size)).sqrt() * (0.40 + 0.85 * t.reach) * mix(0.45, 1.15, self.drawn_out_by(w))) as usize;
        let most = if arms { (most as f32 * SHARE_OF_TRUNK_KEPT_BY_ARMS) as usize } else { most };
        let room = (w.trail.len() as f32 * w.grain / self.spacing()) as usize;
        if self.store > spare && w.trunk.len() < most.min(room) {
            self.store -= part;
            let last = self.n[w.trunk[w.trunk.len() - 1] as usize].clone();
            w.trunk.push(self.n.len() as u32);
            self.n.push(Node { r: 0.6 * last.r, age: 0.0, inner: Inside::default(), fat: 0.0, flux: 0.0, ..last });
        }
        if w.trunk.len() > most.max(4) + 1 { let gone = w.trunk.pop().expect("a trunk has parts"); self.n[gone as usize].alive = false; }
        let (long, girth) = (w.trunk.len() as f32 * self.spacing(), self.girth_of_trunk(w));
        let span = girth * (2.2 + 12.0 * t.stiff);
        let neck = (0.95 * self.ride(w) / long).clamp(0.14, 0.42);
        let tail = (0.45 * span / long).clamp(0.04, 0.35);
        let pairs = if arms { mix(2.0, MOST_PAIRS_OF_ARMS, (t.form.spread - SPREAD_THAT_GROWS_ARMS) / (1.0 - SPREAD_THAT_GROWS_ARMS)).round() as usize } else if w.manner != Manner::Legs { 0 } else { (((1.0 - neck - tail) * long / span).ceil() as usize).clamp(1, MOST_PAIRS) };
        if w.limbs.len() < pairs && self.store > spare + part * LIMB_PARTS as f32 {
            self.store -= part * 2.0 * LIMB_PARTS as f32 * 0.5;
            let first = self.n.len() as u32;
            let hip = self.n[self.hub as usize].clone();
            for k in 0..2 * LIMB_PARTS { self.n.push(Node { r: 0.5 * s, age: 0.0, inner: Inside::default(), fat: 0.0, flux: 0.0, limb: true, far: k >= LIMB_PARTS, ..hip.clone() }); }
            let parts = [0, LIMB_PARTS as u32].map(|k| (first + k..first + k + LIMB_PARTS as u32).collect::<Vec<_>>());
            let long = w.limbs.iter().map(|l| l.long).fold(1.5 * s, f32::max);
            w.limbs.push(Limb { at: 1.0 - tail, long, parts });
        } else if w.limbs.len() > pairs + 1 {
            let gone = w.limbs.pop().expect("more limbs than needed");
            for i in gone.parts.iter().flatten() { self.n[*i as usize].alive = false; }
        }
        let (count, load): (usize, Vec<f32>) = (w.limbs.len(), w.trunk.iter().map(|i| self.n[*i as usize].r.sq()).collect());
        let place = |j: usize| (j as f32 + 0.5) / load.len() as f32;
        let total: f32 = (0..load.len()).filter(|j| (neck..1.0 - tail).contains(&place(*j))).map(|j| load[j]).sum();
        let mut under = vec![(0.0f32, 0.0f32); count];
        let mut sum = 0.0;
        for (j, m) in load.iter().enumerate().filter(|(j, _)| (neck..1.0 - tail).contains(&place(*j))) {
            let k = (((sum + 0.5 * m) / total * count as f32) as usize).min(count.saturating_sub(1));
            sum += m;
            if count > 0 { under[k] = (under[k].0 + m * place(j), under[k].1 + m); }
        }
        let use_per_tick = (0.25 + 1.75 * t.reach) * (0.3 + moved / (1.1 * s.sqrt() + 0.35 * s)).min(1.6);
        for (l, (x, m)) in w.limbs.iter_mut().zip(under) {
            if m > 0.0 { l.at += (x / m - l.at) * 0.3; }
            l.long = (adapt(l.long / s, use_per_tick, r.limb_gain, 0.7, r.limb_decay) * s).min(if arms { LONGEST_ARM_IN_TRUNKS } else { 0.55 } * long);
        }
    }

    fn wire(&mut self) {
        let Some(w) = self.walk.take() else { return };
        for n in &mut self.n { n.link.clear(); }
        let gap = self.spacing();
        for (k, i) in w.trunk.iter().enumerate() { self.n[*i as usize].way = k as f32 * gap; }
        let mut join = |a: u32, b: u32| { self.n[a as usize].link.push(b); self.n[b as usize].link.push(a); };
        for p in w.trunk.windows(2) { join(p[0], p[1]); }
        for l in &w.limbs {
            let hip = w.trunk[((l.at * w.trunk.len() as f32) as usize).min(w.trunk.len() - 1)];
            for side in &l.parts {
                join(hip, side[0]);
                for p in side.windows(2) { join(p[0], p[1]); }
            }
        }
        for l in &w.limbs { for side in &l.parts { for (k, i) in side.iter().enumerate() {
            let n = &mut self.n[*i as usize];
            n.way = l.at * gap * w.trunk.len() as f32 + (k + 1) as f32 * l.long / LIMB_PARTS as f32;
            n.run = if k + 1 == LIMB_PARTS { 0.0 } else { 1.0 };
            n.back = [1.9, 1.25, 0.85, 0.6][k];
            n.belly = n.back;
        } } }
        for (k, i) in w.trunk.iter().enumerate() { self.n[*i as usize].run = if k == 0 || k + 1 == w.trunk.len() { 0.0 } else { 1.0 }; }
        let middle = if w.limbs.is_empty() { 0.4 } else { w.limbs.iter().map(|l| l.at).sum::<f32>() / w.limbs.len() as f32 };
        self.hub = w.trunk[((middle * w.trunk.len() as f32) as usize).min(w.trunk.len() - 1)];
        self.walk = Some(w);
    }

    fn settle_into_stride(&mut self, g: &Ground) {
        let Some(w) = self.walk.take() else { return };
        let now = Moment { head: w.trail.len() as f32 - 1.0, walked: w.walked, dip: 1.0, ..Default::default() };
        let pose = self.pose_on(g, &w, &w.trail, &now);
        self.take_pose(&pose);
        self.walk = Some(w);
        self.face_along();
        self.point_up();
    }

    fn take_pose(&mut self, pose: &[(f32, f32)]) {
        for (n, p) in self.n.iter_mut().zip(pose).filter(|(n, _)| n.alive) { (n.x, n.y) = *p; }
    }

    fn face_along(&mut self) {
        for i in 0..self.n.len() {
            if !self.n[i].alive { continue; }
            let n = &self.n[i];
            let ends = (n.link.first().copied(), n.link.get(1).copied());
            let (a, b) = match ends {
                (Some(a), Some(b)) => ((self.n[a as usize].x, self.n[a as usize].y), (self.n[b as usize].x, self.n[b as usize].y)),
                (Some(a), None) => ((self.n[a as usize].x, self.n[a as usize].y), (n.x, n.y)),
                _ => continue,
            };
            let l = (b.0 - a.0).hypot(b.1 - a.1);
            if l > 1e-3 { self.n[i].dir = ((b.0 - a.0) / l, (b.1 - a.1) / l); }
        }
    }

    fn pose_on(&self, g: &Ground, w: &Walk, way: &[Spot], now: &Moment) -> Vec<(f32, f32)> {
        let mut pose: Vec<(f32, f32)> = self.n.iter().map(|n| (n.x, n.y)).collect();
        let gap = self.spacing() / w.grain;
        let count = w.trunk.len();
        let first = w.limbs.iter().map(|l| l.at).fold(1.0, f32::min);
        let neck = if w.limbs.is_empty() { 0.0 } else { first * count as f32 };
        let level = gap * (0.4 + 5.0 * self.t.stiff);
        let clear = |p: (f32, f32)| clear(g, p);
        let long = count as f32 * self.spacing();
        let middle = |j: f32| -> Spot {
            let c = now.head - j * gap;
            let around = [-1.0f32, -0.5, 0.0, 0.5, 1.0].map(|k| between(way, c + k * level.min(c.max(0.0)).min((way.len() as f32 - 1.0 - c).max(0.0))));
            let mut m = Spot::default();
            for a in &around { m.x += a.x / 5.0; m.y += a.y / 5.0; m.off.0 += a.off.0 / 5.0; m.off.1 += a.off.1 / 5.0; m.ground.0 += a.ground.0 / 5.0; m.ground.1 += a.ground.1 / 5.0; }
            let l = m.off.0.hypot(m.off.1);
            if l > 0.2 { m.off = (m.off.0 / l, m.off.1 / l); } else { m.off = around[2].off; }
            if !clear((m.x, m.y)) { m = around[2]; }
            if !clear((m.x, m.y)) { m = way[(c.max(0.0).round() as usize).min(way.len() - 1)]; }
            m
        };
        let ripple = self.ripple(w);
        let rears = if w.manner == Manner::Legs { 1.7 * (self.t.form.lift - 0.45).max(0.0) } else { 0.0 };
        if w.manner == Manner::Rolls {
            let (m, ring) = (middle(0.5 * count as f32), self.ring(w));
            let high = ring + self.girth_of_trunk(w);
            let centre = [1.0f32, 0.85, 0.7, 0.5].iter().map(|k| (m.ground.0 + m.off.0 * high * k, m.ground.1 + m.off.1 * high * k)).find(|p| clear(*p)).unwrap_or((m.x, m.y));
            for (j, i) in w.trunk.iter().enumerate() {
                let a = centre.0 / ring + TAU * j as f32 / count as f32;
                pose[*i as usize] = [1.0f32, 0.85, 0.7, 0.5, 0.3].iter().map(|k| (centre.0 + a.cos() * ring * k, centre.1 + a.sin() * ring * k)).find(|p| clear(*p)).unwrap_or(centre);
            }
            return pose;
        }
        for (j, i) in w.trunk.iter().enumerate() {
            let m = middle(j as f32);
            let (r, back) = (self.n[*i as usize].r, j as f32 * self.spacing());
            let lift = if w.swims {
                0.11 * long * (0.25 + 0.75 * j as f32 / count as f32) * (TAU * (now.walked - back) / (0.9 * long)).sin()
            } else if w.limbs.is_empty() {
                ripple.high * (0.5 + 0.5 * (TAU * (now.walked * WAVE_OUTRUNS_BODY - back) / ripple.long).sin()).sq()
            } else if (j as f32) < neck {
                let front = 1.0 - j as f32 / neck;
                let down = (m.x - m.ground.0).hypot(m.y - m.ground.1) - r;
                front.sq() * mix(0.35 * down + rears * neck * self.spacing(), -down.max(0.0), now.dip) + 0.12 * self.s * (1.0 - now.dip)
            } else {
                let behind = w.limbs.iter().map(|l| (l.at * count as f32 - j as f32).abs()).fold(f32::MAX, f32::min);
                -0.05 * behind.min(4.0).sq() * self.s * (1.0 - self.t.stiff)
            };
            pose[*i as usize] = [1.0f32, 0.8, 0.6, 0.4, 0.2].iter().map(|k| (m.x + m.off.0 * lift * k, m.y + m.off.1 * lift * k)).find(|p| clear(*p)).unwrap_or((m.x, m.y));
        }
        for (k, l) in w.limbs.iter().enumerate() {
            let hip_part = ((l.at * count as f32) as usize).min(count - 1);
            let hip = pose[w.trunk[hip_part] as usize];
            let Gait { high, limb, stride, cycle, wave } = self.gait(w, l);
            let outward = l.at - 0.5;
            for (far, parts) in l.parts.iter().enumerate() {
                let phase = (now.walked / cycle + k as f32 * wave + 0.5 * far as f32).rem_euclid(1.0);
                let (reach, raise) = if phase < SHARE_OF_STEP_ON_GROUND { (0.5 - phase / SHARE_OF_STEP_ON_GROUND, 0.0) } else {
                    let u = (phase - SHARE_OF_STEP_ON_GROUND) / (1.0 - SHARE_OF_STEP_ON_GROUND);
                    (-0.5 + u * u * (3.0 - 2.0 * u), (u * std::f32::consts::PI).sin())
                };
                let fans = if w.manner == Manner::Arms { (0.5 - l.at) * 0.9 * limb } else { 0.0 };
                let under = between(way, now.head - hip_part as f32 * gap + (reach * stride + fans) / w.grain);
                let mut foot = (under.ground.0 + under.off.0 * raise * 0.22 * high, under.ground.1 + under.off.1 * raise * 0.22 * high);
                let (dx, dy) = (foot.0 - hip.0, foot.1 - hip.1);
                let far_off = dx.hypot(dy).max(1e-3);
                if far_off > 0.99 * limb { let q = 0.99 * limb / far_off; foot = (hip.0 + dx * q, hip.1 + dy * q); }
                let far_off = far_off.min(0.99 * limb);
                let bow = (0.25 * (limb.sq() - far_off.sq())).sqrt();
                let lean = (if outward <= 0.0 { w.side } else { -w.side }) * (if self.t.form.lift > 0.5 { 1.0 } else { -1.0 });
                let across = { let (ux, uy) = ((foot.0 - hip.0) / far_off, (foot.1 - hip.1) / far_off); (-uy * lean, ux * lean) };
                let share = 0.5 - 0.12 * self.t.form.spread;
                let up = 0.35 * bow * self.t.form.spread;
                let knee = (hip.0 + (foot.0 - hip.0) * share - across.0 * bow + under.off.0 * up, hip.1 + (foot.1 - hip.1) * share - across.1 * bow + under.off.1 * up);
                let along = |a: (f32, f32), b: (f32, f32), t: f32| (mix(a.0, b.0, t), mix(a.1, b.1, t));
                let bends = |t: f32| along(along(hip, along(along(hip, foot, 0.5), knee, 2.0), t), along(along(along(hip, foot, 0.5), knee, 2.0), foot, t), t);
                let joints = if w.manner == Manner::Arms { [bends(0.25), bends(0.5), bends(0.75), foot] } else { [along(hip, knee, 0.55), knee, along(knee, foot, 0.5), foot] };
                for (i, p) in parts.iter().zip(joints) {
                    pose[*i as usize] = [0.0f32, 0.5, 1.0, 1.5].iter().map(|up| (p.0 + under.off.0 * up, p.1 + under.off.1 * up)).chain([0.25f32, 0.5, 0.75].iter().map(|t| along(p, hip, *t))).find(|p| clear(*p)).unwrap_or(hip);
                }
            }
        }
        pose
    }

    fn gait(&self, w: &Walk, l: &Limb) -> Gait {
        let high = self.ride(w);
        let limb = l.long.max(1.12 * high);
        let stride = (1.3 * (limb.sq() - high.sq().min(0.9 * limb.sq())).sqrt()).max(0.5 * limb);
        Gait { high, limb, stride, cycle: stride / SHARE_OF_STEP_ON_GROUND, wave: if w.limbs.len() > 3 { 0.16 } else { 0.27 } }
    }

    pub fn touches(&self, g: &Ground, seconds: f32) -> Vec<Touch> {
        let Some(w) = self.walk.as_ref().filter(|w| !w.swims) else { return vec![] };
        let mut lands: Vec<(u32, f32, f32, f32)> = vec![];
        for (k, l) in w.limbs.iter().enumerate() {
            let gait = self.gait(w, l);
            for (far, parts) in l.parts.iter().enumerate() {
                if let Some(foot) = parts.last() { lands.push((*foot, gait.cycle, k as f32 * gait.wave + 0.5 * far as f32, 0.5 / w.limbs.len() as f32)); }
            }
        }
        if w.manner == Manner::Ripples {
            let ripple = self.ripple(w);
            for k in 0..BELLY_PARTS_HEARD {
                let j = (2 * k + 1) * w.trunk.len() / (2 * BELLY_PARTS_HEARD);
                lands.push((w.trunk[j], ripple.long / WAVE_OUTRUNS_BODY, 0.25 - j as f32 * self.spacing() / ripple.long, 1.0 / BELLY_PARTS_HEARD as f32));
            }
        }
        let mut touches = vec![];
        for (frame, two) in w.course.moments.windows(2).enumerate().take_while(|(frame, _)| ((frame + 1) as f32) < seconds * FRAMES_PER_SECOND) {
            let went = two[1].walked - two[0].walked;
            if went <= 0.0 || two[0].way != two[1].way { continue; }
            let sec = (frame + 1) as f32 / FRAMES_PER_SECOND;
            let mut landed: Vec<(u32, f32)> = lands.iter().filter(|(_, cycle, shift, _)| (two[1].walked / cycle + shift).floor() > (two[0].walked / cycle + shift).floor()).map(|l| (l.0, l.3)).collect();
            if w.manner == Manner::Rolls {
                let lowest = |sec: f32| { let b = self.stride_at(g, sec + 0.5 / FRAMES_PER_SECOND); w.trunk.iter().copied().max_by(|a, z| b.n[*a as usize].y.total_cmp(&b.n[*z as usize].y)).unwrap_or(0) };
                let now = lowest(sec);
                if now != lowest(sec - 1.0 / FRAMES_PER_SECOND) { landed.push((now, 0.5)); }
            }
            if landed.is_empty() { continue; }
            let drawn = self.stride_at(g, sec + 0.5 / FRAMES_PER_SECOND);
            for (node, carries) in landed {
                let n = &drawn.n[node as usize];
                let reach = (n.r + 2.0).ceil() as i64;
                let meets_ground = n.alive && (-reach..=reach).any(|d| [(0, d), (d, 0)].iter().any(|(dx, dy)| {
                    let (x, y) = (n.x as i64 + dx, n.y as i64 + dy);
                    x > 0 && y > 0 && x < W as i64 && y < H as i64 && g.solid(at(x as usize, y as usize))
                }));
                if meets_ground { touches.push(Touch { sec, node, x: n.x, y: n.y, carries, cells_per_second: went * FRAMES_PER_SECOND, drags: w.manner == Manner::Ripples }); }
            }
        }
        touches
    }

    fn plan(&mut self, g: &Ground, lay: &Lay, rng: &mut Rng, seconds: f32) {
        let mut w = self.walk.take().expect("only what let go sets out");
        let metres = metres_per_cell(g);
        let limb = w.limbs.iter().map(|l| l.long).fold(0.0, f32::max);
        let long = w.trunk.len() as f32 * self.spacing();
        let amble = if w.swims { 0.55 * (long * metres).sqrt() / metres } else if limb > 0.0 { 0.42 * (9.8 * limb * metres).sqrt() / metres } else { 0.10 * long };
        let high = if w.swims { 2.0 * self.s.max(0.6) } else { self.ride(&w) };
        let mut way = w.trail.clone();
        let mut now = Moment { head: way.len() as f32 - 1.0, walked: w.walked, dip: 1.0, ..Default::default() };
        let (mut going, mut wait, mut speed, mut veer) = (!self.dormant() && (w.swims || rng.unit() < 0.6), rng.range(0.5, 3.0), 0.0f32, 0.0);
        let (mut turned_at, mut hemmed_in) = (now.walked - 2.0 * long, false);
        let mut course = Course { starts: vec![way.len() as f32 - 1.0], ..Default::default() };
        let grip = self.grip(w.manner);
        for _ in 0..(seconds * FRAMES_PER_SECOND) as usize + 2 {
            course.moments.push(now);
            if now.turned > 0.0 {
                now.turned += 1.0 / (TURN_SECONDS * FRAMES_PER_SECOND);
                if now.turned >= 1.0 {
                    course.ways.push(way.clone());
                    w.trail = way;
                    w.trail.truncate(now.head as usize + 2);
                    w.turn_round(self.spacing());
                    way = w.trail.clone();
                    course.starts.push(way.len() as f32 - 1.0);
                    now = Moment { way: now.way + 1, head: way.len() as f32 - 1.0, walked: now.walked, dip: 0.0, turned: 0.0 };
                    speed = 0.0;
                }
                continue;
            }
            wait -= 1.0 / FRAMES_PER_SECOND;
            if hemmed_in || self.dormant() { going = false; } else if wait < 0.0 { going = w.swims || !going; wait = if going { rng.range(1.5, 6.0) } else { rng.range(0.8, 3.5) }; veer = 0.05 * rng.range(-1.0, 1.0) / self.s.sqrt(); }
            speed += (if going { amble } else { 0.0 } - speed) * 0.12;
            now.dip += (if going { 0.0 } else { 1.0 } - now.dip) * 0.10;
            let step = speed / FRAMES_PER_SECOND;
            while way.len() as f32 - 1.0 < now.head + step / w.grain + 0.8 * limb / w.grain {
                let last = way[way.len() - 1];
                let next = if w.swims { let mut aim = w.aim; let n = lay.afloat(g, &last, &mut aim, w.grain, high, veer); w.aim = aim; n } else { lay.along(g, &last, w.side, w.grain, high, grip) };
                let Some(next) = next else { break };
                way.push(next);
            }
            let to = (now.head + step / w.grain).min(way.len() as f32 - 1.0);
            now.walked += (to - now.head) * w.grain;
            if going && to - now.head < 0.5 * step / w.grain && speed > 0.3 * amble {
                if now.walked - turned_at > long { now.turned = 1e-3; turned_at = now.walked; } else { hemmed_in = true; }
            }
            now.head = to;
        }
        course.ways.push(way);
        w.course = course;
        self.walk = Some(w);
    }

    pub fn stride_at(&self, g: &Ground, sec: f32) -> Body {
        let mut b = self.clone();
        let Some(w) = &self.walk else { return b };
        let Some(now) = w.course.moments.get(((sec * FRAMES_PER_SECOND) as usize).min(w.course.moments.len().max(1) - 1)) else { b.face_along(); return b };
        let side = if (w.course.ways.len() - 1 - now.way) % 2 == 1 { -w.side } else { w.side };
        b.stand(g, &w.course.ways[now.way], now, side);
        if now.turned > 0.0 && now.way + 1 < w.course.ways.len() {
            let mut turned = self.clone();
            turned.stand(g, &w.course.ways[now.way + 1], &Moment { head: w.course.starts[now.way + 1], dip: 0.0, ..*now }, -side);
            b.swing_toward(g, &turned, now.turned * now.turned * (3.0 - 2.0 * now.turned));
        }
        b
    }

    fn stand(&mut self, g: &Ground, way: &[Spot], now: &Moment, side: f32) {
        let Some(mut w) = self.walk.take() else { return };
        (w.side, w.walked) = (side, now.walked);
        let pose = self.pose_on(g, &w, way, now);
        self.walk = Some(w);
        self.take_pose(&pose);
        self.face_along();
        self.point_up();
    }

    fn swing_toward(&mut self, g: &Ground, turned: &Body, share: f32) {
        for (n, to) in self.n.iter_mut().zip(&turned.n).filter(|(n, _)| n.alive) {
            let on_the_way = (mix(n.x, to.x, share), mix(n.y, to.y, share));
            if clear(g, on_the_way) { (n.x, n.y) = on_the_way; } else if share >= 0.5 { (n.x, n.y) = (to.x, to.y); }
            let up = (mix(n.up.0, to.up.0, share), mix(n.up.1, to.up.1, share));
            let long = up.0.hypot(up.1);
            if long > 1e-3 { n.up = (up.0 / long, up.1 / long); }
        }
        if share >= 0.5 { if let (Some(w), Some(to)) = (&mut self.walk, &turned.walk) { w.side = to.side; } }
        self.face_along();
    }
}

impl Walk {
    pub fn side(&self) -> f32 { self.side }

    #[cfg(test)]
    pub fn turning(&self, frame: usize) -> bool { self.course.moments[frame..frame + 2].iter().any(|m| m.turned > 0.0) }

    #[cfg(test)]
    pub fn turns(&self) -> usize { self.course.ways.len() - 1 }

    fn turn_round(&mut self, gap: f32) {
        let lies = ((self.trunk.len() as f32 * gap / self.grain).ceil() as usize + 1).min(self.trail.len());
        let from = self.trail.len() - lies;
        self.trail.drain(..from);
        self.trail.reverse();
        self.side = -self.side;
        self.turned_at = self.walked;
        self.aim += std::f32::consts::PI;
        if self.swims { for s in &mut self.trail { if s.off.1 > 0.0 { s.off = (-s.off.0, -s.off.1); } } }
    }
}
