use crate::rng::Rng;
use std::f64::consts::{PI, TAU};

type V = [f64; 3];

const HOURS_ROUND_EARTH_AT_ONE_RADIUS: f64 = 1.4082;
const FIXED_STEPS_SO_BUILDS_AGREE: usize = 8;
const SUN_MASS_IN_EARTHS: f64 = 332_946.0;
const SUN_RADIUS_IN_EARTHS: f64 = 109.1;
const SUN_DISTANCE_IN_EARTH_RADII: f64 = 23_455.0;
const OUR_MOONS_TIDE: f64 = 0.0123 / (60.27 * 60.27 * 60.27);
const OUR_MOONS_WIDTH_RADIANS: f64 = 2.0 * 0.2727 / 60.27;
const SUNLIGHT_WATTS_PER_M2: f64 = 1361.0;
const SEA_REMEMBERS_HOURS: f64 = 840.0;
const DEEP_SEA_SHARE: f64 = 0.4;
const AIR_REMEMBERS_HOURS: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Path {
    pub far: f64,
    pub oval: f64,
    pub lean: f64,
    pub leans_toward: f64,
    pub nearest_at: f64,
    pub start_at: f64,
    pub hours: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Globe {
    pub mass: f64,
    pub radius: f64,
    pub round: Option<usize>,
    pub path: Path,
}

#[derive(Clone, Debug)]
pub struct Sky {
    pub globes: Vec<Globe>,
    pub shine_in_suns: f64,
    pub day_hours: f64,
    pub tilt_radians: f64,
    pub air: f64,
    spin_at_hour_0: f64,
}

#[derive(Clone, Debug)]
pub struct Now {
    pub sun: [f32; 3],
    pub sun_wide_radians: f32,
    pub beam: [f32; 3],
    pub eclipsed: f32,
    pub sunlight: f32,
    pub skylight: f32,
    pub moonlight: f32,
    pub heat_celsius: f32,
    pub day_mean_celsius: f32,
    pub daylight_hours: f32,
    pub tide: f32,
    pub season: f32,
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub globe: usize,
    pub dir: [f32; 3],
    pub wide_radians: f32,
    pub lit: f32,
    pub bright: f32,
}

fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn times(a: V, k: f64) -> V { a.map(|v| v * k) }
fn sum(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn unit(a: V) -> (V, f64) { let l = dot(a, a).sqrt(); (times(a, 1.0 / l), l) }
fn hours(far: f64, mass: f64) -> f64 { HOURS_ROUND_EARTH_AT_ONE_RADIUS * (far * far * far / mass).sqrt() }
fn even(a: f64, b: f64, u: f64) -> f64 { a * (b / a).powf(u) }

impl Path {
    pub fn at(&self, t: f64) -> V {
        let m = (self.start_at + TAU * (t / self.hours).fract()) % TAU;
        let mut e = m;
        for _ in 0..FIXED_STEPS_SO_BUILDS_AGREE { e -= (e - self.oval * e.sin() - m) / (1.0 - self.oval * e.cos()); }
        let (x, y) = (self.far * (e.cos() - self.oval), self.far * (1.0 - self.oval * self.oval).sqrt() * e.sin());
        let (s, c) = self.nearest_at.sin_cos();
        let (x, y) = (x * c - y * s, x * s + y * c);
        let (y, z) = (y * self.lean.cos(), y * self.lean.sin());
        let (s, c) = self.leans_toward.sin_cos();
        [x * c - y * s, x * s + y * c, z]
    }
}

fn radius(mass: f64) -> f64 {
    if mass < 0.1 { 1.15 * mass.powf(1.0 / 3.0) } else if mass < 2.0 { mass.powf(0.27) } else { (1.206 * (mass / 2.0).powf(0.55)).min(11.5) }
}

fn cover(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b { return 0.0; }
    if d <= (a - b).abs() { let s = (b / a).min(1.0); return s * s; }
    let p = ((d * d + a * a - b * b) / (2.0 * d * a)).clamp(-1.0, 1.0).acos();
    let q = ((d * d + b * b - a * a) / (2.0 * d * b)).clamp(-1.0, 1.0).acos();
    (a * a * (p - p.sin() * p.cos()) + b * b * (q - q.sin() * q.cos())) / (PI * a * a)
}

fn leaky_store(t: f64, keep: f64, flow: impl Fn(f64) -> f64) -> f64 {
    let (mut v, mut w) = (0.0, 0.0);
    for k in 0..80 {
        let ago = (k as f64 + 0.5) / 16.0;
        let f = (-ago).exp();
        v += f * flow(t - ago * keep);
        w += f;
    }
    v / w
}

impl Sky {
    pub fn born(seed: u64, star: f32, gravity: f32) -> Self {
        let mut r = Rng::new(seed ^ 0x5C1E);
        let mut u = || r.unit() as f64;
        let sun = 0.5 * 4.0f64.powf(star as f64);
        let shine = sun * sun * sun * sun;
        let mut globes = vec![Globe { mass: sun * SUN_MASS_IN_EARTHS, radius: SUN_RADIUS_IN_EARTHS * sun.powf(0.8), round: None, path: Path::default() }];

        let mass = (gravity as f64).powf(1.0 / 0.46);
        let own = radius(mass);
        let far = SUN_DISTANCE_IN_EARTH_RADII * (shine / (0.90 + 0.20 * u())).sqrt();
        let oval = { let v = u(); 0.25 * v * v };
        globes.push(Globe { mass, radius: own, round: Some(0), path: Path { far, oval, nearest_at: TAU * u(), start_at: TAU * u(), hours: hours(far, sun * SUN_MASS_IN_EARTHS), ..Default::default() } });

        let star_pulls_moons_off_past = 0.3 * far * (1.0 - oval) * (mass / (3.0 * sun * SUN_MASS_IN_EARTHS)).powf(1.0 / 3.0);
        let mut d = 6.0 * own;
        for _ in 0..(4.0 * u().powf(0.8)) as usize {
            d *= even(1.4, 5.0, u());
            if d > star_pulls_moons_off_past { break; }
            let strongest_that_would_not_drift_off = 12.0 * OUR_MOONS_TIDE * d * d * d * mass / (own * own * own * own);
            let m = (mass * even(1e-6, 0.05, u())).min(strongest_that_would_not_drift_off);
            globes.push(Globe { mass: m, radius: radius(m), round: Some(1), path: Path { far: d, oval: 0.08 * u(), lean: 0.25 * u() * u(), leans_toward: TAU * u(), nearest_at: TAU * u(), start_at: TAU * u(), hours: hours(d, mass + m) } });
        }

        let ice_forms_past = 2.7 * SUN_DISTANCE_IN_EARTH_RADII * shine.sqrt();
        for (outward, count) in [(false, 4.0 * u()), (true, 1.0 + 7.0 * u())] {
            let mut d = far;
            for _ in 0..count as usize {
                let step = even(1.55, 2.4, u());
                d = if outward { d * step } else { d / step };
                let m = if d > ice_forms_past { even(0.05, 600.0, u()) } else { even(0.03, 8.0, u()) };
                globes.push(Globe { mass: m, radius: radius(m), round: Some(0), path: Path { far: d, oval: 0.08 * u(), lean: 0.06 * u(), leans_toward: TAU * u(), nearest_at: TAU * u(), start_at: TAU * u(), hours: hours(d, sun * SUN_MASS_IN_EARTHS) } });
            }
        }
        let (day, tilt) = (even(9.0, 60.0, u()), (2.0 + 58.0 * u().powf(1.3)).to_radians());
        let air = even(0.4, 2.5, u()) * (gravity as f64).sqrt();
        Self::of(globes, shine, day, tilt, air)
    }

    pub fn of(globes: Vec<Globe>, shine: f64, day: f64, tilt: f64, air: f64) -> Self {
        let mut s = Self { globes, shine_in_suns: shine, day_hours: day, tilt_radians: tilt, air, spin_at_hour_0: 0.0 };
        s.spin_at_hour_0 = s.turn_until_noon(0.0);
        s
    }

    pub fn year_hours(&self) -> f64 { self.globes[1].path.hours }

    fn axes(&self) -> [V; 3] { let (s, c) = self.tilt_radians.sin_cos(); [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]] }

    fn sunward(&self, t: f64) -> (V, f64) { unit(times(self.globes[1].path.at(t), -1.0)) }

    fn spun(&self, t: f64) -> f64 { self.spin_at_hour_0 + TAU * ((t / self.day_hours).fract() + (t / self.year_hours()).fract()) }

    fn turn_until_noon(&self, t: f64) -> f64 {
        let (a, s) = (self.axes(), self.sunward(t).0);
        (dot(s, a[1]).atan2(dot(s, a[0])) - self.spun(t)).rem_euclid(TAU)
    }

    fn stand(&self, t: f64, lat: f64) -> [V; 3] {
        let a = self.axes();
        let (s, c) = self.spun(t).sin_cos();
        let out = sum(times(a[0], c), times(a[1], s));
        let east = sum(times(a[0], -s), times(a[1], c));
        let (s, c) = lat.sin_cos();
        [east, sum(times(out, c), times(a[2], s)), sum(times(out, -s), times(a[2], c))]
    }

    fn strength(&self, far: f64) -> f64 { self.shine_in_suns * (SUN_DISTANCE_IN_EARTH_RADII / far) * (SUN_DISTANCE_IN_EARTH_RADII / far) }

    fn mean_sun_and_half_day(&self, t: f64, lat: f64) -> (f64, f64) {
        let (s, far) = self.sunward(t);
        let sd = dot(s, self.axes()[2]);
        let cd = (1.0 - sd * sd).max(0.0).sqrt();
        let (sl, cl) = lat.sin_cos();
        let (a, b) = (sl * sd, cl * cd);
        let h = if a.abs() >= b { if a > 0.0 { PI } else { 0.0 } } else { (-a / b).acos() };
        (self.strength(far) * (h * a + b * h.sin()) / PI, h)
    }

    fn day_mean_and_swing_celsius(&self, t: f64, lat: f64) -> (f64, f64) {
        let (leave_per_degree, carry_per_degree, leave_at_0) = (2.0, 3.8, 210.0 - 14.0 * self.air.ln());
        let taken = 0.7 * SUNLIGHT_WATTS_PER_M2;
        let p = self.globes[1].path;
        let whole = taken * self.strength(p.far) / (4.0 * (1.0 - p.oval * p.oval).sqrt());
        let mean = (whole - leave_at_0) / leave_per_degree;
        let season = leaky_store(t, SEA_REMEMBERS_HOURS, |t| self.mean_sun_and_half_day(t, lat).0);
        let year = (0..24).map(|k| self.mean_sun_and_half_day(self.year_hours() * k as f64 / 24.0, lat).0).sum::<f64>() / 24.0;
        let slow = season + DEEP_SEA_SHARE * (year - season);
        let quick = leaky_store(t, AIR_REMEMBERS_HOURS, |t| {
            let (s, far) = self.sunward(t);
            self.strength(far) * dot(s, self.stand(t, lat)[1]).max(0.0) - self.mean_sun_and_half_day(t, lat).0
        });
        ((taken * slow - leave_at_0 + carry_per_degree * mean) / (leave_per_degree + carry_per_degree), 0.035 * taken * quick / self.air.sqrt())
    }

    pub fn seen(&self, t: f64, lat: f64) -> Vec<Seen> {
        let (home, stand, a) = (self.globes[1].path.at(t), self.stand(t, lat), self.axes());
        let (sun, sun_far) = self.sunward(t);
        self.globes.iter().enumerate().skip(2).map(|(i, g)| {
            let p = g.path.at(t);
            let to = if g.round == Some(1) { sum(sum(times(a[0], p[0]), times(a[1], p[1])), times(a[2], p[2])) } else { sum(p, times(home, -1.0)) };
            let (dir, far) = unit(sum(to, times(stand[1], -self.globes[1].radius)));
            let (back, off) = unit(sum(times(sun, sun_far), times(to, -1.0)));
            let lit = (1.0 - dot(back, dir)) / 2.0;
            let wide = 2.0 * (g.radius / far).min(1.0).asin();
            let bright = (wide / OUR_MOONS_WIDTH_RADIANS) * (wide / OUR_MOONS_WIDTH_RADIANS) * lit * self.strength(off);
            Seen { globe: i, dir: stand.map(|s| dot(s, dir) as f32), wide_radians: wide as f32, lit: lit as f32, bright: bright as f32 }
        }).collect()
    }

    pub fn at(&self, t: f64, lat: f64) -> Now {
        let (s, far) = self.sunward(t);
        let sun = self.stand(t, lat).map(|a| dot(a, s));
        let up = sun[1];
        let half = (self.globes[0].radius / far).asin();
        let seen = self.seen(t, lat);
        let moons = || seen.iter().filter(|m| self.globes[m.globe].round == Some(1));

        let eclipsed = moons().map(|m| {
            let gap: f64 = m.dir.iter().zip(&sun).map(|(a, b)| (*a as f64 - b) * (*a as f64 - b)).sum();
            cover(half, m.wide_radians as f64 / 2.0, gap.sqrt())
        }).fold(0.0, f64::max);
        let high = up.max(0.0);
        let air_crossed = self.air / (high + 0.025 * (-11.0 * high).exp());
        let beam = [0.048, 0.097, 0.22].map(|k: f64| (-k * air_crossed).exp());
        let power = self.strength(far) * (1.0 - eclipsed);
        let skylight = power * (0.12 * high + 0.005) * (45.0 * up.min(0.0)).exp() * (1.0 - (-self.air).exp()) / 0.632;

        let (day_mean, swing) = self.day_mean_and_swing_celsius(t, lat);
        let own = self.globes[1];
        let pull = |g: &Globe, far: f64, up: f64| {
            let k = own.radius / far;
            g.mass / own.mass * k * k * k * own.radius / OUR_MOONS_TIDE * (1.5 * up * up - 0.5)
        };
        let tide = pull(&self.globes[0], far, up) + moons().map(|m| {
            let g = &self.globes[m.globe];
            pull(g, g.radius / (m.wide_radians as f64 / 2.0).sin(), m.dir[1] as f64)
        }).sum::<f64>();
        Now {
            sun: sun.map(|v| v as f32), sun_wide_radians: 2.0 * half as f32, beam: beam.map(|v| v as f32), eclipsed: eclipsed as f32,
            sunlight: (power * high * (beam[0] + beam[1] + beam[2]) / 3.0) as f32, skylight: skylight as f32,
            moonlight: seen.iter().map(|m| m.bright * m.dir[1].max(0.0)).sum(),
            heat_celsius: (day_mean + swing) as f32, day_mean_celsius: day_mean as f32, daylight_hours: (self.day_hours * self.mean_sun_and_half_day(t, lat).1 / PI) as f32,
            tide: tide as f32, season: self.season(t) as f32,
        }
    }

    pub fn season(&self, t: f64) -> f64 { let s = self.sunward(t).0; (s[0].atan2(-s[1]) / TAU).rem_euclid(1.0) }

    pub fn when(&self, season: f64, share_of_day_past_noon: f64) -> f64 {
        let p = self.globes[1].path;
        let s = season * TAU;
        let round = s.cos().atan2(-s.sin()) - p.nearest_at;
        let e = 2.0 * ((1.0 - p.oval).sqrt() * (round / 2.0).sin()).atan2((1.0 + p.oval).sqrt() * (round / 2.0).cos());
        let t = (e - p.oval * e.sin() - p.start_at).rem_euclid(TAU) / TAU * p.hours;
        let noon = t + self.turn_until_noon(t) / TAU * self.day_hours;
        let off = { let o = self.turn_until_noon(noon); if o > PI { o - TAU } else { o } };
        noon + (off / TAU + share_of_day_past_noon) * self.day_hours
    }

    pub fn tell(&self) -> String {
        let count = |k| self.globes.iter().skip(2).filter(|g| g.round == Some(k)).count();
        format!("day {:.1} h, year {:.0} days, tilt {:.0}, oval {:.2}, air {:.2}, {} moons, {} other planets", self.day_hours, self.year_hours() / self.day_hours, self.tilt_radians.to_degrees(), self.globes[1].path.oval, self.air, count(1), count(0))
    }
}
