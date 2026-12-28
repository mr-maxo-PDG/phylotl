use crate::climate::Climate;
use crate::history::NATURE;
use crate::rng::Rng;

type C = [f32; 3];

const MILK_OF_FINE_MUD: C = [142., 208., 206.];
const BROWN_OF_DEAD_PLANTS: C = [150., 98., 54.];
const GREEN_BLOOM: C = [112., 156., 84.];
const RED_BLOOM: C = [186., 100., 124.];
const SHARE_OF_WORLDS_WHERE_BLOOM_IS_RED: f32 = 0.3;
const SHARE_OF_WORLDS_WHERE_CLEAR_WATER_IS_NO_BLUER: f32 = 0.45;
const ONE_STUFF_LEADS_TO_THE: i32 = 8;
const OWN_HUE_DEEPENS_TO_THE: f32 = 0.6;
const LIGHT_LEFT_DEEP_DOWN_IN_MILK: f32 = 0.40;
const LIGHT_LEFT_DEEP_DOWN_IN_SALTS: f32 = 0.38;
const LIGHT_LEFT_DEEP_DOWN_IN_BROWN: f32 = 0.30;
const LIGHT_LEFT_DEEP_DOWN_IN_BLOOM: f32 = 0.34;
const SEEN_THROUGH_OVER_PALE: f32 = 0.72;

#[derive(Clone, Copy, Debug)]
pub struct Waters { pub pale: C, pub dark: C, pub seen_through: C }

fn mix(a: C, b: C, t: f32) -> C { [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t) }

impl Waters {
    pub fn clear(liquid: C) -> Self {
        Waters { pale: mix(liquid.map(|v| v * 1.75), [150., 196., 196.], 0.30), dark: mix(liquid.map(|v| v * 0.6), [22., 66., 84.], 0.6), seen_through: mix(liquid, [90., 130., 136.], 0.25) }
    }

    fn clear_and_blue(liquid: C, blue: f32) -> Self {
        let c = Self::clear(liquid);
        Waters { pale: mix(c.pale, [104., 146., 196.], blue), dark: mix(c.dark, [24., 42., 92.], blue), seen_through: mix(c.seen_through, [70., 100., 150.], blue) }
    }

    fn murky(c: C, light_left_deep_down: f32) -> Self {
        let brightest = c.iter().fold(1.0f32, |a, v| a.max(*v));
        Waters { pale: c, dark: c.map(|v| v * (v / brightest).powf(OWN_HUE_DEEPENS_TO_THE) * light_left_deep_down), seen_through: c.map(|v| v * SEEN_THROUGH_OVER_PALE) }
    }

    pub fn of(liquid: C, seed: u64, supply: &[f32; 9], year: &Climate) -> Self {
        Self::under(liquid, seed, supply, (year.mean(|p| p.damp) / 0.5).min(1.0), year.mean(|p| p.warm_enough))
    }

    fn under(liquid: C, seed: u64, supply: &[f32; 9], damp: f32, warm: f32) -> Self {
        let mut r = Rng::new(seed ^ 0x3F4);
        let clear = 0.50 + 0.50 * r.unit();
        let milk = r.unit() * (0.5 + 0.5 * (1.0 - warm));
        let salt = r.unit() * (0.5 + 0.5 * (1.0 - damp));
        let brown = r.unit() * (0.5 + 0.5 * damp);
        let bloom = r.unit() * (0.5 + 0.5 * warm);
        let much = [clear, milk, salt, brown, bloom].map(|v: f32| v.powi(ONE_STUFF_LEADS_TO_THE));
        let sum = much.iter().sum::<f32>().max(1e-6);
        let salts = salts_of_the_rock(supply, &mut r);
        let bloom = if r.unit() < SHARE_OF_WORLDS_WHERE_BLOOM_IS_RED { RED_BLOOM } else { GREEN_BLOOM };
        let blue = ((r.unit() - SHARE_OF_WORLDS_WHERE_CLEAR_WATER_IS_NO_BLUER) / (1.0 - SHARE_OF_WORLDS_WHERE_CLEAR_WATER_IS_NO_BLUER)).max(0.0);
        let parts = [
            Self::clear_and_blue(liquid, blue),
            Self::murky(MILK_OF_FINE_MUD, LIGHT_LEFT_DEEP_DOWN_IN_MILK),
            Self::murky(salts, LIGHT_LEFT_DEEP_DOWN_IN_SALTS),
            Self::murky(BROWN_OF_DEAD_PLANTS, LIGHT_LEFT_DEEP_DOWN_IN_BROWN),
            Self::murky(bloom, LIGHT_LEFT_DEEP_DOWN_IN_BLOOM),
        ];
        let blend = |of: fn(&Waters) -> C| [0, 1, 2].map(|k| parts.iter().zip(much).map(|(p, m)| of(p)[k] * m / sum).sum::<f32>());
        Waters { pale: blend(|w| w.pale), dark: blend(|w| w.dark), seen_through: blend(|w| w.seen_through) }
    }
}

fn salts_of_the_rock(supply: &[f32; 9], r: &mut Rng) -> C {
    let all = supply.iter().sum::<f32>().max(1e-6);
    let (mut salts, mut weight) = ([0.0f32; 3], 0.0f32);
    for (n, s) in supply.iter().enumerate() {
        let w = s / all * (5.0 * (r.unit() - 0.5)).exp();
        for k in 0..3 { salts[k] += w * NATURE[n][6 + k]; }
        weight += w;
    }
    let salts = salts.map(|v| v / weight.max(1e-6));
    let grey = (salts[0] + salts[1] + salts[2]) / 3.0;
    salts.map(|v| 140.0 * (1.0 + 1.5 * (v - grey) / grey.max(40.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIQUID: C = [40., 70., 78.];
    const WORLDS: u64 = 200;

    fn waters(seed: u64) -> Waters {
        let mut r = Rng::new(seed);
        let supply = [1.0, 0.8, 0.9, 0.9, 0.6, 0.5, 0.35, 0.35, 0.3].map(|a: f32| a * (0.02 + r.unit().powi(3)));
        Waters::under(LIQUID, seed, &supply, r.unit(), r.unit())
    }

    fn light(c: C) -> f32 { 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2] }
    fn apart(a: C, b: C) -> f32 { (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt() }

    #[test]
    fn seas_of_different_worlds_differ_in_colour() {
        let pairs = (0..WORLDS - 1).filter(|s| apart(waters(*s).pale, waters(s + 1).pale) > 30.0).count();
        assert!(pairs as f32 > 0.5 * WORLDS as f32, "{pairs} of {WORLDS} neighbours differ");
    }

    #[test]
    fn some_worlds_keep_clear_water() {
        let clear = (0..WORLDS).filter(|s| apart(waters(*s).pale, Waters::clear(LIQUID).pale) < 30.0).count();
        assert!((WORLDS / 10..WORLDS * 7 / 10).contains(&(clear as u64)), "{clear} of {WORLDS}");
    }

    #[test]
    fn the_deep_is_always_darker_than_the_surface() {
        for s in 0..WORLDS { let w = waters(s); assert!(light(w.dark) < 0.75 * light(w.pale), "world {s}: {w:?}"); }
    }

    #[test]
    fn every_colour_can_be_shown() {
        for s in 0..WORLDS { let w = waters(s); for c in [w.pale, w.dark, w.seen_through] { assert!(c.iter().all(|v| (0.0..=255.0).contains(v)), "world {s}: {w:?}"); } }
    }
}
