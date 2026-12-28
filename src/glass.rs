use crate::ground::Ground;
use crate::land::Land;
use crate::law::Powers;
use crate::look::{hex, hsv, in_cells, mixed, ramp, spread, times, Ink};
use crate::rng::{fbm, hash, noise};
use crate::sheet::{cells_from_an_edge, each_point, hue_of, kind_of, place_of, smooth, sun_or_moon, Sheet, Spot, What, Bed};
use std::f32::consts::TAU;

const LIVING_GLASS: [u32; 8] = [0xffcf3f, 0xff5a8c, 0xff8a2b, 0xffe98a, 0xc78bff, 0xff6a5a, 0xb6f07a, 0xffb3d9];
const DAY_SKY: [u32; 7] = [0xfff6cf, 0xffdc85, 0xffb469, 0xf58a7c, 0xb978b4, 0x6d74c4, 0x3a5aa8];
const NIGHT_SKY: [u32; 5] = [0x9fb4f0, 0x5a6cc8, 0x3a3f98, 0x2a2a70, 0x1a1c50];
const FAR_LAND: [u32; 3] = [0xc9a0c8, 0x7f88c0, 0x4f86ae];
const LEAD: u32 = 0x08070b;

#[derive(Clone, Copy)]
struct Pane { id: u64, tint: Ink, lead: f32, own_light: f32 }

fn dyed(a: Ink, by: Ink) -> Ink { [0, 1, 2].map(|k| a[k] * by[k]) }

fn against_a_yellow_star(land: &Land, of: fn(&Land) -> Ink) -> Ink {
    let (here, plain) = (of(land), of(&Land { star: 0.5, ..*land }));
    [0, 1, 2].map(|k| here[k] / plain[k])
}

fn sky_dye(land: &Land, out: f32) -> Ink { mixed(against_a_yellow_star(land, Land::sun), against_a_yellow_star(land, Land::air), out) }

fn leaf_dye(land: &Land) -> Ink { against_a_yellow_star(land, Land::leaf) }

fn roll(id: u64, salt: u64) -> f32 { hash(id ^ salt << 48, (id >> 32) as i64, id as i64) }

fn layer(what: What) -> u64 { (what as u64 + 1) << 40 }

fn shard(seed: u64, x: f32, y: f32, size: f32) -> (u64, (f32, f32)) {
    let (cx, cy) = ((x / size).floor() as i64, (y / size).floor() as i64);
    let mut best = (f32::MAX, 0, (0.0, 0.0));
    for (qx, qy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (cx + dx, cy + dy))) {
        let middle = ((qx as f32 + hash(seed, qx, qy)) * size, (qy as f32 + hash(seed ^ 1, qx, qy)) * size);
        let far = (middle.0 - x).sq() + (middle.1 - y).sq();
        if far < best.0 { best = (far, ((qx + 4096) as u64) << 16 | (qy + 4096) as u64, middle); }
    }
    (best.1, best.2)
}

fn sky(g: &Ground, (x, y): (f32, f32), sun: (f32, f32)) -> Pane {
    const FIRST_RING_CELLS: f32 = 9.0;
    const ACROSS_THE_SKY_CELLS: f32 = 620.0;
    let d = &g.day;
    let far = (x - sun.0).hypot(1.15 * (y - sun.1));
    let ring = (far / FIRST_RING_CELLS).sqrt() as i64;
    let spokes = (10 + 6 * ring.min(7)) as f32;
    let shifted = hash(g.seed ^ 0xA0, ring, 0);
    let turn = ((y - sun.1).atan2(x - sun.0) / TAU + 0.5) * spokes + shifted;
    let spoke = turn.floor() as i64 % spokes as i64;
    let id = layer(What::Sky) | (ring as u64) << 12 | spoke as u64;
    let (middle, angle) = (FIRST_RING_CELLS * (ring as f32 + 0.5).sq(), ((spoke as f32 + 0.5 - shifted) / spokes - 0.5) * TAU);
    let (mx, my) = (sun.0 + middle * angle.cos(), sun.1 + middle * angle.sin() / 1.15);
    let out = middle / ACROSS_THE_SKY_CELLS + 0.10 * (roll(id, 1) - 0.5);
    let clear = mixed(dyed(ramp(&DAY_SKY, out), sky_dye(&g.land, out)), ramp(&NIGHT_SKY, out), d.night.max(d.stars));
    let cloud = ((fbm(g.seed ^ 129, mx / 95.0, my / 48.0) - (0.70 - 0.62 * d.cover)) * 5.0).clamp(0.0, 1.0);
    let white = mixed(mixed(hex(0xfffaf0), hex(0xa9b0cc), d.cover * 0.9), hex(0x565f94), d.night.max(d.stars));
    Pane { id, tint: times(mixed(clear, white, 0.85 * cloud), 0.86 + 0.22 * roll(id, 2)), lead: 0.42, own_light: 0.0 }
}

fn ground(g: &Ground, what: What, b: &Bed, (x, y): (f32, f32)) -> Pane {
    const BLUES_KEPT_FOR_WATER: std::ops::Range<f32> = 0.40..0.62;
    const LEAST_DYE_IN_A_CRYSTAL: f32 = 0.74;
    let matter = &g.kinds[b.bed.max(1) as usize - 1];
    let (tall, wide) = match what { What::Wood => (10.0, 74.0), What::Gem => (11.0, 60.0), What::Loose => (8.0, 26.0), _ => (9.0 + 8.0 * matter.hard, 34.0 + 26.0 * matter.hard) };
    let band = (b.lay / tall).floor();
    let slot = (b.along / wide + hash(g.seed ^ 0xA1, band as i64, i64::from(b.bed)) + 0.25 * (b.lay / tall * 3.1).sin()).floor();
    let id = layer(What::Stone) | u64::from(b.bed) << 28 | ((band as i64 & 0x3FFF) as u64) << 14 | (slot as i64 & 0x3FFF) as u64;
    let (a, c) = (roll(id, 1), roll(id, 2));
    let t = matter.tone.map(|v| v / 255.0);
    let (most, least) = (t[0].max(t[1]).max(t[2]), t[0].min(t[1]).min(t[2]));
    let (hue, rich) = (hue_of(t), most - least);
    let kept = |h: f32| if BLUES_KEPT_FOR_WATER.contains(&h.rem_euclid(1.0)) { 0.655 } else { h };
    let tint = match what {
        What::Wood => hsv(0.40 + 0.10 * a, 0.78 - 0.2 * c, 0.30 + 0.38 * c.powf(1.5)),
        What::Gem => hsv(hue + 0.06 * (a - 0.5), (LEAST_DYE_IN_A_CRYSTAL + rich).min(0.92), 0.88 + 0.12 * c),
        What::Ice => hsv(0.66, 0.10 + 0.10 * c, 0.80 + 0.18 * a),
        What::Loose => hsv(kept(hue + 0.05 * (a - 0.5)), (0.42 + 0.9 * rich).min(0.85), 0.34 + 0.30 * a),
        _ => hsv(kept(hue + 0.05 * (a - 0.5) + 0.08 * (0.5 - matter.hard)), (0.50 + rich + 0.15 * (c - 0.5)).clamp(0.3, 0.92), 0.50 + 0.18 * most + 0.30 * a),
    };
    let own_light = if what == What::Gem { 0.6 * smooth(&g.gleam, x, y).min(1.0) } else { 0.0 };
    Pane { id, tint, lead: if what == What::Wood { 0.34 } else { 0.42 }, own_light }
}

fn water(g: &Ground, (x, y): (f32, f32), light: f32) -> Pane {
    const TALL_CELLS: f32 = 9.0;
    const GLINT_OF_ENCLOSED_WATER: f32 = 0.20;
    let level = (y / TALL_CELLS + 0.4 * (x / 13.0).sin()).floor();
    let id = layer(What::Water) | level as u64;
    let dyed = g.liquid.map(|v| v / 255.0);
    let tint = mixed(mixed(hex(0x35c6d6), hex(0x8df0e6), roll(id, 1)), hsv(hue_of(dyed), 0.6, 0.9), 0.25);
    let enclosed = smooth(&g.shut, x, y).clamp(0.0, 1.0);
    Pane { id, tint: times(tint, brightness_of_water(light, enclosed)), lead: 0.30, own_light: GLINT_OF_ENCLOSED_WATER * enclosed }
}

fn brightness_of_water(light: f32, enclosed: f32) -> f32 {
    let open_sea = 0.55 + 0.6 * light;
    let pool = 0.80 + 0.35 * light;
    open_sea + (pool - open_sea) * enclosed
}

fn leaf_glass(hue: f32, sheet: f32, thick: f32) -> Ink {
    const SHEETS_A_CROWN_IS_CUT_FROM: f32 = 4.0;
    const HUES_BETWEEN_ITS_SHEETS: f32 = 0.045;
    let nth = (sheet * SHEETS_A_CROWN_IS_CUT_FROM).floor().min(SHEETS_A_CROWN_IS_CUT_FROM - 1.0);
    hsv(hue + HUES_BETWEEN_ITS_SHEETS * (nth - 0.5 * (SHEETS_A_CROWN_IS_CUT_FROM - 1.0)), 0.95 - 0.45 * thick, 0.74 + 0.26 * (1.0 - thick))
}

fn hue_of_the_living(trait_hue: f32) -> f32 {
    const LEAF_GREEN: f32 = 0.34;
    const SHARE_OF_THE_WHEEL_BACK_THROUGH_GOLD_AND_PINK_TO_BLUE: f32 = 0.76;
    (LEAF_GREEN - SHARE_OF_THE_WHEEL_BACK_THROUGH_GOLD_AND_PINK_TO_BLUE * trait_hue).rem_euclid(1.0)
}

fn pane(g: &Ground, s: &Spot, bed: &Bed, at: (f32, f32), sun: (f32, f32), light: f32) -> Pane {
    let (x, y) = at;
    let hue = hue_of_the_living(s.hue());
    let own = |mask: u32| layer(s.what) | u64::from(s.piece & mask);
    let whole = own(u32::MAX);
    let (a, c) = (roll(whole, 1), roll(whole, 2));
    let living = hex(LIVING_GLASS[(s.piece >> 24) as usize % LIVING_GLASS.len()]);
    let small = |tint: Ink, lead: f32, own_light: f32| Pane { id: whole, tint, lead, own_light };
    match s.what {
        What::Sky => sky(g, at, sun),
        What::FarLand => {
            let k = (s.piece >> 8) as usize;
            let (shard, _) = shard(g.seed ^ 0xB0 ^ k as u64, x, 1.6 * y, 24.0 + 7.0 * k as f32);
            let id = layer(What::FarLand) | (k as u64) << 36 | shard;
            let night = g.day.night.max(g.day.stars);
            Pane { id, tint: times(mixed(dyed(hex(FAR_LAND[k.min(2)]), sky_dye(&g.land, 1.0)), hex(0x2c3474), 0.7 * night), 0.75 + 0.4 * roll(id, 1)), lead: 0.40, own_light: 0.0 }
        }
        What::FarWood => Pane { id: own(!3), tint: times(hex(0x567ba4), 0.8 + 0.4 * roll(own(!3), 1)), lead: 0.24, own_light: 0.0 },
        What::Cave => {
            let (shard, _) = shard(g.seed ^ 0xB7, x, y, 32.0);
            let id = layer(What::Cave) | shard;
            Pane { id, tint: times(ramp(&[0x171a4a, 0x24246a, 0x3a2a78, 0x1c3a78], roll(id, 1)), 0.7 + 0.9 * light), lead: 0.30, own_light: 0.0 }
        }
        What::Water => water(g, at, light),
        What::Drift | What::Floe => {
            let (shard, _) = shard(g.seed ^ 0xBB, x, 2.0 * y, 22.0);
            let id = layer(s.what) | shard;
            let tint = if s.what == What::Drift { hsv(0.62, 0.03 + 0.09 * roll(id, 1), 0.90 + 0.10 * roll(id, 2)) } else { hsv(0.53, 0.16 + 0.20 * roll(id, 1), 0.82 + 0.16 * roll(id, 2)) };
            Pane { id, tint, lead: 0.22, own_light: 0.12 }
        }
        w if w.is_ground() => ground(g, w, bed, at),
        What::Moss => { let under = ground(g, kind_of(g, bed.bed), bed, at); Pane { tint: mixed(under.tint, hsv(hue, 0.7, 0.85), 0.42), ..under } }
        What::Vein | What::Drop => small(hex(0x7fe3ff), 0.12, 0.3),
        What::Thread => {
            let thick = s.piece & 0xFF_FFFF;
            Pane { id: layer(s.what) | u64::from(s.piece >> 24) << 32 | u64::from(thick / 14), tint: times(living, 0.80 + 0.2 * roll(u64::from(thick / 5), 1)), lead: 0.12, own_light: 0.34 + 1.3 * s.fed() }
        }
        What::Stalk => small(times(living, 0.45), 0.14, 0.2 + s.fed()),
        What::Cap => {
            let ring = (s.across() * 3.2) as u64;
            let gill = if ring == 0 { 0 } else { (s.along() * (5 + 5 * ring.min(3)) as f32) as u64 };
            let id = whole << 16 | ring.min(3) << 8 | gill;
            let lit = 0.34 + 0.50 * roll(id, 1) + if ring >= 3 { 0.30 } else { 0.0 };
            Pane { id, tint: living.map(|v| v.powf(1.5) * lit), lead: 0.24, own_light: 0.35 }
        }
        What::Sprig => small(dyed(hsv(hue, 0.70, 0.72), leaf_dye(&g.land)), 0.08, 0.15),
        What::Head => small(hsv(hue, 0.72, 0.98), 0.12, 0.35),
        What::Limb => { let id = own(!1); Pane { id, tint: hsv(hue + 0.05 * (roll(id, 1) - 0.5), 0.72, 0.62 + 0.35 * roll(id, 2)), lead: 0.32, own_light: 0.10 + 0.5 * s.fed() } }
        What::Heart => small(mixed(hsv(hue, 0.45, 1.0), hex(0xfff0a8), 0.6), 0.12, 0.25 + 1.1 * s.fed()),
        What::Leaf => small(dyed(leaf_glass(hue, a, c), leaf_dye(&g.land)), 0.18, 0.12),
        What::Weed => small(hsv(hue + 0.05 * (a - 0.5), 0.70, 0.66 + 0.30 * a), 0.13, 0.15),
        What::Swimmer => small(hsv(hue + 0.05 * (a - 0.5), 0.80, 0.78 + 0.22 * a), 0.20, 0.25),
        What::Flyer => small(hsv(hue, 0.55, 0.95), 0.16, 0.2),
        What::Crawler => small(hsv(hue, 0.85, 0.95), 0.10, 0.25),
        What::Rain => small(hex(0xcfe6ff), 0.0, 0.1),
        What::Snow => small(hex(0xffffff), 0.10, 0.35),
        What::Star => small(hex(0xfff7da), 0.10, 1.2),
        What::Moon => small(times(hex(0xfff4d8), 0.75 + 0.5 * fbm(g.seed ^ 123, x / 7.0, y / 7.0)), 0.34, 0.7),
        _ => small(hex(0xffffff), 0.2, 0.0),
    }
}

pub fn paint(g: &Ground, sheet: &Sheet) -> Vec<Ink> {
    const WIDEST_LEAD_CELLS: f32 = 1.10;
    const THINNEST_LEADED_LAYER_CELLS: f32 = 3.0 * WIDEST_LEAD_CELLS;
    const LEAD_ROUND_A_THING_CELLS: f32 = 0.14;
    const CORE_KEPT_CLEAR_OF_LEAD: f32 = 0.62;
    let sun = sun_or_moon(g);
    let panes = each_point(Pane { id: 0, tint: [0.0; 3], lead: 0.0, own_light: 0.0 }, |p| {
        let at = place_of(p);
        pane(g, &sheet.spots[p], &sheet.still.beds[p], at, sun, smooth(&sheet.still.light, at.0, at.1).min(1.0))
    });
    let spots = &sheet.spots;
    let is_wall = |s: What| s.is_ground() || matches!(s, What::Vein | What::Thread | What::Moss | What::Drift | What::Floe);
    let round_things = cells_from_an_edge(|p, q| panes[p].id != panes[q].id && !(spots[p].what.is_backdrop() && spots[q].what.is_backdrop()), 2.0);
    let between_panes = cells_from_an_edge(|p, q| panes[p].id != panes[q].id && spots[p].what.is_backdrop() && spots[q].what.is_backdrop(), 2.0);
    let to_the_shore = cells_from_an_edge(|p, q| is_wall(spots[p].what) != is_wall(spots[q].what) && spots[p].what.is_backdrop() && spots[q].what.is_backdrop(), 2.0);
    let day = g.day.tint([1.0; 3]);
    let winter = crate::sheet::Winter::of(g);
    let is_too_thin_for_lead = |what: What| match what {
        What::Drift => winter.snow_cells < THINNEST_LEADED_LAYER_CELLS,
        What::Floe => winter.ice_cells < THINNEST_LEADED_LAYER_CELLS,
        _ => false,
    };
    let is_lead = |p: usize| {
        let s = &spots[p];
        if is_too_thin_for_lead(s.what) { return false; }
        if s.what.is_backdrop() { return between_panes[p] < panes[p].lead || to_the_shore[p] < WIDEST_LEAD_CELLS || round_things[p] < LEAD_ROUND_A_THING_CELLS; }
        round_things[p] < panes[p].lead && s.across() > CORE_KEPT_CLEAR_OF_LEAD
    };
    let lit = each_point([0.0f32; 3], |p| {
        if is_lead(p) { return [0.0; 3]; }
        let (pane, (x, y)) = (&panes[p], place_of(p));
        let far = (x - sun.0).hypot(1.15 * (y - sun.1));
        let through = 1.12 * (-(far / 700.0).sq()).exp() + 0.32;
        let poured = 1.0 + 0.55 * (fbm(g.seed ^ 0xC0, x / 13.0, y / 78.0) - 0.5) + 0.20 * (noise(g.seed ^ 0xC1, x / 1.5, y / 1.5) - 0.5);
        [0, 1, 2].map(|k| pane.tint[k].max(0.0).powf(1.15) * (through * day[k].clamp(0.22, 1.2) + pane.own_light) * poured)
    });
    let cells = in_cells(&lit);
    let (near, wide) = std::thread::scope(|t| {
        let near = t.spawn(|| spread(&cells, 1));
        let wide = spread(&cells, 9);
        (near.join().expect("spread near"), wide)
    });
    each_point([0.0f32; 3], |p| {
        let (x, y) = place_of(p);
        let lead = is_lead(p);
        let base = if lead { times(hex(LEAD), 0.8 + 0.8 * noise(g.seed ^ 0xC2, x / 0.7, y / 0.7)) } else { lit[p] };
        let caught = if lead { 0.38 } else { 1.0 };
        [0, 1, 2].map(|k| 1.0 - (-1.55 * (base[k] + caught * (0.20 * smooth(&near[k], x, y) + 0.26 * smooth(&wide[k], x, y)))).exp())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_and_ice_can_be_seen_wherever_they_lie_and_keep_their_depth() {
        const PLAIN_TO_THE_EYE: f32 = 0.06;
        let mut grown = crate::World::grow(&crate::Recipe::of_seed(482));
        grown.step();
        let in_winter = |snow_mm: f32, ice_mm: f32| {
            let mut scene = grown.scene(&crate::Moment::default());
            (scene.ground.day.snow_mm, scene.ground.day.ice_on_standing_water_mm) = (snow_mm, ice_mm);
            scene.backdrop = Default::default();
            let sheet = Sheet::of(&scene, &scene.life.blown(&scene.ground, &scene.wind, 0.0), 0.0);
            let painted = paint(&scene.ground, &sheet);
            (sheet.spots.iter().map(|s| s.what).collect::<Vec<_>>(), painted)
        };
        let (_, bare) = in_winter(0.0, 0.0);
        let covered = |snow_mm: f32, ice_mm: f32, what: What| {
            let (kinds, painted) = in_winter(snow_mm, ice_mm);
            let lying: Vec<usize> = (0..kinds.len()).filter(|p| kinds[*p] == what).collect();
            let seen = lying.iter().filter(|p| (0..3).map(|k| (painted[**p][k] - bare[**p][k]).abs()).fold(0.0, f32::max) > PLAIN_TO_THE_EYE).count();
            assert!(!lying.is_empty() && seen * 10 > lying.len() * 8, "{what:?} at {snow_mm} mm of snow, {ice_mm} mm of ice: {seen} of {} points differ from the bare world", lying.len());
            lying.len()
        };
        let (thin, deep) = (covered(14.0, 0.0, What::Drift), covered(160.0, 0.0, What::Drift));
        assert!(deep > 3 * thin, "deep snow covers {deep} points, thin {thin}");
        covered(0.0, 61.0, What::Floe);
    }

    fn under(star: f32) -> Land { Land { star, ..Land::born(405) } }

    #[test]
    fn the_glass_round_the_sun_is_redder_under_a_red_star_and_bluer_under_a_blue_one() {
        let blue_over_red = |star| { let c = sky_dye(&under(star), 0.0); c[2] / c[0] };
        assert!(blue_over_red(0.0) < 0.8 && blue_over_red(1.0) > 1.5, "{} {}", blue_over_red(0.0), blue_over_red(1.0));
    }

    #[test]
    fn a_yellow_star_leaves_the_glass_its_own_colours() {
        assert_eq!((sky_dye(&under(0.5), 0.3), leaf_dye(&under(0.5))), ([1.0; 3], [1.0; 3]));
    }

    #[test]
    fn the_open_sea_darkens_with_depth_and_enclosed_pools_stay_bright() {
        let lost_with_depth = |enclosed: f32| brightness_of_water(1.0, enclosed) - brightness_of_water(0.0, enclosed);
        assert!(lost_with_depth(0.0) > 1.5 * lost_with_depth(1.0));
        assert!(brightness_of_water(0.0, 1.0) > 1.3 * brightness_of_water(0.0, 0.0));
        assert!((brightness_of_water(1.0, 0.0) - brightness_of_water(1.0, 1.0)).abs() < 1e-5);
    }

    #[test]
    fn traits_that_differ_by_a_twentieth_never_share_a_hue_and_none_take_the_teal_of_wood() {
        let hues: Vec<f32> = (0..=20).map(|k| hue_of_the_living(k as f32 / 20.0)).collect();
        let apart = |a: f32, b: f32| { let d = (a - b).abs(); d.min(1.0 - d) };
        for (n, a) in hues.iter().enumerate() {
            assert!(hues[n + 1..].iter().all(|b| apart(*a, *b) > 0.03), "{a}");
            assert!(!(0.40..0.50).contains(a), "{a} is the hue of wood");
        }
    }
}
