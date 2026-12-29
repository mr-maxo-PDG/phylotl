use crate::body::{Body, Life};
use crate::brush::{place_of_sprig, place_of_strand, place_of_twig, Now, Plant};
use crate::ground::{at, Cell, Ground, H, W};
use crate::history::{Made, CH, CW};
use crate::law::Powers;
use crate::rng::{fbm, hash, noise};
use crate::sea::{End, Holder, Pose, Sea};
use crate::shoal::{Line, One, Swimmer};
use crate::small::Tip;
use crate::world::Scene;
use std::f32::consts::{PI, TAU};

pub const POINTS_PER_CELL: usize = 4;
pub const WIDE: usize = W * POINTS_PER_CELL;
pub const HIGH: usize = H * POINTS_PER_CELL;
const THINNEST_CELLS: f32 = 0.16;
const BEND_OVER_TALL: f32 = 0.16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum What { Sky, FarLand, FarWood, Cave, Water, Stone, Loose, Wood, Gem, Ice, Vein, Thread, Stalk, Cap, Moss, Sprig, Head, Limb, Heart, Leaf, Weed, Swimmer, Flyer, Crawler, Drop, Rain, Snow, Star, Moon, Drift, Floe }

impl What {
    pub fn is_backdrop(self) -> bool { self.is_ground() || matches!(self, What::Sky | What::FarLand | What::Cave | What::Water | What::Moss | What::Drift | What::Floe) }
    pub fn is_ground(self) -> bool { matches!(self, What::Stone | What::Loose | What::Wood | What::Gem | What::Ice) }
}

#[derive(Clone, Copy, Debug)]
pub struct Spot { pub piece: u32, pub what: What, hue: u8, across: u8, along: u8, fed: u8 }

impl Spot {
    fn new(what: What, piece: u32, hue: f32) -> Self { Spot { piece, what, hue: share(hue), across: 0, along: 0, fed: 0 } }
    pub fn hue(&self) -> f32 { f32::from(self.hue) / 255.0 }
    pub fn across(&self) -> f32 { f32::from(self.across) / 255.0 }
    pub fn along(&self) -> f32 { f32::from(self.along) / 255.0 }
    pub fn fed(&self) -> f32 { f32::from(self.fed) / 255.0 }
}

fn share(v: f32) -> u8 { (v.clamp(0.0, 1.0) * 255.0) as u8 }

#[derive(Clone, Copy, Debug, Default)]
pub struct Bed { pub bed: u16, pub lay: f32, pub along: f32 }

pub struct Backdrop { spots: Vec<Spot>, pub beds: Vec<Bed>, pub light: Vec<f32> }

pub struct Sheet<'a> { pub spots: Vec<Spot>, pub still: &'a Backdrop, borne: Vec<Borne> }

struct Borne { first_piece: u32, by: Option<usize> }

impl Sheet<'_> {
    pub fn body_at(&self, p: usize) -> Option<usize> {
        let spot = &self.spots[p];
        match spot.what {
            What::Limb | What::Heart => Some((spot.piece >> 12) as usize),
            What::Leaf => self.borne[..self.borne.partition_point(|b| b.first_piece <= spot.piece)].last()?.by,
            _ => None,
        }
    }
}

pub fn place_of(p: usize) -> (f32, f32) { (((p % WIDE) as f32 + 0.5) / POINTS_PER_CELL as f32, ((p / WIDE) as f32 + 0.5) / POINTS_PER_CELL as f32) }

pub fn middle_of_cell(cell: usize) -> usize { (cell / W * POINTS_PER_CELL + POINTS_PER_CELL / 2) * WIDE + cell % W * POINTS_PER_CELL + POINTS_PER_CELL / 2 }

pub fn cell_of(x: f32, y: f32) -> usize { at((x.max(0.0) as usize).min(W - 1), (y.max(0.0) as usize).min(H - 1)) }

pub fn each_point<T: Send + Sync + Copy>(blank: T, paint: impl Fn(usize) -> T + Sync) -> Vec<T> {
    const LANES: usize = 8;
    let mut all = vec![blank; WIDE * HIGH];
    let rows = HIGH.div_ceil(LANES);
    std::thread::scope(|t| for (n, part) in all.chunks_mut(rows * WIDE).enumerate() {
        let paint = &paint;
        t.spawn(move || for (q, v) in part.iter_mut().enumerate() { *v = paint(n * rows * WIDE + q); });
    });
    all
}

pub fn smooth(f: &[f32], x: f32, y: f32) -> f32 {
    let (x, y) = ((x - 0.5).clamp(0.0, W as f32 - 1.001), (y - 0.5).clamp(0.0, H as f32 - 1.001));
    let (a, b, u, v) = (x as usize, y as usize, x.fract(), y.fract());
    (f[at(a, b)] * (1.0 - u) + f[at(a + 1, b)] * u) * (1.0 - v) + (f[at(a, b + 1)] * (1.0 - u) + f[at(a + 1, b + 1)] * u) * v
}

const SOFTNESS_CELLS: f32 = 0.85;
const INV_TWO_SOFTNESS_SQ: f32 = 1.0 / (2.0 * SOFTNESS_CELLS * SOFTNESS_CELLS);

struct GridWeights {
    w2d: [[[[f32; 5]; 5]; POINTS_PER_CELL]; POINTS_PER_CELL],
    w1d: [[f32; 5]; POINTS_PER_CELL],
}

fn grid_weights() -> &'static GridWeights {
    static WEIGHTS: std::sync::OnceLock<GridWeights> = std::sync::OnceLock::new();
    WEIGHTS.get_or_init(|| {
        let mut w2d = [[[[0.0f32; 5]; 5]; POINTS_PER_CELL]; POINTS_PER_CELL];
        let mut w1d = [[0.0f32; 5]; POINTS_PER_CELL];
        for s in 0..POINTS_PER_CELL {
            let f = (s as f32 + 0.5) / POINTS_PER_CELL as f32;
            for d in 0..5 {
                let off = (d as i32 - 2) as f32 + 0.5 - f;
                w1d[s][d] = (-(off * off) * INV_TWO_SOFTNESS_SQ).exp();
            }
        }
        for sy in 0..POINTS_PER_CELL {
            let fy = (sy as f32 + 0.5) / POINTS_PER_CELL as f32;
            for sx in 0..POINTS_PER_CELL {
                let fx = (sx as f32 + 0.5) / POINTS_PER_CELL as f32;
                for dy in 0..5 {
                    let oy = (dy as i32 - 2) as f32 + 0.5 - fy;
                    for dx in 0..5 {
                        let ox = (dx as i32 - 2) as f32 + 0.5 - fx;
                        w2d[sy][sx][dy][dx] = (-(ox * ox + oy * oy) / (2.0 * SOFTNESS_CELLS * SOFTNESS_CELLS)).exp();
                    }
                }
            }
        }
        GridWeights { w2d, w1d }
    })
}

fn uniform_5x5(g: &Ground) -> Vec<u8> {
    let mut h5 = vec![255u8; W * H];
    for y in 0..H {
        let row = y * W;
        for x in 2..W - 2 {
            let c = g.cell[row + x];
            if g.cell[row + x - 2] == c && g.cell[row + x - 1] == c && g.cell[row + x + 1] == c && g.cell[row + x + 2] == c {
                h5[row + x] = c as u8;
            }
        }
    }
    let mut u5 = vec![255u8; W * H];
    for y in 2..H - 2 {
        let row = y * W;
        for x in 2..W - 2 {
            let c = h5[row + x];
            if c != 255 && h5[row - 2 * W + x] == c && h5[row - W + x] == c && h5[row + W + x] == c && h5[row + 2 * W + x] == c {
                u5[row + x] = c;
            }
        }
    }
    u5
}

#[inline]
fn held_from_uniform(c: u8) -> Held {
    if c == Cell::Air as u8 {
        Held { solid: 0.0, wet: 0.0, loose: 0.0, all: 1.0 }
    } else if c == Cell::Water as u8 {
        Held { solid: 0.0, wet: 1.0, loose: 0.0, all: 1.0 }
    } else if c == Cell::Loose as u8 {
        Held { solid: 1.0, wet: 0.0, loose: 1.0, all: 1.0 }
    } else {
        Held { solid: 1.0, wet: 0.0, loose: 0.0, all: 1.0 }
    }
}

fn bed_at_grid(g: &Ground, weights: &[[f32; 5]; 5], cx: i32, cy: i32) -> Bed {
    const JUMP_BETWEEN_PILES: f32 = 7.0;
    let mut votes = [(0u16, 0.0f32); 6];
    let mut hits = [(0u16, 0.0f32, 0.0f32, 0.0f32); 25];
    let mut count = 0usize;
    let mut one_bed = 0u16;
    let mut mixed = false;
    let (y0, y1) = ((-2i32).max(-cy), 2i32.min(H as i32 - 1 - cy));
    let (x0, x1) = ((-2i32).max(-cx), 2i32.min(W as i32 - 1 - cx));
    for dy in y0..=y1 {
        let wy = &weights[(dy + 2) as usize];
        let row = (cy + dy) as usize * W;
        for dx in x0..=x1 {
            let i = row + (cx + dx) as usize;
            if !g.solid(i) { continue; }
            let w = wy[(dx + 2) as usize];
            let b = g.bed[i];
            if count == 0 { one_bed = b; } else if b != one_bed { mixed = true; }
            hits[count] = (b, g.lay[i], g.along[i], w);
            count += 1;
            if let Some(v) = votes.iter_mut().find(|v| v.1 == 0.0 || v.0 == b) { *v = (b, v.1 + w); }
        }
    }
    let bed = if !mixed {
        if count == 0 { 1 } else { one_bed }
    } else {
        votes.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(1, |v| v.0)
    };
    let mut best_w = f32::NEG_INFINITY;
    let mut from = 0.0f32;
    for &(b, lay, _, w) in &hits[..count] {
        if b == bed && w >= best_w { best_w = w; from = lay; }
    }
    let (mut lay, mut along, mut all) = (0.0, 0.0, 1e-6);
    for &(b, l, al, w) in &hits[..count] {
        if b == bed && (l - from).abs() < JUMP_BETWEEN_PILES {
            lay += w * l;
            along += w * al;
            all += w;
        }
    }
    Bed { bed, lay: lay / all, along: along / all }
}

pub fn sun_or_moon(g: &Ground) -> (f32, f32) {
    let d = &g.day;
    let high = |v: f32| H as f32 * (0.50 - 0.50 * v);
    let moon = d.moons.iter().filter(|m| m.dir[1] > 0.0).max_by(|a, b| a.wide_radians.total_cmp(&b.wide_radians));
    match moon { Some(m) if d.stars > 0.5 => (W as f32 * (0.5 + 0.55 * m.dir[0]), high(m.dir[1])), _ => (W as f32 * 0.24, high(d.sun_up)) }
}

fn far_peaks(g: &Ground) -> Vec<[f32; 3]> {
    let own = 0.35 + hash(g.seed ^ 104, 0, 0);
    (0..WIDE).map(|px| {
        let x = (px as f32 + 0.5) / POINTS_PER_CELL as f32;
        [0, 1, 2].map(|k| {
            let ridge = |s: u64, w: f32| 1.0 - (noise(g.seed ^ s, x / w + 40.0 * k as f32, k as f32) - 0.5).abs() * 2.0;
            let range = 0.58 * ridge(101, 520.0 - 120.0 * k as f32) + 0.24 * ridge(102, 150.0) + 0.09 * ridge(103, 41.0);
            H as f32 * [0.44, 0.26, 0.10][k] * (range - 0.34).max(0.0) * 1.3 * own
        })
    }).collect()
}

fn far_land_with_peaks(g: &Ground, x: f32, y: f32, peaks: &[f32; 3], x_shift: &[f32; 3]) -> Option<(usize, u8)> {
    const SHRUNK: [f32; 3] = [4.2, 2.7, 1.7];
    let period = 2.0 * CW as f32 - 2.0;
    (0..3).rev().find_map(|k| {
        let fy = (y - H as f32 * (0.46 + 0.08 * k as f32) + peaks[k]) * SHRUNK[k] + g.skyline;
        if fy < 0.0 { return None; }
        let fx = (x * SHRUNK[k] + x_shift[k]).rem_euclid(period);
        let fx = if fx > CW as f32 - 1.0 { period - fx } else { fx };
        let fy = if fy > CH as f32 - 1.0 { (2.0 * CH as f32 - 2.0 - fy).max(0.0) } else { fy };
        let m = g.far[(fy as usize).min(CH - 1) * CW + fx as usize];
        (m != 0).then_some((k, m))
    })
}

pub fn kind_of(g: &Ground, bed: u16) -> What {
    match g.kinds[bed.max(1) as usize - 1].made { Made::Root => What::Wood, Made::Crystal | Made::Vein => What::Gem, Made::Frozen => What::Ice, _ => What::Stone }
}

#[derive(Clone, Copy, Default)]
struct Held { solid: f32, wet: f32, loose: f32, all: f32 }

impl Held {
    #[inline]
    fn at_grid(g: &Ground, u5: &[u8], weights: &[[f32; 5]; 5], cx: i32, cy: i32) -> Self {
        if cx >= 2 && cy >= 2 && cx < (W - 2) as i32 && cy < (H - 2) as i32 {
            let c = u5[at(cx as usize, cy as usize)];
            if c != 255 { return held_from_uniform(c); }
        }
        let mut held = Held::default();
        let (y0, y1) = ((-2i32).max(-cy), 2i32.min(H as i32 - 1 - cy));
        let (x0, x1) = ((-2i32).max(-cx), 2i32.min(W as i32 - 1 - cx));
        for dy in y0..=y1 {
            let wy = &weights[(dy + 2) as usize];
            let row = (cy + dy) as usize * W;
            for dx in x0..=x1 {
                let w = wy[(dx + 2) as usize];
                held.all += w;
                match g.cell[row + (cx + dx) as usize] {
                    Cell::Air => {}
                    Cell::Water => held.wet += w,
                    Cell::Loose => { held.solid += w; held.loose += w; }
                    _ => held.solid += w,
                }
            }
        }
        held
    }

    #[inline]
    fn at_x_grid(g: &Ground, u5: &[u8], wx: &[f32; 5], cx: i32, y: f32) -> Self {
        let cy = y as i32;
        if y >= 2.0 && cx >= 2 && cy >= 2 && cx < (W - 2) as i32 && cy < (H - 2) as i32 {
            let c = u5[at(cx as usize, cy as usize)];
            if c != 255 { return held_from_uniform(c); }
        }
        let mut held = Held::default();
        let (y0, y1) = ((-2i32).max(-cy), 2i32.min(H as i32 - 1 - cy));
        let (x0, x1) = ((-2i32).max(-cx), 2i32.min(W as i32 - 1 - cx));
        for dy in y0..=y1 {
            let oy = (cy + dy) as f32 + 0.5 - y;
            let wy = (-(oy * oy) * INV_TWO_SOFTNESS_SQ).exp();
            let row = (cy + dy) as usize * W;
            for dx in x0..=x1 {
                let w = wy * wx[(dx + 2) as usize];
                held.all += w;
                match g.cell[row + (cx + dx) as usize] {
                    Cell::Air => {}
                    Cell::Water => held.wet += w,
                    Cell::Loose => { held.solid += w; held.loose += w; }
                    _ => held.solid += w,
                }
            }
        }
        held
    }

    fn is_solid(&self) -> bool { self.solid > 0.5 * self.all }
    fn is_wet(&self) -> bool { !self.is_solid() && self.wet > 0.5 * (self.all - self.solid) }
}

pub struct Winter { pub snow_cells: f32, pub ice_cells: f32 }

impl Winter {
    const LEAST_CELLS: f32 = 0.15;

    pub fn of(g: &Ground) -> Self {
        const METRES_OF_SNOW_FOR_A_MM_OF_WATER: f32 = 0.01;
        const METRES_OF_ICE_FOR_A_MM_OF_WATER: f32 = 0.001;
        let cells = |metres: f32, most: f32| (metres / crate::wind::metres_per_cell(g)).min(most);
        Winter { snow_cells: cells(METRES_OF_SNOW_FOR_A_MM_OF_WATER * g.day.snow_mm, 9.0), ice_cells: cells(METRES_OF_ICE_FOR_A_MM_OF_WATER * g.day.ice_on_standing_water_mm, 16.0) }
    }

    #[inline]
    fn lies_with(&self, g: &Ground, u5: &[u8], wx: &[f32; 5], cx: i32, (x, y): (f32, f32), held: &Held, ice: f32, snow_drop: f32) -> Option<What> {
        const SHUT_FROM_THE_SKY: f32 = 0.45;
        const SHARE_OF_ICE_ABOVE_WATER: f32 = 0.12;
        if ice == 0.0 && snow_drop == 0.0 { return None; }
        let open = |x: f32, y: f32| smooth(&g.shut, x, y) < SHUT_FROM_THE_SKY;
        if held.is_wet() {
            if ice <= 0.0 { return None; }
            let over = Held::at_x_grid(g, u5, wx, cx, y - ice);
            return (!over.is_wet() && !over.is_solid() && open(x, y - ice)).then_some(What::Floe);
        }
        if !open(x, y) { return None; }
        let above_water = SHARE_OF_ICE_ABOVE_WATER * ice;
        if ice > 0.0 && Held::at_x_grid(g, u5, wx, cx, y + above_water).is_wet() { return Some(What::Floe); }
        if snow_drop <= 0.0 { return None; }
        let under = Held::at_x_grid(g, u5, wx, cx, y + snow_drop + above_water);
        (under.is_solid() || ice > 0.0 && under.is_wet()).then_some(What::Drift)
    }
}

fn backdrop_spots_and_beds(g: &Ground) -> (Vec<Spot>, Vec<Bed>) {
    const SHUT_IN: f32 = 0.55;
    const LANES: usize = 8;
    let winter = Winter::of(g);
    let weights = grid_weights();
    let u5 = uniform_5x5(g);
    let peaks = far_peaks(g);
    let x_shift = [0, 1, 2].map(|k| 260.0 * k as f32 + 400.0 * hash(g.seed ^ 90, k as i64, 0));
    let ice_by_x: Vec<f32> = if winter.ice_cells < Winter::LEAST_CELLS {
        vec![0.0; WIDE]
    } else {
        (0..WIDE).map(|px| {
            let x = (px as f32 + 0.5) / POINTS_PER_CELL as f32;
            winter.ice_cells * (0.55 + 0.9 * fbm(g.seed ^ 141, x / 23.0, 0.0))
        }).collect()
    };
    let snow_by_x: Vec<f32> = if winter.snow_cells < Winter::LEAST_CELLS {
        vec![0.0; WIDE]
    } else {
        (0..WIDE).map(|px| {
            let x = (px as f32 + 0.5) / POINTS_PER_CELL as f32;
            winter.snow_cells * (0.8 + 0.4 * noise(g.seed ^ 126, x / 40.0, 0.0))
        }).collect()
    };
    let mut spots = vec![Spot::new(What::Sky, 0, 0.0); WIDE * HIGH];
    let mut beds = vec![Bed::default(); WIDE * HIGH];
    let rows = HIGH.div_ceil(LANES);
    std::thread::scope(|t| {
        for (lane, (sp_chunk, bd_chunk)) in spots.chunks_mut(rows * WIDE).zip(beds.chunks_mut(rows * WIDE)).enumerate() {
            let (u5, peaks, ice_by_x, snow_by_x, winter) = (&u5, &peaks, &ice_by_x, &snow_by_x, &winter);
            let y_base = lane * rows;
            t.spawn(move || {
                let n_rows = sp_chunk.len() / WIDE;
                for ly in 0..n_rows {
                    let py = y_base + ly;
                    let y = (py as f32 + 0.5) / POINTS_PER_CELL as f32;
                    let cy = (py / POINTS_PER_CELL) as i32;
                    let sy = py % POINTS_PER_CELL;
                    let w_sy = &weights.w2d[sy];
                    let row_off = ly * WIDE;
                    for px in 0..WIDE {
                        let x = (px as f32 + 0.5) / POINTS_PER_CELL as f32;
                        let cx = (px / POINTS_PER_CELL) as i32;
                        let sx = px % POINTS_PER_CELL;
                        let w2 = &w_sy[sx];
                        let held = Held::at_grid(g, u5, w2, cx, cy);
                        let p = row_off + px;
                        if held.is_solid() {
                            let bed = bed_at_grid(g, w2, cx, cy);
                            bd_chunk[p] = bed;
                            let what = kind_of(g, bed.bed);
                            sp_chunk[p] = Spot::new(if what == What::Stone && held.loose > 0.5 * held.solid { What::Loose } else { what }, u32::from(bed.bed), 0.0);
                            continue;
                        }
                        if let Some(what) = winter.lies_with(g, u5, &weights.w1d[sx], cx, (x, y), &held, ice_by_x[px], snow_by_x[px]) {
                            sp_chunk[p] = Spot::new(what, 0, 0.0);
                            continue;
                        }
                        if held.is_wet() {
                            sp_chunk[p] = Spot::new(What::Water, 0, 0.0);
                            continue;
                        }
                        let ragged = 0.35 * (fbm(g.seed ^ 82, x / 14.0, y / 14.0) - 0.5) + 0.7 * (fbm(g.seed ^ 83, x / 75.0, y / 75.0) - 0.5);
                        if smooth(&g.shut, x, y) + ragged > SHUT_IN {
                            sp_chunk[p] = Spot::new(What::Cave, 0, 0.0);
                            continue;
                        }
                        sp_chunk[p] = far_land_with_peaks(g, x, y, &peaks[px], &x_shift)
                            .map_or(Spot::new(What::Sky, 0, 0.0), |(k, m)| Spot::new(What::FarLand, (k as u32) << 8 | u32::from(m), k as f32 / 2.0));
                    }
                }
            });
        }
    });
    (spots, beds)
}

struct Pen<'a> { g: &'a Ground, o: &'a mut [Spot], next: u32, borne: Vec<Borne> }

type On<'a> = &'a dyn Fn(&Spot) -> bool;
const ANYTHING: On = &|_| true;
const GROUND: On = &|s| s.what.is_ground() || matches!(s.what, What::Vein | What::Thread | What::Moss);
const NOT_GROUND: On = &|s| !(s.what.is_ground() || matches!(s.what, What::Vein | What::Thread | What::Moss));
const ANYTHING_BUT_ROCK: On = &|s| !matches!(s.what, What::Stone | What::Wood | What::Gem | What::Ice);
const IN_WATER: On = &|s| matches!(s.what, What::Water | What::Weed | What::Swimmer);
const OPEN_SKY: On = &|s| s.what == What::Sky;
const THE_DISTANCE: On = &|s| matches!(s.what, What::Sky | What::FarLand | What::FarWood | What::Star | What::Moon);
const UNDER_THE_SKY: On = &|s| !matches!(s.what, What::Cave | What::Water | What::Vein | What::Thread | What::Moss) && !s.what.is_ground();

fn pointed(long: f32, wide_over_long: f32) -> impl Fn(f32) -> f32 { move |u| 0.95 * long * wide_over_long * (u * (1.0 - u)).max(0.0).sqrt() * (1.15 - 0.45 * u) }

impl Pen<'_> {
    fn piece(&mut self) -> u32 { self.next += 1; self.next }

    fn within(&mut self, (x, y): (f32, f32), r: f32, on: On, ink: impl Fn(f32, f32) -> Option<Spot>) {
        let s = POINTS_PER_CELL as f32;
        if x + r < 0.0 || y + r < 0.0 || x - r > W as f32 || y - r > H as f32 { return; }
        let span = |v: f32, most: usize| (((v - r) * s).max(0.0) as usize, (((v + r) * s).max(0.0) as usize + 1).min(most));
        let ((x0, x1), (y0, y1)) = (span(x, WIDE), span(y, HIGH));
        for py in y0..y1 { for px in x0..x1 {
            let q = &mut self.o[py * WIDE + px];
            if !on(q) { continue; }
            if let Some(spot) = ink((px as f32 + 0.5) / s, (py as f32 + 0.5) / s) { *q = spot; }
        } }
    }

    fn limb(&mut self, a: (f32, f32), b: (f32, f32), (ra, rb): (f32, f32), on: On, spot: Spot) {
        let (ra, rb) = (ra.max(THINNEST_CELLS), rb.max(THINNEST_CELLS));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let inverse = 1.0 / (dx * dx + dy * dy).max(1e-6);
        self.within((0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1)), 0.5 * dx.hypot(dy) + ra.max(rb), on, |x, y| {
            let u = (((x - a.0) * dx + (y - a.1) * dy) * inverse).clamp(0.0, 1.0);
            let off = (x - a.0 - dx * u).hypot(y - a.1 - dy * u) / (ra + (rb - ra) * u);
            (off < 1.0).then(|| Spot { across: share(off), along: share(u), ..spot })
        });
    }

    fn leaf(&mut self, (x0, y0): (f32, f32), turn: f32, long: f32, half_wide_at: impl Fn(f32) -> f32, on: On, spot: Spot) {
        let (dx, dy) = (turn.cos(), turn.sin());
        self.within((x0 + 0.5 * long * dx, y0 + 0.5 * long * dy), 0.75 * long + 0.3, on, |x, y| {
            let (u, v) = (((x - x0) * dx + (y - y0) * dy) / long, (y - y0) * dx - (x - x0) * dy);
            if !(0.0..=1.0).contains(&u) { return None; }
            let half = half_wide_at(u).max(0.5 * THINNEST_CELLS);
            (v.abs() < half).then(|| Spot { across: share(v.abs() / half), along: share(u), ..spot })
        });
    }

    fn round(&mut self, (cx, cy): (f32, f32), r: f32, on: On, spot: Spot) {
        self.within((cx, cy), r, on, |x, y| {
            let d = (x - cx).hypot(y - cy) / r;
            (d < 1.0).then(|| Spot { across: share(d), along: share((y - cy).atan2(x - cx) / TAU + 0.5), ..spot })
        });
    }

    fn tip(&mut self, tip: Tip, at: (f32, f32), turn: f32, size: f32, on: On, spot: Spot) {
        match tip {
            Tip::Bare => {}
            Tip::Bead => self.round(at, size, on, spot),
            Tip::Blade => self.leaf(at, turn, 3.2 * size, pointed(3.2 * size, 0.47), on, spot),
            Tip::Cap => self.within(at, 2.0 * size, on, |x, y| {
                let (u, v) = ((x - at.0) / (1.8 * size), (y - at.1) / size);
                (u.hypot(v) < 1.0 && v < 0.25).then(|| Spot { across: share(u.hypot(v)), ..spot })
            }),
            Tip::Star => for k in 0..5 {
                let a = turn + TAU / 5.0 * k as f32;
                self.limb(at, (at.0 + 1.7 * size * a.cos(), at.1 + 1.7 * size * a.sin()), (0.32 * size, 0.2 * size), on, spot);
            },
        }
    }

    fn body(&mut self, b: &Body, nth: usize, far: bool) {
        const JOINT_OVER_SIZE_CELLS: f32 = 2.5;
        let fine = crate::organ::fine(b, 2);
        let (what, on, hue) = if far { (What::FarWood, THE_DISTANCE, b.t.form.hue) } else { (What::Limb, ANYTHING_BUT_ROCK, b.t.form.hue) };
        let own = (nth as u32) << 12;
        let peak = fine.n.iter().filter(|n| n.alive).map(|n| n.flux).fold(1e-6, f32::max);
        let links: Vec<(usize, usize)> = fine.n.iter().enumerate().filter(|(_, n)| n.alive).flat_map(|(i, n)| n.link.iter().map(move |m| (i, *m as usize))).filter(|(i, m)| m > i).collect();
        let fat = |i: usize| { let n = &fine.n[i]; if b.walk.is_some() { n.r * (1.0 + 0.5 * n.belly.max(n.back).clamp(0.0, 1.5)) } else { n.r } };
        if !far { self.leaves_of(b, nth, 0); }
        for (i, m) in &links {
            let (n, k) = (&fine.n[*i], &fine.n[*m]);
            let joint = (n.way / (JOINT_OVER_SIZE_CELLS * b.s.max(0.4))) as u32 & 0xFFF;
            self.limb((n.x, n.y), (k.x, k.y), (fat(*i), fat(*m)), on, Spot::new(what, own | joint, hue));
        }
        if far { return; }
        for (i, m) in &links {
            const LEAST_SEEN_CELLS: f32 = 0.10;
            let (n, k) = (&fine.n[*i], &fine.n[*m]);
            let carries = 0.34 * (n.flux / peak).sqrt();
            if carries * n.r.min(k.r) < LEAST_SEEN_CELLS { continue; }
            self.limb((n.x, n.y), (k.x, k.y), (carries * n.r, carries * k.r), &|s| matches!(s.what, What::Limb | What::Heart) && s.piece & !0xFFF == own, Spot::new(What::Heart, own, hue));
        }
        self.leaves_of(b, nth, 1);
    }

    fn leaves_of(&mut self, b: &Body, nth: usize, side: i64) {
        self.borne.push(Borne { first_piece: self.next + 1, by: Some(nth) });
        self.each_leaf_of(b, nth, side);
        self.borne.push(Borne { first_piece: self.next + 1, by: None });
    }

    fn each_leaf_of(&mut self, b: &Body, nth: usize, side: i64) {
        let g = self.g;
        for (ni, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.fringe > 0.06 && n.air) {
            if b.t.taste >= 0.62 || n.light <= n.dead || n.light <= 0.004 || !crate::stand::bears_blades(b, n) { continue; }
            let h = |k: i64| hash(g.seed ^ 0xF1 ^ nth as u64, ni as i64, k);
            let grew = n.rest();
            let wet = g.cell[cell_of(grew.x, grew.y)] == Cell::Water;
            let floats = crate::blade::floats(g, n, wet);
            let (big, light) = (crate::blade::breadth(b), smooth(&g.light, grew.x, grew.y));
            for k in (side..crate::blade::borne_by(b, n, wet)).step_by(2) {
                let sign = if (k / 2) % 2 == 0 { 1.0 } else { -1.0 };
                let turn = sign * (0.2 + 2.1 * (0.35 + 0.65 * b.t.form.spread) * h(k));
                let way = (n.dir.0 * turn.cos() - n.dir.1 * turn.sin(), n.dir.0 * turn.sin() + n.dir.1 * turn.cos());
                let way = crate::blade::hangs(way, 0.35 * big * (0.7 - b.t.form.lift), floats);
                let blade = crate::blade::Blade::on(b, n, light, wet, h(k + 20));
                let out = if b.t.form.tuft > 0.6 { 0.0 } else { 3.4 * n.s * h(k + 80) / big.max(1.0) };
                let back = 2.0 * n.s * h(k + 40);
                let from = (n.x - n.dir.0 * back + way.0 * out, n.y - n.dir.1 * back + way.1 * out);
                let spot = Spot::new(What::Leaf, self.piece(), crate::blade::Leafage::of(b).hue_of_one(h(k + 60)));
                self.leaf(from, way.1.atan2(way.0), blade.long_cells, |u| blade.half_wide_at(u), ANYTHING_BUT_ROCK, spot);
            }
        }
    }

    fn holder(&mut self, sea: &Sea, h: &Holder, p: &Pose) {
        let (shape, sort) = (&sea.shapes[h.shape], &sea.sorts[h.sort]);
        let girth = |i: usize| (shape.r[i] * h.tall * sort.stout).clamp(THINNEST_CELLS, 0.35 + 0.055 * h.tall);
        let (stem, head) = (Spot::new(What::Weed, self.piece(), sort.form.hue), (sort.form.hue + 0.16 + 0.55 * sort.form.beat).fract());
        for i in 1..shape.at.len() { let from = shape.from[i] as usize; self.limb(p.at[from], p.at[i], (girth(from), girth(i)), IN_WATER, stem); }
        let size = (0.24 + 0.030 * h.tall).min(1.9);
        for i in 1..shape.at.len() {
            let (at, from) = (p.at[i], p.at[shape.from[i] as usize]);
            let way = (at.1 - from.1).atan2(at.0 - from.0);
            let roll = |k: i64| hash(self.g.seed ^ 0x701 ^ (h.luck * 1e6) as u64, i as i64, k);
            let (leafy, tip) = (h.tall > 3.0 && roll(0) < sort.leafy, size * (0.45 + roll(4).sq()));
            let (leaf, side) = ((sort.leaf_over_tall * h.tall).clamp(0.5, 8.0) * (0.7 + 0.6 * roll(2)), if i % 2 == 0 { 1.0 } else { -1.0 });
            let spot = Spot::new(What::Weed, self.piece(), head);
            if leafy { self.leaf(at, way + side * (0.45 + 0.7 * sort.form.spread), leaf, pointed(leaf, 0.14 + 0.5 * sort.form.blade), IN_WATER, spot); }
            if !shape.ends[i] { continue; }
            match sort.end {
                End::Bare => {}
                End::Bead | End::Cup => self.round(at, tip, IN_WATER, spot),
                End::Blade => self.leaf(at, way, 4.2 * tip, pointed(4.2 * tip, 0.36), IN_WATER, spot),
                End::Fringe => for k in 0..5 {
                    let a = way + 0.42 * (k as f32 - 2.0);
                    self.limb(at, (at.0 + 2.6 * tip * a.cos(), at.1 + 2.6 * tip * a.sin()), (0.2 * tip, 0.1), IN_WATER, spot);
                },
            }
        }
    }

    fn swimmer(&mut self, line: &Line, one: &One, s: &Swimmer, (way, here): (&crate::follow::Way, f32)) {
        const PARTS: usize = 20;
        const PARTS_IN_A_PIECE: usize = 3;
        const HEAD_OVER_LONG: f32 = 0.42;
        let long = one.long;
        let effort = (s.vx.hypot(s.vy) / line.easy_speed(long)).min(1.5);
        let beat = TAU * (s.strokes + one.luck);
        let widest = long * (0.075 + 0.045 * line.winds) * (1.0 - line.jets) * (effort / (effort + 0.18)) * (0.8 + 0.4 * effort);
        let (reach, squeeze) = (line.cuts_corners_over_long() * long, 1.0 + 0.30 * line.jets * beat.sin());
        let bent = 0.5f32.ln() / (0.18 + 0.30 * line.form.tip).ln();
        let share_of = |k: usize| k as f32 / PARTS as f32;
        let half_deep = |k: usize| { let u = share_of(k); (0.5 * line.deep_over_long * (PI * u.powf(bent)).sin().max(0.0).powf(0.75).max(0.10 * (1.0 - u) + 0.05) * long * squeeze).max(THINNEST_CELLS) };
        let middle: Vec<(f32, f32)> = (0..=PARTS).map(|k| way.softly_at(here + (HEAD_OVER_LONG - share_of(k)) * long, reach)).collect();
        let spine: Vec<(f32, f32)> = (0..=PARTS).map(|k| {
            let (a, z, u) = (middle[k.saturating_sub(1)], middle[(k + 1).min(PARTS)], share_of(k));
            let l = (a.0 - z.0).hypot(a.1 - z.1).max(1e-3);
            let by = widest * ((3.9 - 1.65 * effort.min(1.0)) * (u - 1.0)).exp() * (beat - TAU * u / line.wave_over_long()).sin();
            (middle[k].0 + by * (a.1 - z.1) / l, middle[k].1 - by * (a.0 - z.0) / l)
        }).collect();
        let (own, fin) = (self.piece() << 5, (line.form.hue + 0.3 + 0.4 * line.form.beat).fract());
        let (tail, before) = (spine[PARTS], spine[PARTS - 3]);
        let turn = (tail.1 - before.1).atan2(tail.0 - before.0);
        let long_fin = long * (0.16 + 0.2 * line.form.blade) * (1.0 - 0.6 * line.winds);
        for side in [-1.0, 1.0] { self.leaf(tail, turn + 0.45 * side, long_fin, pointed(long_fin, 0.35), IN_WATER, Spot::new(What::Swimmer, own | 31, fin)); }
        for k in 0..PARTS { self.limb(spine[k], spine[k + 1], (half_deep(k), half_deep(k + 1)), IN_WATER, Spot::new(What::Swimmer, own | (k / PARTS_IN_A_PIECE) as u32, line.form.hue)); }
    }
}

impl Backdrop {
    pub fn of(g: &Ground) -> Self {
        let ((spots, beds), light) = std::thread::scope(|t| {
            let light = t.spawn(|| bounced(g));
            let sb = backdrop_spots_and_beds(g);
            (sb, light.join().expect("bounced light"))
        });
        Backdrop { spots, beds, light }
    }
}

impl<'a> Sheet<'a> {
    pub fn of(scene: &'a Scene, posed: &Life, sec: f32) -> Self {
        let g = &scene.ground;
        let still = scene.backdrop.get_or_init(|| Backdrop::of(g));
        let mut spots = still.spots.clone();
        let mut pen = Pen { g, o: &mut spots, next: 0, borne: vec![] };
        let given = Now { brush: &scene.wind.brush, sec };
        lights_of_the_night(&mut pen);
        for (n, b) in scene.far.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.t.stiff > 0.3) { pen.body(b, n, true); }
        inside_the_ground(&mut pen);
        fruits(&mut pen);
        let (sea, moment) = (&scene.sea, scene.sway(sec));
        let poses = sea.poses(&moment);
        let in_front = |h: &Holder| h.near_the_eye || h.in_rock;
        for (h, p) in sea.holders.iter().zip(&poses).filter(|(h, _)| !in_front(h)) { pen.holder(sea, h, p); }
        for (n, (s, one)) in scene.shoals.at(sec).iter().zip(&scene.shoals.each).enumerate() {
            if let Some(lies) = scene.shoals.lies(n, sec) { pen.swimmer(&scene.shoals.lines[one.line], one, s, lies); }
        }
        for (h, p) in sea.loose.iter().zip(sea.loose_poses(&sea.loose, 1.0, &moment)) { pen.holder(sea, h, &p); }
        small_life(&mut pen, &|x| scene.wind.push(x, sec), &given);
        for (n, b) in posed.bodies.iter().enumerate().filter(|(_, b)| b.alive) { pen.body(b, n, false); }
        for (h, p) in sea.holders.iter().zip(&poses).filter(|(h, _)| in_front(h)) { pen.holder(sea, h, p); }
        passing(&mut pen, scene, sec);
        meals(&mut pen, scene, posed, sec);
        falling(&mut pen, scene, sec);
        let borne = pen.borne;
        Sheet { spots, still, borne }
    }
}

fn bounced(g: &Ground) -> Vec<f32> {
    const LIGHT_THE_EYE_BRINGS: f32 = 0.13;
    let mut v: Vec<f32> = g.light.iter().map(|l| l.max(LIGHT_THE_EYE_BRINGS)).collect();
    let keep: Vec<f32> = (0..W * H).map(|i| if g.solid(i) { 0.985 } else { 0.9985 }).collect();
    for s in 0..24 { for q in W + 1..W * H - W - 1 {
        let i = if s % 2 == 0 { q } else { W * H - 1 - q };
        if i % W == 0 || i % W == W - 1 { v[i] = v[if i % W == 0 { i + 1 } else { i - 1 }]; continue; }
        v[i] = v[i].max((v[i - 1] + v[i + 1] + v[i - W] + v[i + W]) * 0.25 * keep[i]);
    } }
    v
}

fn lights_of_the_night(pen: &mut Pen) {
    const CELLS_PER_RADIAN: f32 = W as f32 / 1.05;
    const CELLS_BETWEEN_STARS: usize = 26;
    let (seed, d) = (pen.g.seed, &pen.g.day);
    if d.stars > 0.0 { for n in 0..(W * H / (CELLS_BETWEEN_STARS * CELLS_BETWEEN_STARS)) as i64 {
        let h = |k: i64| hash(seed ^ 120, n, k);
        if h(3) > d.stars { continue; }
        pen.tip(Tip::Star, (h(0) * W as f32, h(1) * H as f32 * 0.6), h(4) * TAU, 0.35 + 0.9 * h(2).cube(), OPEN_SKY, Spot::new(What::Star, n as u32, h(2)));
    } }
    for (n, m) in d.moons.iter().enumerate().filter(|(_, m)| m.dir[1] > 0.0 && m.wide_radians > 0.0015) {
        let (r, middle) = (0.5 * m.wide_radians * CELLS_PER_RADIAN, (W as f32 * (0.5 + 0.55 * m.dir[0]), H as f32 * (0.50 - 0.50 * m.dir[1])));
        let away = if d.sun_east < m.dir[0] { -1.0 } else { 1.0 };
        let (lit, spot) = (m.lit, Spot::new(What::Moon, n as u32, 0.0));
        pen.within(middle, r, OPEN_SKY, |x, y| {
            let (u, v) = (away * (x - middle.0) / r, (y - middle.1) / r);
            (u * u + v * v < 1.0 && u > (1.0 - v * v).sqrt() * (1.0 - 2.0 * lit)).then(|| Spot { across: share(u.hypot(v)), ..spot })
        });
    }
}

fn inside_the_ground(pen: &mut Pen) {
    let g = pen.g;
    for v in &g.seep.veins { let r = 0.18 + 0.45 * v.flow.sqrt(); pen.limb(v.a, v.b, (r, r), GROUND, Spot::new(What::Vein, 0, 0.0)); }
    for (n, t) in g.net.threads.iter().enumerate() { pen.limb(t.a, t.b, (t.r, t.r), GROUND, Spot::new(What::Thread, (t.kind as u32) << 24 | (n as u32 & 0xFF_FFFF), g.net.kinds[t.kind].form.hue)); }
}

fn fruits(pen: &mut Pen) {
    const STEPS_UP_THE_STALK: usize = 10;
    let g = pen.g;
    for (n, t) in g.net.fruits.iter().enumerate() {
        let form = g.net.kinds[t.kind].form;
        let (thin, own) = (t.thin(&form), (t.kind as u32) << 24 | n as u32);
        for k in 0..STEPS_UP_THE_STALK {
            let (u, v) = (k as f32 / STEPS_UP_THE_STALK as f32, (k + 1) as f32 / STEPS_UP_THE_STALK as f32);
            pen.limb(t.stalk(g.seed, n, u), t.stalk(g.seed, n, v), (thin * (1.5 - 0.6 * u), thin * (1.5 - 0.6 * v)), NOT_GROUND, Spot::new(What::Stalk, own, form.hue));
        }
        let head = t.size * (0.20 + 0.30 * form.blade) * (0.8 + 0.4 * hash(g.seed ^ 0x3EC, n as i64, 2));
        let (hx, hy) = t.stalk(g.seed, n, 1.0);
        let up = if t.off_wall.1 > 0.4 { 1.0 } else { -1.0 };
        let (lobes, spot) = (9.0 + (t.kind % 4) as f32, Spot::new(What::Cap, own, form.hue));
        pen.within((hx, hy), 2.0 * head, NOT_GROUND, |x, y| {
            let (u, v) = ((x - hx) / head, (y - hy) * up / head);
            let turn = v.atan2(u);
            let far = if form.tip < 0.34 { u.hypot(v * (1.2 + form.lift)) + if v < -0.35 { 1.0 } else { 0.0 } } else if form.tip < 0.67 { u.hypot(v / (1.1 + 0.6 * form.lift)) } else { u.hypot(v) / (1.0 + 0.35 * form.cut * (turn * lobes).cos()) };
            let far = far / (1.0 + 0.07 * (turn * lobes).cos());
            (far < 1.0).then(|| Spot { across: share(far), along: share(turn / TAU + 0.5), ..spot })
        });
    }
}

fn small_life(pen: &mut Pen, push: &dyn Fn(f32) -> f32, given: &Now) {
    let g = pen.g;
    for f in &g.seep.films { for q in f.path.windows(3).step_by(2) { let r = 0.3 + 0.5 * f.flow; pen.limb(q[0], q[2], (r, r), ANYTHING, Spot::new(What::Vein, 1, 0.0)); } }
    for s in &g.small.sprigs {
        if !g.solid(cell_of(s.x, s.y)) { continue; }
        let (sort, shape) = (&g.small.sorts[s.sort], &g.small.shapes[s.sort][s.shape]);
        let sway = if s.face { 0.0 } else { BEND_OVER_TALL * push(s.x) * (1.0 - g.shut[cell_of(s.x, s.y)]).max(0.0) };
        let moved = given.moved(place_of_sprig(s), || g.small.plant_of(s));
        let on: On = if s.face { GROUND } else { NOT_GROUND };
        let own = pen.piece();
        for (k, l) in shape.links.iter().enumerate() {
            let r = l.r * s.tall;
            pen.limb(moved.from_foot_of(k + 1, s.place(l.a, sway)), moved.end(k + 1, s.place(l.b, sway)), (r, r), on, Spot::new(if s.face { What::Moss } else { What::Sprig }, own, sort.form.hue));
        }
        let head = (sort.form.hue + 0.22 + 0.5 * sort.form.beat).fract();
        for (x, y, turn) in &shape.tips {
            let k = if moved.is_still() { 0 } else { shape.links.iter().position(|l| l.b == (*x, *y)).map_or(0, |k| k + 1) };
            let spot = Spot::new(if s.face { What::Moss } else { What::Head }, pen.piece(), head);
            pen.tip(sort.tip, moved.end(k, s.place((*x, *y), sway)), turn + s.up.0.atan2(-s.up.1) + moved.turn(k), s.head_cells(sort), on, spot);
        }
    }
    for s in &g.small.strands {
        const CELLS_BETWEEN_LEAVES: f32 = 2.6;
        let sort = &g.small.sorts[s.sort];
        let shared = (1.0 - g.shut[cell_of(s.x, s.y)]).max(0.30);
        let moved = given.moved(place_of_strand(s), || Plant::hanging((s.x, s.y), s.long, s.thick));
        let place = |u: f32| {
            let (aside, down) = (moved.at_share(u), u * s.long);
            let (curl, swing) = (0.045 * s.long * (6.0 * u + 40.0 * s.luck).sin() * u, BEND_OVER_TALL * shared * push(s.x + 0.25 * down) * u * u * s.long.min(30.0));
            (s.x + curl + swing + aside.0, s.y + down + aside.1)
        };
        let pieces = (s.long / CELLS_BETWEEN_LEAVES).ceil().max(2.0) as usize;
        let head = (sort.form.hue + 0.22 + 0.5 * sort.form.beat).fract();
        for k in 0..pieces {
            let (u, v) = (k as f32 / pieces as f32, (k + 1) as f32 / pieces as f32);
            let (own, thick) = (pen.piece(), s.thick * (1.0 - 0.7 * u));
            pen.limb(place(u), place(v), (thick, thick), NOT_GROUND, Spot::new(What::Sprig, own, sort.form.hue));
            let size = 0.9 * (0.5 + 0.08 * s.long.sqrt()) * (1.15 - 0.7 * v);
            pen.tip(sort.tip, place(v), if k % 2 == 0 { 0.55 } else { 2.59 }, size, NOT_GROUND, Spot::new(What::Head, own, head));
        }
    }
    for (n, f) in g.small.foliage.iter().enumerate() { for (k, t) in f.twigs.iter().enumerate() {
        let (leaf, h) = (&f.leaf, |j: usize, s: i64| hash(g.seed ^ 0x531 ^ (n as u64) << 32, (k * 16 + j) as i64, s));
        let pushed = given.moved(place_of_twig(t), || Plant::leaf((t.x, t.y), t.turn, leaf.long_cells)).turn(1);
        for j in 0..(leaf.each + h(0, 9)) as usize {
            let long = leaf.long_cells * (0.55 + 0.75 * h(j, 0));
            let turn = t.turn + 2.6 * (h(j, 1) - 0.5) + 0.22 * push(t.x) * (0.6 + 0.8 * h(j, 6));
            let turn = turn.sin().atan2(turn.cos());
            let turn = turn + (0.5 * PI - turn) * 0.55 * leaf.hang * f32::from(turn > -2.6) + pushed * (0.7 + 0.6 * h(j, 7));
            let spot = Spot::new(What::Leaf, pen.piece(), (leaf.hue + 0.12 * (h(j, 3) - 0.5)).clamp(0.0, 1.0));
            pen.leaf((t.x + 0.5 * long * (h(j, 4) - 0.5), t.y + 0.5 * long * (h(j, 5) - 0.5)), turn, long, pointed(long, leaf.wide_over_long), ANYTHING, spot);
        }
    } }
}

fn passing(pen: &mut Pen, scene: &Scene, sec: f32) {
    let g = pen.g;
    let pull = 9.8 * g.land.gravity() / crate::wind::metres_per_cell(g);
    for (n, e) in g.seep.exits.iter().enumerate() {
        let d = e.dripping(g.seed, n, scene.seconds, pull);
        let (r, since, spot) = (0.35 + 0.45 * e.flow, (sec + d.lead).rem_euclid(d.wait), Spot::new(What::Drop, n as u32, 0.0));
        pen.round((e.x, e.ceiling + 0.4 * r), 1.2 * r * (since / d.wait).sqrt() + 0.05, NOT_GROUND, spot);
        for t in (0..(d.falls / d.wait).ceil() as usize + 1).map(|k| since + k as f32 * d.wait).filter(|t| *t < d.falls) {
            let y = e.ceiling + 0.5 * pull * t * t;
            pen.limb((e.x, y - (0.02 * pull * t).min(3.0)), (e.x, y), (0.3 * r, r), NOT_GROUND, spot);
        }
    }
    for (n, c) in g.crawl.at(g.seed, sec, scene.seconds) {
        let l = &g.crawl.lines[n];
        let long = l.long_cells.max(0.9);
        let (x, y) = (c.x + 0.25 * long * c.up.0, c.y + 0.25 * long * c.up.1);
        let own = pen.piece() << 4;
        for k in 0..l.parts as u32 {
            let u = ((k as f32 + 0.5) / l.parts as f32 - 0.5) * long;
            pen.round((x - u * c.way.0, y - u * c.way.1), (l.slim * long).max(0.25), ANYTHING, Spot::new(What::Crawler, own | k & 15, l.hue));
        }
        if let Some(hue) = c.load { pen.round((x + 0.6 * long * c.way.0, y + 0.6 * long * c.way.1), 0.19 * long, ANYTHING, Spot::new(What::Head, own, hue)); }
    }
    for s in scene.shed.at(sec) {
        const LEAST_SEEN: f32 = 0.35;
        const FALLEN: u32 = 1 << 31;
        if s.cover < LEAST_SEEN { continue; }
        let (part, pose, half) = (&s.flake.part, s.pose, 0.5 * s.flake.part.long_cells);
        let spot = Spot::new(What::Leaf, (s.flake.path[0].x.to_bits() ^ s.flake.leaves_at.to_bits()) | FALLEN, part.grew_on.hue());
        match part.tip {
            Tip::Blade | Tip::Bare => {
                let from = (pose.x - half * pose.turn.cos(), pose.y - half * pose.turn.sin());
                let plain = pointed(part.long_cells, part.wide_over_long);
                pen.leaf(from, pose.turn, part.long_cells, |u| pose.faces * part.blade.as_ref().map_or_else(|| plain(u), |b| b.half_wide_at(u)), ANYTHING, spot);
            }
            Tip::Star => pen.tip(Tip::Star, (pose.x, pose.y), pose.turn, half / 1.7, ANYTHING, spot),
            Tip::Bead | Tip::Cap => pen.round((pose.x, pose.y), half, ANYTHING, spot),
        }
    }
    for (f, one) in scene.flight.at(sec).iter().zip(&scene.flock.flyers) {
        let half = (0.175 * f.s).max(0.5);
        let speed = f.vx.hypot(f.vy);
        let (dx, dy) = if speed > 0.5 { (f.vx / speed, 0.45 * f.vy / speed) } else { (if hash(77, one.line as i64, f.x as i64) < 0.5 { -1.0 } else { 1.0 }, 0.0) };
        let (hue, own) = (hash(g.seed ^ 91, one.line as i64, 3), pen.piece() << 2);
        for (k, lean) in [(1u32, 0.35f32), (2, -0.35)] {
            let long = half * (0.9 + 1.6 * f.up);
            pen.leaf((f.x, f.y), (-(0.35 + 0.85 * f.up)).atan2(0.2 - dx.signum() * lean), long, pointed(long, 0.75), NOT_GROUND, Spot::new(What::Flyer, own | k, hue));
        }
        pen.limb((f.x - half * dx, f.y - half * dy), (f.x + half * dx, f.y + half * dy), (0.16 * half, 0.36 * half), NOT_GROUND, Spot::new(What::Flyer, own, hue));
    }
}

fn meals(pen: &mut Pen, scene: &Scene, posed: &Life, sec: f32) {
    let s = POINTS_PER_CELL as f32;
    let o = &mut *pen.o;
    scene.flow.stretches(pen.g, posed, sec, |t, fullness| {
        let [a, b] = t.ends;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let r = t.wide[0].max(t.wide[1]).max(0.3);
        let span = |p: f32, q: f32, most: usize| (((p.min(q) - r) * s).max(0.0) as usize, (((p.max(q) + r) * s).max(0.0) as usize + 1).min(most));
        let ((x0, x1), (y0, y1)) = (span(a.0, b.0, WIDE), span(a.1, b.1, HIGH));
        for py in y0..y1 { for px in x0..x1 {
            let q = &mut o[py * WIDE + px];
            if !matches!(q.what, What::Thread | What::Heart | What::Wood | What::Stalk | What::Limb) { continue; }
            let (rx, ry) = ((px as f32 + 0.5) / s - a.0, (py as f32 + 0.5) / s - a.1);
            let u = ((rx * dx + ry * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            let off = (rx - dx * u).hypot(ry - dy * u) / (t.wide[0] + (t.wide[1] - t.wide[0]) * u).max(0.3);
            if off > 1.0 { continue; }
            let full = if t.meets_midway { (1.0 - 2.0 * u.min(1.0 - u)) * fullness(t.seconds[usize::from(u >= 0.5)]) } else { fullness(t.seconds[0] + (t.seconds[1] - t.seconds[0]) * u) };
            q.fed = q.fed.max(share(t.much * (1.0 - off * off) * full));
        } }
    });
}

fn falling(pen: &mut Pen, scene: &Scene, sec: f32) {
    let (g, d) = (pen.g, &pen.g.day);
    if d.falls_mm_per_hour < 0.02 { return; }
    let (round, high) = (scene.seconds, H as f32 * 1.2);
    for (snows, falls) in [(false, d.falls_mm_per_hour * (1.0 - d.falls_as_snow)), (true, d.falls_mm_per_hour * d.falls_as_snow)] {
        let many = (if snows { 2600.0 } else { 1500.0 } * falls.sqrt()).min(3600.0) as i64;
        for n in 0..many {
            let h = |k: i64| hash(g.seed ^ 130 ^ u64::from(snows), n, k);
            let near = h(0).sq();
            let speed = if snows { 45.0 + 65.0 * near } else { 750.0 + 650.0 * near };
            let speed = (speed * round / high).round().max(1.0) * high / round;
            let lean = if snows { 1.3 } else { 0.34 } * scene.wind.force;
            let y = (h(1) * high + speed * sec).rem_euclid(high) - 0.1 * H as f32;
            let x = (h(2) * 1.4 * W as f32 + lean * y).rem_euclid(1.4 * W as f32) - 0.2 * W as f32;
            if g.shut[cell_of(x, y)] > 0.4 { continue; }
            if snows {
                let sway = 2.5 * (TAU * (sec / round * (1.0 + (h(3) * 3.0).floor()) + h(4))).sin();
                pen.round((x + sway, y), 0.45 + 0.9 * near, UNDER_THE_SKY, Spot::new(What::Snow, n as u32, near));
            } else {
                let long = 7.0 + 16.0 * near;
                pen.limb((x - lean * long, y - long), (x, y), (0.10, 0.17 + 0.12 * near), UNDER_THE_SKY, Spot::new(What::Rain, n as u32, near));
            }
        }
    }
}

pub fn hue_of(c: [f32; 3]) -> f32 { ((3f32.sqrt() * (c[1] - c[2])).atan2(2.0 * c[0] - c[1] - c[2]) / TAU).rem_euclid(1.0) }

pub fn cells_from_an_edge(is_edge_between: impl Fn(usize, usize) -> bool + Sync, most: f32) -> Vec<f32> {
    const LANES: usize = 8;
    let step = 1.0 / POINTS_PER_CELL as f32;
    let slant = step * std::f32::consts::SQRT_2;
    let mut far = each_point(most, |p| {
        let (x, y) = (p % WIDE, p / WIDE);
        let differs = |q: usize| is_edge_between(p, q);
        if (x > 0 && differs(p - 1)) || (x + 1 < WIDE && differs(p + 1)) || (y > 0 && differs(p - WIDE)) || (y + 1 < HIGH && differs(p + WIDE)) { 0.5 * step } else { most }
    });
    let reach = ((most - 0.5 * step).max(0.0) / step).ceil() as usize;
    let rows = HIGH.div_ceil(LANES);
    if reach == 0 || reach + 2 >= rows {
        for y in 1..HIGH { for x in 1..WIDE - 1 {
            let p = y * WIDE + x;
            far[p] = far[p].min(far[p - 1] + step).min(far[p - WIDE] + step).min(far[p - WIDE - 1] + slant).min(far[p - WIDE + 1] + slant);
        } }
        for y in (0..HIGH - 1).rev() { for x in (1..WIDE - 1).rev() {
            let p = y * WIDE + x;
            far[p] = far[p].min(far[p + 1] + step).min(far[p + WIDE] + step).min(far[p + WIDE + 1] + slant).min(far[p + WIDE - 1] + slant);
        } }
        return far;
    }
    let fwd_row = |prev: &[f32], cur: &mut [f32]| {
        for x in 1..WIDE - 1 {
            cur[x] = cur[x]
                .min(cur[x - 1] + step)
                .min(prev[x] + step)
                .min(prev[x - 1] + slant)
                .min(prev[x + 1] + slant);
        }
    };
    let bwd_row = |next: &[f32], cur: &mut [f32]| {
        for x in (1..WIDE - 1).rev() {
            cur[x] = cur[x]
                .min(cur[x + 1] + step)
                .min(next[x] + step)
                .min(next[x + 1] + slant)
                .min(next[x - 1] + slant);
        }
    };
    // Forward pass in parallel strips using reach+1 warmup rows copied before mutation.
    let fwd_halo: Vec<Vec<f32>> = (0..LANES).map(|lane| {
        let y0 = (lane * rows).min(HIGH);
        if y0 == 0 { return Vec::new(); }
        let start = y0.saturating_sub(reach + 1);
        far[start * WIDE..y0 * WIDE].to_vec()
    }).collect();
    std::thread::scope(|t| {
        for (lane, chunk) in far.chunks_mut(rows * WIDE).enumerate() {
            let halo = &fwd_halo[lane];
            t.spawn(move || {
                let n_rows = chunk.len() / WIDE;
                if n_rows == 0 { return; }
                if lane == 0 {
                    for ly in 1..n_rows {
                        let (prev, rest) = chunk.split_at_mut(ly * WIDE);
                        fwd_row(&prev[(ly - 1) * WIDE..ly * WIDE], &mut rest[..WIDE]);
                    }
                } else {
                    let h_rows = halo.len() / WIDE;
                    let mut prev = halo[..WIDE].to_vec();
                    let mut cur = vec![0.0f32; WIDE];
                    for r in 1..h_rows {
                        cur.copy_from_slice(&halo[r * WIDE..(r + 1) * WIDE]);
                        fwd_row(&prev, &mut cur);
                        std::mem::swap(&mut prev, &mut cur);
                    }
                    fwd_row(&prev, &mut chunk[..WIDE]);
                    for ly in 1..n_rows {
                        let (p_slice, rest) = chunk.split_at_mut(ly * WIDE);
                        fwd_row(&p_slice[(ly - 1) * WIDE..ly * WIDE], &mut rest[..WIDE]);
                    }
                }
            });
        }
    });
    // Backward pass in parallel strips using reach+1 warmup rows copied after forward pass.
    let bwd_halo: Vec<Vec<f32>> = (0..LANES).map(|lane| {
        let y1 = ((lane + 1) * rows).min(HIGH);
        if y1 >= HIGH { return Vec::new(); }
        let end = (y1 + reach + 1).min(HIGH);
        far[y1 * WIDE..end * WIDE].to_vec()
    }).collect();
    std::thread::scope(|t| {
        for (lane, chunk) in far.chunks_mut(rows * WIDE).enumerate() {
            let halo = &bwd_halo[lane];
            t.spawn(move || {
                let n_rows = chunk.len() / WIDE;
                if n_rows == 0 { return; }
                if halo.is_empty() {
                    for ly in (0..n_rows.saturating_sub(1)).rev() {
                        let (head, tail) = chunk.split_at_mut((ly + 1) * WIDE);
                        bwd_row(&tail[..WIDE], &mut head[ly * WIDE..(ly + 1) * WIDE]);
                    }
                } else {
                    let h_rows = halo.len() / WIDE;
                    let mut next = halo[(h_rows - 1) * WIDE..h_rows * WIDE].to_vec();
                    let mut cur = vec![0.0f32; WIDE];
                    for r in (0..h_rows - 1).rev() {
                        cur.copy_from_slice(&halo[r * WIDE..(r + 1) * WIDE]);
                        bwd_row(&next, &mut cur);
                        std::mem::swap(&mut next, &mut cur);
                    }
                    bwd_row(&next, &mut chunk[(n_rows - 1) * WIDE..n_rows * WIDE]);
                    for ly in (0..n_rows - 1).rev() {
                        let (head, tail) = chunk.split_at_mut((ly + 1) * WIDE);
                        bwd_row(&tail[..WIDE], &mut head[ly * WIDE..(ly + 1) * WIDE]);
                    }
                }
            });
        }
    });
    far
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_winter(snow_mm: f32, ice_on_standing_water_mm: f32) -> Vec<Spot> {
        let mut g = crate::tests::plain_ground(521).clone();
        g.day = crate::day::Day { snow_mm, ice_on_standing_water_mm, ..Default::default() };
        Backdrop::of(&g).spots
    }

    fn many(spots: &[Spot], what: What) -> usize { spots.iter().filter(|s| s.what == what).count() }

    #[test]
    fn snow_lies_on_the_ground_and_never_replaces_it() {
        let (summer, winter) = (in_winter(0.0, 0.0), in_winter(80.0, 0.0));
        assert_eq!(many(&summer, What::Drift), 0);
        assert!(many(&winter, What::Drift) > 1000, "{}", many(&winter, What::Drift));
        assert!(summer.iter().zip(&winter).all(|(s, w)| w.what == s.what || w.what == What::Drift && !s.what.is_ground() && s.what != What::Water));
    }

    #[test]
    fn deeper_snow_covers_more() {
        assert!(many(&in_winter(160.0, 0.0), What::Drift) > many(&in_winter(40.0, 0.0), What::Drift));
    }

    #[test]
    fn a_picture_says_which_body_is_at_a_point() {
        let mut grown = crate::World::grow(&crate::Recipe::of_seed(405));
        for _ in 0..40 { grown.step(); }
        let scene = grown.scene(&crate::Moment::default());
        let sheet = Sheet::of(&scene, &scene.life.blown(&scene.ground, &scene.wind, 0.0), 0.0);
        let named = (0..WIDE * HIGH).filter_map(|p| sheet.body_at(p)).collect::<std::collections::BTreeSet<_>>();
        assert!(named.len() > 5, "{} bodies in sight", named.len());
        assert!(named.iter().all(|nth| scene.life.bodies[*nth].alive));
    }

    #[test]
    #[cfg(feature = "default_look")]
    fn a_map_tells_a_hollow_backed_by_old_wood_from_one_backed_by_rock() {
        let scene = crate::World::grow(&crate::Recipe::of_seed(405)).scene(&crate::Moment::default());
        let sheet = Sheet::of(&scene, &scene.life.blown(&scene.ground, &scene.wind, 0.0), 0.0);
        let told = scene.what_is_where().pixels;
        let wood = crate::world::Scene::OLD_WOOD_BEHIND_A_HOLLOW;
        let count = |kind: u8| told.iter().filter(|t| t[0] == kind).count();
        assert!(count(wood) > 20_000, "{} cells of wood behind hollows", count(wood));
        assert!(count(What::Cave as u8) > 2_000, "{} cells of other hollows", count(What::Cave as u8));
        assert!((0..W * H).filter(|cell| told[*cell][0] == wood).all(|cell| sheet.spots[middle_of_cell(cell)].what == What::Cave));
    }
}
