use crate::body::{Body, Life};
use crate::ground::{at, Ground, H, W};
use crate::law::Powers;
use crate::net::Foot;
use crate::rng::hash;
use crate::stand::lives_on_light;
use crate::vessel::{beat_in_a_round, beat_that_fits, swing_left, Run, Streams, Through, Tree, Vessel, Web};
use std::collections::BTreeMap;

const GOLDEN_SHARE_OF_A_BEAT: f32 = 0.618_034;
const SHARE_OF_A_BEAT_IN_A_MEAL: f32 = 0.34;
const SHARE_OF_A_BEAT_IN_A_MEAL_IN_FLESH: f32 = 0.5;
const NEVER_EMPTIER_THAN: f32 = 0.08;
const NEVER_EMPTIER_THAN_IN_FLESH: f32 = 0.22;
const MOST_CELLS_ON_WHICH_A_MEAL_BECOMES_ITS_HOSTS: f32 = 26.0;
const FEWEST_CELLS_ON_WHICH_A_MEAL_BECOMES_ITS_HOSTS: f32 = 6.0;
const A_GUEST_IS_LOST_IN_TIMES_ITS_OWN_FLOW: f32 = 2.0;
const WIDTHS_ON_WHICH_A_VEIN_OPENS_TOWARD_ITS_FOOT: f32 = 6.0;
const FULLNESS_OF_A_STEADY_STREAM: f32 = 0.30;
const THINNEST_SEEN_TO_CARRY_CELLS: f32 = 0.22;
const THINNEST_WOOD_SEEN_TO_CARRY_CELLS: f32 = 0.9;
const LIGHT_THAT_FILLS_A_LEAF: f32 = 0.05;
const FOOD_THAT_FILLS_A_MOUTH: f32 = 0.30;
const FOOD_FROM_A_LEAFY_TWIG: f32 = 0.6;
const FOOD_A_FRUIT_WANTS_FOR_ITS_SIZE: f32 = 0.02;
const ROOTS_THAT_MEET_A_CORD_WANT_MORE: f32 = 6.0;
const MOST_ROOTS_OF_ONE_BODY_THAT_MEET_CORDS: usize = 3;
const MOST_ROOTS_OF_THE_WOOD_THAT_MEET_CORDS: usize = 60;
const REACH_OF_THE_WOOD_CELLS: f32 = 18.0;
const REACH_OF_A_FRUIT_CELLS: f32 = 26.0;
const PARTS_OF_A_STALK: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whose { Net(usize), Wood, Body(usize) }

#[derive(Clone, Copy, Debug)]
pub struct Joint { pub whose: Whose, pub node: usize, pub at: (f32, f32), pub kind: usize }

pub struct Living { pub whose: Whose, pub web: Web, pub streams: Streams, crossing: BTreeMap<usize, Crossing>, opens: BTreeMap<usize, f32> }

#[derive(Clone, Copy, Debug)]
struct Beat { through: Through, beat_seconds: f32, lead: f32, swing: f32 }

#[derive(Clone, Copy, Debug)]
struct Crossing { still_the_guests: f32, gave: f32, guest: usize, beat: Beat, runs_ahead: f32, much: f32 }

pub struct Flow { pub living: Vec<Living>, ends: BTreeMap<Key, (usize, usize)> }

pub struct Stretch { pub ends: [(f32, f32); 2], pub seconds: [f32; 2], pub wide: [f32; 2], pub much: f32, pub through: Through, pub meets_midway: bool, pub hue: f32, pub whose: usize, pub widths_along: [f32; 2], pub share: f32, pub swing: f32, pub side_veins_run_late: bool, pub guest_hue: f32, pub still_the_guests: [f32; 2], pub carries: f32, pub opens: [f32; 2], pub mirrored: bool }

type Key = (i32, i32);

fn key(p: (f32, f32)) -> Key { ((p.0 * 8.0).round() as i32, (p.1 * 8.0).round() as i32) }

fn spot(p: (f32, f32)) -> usize { at((p.0.max(1.0) as usize).min(W - 2), (p.1.max(1.0) as usize).min(H - 2)) }

fn seen(p: (f32, f32)) -> bool { p.0 > 1.0 && p.1 > 1.0 && p.0 < W as f32 - 2.0 && p.1 < H as f32 - 2.0 }

fn eats_light(b: &Body) -> bool { b.walk.is_none() && lives_on_light(&b.t) }

fn pace_of_the_world(g: &Ground) -> f32 { 0.55 + 0.55 * g.land.star + 0.35 * g.land.wet }

#[derive(Default)]
struct Laid { web: Web, known: BTreeMap<Key, usize> }

impl Laid {
    fn place(&mut self, p: (f32, f32)) -> usize {
        let web = &mut self.web;
        *self.known.entry(key(p)).or_insert_with(|| web.place(p))
    }

    fn lay(&mut self, a: (f32, f32), b: (f32, f32), wide: f32, through: Through) {
        let (a, b) = (self.place(a), self.place(b));
        self.web.vessels.push(Vessel { a, b, wide, through });
    }

    fn loose_ends(&self) -> Vec<(usize, f32)> {
        self.web.beside().iter().enumerate().filter(|(_, v)| v.len() == 1).map(|(n, v)| (n, self.web.vessels[v[0]].wide)).collect()
    }
}

fn wood(g: &Ground) -> Laid {
    let mut laid = Laid::default();
    for l in &g.limbs { laid.lay(l.a, l.b, l.r, Through::Wood); }
    laid
}

fn root_ends(b: &Body) -> Vec<usize> {
    if b.walk.is_some() { return vec![]; }
    (0..b.n.len()).filter(|n| { let n = &b.n[*n]; n.alive && !n.air && n.link.len() < 2 && seen((n.x, n.y)) }).collect()
}

pub fn join(g: &mut Ground, life: &Life) -> Vec<Joint> {
    let mut feet: Vec<(Whose, usize, Foot)> = vec![];
    for (i, b) in life.bodies.iter().enumerate().filter(|(_, b)| b.alive) {
        for n in root_ends(b) {
            let q = &b.n[n];
            feet.push((Whose::Body(i), n, Foot { at: (q.x, q.y), r: (0.6 * q.r).clamp(0.3, 1.6), reach: 8.0 + 9.0 * b.s.sqrt(), only: None, of: 0, most_of_one: 0, way: q.dir }));
        }
    }
    let wood = wood(g);
    let mut ends: Vec<(usize, f32)> = wood.loose_ends().into_iter().filter(|(n, _)| { let p = wood.web.at[*n]; seen(p) && g.solid(spot(p)) }).collect();
    ends.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let beside = wood.web.beside();
    let outward = |n: usize| { let v = wood.web.vessels[beside[n][0]]; let (p, q) = (wood.web.at[n], wood.web.at[if v.a == n { v.b } else { v.a }]); (p.0 - q.0, p.1 - q.1) };
    for (n, r) in ends { feet.push((Whose::Wood, n, Foot { at: wood.web.at[n], r: (0.5 * r).clamp(0.3, 1.4), reach: REACH_OF_THE_WOOD_CELLS, only: None, of: 0, most_of_one: 0, way: outward(n) })); }
    let most = |w: Whose| if w == Whose::Wood { MOST_ROOTS_OF_THE_WOOD_THAT_MEET_CORDS } else { MOST_ROOTS_OF_ONE_BODY_THAT_MEET_CORDS };
    let index = |w: Whose| if let Whose::Body(i) = w { i } else { usize::MAX };
    let mut net = std::mem::take(&mut g.net);
    let solid = |x: f32, y: f32| g.solid(spot((x, y)));
    let asking: Vec<Foot> = feet.iter().map(|(whose, _, f)| Foot { of: index(*whose), most_of_one: most(*whose), ..*f }).collect();
    let joints = net.grow_toward(solid, g.seed, &asking).into_iter().zip(feet).filter_map(|(kind, (whose, node, foot))| kind.map(|kind| Joint { whose, node, at: foot.at, kind })).collect();
    let stalks: Vec<Foot> = net.fruits.iter().enumerate().map(|(n, f)| Foot { at: f.stalk(g.seed, n, 0.0), r: (1.3 * f.thin(&net.kinds[f.kind].form)).clamp(0.3, 3.4), reach: REACH_OF_A_FRUIT_CELLS, only: Some(f.kind), of: n, most_of_one: 1, way: { let (p, q) = (f.stalk(g.seed, n, 0.0), f.stalk(g.seed, n, 0.1)); (p.0 - q.0, p.1 - q.1) } }).collect();
    net.grow_toward(solid, g.seed ^ 1, &stalks);
    g.net = net;
    joints
}

fn body_web(b: &Body, met: &[&Joint]) -> Web {
    let mut web = Web { at: b.n.iter().map(|n| (n.x, n.y)).collect(), gives: vec![0.0; b.n.len()], vessels: vec![], pace: 0.6 + 0.8 * b.pace_of_life() };
    let green = eats_light(b);
    for (i, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive) {
        for c in n.link.iter().filter(|c| **c as usize > i && b.n[**c as usize].alive) { web.vessels.push(Vessel { a: i, b: *c as usize, wide: 0.5 * (n.r + b.n[*c as usize].r), through: Through::Flesh }); }
        let makes = n.s.sq() * ((n.light / LIGHT_THAT_FILLS_A_LEAF).min(1.5) + if green { 0.0 } else { (n.dead / FOOD_THAT_FILLS_A_MOUTH).min(1.5) });
        let wants = if green { !n.air } else { n.link.len() < 2 && makes < 0.1 * n.s.sq() };
        web.gives[i] = if wants { -n.s.sq().max(0.05) } else { makes };
    }
    for j in met { web.gives[j.node] = if green { ROOTS_THAT_MEET_A_CORD_WANT_MORE * web.gives[j.node] } else { web.gives[j.node].abs() + 0.5 * b.s.sq() }; }
    web
}

impl Beat {
    fn fullness(&self, seconds: f32, sec: f32) -> f32 {
        FULLNESS_OF_A_STEADY_STREAM * (1.0 - self.swing) + self.swing * Flow::fullness_of(self.through, self.beat_seconds, self.lead, seconds, sec)
    }
}

fn mix(a: f32, b: f32, u: f32) -> f32 { a + (b - a) * u }

fn share_seen(r: &Run, t: &Tree) -> f32 { (r.carries / t.made).min(1.0).powf(0.35) }

impl Living {
    fn laid(whose: Whose, web: Web) -> Self { Living { whose, streams: web.flow(), web, crossing: BTreeMap::new(), opens: BTreeMap::new() } }

    fn much(v: &Vessel, share: f32) -> f32 {
        (0.70 + 0.90 * share) * match v.through { Through::Ground => (v.wide / 1.4).sqrt().min(1.0), Through::Stalk => 1.0, Through::Wood => 0.9, Through::Flesh => 1.0 }
    }

    fn beat_in(&self, t: &Tree, r: &Run) -> Beat {
        let v = self.web.vessels[r.vessel];
        let (p, q) = (self.web.at[v.a], self.web.at[v.b]);
        let swing = swing_left((p.0 - q.0).hypot(p.1 - q.1) / (r.seconds[0] - r.seconds[1]).abs().max(1e-3) * t.beat_seconds);
        Beat { through: v.through, beat_seconds: t.beat_seconds, lead: t.lead, swing }
    }

    fn within(&self, beside: &[Vec<usize>], from: usize, reach: f32, onward: impl Fn(usize, usize) -> bool) -> BTreeMap<usize, f32> {
        let mut far = BTreeMap::from([(from, 0.0f32)]);
        let mut next = vec![from];
        while let Some(n) = next.pop() {
            for v in &beside[n] {
                let v = self.web.vessels[*v];
                let to = if v.a == n { v.b } else { v.a };
                let (p, q) = (self.web.at[n], self.web.at[to]);
                let there = far[&n] + (p.0 - q.0).hypot(p.1 - q.1);
                if there < reach && onward(n, to) && far.get(&to).is_none_or(|f| there < *f) { far.insert(to, there); next.push(to); }
            }
        }
        far
    }
}

impl Flow {
    pub fn of(g: &Ground, life: &Life, joints: &[Joint]) -> Self { Self::in_a_round(g, life, joints, 0.0) }

    pub fn in_a_round(g: &Ground, life: &Life, joints: &[Joint], round_seconds: f32) -> Self {
        let mut living = vec![];
        let mut meets: BTreeMap<usize, Vec<&Joint>> = BTreeMap::new();
        for j in joints { if let Whose::Body(i) = j.whose { meets.entry(i).or_default().push(j); } }
        for (i, b) in life.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.count > 2) {
            let web = body_web(b, meets.get(&i).map_or(&[], |m| m));
            living.push(Living::laid(Whose::Body(i), web));
        }
        let mut trunk = wood(g);
        trunk.web.pace = pace_of_the_world(g);
        for (n, wide) in trunk.loose_ends() { trunk.web.gives[n] = -wide.sq(); }
        for f in &g.small.foliage { for t in &f.twigs { if let Some(n) = trunk.known.get(&key((t.x, t.y))) { trunk.web.gives[*n] = FOOD_FROM_A_LEAFY_TWIG * (0.3 + 0.7 * g.light[spot((t.x, t.y))]); } } }
        for j in joints.iter().filter(|j| j.whose == Whose::Wood) { trunk.web.gives[j.node] *= ROOTS_THAT_MEET_A_CORD_WANT_MORE; }
        living.push(Living::laid(Whose::Wood, trunk.web));
        let guests = living.len();
        for kind in 0..g.net.kinds.len() { living.push(Self::net(g, kind, joints, &living[..guests])); }
        let mut flow = Flow { living, ends: BTreeMap::new() };
        flow.keep_time(g.seed, joints, guests, round_seconds);
        flow.cross_over(joints);
        if let Some(w) = flow.living.iter().position(|l| l.whose == Whose::Wood) { for n in 0..flow.living[w].web.at.len() { flow.ends.insert(key(flow.living[w].web.at[n]), (w, n)); } }
        flow
    }

    fn net(g: &Ground, kind: usize, joints: &[Joint], guests: &[Living]) -> Living {
        let mut laid = Laid::default();
        laid.web.pace = pace_of_the_world(g);
        for t in g.net.threads.iter().filter(|t| t.kind == kind) { laid.lay(t.a, t.b, t.r, Through::Ground); }
        for (n, wide) in laid.loose_ends() { laid.web.gives[n] = wide.sq() * (0.6 + g.dead_cap[spot(laid.web.at[n])].min(1.5)); }
        for (n, f) in g.net.fruits.iter().enumerate().filter(|(_, f)| f.kind == kind) {
            let on = |k: usize| f.stalk(g.seed, n, k as f32 / PARTS_OF_A_STALK as f32);
            for k in 0..PARTS_OF_A_STALK { laid.lay(on(k), on(k + 1), f.thin(&g.net.kinds[kind].form), Through::Stalk); }
            let (foot, head) = (laid.place(on(0)), laid.place(on(PARTS_OF_A_STALK)));
            laid.web.gives[foot] = 0.0;
            laid.web.gives[head] = -FOOD_A_FRUIT_WANTS_FOR_ITS_SIZE * f.size.sq();
        }
        for j in joints.iter().filter(|j| j.kind == kind) {
            let Some(guest) = guests.iter().find(|l| l.whose == j.whose) else { continue };
            let here = laid.place(j.at);
            laid.web.gives[here] = guest.streams.taken[j.node] - guest.web.gives[j.node].max(0.0);
        }
        Living::laid(Whose::Net(kind), laid.web)
    }

    fn keep_time(&mut self, seed: u64, joints: &[Joint], guests: usize, round_seconds: f32) {
        let first = hash(seed ^ 0xF10, 0, 0);
        for (n, t) in self.living.iter_mut().rev().flat_map(|l| &mut l.streams.trees).filter(|t| t.made > 0.0).enumerate() {
            t.lead = (first + n as f32 * GOLDEN_SHARE_OF_A_BEAT).fract();
            t.beat_seconds = beat_in_a_round(t.beat_seconds, round_seconds);
        }
        let (bodies, nets) = self.living.split_at_mut(guests);
        let mut strongest: BTreeMap<(usize, usize), (f32, &Joint)> = BTreeMap::new();
        for j in joints {
            let Some(who) = bodies.iter().position(|l| l.whose == j.whose) else { continue };
            let tree = bodies[who].streams.tree_of[j.node];
            if tree == usize::MAX { continue; }
            let much = bodies[who].web.gives[j.node].abs();
            let best = strongest.entry((who, tree)).or_insert((much, j));
            if much > best.0 { *best = (much, j); }
        }
        for ((who, tree), (_, j)) in strongest {
            let host = &nets[j.kind];
            let Some(n) = host.web.at.iter().position(|p| key(*p) == key(j.at)) else { continue };
            let theirs = &host.streams.trees[host.streams.tree_of[n]];
            let passes = host.streams.seconds[n] - theirs.lead * theirs.beat_seconds;
            let at_the_joint = bodies[who].streams.seconds[j.node];
            let own = &mut bodies[who].streams.trees[tree];
            own.beat_seconds = beat_that_fits(own.beat_seconds, theirs.beat_seconds, round_seconds);
            own.lead = (at_the_joint - passes) / own.beat_seconds;
        }
    }

    fn cross_over(&mut self, joints: &[Joint]) {
        let beside: Vec<Vec<Vec<usize>>> = self.living.iter().map(|l| l.web.beside()).collect();
        for j in joints {
            let (Some(guest), Some(host)) = (self.living.iter().position(|l| l.whose == j.whose), self.living.iter().position(|l| l.whose == Whose::Net(j.kind))) else { continue };
            let Some(here) = self.living[host].web.at.iter().position(|p| key(*p) == key(j.at)) else { continue };
            let own = &self.living[guest];
            let Some(tree) = own.streams.trees.get(own.streams.tree_of[j.node]) else { continue };
            let Some(run) = tree.runs.iter().find(|r| !r.meets_midway && { let v = own.web.vessels[r.vessel]; v.a == j.node || v.b == j.node }) else { continue };
            let vessel = own.web.vessels[run.vessel];
            let (beat, much) = (own.beat_in(tree, run), Living::much(&vessel, share_seen(run, tree)));
            let opens = own.within(&beside[guest], j.node, WIDTHS_ON_WHICH_A_VEIN_OPENS_TOWARD_ITS_FOOT * vessel.wide.max(1.0), |_, _| true);
            let net = &self.living[host];
            let (gives, seconds) = (net.web.gives[here] >= 0.0, &net.streams.seconds);
            let runs_ahead = own.streams.seconds[j.node] - seconds[here];
            let gave = if gives { net.web.gives[here] } else { net.streams.taken[here] };
            let on = net.within(&beside[host], here, MOST_CELLS_ON_WHICH_A_MEAL_BECOMES_ITS_HOSTS, |a, b| (seconds[b] > seconds[a]) == gives);
            let lost_at = net.streams.trees.get(net.streams.tree_of[here]).map_or(f32::MAX, |t| t.runs.iter().filter(|r| r.carries > A_GUEST_IS_LOST_IN_TIMES_ITS_OWN_FLOW * gave).flat_map(|r| { let v = net.web.vessels[r.vessel]; [v.a, v.b] }).filter_map(|n| on.get(&n).copied()).fold(f32::MAX, f32::min));
            let becomes_the_hosts_on = lost_at.clamp(FEWEST_CELLS_ON_WHICH_A_MEAL_BECOMES_ITS_HOSTS, MOST_CELLS_ON_WHICH_A_MEAL_BECOMES_ITS_HOSTS);
            let reach = WIDTHS_ON_WHICH_A_VEIN_OPENS_TOWARD_ITS_FOOT * vessel.wide.max(1.0);
            for (n, far) in opens { let o = self.living[guest].opens.entry(n).or_insert(0.0); *o = o.max(1.0 - far / reach); }
            for (n, far) in on {
                let still_the_guests = (1.0 - far / becomes_the_hosts_on).max(0.0);
                let c = Crossing { still_the_guests, gave, guest, beat, runs_ahead, much };
                let held = self.living[host].crossing.entry(n).or_insert(c);
                if still_the_guests > held.still_the_guests { *held = c; }
            }
        }
    }

    fn fullness_of(through: Through, beat_seconds: f32, lead: f32, seconds: f32, sec: f32) -> f32 {
        let share = if through == Through::Flesh { SHARE_OF_A_BEAT_IN_A_MEAL_IN_FLESH } else { SHARE_OF_A_BEAT_IN_A_MEAL };
        let through_the_beat = ((sec - seconds) / beat_seconds + lead + 0.5).rem_euclid(1.0) - 0.5;
        let off = (through_the_beat / (0.5 * share)).clamp(-1.0, 1.0);
        let least = if through == Through::Flesh { NEVER_EMPTIER_THAN_IN_FLESH } else { NEVER_EMPTIER_THAN };
        least + (1.0 - least) * (1.0 - off * off)
    }

    pub fn stretches(&self, g: &Ground, life: &Life, sec: f32, mut paint: impl FnMut(&Stretch, &dyn Fn(f32) -> f32)) {
        for (whose, l) in self.living.iter().enumerate() {
            let side_veins_run_late = !matches!(l.whose, Whose::Body(i) if eats_light(&life.bodies[i]));
            let place = |n: usize| if let Whose::Body(i) = l.whose { let q = &life.bodies[i].n[n]; (q.x, q.y) } else { l.web.at[n] };
            let wide_at = |n: usize, v: &Vessel| if let Whose::Body(i) = l.whose { life.bodies[i].n[n].r } else { v.wide };
            let mirrored = |n: usize| matches!(l.whose, Whose::Body(i) if life.bodies[i].n[n].rest().mirrored);
            let hue_of = |whose: Whose| match whose { Whose::Net(k) => g.net.kinds[k].form.hue, Whose::Body(i) => life.bodies[i].t.form.hue, Whose::Wood => g.small.foliage.first().map_or(0.3, |f| f.leaf.hue) };
            let hue = hue_of(l.whose);
            for t in &l.streams.trees { for r in &t.runs {
                let v = l.web.vessels[r.vessel];
                if v.wide < if v.through == Through::Wood { THINNEST_WOOD_SEEN_TO_CARRY_CELLS } else { THINNEST_SEEN_TO_CARRY_CELLS } { continue; }
                let share = share_seen(r, t);
                let (mut ends, mut wide, mut seconds, mut widths_along, mut nodes) = ([place(v.a), place(v.b)], [wide_at(v.a, &v), wide_at(v.b, &v)], r.seconds, [v.a, v.b].map(|n| l.streams.widths_along[n]), [v.a, v.b]);
                if seconds[0] > seconds[1] { ends.swap(0, 1); wide.swap(0, 1); seconds.swap(0, 1); widths_along.swap(0, 1); nodes.swap(0, 1); }
                let own = l.beat_in(t, r);
                let crossing = nodes.map(|n| l.crossing.get(&n));
                let guest = crossing.into_iter().flatten().max_by(|a, b| a.still_the_guests.total_cmp(&b.still_the_guests)).copied();
                let still_the_guests = crossing.map(|c| c.map_or(0.0, |c| c.still_the_guests * (c.gave / r.carries.max(1e-6)).min(1.0)));
                let much = Living::much(&v, share);
                let (much, swing) = guest.map_or((much, own.swing), |c| { let u = 0.5 * (still_the_guests[0] + still_the_guests[1]); (mix(much, c.much, u), mix(own.swing, c.beat.swing, u)) });
                let full = |at: f32| {
                    let Some(c) = guest else { return own.fullness(at, sec) };
                    let along = ((at - seconds[0]) / (seconds[1] - seconds[0]).max(1e-4)).clamp(0.0, 1.0);
                    mix(own.fullness(at, sec), c.beat.fullness(at + c.runs_ahead, sec), mix(still_the_guests[0], still_the_guests[1], along))
                };
                let guest_hue = guest.map_or(hue, |c| hue_of(self.living[c.guest].whose));
                let opens = nodes.map(|n| l.opens.get(&n).copied().unwrap_or(0.0));
                paint(&Stretch { ends, seconds, wide, much, through: v.through, meets_midway: r.meets_midway, hue, whose, widths_along, share, swing, side_veins_run_late, guest_hue, still_the_guests, carries: r.carries, opens, mirrored: mirrored(v.a.min(v.b)) }, &full);
            } }
        }
    }

    pub fn dry_in(&self, body: usize, node: usize) -> f32 { self.living.iter().find(|l| l.whose == Whose::Body(body)).map_or(0.5, |l| l.streams.dry[node]) }

    pub fn dry_at(&self, p: (f32, f32)) -> f32 { self.ends.get(&key(p)).map_or(0.5, |(l, n)| self.living[*l].streams.dry[*n]) }

    pub fn tell(&self) -> String {
        let trees = |of: fn(&Whose) -> bool| -> String {
            let mut beats: Vec<f32> = vec![];
            let mut speeds: Vec<f32> = vec![];
            for l in self.living.iter().filter(|l| of(&l.whose)) { for t in l.streams.trees.iter().filter(|t| t.runs.len() > 3) {
                beats.push(t.beat_seconds);
                for r in t.runs.iter().filter(|r| !r.meets_midway && l.web.vessels[r.vessel].wide > THINNEST_SEEN_TO_CARRY_CELLS) {
                    let v = l.web.vessels[r.vessel];
                    let (p, q) = (l.web.at[v.a], l.web.at[v.b]);
                    speeds.push((p.0 - q.0).hypot(p.1 - q.1) / (r.seconds[0] - r.seconds[1]).abs().max(1e-3));
                }
            } }
            let at = |v: &mut Vec<f32>, f: f32| { v.sort_by(f32::total_cmp); v.get((v.len().saturating_sub(1) as f32 * f) as usize).copied().unwrap_or(0.0) };
            format!("{} trees, beat {:.2} / {:.2} / {:.2} s, {:.1} / {:.1} / {:.1} cells a second", beats.len(), at(&mut beats, 0.05), at(&mut beats, 0.5), at(&mut beats, 0.95), at(&mut speeds, 0.05), at(&mut speeds, 0.5), at(&mut speeds, 0.95))
        };
        format!("flow: nets {}; wood {}; bodies {}", trees(|w| matches!(w, Whose::Net(_))), trees(|w| *w == Whose::Wood), trees(|w| matches!(w, Whose::Body(_))))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{land::Land, law::Rates};

    pub const SEEDS_KEPT_WHOLE: std::ops::RangeInclusive<u64> = 1..=8;

    pub type Joined = (Ground, Life, Vec<Joint>, Flow);

    static WORLDS: crate::tests::GrownOnce<Joined> = crate::tests::GrownOnce::new();

    pub fn world(seed: u64) -> &'static Joined { WORLDS.world(seed, || grow(seed)) }

    pub fn grow(seed: u64) -> Joined {
        let r = Rates::default();
        let mut g = Ground::make(seed, &r, Land::born(seed), crate::root::tests::overgrown(seed));
        let mut life = Life::seed(&g, seed, 160);
        for _ in 0..40 { life.step(&mut g, &r, seed); }
        let joints = join(&mut g, &life);
        let flow = Flow::of(&g, &life, &joints);
        (g, life, joints, flow)
    }

    #[cfg(feature = "default_look")]
    pub fn runs_drawn_forwards_and_backwards(flow: &Flow, body: usize) -> [usize; 2] {
        let runs = || flow.living.iter().filter(|l| l.whose == Whose::Body(body)).flat_map(|l| l.streams.trees.iter().flat_map(|t| &t.runs).filter(|r| l.web.vessels[r.vessel].wide >= THINNEST_SEEN_TO_CARRY_CELLS));
        [runs().filter(|r| r.seconds[0] <= r.seconds[1]).count(), runs().filter(|r| r.seconds[0] > r.seconds[1]).count()]
    }

    fn fullness_at(flow: &Flow, l: usize, n: usize, sec: f32) -> f32 {
        let s = &flow.living[l].streams;
        let t = &s.trees[s.tree_of[n]];
        Flow::fullness_of(Through::Ground, t.beat_seconds, t.lead, s.seconds[n], sec)
    }

    fn beats_at_all(flow: &Flow, l: usize, n: usize) -> bool { let s = &flow.living[l].streams; s.trees.get(s.tree_of[n]).is_some_and(|t| t.made > 0.0 && !t.runs.is_empty()) }

    #[test]
    fn every_beat_of_a_tree_stands_where_it_stood_when_the_round_starts_over() {
        let mut beating = 0;
        for (seed, (g, life, joints, _)) in crate::tests::in_many_worlds(4, world) { for round in [8.0f32, 16.0] {
            let flow = Flow::in_a_round(g, life, joints, round);
            for t in flow.living.iter().flat_map(|l| &l.streams.trees).filter(|t| t.made > 0.0 && !t.runs.is_empty()) {
                let beats = round / t.beat_seconds;
                assert!(beats > 0.5 && (beats - beats.round()).abs() < 1e-3 * beats, "world {seed}: {beats} beats in {round} s");
                beating += 1;
            }
        } }
        assert!(beating > 40, "{beating} trees that beat");
    }

    #[test]
    fn a_meal_leaves_the_body_as_it_enters_the_network() {
        let mut met = 0;
        for (_, (_, _, joints, flow)) in crate::tests::in_many_worlds(4, world) {
            let mut first = std::collections::BTreeSet::new();
            for j in joints.iter().filter(|j| matches!(j.whose, Whose::Body(_))) {
                let whose = if let Whose::Body(i) = j.whose { i } else { 0 };
                if joints.iter().filter(|o| o.whose == j.whose).count() > 1 || !first.insert(whose) { continue; }
                let Some(body) = flow.living.iter().position(|l| l.whose == j.whose) else { continue };
                let net = flow.living.iter().position(|l| l.whose == Whose::Net(j.kind)).expect("its net");
                let n = flow.living[net].web.at.iter().position(|p| key(*p) == key(j.at)).expect("the joint in the net");
                if !beats_at_all(flow, body, j.node) || !beats_at_all(flow, net, n) { continue; }
                let beat = |l: usize, n: usize| { let s = &flow.living[l].streams; s.trees[s.tree_of[n]].beat_seconds };
                let (own, theirs) = (beat(body, j.node), beat(net, n));
                let slow = if own > theirs { body } else { net };
                let at = if slow == body { j.node } else { n };
                let top = (0..2000).map(|k| k as f32 / 2000.0 * own.max(theirs)).max_by(|a, b| fullness_at(flow, slow, at, *a).total_cmp(&fullness_at(flow, slow, at, *b))).expect("a time");
                let other = if slow == body { fullness_at(flow, net, n, top) } else { fullness_at(flow, body, j.node, top) };
                assert!(other > 0.9, "own {own} theirs {theirs}: {other}");
                met += 1;
            }
        }
        assert!(met > 5, "{met} bodies with one root in a network");
    }

    #[test]
    fn a_meal_crosses_the_foot_as_one_pulse_and_then_becomes_the_nets() {
        let mut crossed = 0;
        for (_, (g, life, joints, flow)) in crate::tests::in_many_worlds(4, world) {
            for sec in [0.0, 0.7, 1.9, 3.3] {
                let mut at_the_foot: BTreeMap<Key, Vec<(bool, f32, f32)>> = BTreeMap::new();
                let feet: std::collections::BTreeSet<Key> = joints.iter().filter(|j| matches!(j.whose, Whose::Body(_))).map(|j| key(j.at)).collect();
                flow.stretches(g, life, sec, |s, full| if !s.meets_midway && matches!(s.through, Through::Flesh | Through::Ground) {
                    for k in 0..2 {
                        let foot = key(s.ends[k]);
                        if !feet.contains(&foot) || (s.through == Through::Ground && s.still_the_guests[k] < 1.0) || (s.through == Through::Flesh && s.opens[k] < 1.0) { continue; }
                        at_the_foot.entry(foot).or_default().push((s.through == Through::Flesh, full(s.seconds[k]), s.guest_hue));
                    }
                });
                for met in at_the_foot.values() {
                    let (Some(body), Some(cord)) = (met.iter().find(|m| m.0), met.iter().find(|m| !m.0)) else { continue };
                    if met.len() != 2 { continue; }
                    assert!((body.1 - cord.1).abs() < 0.02 && body.2 == cord.2, "{body:?} {cord:?}");
                    crossed += 1;
                }
            }
            for l in flow.living.iter().filter(|l| matches!(l.whose, Whose::Net(_))) { assert!(l.crossing.values().all(|c| (0.0..=1.0).contains(&c.still_the_guests))); }
        }
        assert!(crossed > 20, "{crossed}");
    }

    struct Tinted { drawn: f32, without_the_share: f32, share: f32, found_by_its_ends: Vec<f32>, carries: f32 }

    fn tinted(seed: u64) -> Vec<Tinted> {
        let (g, life, _, flow) = world(seed);
        let mut all = vec![];
        flow.stretches(g, life, 0.0, |s, _| if s.through == Through::Ground {
            let (l, near) = (&flow.living[s.whose], [key(s.ends[0]), key(s.ends[1])]);
            let here: Vec<&Crossing> = l.crossing.iter().filter(|(n, _)| near.contains(&key(l.web.at[**n]))).map(|c| c.1).collect();
            if here.is_empty() { return; }
            let most = |of: fn(&Crossing) -> f32| here.iter().map(|c| of(c)).fold(0.0, f32::max);
            let ends = |r: &Run| { let v = l.web.vessels[r.vessel]; [key(l.web.at[v.a]), key(l.web.at[v.b])] };
            let found_by_its_ends = l.streams.trees.iter().flat_map(|t| &t.runs).filter(|r| ends(r) == near || ends(r) == [near[1], near[0]]).map(|r| r.carries).collect();
            all.push(Tinted { drawn: s.still_the_guests[0].max(s.still_the_guests[1]), without_the_share: most(|c| c.still_the_guests), share: (most(|c| c.gave) / s.carries.max(1e-6)).min(1.0), found_by_its_ends, carries: s.carries });
        });
        all
    }

    #[test]
    fn a_guest_colours_a_cord_by_no_more_than_its_share_of_the_flow() {
        let worlds = crate::tests::in_many_worlds(8, tinted);
        let all: Vec<(u64, &Tinted)> = worlds.iter().flat_map(|(seed, w)| w.iter().map(move |t| (*seed, t))).collect();
        for (seed, t) in all.iter().filter(|(_, t)| t.found_by_its_ends.len() > 1 && t.drawn > 0.3) { println!("world {seed}: {} cords share both ends, they carry {:?}; this one carries {}, share {}, drawn {}", t.found_by_its_ends.len(), t.found_by_its_ends, t.carries, t.share, t.drawn); }
        let too_much = |tint: fn(&Tinted) -> f32| all.iter().filter(|(_, t)| tint(t) > t.share + 1e-4).count();
        assert_eq!(too_much(|t| t.drawn), 0);
        assert!(too_much(|t| t.without_the_share) > 20, "a rule that ignores the share goes unnoticed");
        assert!(all.iter().filter(|(_, t)| t.share < 0.5).count() > 20);
    }

    #[test]
    fn no_two_networks_of_a_world_start_their_beats_together() {
        let (_, _, _, flow) = world(3);
        let leads: Vec<f32> = flow.living.iter().filter(|l| matches!(l.whose, Whose::Net(_))).flat_map(|l| l.streams.trees.iter().filter(|t| t.runs.len() > 3).map(|t| t.lead)).collect();
        assert!(leads.len() > 2 && leads.iter().enumerate().all(|(n, a)| leads[..n].iter().all(|b| (a - b).abs() > 0.01)), "{leads:?}");
    }

    #[test]
    fn trees_of_one_world_do_not_all_beat_alike() {
        let (_, _, _, flow) = world(3);
        let tenths: std::collections::BTreeSet<u32> = flow.living.iter().flat_map(|l| &l.streams.trees).filter(|t| t.runs.len() > 3).map(|t| (t.beat_seconds * 10.0) as u32).collect();
        assert!(tenths.len() >= 8 && tenths.last() >= tenths.first().map(|b| b * 8).as_ref(), "{tenths:?}");
    }

    #[test]
    fn most_fruits_stand_on_a_cord_of_their_own_network() {
        let (g, _, _, flow) = world(3);
        let fed = |n: usize| { let f = &g.net.fruits[n]; let l = flow.living.iter().find(|l| l.whose == Whose::Net(f.kind)).expect("its net"); let foot = l.web.at.iter().position(|p| key(*p) == key(f.stalk(g.seed, n, 0.0))).expect("its foot"); l.streams.trees[l.streams.tree_of[foot]].runs.len() > PARTS_OF_A_STALK };
        let many = (0..g.net.fruits.len()).filter(|n| fed(*n)).count();
        assert!(many * 10 >= 8 * g.net.fruits.len(), "{many} of {}", g.net.fruits.len());
    }
}
