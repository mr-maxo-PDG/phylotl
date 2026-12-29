//! Neutral proof view. Every mark is read off a field, a bed or a node; a cartridge would replace this whole file.
//!
//! Sections, by line:
//!   55  colour mixing and lit colour
//!   71  sunlight through leaves and stems
//!   97  what counts as a hollow, and where a wall shows behind the open
//!  112  bounced light and blur
//!  129  rock faces, and the wall seen behind a hollow
//!  294  soil
//!  327  sky, far land, stars and clouds
//!  421  floating ice and lying snow
//!  485  crystal
//!  538  the whole picture, in the order things are laid on it
//!  733  order from far to near, picture windows, dots
//!  772  thread-body
//!  873  light that living things give off
//!  952  flyers and falling leaves
//! 1031  far wood behind, and the near bank in front
//! 1087  fossils
//! 1121  pigments and caps
//! 1159  turf
//! 1181  bodies cut open: organs and the plate
//! 1299  skin, outlines, webs and shoots
//! 1400  proof sheets of growth and shape
//! 1461  eyes and other senses
//! 1552  limbs and tissue
//! 1653  leaves and hairs
//! 1714  tests
use crate::body::Form;
use crate::rng::Rng;
use crate::growth::{self, Habit};
use crate::body::{Body, Life, Node};
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::history::{Made, CH, CW};
use crate::law::Powers;
use crate::organ::{GUT, POD, PUMP, SAC};
use crate::blade::thirst;
pub use crate::pixels::{around, mean, C, OUT};
use crate::rng::{fbm, hash, noise};

/// Samples per picture pixel side, averaged at the end.
const FINE: usize = 2;
pub const S: usize = OUT * FINE;
const PW: usize = W * S;
const PH: usize = H * S;
const SUN: [f32; 3] = [-0.50, -0.72, 0.48];
const CELLS_PER_RADIAN: f32 = W as f32 / 1.05;


/// Where on the land a picture looks, how many samples a cell gets, its size, and whether bodies are cut open.
struct View { x: f32, y: f32, z: f32, w: usize, h: usize, open: bool }
const WORLD: View = View { x: 0.0, y: 0.0, z: S as f32, w: PW, h: PH, open: false };


pub fn lerp(a: C, b: C, t: f32) -> C {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn mul(a: C, k: f32) -> C { [a[0] * k, a[1] * k, a[2] * k] }

/// One sun and one sky for everything: shade is lit cool by the sky, sun is warm.
pub fn shine(g: &Ground, c: C, sky: f32, sun: f32) -> C {
    let (s, a) = (g.land.sun(), g.land.air());
    let (s, a) = ([0, 1, 2].map(|k| s[k] * g.day.sun[k]), [0, 1, 2].map(|k| a[k] * g.day.sky[k]));
    let least = 0.3 + 0.7 * g.day.sky[1].min(1.0);
    [c[0] * (0.10 * least + 0.50 * a[0] * sky + s[0] * sun), c[1] * (0.11 * least + 0.60 * a[1] * sky + s[1] * sun), c[2] * (0.14 * least + 0.76 * a[2] * sky + s[2] * sun)]
}

/// Sunlight left at every cell after the ground, limbs and leaves toward the sun have taken theirs.
fn sunlight(g: &Ground, life: &Life) -> Vec<f32> {
    let mut stop = vec![0.0f32; N];
    for b in life.bodies.iter().filter(|b| b.alive) { for n in b.n.iter().filter(|n| n.alive && n.air) {
        let q = around(n.x, n.y);
        let e = (n.s * 1.2) as i64;
        if e < 2 { for (i, w) in q { stop[i] = (stop[i] + w * (0.22 * n.fringe + 0.16 * n.r)).min(0.9); } continue; }
        for dy in -e..=e { for dx in -e..=e {
            let i = q[0].0 as i64 + dx + dy * W as i64;
            if dx * dx + dy * dy <= e * e && i >= 0 && i < N as i64 { let i = i as usize; stop[i] = (stop[i] + 0.05 * n.fringe + if dx * dx + dy * dy < (n.r * n.r) as i64 { 0.5 } else { 0.0 }).min(0.9); }
        } }
    } }
    let (mut v, mut row) = (vec![0.0f32; N], g.sill[6].clone());
    for y in 0..H {
        let mut next = vec![0.0; W];
        for x in 0..W {
            let fx = (x as f32 + SUN[0] / -SUN[1]).max(0.0);
            let a = fx as usize;
            let t = row[a] * (1.0 - fx.fract()) + row[(a + 1).min(W - 1)] * fx.fract();
            v[at(x, y)] = t;
            next[x] = if g.solid(at(x, y)) { 0.0 } else { t * (1.0 - stop[at(x, y)]) };
        }
        row = next;
    }
    v
}

const WHOLLY_SHUT_IN: f32 = 0.97;
const WHOLLY_OPEN: f32 = 1.0 - WHOLLY_SHUT_IN;

fn shut_in(g: &Ground, near: &[(usize, f32); 4], x: f32, y: f32) -> bool {
    let ragged = 0.5 * (fbm(g.seed ^ 82, x / 14.0, y / 14.0) - 0.5) + 1.1 * (fbm(g.seed ^ 83, x / 75.0, y / 75.0) - 0.5);
    let shut = mean(&g.shut, near);
    shut > WHOLLY_SHUT_IN || shut + ragged > 0.5
}

fn wall_shows_behind(g: &Ground, near: &[(usize, f32); 4], x: f32, y: f32) -> bool {
    mean(&g.shut, near) >= WHOLLY_OPEN && shut_in(g, near, x, y)
}


/// Light that has bounced: it fades slowly through cave air and fast through ground.
fn bounce(g: &Ground) -> Vec<f32> {
    // The eye brings a little light of its own, or a view inside a mountain would be black.
    let mut v: Vec<f32> = g.light.iter().map(|l| l.max(0.13)).collect();
    let keep: Vec<f32> = (0..N).map(|i| if g.solid(i) { 0.985 } else { 0.9985 }).collect();
    for s in 0..24 { for q in W + 1..N - W - 1 {
        let i = if s % 2 == 0 { q } else { N - 1 - q };
        if i % W == 0 { v[i] = v[i + 1]; continue; }
        if i % W == W - 1 { v[i] = v[i - 1]; continue; }
        v[i] = v[i].max((v[i - 1] + v[i + 1] + v[i - W] + v[i + W]) * 0.25 * keep[i]);
    } }
    v
}

fn blur(f: &[f32], r: usize) -> Vec<f32> {
    crate::history::blur(f, W, H, r)
}

struct Face { tone: C, relief: f32, hard: f32 }

/// A scattered packing: distance to the nearest middle, offset from it, and a number for it.
fn pebble(seed: u64, x: f32, y: f32) -> (f32, (f32, f32), f32) {
    let (cx, cy) = (x.floor() as i64, y.floor() as i64);
    let mut best = (9.0f32, (0.0, 0.0), 0.0);
    for dy in -1..=1 { for dx in -1..=1 {
        let (qx, qy) = (cx + dx, cy + dy);
        let (px, py) = (x - qx as f32 - hash(seed, qx, qy), y - qy as f32 - hash(seed ^ 1, qx, qy));
        let v = px.hypot(py) / (0.55 + 0.45 * hash(seed ^ 2, qx, qy));
        if v < best.0 { best = (v, (px, py), hash(seed ^ 3, qx, qy)); }
    } }
    best
}

fn aside(along: f32, off: f32, end: usize) -> f32 {
    const EASED_PER_CELL: f32 = 0.25;
    let room = if off > 0.0 { end as f32 - 3.0 - along } else { along - 2.0 };
    along + off.signum() * off.abs().min(EASED_PER_CELL * room.max(0.0))
}

fn seen_aside(g: &Ground, (x, y): (f32, f32), (dx, dy): (f32, f32)) -> (f32, f32) {
    let there = (aside(x, dx, W), aside(y, dy, H));
    let stands_in_front = |(x, y): (f32, f32)| around(x + 0.5, y + 0.5).into_iter().chain(around(x - 0.5, y - 0.5)).any(|(i, _)| g.solid(i) && matches!(g.matter(i).made, Made::Crystal | Made::Frozen));
    if stands_in_front(there) && g.open(at((x as usize).min(W - 1), (y as usize).min(H - 1))) { (x, y) } else { there }
}

const WALL_BEHIND_A_CAVE: (f32, f32) = (7.0, -3.0);

pub fn bed_of_the_wall_behind(g: &Ground, from: (f32, f32)) -> u16 {
    let (x, y) = seen_aside(g, from, WALL_BEHIND_A_CAVE);
    g.bed[at((x as usize).min(W - 1), (y as usize).min(H - 1))]
}

fn face_aside(g: &Ground, from: (f32, f32), off: (f32, f32)) -> Face { let (x, y) = seen_aside(g, from, off); face(g, x, y) }

/// The cut face at any point: what the matter is mixed from colours it, how it was made gives it grain.
pub fn grain(g: &Ground, x: f32, y: f32) -> f32 {
    let near = at(x as usize, y as usize);
    let q = around(x, y);
    if q.iter().all(|(n, _)| (g.lay[*n] - g.lay[near]).abs() < 7.0) { mean(&g.lay, &q) } else { g.lay[near] - y.fract() }
}

fn face(g: &Ground, x: f32, y: f32) -> Face {
    let (x, y) = (x.clamp(1.0, W as f32 - 2.01), y.clamp(1.0, H as f32 - 2.01));
    // Contacts are scoured and pressed into each other, never ruled lines.
    let (wx, wy) = (noise(g.seed ^ 51, x / 1.6, y / 1.6) - 0.5, noise(g.seed ^ 52, x / 1.6, y / 1.6) - 0.5);
    let i = at((x + wx * 1.7) as usize, (y + wy * 1.7) as usize);
    let m = g.matter(i);
    let b = g.bed[i] as u64;
    let near = at(x as usize, y as usize);
    // Height through the pile, smooth between cells where the pile is unbroken.
    let q = around(x, y);
    let whole = q.iter().all(|(n, _)| (g.lay[*n] - g.lay[near]).abs() < 7.0 && (g.along[*n] - g.along[near]).abs() < 7.0);
    let (lay, along) = if whole { (mean(&g.lay, &q), mean(&g.along, &q)) } else { (g.lay[near] - y.fract(), g.along[near] + x.fract()) };
    let lift = |v: f32| mul(m.tone, v);
    let toward = |o: (f32, f32)| o.0 * SUN[0] + o.1 * SUN[1];
    let make_grain = || hash(g.seed ^ 3, (x * S as f32) as i64, (y * S as f32) as i64) - 0.5;
    let make_mottle = || fbm(g.seed ^ 45, x / 5.0, y / 3.5) - 0.5;
    let make_rough = || {
        let chip = |x: f32, y: f32| fbm(g.seed ^ 49, x / 2.6, y / 1.9);
        (chip(x, y) - chip(x + 0.35, y + 0.5)) * (1.5 * (noise(g.seed ^ 50, x / 17.0, y / 9.0) - 0.35).max(0.08))
    };
    let make_split = || {
        let (gap, j) = g.joint(near, x, y);
        let edge = |d: f32, w: f32| (1.0 - d / w).max(0.0);
        let show = (hash(g.seed ^ 47, j as i64, b as i64) * 1.5 - 0.35).clamp(0.0, 1.0) * (0.45 + 0.8 * noise(g.seed ^ 48, x / 6.0, y / 6.0));
        (if gap > 0.0 { 0.12 * show * edge(gap, 1.6) } else { -0.08 * show * edge(-gap, 1.6) }) - 0.38 * show * edge(gap.abs(), 0.35)
    };
    let (tone, relief, stand) = match m.made {
        Made::Settled | Made::Blown => {
            let (grain, mottle, rough, split) = (make_grain(), make_mottle(), make_rough(), make_split());
            let fast = m.flow * m.flow;
            // Laminae: slack water lays them fine, a fast current coarse.
            let lam = |h: f32| noise(g.seed ^ b ^ 0x1A, h * (1.3 - 0.8 * fast), along / 70.0);
            let (l0, l1) = (lam(lay), lam(lay - 0.45));
            let gust = if m.made == Made::Blown { 0.9 } else { (hash(g.seed ^ 43, b as i64, 3) + 0.7 * (noise(g.seed ^ 44, along / 34.0, lay / 9.0) - 0.5)).clamp(0.10, 1.0) };
            let (mut tone, mut lump) = (lift(0.80 + 0.30 * l0 * gust + 0.22 * mottle + grain * (0.05 + 0.12 * fast)), 0.0);
            if m.flow > 0.84 && m.made == Made::Settled {
                let sz = (1.6 + 16.0 * (m.flow - 0.84)) * g.zoom.clamp(0.7, 1.7);
                let (d, off, id) = pebble(53, x / sz, y / sz * 1.4);
                if d < 0.72 { tone = mul(lerp(tone, [158., 152., 144.], id * 0.6), 0.86 + 0.34 * id); lump = toward(off) * 0.75; } else { tone = mul(tone, 0.66); }
            }
            (tone, (l0 - l1) * 0.40 * gust + rough + split + lump, (l0 - 0.5) * 0.7)
        }
        Made::Deep => {
            let (grain, mottle, rough, split) = (make_grain(), make_mottle(), make_rough(), make_split());
            // Kneaded while soft: streaks of pale and dark grains, no beds.
            let fold = 1.6 * fbm(g.seed ^ 72, x / 16.0, y / 12.0);
            let streak = 0.62 * noise(g.seed ^ 71, along / 44.0, lay / (3.4 * g.zoom.clamp(0.7, 1.8)) + fold) + 0.38 * noise(g.seed ^ 70, along / 20.0, lay / 0.9 + fold);
            // Grains grow big and pale only in patches.
            let (rich, sz) = (noise(g.seed ^ 69, x / 40.0, y / 26.0), 0.7 + 1.1 * hash(g.seed ^ 68, b as i64, 0));
            let (d, _, id) = pebble(73, (x + 0.8 * wx) / sz, (y + 0.8 * wy) / (sz * 0.7));
            let much = (rich - 0.42).max(0.0) * (0.75 - d).max(0.0) * 2.2;
            let tone = lift(0.68 + 0.46 * streak + 0.10 * grain);
            let tone = if id > 0.62 { lerp(tone, [208., 200., 192.], much) } else if id < 0.22 { mul(tone, 1.0 - 0.8 * much) } else { tone };
            (mul(tone, 0.96 + 0.2 * mottle), rough * 1.2 + split * 0.5, 0.0)
        }
        Made::Melt => {
            let (mottle, rough, split) = (make_mottle(), make_rough(), make_split());
            // Set round gas pits, and shrunk into columns.
            let (d, off, id) = pebble(74, (x + 9.0 * noise(g.seed ^ 67, x / 21.0, y / 21.0)) / 3.6, y / 2.7);
            let pit = d < 0.62 * (id - 0.25) * (noise(g.seed ^ 66, x / 30.0, lay / 8.0) - 0.38).max(0.0) * 2.0;
            let glass = 0.42 + 0.26 * noise(g.seed ^ 75, lay / 3.0, along / 50.0);
            (lift(if pit { 0.24 } else { glass + 0.14 * mottle }), rough * 1.4 + split * 1.5 - if pit { toward(off) } else { 0.0 }, 0.15)
        }
        Made::Grown => {
            let rough = make_rough();
            // Laid by the living: rings, and the small rooms they lived in.
            let (d, off, id) = pebble(76, x / 1.5, y / 1.5);
            let ring = 0.5 + 0.5 * (lay * 1.1).sin();
            let tone = lift(0.74 + 0.24 * ring + 0.10 * id);
            if d < 0.36 { (lerp(tone, [58., 42., 46.], 0.55), rough * 0.4 - toward(off) * 0.9, 0.1) } else { (tone, rough * 0.4, 0.1) }
        }
        Made::Frozen => {
            let (grain, mottle, rough, split) = (make_grain(), make_mottle(), make_rough(), make_split());
            // Packed snow: clear and white years, thin veils of dust that ran together, bubbles, and long blue cracks.
            let bend = 1.5 * noise(g.seed ^ 78, x / 30.0, y / 30.0);
            let flow = 0.6 * noise(g.seed ^ 77, along / 60.0, lay / 5.0 + bend) + 0.4 * noise(g.seed ^ 82, along / 24.0, lay / 1.1 + bend);
            let c = lerp([92., 128., 150.], [212., 222., 224.], flow * 1.1 - 0.05 + 0.14 * mottle);
            let dust = noise(g.seed ^ 79, along / 90.0, lay / 2.2 + bend) * (0.55 + 0.9 * fbm(g.seed ^ 83, x / 26.0, y / 18.0));
            let c = lerp(c, [112., 104., 96.], ((dust - 0.62) * 2.2).clamp(0.0, 0.42) * (0.7 + 0.6 * grain));
            let (d, off, id) = pebble(84, x / 1.3, y);
            let air = d < 0.30 && id < 0.45 * noise(g.seed ^ 85, x / 19.0, lay / 6.0);
            let rift = (1.0 - (noise(g.seed ^ 86, along / 9.0 + 0.12 * lay, lay / 60.0) - 0.5).abs() * 42.0).max(0.0) * noise(g.seed ^ 87, x / 22.0, y / 40.0);
            let c = lerp(if air { lerp(c, [236., 242., 242.], 0.6) } else { c }, [46., 92., 124.], 0.55 * rift);
            (c, rough * 0.8 + split * 0.8 + (flow - 0.5) * 0.22 - 0.5 * rift + if air { toward(off) * 0.8 } else { 0.0 }, (flow - 0.5) * 0.4)
        }
        Made::Vein => {
            let rough = make_rough();
            // Grown in from both walls of the crack, so pale in the middle and dirty at the sides.
            let (d, _, id) = pebble(77, x / 0.9, y / 0.9);
            let c = lerp(lift(0.62), lerp(m.tone, [232., 228., 214.], 0.35), (0.75 - 0.30 * lay).clamp(0.0, 0.8));
            (mul(c, 0.80 + 0.30 * id - 0.18 * d), rough * 0.6, 0.2)
        }
        Made::Root => {
            let (grain, rough) = (make_grain(), make_rough());
            let thick = 1.0 + 0.16 * (noise(g.seed ^ 91, along / 30.0, b as f32) - 0.5);
            let ridge = |lay: f32| noise(g.seed ^ 92, lay * 1.5 * thick + 1.8 * noise(g.seed ^ 93, along / 11.0, lay / 5.0), along / 26.0);
            let (here, beside) = (ridge(lay), ridge(lay - 0.4));
            let knot = noise(g.seed ^ 94, along / 13.0, lay / 5.0 + 4.0);
            let fibre = noise(g.seed ^ 95, lay * 3.4, along / 9.0);
            let tone = lift(0.52 + 0.62 * here + 0.22 * fibre + 0.10 * grain);
            let tone = if knot > 0.80 { mul(tone, 0.62) } else if here < 0.27 { lerp(tone, [30., 20., 22.], 0.45) } else { tone };
            (tone, (here - beside) * 1.5 + rough * 0.4, (here - 0.5) * 0.5)
        }
        Made::Crystal => {
            // Flat faces either side of a ridge; clear and cloudy bands along the length.
            let side = if lay > 1.2 { 0.26 } else if lay < -4.0 { -0.40 } else { 0.0 };
            let clear = noise(g.seed ^ 80, along / 9.0, b as f32);
            // Cloudy where it is rooted, clear further out, and split inside along slanting planes.
            let out = 1.0 - (-along.max(0.0) / 26.0).exp();
            let plane = noise(g.seed ^ 81, (along + 1.7 * lay) / 5.0, b as f32 + 9.0);
            let grey = (m.tone[0] + m.tone[1] + m.tone[2]) / 3.0;
            let rich = m.tone.map(|v| (grey + (v - grey) * 2.4).max(20.0));
            let c = lerp(mul(rich, 0.50), mul(lerp(rich, [226., 236., 240.], 0.30), 1.02), 0.25 + 0.55 * out + 0.25 * (clear - 0.5));
            let c = if plane > 0.74 { lerp(c, [250., 250., 246.], 0.34) } else if plane < 0.22 { mul(c, 0.80) } else { c };
            let rim = (lay - 1.2).abs() < 0.45 || lay.abs() > 7.0;
            (if rim { lerp(c, [250., 250., 246.], 0.55) } else { c }, side, 0.0)
        }
    };
    Face { tone, relief, hard: if m.made == Made::Crystal { 0.0 } else { (m.hard - 0.5) * 0.5 + stand } }
}

/// Soil read from the fields: dark and crumbed where litter rotted in, paler and stonier toward the rock it came from.
fn soil(g: &Ground, q: &[(usize, f32); 4], i: usize, x: f32, y: f32) -> C {
    let (deep, humus) = (mean(&g.depth, q), mean(&g.humus, q));
    let from = lerp([118., 96., 74.], g.matter(i).tone, 0.62);
    let clod = fbm(g.seed ^ 62, x / 3.2, y / 2.4);
    let fine = fbm(g.seed ^ 63, x / 0.9, y / 0.8);
    let lit = (clod - fbm(g.seed ^ 62, (x + 0.5) / 3.2, (y + 0.6) / 2.4)) * 2.2 + (fine - fbm(g.seed ^ 63, (x + 0.2) / 0.9, (y + 0.25) / 0.8)) * 0.9;
    let earth = lerp(lerp([108., 82., 60.], from, 0.45 + deep * 0.5), [48., 38., 32.], (humus * 1.15 + (clod - 0.5) * 0.5).clamp(0.0, 0.92));
    let mut c = mul(earth, (0.80 + 0.45 * fine + lit).max(0.3));
    // Chips of the parent bed, more and bigger with depth.
    for (sz, much) in [(1.5f32, 0.10 + 0.22 * deep), (3.6, 0.02 + 0.34 * deep * deep)] {
        let (cx, cy) = ((x / sz).floor() as i64, (y / sz).floor() as i64);
        for dy in -1..=1 { for dx in -1..=1 {
            let (qx, qy) = (cx + dx, cy + dy);
            if hash(g.seed ^ 74, qx, qy) > much { continue; }
            let (px, py) = (x - (qx as f32 + 0.2 + 0.6 * hash(71, qx, qy)) * sz, y - (qy as f32 + 0.2 + 0.6 * hash(72, qx, qy)) * sz);
            let r = sz * (0.22 + 0.24 * hash(77, qx, qy));
            let limit = 1.85 * r;
            if px * px + py * py > limit * limit { continue; }
            let a = (hash(75, qx, qy) - 0.5) * 1.6;
            let (u, v) = (px * a.cos() + py * a.sin(), (py * a.cos() - px * a.sin()) * (1.3 + hash(76, qx, qy)));
            let d = (u.abs().powf(2.6) + v.abs().powf(2.6)).powf(1.0 / 2.6) / r * (0.85 + 0.35 * noise(g.seed ^ 78, x * 1.4, y * 1.4));
            if d < 1.0 { c = mul(lerp(from, [150., 140., 126.], 0.35 * hash(79, qx, qy)), 0.86 + (px * SUN[0] + py * SUN[1]) / r * 0.24); }
            else if d < 1.35 { c = mul(c, 0.72); }
        } }
    }
    let worked = mean(&g.worked, q);
    c = mul(c, 1.0 - 0.45 * worked * noise(g.seed ^ 64, x / 1.2, y / 1.2));
    let vein = (noise(g.seed ^ 65, x / 2.3, y / 2.0) - 0.5).abs().min((noise(g.seed ^ 66, x / 3.7, y / 3.1) - 0.5).abs());
    lerp(c, [196., 186., 164.], (1.0 - vein / 0.035).max(0.0) * (mean(&g.web, q) * 1.2).min(0.6))
}

const LEAN_OF_FAR_CUTS: f32 = 0.24;

fn sky_peaks_for_x(g: &Ground, x: f32) -> [f32; 3] {
    let h104 = 0.35 + 1.0 * hash(g.seed ^ 104, 0, 0);
    [0u64, 1, 2].map(|k| {
        let ridge = |s: u64, w: f32| 1.0 - (noise(g.seed ^ s, x / w + 40.0 * k as f32, k as f32) - 0.5).abs() * 2.0;
        let range = 0.58 * ridge(101, 520.0 - 120.0 * k as f32) + 0.24 * ridge(102, 150.0) + 0.09 * ridge(103, 41.0) + 0.05 * fbm(g.seed ^ 105, x / 6.0, k as f32);
        H as f32 * [0.44, 0.26, 0.10][k as usize] * (range - 0.34).max(0.0) * 1.3 * h104
    })
}

fn sky(g: &Ground, x: f32, y: f32) -> C {
    sky_with_peaks(g, x, y, None)
}

fn sky_with_peaks(g: &Ground, x: f32, y: f32, precomputed_peaks: Option<&[f32; 3]>) -> C {
    let d = &g.day;
    let sun_y = H as f32 * (0.50 - 0.50 * d.sun_up);
    let sun = (-((x - W as f32 * 0.24) / (W as f32 * 0.21)).sq() - ((y - sun_y) / (H as f32 * 0.18)).sq()).exp() * (d.sun_up * 8.0 + 0.6).clamp(0.0, 1.0) * (1.0 - 0.8 * d.cover);
    let mut c = lerp(lerp([112., 134., 150.], [206., 200., 184.], y / (H as f32 * 0.51)), [244., 226., 190.], sun * 0.55);
    let haze = fbm(g.seed ^ 88, x / 120.0 + y / 300.0, y / 26.0) - 0.45;
    c = lerp(c, [232., 224., 208.], (haze * 1.6).clamp(0.0, 0.45) * (1.0 - y / (H as f32 * 0.62)).max(0.0) * (1.0 - d.stars));
    c = heavens(g, x, y, c);
    c = clouds(g, x, y, c);
    let veil = (0.30 * d.falls_mm_per_hour.sqrt()).min(0.55);
    let gloom = 1.0 - 0.30 * d.cover - 0.5 * veil * d.cover;
    // Land further back is this same world, elsewhere and smaller, going under in haze.
    let peaks = precomputed_peaks.copied().unwrap_or_else(|| sky_peaks_for_x(g, x));
    for (k, zoom) in [(0u64, 4.2f32), (1, 2.7), (2, 1.7)] {
        let fx = x * zoom + 260.0 * k as f32 + 400.0 * hash(g.seed ^ 90, k as i64, 0);
        let peak = peaks[k as usize];
        let fy = (y - H as f32 * (0.46 + 0.08 * k as f32) + peak) * zoom + g.skyline;
        if fy < 0.0 { continue; }
        let lean = if hash(g.seed ^ 106, k as i64, 0) < 0.5 { -LEAN_OF_FAR_CUTS } else { LEAN_OF_FAR_CUTS };
        let fx = fx + lean * (fy - g.skyline) + 34.0 * (fbm(g.seed ^ 107, fx / 90.0, fy / 24.0) - 0.5) + 5.0 * (noise(g.seed ^ 108, fx / 14.0, fy / 4.0) - 0.5);
        let period = 2.0 * CW as f32 - 2.0;
        let fx = fx.rem_euclid(period);
        let fx = if fx > CW as f32 - 1.0 { period - fx } else { fx };
        // Deeper than the stored land: turn back up through it, or its last row smears into slabs.
        let fy_in = if fy > CH as f32 - 1.0 { (2.0 * CH as f32 - 2.0 - fy).max(0.0) } else { fy };
        let m = g.far[(fy_in as usize).min(CH - 1) * CW + fx as usize];
        if m != 0 {
            let t = mul(g.kinds[m as usize - 1].tone, 0.62);
            c = lerp(mul(t, gloom), lerp(mul([206., 204., 192.], gloom), [62., 72., 102.], d.night), 0.84 - 0.15 * k as f32 + ((fy - g.skyline) / 1100.0).clamp(-0.1, 0.2) + veil);
        }
    }
    let (a, u) = (g.land.air(), g.land.sun());
    let warm = sun * 0.5;
    let c = [0, 1, 2].map(|k| c[k] * (a[k] * (1.0 - warm) + u[k] / [1.02, 0.88, 0.58][k] * warm));
    let low = (1.0 - (d.sun_up.abs() / 0.28)).max(0.0) * (1.0 - 0.7 * d.cover) * (y / (H as f32 * 0.5)).clamp(0.15, 1.0);
    let lit = d.tint(c);
    lerp(lit, [0, 1, 2].map(|k| lit[k] * [1.45, 0.92, 0.66][k]), low)
}

fn heavens(g: &Ground, x: f32, y: f32, c: C) -> C {
    let d = &g.day;
    let mut c = c;
    if d.stars > 0.0 {
        c = lerp(c, [70., 82., 118.], 0.75 * d.stars);
        let (sx, sy) = ((x / 3.0) as i64, (y / 3.0) as i64);
        let one = hash(g.seed ^ 120, sx, sy);
        let (ox, oy) = (3.0 * (sx as f32 + hash(g.seed ^ 121, sx, sy)) - x, 3.0 * (sy as f32 + hash(g.seed ^ 122, sx, sy)) - y);
        let bright = ((one - 0.93) / 0.07).max(0.0).cube();
        let spot = (1.0 - ox.hypot(oy) / (0.30 + 0.45 * bright)).max(0.0);
        c = [0, 1, 2].map(|k| c[k] + d.stars * spot * (120.0 + 900.0 * bright) * (1.0 - y / (H as f32 * 0.62)).max(0.0));
    }
    for m in d.moons.iter().filter(|m| m.dir[1] > 0.0 && m.wide_radians > 0.0015) {
        let (mx, my) = (W as f32 * (0.5 + 0.55 * m.dir[0]), H as f32 * (0.50 - 0.50 * m.dir[1]));
        let r = 0.5 * m.wide_radians * CELLS_PER_RADIAN;
        let (u, v) = ((x - mx) / r, (y - my) / r);
        if u * u + v * v > 1.0 { continue; }
        let edge = (1.0 - v * v).sqrt() * (1.0 - 2.0 * m.lit);
        let side = if d.sun_east < m.dir[0] { -u } else { u };
        let seas = 0.55 + 0.9 * fbm(g.seed ^ 123 ^ m.globe as u64, u * 1.8 + 9.0, v * 1.8);
        let shown = ((side - edge) * r * 1.5 + 0.5).clamp(0.0, 1.0);
        c = lerp(c, mul([238., 232., 214.], seas * (0.62 + 0.22 * d.stars)), shown * (0.35 + 0.65 * d.stars));
    }
    c
}

fn clouds(g: &Ground, x: f32, y: f32, c: C) -> C {
    let d = &g.day;
    let far = (y / (H as f32 * 0.55)).clamp(0.0, 1.0);
    let (sx, sy) = (x / (120.0 - 66.0 * far), y / (66.0 - 42.0 * far));
    let billow = |x: f32, y: f32| (0..4).map(|k| { let z = 2.1f32.powf(k as f32); (0.5 / z) * (2.0 * noise(g.seed ^ (124 + k), x * z + 7.0 * k as f32, y * z) - 1.0).abs() }).sum::<f32>();
    let heap = |x: f32, y: f32| 0.55 * fbm(g.seed ^ 129, x * 0.6, y * 0.6) + 0.52 * billow(x, y);
    let (here, toward_sun) = (heap(sx, sy), heap(sx - 0.16, sy - 0.24));
    let edge = 0.66 - 0.60 * d.cover;
    let thick = ((here - edge) / 0.20).clamp(0.0, 1.0);
    let thick = thick * thick * (3.0 - 2.0 * thick);
    let lit = (0.84 + (0.9 - 0.5 * d.cover) * (here - toward_sun)).clamp(0.5, 1.0) * (1.0 - 0.38 * d.cover * thick);
    let heavy = (0.30 * d.falls_mm_per_hour.sqrt()).min(0.45);
    let grey = lerp([250., 246., 238.], [206., 214., 224.], d.cover * (1.2 - lit));
    lerp(c, mul(grey, lit * (1.0 - heavy)), thick * (0.92 - 0.35 * far) * (1.0 - 0.45 * d.stars))
}

fn floating_ice(g: &Ground, glow: &[f32], sun: &[f32], o: &mut [C]) {
    const THICKEST_CELLS: f32 = 16.0;
    const SHARE_ABOVE_WATER: f32 = 0.12;
    let thick = (0.001 * g.day.ice_on_standing_water_mm / crate::wind::metres_per_cell(g)).min(THICKEST_CELLS);
    if thick < 0.15 { return; }
    let snow = (0.01 * g.day.snow_mm / crate::wind::metres_per_cell(g)).min(3.0);
    for i in W..N {
        let (x, y) = (i % W, i / W);
        if g.cell[i] != Cell::Water || g.cell[i - W] != Cell::Air || g.shut[i - W] > 0.45 { continue; }
        for s in 0..S {
            let u = x as f32 + (s as f32 + 0.5) / S as f32;
            let rough = 0.55 + 0.9 * fbm(g.seed ^ 141, u / 23.0, 0.0);
            let (top, under) = (y as f32 - (SHARE_ABOVE_WATER * thick * rough).max(0.3), y as f32 + (thick * rough).max(0.5));
            let snow_line = top - snow * (0.6 + 0.6 * noise(g.seed ^ 142, u / 30.0, 0.0));
            for py in (snow_line * S as f32).max(0.0) as usize..((under * S as f32) as usize).min(PH) {
                let v = (py as f32 + 0.5) / S as f32;
                let j = at(x, py / S);
                if g.solid(j) { break; }
                let down = ((v - top) / (under - top)).clamp(0.0, 1.0);
                let crack = (noise(g.seed ^ 143, u / 19.0 + v / 31.0, v / 60.0) - 0.5).abs() < 0.012;
                let clear = lerp([226., 238., 244.], [104., 158., 182.], down);
                let body = if v < top { [248., 249., 250.] } else if crack { lerp(clear, [244., 250., 252.], 0.6) } else { clear };
                let p = py * PW + x * S + s;
                let lit = shine(g, body, 0.45 + 0.75 * glow[j], sun[i - W] * (0.8 - 0.6 * down));
                o[p] = lerp(o[p], lit, if v < top { 1.0 } else { 0.92 - 0.35 * down });
            }
        }
    }
}

fn lying_snow(g: &Ground, glow: &[f32], sun: &[f32], o: &mut [C]) {
    const STEEPEST_CELLS: usize = 3;
    let deep = (0.01 * g.day.snow_mm / crate::wind::metres_per_cell(g)).min(9.0);
    if deep < 0.15 { return; }
    let bare = |x: usize, y: usize| { let i = at(x, y); g.solid(i) && g.cell[i - W] == Cell::Air && g.shut[i - W] < 0.45 };
    let spots: Vec<(usize, usize)> = (STEEPEST_CELLS + 1..H - STEEPEST_CELLS - 1).flat_map(|y| (1..W - 1).map(move |x| (x, y))).filter(|(x, y)| bare(*x, *y)).collect();
    let beside = |x: usize, y: usize| (0..=STEEPEST_CELLS).flat_map(|k| [y - k, y + k]).find(|v| x > 0 && x < W - 1 && *v > STEEPEST_CELLS && *v < H - STEEPEST_CELLS - 1 && bare(x, *v));
    let sides: Vec<[Option<usize>; 2]> = spots.iter().map(|(x, y)| [beside(x - 1, *y), beside(x + 1, *y)]).collect();
    let mut top = vec![0.0f32; N];
    for (x, y) in &spots { top[at(*x, *y)] = *y as f32 - deep * (0.8 + 0.4 * noise(g.seed ^ 126, *x as f32 / 40.0, 0.0)); }
    for _ in 0..24 {
        let was = top.clone();
        for ((x, y), side) in spots.iter().zip(&sides) {
            let reach = |k: usize| side[k].map_or(*y as f32, |v| was[at(x - 1 + 2 * k, v)]);
            top[at(*x, *y)] = (0.4 * was[at(*x, *y)] + 0.3 * (reach(0) + reach(1))).clamp(*y as f32 - 2.0 * deep, *y as f32);
        }
    }
    for ((x, y), side) in spots.iter().zip(&sides) { for s in 0..S {
        let off = (s as f32 + 0.5) / S as f32 - 0.5;
        let k = (off > 0.0) as usize;
        let next = side[k].map_or(*y as f32, |v| top[at(x - 1 + 2 * k, v)]);
        let own = top[at(*x, *y)];
        let from = own + (next - own) * off.abs();
        if *y as f32 - from < 0.12 { continue; }
        for py in ((from * S as f32).max(0.0) as usize)..(*y + 1) * S {
            let i = at(*x, py / S);
            if py < *y * S && g.solid(i) { continue; }
            let down = ((py as f32 / S as f32 - from) / 2.5).clamp(0.0, 1.0);
            let above = i.saturating_sub(W);
            o[py * PW + x * S + s] = shine(g, lerp([250., 250., 250.], [204., 214., 230.], down), 0.45 + 0.75 * glow[i], sun[above] * (0.85 - 0.5 * down));
        }
    } }
}

fn crystal(g: &Ground, (x, y): (f32, f32), near: usize, q: &[(usize, f32); 4], bulk: f32, glow: f32, sun: f32) -> C {
    let m = g.matter(near);
    let (across, along) = (mean(&g.lay, q), g.along[near]);
    let shut = mean(&g.shut, q);
    let pure = m.mix.iter().map(|v| v * v).sum::<f32>();
    let deep_cells = 1.0 + 15.0 * bulk.powf(1.4);
    let (upper, lower) = (across > 1.2, across < -4.0);
    let lens = (m.glass.bends_light - 1.0) / 0.54;
    let shift = lens * if upper { 9.0 } else if lower { -13.0 } else { 4.0 };
    let beyond = |shift: f32| if shut > 0.5 {
        shine(g, mul(face_aside(g, (x, y), (shift * 1.6, 11.0)).tone, 0.9), 0.35 + 0.65 * glow, 0.1)
    } else {
        mul(sky(g, x + shift * 2.0, y - 10.0 + 0.4 * along), 0.72 + 0.4 * glow)
    };
    let grey = (m.tone[0] + m.tone[1] + m.tone[2]) / 3.0;
    let rich = m.tone.map(|v| (grey + (v - grey) * 1.9).clamp(12.0, 255.0));
    let top = rich[0].max(rich[1]).max(rich[2]);
    let tint = rich.map(|v| v / top);
    let left = tint.map(|t| (-deep_cells * m.glass.darkens_per_cell * (1.12 - t) * 1.9).exp());
    let behind = beyond(shift);
    let through = [0, 1, 2].map(|k| behind[k] * left[k] * (0.90 + 0.10 * tint[k]));

    let bands = noise(g.seed ^ 80, along / 9.0, m.tone[0]);
    let root = (-along.max(0.0) / 12.0).exp();
    let cloud = 1.15 * m.milk * (0.55 + 0.9 * bands) + 0.9 * (1.0 - pure) * bands + 0.8 * root;
    let veil = 1.0 - (-deep_cells * 0.13 * cloud).exp();
    let milk = shine(g, lerp([240., 240., 234.], mul(rich, 235.0 / top), 0.42), 0.55 + 0.55 * glow, 0.25 + 0.55 * sun);
    let milk = [0, 1, 2].map(|k| milk[k] * (0.35 + 0.65 * left[k]) + 34.0 * g.day.sky[k] * tint[k] * (1.0 - bulk) * (0.3 + sun));
    let face_light = if upper { 1.16 } else if lower { 0.62 } else { 0.86 };
    let body = mul(lerp(through, milk, veil.min(0.94)), face_light);

    let mirror = m.glass.mirrors();
    let metal = (m.glass.darkens_per_cell - 0.5).clamp(0.0, 1.0);
    let reflected = beyond(-shift * 1.7 - 7.0);
    let reflected = lerp(reflected, [0, 1, 2].map(|k| reflected[k] * (0.35 + 0.65 * tint[k])), metal);
    let facing = if upper { 1.0 } else if lower { 0.25 } else { 0.55 };
    let body = lerp(body, reflected, (mirror * 2.4 * facing).min(0.75));

    let plane = noise(g.seed ^ 100, (along + 2.2 * across) / 7.0, 3.0);
    let split = (plane - 0.60).max(0.0) * 2.4 * pure * (1.0 - veil) * (1.0 - metal) * (0.35 + glow) * lens.min(1.6);
    let turn = (across * 0.10 + along * 0.035 + 0.5 * noise(g.seed ^ 99, x / 11.0, y / 11.0)) * std::f32::consts::TAU;
    let body = [0, 1, 2].map(|k| body[k] * (1.0 - 0.2 * split) + 70.0 * g.day.sky[k] * split * (0.5 + 0.5 * (turn + k as f32 * 2.094).cos()));

    let ridge = (1.0 - (across - 1.2).abs() / 0.5).max(0.0);
    let rim = (1.0 - (8.0 - across.abs()).abs() / 0.9).max(0.0);
    let glint = (ridge.max(0.8 * rim) * (0.16 + 0.35 * glow + 0.55 * sun) * (0.65 + 4.0 * mirror)).min(0.95);
    let flash = if upper && plane > 0.70 { (0.20 + 2.2 * mirror) * (0.25 * glow + 0.75 * sun) } else { 0.0 };
    let body = lerp(body, g.day.tint([255., 253., 246.]), glint.max(flash.min(0.8)));

    let own = (mean(&g.gleam, q) * 1.6).min(1.0) * (0.08 + 0.92 * shut) * (1.0 - (across / 9.0).abs()).max(0.2);
    [0, 1, 2].map(|k| body[k] + 78.0 * own * tint[k].powf(1.4))
}

pub fn render(g: &Ground, life: &Life, elder: &Life, push: &dyn Fn(f32) -> f32) -> Vec<[u8; 3]> { render_with(g, life, elder, push, None) }

pub fn render_with(g: &Ground, life: &Life, elder: &Life, push: &dyn Fn(f32) -> f32, under: Option<&crate::sea_look::Under>) -> Vec<[u8; 3]> {
    render_and_tell_covered(g, life, elder, push, under).0
}

pub fn render_and_tell_covered(g: &Ground, life: &Life, elder: &Life, push: &dyn Fn(f32) -> f32, under: Option<&crate::sea_look::Under>) -> (Vec<[u8; 3]>, Vec<f32>) {
    let glow = bounce(g);
    let sun = sunlight(g, life);
    let warm = blur(&sun, 2);
    let form = blur(&(0..N).map(|i| g.solid(i) as u8 as f32).collect::<Vec<_>>(), 1);
    let bulk = blur(&(0..N).map(|i| g.solid(i) as u8 as f32).collect::<Vec<_>>(), 2);
    let crystal_bulk = blur(&(0..N).map(|i| (g.solid(i) && g.matter(i).made == Made::Crystal) as u8 as f32).collect::<Vec<_>>(), 5);
    let stain = blur(&(0..N).map(|i| if g.solid(i) { (g.flux[i] * 60.0).min(1.0) } else { 0.0 }).collect::<Vec<_>>(), 2);
    let mut deep = vec![0.0f32; N];
    for i in W..N { if g.cell[i] == Cell::Water && g.cell[i - W] == Cell::Water { deep[i] = deep[i - W] + 1.0; } }
    // Under an overhang water is as deep as the open water beside it.
    for y in 0..H { let mut x = 0; while x < W {
        let a = x;
        while x < W && g.cell[at(x, y)] == Cell::Water { x += 1; }
        let most = (a..x).map(|q| deep[at(q, y)]).fold(0.0, f32::max);
        for q in a..x { deep[at(q, y)] = most; }
        x += 1;
    } }
    let mut o = vec![[0.0f32; 3]; PW * PH];
    let mut hard = vec![false; PW * PH];
    let behind = back(g, elder, &glow);
    let sky_peaks: Vec<[f32; 3]> = (0..PW).map(|px| sky_peaks_for_x(g, (px as f32 + 0.5) / S as f32)).collect();
    let rows = PH.div_ceil(8);
    std::thread::scope(|t| for (n, (o, hard)) in o.chunks_mut(rows * PW).zip(hard.chunks_mut(rows * PW)).enumerate() {
    let (glow, warm, form, bulk, stain, behind, deep, sky_peaks) = (&glow, &warm, &form, &bulk, &stain, &behind, &deep, &sky_peaks);
    let crystal_bulk = &crystal_bulk;
    t.spawn(move || for qy in 0..o.len() / PW { for px in 0..PW {
        let py = qy + n * rows;
        let (x, y) = ((px as f32 + 0.5) / S as f32, (py as f32 + 0.5) / S as f32);
        let q = around(x, y);
        let mut part = [0.0f32; 5];
        for (i, w) in q { part[g.cell[i] as usize] += w; }
        let [_, rock, loose, drip, water] = part;
        // The grid steps on a slope; the smoothed form takes them out.
        let solid = ((rock + loose + drip) * 0.3 + mean(&form, &q) * 0.7).max(drip);
        let l = mean(&glow, &q);
        let near = at((x as usize).min(W - 1), (y as usize).min(H - 1));
        let edge_w = (1.0 - (2.0 * solid - 1.0).abs()) * 2.0;
        let mut f = None;
        // Hard laminae stand out of a wall and soft ones are cut back.
        let bite = if edge_w > 0.0 {
            let f_hard = if rock > 0.0 {
                let evaluated = face(g, x, y);
                let h = evaluated.hard;
                f = Some(evaluated);
                h * 0.42 * rock
            } else { 0.0 };
            f_hard + (hash(5, px as i64 / 2, py as i64 / 2) - 0.5) * 0.3 * loose
        } else { 0.0 };
        let p = qy * PW + px;
        if solid + bite * edge_w > 0.5 {
            let slope = |d: f32, e: f32| mean(&bulk, &around(x + d, y + e)) - mean(&bulk, &around(x - d, y - e));
            let (nx, ny) = (-slope(1.2, 0.0), -slope(0.0, 1.2));
            let turn = nx * SUN[0] + ny * SUN[1];
            let (c, relief) = if rock >= loose && rock >= drip {
                hard[p] = true;
                let f = f.unwrap_or_else(|| face(g, x, y));
                let c = lerp(f.tone, [138., 84., 52.], mean(&stain, &q) * 0.9 * g.matter(near).mix[1]);
                // Ice and crystal pass light on, so they glow a little from within.
                let c = if matches!(g.matter(near).made, Made::Crystal | Made::Frozen) { mul(c, 0.92 + 0.5 * mean(&g.gleam, &q)) } else { c };
                (lerp(c, mul(c, 0.62), mean(&g.water_cap, &q) * 0.55), f.relief)
            } else if loose >= drip {
                (soil(g, &q, near, x, y), 0.0)
            } else {
                (mul([176., 156., 126.], 0.74 + 0.42 * noise(8, x / 7.0, y * 1.1)), slope(0.8, 0.0) * -0.5)
            };
            let s = mean(&warm, &q);
            // The cut face is lit from in front; what comes down from the surface fades into the ground.
            let k = (1.0 + turn * 1.5 + relief * 1.1).max(0.15);
            let c = shine(g, c, (0.44 + 0.62 * l) * k, (0.17 + 0.20 * l + 0.55 * s) * (k + turn).max(0.1));
            let c = if g.matter(near).made == Made::Crystal { crystal(g, (x, y), near, &q, mean(crystal_bulk, &q), l, s) } else { c };
            // Bent light plays over a floor that is not too deep.
            let wet = [near, near.saturating_sub(W), near.saturating_sub(2 * W)].iter().find(|n| g.cell[**n] == Cell::Water).map_or(0.0, |n| (-deep[*n] / 40.0).exp());
            let net = 1.0 - ((noise(g.seed ^ 98, x / 4.2, y / 3.0) - 0.5).abs() * 9.0).min(1.0);
            let c = if wet > 0.0 { mul(c, 0.86 + 0.8 * wet * net * l) } else { c };
            let film = mean(&g.film, &q) / solid.max(0.3);
            let patchy = (film * 1.5 - 0.6 * noise(g.seed ^ 81, x / 2.2, y / 2.2)).clamp(0.0, 0.85);
            o[p] = lerp(c, shine(g, lerp([128., 118., 92.], [84., 98., 52.], l * 2.4), 0.3 + 0.7 * l, s * (0.6 + turn)), patchy);
        } else if water > part[0] {
            let up = deep[near] + y.fract();
            let shut = f32::from(wall_shows_behind(g, &q, x, y));
            // Water has a colour of its own that thickens with depth; the far side of it is only more water.
            let (pale, dark) = (g.waters.pale, g.waters.dark);
            let sink = 1.0 - (-up / 58.0).exp();
            let far = lerp(pale, dark, sink);
            // Land under water goes under in it, a slice at a time.
            let shelf = |k: f32| { let e = 26.0 * k * (fbm(g.seed ^ 86, x / (70.0 / k) + 9.0 * k, k) - 0.35); y - H as f32 * 0.5 + e > 60.0 / k };
            let far = if shelf(1.0) { mul(far, 0.82) } else if shelf(1.7) { mul(far, 0.91) } else { far };
            let wall = lerp(mul(face_aside(g, (x, y), (3.0, -2.0)).tone, 0.75), mul(pale, 0.7), 0.35 + 0.25 * sink);
            let ray = (noise(g.seed ^ 89, (x + y * 0.42) / 7.5, y / 240.0) - 0.52).max(0.0) * (1.0 - shut) * (-up / 46.0).exp();
            let mote = hash(g.seed ^ 96, (x * 1.4) as i64, (y * 1.4) as i64) > 0.9965;
            let c = g.day.tint(lerp(far, wall, shut));
            let c = mul(c, 0.40 + 0.13 * shut + 0.30 * (1.0 - shut) * sink + 0.62 * l + 0.25 * (1.0 - shut) * (1.0 - sink) + 0.75 * ray);
            let c = if mote { lerp(c, [190., 206., 190.], 0.16 + 0.35 * l) } else { c };
            // The skin of it: a broken bright line, and the light it bends just below.
            let skin = noise(g.seed ^ 97, x / 7.0, 0.0);
            let top = deep[near] < 1.0;
            o[p] = if top && y.fract() < 0.22 + 0.3 * skin { lerp(c, lerp(sky(g, x, 70.0), [236., 240., 232.], 0.35), (0.35 + 0.5 * l) * (0.4 + 0.8 * skin)) } else if up < 5.0 { lerp(c, pale, 0.30 * (1.0 - up / 5.0) * l) } else { c };
        } else if wall_shows_behind(g, &q, x, y) {
            // The wall behind a cave is the same beds one slice back, in the cave's own shade.
            let f = face_aside(g, (x, y), WALL_BEHIND_A_CAVE);
            let shut = mean(&bulk, &around(x, y - 1.5));
            let k = (0.34 + 0.62 * l) * (1.0 - 0.24 * shut) * (1.0 + f.relief * 0.9);
            o[p] = lerp(shine(g, f.tone, k * 1.05, 0.10 * k + 0.5 * mean(&warm, &q)), mul([46., 60., 82.], 0.30 + 0.8 * l), 0.36);
        } else {
            let c = sky_with_peaks(g, x, y, Some(&sky_peaks[px]));
            let b = behind[py * PW + px];
            o[p] = if b[0] < 0.0 { c } else { lerp(b, c, 0.50) };
        }
    } });
    });
    bones(g, &glow, &hard, &mut o);
    turf(g, &glow, &sun, &mut o);
    net(g, &glow, &mut o);
    lying_snow(g, &glow, &sun, &mut o);
    floating_ice(g, &glow, &sun, &mut o);
    let standing = under.and_then(|u| crate::sea_look::behind(u, g, &glow, &sun, &mut o));
    let has_water = g.cell.contains(&Cell::Water);
    let dry = if has_water { o.clone() } else { Vec::new() };
    let nothing_passes = crate::brush::Brush::default();
    let given = under.map_or(crate::brush::Now { brush: &nothing_passes, sec: 0.0 }, |u| crate::brush::Now { brush: &u.moment.wind.brush, sec: u.moment.sec });
    crate::miniature::sprigs(g, &glow, &sun, push, &given, &mut o);
    crate::miniature::curtains(g, &glow, &sun, push, &given, &mut o);
    crate::miniature::leaves(g, &glow, &sun, push, &given, &mut o);
    let whole = Window { left: 0, top: 0, right: PW, bottom: PH };
    let seen_through_water = |o: &mut [C], was: &[C], place: Window| for py in place.top..place.bottom { for px in place.left..place.right {
        let (p, i) = (py * PW + px, at(px / S, py / S));
        if g.cell[i] == Cell::Water && o[p] != was[(py - place.top) * (place.right - place.left) + px - place.left] { o[p] = lerp(o[p], mul(g.waters.seen_through, 0.45 + 0.75 * glow[i]), 0.42); }
    } };
    let body = |o: &mut [C], bi: usize| {
        let b = &life.bodies[bi];
        fringe(&WORLD, g, b, bi, &glow, &sun, &hard, o, true);
        tissue(&WORLD, g, b, bi, &glow, &sun, &hard, o);
        fringe(&WORLD, g, b, bi, &glow, &sun, &hard, o, false);
    };
    let mut as_a_body: Vec<C> = vec![];
    let alive = || life.bodies.iter().enumerate().filter(|(_, b)| b.alive).map(|(bi, _)| bi);
    if let (Some(under), Some(standing)) = (under, &standing) {
        seen_through_water(&mut o, &dry, whole);
        as_a_body = vec![NONE; PW * PH];
        for what in from_far_to_near(g, &alive().collect::<Vec<_>>(), under) { match what {
            Drawn::InTheSea(what) => crate::sea_look::draw_one(what, standing, under, g, &glow, &sun, &mut o),
            Drawn::Body(bi) => {
                let place = Window::round(&life.bodies[bi]);
                let was: Vec<C> = (place.top..place.bottom).flat_map(|py| o[py * PW + place.left..py * PW + place.right].to_vec()).collect();
                body(&mut o, bi);
                caps(g, life, bi, &glow, &sun, &mut o);
                seen_through_water(&mut o, &was, place);
                place.points().zip(&was).filter(|(p, was)| o[*p] != **was).for_each(|(p, _)| as_a_body[p] = o[p]);
            }
        } }
    } else {
        for bi in alive() { body(&mut o, bi); }
        for bi in alive() { caps(g, life, bi, &glow, &sun, &mut o); }
        if has_water { seen_through_water(&mut o, &dry, whole); }
    }
    if let Some(under) = under { crate::sea_look::before(under, g, &glow, &sun, &mut o); }
    let covered: Vec<bool> = as_a_body.iter().zip(&o).map(|(body, now)| *body != NONE && body != now).collect();
    lamps(g, life, &mut o);
    // Falling water breaks into strands and catches the sky.
    for &(x, y) in &g.fall { for sy in 0..S { for sx in 0..2 * S {
        let (px, py) = (x * S + sx, y * S + sy);
        if px >= PW { continue; }
        let v = noise(g.seed ^ 87, px as f32 / 2.2, py as f32 / 46.0) * (1.0 - (sx as f32 / S as f32 - 1.0).abs() * 0.55);
        let p = py * PW + px;
        o[p] = lerp(o[p], g.day.tint(mul([206., 220., 222.], 0.45 + 0.6 * glow[at(x, y)])), ((v - 0.18) * 1.9).clamp(0.0, 0.88));
    } } }
    // Not every place has something near the eye.
    if g.sill.iter().flatten().sum::<f32>() > 0.4 * (W * 9) as f32 && hash(g.seed ^ 110, 0, 0) < 0.32 { front(g, elder, &mut o); }
    let covered = if covered.is_empty() { vec![] } else { (0..W * OUT * H * OUT).map(|p| {
        let (x, y) = (p % (W * OUT), p / (W * OUT));
        (0..FINE * FINE).filter(|k| covered[(y * FINE + k / FINE) * PW + x * FINE + k % FINE]).count() as f32 / (FINE * FINE) as f32
    }).collect() };
    let pixels = (0..W * OUT * H * OUT).map(|p| {
        let (x, y) = (p % (W * OUT), p / (W * OUT));
        let mut c = [0.0f32; 3];
        for dy in 0..FINE { for dx in 0..FINE { for k in 0..3 { c[k] += o[(y * FINE + dy) * PW + x * FINE + dx][k] / (FINE * FINE) as f32; } } }
        // Soft shoulder and toe, so nothing burns out or goes dead black.
        c.map(|v| { let v = (v / 255.0).max(0.0); let v = v * 1.12 / (1.0 + 0.12 * v * v * v); ((v * v * (3.0 - 2.0 * v.min(1.0)) * 0.30 + v * 0.70 + 0.012).clamp(0.0, 1.0) * 255.0) as u8 })
    }).collect();
    (pixels, covered)
}

pub fn keep_light_behind_what_covers_it(lit: &mut [[u8; 3]], unlit: &[[u8; 3]], covered: &[f32]) {
    for ((lit, unlit), covered) in lit.iter_mut().zip(unlit).zip(covered).filter(|(_, covered)| **covered > 0.0) {
        for k in 0..3 { lit[k] = (f32::from(lit[k]) + covered * (f32::from(unlit[k]) - f32::from(lit[k]))) as u8; }
    }
}

enum Drawn { InTheSea(crate::sea_look::Stands), Body(usize) }

fn from_far_to_near(g: &Ground, bodies: &[usize], under: &crate::sea_look::Under) -> Vec<Drawn> {
    let mut depths: Vec<f32> = bodies.iter().map(|bi| hash(g.seed ^ 0xDE9, *bi as i64, 0)).collect();
    depths.sort_by(f32::total_cmp);
    let mut all: Vec<(f32, Drawn)> = crate::sea_look::by_depth(under).into_iter().map(|(depth, what)| (depth, Drawn::InTheSea(what))).collect();
    all.extend(depths.into_iter().zip(bodies).map(|(depth, bi)| (depth, Drawn::Body(*bi))));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|(_, what)| what).collect()
}

#[derive(Clone, Copy)]
struct Window { left: usize, top: usize, right: usize, bottom: usize }

impl Window {
    fn points(self) -> impl Iterator<Item = usize> { (self.top..self.bottom).flat_map(move |py| (self.left..self.right).map(move |px| py * PW + px)) }

    fn round(b: &Body) -> Self {
        const FARTHEST_A_LEAF_OR_CAP_REACHES_CELLS: f32 = 60.0;
        let (left, top, right, bottom) = b.n.iter().filter(|n| n.alive).fold((f32::MAX, f32::MAX, 0.0f32, 0.0f32), |m, n| (m.0.min(n.x), m.1.min(n.y), m.2.max(n.x), m.3.max(n.y)));
        let point = |v: f32, most: usize| ((v * S as f32).max(0.0) as usize).min(most);
        let r = FARTHEST_A_LEAF_OR_CAP_REACHES_CELLS;
        let (left, top) = (point(left - r, PW), point(top - r, PH));
        Window { left, top, right: point(right + r, PW).max(left), bottom: point(bottom + r, PH).max(top) }
    }
}

const NONE: C = [-1.0; 3];

/// Give every picture point within `r` of a spot to `paint`, which may leave it as it is.
pub fn dot(o: &mut [C], x: f32, y: f32, r: f32, paint: impl Fn(f32, f32, C) -> Option<C>) {
    let s = S as f32;
    for py in (((y - r) * s).max(0.0) as usize)..=(((y + r) * s).max(0.0) as usize).min(PH - 1) { for px in (((x - r) * s).max(0.0) as usize)..=(((x + r) * s).max(0.0) as usize).min(PW - 1) {
        let p = py * PW + px;
        if let Some(c) = paint((px as f32 + 0.5) / s, (py as f32 + 0.5) / s, o[p]) { o[p] = c; }
    } }
}

/// The thread-body: cords with hairs off them, and what it puts out where it meets cave air.
fn net(g: &Ground, glow: &[f32], o: &mut [C]) {
    let inks: Vec<(Form, C, C, C)> = g.net.kinds.iter().map(|k| {
        let (f, hue) = (k.form, pigment(k.form.hue));
        (f, hue, lerp(hue, [240., 236., 214.], 0.25 + 0.5 * f.blade), pigment((f.hue + 0.18 + 0.2 * f.beat).fract()))
    }).collect();
    let open = |x: f32, y: f32| g.open(at((x as usize).min(W - 1), (y as usize).min(H - 1)));
    for (n, t) in g.net.threads.iter().enumerate() {
        let (_, hue, pale, _) = inks[t.kind];
        let (dx, dy) = (t.b.0 - t.a.0, t.b.1 - t.a.1);
        let h = |k: i64| hash(g.seed ^ 0x3EB, n as i64, k);
        // Hairs are short, and thickest on the thin young cords.
        let hairs = [0i64, 1, 2].map(|k| { let (a, l) = (dy.atan2(dx) + (h(k) - 0.5) * 3.6, (0.8 + 3.6 * h(k + 9)) * (1.2 - 0.6 * t.r).max(0.3)); (t.a.0 + dx * h(k + 5), t.a.1 + dy * h(k + 5), a.cos() * l, a.sin() * l) });
        let mut min_x = t.a.0.min(t.b.0) - t.r;
        let mut max_x = t.a.0.max(t.b.0) + t.r;
        let mut min_y = t.a.1.min(t.b.1) - t.r;
        let mut max_y = t.a.1.max(t.b.1) + t.r;
        for (ax, ay, hdx, hdy) in hairs {
            min_x = min_x.min(ax.min(ax + hdx) - 0.2);
            max_x = max_x.max(ax.max(ax + hdx) + 0.2);
            min_y = min_y.min(ay.min(ay + hdy) - 0.2);
            max_y = max_y.max(ay.max(ay + hdy) + 0.2);
        }
        let s = S as f32;
        let py0 = ((min_y - 0.5) * s).max(0.0) as usize;
        let py1 = (((max_y + 0.5) * s).max(0.0) as usize).min(PH - 1);
        let px0 = ((min_x - 0.5) * s).max(0.0) as usize;
        let px1 = (((max_x + 0.5) * s).max(0.0) as usize).min(PW - 1);
        let inv_len2 = 1.0 / (dx * dx + dy * dy).max(1e-4);
        for py in py0..=py1 { for px in px0..=px1 {
            let p = py * PW + px;
            let (rx, ry) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
            let (x, y) = (rx + 0.9 * (noise(g.seed ^ 108, rx / 2.4, ry / 2.4) - 0.5), ry + 0.9 * (noise(g.seed ^ 109, rx / 2.4, ry / 2.4) - 0.5));
            if open(x, y) { continue; }
            let u = (((x - t.a.0) * dx + (y - t.a.1) * dy) * inv_len2).clamp(0.0, 1.0);
            let d = (x - t.a.0 - dx * u).hypot(y - t.a.1 - dy * u);
            let mut hair = 0.0f32;
            for (ax, ay, hdx, hdy) in hairs {
                let hu = (((x - ax) * hdx + (y - ay) * hdy) / (hdx * hdx + hdy * hdy).max(1e-4)).clamp(0.0, 1.0);
                let hd = (x - ax - hdx * hu).hypot(y - ay - hdy * hu);
                if hd < 0.13 * (1.0 - 0.6 * hu) { hair = hair.max(0.55 * (1.0 - hu)); }
            }
            if d >= t.r && hair <= 0.0 { continue; }
            let l = mean(glow, &around(x, y));
            let c = o[p];
            o[p] = if d < t.r { let skin = 0.72 + 0.50 * noise(g.seed ^ 106, x / 0.7, y / 0.7) - 0.16 * (d / t.r).cube(); lerp(c, mul(lerp(pale, hue, 0.45 * noise(g.seed ^ 107, x / 5.0, y / 5.0)), (0.62 + 0.42 * l) * skin), (0.30 + 0.75 * t.r).min(0.86) * (1.0 - 0.6 * (d / t.r).cube())) } else { lerp(c, mul(pale, 0.55 + 0.4 * l), hair) };
        } }
    }
    for (n, t) in g.net.fruits.iter().enumerate() {
        let (f, hue, pale, b_hue) = inks[t.kind];
        let h = |k: i64| hash(g.seed ^ 0x3EC, n as i64, k);
        // From a floor or a wall a stalk turns up; from a roof it hangs.
        let up = if t.off_wall.1 > 0.4 { 1.0 } else { -1.0 };
        let tall = t.size;
        let stem = |v: f32| t.stalk(g.seed, n, v);
        let head = tall * (0.20 + 0.30 * f.blade) * (0.8 + 0.4 * h(2));
        let (hx, hy) = stem(1.0);
        let thin = t.thin(&f);
        dot(o, (t.x + hx) * 0.5, (t.y + hy) * 0.5, tall * 0.75 + head * 2.4, |x, y, c| {
            if !open(x, y) { return None; }
            // Nothing grown has a ruled edge.
            let (wx, wy) = (noise(g.seed ^ 111, x * 3.0 / head, y * 3.0 / head) - 0.5, noise(g.seed ^ 112, x * 3.0 / head, y * 3.0 / head) - 0.5);
            // Across the head, and along its axis away from the stalk; each head sits a little askew.
            let (a, b) = ((x - hx) / head + 0.34 * wx, (y - hy) * up / head + 0.34 * wy);
            let k = (h(3) - 0.5) * 0.9;
            let (u, v) = (a * k.cos() - b * k.sin(), (a * k.sin() + b * k.cos()) * (0.8 + 0.5 * h(4)));
            let rib = 0.5 + 0.5 * (u * (7.0 + 9.0 * f.cut)).cos();
            let inside = if f.tip < 0.34 {
                // A shade over hanging gills.
                if v > -0.10 && u.hypot(v * (1.2 + f.lift)) < 1.0 { Some(0.35 + 0.35 * rib * (1.0 - v)) }
                else if v <= -0.10 && v > -0.10 - 0.5 * (1.0 - u * u).max(0.0) && rib > 0.45 { Some(1.15) } else { None }
            } else if f.tip < 0.67 {
                // A bladder, brightest in the middle, banded where it swelled.
                let d = u.hypot(v / (1.1 + 0.9 * f.lift));
                (d < 1.0).then(|| (1.25 - d) * (0.75 + 0.25 * (v * (4.0 + 9.0 * f.beat)).sin()) + if d > 0.86 { 0.35 } else { 0.0 })
            } else {
                // A crown of feelers, each with a lit end.
                let many = 5.0 + (6.0 * f.cut).floor();
                let (a, d) = (u.atan2(v + 0.3), u.hypot(v + 0.3));
                let slot = (a / 3.4 + 0.5) * many;
                let off = (slot.fract() - 0.5).abs() * 3.4 / many * d;
                let long = 1.1 + 0.8 * hash(g.seed ^ 0x3ED, n as i64, slot.floor() as i64);
                let end = d > long - 0.26;
                if (0.0..many).contains(&slot) && d < long && off < if end { 0.13 } else { 0.055 } { Some(if end { 1.35 } else { 0.55 }) } else { (d < 0.34).then_some(0.8) }
            };
            let near = (0..=12).map(|q| { let p = stem(q as f32 / 12.0); (x - p.0).hypot(y - p.1) - thin * (1.5 - 0.6 * q as f32 / 12.0) }).fold(9.0f32, f32::min);
            if inside.is_none() && near >= tall * 0.018 { return None; }
            let l = mean(glow, &around(x, y));
            let heart = lerp(lerp(hue, b_hue, 0.5 * h(5)), [255., 250., 226.], 0.55);
            // Round, wet and mottled: lit from its own heart, dark at the skin, with one small shine.
            let spots = fbm(g.seed ^ 113, x / (0.16 * head + 0.3), y / (0.16 * head + 0.3));
            let round = (1.0 - 0.55 * (u * u + v * v)).clamp(0.25, 1.0);
            let shiny = (1.0 - (u + 0.35).hypot(v - 0.35 * up.signum() * -1.0) * 4.0).max(0.0);
            Some(match inside {
                Some(k) => { let k = k * (0.55 + 0.9 * spots); lerp(lerp(c, mul(lerp(mul(lerp(hue, b_hue, spots), 0.62), heart, (k - 0.25).clamp(0.0, 1.0)), (0.42 + 0.35 * l + 0.45 * k) * round), 0.80 + 0.14 * spots), [250., 250., 240.], 0.45 * shiny) }
                None => lerp(c, mul(lerp(hue, pale, 0.35), (0.34 + 0.5 * l) * (0.70 + 0.6 * spots) * (1.0 - 0.45 * ((near + thin) / thin).clamp(0.0, 1.0).sq())), 0.88),
            })
        });
    }
}

/// Light from the living and from crystals, laid over everything near it: a tight core and a wide spill.
fn lamps(g: &Ground, life: &Life, o: &mut [C]) {
    let mut f = [vec![0.0f32; N], vec![0.0f32; N], vec![0.0f32; N]];
    let mut any_f = false;
    let mut any_own = false;
    for b in life.bodies.iter().filter(|b| b.alive && b.t.form.glow > 0.5) {
        let p = pigment(b.t.form.hue);
        let top = p[0].max(p[1]).max(p[2]);
        let c = p.map(|v| (v / top).powf(1.6));
        for n in b.n.iter().filter(|n| n.alive && n.air) {
            for (i, w) in around(n.x, n.y) { let v = b.lit(n) * w * g.shut[i].max(0.35); for k in 0..3 { f[k][i] += v * c[k]; } }
            any_f = true;
        }
    }
    let lights: Vec<C> = g.net.kinds.iter().map(|k| {
        let p = pigment(k.form.hue);
        let top = p[0].max(p[1]).max(p[2]);
        p.map(|v| (v / top).powf(1.6))
    }).collect();
    let mut add = |kind: usize, x: f32, y: f32, v: f32| for (i, w) in around(x, y) { for k in 0..3 { f[k][i] += v * w * g.shut[i].max(0.12) * lights[kind][k]; } };
    for t in &g.net.threads { add(t.kind, t.a.0, t.a.1, 0.026 * t.r); any_f = true; }
    for t in &g.net.fruits { add(t.kind, t.x + t.off_wall.0 * t.size * 0.75, t.y + t.off_wall.1 * t.size * 0.75, 0.10 * t.size); any_f = true; }
    let mut own = [vec![0.0f32; N], vec![0.0f32; N], vec![0.0f32; N]];
    for i in 0..N {
        if g.gleam[i] < 0.02 || g.cell[i] != Cell::Rock || g.matter(i).made != Made::Crystal { continue; }
        let t = g.matter(i).tone;
        let top = t[0].max(t[1]).max(t[2]).max(1.0);
        for k in 0..3 { own[k][i] = g.gleam[i] * (0.04 + 0.96 * g.shut[i]) * (t[k] / top).powf(1.4); }
        any_own = true;
    }
    if !any_f && !any_own { return; }
    let own: Option<[Vec<f32>; 3]> = any_own.then(|| [blur(&own[0], 13), blur(&own[1], 13), blur(&own[2], 13)]);
    let near_wide: Option<([Vec<f32>; 3], [Vec<f32>; 3])> = any_f.then(|| ([blur(&f[0], 1), blur(&f[1], 1), blur(&f[2], 1)], [blur(&f[0], 9), blur(&f[1], 9), blur(&f[2], 9)]));
    // Mark cells that can affect any of their S x S samples.
    let mut active = vec![false; N];
    for i in 0..N {
        let mut v = 0.0f32;
        if let Some(own) = &own { v = v.max(own[0][i]).max(own[1][i]).max(own[2][i]); }
        if let Some((near, wide)) = &near_wide {
            for k in 0..3 { v = v.max(near[k][i] + wide[k][i]); }
        }
        if v > 1e-4 { active[i] = true; }
    }
    for cy in 0..H {
        for cx in 0..W {
            let mut any_here = false;
            for dy in 0..=2usize {
                let ny = (cy + dy).saturating_sub(1).min(H - 1);
                for dx in 0..=2usize {
                    let nx = (cx + dx).saturating_sub(1).min(W - 1);
                    if active[ny * W + nx] { any_here = true; break; }
                }
                if any_here { break; }
            }
            if !any_here { continue; }
            for sy in 0..S {
                let py = cy * S + sy;
                let fy = py as f32 / S as f32;
                let row = py * PW;
                for sx in 0..S {
                    let px = cx * S + sx;
                    let q = around(px as f32 / S as f32, fy);
                    let p = row + px;
                    for k in 0..3 {
                        if let Some(own) = &own {
                            let c = mean(&own[k], &q);
                            if c > 1e-3 { o[p][k] += (30.0 + 0.45 * o[p][k]) * (c * 2.4).min(1.0); }
                        }
                        if let Some((near, wide)) = &near_wide {
                            let (a, b) = (mean(&near[k], &q), mean(&wide[k], &q));
                            if a + b > 1e-4 { o[p][k] += 150.0 * (a * 5.0).min(1.0) + (62.0 + 0.9 * o[p][k]) * (b * 26.0).min(1.1); }
                        }
                    }
                }
            }
        }
    }
}


pub fn flyers(g: &Ground, seen: &[crate::fly::Seen], lines: &[usize], px: &mut [[u8; 3]]) {
    let (pw, ph, out) = (W * OUT, H * OUT, OUT as f32);
    for (p, line) in seen.iter().zip(lines) {
        let (cx, cy) = (p.x * out, p.y * out);
        let half = (0.175 * p.s * out).max(0.95);
        let speed = p.vx.hypot(p.vy);
        let (dx, dy) = if speed > 0.5 { (p.vx / speed, 0.45 * p.vy / speed) } else { (if hash(77, *line as i64, p.x as i64) < 0.5 { -1.0 } else { 1.0 }, 0.0) };
        let l = f32::hypot(dx, dy).max(1e-3);
        let (dx, dy) = (dx / l, dy / l);
        let back = (dy * dx.signum(), -dx.abs());
        let i = at((p.x as usize).min(W - 1), (p.y as usize).min(H - 1));
        let tone = pigment(hash(g.seed ^ 91, *line as i64, 3));
        let wide = (half * 2.6) as usize + 2;
        for y in (cy as usize).saturating_sub(wide)..(cy as usize + wide + 1).min(ph) { for x in (cx as usize).saturating_sub(wide)..(cx as usize + wide + 1).min(pw) {
            let (mut body, mut wing) = (0.0f32, 0.0f32);
            for k in 0..16 {
                let (a, b) = (x as f32 + (k % 4) as f32 * 0.25 + 0.125 - cx, y as f32 + (k / 4) as f32 * 0.25 + 0.125 - cy);
                let (u, v) = ((a * dx + b * dy) / half, (a * back.0 + b * back.1) / half);
                if u.hypot(v / 0.36) < 1.0 { body += 0.0625; }
                let (wu, wv) = (u + 0.15 + 0.35 * v, v - 0.95 * p.up.max(0.25));
                if wu.hypot(wv / (0.25 + 0.85 * p.up)) < 0.62 && v > 0.1 { wing += 0.0625; }
            }
            if body + wing <= 0.0 { continue; }
            let q = &mut px[y * pw + x];
            let c = q.map(|v| v as f32);
            let near = (c[0] + c[1] + c[2]) / 765.0;
            let against_light = ((near - 0.42) * 6.0).clamp(0.0, 1.0);
            let caught = 0.55 + 0.45 * g.light[i].min(1.0) + 0.5 * near;
            let rim = mul(lerp(tone, [250., 240., 222.], 0.72), caught);
            let wings = lerp(rim, mul(lerp(tone, [235., 232., 220.], 0.6), 0.75), against_light);
            let trunk = lerp(rim, mul(tone, 0.22), against_light);
            let c = lerp(c, wings, wing * (0.60 - 0.20 * p.up));
            *q = lerp(c, trunk, body).map(|v| v.clamp(0.0, 255.0) as u8);
        } }
    }
}

pub fn falling(g: &Ground, wind: f32, sec: f32, round_seconds: f32, px: &mut [[u8; 3]]) {
    let d = &g.day;
    if d.falls_mm_per_hour < 0.02 { return; }
    let (pw, ph) = (W * OUT, H * OUT);
    let (rain, snow) = (d.falls_mm_per_hour * (1.0 - d.falls_as_snow), d.falls_mm_per_hour * d.falls_as_snow);
    let light = d.tint([222., 230., 238.]);
    let whole_rounds = |cells_per_second: f32, high: f32| (cells_per_second * round_seconds / high).round().max(1.0) * high / round_seconds;
    let mut add = |x: f32, y: f32, share: f32| {
        if x < 0.0 || y < 0.0 || x >= pw as f32 || y >= ph as f32 { return; }
        let i = at(x as usize / OUT, y as usize / OUT);
        if g.solid(i) || g.cell[i] == Cell::Water || g.shut[i] > 0.4 { return; }
        let q = &mut px[y as usize * pw + x as usize];
        *q = lerp(q.map(|v| v as f32), light, share).map(|v| v.clamp(0.0, 255.0) as u8);
    };
    for (kind, falls) in [(0u64, rain), (1, snow)] {
        let many = if kind == 0 { (7000.0 * falls.sqrt()).min(16000.0) } else { (9000.0 * falls.sqrt()).min(9000.0) } as i64;
        for n in 0..many {
            let h = |k: i64| hash(g.seed ^ 130 ^ kind, n, k);
            let near = h(0).sq();
            let high = ph as f32 * 1.2;
            let speed = whole_rounds(if kind == 0 { 1500.0 + 1300.0 * near } else { 90.0 + 130.0 * near }, high);
            let lean = if kind == 0 { 0.34 * wind } else { 1.3 * wind };
            let y = (h(1) * high + speed * sec).rem_euclid(high) - 0.1 * ph as f32;
            let wide = pw as f32 * 1.4;
            let x = (h(2) * wide + lean * y).rem_euclid(wide) - 0.2 * pw as f32;
            if kind == 0 {
                let long = 14.0 + 44.0 * near;
                for t in 0..long as usize { let t = t as f32; add(x - lean * t, y - t, (0.16 + 0.42 * near) * (1.0 - t / long)); }
            } else {
                let sway = 5.0 * (std::f32::consts::TAU * (sec / round_seconds * (1.0 + (h(3) * 3.0).floor()) + h(4))).sin();
                let r = 0.7 + 1.5 * near;
                let e = r.ceil() as i64;
                for v in -e..=e { for u in -e..=e {
                    let k = (1.0 - (u as f32).hypot(v as f32) / (r + 0.5)).max(0.0);
                    if k > 0.0 { add(x + sway + u as f32, y + v as f32, (0.35 + 0.6 * near) * (1.6 * k).min(1.0)); }
                } }
            }
        }
    }
}

/// The next slice of land back: the earlier generation standing on the same ground.
fn back(g: &Ground, elder: &Life, glow: &[f32]) -> Vec<C> {
    let mut o = vec![NONE; PW * PH];
    let (none, lit) = (vec![false; PW * PH], vec![0.8f32; N]);
    for (bi, b) in elder.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.t.stiff > 0.3) {
        fringe(&WORLD, g, b, bi, glow, &lit, &none, &mut o, true);
        tissue(&WORLD, g, b, bi, glow, &lit, &none, &mut o);
        fringe(&WORLD, g, b, bi, glow, &lit, &none, &mut o, false);
    }
    o
}

/// The slice in front, near enough to be dark and out of focus. It keeps to the corners.
fn front(g: &Ground, elder: &Life, o: &mut [C]) {
    let zoom = 2.6;
    let bank = |x: f32| {
        let e = ((x / W as f32 - 0.5).abs() * 2.0).powf(3.0);
        H as f32 * (1.012 - 0.115 * e) - 9.0 * e * (fbm(g.seed ^ 111, x / 34.0, 0.0) - 0.5) * 2.0 - 2.5 * e * noise(g.seed ^ 112, x / 2.0, 0.0)
    };
    let mut tall: Vec<(f32, usize)> = elder.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.t.stiff > 0.4 && b.n.iter().all(|n| !n.alive || n.r < 3.6)
            && b.n.iter().filter(|n| n.alive && n.air).count() * 5 > b.count * 3)
        .map(|(i, b)| (b.n.iter().filter(|n| n.alive && n.air).map(|n| b.born.1 - n.y).fold(0.0, f32::max), i)).filter(|v| v.0 > 9.0 && v.0 < 48.0).collect();
    tall.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut near = vec![0.0f32; PW * PH];
    let lit = vec![1.0f32; N];
    let none = vec![false; PW * PH];
    for (k, (_, i)) in tall.iter().take(5).enumerate() {
        let b = &elder.bodies[*i];
        let mut one = vec![NONE; PW * PH];
        fringe(&WORLD, g, b, *i, &lit, &lit, &none, &mut one, true);
        tissue(&WORLD, g, b, *i, &lit, &lit, &none, &mut one);
        fringe(&WORLD, g, b, *i, &lit, &lit, &none, &mut one, false);
        let u = 0.10 * hash(g.seed ^ 113, k as i64, 0) + 0.05 * (k / 2) as f32;
        let bx = W as f32 * if k % 2 == 0 { u } else { 1.0 - u };
        let by = bank(bx) + 3.0;
        for py in (PH * 2 / 5)..PH { for px in 0..PW {
            let (x, y) = (px as f32 / S as f32, py as f32 / S as f32);
            if (x - bx).abs() > W as f32 * 0.21 || y > by { continue; }
            // Out of focus: each point is spread over a few round it.
            let mut hit = 0.0;
            for (dx, dy) in [(0.0, 0.0), (0.9, 0.3), (-0.8, 0.5), (0.3, -0.9), (-0.4, -0.8)] {
                let (lx, ly) = (b.born.0 + (x + dx - bx) / zoom, b.born.1 + (y + dy - by) / zoom);
                if lx < 0.0 || ly < 0.0 || lx >= W as f32 || ly >= H as f32 { continue; }
                if one[(ly * S as f32) as usize * PW + (lx * S as f32) as usize][0] >= 0.0 { hit += 0.2; }
            }
            let p = py * PW + px;
            near[p] = f32::max(near[p], hit);
        } }
    }
    for py in 0..PH { for px in 0..PW {
        let (x, y) = (px as f32 / S as f32, py as f32 / S as f32);
        let h = near[py * PW + px].max(((y - bank(x)) * 0.9).clamp(0.0, 1.0));
        if h > 0.0 { o[py * PW + px] = lerp(o[py * PW + px], shine(g, [30., 31., 34.], 0.7, 0.10), h * 0.96); }
    } }
}

/// Fossils: mineral took the place of the body, a little proud of the bed or a little sunk.
fn bones(g: &Ground, glow: &[f32], hard: &[bool], o: &mut [C]) {
    let s = S as f32;
    for (k, f) in g.fossils.iter().enumerate() {
        let (cs, sn) = (f.tilt.cos(), f.tilt.sin());
        let go = |x: f32, y: f32| (f.x + x * cs - y * sn, f.y + x * sn + y * cs);
        let bed = face(g, f.x, f.y).tone;
        let tone = lerp(lerp([196., 176., 142.], [52., 46., 46.], (hash(g.seed ^ 121, k as i64, 0) > 0.6) as u8 as f32), bed, 0.38);
        for l in &f.limbs {
            let ((ax, ay), (bx, by)) = (go(l[0], l[1]), go(l[3], l[4]));
            let (dx, dy) = (bx - ax, by - ay);
            let len = dx.hypot(dy).max(1e-3);
            let ribs = 0.5 + 2.2 * l[6];
            let m = l[2].max(l[5]) + ribs;
            for py in (((ay.min(by) - m) * s).max(0.0) as usize)..=(((ay.max(by) + m) * s) as usize).min(PH - 1) { for px in (((ax.min(bx) - m) * s).max(0.0) as usize)..=(((ax.max(bx) + m) * s) as usize).min(PW - 1) {
                let p = py * PW + px;
                if !hard[p] { continue; }
                let (x, y) = ((px as f32 + 0.5) / s - ax, (py as f32 + 0.5) / s - ay);
                let t = ((x * dx + y * dy) / (len * len)).clamp(0.0, 1.0);
                let (ox, oy) = (x - dx * t, y - dy * t);
                let (d, r) = (ox.hypot(oy), l[2] + (l[5] - l[2]) * t);
                let gone = noise(g.seed ^ 122, (px as f32) / 9.0, (py as f32) / 9.0) > 0.74;
                // What had been leaves or feelers is left as fine ribs across the limb.
                let rib = d < r + ribs && ((x * dx + y * dy) / len * 1.7 + d * 1.1).rem_euclid(2.0) < 0.7;
                let a = if gone { 0.0 } else if d < r { 0.80 } else if rib { 0.42 * (1.0 - (d - r) / ribs) } else { 0.0 };
                if a == 0.0 { continue; }
                let up = (ox * SUN[0] + oy * SUN[1]) / r.max(0.3) * 0.28;
                let g0 = glow[at((px / S).min(W - 1), (py / S).min(H - 1))];
                o[p] = lerp(o[p], shine(g, tone, (0.62 + 0.5 * g0) * (1.0 + up), (0.24 + 0.2 * g0) * (1.0 + up)), a);
            } }
        }
    }
}

/// Five pigments a line may have settled on, and the shades between.
pub fn pigment(h: f32) -> C {
    let p: [C; 5] = [[104., 118., 62.], [196., 148., 62.], [158., 62., 70.], [112., 88., 158.], [84., 146., 148.]];
    let t = h.clamp(0.0, 0.999) * 4.0;
    lerp(p[t as usize], p[t as usize + 1], t.fract())
}


/// Matter-eaters that stand hold their young out under a cap, wide as what the stem brings up.
fn caps(g: &Ground, life: &Life, of: usize, glow: &[f32], sun: &[f32], o: &mut [C]) {
    let s = S as f32;
    for (bi, b) in life.bodies.iter().enumerate().filter(|(bi, b)| *bi == of && b.alive && b.walk.is_none() && b.t.taste > 0.62 && b.t.stiff > 0.3) {
        for n in b.n.iter().filter(|n| n.alive && n.air && n.link.len() == 1 && n.run > 0.0) {
            let f = b.t.form;
            let wide = n.s.powf(0.9) * (1.0 + 1.6 * b.t.hoard + 2.2 * f.blade + 0.10 * n.run / b.s).min(8.0) * (1.25 - 0.9 * f.beat * f.beat);
            let tall = wide * (0.18 + 1.5 * f.tip * f.tip + 0.3 * (1.0 - b.t.reach));
            // A line that hangs its limbs holds its young in a cup, one that swells along the limb in a ball.
            let (cup, ball) = (f.lift < 0.36, f.beat > 0.72);
            let q = around(n.x, n.y);
            let (l, lit) = (mean(glow, &q), mean(sun, &q));
            let tone = lerp(lerp(pigment(f.hue), [206., 192., 176.], 0.35), b.tone, 0.25);
            for py in (((n.y - tall - 1.0) * s).max(0.0) as usize)..=(((n.y + tall + 1.2) * s) as usize).min(PH - 1) { for px in (((n.x - wide - 1.0) * s).max(0.0) as usize)..=(((n.x + wide + 1.0) * s) as usize).min(PW - 1) {
                let (x, y) = (((px as f32 + 0.5) / s - n.x) / wide, ((py as f32 + 0.5) / s - n.y) / tall);
                let e = x * x + y * y;
                let i = at((px / S).min(W - 1), (py / S).min(H - 1));
                let rim = 0.10 * f.cut * (x * 9.0 + n.rest().x).sin();
                let out = if ball { false } else if cup { y < -0.12 + rim } else { y > 0.22 * (1.0 - x * x) + rim };
                if g.solid(i) || e > 1.0 || out { continue; }
                let gill = if ball { false } else if cup { y < 0.10 - 0.2 * x * x } else { y > 0.02 + rim };
                let spot = noise(bi as u64 ^ 0xCA, x * (2.0 + 5.0 * f.tuft) + n.rest().x, y * (2.0 + 5.0 * f.tuft)) > 0.55 + 0.45 * f.cut;
                let c = if gill { mul(tone, 0.45 + 0.3 * ((x * wide * 5.0).sin() > 0.0) as u8 as f32) } else if spot { lerp(tone, [226., 217., 204.], 0.6) } else { tone };
                let turn = (x * SUN[0] + y * SUN[1] + (1.0 - e).sqrt() * SUN[2]).max(0.0);
                o[py * PW + px] = shine(g, c, (0.3 + 0.7 * l) * (0.75 - 0.35 * y), lit * turn);
            } }
        }
    }
}

/// Film stands up as far as it is strong.
fn turf(g: &Ground, glow: &[f32], sun: &[f32], o: &mut [C]) {
    for y in 2..H - 2 { for x in 1..W - 1 {
        let i = at(x, y);
        if !g.solid(i) || g.cell[i - W] != Cell::Air || g.film[i] < 0.12 { continue; }
        for s in 0..S {
            let h = hash(g.seed ^ 83, (x * S + s) as i64, y as i64);
            let tall = (g.film[i] * (0.5 + 5.0 * h * noise(g.seed ^ 84, x as f32 / 6.0, 0.0)) * S as f32 * 0.5) as usize;
            let lean = (hash(g.seed ^ 85, (x * S + s) as i64, 1) - 0.4) * 0.7;
            for t in 0..tall {
                let (px, py) = ((x * S + s) as f32 + lean * (t * t) as f32 / 16.0, (y * S) as i64 - t as i64);
                if px < 0.0 || px >= PW as f32 || py < 0 { break; }
                let c = lerp([58., 70., 42.], [138., 140., 84.], t as f32 / tall as f32 * 0.7 + h * 0.3);
                let lf = g.land.leaf();
                let c = [c[0] * lf[0], c[1] * lf[1], c[2] * lf[2]];
                let l = glow[i - W];
                o[py as usize * PW + px as usize] = shine(g, lerp([130., 120., 98.], c, l * 3.0), 0.25 + 0.7 * l, 0.75 * sun[i - W] * (0.4 + 0.6 * t as f32 / tall as f32));
            }
        }
    } }
}

/// A limb cut along its length: skin, the flesh that moves it, what carries, and the hard part down the middle.
fn section(b: &Body, n: &crate::body::Node, m: &crate::body::Node, s: f32, side: f32, rr: f32, (way, x, y): (f32, f32, f32), (skin, f): (C, f32)) -> C {
    let mix = |a: f32, b: f32| a + (b - a) * s;
    let (e, t) = (side.abs(), b.t);
    let (flex, hard) = (mix(n.inner.flex, m.inner.flex), mix(n.inner.hard, m.inner.hard));
    let grain = noise(0x5C, side * rr * 5.0 + 40.0, way * 0.6);
    let rind = 1.0 - (0.10 + 0.12 * t.stiff) * (0.6 / rr).clamp(0.5, 1.6);
    if e > rind { return mul(lerp(skin, [70., 46., 40.], 0.35), 0.75); }
    let brawn = (mix(n.inner.brawn, m.inner.brawn) * n.s.sq() / (rr * rr)).clamp(0.0, 1.0);
    let flesh = lerp(skin, [226., 178., 150.], 0.55);
    let flesh = lerp(flesh, [246., 208., 112.], (mix(n.fat, m.fat) * n.s.sq() / (rr * rr)).min(0.7));
    // Strands lie along the pull, thickest where most of it is.
    let flesh = lerp(flesh, mul([186., 66., 62.], 0.72 + 0.55 * (side * rr * 14.0 + 1.5 * grain).sin().abs()), (brawn * 2.6).min(0.92));
    let flesh = mul(flesh, 0.88 + 0.24 * fbm(0x5D, x * 2.0, y * 2.0));
    let core = ((t.stiff - 0.12) * 1.2).clamp(0.0, 0.62) * (0.45 + 0.55 * hard) * (1.0 - 0.55 * flex);
    if e < core {
        // At a joint the hard part stops, with a smooth pad between the ends.
        if flex > 0.55 { return if (e / core) < 0.75 { [150., 186., 196.] } else { [104., 132., 148.] }; }
        let ring = if t.stiff > 0.5 { 0.80 + 0.26 * ((e * rr * 9.0 + 2.0 * grain).sin() > 0.0) as u8 as f32 } else { 0.86 + 0.20 * fbm(0x5E, x * 4.0, y * 4.0) };
        return mul(if t.stiff > 0.5 { [196., 164., 116.] } else { [236., 226., 200.] }, ring * (1.12 - 0.5 * (e / core).sq()));
    }
    let c = mul(flesh, 1.10 - 0.42 * e * e);
    // One way out to the ends and one back, as wide as what they carry; they wander, and thin limbs have one.
    let wander = 0.10 * (noise(0x5F, way * 0.35, side.signum()) - 0.5);
    let wide = (0.025 + 0.055 * f).max(0.045 / rr);
    let lane = core + (rind - core) * 0.45 + wander;
    let off = (e - lane).abs() / wide;
    if off < 1.0 && (rr > 0.7 || side > 0.0) { return lerp(c, if side > 0.0 { [150., 44., 46.] } else { [92., 88., 128.] }, 0.85 * (1.0 - off * off).sqrt()); }
    // Finer ones leave them on both sides and end in the flesh.
    let twig = (way * 1.1 + (e - lane) * rr * 1.4).rem_euclid(1.7);
    if rr > 0.9 && twig < 0.09 && (e - lane).abs() * rr < 0.55 * hash(0x60, (way / 1.55) as i64, side.signum() as i64) + 0.1 { return lerp(c, [150., 62., 60.], 0.5); }
    c
}

fn r_of(area: f32, s: f32) -> f32 { area.sqrt() * s }

/// Organs, seen when a body is cut open, dimly through soft tissue, and pods always, for they hang outside.
fn organs(v: &View, b: &Body, glow: &[f32], soft: f32, hard: &[bool], o: &mut [C]) {
    let s = v.z;
    let hue = pigment(b.t.form.hue);
    for (ni, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive) { for k in [SAC, GUT, PUMP, POD] {
        let size = n.inner.organ[k];
        let show = if k == POD { if b.t.taste > 0.62 { 0.0 } else { 1.0 } } else if v.open { 1.0 } else { 0.62 * soft };
        if size < 0.12 || r_of(size, n.s) * s < 1.5 || show < 0.05 { continue; }
        let r = size.sqrt() * n.s;
        let (long, wide) = match k { GUT => (r * 2.3, r * 0.75), SAC => (r * 1.7, r * 0.8), PUMP => (r * 1.6, r * 0.85), _ => (r * 1.35, r * 0.8) };
        let wide = if k == POD { wide } else { wide.min(n.r * 0.80) };
        let long = if k == POD { long } else { long.min(n.r * if k == GUT { 1.6 } else { 1.1 }) };
        let odd = ni as u64 * 31 + k as u64;
        let (dx, dy) = n.dir;
        let l = mean(glow, &around(n.x, n.y));
        let lit = if v.open { 1.0 } else { 0.35 + 0.75 * l };
        let q = long.max(wide) + 0.3;
        let (cx, cy) = if k == POD { (n.x + dx * r * 0.6, n.y + dy * r * 0.6 + 0.3 * r) } else { (n.x, n.y) };
        for py in (((cy - q - v.y) * s).max(0.0) as usize)..=(((cy + q - v.y) * s).max(0.0) as usize).min(v.h - 1) { for px in (((cx - q - v.x) * s).max(0.0) as usize)..=(((cx + q - v.x) * s).max(0.0) as usize).min(v.w - 1) {
            let p = py * v.w + px;
            if hard[p] { continue; }
            let (x, y) = (v.x + (px as f32 + 0.5) / s - cx, v.y + (py as f32 + 0.5) / s - cy);
            let (u, w) = ((x * dx + y * dy) / long, (y * dx - x * dy) / wide * hand_of(n));
            let lump = 1.0 + 1.1 * (noise(odd, u * 1.3 + 9.0, w * 1.3 + 9.0) - 0.42) + 0.3 * (noise(odd ^ 0x51, u * 4.0 + 9.0, w * 4.0 + 9.0) - 0.5);
            let e = u.hypot(w * (1.0 + 0.45 * u)) * lump.max(0.75);
            if e > 1.0 { continue; }
            let dome = (0.62 + 0.55 * (1.0 - e * e).sqrt() - 0.22 * (x * 0.5 + y * 0.72) / q).max(0.2);
            let c = match k {
                // Two chambers, thick walled, with a waist between.
                PUMP => { let a = ((u.abs() - 0.45) / 0.36).hypot(w / 0.55); if a < 1.0 { [92., 14., 26.] } else { lerp([196., 52., 56.], [232., 120., 104.], noise(3, u * 7.0, w * 7.0)) } }
                // One tube folded over and over; more folds the larger it is.
                GUT => { let folds = 4.0 + 1.5 * long; let z = (u * folds + 0.9 * (w * 2.2).cos()).rem_euclid(1.0) - 0.5; lerp([122., 74., 48.], [214., 158., 104.], 1.0 - (z * 2.0).abs()) }
                SAC => lerp([206., 138., 44.], [255., 226., 142.], (1.0 - e).sqrt()),
                _ => { let (near, _, id) = pebble(ni as u64 ^ 0x90D, u * 2.6 + 9.0, w * 2.6 + 9.0); if v.open && e < 0.84 { mul(lerp([236., 216., 170.], hue, 0.25 + 0.4 * id), (1.15 - 0.9 * near).max(0.35)) } else { lerp(lerp(hue, [250., 214., 150.], 0.35), mul(hue, 0.6), 0.5 * noise(ni as u64, u * 5.0, w * 5.0)) } }
            };
            let rim = ((1.0 - e) / if v.open { 0.12 } else { 0.45 }).min(1.0);
            o[p] = lerp(o[p], mul(c, dome * lit * (0.7 + 0.3 * rim)), show * rim);
        } }
    } }
}

/// Bodies of this world side by side, whole and cut open, each drawn as large as it will go.
pub fn plate(g: &Ground, life: &Life) -> (Vec<[u8; 3]>, usize, usize) {
    let (w, h, many) = (360usize, 420usize, 6usize);
    let mut left: Vec<(usize, &Body, f32)> = life.bodies.iter().enumerate().filter(|(_, b)| b.alive && (b.count > 14 || b.walk.is_some()))
        .map(|(i, b)| (i, b, if b.walk.is_some() { 100.0 * b.s * b.count as f32 } else { 0.0 } + b.n.iter().filter(|n| n.alive).map(|n| n.inner.flex + n.inner.organ.iter().map(|o| o.min(2.0)).sum::<f32>()).sum::<f32>().sqrt())).collect();
    let mut picked: Vec<(usize, &Body, f32)> = vec![];
    // Each next one is the richest inside that is least like those already taken.
    while picked.len() < many && !left.is_empty() {
        let odd = |b: &Body| picked.iter().map(|(_, p, _)| (p.t.stiff - b.t.stiff).abs() + (p.t.taste - b.t.taste).abs() + (p.t.hoard - b.t.hoard).abs() + (p.t.form.hue - b.t.form.hue).abs()).fold(1.0, f32::min);
        let k = (0..left.len()).max_by(|a, b| (left[*a].2 * odd(left[*a].1)).total_cmp(&(left[*b].2 * odd(left[*b].1)))).unwrap_or(0);
        picked.push(left.swap_remove(k));
    }
    let (pw, ph) = (w * 2 * 3, h * many.div_ceil(3));
    let mut px = vec![[24u8, 25, 30]; pw * ph];
    let (glow, sun, none) = (vec![0.85f32; N], vec![0.55f32; N], vec![false; w * h * FINE * FINE]);
    for (k, (i, b, _)) in picked.iter().enumerate() {
        // Rooted ones run on under the ground, so the view keeps to the thick of the body.
        let mut nx: Vec<f32> = b.n.iter().filter(|n| n.alive).map(|n| n.x).collect();
        let mut ny: Vec<f32> = b.n.iter().filter(|n| n.alive).map(|n| n.y).collect();
        nx.sort_by(f32::total_cmp);
        ny.sort_by(f32::total_cmp);
        let cut = nx.len() / 25;
        let (x0, x1, y0, y1) = (nx[cut] - 3.0, nx[nx.len() - 1 - cut] + 3.0, ny[cut] - 3.0, ny[ny.len() - 1 - cut] + 3.0);
        let (fw, fh) = ((w * FINE) as f32, (h * FINE) as f32);
        let z = (fw / (x1 - x0)).min(fh / (y1 - y0)).min(34.0);
        for open in [false, true] {
            let v = View { x: (x0 + x1) / 2.0 - fw / z / 2.0, y: (y0 + y1) / 2.0 - fh / z / 2.0, z, w: w * FINE, h: h * FINE, open };
            let mut o = vec![if open { [40.0f32, 42., 50.] } else { [30., 31., 38.] }; v.w * v.h];
            if !open { fringe(&v, g, b, *i, &glow, &sun, &none, &mut o, true); }
            tissue(&v, g, b, *i, &glow, &sun, &none, &mut o);
            if !open { fringe(&v, g, b, *i, &glow, &sun, &none, &mut o, false); }
            let (ox, oy) = ((k % 3) * 2 * w + open as usize * w, k / 3 * h);
            for y in 0..h { for x in 0..w {
                let mut c = [0.0f32; 3];
                for a in 0..FINE { for d in 0..FINE { for q in 0..3 { c[q] += o[(y * FINE + a) * v.w + x * FINE + d][q] / (FINE * FINE) as f32; } } }
                px[(oy + y) * pw + ox + x] = c.map(|v| v.clamp(0.0, 255.0) as u8);
            } }
        }
    }
    (px, pw, ph)
}

fn hide(b: &Body, skin: C, way: f32, side: f32, up: f32, limb: bool) -> C {
    let f = b.t.form;
    let seed = (b.t.form.hue * 1e4) as u64;
    let dark = mul(lerp(skin, pigment((f.hue + 0.35).fract()), 0.45), 0.52);
    let pale = lerp(skin, [230., 220., 204.], 0.42);
    let c = lerp(skin, if up > 0.0 { pale } else { dark }, (up.abs() * 0.75).min(0.7));
    let band = (way * (0.9 + 2.2 * f.beat) + 1.2 * noise(seed, way * 0.7, side * 1.5)).sin();
    let spot = noise(seed ^ 7, way * (0.8 + 1.6 * f.cut) + 9.0, side * (1.2 + 1.6 * f.cut) + 9.0);
    let mark = if f.beat > 0.5 { ((band - 0.25) * 4.0).clamp(0.0, 1.0) } else { ((spot - 0.60) * 9.0).clamp(0.0, 1.0) };
    let c = lerp(c, if f.tip > 0.5 { dark } else { pale }, 0.62 * mark * (1.0 - up.max(0.0)));
    let every = if limb { 1.6 } else { 1.15 };
    let edge = (way / every).fract();
    let plate = ((b.t.stiff - 0.18) * 3.0).clamp(0.0, 0.8);
    mul(c, 1.0 + plate * (0.22 * edge - 0.45 * (edge > 0.86) as u8 as f32))
}

fn stamp(v: &View, hard: &[bool], o: &mut [C], (cx, cy): (f32, f32), r: f32, paint: impl Fn(f32, f32, C) -> C) {
    let s = v.z;
    for py in (((cy - r - v.y) * s).max(0.0) as usize)..=(((cy + r - v.y) * s).max(0.0) as usize).min(v.h - 1) { for px in (((cx - r - v.x) * s).max(0.0) as usize)..=(((cx + r - v.x) * s).max(0.0) as usize).min(v.w - 1) {
        let p = py * v.w + px;
        let (x, y) = ((v.x + (px as f32 + 0.5) / s - cx) / r, (v.y + (py as f32 + 0.5) / s - cy) / r);
        if hard[p] || x * x + y * y > 1.0 { continue; }
        o[p] = paint(x, y, o[p]);
    } }
}

fn outline(b: &Body, n: &crate::body::Node, m: &crate::body::Node, s: f32, (ox, oy, d): (f32, f32, f32)) -> f32 {
    let mix = |p: f32, q: f32| p + (q - p) * s;
    if n.limb || m.limb { return if n.limb && m.limb { mix(n.back, m.back) } else { n.back.max(m.back) }; }
    let f = b.t.form;
    let toward_back = (ox * mix(n.up.0, m.up.0) + oy * mix(n.up.1, m.up.1)) / d.max(1e-3);
    let t = (0.5 + 0.8 * toward_back).clamp(0.0, 1.0);
    let side = mix(n.belly, m.belly) + (mix(n.back, m.back) - mix(n.belly, m.belly)) * t * t * (3.0 - 2.0 * t);
    let way = mix(n.way, m.way) / b.s;
    let beads = (f.beat - 0.45).max(0.0);
    let bead = 0.75 * beads * (std::f32::consts::PI * way / (1.2 + 2.4 * b.t.reach)).sin().abs();
    let warts = 0.30 * f.cut * (noise((f.hue * 1e4) as u64 ^ 3, way * 1.7, 4.0 * toward_back) - 0.5);
    side * (1.0 - 0.6 * beads + bead + warts)
}

fn web(v: &View, hard: &[bool], o: &mut [C], c: [(f32, f32); 3], paint: impl Fn(f32, C) -> C) {
    let p = c.map(|(x, y)| ((x - v.x) * v.z, (y - v.y) * v.z));
    let whole = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if whole.abs() < 0.5 { return; }
    let low = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold(f32::MAX, f32::min).max(0.0) as usize;
    let high = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold(0.0, f32::max) as usize;
    for y in low(|p| p.1)..=high(|p| p.1).min(v.h - 1) { for x in low(|p| p.0)..=high(|p| p.0).min(v.w - 1) {
        let (qx, qy) = (x as f32 + 0.5, y as f32 + 0.5);
        let part = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0) * (qy - a.1) - (qx - a.0) * (b.1 - a.1)) / whole;
        let (third, first, second) = (part(p[0], p[1]), part(p[1], p[2]), part(p[2], p[0]));
        if third < 0.0 || first < 0.0 || second < 0.0 || hard[y * v.w + x] { continue; }
        o[y * v.w + x] = paint(first, o[y * v.w + x]);
    } }
}

fn shoots(v: &View, g: &Ground, b: &Body, glow: &[f32], sun: &[f32], hard: &[bool], o: &mut [C]) {
    let Some(w) = &b.walk else { return };
    let f = b.t.form;
    let skin = lerp(lerp(pigment(f.hue), b.tone, 0.2), pigment((f.hue + 0.18).fract()), 0.45);
    let webbed = (1.0 - f.cut * 1.9).clamp(0.0, 0.85);
    let lights = |p: (f32, f32)| { let q = around(p.0.clamp(2.0, W as f32 - 3.0), p.1.clamp(2.0, H as f32 - 3.0)); (0.40 + 0.76 * mean(glow, &q), mean(sun, &q)) };
    let sides: &[bool] = if w.swims { &[true, false] } else { &[false] };
    for under in sides {
        let grown: Vec<_> = w.skin.shoots.iter().map(|s| b.strokes(w, s, *under)).collect();
        let sheet = |o: &mut [C], c: [(f32, f32); 3]| {
            let (bright, lit) = lights(c[0]);
            web(v, hard, o, c, |root, under| lerp(under, shine(g, lerp(mul(skin, 1.25), mul(skin, 0.6), root), bright, 0.6 * lit), webbed * (0.72 + 0.28 * root)));
        };
        if webbed > 0.1 {
            let tip = |s: &Vec<crate::skin::Stroke>| {
                let root = s[0].from;
                let far = |p: (f32, f32)| (p.0 - root.0).hypot(p.1 - root.1);
                let most = s.iter().map(|k| k.to).fold(root, |best, p| if far(p) > far(best) { p } else { best });
                (root, (root.0 + (most.0 - root.0) * 0.85, root.1 + (most.1 - root.1) * 0.85))
            };
            if grown.len() > 3 { for pair in grown.windows(2) {
                let ((a, b), (c, d)) = (tip(&pair[0]), tip(&pair[1]));
                sheet(o, [a, c, b]);
                sheet(o, [c, b, d]);
            } }
            for s in &grown { for (i, k) in s.iter().enumerate() {
                let kids: Vec<_> = s.iter().filter(|c| c.parent == Some(i)).collect();
                if let [a, z] = kids[..] { sheet(o, [k.to, a.to, z.to]); }
            } }
        }
        for k in grown.iter().flatten() {
            let (bright, lit) = lights(k.from);
            let long = (k.mid.0 - k.from.0).hypot(k.mid.1 - k.from.1) * 2.0;
            let steps = (long * v.z * 1.2) as usize + 1;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let (a, m, z) = ((1.0 - t).sq(), 2.0 * t * (1.0 - t), t.sq());
                let at = (a * k.from.0 + m * k.mid.0 + z * k.to.0, a * k.from.1 + m * k.mid.1 + z * k.to.1);
                let c = lerp(mul(skin, 0.75), mul(skin, 1.35), if k.last { t } else { 0.3 * t });
                let r = k.wide + (k.thin - k.wide) * t;
                stamp(v, hard, o, at, r.max(0.5 / v.z), |_, y, _| shine(g, mul(c, 1.0 - 0.3 * y), bright, 0.7 * lit));
            }
        }
    }
}

pub fn growths(seed: u64) -> (Vec<[u8; 3]>, usize, usize) {
    const ACROSS: usize = 6;
    const DOWN: usize = 4;
    const TILE: usize = 300;
    let (wide, high) = (ACROSS * TILE, DOWN * TILE);
    let mut px = vec![[255u8; 3]; wide * high];
    let mut rng = Rng::new(seed ^ 0x6A0);
    for k in 0..ACROSS * DOWN {
        let habit = Habit::born(&mut rng);
        let links = growth::grow((0.0, 0.0), &habit, 320, 1.0, |_, _| true, &mut rng);
        let far = links.iter().map(|l| l.b.0.abs().max(l.b.1.abs())).fold(1.0, f32::max);
        let z = 0.47 * TILE as f32 / far;
        let middle = (((k % ACROSS) as f32 + 0.5) * TILE as f32, ((k / ACROSS) as f32 + 0.5) * TILE as f32);
        for l in &links { stroke(&mut px, wide, (middle.0 + z * l.a.0, middle.1 + z * l.a.1), (middle.0 + z * l.b.0, middle.1 + z * l.b.1), (l.r * z).max(0.7)); }
    }
    (px, wide, high)
}

fn stroke(px: &mut [[u8; 3]], wide: usize, a: (f32, f32), b: (f32, f32), r: f32) {
    let high = px.len() / wide;
    let steps = ((b.0 - a.0).hypot(b.1 - a.1) * 2.0).ceil().max(1.0) as usize;
    for s in 0..=steps {
        let u = s as f32 / steps as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
        for row in (y - r).max(0.0) as usize..=((y + r) as usize).min(high - 1) {
            for col in (x - r).max(0.0) as usize..=((x + r) as usize).min(wide - 1) {
                if (col as f32 + 0.5 - x).hypot(row as f32 + 0.5 - y) <= r { px[row * wide + col] = [0; 3]; }
            }
        }
    }
}

pub fn shapes(g: &Ground, life: &Life) -> (Vec<[u8; 3]>, usize, usize) {
    const ACROSS: usize = 5;
    const TILE: usize = 380;
    let mut walkers: Vec<(usize, &Body)> = life.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.walk.is_some()).collect();
    walkers.sort_by(|a, b| (b.1.s * b.1.trunk_long()).total_cmp(&(a.1.s * a.1.trunk_long())));
    walkers.truncate(ACROSS);
    let (wide, high) = (ACROSS * TILE, 2 * TILE);
    let mut px = vec![[255u8; 3]; wide * high];
    let (glow, sun, none) = (vec![0.85f32; N], vec![0.55f32; N], vec![false; TILE * TILE]);
    for (k, (i, b)) in walkers.iter().enumerate() {
        let w = b.walk.as_ref().expect("walkers walk");
        let mut dots: Vec<(f32, f32)> = b.n.iter().filter(|n| n.alive).map(|n| (n.x, n.y)).collect();
        for s in &w.skin.shoots { dots.extend(b.strokes(w, s, false).iter().map(|k| k.to)); }
        let span = |f: fn(&(f32, f32)) -> f32| (dots.iter().map(f).fold(f32::MAX, f32::min), dots.iter().map(f).fold(f32::MIN, f32::max));
        let ((x0, x1), (y0, y1)) = (span(|d| d.0), span(|d| d.1));
        let z = TILE as f32 / ((x1 - x0).max(y1 - y0) + 8.0 * b.s);
        let v = View { x: (x0 + x1) / 2.0 - TILE as f32 / z / 2.0, y: (y0 + y1) / 2.0 - TILE as f32 / z / 2.0, z, w: TILE, h: TILE, open: false };
        let paper = [232.0f32, 230.0, 224.0];
        let mut o = vec![paper; TILE * TILE];
        tissue(&v, g, b, *i, &glow, &sun, &none, &mut o);
        for (p, c) in o.iter().enumerate() {
            let (x, y) = (k * TILE + p % TILE, p / TILE);
            px[(y + TILE) * wide + x] = c.map(|v| v.clamp(0.0, 255.0) as u8);
            px[y * wide + x] = if *c == paper { [255; 3] } else { [0; 3] };
        }
    }
    (px, wide, high)
}

fn senses(v: &View, g: &Ground, b: &Body, glow: &[f32], sun: &[f32], hard: &[bool], o: &mut [C]) {
    let Some(w) = &b.walk else { return };
    let f = b.t.form;
    let (mouth, neck) = (&b.n[w.trunk[0] as usize], &b.n[w.trunk[1] as usize]);
    let (dx, dy) = (mouth.x - neck.x, mouth.y - neck.y);
    let l = dx.hypot(dy).max(1e-3);
    let (dx, dy) = (dx / l, dy / l);
    let (ux, uy) = if dx * neck.dir.1 < 0.0 || dy.abs() < 0.9 { if dx >= 0.0 { (dy, -dx) } else { (-dy, dx) } } else { (-dx.signum() * dy.abs(), -dx.abs()) };
    let q = around(mouth.x, mouth.y);
    let (bright, lit) = (0.35 + 0.75 * mean(glow, &q), mean(sun, &q));
    let skin = lerp(pigment(f.hue), b.tone, 0.25);
    let long = w.feeler * b.s * (3.0 + 7.0 * b.t.reach);
    if w.feeler > 0.15 {
        for far in [true, false] {
            let lift = if far { 1.15 } else { 0.75 } + 0.12 * (w.walked * 0.4 / b.s + far as u8 as f32 * 2.0).sin();
            let steps = (long * v.z * 0.7) as usize + 2;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let (a, h) = (t * long, long * (lift * t - (0.95 - 0.5 * b.t.stiff) * t * t));
                let at = (mouth.x + dx * (0.4 * mouth.r + a) + ux * (0.5 * mouth.r + h), mouth.y + dy * (0.4 * mouth.r + a) + uy * (0.5 * mouth.r + h));
                let r = (b.s * (0.20 - 0.13 * t) + if t > 0.93 { 0.10 * b.s * f.tuft } else { 0.0 }).max(0.16);
                let c = shine(g, mul(lerp(skin, [240., 206., 176.], 0.35 * t), if far { 0.55 } else { 1.0 }), bright, 0.5 * lit);
                stamp(v, hard, o, at, r, |_, _, _| c);
            }
        }
    }
    if b.jaw > 0.12 {
        let long = b.s * (0.5 + 2.6 * b.jaw);
        let horn = lerp(lerp(skin, [236., 226., 198.], 0.7), [70., 40., 36.], 0.25);
        for turn in [1.0f32, -1.0] { for k in 0..=(long * v.z) as usize {
            let t = k as f32 / (long * v.z);
            let open = turn * (0.34 * mouth.r + 0.75 * long * t * (1.0 - t) * 2.0);
            let at = (mouth.x + dx * (0.5 * mouth.r + long * t) + ux * open, mouth.y + dy * (0.5 * mouth.r + long * t) + uy * open);
            let c = shine(g, mul(horn, if turn < 0.0 { 0.7 } else { 1.0 } * (1.0 - 0.35 * t)), bright, 0.8 * lit);
            stamp(v, hard, o, at, (b.s * (0.12 + 0.30 * b.jaw) * (1.0 - 0.85 * t)).max(0.16), |_, _, _| c);
        } }
    }
    if b.guard > 0.12 { for pair in w.trunk.windows(2).skip(1) {
        let (a, z) = (&b.n[pair[0] as usize], &b.n[pair[1] as usize]);
        let (tx, ty) = (z.x - a.x, z.y - a.y);
        let l = tx.hypot(ty).max(1e-3);
        let (sx, sy) = if tx >= 0.0 { (ty / l, -tx / l) } else { (-ty / l, tx / l) };
        let long = (0.5 + 2.4 * b.guard) * (0.5 * a.r + 0.5 * b.s);
        for t0 in [0.0f32, 0.5] { for k in 0..=(long * v.z) as usize {
            let t = k as f32 / (long * v.z);
            let r = a.r + (z.r - a.r) * t0;
            let at = (a.x + tx * t0 + sx * (0.8 * r + long * t) + tx / l * long * 0.4 * t * t, a.y + ty * t0 + sy * (0.8 * r + long * t) + ty / l * long * 0.4 * t * t);
            let c = shine(g, lerp(mul(skin, 0.6), [232., 220., 190.], t), bright, 0.7 * lit);
            stamp(v, hard, o, at, (b.s * 0.24 * (1.0 - 0.8 * t)).max(0.16), |_, _, _| c);
        } }
    } }
    let area = w.eye * b.s.powf(0.8);
    if w.eye < 0.10 { return; }
    let many = 1 + ((1.0 - f.blade) * 3.6) as usize;
    let r = (0.95 * area / (many as f32).sqrt()).min(0.75 * mouth.r.max(neck.r)).max(0.22);
    let iris = lerp(pigment((f.hue + 0.45).fract()), [250., 214., 120.], 0.35);
    for k in 0..many {
        let back = 0.25 + k as f32 * 1.7 * r / l;
        let host = mouth.r + (neck.r - mouth.r) * back.min(1.0);
        let at = (mouth.x - dx * l * back + ux * 0.62 * host, mouth.y - dy * l * back + uy * 0.62 * host);
        let (opens, sags) = (0.24 + 0.36 * f.tip, 0.35 * (f.lift - 0.5));
        let odd = (f.hue * 1e4) as u64 ^ (k as u64) << 8;
        stamp(v, hard, o, at, r * 1.55, |x, y, under| {
            let (a, h) = (x * dx + y * dy, x * ux + y * uy);
            let gap = opens * (1.0 - (a / 0.72).sq()) * (0.8 + 0.4 * noise(odd, a * 3.0 + 7.0, 1.0));
            let (top, low) = (gap + sags * a, -0.65 * gap + sags * a);
            if h < top && h > low {
                let (px, py) = (a - 0.10, h - 0.05);
                let pupil = if f.cut > 0.5 { (px * 3.4).hypot(py * 0.9) } else { (px * 0.9).hypot(py * 2.6) };
                let ring = px.hypot(py) / 0.40;
                let under_lid = ((top - h) / (0.5 * opens)).clamp(0.25, 1.0);
                let flecks = 0.65 + 0.6 * noise(odd ^ 5, py.atan2(px) * 4.0 + 20.0, ring * 1.5);
                let c = if pupil < 0.20 { [12., 9., 14.] } else if ring < 1.0 { mul(iris, flecks * (1.1 - 0.5 * ring)) } else { lerp(mul(skin, 0.40), [150., 70., 66.], 0.35) };
                let wet = ((h - low) / (top - low).max(0.01) - 0.78).abs() < 0.07 && a > -0.30 && a < 0.12;
                return if wet { lerp(c, [236., 240., 246.], 0.55 * bright.min(1.0)) } else { mul(c, under_lid * (0.35 + 0.8 * bright)) };
            }
            let past = if h >= top { h - top } else { low - h };
            let out = a.hypot(1.15 * h);
            if out > 1.0 { return under; }
            let folds = 0.78 + 0.26 * (past * 21.0 + 2.0 * noise(odd ^ 9, a * 4.0 + 8.0, 3.0)).cos();
            let lid = mul(lerp(skin, [168., 84., 78.], 0.30 * (1.0 - 4.0 * past).max(0.0)), folds * bright * if h >= top { 1.0 } else { 0.72 });
            lerp(lid, under, out.sq().sq())
        });
    }
}

fn hand_of(n: &Node) -> f32 { if n.rest().mirrored { -1.0 } else { 1.0 } }

fn drawn_thickness(r: f32, s: f32) -> f32 { (r * 1.12 - 0.22 * s.min(1.0)).max(0.30 * s.min(1.0)).max(0.12) }

#[derive(Clone, Copy)]
struct Place { x: f32, y: f32, way: (f32, f32), long: f32, side: f32, below: f32, thick: f32 }

impl Place {
    fn along(&self) -> f32 { (self.x * self.way.0 + self.y * self.way.1) / self.long }

    fn at_rest(self, n: &Node, m: &Node, s: f32, (ox, oy): (f32, f32)) -> Place {
        let (a, b) = (n.rest(), m.rest());
        let stands = |n: &Node| (n.x, n.y, n.r);
        if !a.mirrored && (a.x, a.y, a.r) == stands(n) && (b.x, b.y, b.r) == stands(m) { return self; }
        let way = (b.x - a.x, b.y - a.y);
        let long = way.0.hypot(way.1).max(1e-3);
        let swollen = drawn_thickness(a.r + (b.r - a.r) * s, n.s) / drawn_thickness(n.r + (m.r - n.r) * s, n.s);
        let past_the_end = (ox * self.way.0 + oy * self.way.1) / self.long * swollen;
        let side = self.side * swollen * hand_of(n);
        let off = ((way.0 * past_the_end - way.1 * side) / long, (way.1 * past_the_end + way.0 * side) / long);
        Place { x: a.x + way.0 * s + off.0, y: a.y + way.1 * s + off.1, way, long, side, below: off.1, thick: self.thick * swollen }
    }
}

fn tissue(v: &View, g: &Ground, b: &Body, bi: usize, glow: &[f32], sun: &[f32], hard: &[bool], o: &mut [C]) {
    let s = v.z;
    let peak = b.n.iter().filter(|n| n.alive).map(|n| n.flux).fold(1e-6, f32::max);
    let soft = (1.0 - ((b.t.stiff - 0.25) / 0.15).clamp(0.0, 1.0)).max(b.walk.is_some() as u8 as f32);
    let t = b.t;
    let mut top: std::collections::HashMap<usize, (f32, C)> = Default::default();
    let curved = crate::organ::fine(b, if v.w == PW { 2 } else { 4 });
    let (whole, b) = (b, &curved);
    let walks = b.walk.is_some();
    if walks && !v.open { shoots(v, g, whole, glow, sun, hard, o); }
    let wood_base = lerp(lerp([84., 72., 64.], [124., 102., 82.], t.stiff), [134., 136., 118.], t.hoard * t.hoard * 0.8);
    let wood_base = lerp(wood_base, [138., 98., 122.], (t.taste - 0.55).max(0.0) * 1.8);
    let wood_base = lerp(lerp(wood_base, pigment(t.form.hue), 0.22), b.tone, 0.38);
    let rough = 0.5 * (1.0 - 0.75 * t.hoard);
    let skin_base = lerp(lerp([176., 88., 84.], [214., 164., 120.], t.reach), [116., 146., 84.], (0.6 - t.taste).max(0.0) * 1.6);
    let skin_base = lerp(lerp(skin_base, pigment(t.form.hue), 0.55), b.tone, 0.15);
    for (ni, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive) {
        let bark = lerp(wood_base, [150., 116., 84.], if n.air { 0.0 } else { 0.85 });
        let f_flux = (n.flux / peak).sqrt();
        for &c in n.link.iter().filter(|c| **c as usize > ni) {
            let m = &b.n[c as usize];
            let (dx, dy) = (m.x - n.x, m.y - n.y);
            let len = dx.hypot(dy).max(1e-3);
            let inv_len2 = 1.0 / (len * len);
            let r0 = n.r.max(m.r) * if walks { 3.0 } else { 1.5 } + 1.0;
            let (y0, y1) = (((n.y.min(m.y) - r0 - v.y) * s).max(1.0) as usize, ((n.y.max(m.y) + r0 - v.y) * s).min(v.h as f32 - 2.0) as usize);
            let (x0, x1) = (((n.x.min(m.x) - r0 - v.x) * s).max(1.0) as usize, ((n.x.max(m.x) + r0 - v.x) * s).min(v.w as f32 - 2.0) as usize);
            for py in y0..=y1 { for px in x0..=x1 {
                let (x, y) = (v.x + (px as f32 + 0.5) / s, v.y + (py as f32 + 0.5) / s);
                let (qx, qy) = (x - n.x, y - n.y);
                let u = ((qx * dx + qy * dy) * inv_len2).clamp(0.0, 1.0);
                let (ox, oy) = (qx - dx * u, qy - dy * u);
                // Growth starts every node at half a cell; the last twig is drawn finer than that.
                let rr0 = drawn_thickness(n.r + (m.r - n.r) * u, n.s);
                // Stems thicken at a joint; limbs that swing were already drawn in there by growth.
                let at_joint = n.inner.flex + (m.inner.flex - n.inner.flex) * u;
                let rr0 = if n.air { rr0 * (1.0 + 0.40 * at_joint * t.stiff) } else { rr0 };
                let d2 = ox * ox + oy * oy;
                if !walks && d2 >= rr0 * rr0 * 1.0001 { continue; }
                let d = ox.hypot(oy);
                let rr = if walks { rr0 * outline(b, n, m, u, (ox, oy, d)) } else { rr0 };
                let p = py * v.w + px;
                // Rock holds its shape: tissue in a crack shows no wider than the crack.
                if d >= rr || (hard[p] && d > 0.7) { continue; }
                let i = at(x as usize, y as usize);
                // Roots pass in and out of the cut: grains lie over the thin ones.
                if v.w == PW && g.cell[i] == Cell::Loose && t.stiff > 0.3 && noise(g.seed ^ 91, x / 1.3, y / 1.1) > 0.50 + 0.22 * rr { continue; }
                let e = d / rr;
                let far = n.far || m.far;
                let order = e + far as u8 as f32 * 2.0 + if n.limb && m.limb { 0.0 } else { 1.0 };
                if top.get(&p).is_some_and(|o| o.0 <= order) { continue; }
                let q = around(x, y);
                let (l, lit) = (mean(glow, &q), mean(sun, &q));
                let side = (ox * -dy + oy * dx) / len;
                let turn = (ox / rr) * SUN[0] + (oy / rr) * SUN[1] + (1.0 - e * e).max(0.0).sqrt() * SUN[2];
                // Strands run the way the tissue carries.
                let own = Place { x, y, way: (dx, dy), long: len, side, below: oy, thick: rr }.at_rest(n, m, u, (ox, oy));
                let strand = 0.6 * noise(bi as u64 ^ 0x5A, own.side * 2.6 + 40.0, own.along() * 0.22) + 0.4 * fbm(bi as u64 ^ 0x5B, own.x / 1.1, own.y / 1.1);
                let f = f_flux;
                // Soft tissue is thin enough to see the store and the main carrying line inside it.
                let marks = walks;
                let skin = if marks { hide(b, skin_base, (n.way + (m.way - n.way) * u) / b.s, own.side / own.thick, own.below / own.thick, n.limb) } else { skin_base };
                let fat = if marks { 0.4 } else { 1.0 } * (n.fat * n.s.sq() / (rr * rr)).min(1.0) * (0.85 - e).max(0.0) * 1.3;
                let flesh = lerp(lerp(skin, [250., 214., 140.], fat), [120., 44., 52.], (0.28 - e).max(0.0) * f * 2.6);
                let c = lerp(mul(bark, 0.97 - 0.5 * rough + rough * strand), flesh, soft);
                let c = mul(c, 1.0 - 0.45 * at_joint.sq().sq());
                let c = if n.air { c } else { lerp(c, [70., 56., 46.], 0.35) };
                let round = 0.55 + 0.45 * (oy / rr * -0.8 + 0.2 + (1.0 - e * e).max(0.0).sqrt() * 0.5);
                let c = shine(g, c, (if n.air { 0.26 } else { 0.66 } + 0.78 * l) * round.max(0.25) + soft * 0.12, if n.air { lit * turn.max(0.0) * 1.15 } else { 0.18 * turn.max(0.0) });
                let c = if v.open { section(b, n, m, u, own.side / own.thick, rr, (n.way + (m.way - n.way) * u, own.x, own.y), (skin, f)) } else { c };
                let c = if far && !v.open { mul(c, 0.52) } else { c };
                top.insert(p, (order, c));
            } }
        }
    }
    for (p, (_, c)) in top { o[p] = c; }
    if !v.open { senses(v, g, whole, glow, sun, hard, o); }
    let clear = if b.walk.is_some() { (1.0 - t.stiff / 0.36).max(0.0) } else { soft };
    organs(v, whole, glow, clear, hard, o);
}

/// The surface a node opened to take things in, drawn as long as the surface is large.
fn fringe(v: &View, g: &Ground, b: &Body, bi: usize, glow: &[f32], sun: &[f32], hard: &[bool], o: &mut [C], behind: bool) {
    let (s, seed) = (v.z, g.seed);
    for (ni, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.fringe > 0.06) {
        let h = |k: i64| hash(seed ^ 0xF1 ^ bi as u64, ni as i64, k);
        let q0 = around(n.x, n.y);
        let (l, lit) = (mean(glow, &q0), mean(sun, &q0));
        let leaf = n.air && b.t.taste < 0.62 && n.light > n.dead && n.light > 0.004;
        let (f, dry) = (b.t.form, thirst(b));
        let grew = n.rest();
        let wet = g.cell[at((grew.x as usize).min(W - 1), (grew.y as usize).min(H - 1))] == Cell::Water;
        let floats = if leaf { crate::blade::floats(g, n, wet) } else { 0.0 };
        let light_it_grew_in = mean(glow, &around(grew.x, grew.y));
        // Glassy ground and thirst arm a limb.
        let armed = !leaf && n.air && b.t.stiff >= 0.3 && n.r / n.s < 4.0 && f.cut * (0.4 + dry) * (0.6 + 1.5 * b.mix[0]) > 0.45;
        let armed = armed || (!leaf && n.air && b.walk.is_none() && b.guard > 0.2);
        if !armed && ((leaf && !crate::stand::bears_blades(b, n)) || (!leaf && b.t.stiff >= 0.3 && (n.air || n.r / n.s > 1.0))) { continue; }
        let tuft = f.tuft > 0.6;
        // One wide surface or many small ones take the same light; thirst shrinks all of them.
        let big = crate::blade::breadth(b);
        let ls = crate::blade::growth_of_its_twig(n);
        let count = if leaf { crate::blade::borne_by(b, n, wet) } else if armed { 2 } else if b.t.stiff < 0.3 { 1 + (n.fringe * 2.0) as i64 } else { (h(7) < 0.45) as i64 };
        for k in (behind as i64..count).step_by(2) {
            let sgn = if (k / 2) % 2 == 0 { 1.0 } else { -1.0 };
            let turn = sgn * (0.2 + if leaf { 2.1 * (0.35 + 0.65 * f.spread) } else { 1.25 } * h(k)) + if leaf { 0.0 } else { sgn * 0.6 };
            let (dx, dy) = (n.dir.0 * turn.cos() - n.dir.1 * turn.sin(), n.dir.0 * turn.sin() + n.dir.1 * turn.cos());
            // Water carries a blade up; in air a wide one hangs from its own weight.
            let (dx, dy) = if leaf { crate::blade::hangs((dx, dy), 0.35 * big * (0.7 - f.lift), floats) } else { (dx, dy) };
            // A blade in dim light is broad and long, one in full light small and thick.
            let blade = crate::blade::Blade::on(b, n, light_it_grew_in, wet, h(k + 20));
            let long = if leaf { blade.long_cells } else if armed { n.r + 0.9 + (2.2 * f.cut + 2.0 * b.guard) * h(k + 20) } else { n.r + (0.7 + 2.0 * n.fringe) * h(k + 20) };
            let long = if leaf { long } else if armed { n.r + (long - n.r) * ls } else { n.r + (long - n.r) * n.s.min(1.6) };
            let wide = 0.2 * n.s.min(1.3);
            // Blades hang on short stalks all round the twig, so a crown fills instead of beading along it.
            let out = if leaf && !tuft { 3.4 * n.s * h(k + 80) / big.max(1.0) } else { 0.0 };
            let (bx, by) = (n.x - n.dir.0 * 2.0 * n.s * h(k + 40) + dx * out, n.y - n.dir.1 * 2.0 * n.s * h(k + 40) + dy * out);
            let sag = if leaf { 0.05 * long } else { 0.0 };
            let q = long + 1.0;
            for py in (((by - q - v.y) * s).max(0.0) as usize)..=(((by + q - v.y) * s).max(0.0) as usize).min(v.h - 1) { for px in (((bx - q - v.x) * s).max(0.0) as usize)..=(((bx + q - v.x) * s).max(0.0) as usize).min(v.w - 1) {
                let (x, y) = (v.x + (px as f32 + 0.5) / s - bx, v.y + (py as f32 + 0.5) / s - by);
                let t = (x * dx + y * dy) / long;
                if !(0.0..=1.0).contains(&t) { continue; }
                let side = -x * dy + y * dx - sag * t * t * 4.0 * dx;
                let w = if leaf {
                    blade.half_wide_at(t)
                } else if armed { 0.26 * (1.0 - t) + 0.06 } else { wide };
                let p = py * v.w + px;
                if side.abs() > w.max(0.17 * n.s.min(1.0)) || hard[p] { continue; }
                o[p] = if leaf {
                    let c = crate::miniature::leaf_ink(g, &crate::blade::Leafage::of(b), t, blade.has_its_vein_at(side), h(k + 60));
                    // Each blade faces its own way; one held against the sun lets some through.
                    let face = 0.35 + 0.65 * h(k + 90) + if side * dx < 0.0 { 0.12 } else { -0.12 };
                    let back = if behind { 0.55 } else { 1.0 };
                    shine(g, c, (0.20 + 0.75 * l) * back, 1.05 * lit * face * back)
                } else if armed { shine(g, lerp(b.tone, [220., 212., 194.], 0.6), 0.3 + 0.6 * l, 0.8 * lit) } else if b.t.stiff < 0.3 { lerp(o[p], shine(g, [206., 142., 116.], 0.4 + 0.6 * l, 0.4 * lit), 0.55) } else { lerp(o[p], [128., 108., 86.], 0.30) };
            } }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn open_places_show_no_wall_and_the_edges_of_hollows_stay(seed: u64, inside: Cell) {
        let g = crate::tests::plain_ground(seed);
        let (mut at_the_edge_of_a_hollow, mut raggedness_alone_would_paint) = (0, 0);
        for i in (0..N).filter(|i| g.cell[*i] == inside) {
            let (x, y) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
            let near = around(x, y);
            let (open, shows) = (mean(&g.shut, &near) < WHOLLY_OPEN, wall_shows_behind(g, &near, x, y));
            assert!(!(open && shows), "a wall hangs in the open at {x}, {y}");
            assert!(open || shows == shut_in(g, &near, x, y), "a hollow's edge moved at {x}, {y}");
            raggedness_alone_would_paint += usize::from(open && shut_in(g, &near, x, y));
            at_the_edge_of_a_hollow += usize::from(!open && shows && mean(&g.shut, &near) < WHOLLY_SHUT_IN);
        }
        assert!(at_the_edge_of_a_hollow > 0, "world {seed} holds no hollow to look at");
        assert!(raggedness_alone_would_paint > 0, "world {seed} no longer tries the rule");
    }

    #[test]
    fn no_wall_hangs_in_wholly_open_air_and_the_edges_of_hollows_stay_as_they_were() { open_places_show_no_wall_and_the_edges_of_hollows_stay(7, Cell::Air); }

    #[test]
    fn no_wall_hangs_in_wholly_open_water_and_the_edges_of_drowned_hollows_stay_as_they_were() { open_places_show_no_wall_and_the_edges_of_hollows_stay(8, Cell::Water); }

    struct Order { plants: Vec<usize>, fish: Vec<usize>, silt: usize, bodies: Vec<usize> }

    fn order_in_a_wide_sea(look: impl Fn(&crate::sea::Sea, &crate::shoal::Shoals, Order)) {
        use crate::sea_look::Stands;
        const BODIES: usize = 12;
        let (g, sea, life) = crate::shoal::tests::a_world_with_a_wide_sea();
        let shoals = crate::shoal::Shoals::settle(g, sea, life, 1.0, false, |_| vec![]);
        let (wind, leans) = (crate::wind::Wind::of(g, 0.0), crate::sea::Leans::default());
        let under = crate::sea_look::Under { sea, shoals: &shoals, moment: crate::sea::Sway { wind: &wind, touch: &wind.touch, leans: &leans, sec: 0.0 } };
        let mut order = Order { plants: vec![usize::MAX; sea.holders.len()], fish: vec![usize::MAX; shoals.each.len()], silt: usize::MAX, bodies: vec![] };
        for (turn, what) in from_far_to_near(g, &(0..BODIES).collect::<Vec<_>>(), &under).into_iter().enumerate() { match what {
            Drawn::InTheSea(Stands::Plant(n)) => order.plants[n] = turn,
            Drawn::InTheSea(Stands::Fish(n)) => order.fish[n] = turn,
            Drawn::InTheSea(Stands::Silt) => order.silt = turn,
            Drawn::Body(bi) => order.bodies.push(bi),
        } }
        assert!(order.plants.iter().chain(&order.fish).chain([&order.silt]).all(|turn| *turn != usize::MAX), "something is never drawn");
        assert_eq!(order.bodies, (0..BODIES).collect::<Vec<_>>(), "large bodies cover each other as they do on land");
        look(sea, &shoals, order);
    }

    #[test]
    fn most_fish_swim_with_plants_behind_them_and_plants_in_front() {
        order_in_a_wide_sea(|sea, shoals, order| {
            let free: Vec<usize> = (0..order.fish.len()).filter(|n| !shoals.in_rock(sea, &shoals.each[*n])).collect();
            let in_the_open: Vec<usize> = sea.holders.iter().zip(&order.plants).filter(|(h, _)| h.host.is_none() && !h.in_rock).map(|(_, turn)| *turn).collect();
            let between = free.iter().filter(|n| in_the_open.iter().any(|p| *p < order.fish[**n]) && in_the_open.iter().any(|p| *p > order.fish[**n])).count();
            assert!(between * 10 > free.len() * 9, "{between} of {} fish", free.len());
            for a in &free { for b in &free { assert!(shoals.each[*a].luck <= shoals.each[*b].luck || order.fish[*a] < order.fish[*b], "a hazier fish is drawn over a clearer one"); } }
        });
    }

    #[test]
    fn plants_stand_from_the_haze_to_the_eye_and_carry_what_grows_on_them() {
        order_in_a_wide_sea(|sea, _, order| {
            for (n, h) in sea.holders.iter().enumerate() {
                if let Some((host, _)) = h.host { assert!(order.plants[n] > order.plants[host as usize], "what grows on a plant is hidden behind it"); continue; }
                if !h.in_rock { assert_eq!(order.plants[n] > order.silt, h.near_the_eye, "silt lies between the back plants and the near ones"); }
            }
            let last_in_the_open = sea.holders.iter().zip(&order.plants).filter(|(h, _)| h.host.is_none() && !h.in_rock).map(|(_, turn)| *turn).max();
            assert!(sea.holders.iter().zip(&order.plants).filter(|(h, _)| h.host.is_none() && h.in_rock).all(|(_, turn)| Some(*turn) > last_in_the_open), "a plant in rock is covered by one in the open");
        });
    }

    #[test]
    fn light_in_a_trunk_stays_behind_what_covers_the_trunk() {
        let mut lit = [[200u8; 3]; 3];
        keep_light_behind_what_covers_it(&mut lit, &[[100; 3]; 3], &[0.0, 0.5, 1.0]);
        assert_eq!(lit, [[200; 3], [150; 3], [100; 3]]);
    }

    #[test]
    fn what_stands_behind_runs_on_to_every_edge() {
        for (off, end) in [(7.0, W), (3.0, W), (-21.0, W), (-3.0, H), (11.0, H)] {
            let shown: Vec<f32> = (4..4 * end - 12).map(|k| aside(0.25 * k as f32, off, end).clamp(1.0, end as f32 - 2.01)).collect();
            assert!(shown.windows(2).all(|two| two[1] - two[0] > 0.1), "{off} cells aside, {end} cells long");
        }
    }

    #[test]
    fn crystal_and_ice_leave_no_copy_of_themselves_on_the_wall_behind() {
        let crystal = |g: &Ground, i: usize| g.solid(i) && matches!(g.matter(i).made, Made::Crystal | Made::Frozen);
        let g = (1..40).map(crate::tests::plain_ground).find(|g| (0..N).filter(|i| crystal(g, *i) && g.under[*i - 9]).count() > 400).expect("a cave with crystals or ice");
        let copies = |look: &dyn Fn(f32, f32) -> (f32, f32)| (0..N).filter(|i| g.open(*i)).filter(|i| { let (x, y) = look((i % W) as f32 + 0.5, (i / W) as f32 + 0.5); crystal(g, at((x as usize).min(W - 1), (y as usize).min(H - 1))) }).count();
        assert!(copies(&|x, y| (aside(x, 7.0, W), aside(y, -3.0, H))) > 100);
        assert_eq!(copies(&|x, y| seen_aside(g, (x, y), (7.0, -3.0))), 0);
    }

    const PART_OF_A_CELL_AND_SEVERAL_CELLS: [(f32, f32); 2] = [(0.25, 0.25), (7.0, -5.0)];
    const EYE: usize = 200;

    fn carried(b: &Body, by: (f32, f32)) -> Body { posed(b, |(x, y)| (x + by.0, y + by.1), |d| d) }

    fn turned_over_about(b: &Body, x0: f32) -> Body { posed(b, |(x, y)| (2.0 * x0 - x, y), |(x, y)| (-x, y)) }

    fn upside_down_about(b: &Body, (x0, y0): (f32, f32)) -> Body { posed(b, |(x, y)| (2.0 * x0 - x, 2.0 * y0 - y), |(x, y)| (-x, -y)) }

    fn posed(b: &Body, place: impl Fn((f32, f32)) -> (f32, f32), way: impl Fn((f32, f32)) -> (f32, f32)) -> Body {
        let mut now = b.clone();
        for n in &mut now.n { ((n.x, n.y), n.dir, n.up) = (place((n.x, n.y)), way(n.dir), way(n.up)); }
        now.keep_the_rest_of(b);
        now
    }

    fn eye_on((x, y): (f32, f32), open: bool) -> View { let half = 0.5 * EYE as f32 / S as f32; View { x: x - half, y: y - half, z: S as f32, w: EYE, h: EYE, open } }

    fn worlds() -> impl Iterator<Item = &'static crate::flow::tests::Joined> { [3, 5, 2, 1].into_iter().map(crate::flow::tests::world) }

    fn far_from_the_edges(b: &Body) -> bool { b.n.iter().filter(|n| n.alive).all(|n| n.x > 60.0 && n.x < W as f32 - 60.0 && n.y > 60.0 && n.y < H as f32 - 60.0) }

    fn plant() -> (&'static Ground, &'static Body) {
        worlds().flat_map(|w| w.1.bodies.iter().map(move |b| (&w.0, b)))
            .filter(|(_, b)| b.alive && b.walk.is_none() && b.t.stiff > 0.5 && far_from_the_edges(b))
            .max_by_key(|(_, b)| b.n.iter().filter(|n| crate::stand::bears_blades(b, n)).count()).expect("a stiff plant with leaves")
    }

    fn walker() -> (&'static Ground, &'static Life, usize) {
        worlds().flat_map(|w| w.1.bodies.iter().enumerate().map(move |(i, b)| (&w.0, &w.1, i, b)))
            .filter(|(_, _, _, b)| b.alive && b.walk.is_some() && far_from_the_edges(b))
            .max_by(|a, b| a.3.s.total_cmp(&b.3.s)).map(|(g, life, i, _)| (g, life, i)).expect("a walker")
    }

    fn fed_at_its_hub(b: &Body) -> Body { let mut b = b.clone(); b.n[b.hub as usize].dead = 1.0; b }

    fn middle(b: &Body) -> (f32, f32) { let h = b.n.iter().filter(|n| n.alive && n.air).max_by(|a, b| a.fringe.total_cmp(&b.fringe)).expect("a part in the open"); (h.x.round(), h.y.round()) }

    fn all_one(v: f32) -> Vec<f32> { vec![v; N] }

    fn drawn(v: &View, g: &Ground, b: &Body) -> Vec<C> {
        let mut o = vec![[0.0f32; 3]; v.w * v.h];
        tissue(v, g, b, 7, &all_one(0.8), &all_one(0.5), &vec![false; v.w * v.h], &mut o);
        o
    }

    fn leaves_cover(v: &View, g: &Ground, b: &Body, glow: &[f32]) -> Vec<C> {
        let mut o = vec![[0.0f32; 3]; v.w * v.h];
        for behind in [true, false] { fringe(v, g, b, 7, glow, &all_one(0.5), &vec![false; v.w * v.h], &mut o, behind); }
        o.iter().map(|c| if *c == [0.0; 3] { [0.0; 3] } else { [255.0; 3] }).collect()
    }

    fn share_that_changed(was: &[C], is: impl Iterator<Item = C>) -> f32 {
        const LEAST_SEEN: f32 = 4.0;
        let (mut painted, mut changed) = (0, 0);
        for (a, b) in was.iter().zip(is) {
            painted += (*a != [0.0; 3] || b != [0.0; 3]) as u32;
            changed += a.iter().zip(&b).any(|(p, q)| (p - q).abs() > LEAST_SEEN) as u32;
        }
        assert!(painted > 200, "only {painted} dots to judge by");
        let share = changed as f32 / painted as f32;
        println!("{:.2}% of {painted} dots changed", 100.0 * share);
        share
    }

    const CHANGED_BY_ROUNDING: f32 = 0.015;

    #[test]
    fn a_body_that_stands_where_it_grew_is_drawn_as_it_was() {
        let (g, b) = plant();
        let v = eye_on(middle(b), false);
        assert!(drawn(&v, g, b) == drawn(&v, g, &carried(b, (0.0, 0.0))));
    }

    #[test]
    fn swaying_keeps_the_place_where_every_part_grew() {
        let (g, life, _, _) = crate::flow::tests::world(3);
        let blown = life.sway(g, 0.4);
        let mut moved = 0;
        for (was, is) in life.bodies.iter().zip(&blown.bodies).filter(|(b, _)| b.alive) { for (a, b) in was.n.iter().zip(&is.n) {
            let rest = b.rest();
            assert_eq!((rest.x, rest.y, rest.r), (a.x, a.y, a.r));
            moved += ((a.x, a.y) != (b.x, b.y)) as u32;
        } }
        assert!(moved > 100, "{moved}");
    }

    #[test]
    fn bark_goes_with_its_limb() {
        let (g, b) = plant();
        let v = eye_on(middle(b), false);
        let was = drawn(&v, g, b);
        for by in PART_OF_A_CELL_AND_SEVERAL_CELLS {
            let is = drawn(&View { x: v.x + by.0, y: v.y + by.1, ..v }, g, &carried(b, by));
            assert!(share_that_changed(&was, is.into_iter()) < CHANGED_BY_ROUNDING, "{by:?}");
        }
    }

    #[test]
    fn leaves_keep_their_size_when_they_sway_through_light_and_shade() {
        let (g, b) = plant();
        let v = eye_on(middle(b), false);
        let striped: Vec<f32> = (0..N).map(|i| (i % W % 2) as f32).collect();
        let was = leaves_cover(&v, g, b, &striped);
        for by in PART_OF_A_CELL_AND_SEVERAL_CELLS {
            let is = leaves_cover(&View { x: v.x + by.0, y: v.y + by.1, ..v }, g, &carried(b, by), &striped);
            assert!(share_that_changed(&was, is.into_iter()) < CHANGED_BY_ROUNDING, "{by:?}");
        }
    }

    #[test]
    fn leaves_keep_their_number_and_shape_from_the_air_or_water_they_grew_in() {
        const FROM_WET_TO_DRY_CELLS: [(f32, f32); 2] = [(0.5, 0.0), (7.0, -4.0)];
        let (g, b) = plant();
        let v = eye_on(middle(b), false);
        let mut g = g.clone();
        for i in 0..N { g.cell[i] = if (i % W + i / W) % 2 == 0 { Cell::Air } else { Cell::Water }; }
        let was = leaves_cover(&v, &g, b, &all_one(0.8));
        for by in FROM_WET_TO_DRY_CELLS {
            let is = leaves_cover(&View { x: v.x + by.0, y: v.y + by.1, ..v }, &g, &carried(b, by), &all_one(0.8));
            assert!(share_that_changed(&was, is.into_iter()) < CHANGED_BY_ROUNDING, "{by:?}");
        }
    }

    fn sea_below(g: &Ground, surface: usize) -> Ground { let mut g = g.clone(); for i in 0..N { g.cell[i] = if i / W < surface { Cell::Air } else { Cell::Water }; } g }

    #[test]
    fn leaves_hang_in_air_and_float_in_water_wherever_they_grew() {
        const SURFACE: usize = H / 2;
        let (g, b) = plant();
        let g = sea_below(g, SURFACE);
        let twig = &b.n[(0..b.n.len()).find(|i| crate::stand::bears_blades(b, &b.n[*i])).expect("a leafy twig")];
        let at_height = |up: f32| { let mut n = twig.clone(); n.y = SURFACE as f32 - up; n };
        for (grew, now, floats) in [(-20.0, 20.0, 0.0), (20.0, -20.0, 1.0), (-20.0, -9.0, 1.0), (20.0, 9.0, 0.0)] {
            let mut n = at_height(now);
            n.grew = Some(at_height(grew).rest());
            assert_eq!(crate::blade::floats(&g, &n, grew < 0.0), floats, "grew {grew} cells above the water, now {now}");
        }
    }

    #[test]
    fn a_leaf_that_passes_the_surface_turns_little_by_little() {
        const SURFACE: usize = H / 2;
        const STEP_CELLS: f32 = 0.25;
        const MOST_TURN_IN_A_STEP: f32 = 0.35;
        let (g, b) = plant();
        let g = sea_below(g, SURFACE);
        let twig = &b.n[(0..b.n.len()).find(|i| crate::stand::bears_blades(b, &b.n[*i])).expect("a leafy twig")];
        for grew in [-20.0, 20.0] { for way in [(1.0, 0.0), (0.3, 0.95), (-0.6, -0.8), (0.05, 0.99)] {
            let hang = |up: f32| {
                let mut n = twig.clone();
                n.y = SURFACE as f32 - grew;
                n.grew = Some(n.rest());
                n.y = SURFACE as f32 - up;
                crate::blade::hangs(way, 0.4, crate::blade::floats(&g, &n, grew < 0.0))
            };
            let ways: Vec<(f32, f32)> = (-40..=40).map(|k| hang(k as f32 * STEP_CELLS)).collect();
            let turns = ways.windows(2).map(|p| (p[0].0 * p[1].1 - p[0].1 * p[1].0).atan2(p[0].0 * p[1].0 + p[0].1 * p[1].1).abs());
            let most = turns.fold(0.0, f32::max);
            assert!(most > 0.0 && most < MOST_TURN_IN_A_STEP, "way {way:?}, grew {grew}: {most} radians in a quarter of a cell");
        } }
    }

    #[test]
    fn a_twig_swollen_by_the_beat_keeps_its_leaves() {
        let mut b = plant().1.clone();
        let twigs: Vec<usize> = (0..b.n.len()).filter(|i| crate::stand::bears_blades(&b, &b.n[*i])).collect();
        for i in &twigs { b.n[*i].r = 1.45 * b.n[*i].s; }
        let mut swollen = b.clone();
        for n in &mut swollen.n { n.r *= 1.1; }
        swollen.keep_the_rest_of(&b);
        assert!(!twigs.is_empty() && twigs.iter().all(|i| crate::stand::bears_blades(&swollen, &swollen.n[*i])));
    }

    #[test]
    fn rim_and_spots_go_with_their_cap() {
        let (g, b) = plant();
        let (mut g, mut b) = (g.clone(), b.clone());
        g.cell.fill(Cell::Air);
        b.t.taste = 0.8;
        (b.t.form.tip, b.t.form.cut, b.t.form.beat, b.t.form.lift, b.t.form.tuft) = (0.5, 0.3, 0.2, 0.6, 0.6);
        let seen = |b: &Body, by: (f32, f32)| {
            let mut o = vec![[0.0f32; 3]; PW * PH];
            caps(&g, &Life { bodies: vec![b.clone()], tick: 0, lay: Default::default(), wind: 0.0, shut: vec![] }, 0, &all_one(0.8), &all_one(0.5), &mut o);
            let (x, y) = middle(b);
            let (x0, y0) = (((x - 25.0 + by.0) * S as f32) as usize, ((y - 25.0 + by.1) * S as f32) as usize);
            (0..EYE * EYE).map(|p| o[(y0 + p / EYE) * PW + x0 + p % EYE]).collect::<Vec<C>>()
        };
        let was = seen(&b, (0.0, 0.0));
        for by in PART_OF_A_CELL_AND_SEVERAL_CELLS {
            let (now, (x, y)) = (carried(&b, by), middle(&b));
            let rounded = middle(&now);
            let is = seen(&now, (x + by.0 - rounded.0, y + by.1 - rounded.1));
            assert!(share_that_changed(&was, is.into_iter()) < CHANGED_BY_ROUNDING, "{by:?}");
        }
    }

    fn mirrored(o: &[C], wide: usize) -> impl Iterator<Item = C> + '_ { (0..o.len()).map(move |p| o[p / wide * wide + wide - 1 - p % wide]) }

    fn without_organs(b: &Body) -> Body { let mut b = b.clone(); for n in &mut b.n { n.inner.organ = [0.0; 4]; } b }

    #[test]
    fn marks_on_a_back_stay_on_the_back_when_a_walker_turns_round() {
        let (g, life, i) = walker();
        let b = without_organs(&life.bodies[i]);
        let at = middle(&b);
        let v = eye_on(at, true);
        let (was, is) = (drawn(&v, g, &b), drawn(&v, g, &turned_over_about(&b, at.0)));
        assert!(share_that_changed(&was, mirrored(&is, EYE)) < CHANGED_BY_ROUNDING);
    }

    #[test]
    fn a_pale_belly_rolls_over_with_its_walker() {
        let (g, life, i) = walker();
        let b = without_organs(&life.bodies[i]);
        let at = middle(&b);
        let v = eye_on(at, true);
        let (was, is) = (drawn(&v, g, &b), drawn(&v, g, &upside_down_about(&b, at)));
        assert!(share_that_changed(&was, is.into_iter().rev()) < CHANGED_BY_ROUNDING);
    }

    #[test]
    fn organs_turn_round_with_their_walker() {
        let (_, life, i) = walker();
        let mut b = life.bodies[i].clone();
        for n in &mut b.n { n.inner.organ = [0.0, 2.0, 0.0, 0.0]; }
        let at = middle(&b);
        let v = eye_on(at, true);
        let cover = |b: &Body| {
            let mut o = vec![[0.0f32; 3]; EYE * EYE];
            organs(&v, b, &all_one(0.8), 1.0, &vec![false; EYE * EYE], &mut o);
            o.iter().map(|c| if *c == [0.0; 3] { [0.0; 3] } else { [255.0; 3] }).collect::<Vec<C>>()
        };
        let (was, is) = (cover(&b), cover(&turned_over_about(&b, at.0)));
        assert!(share_that_changed(&was, mirrored(&is, EYE)) < CHANGED_BY_ROUNDING);
    }

    #[test]
    fn veins_turn_round_with_their_walker() {
        let (g, life, i) = walker();
        let mut g = g.clone();
        (g.net, g.small.foliage) = Default::default();
        let b = &fed_at_its_hub(&life.bodies[i]);
        let alone = |b: &Body| Life { bodies: vec![b.clone()], tick: 0, lay: Default::default(), wind: 0.0, shut: vec![] };
        let flow = crate::flow::Flow::of(&g, &alone(b), &[]);
        let runs = crate::flow::tests::runs_drawn_forwards_and_backwards(&flow, 0);
        assert!(runs.iter().all(|many| *many > 0), "{runs:?} runs drawn forwards and backwards");
        let at = middle(b);
        let seen = |b: &Body| {
            const PAPER: [u8; 3] = [120; 3];
            let mut px = vec![PAPER; W * OUT * H * OUT];
            crate::miniature::meals(&g, &flow, &alone(b), 0.3, &mut px);
            let (x0, y0) = (at.0 as usize * OUT - EYE / 2, at.1 as usize * OUT - EYE / 2);
            (0..EYE * EYE).map(|p| px[(y0 + p / EYE) * W * OUT + x0 + p % EYE]).map(|c| if c == PAPER { [0.0; 3] } else { c.map(f32::from) }).collect::<Vec<C>>()
        };
        let (was, is) = (seen(b), seen(&turned_over_about(b, at.0)));
        assert!(share_that_changed(&was, mirrored(&is, EYE)) < CHANGED_BY_ROUNDING);
    }
}
