use crate::ground::{Ground, H, W};
use crate::sheet::{Sheet, POINTS_PER_CELL, WIDE};

pub type Ink = [f32; 3];

pub const PIXELS_PER_CELL: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look { Glass }

impl Look {
    pub const ALL: [(&'static str, Look); 1] = [("glass", Look::Glass)];

    pub fn named(name: &str) -> Option<Self> { Self::ALL.iter().find(|(n, _)| *n == name).map(|(_, l)| *l) }

    pub fn paint(self, g: &Ground, sheet: &Sheet) -> Vec<[u8; 3]> {
        let inks = match self { Look::Glass => crate::glass::paint(g, sheet) };
        gathered(&inks)
    }
}

fn gathered(inks: &[Ink]) -> Vec<[u8; 3]> {
    const POINTS_PER_PIXEL: usize = POINTS_PER_CELL / PIXELS_PER_CELL;
    const LANES: usize = 8;
    let wide = W * PIXELS_PER_CELL;
    let high = H * PIXELS_PER_CELL;
    let mut out = vec![[0u8; 3]; wide * high];
    let rows = high.div_ceil(LANES);
    let inv = 1.0 / (POINTS_PER_PIXEL * POINTS_PER_PIXEL) as f32;
    std::thread::scope(|t| {
        for (lane, chunk) in out.chunks_mut(rows * wide).enumerate() {
            let y_base = lane * rows;
            t.spawn(move || {
                let n_rows = chunk.len() / wide;
                for ly in 0..n_rows {
                    let y = (y_base + ly) * POINTS_PER_PIXEL;
                    let dst = &mut chunk[ly * wide..(ly + 1) * wide];
                    for px in 0..wide {
                        let x = px * POINTS_PER_PIXEL;
                        let mut sum = [0.0f32; 3];
                        for dy in 0..POINTS_PER_PIXEL {
                            let row = (y + dy) * WIDE + x;
                            for dx in 0..POINTS_PER_PIXEL {
                                let ink = inks[row + dx];
                                sum[0] += ink[0];
                                sum[1] += ink[1];
                                sum[2] += ink[2];
                            }
                        }
                        dst[px] = sum.map(|v| (v * inv * 255.0 + 0.5).clamp(0.0, 255.0) as u8);
                    }
                }
            });
        }
    });
    out
}

pub fn in_cells(inks: &[Ink]) -> [Vec<f32>; 3] {
    const LANES: usize = 8;
    let mut c0 = vec![0.0f32; W * H];
    let mut c1 = vec![0.0f32; W * H];
    let mut c2 = vec![0.0f32; W * H];
    let one = 1.0 / (POINTS_PER_CELL * POINTS_PER_CELL) as f32;
    let rows = H.div_ceil(LANES);
    std::thread::scope(|t| {
        for (lane, ((r0, r1), r2)) in c0.chunks_mut(rows * W).zip(c1.chunks_mut(rows * W)).zip(c2.chunks_mut(rows * W)).enumerate() {
            let cy_base = lane * rows;
            t.spawn(move || {
                let n_rows = r0.len() / W;
                for ly in 0..n_rows {
                    let cy = cy_base + ly;
                    let py0 = cy * POINTS_PER_CELL;
                    let dst = ly * W;
                    for dy in 0..POINTS_PER_CELL {
                        let src = (py0 + dy) * WIDE;
                        for cx in 0..W {
                            let px0 = src + cx * POINTS_PER_CELL;
                            for dx in 0..POINTS_PER_CELL {
                                let ink = inks[px0 + dx];
                                r0[dst + cx] += one * ink[0];
                                r1[dst + cx] += one * ink[1];
                                r2[dst + cx] += one * ink[2];
                            }
                        }
                    }
                }
            });
        }
    });
    [c0, c1, c2]
}

pub fn spread(cells: &[Vec<f32>; 3], reach_cells: usize) -> [Vec<f32>; 3] {
    std::thread::scope(|t| {
        let a = t.spawn(|| crate::history::blur(&cells[0], W, H, reach_cells));
        let b = t.spawn(|| crate::history::blur(&cells[1], W, H, reach_cells));
        let c = crate::history::blur(&cells[2], W, H, reach_cells);
        [a.join().expect("blur r"), b.join().expect("blur g"), c]
    })
}

pub fn mixed(a: Ink, b: Ink, t: f32) -> Ink { let t = t.clamp(0.0, 1.0); [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t) }

pub fn times(a: Ink, m: f32) -> Ink { a.map(|v| v * m) }

pub fn hex(code: u32) -> Ink { [16, 8, 0].map(|s| (code >> s & 255) as f32 / 255.0) }

pub fn ramp(stops: &[u32], t: f32) -> Ink {
    let at = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let k = (at as usize).min(stops.len() - 2);
    mixed(hex(stops[k]), hex(stops[k + 1]), at - k as f32)
}

pub fn hsv(hue: f32, full: f32, bright: f32) -> Ink {
    [5.0, 3.0, 1.0].map(|n: f32| { let k = (n + hue.rem_euclid(1.0) * 6.0) % 6.0; bright - bright * full.clamp(0.0, 1.0) * k.min(4.0 - k).clamp(0.0, 1.0) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::GrownOnce;
    use crate::wind::ROUND_SECONDS;
    use crate::{Moment, Recipe, Scene, World};

    static BLOWN: GrownOnce<Scene> = GrownOnce::new();

    fn blown(seed: u64) -> &'static Scene {
        BLOWN.world(seed, || {
            let mut grown = World::grow(&Recipe::of_seed(seed));
            for _ in 0..8 { grown.step(); }
            grown.scene(&Moment { wind_round_seconds: ROUND_SECONDS, ..Moment::default() })
        })
    }

    #[test]
    fn a_look_draws_the_same_moment_the_same_way_twice() {
        for (name, look) in Look::ALL { assert!(blown(3).picture_in(look, 1.0).pixels == blown(3).picture_in(look, 1.0).pixels, "{name}"); }
    }

    #[test]
    fn a_look_moves_with_the_wind() {
        for (name, look) in Look::ALL { assert!(blown(3).picture_in(look, 0.0).pixels != blown(3).picture_in(look, 0.5 * ROUND_SECONDS).pixels, "{name}"); }
    }

    #[test]
    fn every_look_is_found_by_its_name() {
        for (name, look) in Look::ALL { assert_eq!(Look::named(name), Some(look)); }
        assert_eq!(Look::named("no such look"), None);
    }
}
