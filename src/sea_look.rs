use crate::follow::Way;
use crate::draw::{around, dot, lerp, mean, mul, pigment, shine, C, S};
use crate::ground::{at, Cell, Ground, H, W};
use crate::law::Powers;
use crate::rng::{hash, noise};
use crate::sea::{round_of, End, FarSide, Hold, Holder, Pose, Sea, Sway};
use crate::shoal::{Far, Line, One, Shoals, Swimmer};
use std::f32::consts::TAU;

const THINNEST_CELLS: f32 = 0.15;
const LEAST_STEP_OF_LIGHTNESS_FROM_THE_WATER: f32 = 32.0;
const STEP_LOST_IN_THE_FARTHEST_WATER: f32 = 0.78;
const SHADED_SIDE_KEEPS_OF_THAT_STEP: f32 = 0.55;
const TIP_KEEPS_OF_THAT_STEP: f32 = 0.7;
const TINTED_BY_ALL_THE_WATER_BETWEEN: f32 = 1.1;
const WATER_BRIGHT_ENOUGH_TO_STAND_DARK_AGAINST: f32 = 135.0;
const LIVELINESS: f32 = 1.35;
const HAZE_NEAR: f32 = 0.10;
const HAZE_FARTHER_BACK: f32 = 0.30;
const SHELL: C = [214.0, 206.0, 186.0];
const PALE_SKIN: C = [218.0, 198.0, 196.0];
const DEPTH_BENT_LIGHT_REACHES_CELLS: f32 = 42.0;
const DEPTH_A_FAR_SLOPE_IS_LOST_IN_CELLS: f32 = 34.0;

pub struct Under<'a> { pub sea: &'a Sea, pub shoals: &'a Shoals, pub moment: Sway<'a> }

struct Lit<'a> { g: &'a Ground, sea: &'a Sea, glow: &'a [f32], sun: &'a [f32], sec: f32, round: f32, calm: &'a CalmWater }

impl Lit<'_> {
    fn ink(&self, c: C, x: f32, y: f32, facing_up: f32) -> C {
        let q = around(x.clamp(1.0, W as f32 - 2.0), y.clamp(1.0, H as f32 - 2.0));
        let (sky, sun) = (mean(self.glow, &q), mean(self.sun, &q));
        shine(self.g, c, (0.50 + 0.66 * sky) * (0.90 + 0.30 * facing_up), (0.17 + 0.20 * sky + 0.55 * sun) * (0.55 + 0.60 * facing_up.max(0.0)) * self.bent(x, y))
    }

    fn dark(&self, x: f32, y: f32) -> f32 { 1.0 - (mean(self.glow, &around(x.clamp(1.0, W as f32 - 2.0), y.clamp(1.0, H as f32 - 2.0))) * self.g.day.sky[1]).clamp(0.0, 1.0) }

    fn with_own_light(&self, c: C, (x, y): (f32, f32), facing_up: f32, much: f32) -> C { let l = self.ink(c, x, y, facing_up); [0, 1, 2].map(|k| l[k] + much * c[k]) }

    fn bent(&self, x: f32, y: f32) -> f32 {
        let i = at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1));
        let shallow = (-self.sea.deep[i] / DEPTH_BENT_LIGHT_REACHES_CELLS).exp();
        let drift = (TAU * self.sec / crate::wind::ROUND_SECONDS).sin();
        let net = 1.0 - ((noise(self.g.seed ^ 98, (x + 1.6 * drift) / 4.2, y / 3.0) - 0.5).abs() * 9.0).min(1.0);
        0.85 + 0.9 * shallow * net
    }
}

fn in_water(o: &mut [C], g: &Ground, x: f32, y: f32, r: f32, paint: impl Fn(f32, f32, C) -> Option<C>) {
    if x + r < 0.0 || y + r < 0.0 || x - r > W as f32 || y - r > H as f32 { return; }
    dot(o, x, y, r, |a, b, c| if g.cell[at((a as usize).min(W - 1), (b as usize).min(H - 1))] == Cell::Water { paint(a, b, c) } else { None });
}

fn along_a_limb(o: &mut [C], g: &Ground, a: (f32, f32), b: (f32, f32), r: f32, paint: impl Fn(f32, f32, C) -> Option<C>) {
    let s = S as f32;
    let (wide, high) = (W * S, H * S);
    let last = |v: f32, most: usize| (v * s).max(0.0).min(most as f32) as usize;
    if a.0.max(b.0) + r < 0.0 || a.1.max(b.1) + r < 0.0 { return; }
    for py in last(a.1.min(b.1) - r, high)..(last(a.1.max(b.1) + r, high) + 1).min(high) {
        let y = (py as f32 + 0.5) / s;
        let (from, to) = if (b.1 - a.1).abs() < 1e-4 { (0.0, 1.0) } else {
            let (u, v) = ((y - r - a.1) / (b.1 - a.1), (y + r - a.1) / (b.1 - a.1));
            (u.min(v).clamp(0.0, 1.0), u.max(v).clamp(0.0, 1.0))
        };
        let (p, q) = (a.0 + from * (b.0 - a.0), a.0 + to * (b.0 - a.0));
        if p.max(q) + r < 0.0 { continue; }
        for px in last(p.min(q) - r, wide)..(last(p.max(q) + r, wide) + 1).min(wide) {
            let n = py * wide + px;
            if g.cell[at(px / S, py / S)] != Cell::Water { continue; }
            if let Some(c) = paint((px as f32 + 0.5) / s, y, o[n]) { o[n] = c; }
        }
    }
}

fn limb(o: &mut [C], g: &Ground, a: (f32, f32), b: (f32, f32), (ra, rb): (f32, f32), haze: f32, paint: impl Fn(f32, f32, f32) -> C) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy);
    along_a_limb(o, g, a, b, ra.max(rb) + 0.2, |x, y, c| {
        let u = (((x - a.0) * dx + (y - a.1) * dy) / (long * long).max(1e-4)).clamp(0.0, 1.0);
        let r = ra + (rb - ra) * u;
        let (ox, oy) = (x - a.0 - dx * u, y - a.1 - dy * u);
        let cover = ((r - ox.hypot(oy)) * 5.0 + 0.5).clamp(0.0, 1.0);
        (cover > 0.0).then(|| lerp(c, lerp(paint(-(0.5 * ox + 0.72 * oy) / r, x, y), c, haze), cover))
    });
}

fn blade(o: &mut [C], g: &Ground, (x0, y0): (f32, f32), turn: f32, (long, wide): (f32, f32), cut: f32, haze: f32, paint: impl Fn(f32, f32) -> C) {
    let (dx, dy) = (turn.cos(), turn.sin());
    in_water(o, g, x0 + 0.5 * long * dx, y0 + 0.5 * long * dy, 0.5 * long + 0.5 * wide + 0.3, |x, y, c| {
        let (u, v) = (((x - x0) * dx + (y - y0) * dy) / long, ((y - y0) * dx - (x - x0) * dy) / (0.5 * wide).max(0.12));
        if !(0.0..=1.0).contains(&u) { return None; }
        let edge = 1.9 * (u * (1.0 - u)).sqrt() * (1.15 - 0.45 * u) * (1.0 - 0.5 * cut * (0.5 + 0.5 * (u * 34.0).sin()));
        let cover = ((edge - v.abs()) * 0.5 * wide * 5.0 + 0.4).clamp(0.0, 1.0);
        (cover > 0.0).then(|| lerp(c, lerp(paint(u, v), c, haze), cover))
    });
}

fn vivid(c: C) -> C { let grey = (c[0] + c[1] + c[2]) / 3.0; c.map(|v| (grey + (v - grey) * LIVELINESS).clamp(12.0, 245.0)) }

fn light_of(c: C) -> f32 { 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2] }

struct CalmWater { blocks: Vec<(C, f32)>, anywhere: C }

impl CalmWater {
    const BLOCK_CELLS: usize = 12;
    const BLOCKS_ACROSS: usize = W.div_ceil(Self::BLOCK_CELLS);
    const BLOCKS_DOWN: usize = H.div_ceil(Self::BLOCK_CELLS);

    fn of(o: &[C], g: &Ground) -> Self {
        let mut blocks = vec![([0.0f32; 3], 0.0f32); Self::BLOCKS_ACROSS * Self::BLOCKS_DOWN];
        for y in 0..H { for x in 0..W {
            if g.cell[at(x, y)] != Cell::Water { continue; }
            let block = &mut blocks[y / Self::BLOCK_CELLS * Self::BLOCKS_ACROSS + x / Self::BLOCK_CELLS];
            for (dx, dy) in [(0, 0), (S - 1, S - 1)] {
                let c = o[(y * S + dy) * W * S + x * S + dx];
                for k in 0..3 { block.0[k] += c[k]; }
                block.1 += 1.0;
            }
        } }
        let (sum, many) = blocks.iter().fold(([0.0f32; 3], 0.0f32), |(sum, many), (c, n)| ([0, 1, 2].map(|k| sum[k] + c[k]), many + n));
        CalmWater { blocks, anywhere: sum.map(|v| v / many.max(1.0)) }
    }

    fn behind(&self, (x, y): (f32, f32)) -> C {
        let along = |v: f32, most: usize| (v / Self::BLOCK_CELLS as f32 - 0.5).clamp(0.0, most as f32 - 1.001);
        let (u, v) = (along(x, Self::BLOCKS_ACROSS), along(y, Self::BLOCKS_DOWN));
        let mut sum = [0.0f32; 3];
        let mut many = 0.0;
        for (a, b, share) in [(0, 0, (1.0 - u.fract()) * (1.0 - v.fract())), (1, 0, u.fract() * (1.0 - v.fract())), (0, 1, (1.0 - u.fract()) * v.fract()), (1, 1, u.fract() * v.fract())] {
            let (c, n) = self.blocks[(v as usize + b) * Self::BLOCKS_ACROSS + u as usize + a];
            for k in 0..3 { sum[k] += share * c[k]; }
            many += share * n;
        }
        if many < 0.5 { self.anywhere } else { sum.map(|v| v / many) }
    }
}

fn sinks_back_in_a_crowd(tall: f32, plenty: f32, haze: f32) -> f32 {
    const CROWDED_FROM_PLENTY: f32 = 0.26;
    const WHOLLY_CROWDED_AT_PLENTY: f32 = 0.46;
    const LARGE_ENOUGH_TO_KEEP_ITS_OUTLINE_CELLS: f32 = 60.0;
    const MOST_THE_SMALL_SINK_BACK: f32 = 0.36;
    let crowd = ((plenty - CROWDED_FROM_PLENTY) / (WHOLLY_CROWDED_AT_PLENTY - CROWDED_FROM_PLENTY)).clamp(0.0, 1.0);
    let small = 1.0 - (tall / LARGE_ENOUGH_TO_KEEP_ITS_OUTLINE_CELLS).min(1.0);
    haze + (1.0 - haze) * MOST_THE_SMALL_SINK_BACK * crowd * small
}

fn stands_off(c: C, behind: C, haze: f32) -> C { stands_off_by(LEAST_STEP_OF_LIGHTNESS_FROM_THE_WATER, c, behind, haze) }

fn stands_off_by(least: f32, c: C, behind: C, haze: f32) -> C {
    let water = light_of(behind);
    let c = lerp(c, mul(behind, light_of(c) / water.max(4.0)), (TINTED_BY_ALL_THE_WATER_BETWEEN * haze.powf(1.3)).min(1.0));
    let step = least * (1.0 - STEP_LOST_IN_THE_FARTHEST_WATER * haze) / (1.0 - haze);
    let own = light_of(c);
    if (own - water).abs() >= step { return c; }
    if water > WATER_BRIGHT_ENOUGH_TO_STAND_DARK_AGAINST { return mul(c, (water - step).max(6.0) / own.max(4.0)); }
    let lifted = mul(c, (water + step) / own.max(4.0));
    lifted.map(|v| v.min(250.0))
}

fn holder(o: &mut [C], lit: &Lit, h: &Holder, p: &Pose, haze: f32) {
    let haze = sinks_back_in_a_crowd(h.tall, lit.sea.feeds[4], haze);
    let (shape, sort) = (&lit.sea.shapes[h.shape], &lit.sea.sorts[h.sort]);
    let star = lit.g.land.leaf();
    let by_star = |c: C| if sort.eats_drift < 0.5 { [c[0] * star[0], c[1] * star[1], c[2] * star[2]] } else { c };
    let own = 0.80 + 0.40 * h.luck;
    let (stem, head) = (mul(by_star(vivid(pigment(sort.form.hue))), 0.72 * own), mul(by_star(vivid(pigment((sort.form.hue + 0.16 + 0.55 * sort.form.beat).fract()))), 1.12 * own));
    let (stem, head) = (lerp(stem, SHELL, 0.38 * sort.stony), lerp(head, SHELL, 0.22 * sort.stony));
    let middle = p.at[p.at.len() / 2];
    let water = lit.calm.behind(middle);
    let shade_stands_off = |c: C| stands_off_by(SHADED_SIDE_KEEPS_OF_THAT_STEP * LEAST_STEP_OF_LIGHTNESS_FROM_THE_WATER, c, water, haze);
    let stands_off = |c: C| stands_off(c, water, haze);
    let girth = |i: usize| (shape.r[i] * h.tall * sort.stout).clamp(THINNEST_CELLS, 0.35 + 0.055 * h.tall);
    let rough = (0.5 * sort.stony + 0.12) * (h.tall / 6.0).min(1.0);
    let mut limb_between = |a: usize, b: usize, ra: f32, rb: f32| {
        let high = -shape.at[b].1;
        let c = lerp(stem, head, 0.85 * high.sq());
        let middle = (0.5 * (p.at[a].0 + p.at[b].0), 0.5 * (p.at[a].1 + p.at[b].1));
        let shone_on = 0.40 * (0.35 + 0.65 * high.clamp(0.0, 1.0)) * sort.own_light * lit.dark(middle.0, middle.1);
        let (dull, bright) = (shade_stands_off(lit.with_own_light(c, middle, -0.6, 0.7 * shone_on)), stands_off(lit.with_own_light(c, middle, 0.9, shone_on)));
        limb(o, lit.g, p.at[a], p.at[b], (ra, rb), haze, |up, x, y| {
            let bumps = 1.0 + rough * (1.6 * noise(lit.g.seed ^ 0x700, (x - middle.0) / 0.7 + h.luck * 90.0, (y - middle.1) / 0.7 + b as f32) - 0.8);
            mul(lerp(dull, bright, 0.5 + 0.5 * up), bumps)
        });
    };
    for (a, b) in &shape.braces { limb_between(*a as usize, *b as usize, THINNEST_CELLS, THINNEST_CELLS); }
    for i in 1..shape.at.len() { let from = shape.from[i] as usize; limb_between(from, i, girth(from), girth(i)); }
    if sort.bulk > 0.0 && h.host.is_none() && h.tall > 1.5 { mass(o, lit, h, p, (mul(stem, 0.85), mul(head, 0.85)), water, haze); }
    let tip_stands_off = |c: C| stands_off_by(TIP_KEEPS_OF_THAT_STEP * LEAST_STEP_OF_LIGHTNESS_FROM_THE_WATER, c, water, haze);
    let leaf = (sort.leaf_over_tall * h.tall).clamp(0.5, 8.0);
    let tip = (0.24 + 0.030 * h.tall).min(1.9);
    for i in 1..shape.at.len() {
        let from = shape.from[i] as usize;
        let (x, y) = p.at[i];
        let way = (y - p.at[from].1).atan2(x - p.at[from].0);
        let h01 = |k: i64| hash(lit.g.seed ^ 0x701 ^ (h.luck * 1e6) as u64, i as i64, k);
        if sort.leafy > 0.0 && h.tall > 3.0 && h01(0) < sort.leafy {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let c = tip_stands_off(lit.ink(lerp(stem, head, 0.35 + 0.5 * h01(1)), x, y, 0.4));
            blade(o, lit.g, (x, y), way + side * (0.45 + 0.7 * sort.form.spread), (leaf * (0.7 + 0.6 * h01(2)), leaf * (0.14 + 0.5 * sort.form.blade)), sort.form.cut, haze, |u, v| mul(c, 1.12 - 0.30 * u - 0.12 * v + if v.abs() < 0.14 { 0.16 } else { 0.0 }));
        }
        if !shape.ends[i] { continue; }
        let c = tip_stands_off(lit.with_own_light(head, (x, y), 0.6, 0.9 * sort.own_light * lit.dark(x, y) * (0.45 + 0.75 * h01(3))));
        let tip = tip * (0.45 + 1.0 * h01(4).sq()) * (0.75 + 0.35 * -shape.at[i].1);
        match sort.end {
            End::Bare => {}
            End::Bead => in_water(o, lit.g, x, y, tip, |a, b, was| { let d = (a - x).hypot(b - y) / tip; (d < 1.0).then(|| lerp(was, lerp(mul(c, 1.25 - 0.65 * d - 0.3 * (b - y) / tip), was, haze), ((1.0 - d) * tip * 5.0).min(0.95))) }),
            End::Cup => in_water(o, lit.g, x, y, 1.3 * tip, |a, b, was| {
                let (u, v) = (((a - x) * way.cos() + (b - y) * way.sin()) / (0.7 * tip), ((b - y) * way.cos() - (a - x) * way.sin()) / (1.2 * tip));
                let d = u.hypot(v);
                (d < 1.0).then(|| lerp(was, lerp(if d < 0.62 { mul(c, 0.46) } else { c }, was, haze), 0.92))
            }),
            End::Blade => blade(o, lit.g, (x, y), way, (4.2 * tip, 1.5 * tip), sort.form.cut, haze, |u, v| mul(c, 1.1 - 0.3 * u - 0.1 * v)),
            End::Fringe => for k in 0..5 {
                let turn = way + 0.42 * (k as f32 - 2.0) + 0.5 * (p.turn[i] - p.turn[from]);
                let to = (x + 2.6 * tip * turn.cos(), y + 2.6 * tip * turn.sin());
                limb(o, lit.g, (x, y), to, (0.20 * tip + 0.08, 0.10), haze, |_, _, _| c);
            },
        }
    }
}

fn mass(o: &mut [C], lit: &Lit, h: &Holder, p: &Pose, (stem, head): (C, C), water: C, haze: f32) {
    let sort = &lit.sea.sorts[h.sort];
    let held = sort.hold == Hold::Ground;
    let round = lit.round;
    let stroke = if held { 0.0 } else { sort.beats * h.beat(round, lit.sec).sin() };
    let across = h.tall * (0.10 + 0.24 * sort.bulk) * if held { 0.7 } else { 1.0 } * (1.0 + 0.16 * stroke);
    let along = across * (0.55 + 0.75 * sort.form.lift) * (1.0 - 0.18 * stroke);
    let (dx, dy) = (p.turn[0].sin(), -p.turn[0].cos());
    let (cx, cy) = if held { (p.at[0].0 + 0.8 * along * dx, p.at[0].1 + 0.8 * along * dy) } else { p.at[0] };
    let shone_on = 0.80 * sort.own_light * lit.dark(cx, cy);
    let bright = stands_off(lit.with_own_light(lerp(head, SHELL, 0.15), (cx, cy), 0.9, shone_on), water, haze);
    let dull = stands_off(lit.with_own_light(stem, (cx, cy), 0.1, 0.8 * shone_on), water, haze);
    let glassy = if held { 0.0 } else { 0.55 * (1.0 - sort.stony) };
    let ribs = (5.0 + 11.0 * sort.form.beat).floor();
    let hem = if held { 0.04 } else { 0.14 } * sort.form.cut;
    let lumpy = if held { 0.25 + 0.55 * sort.form.coil } else { 0.10 };
    let ringed = sort.form.tip > 0.5;
    let detail = (h.tall / 9.0).min(1.0);
    let seed = lit.g.seed;
    in_water(o, lit.g, cx, cy, (1.15 + 0.5 * lumpy) * across.max(along) + 0.3, |x, y, was| {
        let (ox, oy) = (x - cx, y - cy);
        let (down, side) = (ox * dx + oy * dy, oy * dx - ox * dy);
        let (u, v) = (side / across, down / if down > 0.0 && !held { 0.45 * along } else { along });
        let turn = v.atan2(u);
        let d = u.hypot(v) + hem * (ribs * turn).cos() * if v > 0.0 { 1.0 } else { 0.3 } + lumpy * (noise(lit.g.seed ^ 0x70F, ox / (0.42 * across) + 90.0 * h.luck, oy / (0.42 * across)) - 0.42) + 0.35 * lumpy * (noise(lit.g.seed ^ 0x710, ox / (0.13 * across) + 50.0 * h.luck, oy / (0.13 * across)) - 0.5);
        let cover = ((1.0 - d) * across * 4.0 + 0.4).clamp(0.0, 1.0);
        if cover <= 0.0 { return None; }
        let faces_us = (1.0 - d.min(1.0).sq()).sqrt();
        let lit_from_above = (0.34 + 0.34 * faces_us - 0.50 * oy / along.max(across)).clamp(0.0, 1.0);
        let grain = |cells: f32, k: u64| noise(seed ^ 0x70E ^ k, ox / cells + 70.0 * h.luck, oy / cells) - 0.5;
        let rib = if h.tall <= 6.0 { 0.5 } else if ringed { 0.5 + 0.5 * (d * across * 1.1 + 7.0 * grain(6.0, 1)).sin() } else { 0.5 + 0.5 * (ribs * u.clamp(-1.0, 1.0).asin() * 2.0 + 2.0 * grain(6.0, 2)).cos() };
        let pore = ((grain(1.6, 3) - 0.16) * 7.0).clamp(0.0, 1.0) * sort.form.spread;
        let rim = ((d - 0.86) * 7.0).clamp(0.0, 1.0);
        let c = lerp(mul(dull, 0.62), bright, lit_from_above);
        let c = mul(c, 1.0 + detail * (0.34 * (rib - 0.5) + 0.45 * grain(0.8, 4) + 0.28 * grain(3.4, 5) - 0.40 * pore));
        let c = lerp(c, bright, if held { 0.12 } else { 0.55 } * rim);
        let c = if !held && d < 0.42 { lerp(c, mul(head, 1.1), 0.45 * detail) } else { c };
        let thick = 1.0 - glassy * (1.0 - d.min(1.0).powi(4)) * (1.0 - 0.5 * rib);
        Some(lerp(was, lerp(c, was, haze), cover * thick))
    });
}

fn silted_floor(o: &mut [C], lit: &Lit) {
    let (g, sea) = (lit.g, lit.sea);
    let across = W * S;
    for f in &sea.floors {
        if f.piled < 0.15 { continue; }
        let beside = f.beside.map(|n| n.map_or(f.y as f32 - 0.3 * f.piled, |n| sea.floors[n as usize].top()));
        let grit = g.matter(at(f.x, f.y)).tone;
        let rippled = 0.30 * (1.0 - f.fine) * (f.piled * 0.5).min(1.0);
        for sx in 0..S {
            let x = f.x as f32 + (sx as f32 + 0.5) / S as f32;
            let aside = x - f.x as f32 - 0.5;
            let top = f.top() + (beside[usize::from(aside > 0.0)] - f.top()) * aside.abs() + rippled * (x * TAU / 3.4 + 1.5 * noise(g.seed ^ 0x702, x / 13.0, 0.0)).sin();
            let above = at(f.x, (top.max(1.0) as usize - 1).min(H - 1));
            let glow = lit.glow[above];
            let sun = lit.sun[above];
            for py in ((top * S as f32).max(0.0) as usize)..((f.y as f32 + 0.6) * S as f32) as usize {
                let y = (py as f32 + 0.5) / S as f32;
                if py >= H * S || (g.cell[at(f.x, y as usize)] != Cell::Water && y < f.y as f32) { continue; }
                let under = (y - top).max(0.0);
                let laid = under * 1.25 + 0.9 * noise(g.seed ^ 0x703, x / 24.0, under / 5.0) + 0.25 * noise(g.seed ^ 0x704, x / 3.0, y / 2.0);
                let layer = laid.floor();
                let which = hash(g.seed ^ 0x705, layer as i64, (f.water % 7) as i64);
                let fine = (f.fine + 0.9 * (which - 0.5)).clamp(0.0, 1.0);
                let grain = hash(g.seed ^ 0x706, (x * 3.6) as i64, (y * 3.6) as i64);
                let c = lerp(lerp(grit, [196.0, 178.0, 146.0], 0.30), sea.silt, fine);
                let c = if which > 0.88 { lerp(c, SHELL, 0.42) } else if which < 0.16 { mul(c, 0.62) } else { c };
                let c = mul(c, 1.0 + (0.42 - 0.30 * fine) * (grain - 0.5) + 0.16 * ((laid - layer) - 0.5));
                let c = if grain > 0.985 - 0.02 * (1.0 - fine) { lerp(c, SHELL, 0.5) } else { c };
                let fades = 0.68 + 0.32 * (-under / 6.0).exp();
                let edge = if under < 0.35 { 1.18 } else { 1.0 };
                let c = shine(g, c, (0.46 + 0.62 * glow) * fades * edge, (0.17 + 0.20 * glow + 0.55 * sun) * (0.6 + 0.6 * (-under / 1.6).exp()) * fades * lit.bent(x, y));
                let p = py * across + f.x * S + sx;
                o[p] = lerp(c, o[p], HAZE_NEAR);
            }
        }
        litter(o, lit, f.x, f.top(), grit, f.fine);
    }
}

fn litter(o: &mut [C], lit: &Lit, x: usize, top: f32, grit: C, fine: f32) {
    let h = |k: i64| hash(lit.g.seed ^ 0x707, x as i64, k);
    if h(0) > 0.16 - 0.08 * fine { return; }
    let r = 0.35 * 7.0f32.powf(h(1).cube()) * (1.25 - 0.5 * fine);
    let (cx, cy, flat) = (x as f32 + h(2), top + 0.15 * r, 0.55 + 0.4 * h(3));
    let c = lit.ink(lerp(mul(grit, 0.75 + 0.5 * h(4)), SHELL, if h(5) < 0.25 { 0.7 } else { 0.05 }), cx, cy - r, 0.5);
    in_water(o, lit.g, cx, cy, r + 0.3, |a, b, was| {
        let (u, v) = ((a - cx) / r, (b - cy) / (r * flat));
        let d = u.hypot(v) + 0.25 * (noise(lit.g.seed ^ 0x708, a / (0.6 * r) + cx, b / (0.6 * r)) - 0.5);
        (d < 1.0).then(|| lerp(was, mul(c, 1.0 - 0.45 * v - 0.2 * u), 0.94))
    });
}

fn far_side(o: &mut [C], lit: &Lit, side: &FarSide, swimming: &[Far], shoals: &Shoals, m: &Sway) {
    let g = lit.g;
    let across = W * S;
    let ground = lerp(lit.sea.silt, mul(g.liquid, 1.5), 0.55 * side.away + 0.25);
    for px in 0..across {
        let x = (px as f32 + 0.5) / S as f32;
        let (a, t) = ((x - 0.5).max(0.0) as usize, (x - 0.5).max(0.0).fract());
        let row = side.row[a] * (1.0 - t) + side.row[(a + 1).min(W - 1)] * t;
        for py in (row.max(0.0) * S as f32) as usize..H * S {
            let i = at(px / S, py / S);
            if g.cell[i] != Cell::Water || g.shut[i] > 0.5 { continue; }
            let y = (py as f32 + 0.5) / S as f32;
            let under = (y - row) / side.smaller;
            let layers = 0.55 + 0.90 * noise(g.seed ^ 0x709, x / (60.0 * side.smaller), under / 7.0);
            let hollows = 1.0 - ((noise(g.seed ^ 0x70D, x / (26.0 * side.smaller), under / 15.0) - 0.60) * 4.0).clamp(0.0, 0.55);
            let bands = layers * hollows * (0.62 + 0.75 * (-under / 9.0).exp());
            let c = shine(g, mul(ground, bands), 0.44 + 0.62 * lit.glow[i], 0.17 + 0.20 * lit.glow[i]);
            o[py * across + px] = lerp(c, o[py * across + px], side.away + (1.0 - side.away) * (1.0 - (-(y - row) / DEPTH_A_FAR_SLOPE_IS_LOST_IN_CELLS).exp()) * 0.92);
        }
    }
    let calm = CalmWater::of(o, g);
    let lit = &Lit { calm: &calm, ..*lit };
    for (h, p) in side.holders.iter().zip(lit.sea.far_poses(side, m)) {
        let i = at((h.x as usize).min(W - 1), (h.y as usize).min(H - 1));
        if g.shut[i] > 0.5 && g.cell[i] == Cell::Water { continue; }
        holder(o, lit, h, &p, side.away);
    }
    for (h, p) in side.loose.iter().zip(lit.sea.loose_poses(&side.loose, side.smaller, m)) { holder(o, lit, h, &p, side.away); }
    for f in swimming {
        let line = &shoals.lines[f.one.line];
        let way = f.way(line, lit.round);
        swimmer(o, lit, line, &f.one, &f.at(line, m.sec, lit.round), (&way, way.run_at(Far::SPOTS_IN_A_ROUND as f32 * (m.sec / lit.round).fract())), side.away);
    }
}

fn half_deep(line: &Line, u: f32) -> f32 {
    let peak = 0.18 + 0.30 * line.form.tip;
    let bent = 0.5f32.ln() / peak.ln();
    let body = (std::f32::consts::PI * u.clamp(0.0, 1.0).powf(bent)).sin().max(0.0).powf(0.75);
    0.5 * line.deep_over_long * body.max(0.10 * (1.0 - u) + 0.05)
}

const HEAD_OVER_LONG: f32 = 0.42;

struct Spine { spots: Vec<(f32, f32)>, ups: Vec<(f32, f32)>, ahead: Vec<(f32, f32)> }

impl Spine {
    const PARTS: usize = 24;

    fn lying(line: &Line, long: f32, (way, here): (&Way, f32), sway: impl Fn(f32) -> f32) -> Self {
        const SHOWS_ITS_BACK_WITHIN: f32 = 0.30;
        let reach = line.cuts_corners_over_long() * long;
        let mids: Vec<(f32, f32)> = (0..=Self::PARTS).map(|k| way.softly_at(here + (HEAD_OVER_LONG - k as f32 / Self::PARTS as f32) * long, reach)).collect();
        let (mut spots, mut ups, mut ahead) = (vec![], vec![], vec![(1.0, 0.0); mids.len()]);
        for k in (0..mids.len()).rev() {
            let (a, z) = (mids[k.saturating_sub(1)], mids[(k + 1).min(Self::PARTS)]);
            let l = (a.0 - z.0).hypot(a.1 - z.1);
            ahead[k] = if l > 1e-3 * long { ((a.0 - z.0) / l, (a.1 - z.1) / l) } else { ahead[(k + 1).min(Self::PARTS)] };
        }
        for (k, (m, d)) in mids.iter().zip(&ahead).enumerate() {
            let shows = (d.0 / SHOWS_ITS_BACK_WITHIN).clamp(-1.0, 1.0);
            let up = (d.1 * shows, -d.0 * shows);
            let by = sway(k as f32 / Self::PARTS as f32);
            spots.push((m.0 + by * d.1, m.1 - by * d.0));
            ups.push(up);
        }
        Spine { spots, ups, ahead }
    }

    fn mixed(of: &[(f32, f32)], u: f32) -> (f32, f32) {
        let at = (u * Self::PARTS as f32).clamp(0.0, Self::PARTS as f32 - 1e-3);
        let (k, t) = (at as usize, at.fract());
        (of[k].0 + (of[k + 1].0 - of[k].0) * t, of[k].1 + (of[k + 1].1 - of[k].1) * t)
    }

    fn at(&self, u: f32) -> (f32, f32) { Self::mixed(&self.spots, u) }
    fn up(&self, u: f32) -> (f32, f32) { Self::mixed(&self.ups, u) }
    fn ahead(&self, u: f32) -> (f32, f32) { Self::mixed(&self.ahead, u) }
}

fn swimmer(o: &mut [C], lit: &Lit, line: &Line, one: &One, s: &Swimmer, lies: (&Way, f32), haze: f32) {
    let (g, long) = (lit.g, one.long);
    let effort = (s.vx.hypot(s.vy) / line.easy_speed(long)).min(1.5);
    let beat = TAU * (s.strokes + one.luck);
    let squeeze = 1.0 + 0.30 * line.jets * beat.sin();
    let parts = (3.0 + 2.2 * long.sqrt()).min(22.0) as usize;
    let widest = long * (0.075 + 0.045 * line.winds) * (1.0 - line.jets) * (effort / (effort + 0.18)) * (0.8 + 0.4 * effort);
    let grows = 3.9 - 1.65 * effort.min(1.0);
    let body = Spine::lying(line, long, lies, |u| widest * (grows * (u - 1.0)).exp() * (beat - TAU * u / line.wave_over_long()).sin());
    let spine = |u: f32| body.at(u);
    let q = |u: f32| (long * half_deep(line, u) * squeeze).max(0.13);
    let hue = lerp(vivid(pigment(line.form.hue)), PALE_SKIN, 0.75 * line.pale);
    let other = lerp(vivid(pigment((line.form.hue + 0.3 + 0.4 * line.form.beat).fract())), PALE_SKIN, 0.6 * line.pale);
    let shows = 0.85 + 0.3 * one.luck;
    let water = lit.calm.behind((s.x, s.y));
    let night = 1.0 - g.day.sky[1].clamp(0.0, 1.0);
    let dark_all_along = [0.02, 0.22, 0.42, 0.62, 0.82].map(|u| { let p = spine(u); lit.dark(p.0, p.1) }).iter().sum::<f32>() / 5.0;
    let glows = ((line.form.glow - 0.55 + 0.40 * night) * 2.2).clamp(0.0, 1.0) * line.pale.max(0.8 * night) * dark_all_along;
    let tone = |c: C, up: f32| { let l = lit.ink(mul(c, shows), s.x, s.y, up); stands_off([0, 1, 2].map(|k| l[k] + 0.55 * glows * c[k]), water, haze) };
    let tail = spine(1.0);
    let toward_tail = { let a = spine(0.88); (tail.1 - a.1).atan2(tail.0 - a.0) };
    let fin = tone(lerp(hue, other, 0.6), 0.2);
    let ribs = |u: f32, v: f32| 1.05 - 0.25 * u + 0.12 * (v * 9.0).sin();
    if line.form.tuft > 0.5 || line.jets > 0.3 {
        let many = 2 + (7.0 * line.form.tuft) as usize;
        for k in 0..many {
            let at_side = if many > 1 { 2.0 * k as f32 / (many - 1) as f32 - 1.0 } else { 0.0 };
            let trail = long * (0.35 + 0.9 * line.form.tuft * (0.6 + 0.4 * hash(g.seed ^ 0x70A, k as i64, one.line as i64)));
            let mut was = { let a = spine(0.92); let up = body.up(0.92); (a.0 + up.0 * q(0.8) * at_side, a.1 + up.1 * q(0.8) * at_side) };
            for j in 1..=6 {
                let u = j as f32 / 6.0;
                let wave = 0.10 * long * u * (beat - 3.2 * u + 0.8 * k as f32).sin() + at_side * 0.12 * long * u;
                let behind = lies.0.softly_at(lies.1 - (1.0 - HEAD_OVER_LONG) * long - trail * u, line.cuts_corners_over_long() * long);
                let from = lies.0.softly_at(lies.1 - (1.0 - HEAD_OVER_LONG) * long, line.cuts_corners_over_long() * long);
                let side = body.ahead(1.0);
                let to = (tail.0 + behind.0 - from.0 + side.1 * wave, tail.1 + behind.1 - from.1 - side.0 * wave);
                limb(o, g, was, to, ((0.018 * long * (1.1 - u)).max(0.10), (0.018 * long * (1.0 - u)).max(0.10)), haze + 0.15, |_, _, _| fin);
                was = to;
            }
        }
    }
    if long > 1.8 && line.jets < 0.6 {
        let fan = long * (0.13 + 0.17 * line.form.blade) * (1.0 - 0.5 * line.winds);
        let open = (0.22 + 0.65 * line.form.cut) * (1.0 - 0.35 * beat.sin().abs());
        for side in [-1.0, 1.0] { blade(o, g, spine(0.96), toward_tail + side * open, (fan, 0.42 * fan), 0.15, haze, |u, v| mul(fin, ribs(u, v))); }
        if long > 3.0 {
            let (lift, sweeps) = (long * (0.06 + 0.26 * line.form.blade), 0.5 + 0.8 * line.form.lift);
            for (u, share, side) in [(0.36, 1.0, 1.0), (0.58, 0.6, 1.0), (0.40, 0.7, -1.0)] {
                let (a, d, up) = (spine(u), body.ahead(u), body.up(u));
                let backward = (-d.1).atan2(-d.0);
                let turn = (d.0 / 0.3).clamp(-1.0, 1.0);
                let root = (a.0 + side * up.0 * 0.75 * q(u), a.1 + side * up.1 * 0.75 * q(u));
                blade(o, g, root, backward + side * turn * sweeps, (lift * share + 0.5, 0.55 * lift * share + 0.3), 0.3 * line.form.cut, haze, |u, v| mul(fin, ribs(u, v)));
            }
        }
    }
    let bars = 3.0 + (9.0 * line.form.beat).floor();
    let (dark, bright) = (tone(mul(hue, 0.66), 0.7), tone(lerp(hue, [236.0, 230.0, 214.0], 0.55), 0.1));
    let marked = tone(mul(other, 0.8), 0.4);
    for k in 0..parts {
        let (u, v) = (k as f32 / parts as f32, (k + 1) as f32 / parts as f32);
        let (a, b) = (spine(u), spine(v));
        let middle = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        let wide = q(0.5 * (u + v));
        let (d, back) = (body.ahead(0.5 * (u + v)), body.up(0.5 * (u + v)));
        limb(o, g, a, b, (q(u), q(v)), haze, |_, x, y| {
            let across = (((x - middle.0) * back.0 + (y - middle.1) * back.1) / wide).clamp(-1.0, 1.0);
            let along = 0.5 * (u + v) + ((x - middle.0) * -d.0 + (y - middle.1) * -d.1) / long;
            let c = lerp(bright, dark, (0.5 + 0.62 * across).clamp(0.0, 1.0));
            let bar = if line.form.cut > 0.45 { ((along * bars * TAU + 1.2 * across).sin() * 2.0).clamp(0.0, 1.0) } else { (noise(g.seed ^ 0x70B, along * bars * 1.7 + 40.0 * one.line as f32, across * 1.6) * 3.4 - 1.9).clamp(0.0, 1.0) };
            let c = lerp(c, marked, 0.62 * bar * (long / 4.0).min(1.0));
            let gill = long > 12.0 && (0.17..0.27).contains(&along) && across.abs() < 0.55 && ((along - 0.17 + 0.012 * across) * 42.0).fract() < 0.22;
            let scales = 1.0 + 0.16 * (noise(g.seed ^ 0x70C, along * long / 0.55, across * wide / 0.55) - 0.5) * (long / 8.0).min(1.0);
            mul(c, scales * (1.08 - 0.42 * across.abs().cube()) * if gill { 0.5 } else { 1.0 })
        });
    }
    if long > 7.0 && line.pale < 0.7 {
        let a = spine(0.095);
        let r = 0.10 + 0.011 * long;
        let back = body.up(0.095);
        let eye = (a.0 + 0.28 * back.0 * q(0.1), a.1 + 0.28 * back.1 * q(0.1));
        in_water(o, g, eye.0, eye.1, 1.5 * r, |x, y, was| { let k = (x - eye.0).hypot((y - eye.1) * 1.35) / r; (k < 1.0).then(|| lerp(was, [14.0, 14.0, 18.0], 0.85 * (1.0 - k.sq().sq()))) });
    }
}

fn bubbles(o: &mut [C], lit: &Lit, comes_round: f32) {
    for b in &lit.sea.bubbles {
        for (x, y, r) in b.rising(lit.sec, comes_round) {
            let l = 0.5 + 0.6 * mean(lit.glow, &around(x, y));
            in_water(o, lit.g, x, y, r + 0.2, |a, c, was| {
                let (u, v) = ((a - x) / r, (c - y) / r);
                let d = u.hypot(v);
                let glint = (u + 0.35).hypot(v + 0.4) < 0.35;
                (d < 1.0).then(|| lerp(was, mul([216.0, 232.0, 232.0], l), if glint { 0.9 } else { 0.18 + 0.50 * d.sq().sq() }))
            });
        }
    }
}

pub fn behind(under: &Under, g: &Ground, glow: &[f32], sun: &[f32], o: &mut [C]) -> Option<Standing> {
    if under.sea.is_dry() { return None; }
    let calm = CalmWater::of(o, g);
    let lit = Lit { g, sea: under.sea, glow, sun, sec: under.moment.sec, round: round_of(under.moment.wind), calm: &calm };
    for (n, side) in under.sea.far_sides.iter().enumerate() { far_side(o, &lit, side, under.shoals.far.get(n).map_or(&[], Vec::as_slice), under.shoals, &under.moment); }
    let calm = CalmWater::of(o, g);
    let lit = Lit { calm: &calm, ..lit };
    adrift(o, &lit, under, false);
    Some(Standing { poses: under.sea.poses(&under.moment), swimming: under.shoals.at(under.moment.sec), calm })
}

pub struct Standing { poses: Vec<Pose>, swimming: Vec<Swimmer>, calm: CalmWater }

#[derive(Clone, Copy)]
pub enum Stands { Plant(usize), Fish(usize), Silt }

const SHARE_OF_PLANTS_THAT_STAND_AT_THE_BACK: f32 = 0.82;
const NEAREST: f32 = 1.0;

fn depth_of_plant(sea: &Sea, h: &Holder) -> f32 {
    let mut h = h;
    while let Some((host, _)) = h.host { h = &sea.holders[host as usize]; }
    if h.in_rock { NEAREST } else if h.near_the_eye { SHARE_OF_PLANTS_THAT_STAND_AT_THE_BACK + (1.0 - SHARE_OF_PLANTS_THAT_STAND_AT_THE_BACK) * h.luck } else { SHARE_OF_PLANTS_THAT_STAND_AT_THE_BACK * h.luck }
}

pub fn by_depth(under: &Under) -> Vec<(f32, Stands)> {
    let mut all: Vec<(f32, Stands)> = under.sea.holders.iter().enumerate().map(|(n, h)| (depth_of_plant(under.sea, h), Stands::Plant(n))).collect();
    all.extend(under.shoals.each.iter().enumerate().map(|(n, one)| (if under.shoals.in_rock(under.sea, one) { NEAREST } else { 1.0 - one.luck }, Stands::Fish(n))));
    all.push((SHARE_OF_PLANTS_THAT_STAND_AT_THE_BACK, Stands::Silt));
    all
}

pub fn draw_one(what: Stands, standing: &Standing, under: &Under, g: &Ground, glow: &[f32], sun: &[f32], o: &mut [C]) {
    let lit = Lit { g, sea: under.sea, glow, sun, sec: under.moment.sec, round: round_of(under.moment.wind), calm: &standing.calm };
    match what {
        Stands::Plant(n) => { let h = &under.sea.holders[n]; holder(o, &lit, h, &standing.poses[n], if h.near_the_eye || h.in_rock { HAZE_NEAR } else { HAZE_NEAR + HAZE_FARTHER_BACK * (1.0 - h.luck).sq() }); }
        Stands::Fish(n) => if let Some(lies) = under.shoals.lies(n, lit.sec) { let one = &under.shoals.each[n]; swimmer(o, &lit, &under.shoals.lines[one.line], one, &standing.swimming[n], lies, HAZE_NEAR + 0.22 * one.luck); },
        Stands::Silt => silted_floor(o, &lit),
    }
}

fn adrift(o: &mut [C], lit: &Lit, under: &Under, near: bool) {
    let loose: Vec<Holder> = under.sea.loose.iter().filter(|h| (h.near_the_eye || h.in_rock) == near).copied().collect();
    for (h, p) in loose.iter().zip(under.sea.loose_poses(&loose, 1.0, &under.moment)) { holder(o, lit, h, &p, if near { HAZE_NEAR } else { HAZE_NEAR + HAZE_FARTHER_BACK * h.luck }); }
}

pub fn before(under: &Under, g: &Ground, glow: &[f32], sun: &[f32], o: &mut [C]) {
    if under.sea.is_dry() { return; }
    let calm = CalmWater::of(o, g);
    let lit = Lit { g, sea: under.sea, glow, sun, sec: under.moment.sec, round: round_of(under.moment.wind), calm: &calm };
    adrift(o, &lit, under, true);
    bubbles(o, &lit, if under.moment.wind.round_seconds > 0.0 { under.moment.wind.round_seconds } else { crate::wind::ROUND_SECONDS });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_keeps_its_shade_when_one_bright_thing_drifts_through_it() {
        let mut g = crate::tests::plain_ground(215).clone();
        g.cell.fill(Cell::Water);
        let (dim, bright) = ([30.0f32; 3], [240.0f32; 3]);
        let mut o = vec![dim; W * S * H * S];
        let middle = (400.0, 300.0);
        let before = light_of(CalmWater::of(&o, &g).behind(middle));
        for y in 299 * S..301 * S { for x in 399 * S..401 * S { o[y * W * S + x] = bright; } }
        let after = light_of(CalmWater::of(&o, &g).behind(middle));
        assert!((before - 30.0).abs() < 0.5 && after - before < 0.25 * LEAST_STEP_OF_LIGHTNESS_FROM_THE_WATER, "{before} to {after}");
    }

    #[test]
    fn only_small_things_sink_back_and_only_in_a_crowd() {
        assert_eq!(sinks_back_in_a_crowd(3.0, 0.1, 0.2), 0.2);
        assert_eq!(sinks_back_in_a_crowd(200.0, 0.6, 0.2), 0.2);
        assert!(sinks_back_in_a_crowd(3.0, 0.6, 0.2) > 0.4);
    }
}
