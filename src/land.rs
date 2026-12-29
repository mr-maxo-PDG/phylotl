//! What differs between worlds at birth. A cartridge would supply these; here each seed draws its own.
use crate::law::Rates;
use crate::rng::Rng;

macro_rules! land {
    ($($(#[$m:meta])* $n:ident),* $(,)?) => {
        /// Each 0..1, with 0.5 the plain middle.
        #[derive(Clone, Copy, Debug)]
        pub struct Land { $($(#[$m])* pub $n: f32),* }
        impl Land {
            pub fn born(seed: u64) -> Self { let mut r = Rng::new(seed ^ 0x1A4D); Land { $($n: r.unit()),* } }
            pub fn set(&mut self, key: &str, v: f32) -> bool { match key { $(stringify!($n) => { self.$n = v; true })* _ => false } }
            pub fn list(&self) -> Vec<(&'static str, f32)> { vec![$((stringify!($n), self.$n)),*] }
        }
    };
}

land! {
    /// Rain.
    wet,
    /// Gravity: light worlds hold steeper walls, wider roofs and taller stems.
    pull,
    /// Colour of the star, red to blue.
    star,
}

impl Land {
    pub fn soil_refill(&self) -> f32 { 0.6 + 0.8 * self.wet }

    pub fn gravity(&self) -> f32 { 0.5 + self.pull }

    /// The world's share in the rates everything else runs at.
    pub fn bend(&self, r: &mut Rates) {
        let p = self.gravity();
        r.stand /= p;
        r.load *= p;
        r.water_refill *= self.soil_refill();
    }

    pub fn sun(&self) -> [f32; 3] { three(self.star, [1.12, 0.62, 0.40], [1.02, 0.88, 0.58], [0.74, 0.86, 1.06]) }
    /// Air scatters what the star sends, so the sky leans the other way from the sun.
    pub fn air(&self) -> [f32; 3] { three(self.star, [1.04, 0.80, 0.74], [1.0, 1.0, 1.0], [0.86, 0.98, 1.16]) }
    /// Pigment takes the light the star is rich in and shows the rest: near black under red, green, then rust under blue.
    pub fn leaf(&self) -> [f32; 3] { three(self.star, [0.86, 0.52, 0.88], [1.0, 1.0, 1.0], [1.62, 0.82, 0.62]) }

}

fn three(t: f32, a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let (p, q, u) = if t < 0.5 { (a, b, t * 2.0) } else { (b, c, t * 2.0 - 1.0) };
    // Most worlds sit near the middle; only the ends are strange.
    let u = if t < 0.5 { 1.0 - (1.0 - u) * (1.0 - u) } else { u * u };
    [p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u, p[2] + (q[2] - p[2]) * u]
}
