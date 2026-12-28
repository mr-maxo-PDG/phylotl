#[inline]
pub fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[inline]
pub fn key_of_place((x, y): (f32, f32)) -> u64 { (x.to_bits() as u64) << 32 ^ y.to_bits() as u64 }

pub struct Rng(u64);
impl Rng {
    #[inline]
    pub fn new(s: u64) -> Self { Self(mix(s ^ 0x9E37_79B9_7F4A_7C15)) }
    #[inline]
    pub fn of_place(seed: u64, (x, y): (f32, f32)) -> Self { Self::new(mix(seed) ^ key_of_place((x, y))) }
    #[inline]
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        (mix(self.0) >> 40) as f32 / 16_777_216.0
    }
    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
}

#[inline]
pub fn hash(seed: u64, x: i64, y: i64) -> f32 {
    let h = mix(seed ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    (mix(h ^ (y as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)) >> 40) as f32 / 16_777_216.0
}

pub fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: i64, b: i64| hash(seed, xi as i64 + a, yi as i64 + b);
    let p = h(0, 0) + (h(1, 0) - h(0, 0)) * u;
    let q = h(0, 1) + (h(1, 1) - h(0, 1)) * u;
    p + (q - p) * v
}

pub fn fbm(seed: u64, x: f32, y: f32) -> f32 {
    0.55 * noise(seed, x, y) + 0.29 * noise(seed ^ 11, x * 2.1, y * 2.1) + 0.16 * noise(seed ^ 23, x * 4.3, y * 4.3)
}
