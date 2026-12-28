use crate::body::{Body, Node};
use crate::pixels::around;
use crate::ground::{Cell, Ground};

#[cfg(feature = "default_look")]
const LONG_ENOUGH_TO_NEED_A_VEIN_CELLS: f32 = 3.0;
#[cfg(feature = "default_look")]
const HALF_WIDTH_OF_THE_VEIN_CELLS: f32 = 0.22;

#[derive(Clone, Copy, Debug)]
pub struct Blade { pub long_cells: f32, pub half_wide_cells: f32, widest_toward: f32, cut: f32 }

pub fn thirst(b: &Body) -> f32 { ((b.price[1] - 1.0) / 0.9).clamp(0.0, 1.0) }

pub fn breadth(b: &Body) -> f32 {
    let f = b.t.form;
    (0.55 + 2.6 * f.blade * f.blade) * (1.0 - 0.5 * thirst(b)) * if f.tuft > 0.6 { 1.5 } else { 1.0 }
}

pub fn growth_of_its_twig(n: &Node) -> f32 { n.s.powf(if n.s > 1.0 { 0.45 } else { 0.85 }) }

pub fn borne_by(b: &Body, n: &Node, wet: bool) -> i64 {
    let more = (n.s / growth_of_its_twig(n)).max(1.0).powf(1.5);
    (more * ((10.0 + n.fringe * 26.0) / breadth(b).max(0.5).powf(1.35)) * if wet { 0.5 } else { 1.0 }) as i64 + 1 + (b.t.form.tuft > 0.6) as i64 * 4
}

fn share_in_water(g: &Ground, x: f32, y: f32) -> f32 {
    let (mut water, mut open) = (0.0, 0.0);
    for (up, much) in [(-3.0, 0.5), (-2.0, 1.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 0.5)] {
        for (i, w) in around(x, y + up) {
            if g.open(i) { open += much * w; }
            if g.cell[i] == Cell::Water { water += much * w; }
        }
    }
    if open > 0.0 { water / open } else { 0.0 }
}

pub fn floats(g: &Ground, n: &Node, grew_in_water: bool) -> f32 {
    let grew = n.rest();
    if (grew.x, grew.y) == (n.x, n.y) { return grew_in_water as u8 as f32; }
    let (then, now) = (share_in_water(g, grew.x, grew.y), share_in_water(g, n.x, n.y));
    if grew_in_water { (now / then.max(1e-3)).min(1.0) } else { ((now - then) / (1.0 - then).max(1e-3)).clamp(0.0, 1.0) }
}

pub fn hangs(way: (f32, f32), sinks: f32, floats: f32) -> (f32, f32) {
    const WATER_LIFTS: f32 = -1.1;
    let pulled = |down: f32| { let l = way.0.hypot(way.1 + down).max(0.05); (way.0 / l, (way.1 + down) / l) };
    let (dry, wet) = (pulled(sinks), pulled(WATER_LIFTS));
    if floats <= 0.0 { return dry; }
    if floats >= 1.0 { return wet; }
    let (s, c) = (floats * (dry.0 * wet.1 - dry.1 * wet.0).atan2(dry.0 * wet.0 + dry.1 * wet.1)).sin_cos();
    (dry.0 * c - dry.1 * s, dry.0 * s + dry.1 * c)
}

impl Blade {
    pub fn on(b: &Body, n: &Node, light: f32, wet: bool, roll: f32) -> Self {
        let long = (1.5 + 2.6 * n.fringe) * (1.45 - 0.6 * light) * (0.7 + 0.5 * roll);
        let long = 0.62 * (long * growth_of_its_twig(n)) * breadth(b) * (0.75 + 0.75 * b.t.reach) * (1.1 - 0.35 * b.t.hoard) * if wet { 1.9 } else { 1.0 };
        let half = long * (0.40 - 0.12 * light) * (1.15 - 0.80 * b.t.reach + 0.45 * b.t.hoard) * if wet { 0.42 } else { 1.0 };
        Blade { long_cells: long, half_wide_cells: half, widest_toward: b.t.form.tip, cut: b.t.form.cut }
    }

    pub fn grown(self, times: f32) -> Self { Blade { long_cells: self.long_cells * times, half_wide_cells: self.half_wide_cells * times, ..self } }

    pub fn half_wide_at(&self, along: f32) -> f32 {
        let u = along.powf(0.55 + 1.3 * self.widest_toward);
        let lobe = 0.5 + 0.5 * (along * (5.0 + 3.0 * self.long_cells)).cos();
        self.half_wide_cells * (4.0 * u * (1.0 - u)).powf(0.7) * (1.0 - 0.75 * (self.cut - 0.3).max(0.0) * lobe * (self.long_cells / 4.0).min(1.4)).max(0.12)
    }

    #[cfg(feature = "default_look")]
    pub fn has_its_vein_at(&self, aside_cells: f32) -> bool { self.long_cells > LONG_ENOUGH_TO_NEED_A_VEIN_CELLS && aside_cells.abs() < HALF_WIDTH_OF_THE_VEIN_CELLS }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leafage { pub hue: f32, pub tone: [f32; 3], pub hoard: f32, pub taste: f32 }

impl Leafage {
    pub fn of(b: &Body) -> Self { Leafage { hue: b.t.form.hue, tone: b.tone, hoard: b.t.hoard, taste: b.t.taste } }

    pub fn hue_of_one(&self, roll: f32) -> f32 { (self.hue + 0.12 * (roll - 0.5)).clamp(0.0, 1.0) }
}
