use crate::brush::{place_of_sprig, place_of_strand, place_of_twig, Now, Plant};
use crate::crawl::Crawl;
use crate::draw::{around, dot, lerp, mean, mul, pigment, shine, C, OUT};
use crate::ground::{at, Ground, H, W};
use crate::blade::Leafage;
use crate::body::Life;
use crate::history::Made;
use crate::vessel::Through;
use crate::law::Powers;
use crate::rng::{hash, noise};
use crate::flow::Flow;
use crate::shed::{GrewOn, Seen, Shed};
use crate::small::{Foliage, Leaf, Sort, Tip};

const THINNEST_STROKE_CELLS: f32 = 0.15;
const LIVELINESS_OF_SMALL_COLOURS: f32 = 1.45;
const BEND_OVER_TALL: f32 = 0.16;
const GLOW_IN_THE_DARK: f32 = 0.9;

pub fn lively(c: C) -> C {
    let grey = (c[0] + c[1] + c[2]) / 3.0;
    c.map(|v| (grey + (v - grey) * LIVELINESS_OF_SMALL_COLOURS).clamp(12.0, 245.0))
}

fn stroke(o: &mut [C], a: (f32, f32), b: (f32, f32), r: f32, paint: impl Fn(f32) -> C) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy);
    dot(o, 0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1), 0.5 * long + r + 0.2, |x, y, c| {
        let u = (((x - a.0) * dx + (y - a.1) * dy) / (long * long).max(1e-4)).clamp(0.0, 1.0);
        let (ox, oy) = (x - a.0 - dx * u, y - a.1 - dy * u);
        let cover = ((r - ox.hypot(oy)) * 5.0 + 0.5).clamp(0.0, 1.0);
        (cover > 0.0).then(|| lerp(c, paint(-(0.5 * ox + 0.72 * oy) / r), cover))
    });
}

fn blade(o: &mut [C], (x0, y0): (f32, f32), turn: f32, long: f32, wide: f32, cut: f32, paint: impl Fn(f32, f32) -> C) {
    let (dx, dy) = (turn.cos(), turn.sin());
    dot(o, x0 + 0.5 * long * dx, y0 + 0.5 * long * dy, 0.5 * long + 0.5 * wide + 0.3, |x, y, c| {
        let (u, v) = (((x - x0) * dx + (y - y0) * dy) / long, ((y - y0) * dx - (x - x0) * dy) / (0.5 * wide).max(0.12));
        if !(0.0..=1.0).contains(&u) { return None; }
        let teeth = 1.0 - 0.5 * cut * (0.5 + 0.5 * (u * 34.0).sin());
        let edge = 1.9 * (u * (1.0 - u)).sqrt() * (1.15 - 0.45 * u) * teeth;
        let cover = ((edge - v.abs()) * 0.5 * wide * 5.0 + 0.4).clamp(0.0, 1.0);
        (cover > 0.0).then(|| lerp(c, paint(u, v), cover))
    });
}

pub fn head_ink(sort: &Sort) -> C { head_ink_of(sort.form.hue, sort.form.beat, sort.form.blade) }

fn head_ink_of(hue: f32, beat: f32, blade: f32) -> C { lively(lerp(pigment((hue + 0.22 + 0.5 * beat).fract()), [250., 236., 206.], 0.30 * blade)) }

fn ink_of_a_fallen(g: &Ground, grew_on: GrewOn) -> C {
    match grew_on {
        GrewOn::Limb { leaves, roll } => leaf_ink(g, &leaves, 0.5, false, roll),
        GrewOn::Tree { hue, roll } => foliage_ink_of(g, hue, roll, 1.0),
        GrewOn::Meadow { hue, beat, blade } => head_ink_of(hue, beat, blade),
        GrewOn::Pod { .. } | GrewOn::Web { .. } => pigment(grew_on.hue()),
    }
}

pub fn leaf_ink(g: &Ground, leaves: &Leafage, along: f32, on_the_vein: bool, roll: f32) -> C {
    let hue = pigment(leaves.hue);
    let c = lerp(mul(hue, 0.62), lerp(hue, [206., 200., 140.], 0.22), 0.7 * roll + 0.3 * along);
    let c = if on_the_vein { lerp(c, [214., 204., 160.], 0.35) } else { c };
    let c = lerp(c, leaves.tone, 0.14);
    let lf = g.land.leaf();
    let c = lerp(c, [c[0] * lf[0], c[1] * lf[1], c[2] * lf[2]], 0.6);
    let c = lerp(c, [112., 134., 122.], 0.6 * leaves.hoard * leaves.hoard * 0.75);
    lerp(c, [138., 78., 76.], (leaves.taste - 0.35).max(0.0) * 1.7)
}

fn foliage_tone(g: &Ground, hue: f32) -> C {
    let (hue, f) = (pigment(hue), g.land.leaf());
    lively([hue[0] * f[0], hue[1] * f[1], hue[2] * f[2]])
}

fn foliage_ink(g: &Ground, leaf: &Leaf, roll: f32, depth: f32) -> C { foliage_ink_of(g, leaf.hue, roll, depth) }

fn foliage_ink_of(g: &Ground, hue: f32, roll: f32, depth: f32) -> C {
    mul(lerp(foliage_tone(g, hue), lively(pigment((hue + 0.12 * (roll - 0.5)).clamp(0.0, 1.0))), 0.4), depth)
}

pub fn sprigs(g: &Ground, glow: &[f32], sun: &[f32], push: &dyn Fn(f32) -> f32, given: &Now, o: &mut [C]) {
    let inks: Vec<(C, C)> = g.small.sorts.iter().map(|s| {
        let stem = lively(pigment(s.form.hue));
        (stem, head_ink(s))
    }).collect();
    veins(g, glow, o);
    for s in &g.small.sprigs {
        let i = at((s.x.max(0.0) as usize).min(W - 1), (s.y.max(0.0) as usize).min(H - 1));
        if !g.solid(i) { continue; }
        let (sort, shape, (stem, head)) = (&g.small.sorts[s.sort], &g.small.shapes[s.sort][s.shape], inks[s.sort]);
        let q = around(s.x + 1.5 * s.up.0, s.y + 1.5 * s.up.1);
        let (sky, lit) = (0.46 + 0.62 * mean(glow, &q) + GLOW_IN_THE_DARK * (sort.form.glow - 0.3).max(0.0) * g.shut[i].min(1.0), if s.face { 0.35 * (1.0 - g.shut[i]) } else { mean(sun, &q) });
        let sway = if s.face { 0.0 } else { BEND_OVER_TALL * push(s.x) * (1.0 - g.shut[i]).max(0.0) };
        let own = 0.82 + 0.36 * hash(g.seed ^ 0x530, (s.x * 8.0) as i64, (s.y * 8.0) as i64);
        let place = |p: (f32, f32)| s.place(p, sway);
        let buried = |(x, y): (f32, f32)| !s.face && x > 0.0 && y > 0.0 && x < W as f32 && y < H as f32 && g.solid(at(x as usize, y as usize));
        let moved = given.moved(place_of_sprig(s), || g.small.plant_of(s));
        for (k, l) in shape.links.iter().enumerate() {
            let (a, b) = (moved.from_foot_of(k + 1, place(l.a)), moved.end(k + 1, place(l.b)));
            if l.b.1 <= -0.2 && buried(b) { continue; }
            let c = mul(lerp(stem, head, 0.35 * -l.b.1), own * (0.62 + 0.4 * -l.b.1));
            stroke(o, a, b, (l.r * s.tall).max(THINNEST_STROKE_CELLS), |up| shine(g, c, sky * (0.85 + 0.25 * up), lit * (0.35 + 0.65 * up.max(0.0))));
        }
        let size = s.head_cells(sort);
        for (x, y, turn) in &shape.tips {
            let on = if moved.is_still() { 0 } else { shape.links.iter().position(|l| l.b == (*x, *y)).map_or(0, |k| k + 1) };
            let (px, py) = moved.end(on, place((*x, *y)));
            if *y < -0.2 && buried((px, py)) { continue; }
            let bright = shine(g, mul(head, own), sky, lit * 0.8);
            let turned = turn + s.up.0.atan2(-s.up.1) + moved.turn(on);
            match sort.tip {
                Tip::Bare => {}
                Tip::Bead => dot(o, px, py, size, |a, b, c| { let d = (a - px).hypot(b - py) / size; (d < 1.0).then(|| lerp(c, mul(bright, 1.25 - 0.6 * d - 0.3 * (b - py) / size), 0.92)) }),
                Tip::Blade => blade(o, (px, py), turned, 3.2 * size, 1.5 * size, sort.form.cut, |u, v| mul(bright, 1.05 - 0.25 * u + if v.abs() < 0.16 { 0.18 } else { -0.1 * v })),
                Tip::Cap => dot(o, px, py, 2.0 * size, |a, b, c| {
                    let (u, v) = ((a - px) / (1.8 * size), (b - py) / size);
                    if u.hypot(v) >= 1.0 || v > 0.25 { return None; }
                    Some(lerp(c, mul(bright, if v > 0.02 { 0.55 } else { 1.1 - 0.4 * (v + 0.6).abs() }), 0.95))
                }),
                Tip::Star => for k in 0..5 { let a = turned + 1.2566 * k as f32; stroke(o, (px, py), (px + 1.7 * size * a.cos(), py + 1.7 * size * a.sin()), 0.32 * size.max(0.3), |_| bright); },
            }
        }
    }
}

pub fn curtains(g: &Ground, glow: &[f32], sun: &[f32], push: &dyn Fn(f32) -> f32, given: &Now, o: &mut [C]) {
    const CELLS_BETWEEN_LEAVES: f32 = 2.6;
    const SHARE_OF_THE_WIND_IN_A_CAVE: f32 = 0.30;
    const CURL_OVER_LONG: f32 = 0.045;
    const LONGEST_THAT_SWINGS_FREELY_CELLS: f32 = 30.0;
    const LEAST_BRIGHTNESS_OF_A_CURTAIN: f32 = 128.0;
    const SHARE_OF_COLOUR_FROM_ITS_WATER: f32 = 0.55;
    const SHEEN_OF_WET_LEAVES: f32 = 0.82;
    let lifted = |c: C| { let bright = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]; if bright < LEAST_BRIGHTNESS_OF_A_CURTAIN { lerp(c, [205., 222., 226.], (LEAST_BRIGHTNESS_OF_A_CURTAIN - bright) / (219.0 - bright)) } else { c } };
    for s in &g.small.strands {
        let sort = &g.small.sorts[s.sort];
        let stem = mul(lifted(lively(lerp(pigment(sort.form.hue), s.drinks, SHARE_OF_COLOUR_FROM_ITS_WATER))), 0.85);
        let head = lifted(lively(lerp(pigment((sort.form.hue + 0.22 + 0.5 * sort.form.beat).fract()), s.drinks, 0.6 * SHARE_OF_COLOUR_FROM_ITS_WATER)));
        let i = at(s.x as usize, s.y as usize);
        let shared = (1.0 - g.shut[i]).max(SHARE_OF_THE_WIND_IN_A_CAVE);
        let moved = given.moved(place_of_strand(s), || Plant::hanging((s.x, s.y), s.long, s.thick));
        let place = |down: f32| {
            let u = down / s.long;
            let aside = moved.at_share(u);
            let curl = CURL_OVER_LONG * s.long * (6.0 * u + 40.0 * s.luck).sin() * u;
            let swing = BEND_OVER_TALL * shared * push(s.x + 0.25 * down) * u * u * s.long.min(LONGEST_THAT_SWINGS_FREELY_CELLS);
            (s.x + curl + swing + aside.0, s.y + down + aside.1)
        };
        let pieces = (s.long / CELLS_BETWEEN_LEAVES).ceil().max(2.0) as usize;
        for k in 0..pieces {
            let (u, v) = (k as f32 / pieces as f32, (k + 1) as f32 / pieces as f32);
            let (a, b) = (place(u * s.long), place(v * s.long));
            let q = around(b.0.clamp(1.0, W as f32 - 2.0), b.1.clamp(1.0, H as f32 - 2.0));
            let (sky, lit) = (SHEEN_OF_WET_LEAVES + 0.45 * mean(glow, &q) + GLOW_IN_THE_DARK * (sort.form.glow - 0.3).max(0.0) * g.shut[i].min(1.0), mean(sun, &q));
            let ink = lerp(stem, head, 0.75 * v * v);
            stroke(o, a, b, (s.thick * (1.0 - 0.7 * u)).max(THINNEST_STROKE_CELLS), |up| shine(g, ink, sky * (0.85 + 0.25 * up), lit * (0.35 + 0.65 * up.max(0.0))));
            let leaf = shine(g, lerp(ink, head, 0.4), sky, lit * 0.8);
            let size = (0.5 + 0.08 * s.long.sqrt()) * (1.15 - 0.7 * v);
            let side = if (k + (s.luck * 97.0) as usize) % 2 == 0 { 0.55 } else { 2.59 };
            match sort.tip {
                Tip::Bare => {}
                Tip::Bead | Tip::Cap => dot(o, b.0, b.1, 0.8 * size, |x, y, c| { let d = (x - b.0).hypot(y - b.1) / (0.8 * size); (d < 1.0).then(|| lerp(c, mul(leaf, 1.25 - 0.6 * d), 0.92)) }),
                Tip::Blade | Tip::Star => blade(o, b, side, 3.0 * size, 1.3 * size, sort.form.cut, |u, v| mul(leaf, 1.05 - 0.25 * u + if v.abs() < 0.16 { 0.18 } else { -0.1 * v })),
            }
        }
    }
}

pub fn leaves(g: &Ground, glow: &[f32], sun: &[f32], push: &dyn Fn(f32) -> f32, given: &Now, o: &mut [C]) {
    for (n, Foliage { leaf, twigs }) in g.small.foliage.iter().enumerate() {
        for (k, t) in twigs.iter().enumerate() {
            let h = |j: usize, s: i64| hash(g.seed ^ 0x531 ^ (n as u64) << 32, (k * 16 + j) as i64, s);
            let q = around(t.x.clamp(0.0, W as f32 - 1.0), t.y.clamp(0.0, H as f32 - 1.0));
            let pushed = given.moved(place_of_twig(t), || Plant::leaf((t.x, t.y), t.turn, leaf.long_cells)).turn(1);
            let (sky, lit) = (0.30 + 0.70 * mean(glow, &q), 0.25 + 0.75 * mean(sun, &q));
            for j in 0..(leaf.each + h(0, 9)) as usize {
                let long = leaf.long_cells * (0.55 + 0.75 * h(j, 0));
                let turn = t.turn + 2.6 * (h(j, 1) - 0.5) + 0.22 * push(t.x) * (0.6 + 0.8 * h(j, 6));
                let turn = turn.sin().atan2(turn.cos());
                let turn = turn + (std::f32::consts::FRAC_PI_2 - turn) * 0.55 * leaf.hang * f32::from(turn > -2.6) + pushed * (0.7 + 0.6 * h(j, 7));
                let depth = 0.55 + 0.5 * h(j, 2);
                let c = foliage_ink(g, leaf, h(j, 3), depth);
                blade(o, (t.x + 0.5 * long * (h(j, 4) - 0.5), t.y + 0.5 * long * (h(j, 5) - 0.5)), turn, long, long * leaf.wide_over_long, leaf.cut, |u, v| {
                    let rib = if v.abs() < 0.10 { 0.22 } else { 0.10 * (0.5 + 0.5 * ((u - 0.35 * v.abs()) * 26.0).sin()) };
                    let through = (0.5 - 0.5 * v * turn.cos().signum()).sq();
                    shine(g, mul(c, 0.80 + rib + 0.22 * noise(g.seed ^ 0x532, u * 5.0 + k as f32, v)), sky * (0.8 + 0.3 * through), lit * depth * (0.35 + 0.5 * through))
                });
            }
        }
    }
}

fn veins(g: &Ground, glow: &[f32], o: &mut [C]) {
    stains(g, glow, o);
    for v in &g.seep.veins {
        let r = 0.18 + 0.85 * v.flow.sqrt();
        let l = 0.45 + 0.6 * mean(glow, &around(v.a.0, v.a.1));
        dot(o, 0.5 * (v.a.0 + v.b.0), 0.5 * (v.a.1 + v.b.1), 0.5 * (v.a.0 - v.b.0).hypot(v.a.1 - v.b.1) + 1.6 * r, |x, y, c| {
            if !g.solid(at((x as usize).min(W - 1), (y as usize).min(H - 1))) { return None; }
            let (dx, dy) = (v.b.0 - v.a.0, v.b.1 - v.a.1);
            let u = (((x - v.a.0) * dx + (y - v.a.1) * dy) / (dx * dx + dy * dy).max(1e-4)).clamp(0.0, 1.0);
            let opens = 1.7 * noise(g.seed ^ 0x610, x / 4.5, y / 4.5) - 0.15 + 0.5 * v.flow;
            let d = (x - v.a.0 - dx * u).hypot(y - v.a.1 - dy * u) / (r * opens).max(1e-3);
            (d < 1.0).then(|| lerp(c, mul(v.tint, l * (0.95 - 0.55 * d * d)), 0.85 * (1.0 - d * d).sqrt()))
        });
    }
    for f in &g.seep.films {
        let wide = 0.35 + 0.65 * f.flow;
        for q in f.path.windows(4).step_by(2) {
            let (a, b) = ((0.5 * (q[0].0 + q[1].0), 0.5 * (q[0].1 + q[1].1)), (0.5 * (q[2].0 + q[3].0), 0.5 * (q[2].1 + q[3].1)));
            let l = 0.5 + 0.7 * mean(glow, &around(a.0, a.1));
            stroke(o, a, b, wide * (0.6 + 0.8 * noise(g.seed ^ 0x613, a.0 / 3.0, a.1 / 3.0)), |up| mul(lerp(f.tint, [226., 236., 238.], 0.18 + 0.5 * up.max(0.0)), l));
        }
    }
    pools(g, glow, o);
}

fn stains(g: &Ground, glow: &[f32], o: &mut [C]) {
    let mut stain = vec![0.0f32; W * H];
    let mut dye = vec![[0.0f32; 3]; W * H];
    let mut soak = |(x0, y0): (f32, f32), reach: f32, tint: C| {
        for y in (y0 - reach).max(0.0) as usize..((y0 + reach) as usize + 1).min(H) { for x in (x0 - reach).max(0.0) as usize..((x0 + reach) as usize + 1).min(W) {
            let near = 1.0 - (x as f32 + 0.5 - x0).hypot(y as f32 + 0.5 - y0) / reach;
            let i = at(x, y);
            if near > stain[i] { stain[i] = near; dye[i] = tint; }
        } }
    };
    for v in &g.seep.veins { for q in [v.a, v.b] { soak(q, 2.5 + 9.0 * v.flow.sqrt(), v.tint); } }
    for f in &g.seep.films { for q in &f.path { soak(*q, 3.0 + 6.0 * f.flow, f.tint); } }
    dot(o, 0.5 * W as f32, 0.5 * H as f32, (W as f32).hypot(H as f32), |x, y, c| {
        let i = at((x as usize).min(W - 1), (y as usize).min(H - 1));
        if stain[i] <= 0.0 || !g.solid(i) { return None; }
        let runs = 0.65 * noise(g.seed ^ 0x612, x / 2.6, y / 11.0) + 0.35 * noise(g.seed ^ 0x616, x / 0.9, y / 1.6);
        let ragged = ((mean(&stain, &around(x, y)) - 0.62 * runs) * 2.4).clamp(0.0, 1.0);
        Some(lerp(mul(c, 1.0 - 0.26 * ragged), mul(dye[i], 0.8 * (0.4 + 0.6 * glow[i])), 0.30 * ragged))
    });
}

fn pools(g: &Ground, glow: &[f32], o: &mut [C]) {
    const DOTS: usize = crate::draw::S;
    const WET_EDGE: C = [226., 238., 240.];
    const LIGHT_THROWN_ON_THE_ROCK: f32 = 1.5;
    const THROWN_UP_FROM_THE_SURFACE: f32 = 3.0;
    const REACH_OF_THAT_LIGHT_CELLS: usize = 6;
    const SURFACE_SEEN_FROM_ABOVE_CELLS: f32 = 1.6;
    if g.seep.pools.is_empty() { return; }
    let rich = |c: C| { let grey = (c[0] + c[1] + c[2]) / 3.0; c.map(|v| (grey + 1.5 * (v - grey)).clamp(8.0, 230.0)) };
    let mut thrown = [vec![0.0f32; W * H], vec![0.0f32; W * H], vec![0.0f32; W * H]];
    let mut fluid = vec![false; W * H];
    for p in &g.seep.pools {
        fluid[p.i] = true;
        let much = (-p.under_line / 7.0).exp();
        for k in 0..3 { thrown[k][p.i] = much * rich(p.tint)[k]; }
        if p.under_line < 1.0 { for up in 1..=2 { for k in 0..3 { thrown[k][p.i - up * W] = THROWN_UP_FROM_THE_SURFACE * rich(p.tint)[k]; } } }
    }
    let thrown = thrown.map(|v| crate::history::blur(&v, W, H, REACH_OF_THAT_LIGHT_CELLS));
    for py in 0..H * DOTS { for px in 0..W * DOTS {
        let i = at(px / DOTS, py / DOTS);
        if fluid[i] || thrown.iter().all(|v| v[i] < 0.5) { continue; }
        let q = around((px as f32 + 0.5) / DOTS as f32, (py as f32 + 0.5) / DOTS as f32);
        let c = &mut o[py * W * DOTS + px];
        *c = [0, 1, 2].map(|k| c[k] + LIGHT_THROWN_ON_THE_ROCK * mean(&thrown[k], &q) * (0.50 + 0.50 * c[k] / 160.0));
    } }
    for p in &g.seep.pools {
        let (x, y) = (p.i % W, p.i / W);
        let l = 0.62 + 0.55 * glow[p.i];
        let behind = g.matter(p.i).tone;
        let clear_cells = 2.5 + 0.30 * p.deepest;
        for k in 0..DOTS * DOTS {
            let (sx, sy) = ((k % DOTS) as f32 / DOTS as f32, (k / DOTS) as f32 / DOTS as f32);
            let (fx, fy) = (x as f32 + sx, y as f32 + sy);
            let deep = p.under_line + sy;
            let lit = (-(deep + 2.2 * (noise(g.seed ^ 0x614, fx / 9.0, fy / 4.0) - 0.5)).max(0.0) / clear_cells).exp();
            let shaft = (noise(g.seed ^ 0x617, (fx + 0.35 * fy) / 2.6, 0.0) - 0.45).max(0.0) * lit;
            let water = lerp(mul(p.tint, 0.20), mul(rich(p.tint), 1.55), (lit + 0.8 * shaft).min(1.0));
            let bumps = 0.55 + 0.9 * noise(g.seed ^ 0x618, fx / 3.4, fy / 2.2);
            let wall = [0, 1, 2].map(|c| behind[c] * bumps * (0.10 + 1.0 * rich(p.tint)[c] / 150.0) * (0.22 + 1.0 * lit));
            let close_to_the_wall = (-(p.off_the_wall - 0.5).max(0.0) / 2.4).exp();
            let c = lerp(water, wall, 0.22 + 0.33 * close_to_the_wall);
            let c = mul(c, 1.0 - 0.45 * (-(p.off_the_wall - 0.5).max(0.0) / 0.9).exp() * (1.0 - lit));
            let open_above = g.cell[p.i - W] == crate::ground::Cell::Air || p.under_line > 0.0;
            let c = if !open_above { c } else if deep < 0.4 { lerp(c, WET_EDGE, 0.85) } else if deep < SURFACE_SEEN_FROM_ABOVE_CELLS { lerp(c, mul(lerp(p.tint, WET_EDGE, 0.35), 1.15), 0.60) } else { c };
            o[(y * DOTS + k / DOTS) * W * DOTS + x * DOTS + k % DOTS] = mul(c, l);
        }
    }
}

pub fn drops(g: &Ground, sec: f32, round_seconds: f32, px: &mut [[u8; 3]]) {
    let out = OUT as f32;
    let pull = 9.8 * g.land.gravity() / crate::wind::metres_per_cell(g);
    for (n, e) in g.seep.exits.iter().enumerate() {
        let crate::seep::Dripping { wait, falls, lead } = e.dripping(g.seed, n, round_seconds, pull);
        let i = at((e.x as usize).min(W - 1), ((e.ceiling + 1.0) as usize).min(H - 1));
        let light = 0.62 + 0.5 * g.light[i].min(1.0);
        let bright = mul(lerp(e.tint, [226., 238., 242.], 0.5), light);
        let r = (0.45 + 0.7 * e.flow) * out;
        let x = e.x * out;
        let since = (sec + lead).rem_euclid(wait);
        let swelling = (since / wait).sqrt();
        dabs(px, (x, e.ceiling * out + 0.5 * r), 1.6 * r, |a, b| (a.hypot(0.7 * b) < 0.75 * r * swelling).then_some(bright));
        for k in 0..(falls / wait).ceil() as usize + 1 {
            let t = since + k as f32 * wait;
            if t < falls {
                let y = e.ceiling + 0.5 * pull * t * t;
                let smear = (0.02 * pull * t).clamp(1.0, 7.0);
                dabs(px, (x, y * out), r * smear + 1.0, |a, b| (a.hypot(b / smear) < 0.62 * r).then_some(bright));
            } else if t < falls + 0.35 {
                let s = (t - falls) / 0.35;
                let wide = r * (1.0 + 4.5 * s);
                dabs(px, (x, e.floor * out - 0.4 * r), wide + 1.0, |a, b| { let d = a.hypot(b * 2.6 + 2.0 * r * s * (1.0 - s)); (b < 0.3 * r && (d - wide).abs() < 0.5 + 0.4 * (1.0 - s)).then_some(bright) });
            }
        }
    }
}

const VEINS_BRANCH_IN_FLESH_WIDER_THAN_CELLS: f32 = 1.4;
const CELLS_BETWEEN_STRANDS_OF_WOOD: f32 = 2.2;
const SHARE_OF_STRANDS_THAT_CARRY: f32 = 0.45;

struct Vein { shows: f32, widths_aside: f32 }

const WIDEST_CORD_A_VEIN_MEETS_CELLS: f32 = 1.6;

fn main_vein_over_its_limb(cells_wide: f32, share: f32, opens: f32) -> f32 {
    const FILLS_A_THIN_FOOT: f32 = 0.6;
    let thick = (0.13 * (0.6 + 0.7 * share)).max(0.45 / cells_wide);
    thick + ((WIDEST_CORD_A_VEIN_MEETS_CELLS / cells_wide).min(FILLS_A_THIN_FOOT) - thick).max(0.0) * opens
}

fn vein_in_flesh(seed: u64, along: f32, aside: f32, cells_wide: f32, share: f32, opens: f32) -> Vein {
    const WIDTHS_BETWEEN_BRANCHES: f32 = 1.25;
    const FARTHEST_TOWARD_THE_SKIN: f32 = 0.88;
    const LEANS: f32 = 1.1;
    const FORKS_AT: f32 = 0.42;
    const FAINTEST_TIP: f32 = 0.4;
    let thinnest = 0.45 / cells_wide;
    let thick = (0.13 * (0.6 + 0.7 * share)).max(thinnest);
    let wander = |a: f32| 0.36 * (noise(seed ^ 0x551, a / 1.9, 0.5) - 0.5);
    let shows = |off: f32, wide: f32| (1.0 - (off / wide).sq()).max(0.0);
    let main = main_vein_over_its_limb(cells_wide, share, opens);
    let mut best = Vein { shows: shows(aside - wander(along) * (1.0 - opens), main), widths_aside: 0.0 };
    if cells_wide < VEINS_BRANCH_IN_FLESH_WIDER_THAN_CELLS { return best; }
    let near = (along / WIDTHS_BETWEEN_BRANCHES).floor() as i64;
    for k in near - 2..=near + 1 {
        let h = |s: i64| hash(seed ^ 0x552, k, s);
        let side = if k.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
        let from = (k as f32 + 0.5 * h(0)) * WIDTHS_BETWEEN_BRANCHES;
        let start = side * wander(from);
        let out = (side * aside - start) / (FARTHEST_TOWARD_THE_SKIN - start);
        if !(0.0..=1.0).contains(&out) { continue; }
        let lean = LEANS * (0.7 + 0.6 * h(1));
        let bend = |t: f32| from + lean * t.powf(1.4) + 0.10 * (7.0 * t + 6.0 * h(2)).sin() * t;
        let fork = |t: f32| bend(FORKS_AT) + (if h(3) < 0.5 { 2.1 } else { -0.5 }) * lean * (t - FORKS_AT);
        for (middle, wide) in [(Some(bend(out)), 0.72 - 0.50 * out), ((out > FORKS_AT).then(|| fork(out)), 0.50 - 0.36 * out)] {
            let Some(middle) = middle else { continue };
            let here = shows(0.72 * (along - middle), (thick * wide).max(thinnest)) * (thick * wide / thinnest).clamp(FAINTEST_TIP, 1.0);
            if here > best.shows { best = Vein { shows: here, widths_aside: out }; }
        }
    }
    best
}

#[derive(Clone, Copy)]
struct Lit { much: f32, quiet: f32, hue: f32, cream: f32, off: f32, whose: usize, guest_hue: f32, still_the_guests: f32, covers: f32 }

pub fn meals(g: &Ground, flow: &Flow, life: &Life, sec: f32, px: &mut [[u8; 3]]) {
    const SPREAD_OF_STRANDS_SECONDS: f32 = 1.1;
    const DARKEST_GLOW: f32 = 0.40;
    const DIMS_BETWEEN_MEALS: f32 = 0.26;
    const CREAM_IN_A_CORD: f32 = 0.35;
    const CREAM_IN_FLESH: f32 = 0.08;
    const LONGER_FOR_THE_LEAN: f32 = 1.4;
    const GREY_IN_A_CORD_THE_GUEST_TINTS: f32 = 0.35;
    let out = OUT as f32;
    let (pw, ph) = (W * OUT, H * OUT);
    let mut lit = vec![Lit { much: 0.0, quiet: 0.0, hue: 0.0, cream: 0.0, off: f32::MAX, whose: usize::MAX, guest_hue: 0.0, still_the_guests: 0.0, covers: 0.0 }; pw * ph];
    flow.stretches(g, life, sec, |s, fullness| {
        let [a, b] = s.ends.map(|p| (p.0 * out, p.1 * out));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy).max(1e-3);
        let reach = (s.wide[0].max(s.wide[1]) * out).max(0.8) + 0.5;
        if a.0.max(b.0) + reach < 0.0 || a.1.max(b.1) + reach < 0.0 || a.0.min(b.0) - reach > pw as f32 || a.1.min(b.1) - reach > ph as f32 { return; }
        let span = |p: f32, q: f32, most: usize| ((p.min(q) - reach).max(0.0) as usize, ((p.max(q) + reach).max(0.0) as usize).min(most - 1));
        let ((x0, x1), (y0, y1)) = (span(a.0, b.0, pw), span(a.1, b.1, ph));
        let vessels_inside = matches!(s.through, Through::Flesh | Through::Wood);
        let own_side = if (s.widths_along[1] < s.widths_along[0]) == s.mirrored { 1.0 } else { -1.0 };
        let seconds_a_width = (s.seconds[1] - s.seconds[0]).abs() / (s.widths_along[1] - s.widths_along[0]).abs().max(1e-3);
        for y in y0..=y1 { for x in x0..=x1 {
            let (rx, ry) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let u = ((rx * dx + ry * dy) / (long * long)).clamp(0.0, 1.0);
            let off = (rx - dx * u).hypot(ry - dy * u);
            let reach = ((s.wide[0] + (s.wide[1] - s.wide[0]) * u) * out).max(0.8) + 0.5;
            if off > reach { continue; }
            let i = at(x / OUT, y / OUT);
            let shows = match s.through {
                Through::Ground => !g.open(i),
                Through::Stalk => g.open(i),
                Through::Wood => g.solid(i) && g.matter(i).made == Made::Root,
                Through::Flesh => true,
            };
            if !shows { continue; }
            let off = off / reach;
            let q = &mut lit[y * pw + x];
            if vessels_inside && q.whose == s.whose && off >= q.off { continue; }
            let (here, late) = match s.through {
                Through::Ground | Through::Stalk => (1.0 - off * off, 0.0),
                Through::Flesh => {
                    let aside = own_side * if rx * dy - ry * dx < 0.0 { -off } else { off };
                    let v = vein_in_flesh(g.seed ^ (s.whose as u64) << 20, s.widths_along[0] + (s.widths_along[1] - s.widths_along[0]) * u, aside, reach / out, s.share, s.opens[0] + (s.opens[1] - s.opens[0]) * u);
                    (v.shows, v.widths_aside * LONGER_FOR_THE_LEAN * seconds_a_width * if s.side_veins_run_late { 1.0 } else { -1.0 })
                }
                Through::Wood => {
                    let ring = crate::draw::grain(g, (x as f32 + 0.5) / out, (y as f32 + 0.5) / out) / CELLS_BETWEEN_STRANDS_OF_WOOD;
                    let own = |salt: u64| hash(g.seed ^ salt, ring.floor() as i64, g.bed[i] as i64);
                    let across = (1.0 - (2.0 * ring.rem_euclid(1.0) - 1.0).sq()) * (1.0 - off.powi(4));
                    (if own(0x542) < SHARE_OF_STRANDS_THAT_CARRY { across } else { 0.0 }, own(0x543) * SPREAD_OF_STRANDS_SECONDS)
                }
            };
            let f = if s.meets_midway {
                let near = u.min(1.0 - u);
                (1.0 - 2.0 * near) * fullness(if u < 0.5 { s.seconds[0] } else { s.seconds[1] } + late)
            } else { fullness(s.seconds[0] + (s.seconds[1] - s.seconds[0]) * u + late) };
            let much = s.much * here * f;
            if (vessels_inside && q.whose == s.whose) || much > q.much || q.whose == usize::MAX {
                let cord = !vessels_inside;
                *q = Lit { much, quiet: if cord { here.min(1.0) * (1.0 - f) * s.swing } else { 0.0 }, hue: s.hue, cream: if cord { CREAM_IN_A_CORD } else { CREAM_IN_FLESH }, off, whose: s.whose, guest_hue: s.guest_hue, still_the_guests: s.still_the_guests[0] + (s.still_the_guests[1] - s.still_the_guests[0]) * u, covers: if cord { here.min(1.0) } else { 0.0 } };
            }
        } }
    });
    let inks: Vec<C> = (0..=255).map(|h| lively(pigment(h as f32 / 255.0))).collect();
    for (p, l) in px.iter_mut().zip(lit) {
        if l.much <= 0.0 && l.quiet <= 0.0 { continue; }
        let ink_of = |hue: f32| inks[(hue.clamp(0.0, 1.0) * 255.0) as usize];
        let ink = lerp(lerp(ink_of(l.hue), ink_of(l.guest_hue), l.still_the_guests), [255.0, 250.0, 232.0], l.cream + (CREAM_IN_FLESH - l.cream) * l.still_the_guests);
        if l.still_the_guests * l.covers > 0.0 {
            let as_bright = |c: C| c[0] + c[1] + c[2];
            let guest = ink_of(l.guest_hue);
            let guest = lerp(guest, [as_bright(guest) / 3.0; 3], GREY_IN_A_CORD_THE_GUEST_TINTS);
            let here = p.map(f32::from);
            *p = lerp(here, mul(guest, as_bright(here) / as_bright(guest).max(1.0)), l.still_the_guests * l.covers).map(|v| v.clamp(0.0, 255.0) as u8);
        }
        *p = [0, 1, 2].map(|k| { let v = f32::from(p[k]) * (1.0 - DIMS_BETWEEN_MEALS * l.quiet); (v * (1.0 + 0.75 * l.much) + 0.30 * l.much * (255.0 - v) * (v / 255.0) + DARKEST_GLOW * l.much * ink[k] * (1.0 - v / 255.0)).min(255.0) as u8 });
    }
}

pub fn shed(g: &Ground, shed: &Shed, sec: f32, px: &mut [[u8; 3]]) {
    const DRIED: C = [146.0, 108.0, 66.0];
    const DRIES_ON_THE_GROUND: f32 = 0.55;
    const THINNEST_SEEN_PIXELS: f32 = 0.42;
    const HALF_WIDTH_OF_AN_ARM_OVER_ITS_LENGTH: f32 = 0.19;
    const BETWEEN_ARMS: f32 = 1.2566;
    let out = OUT as f32;
    for Seen { flake, pose, cover, dried } in shed.at(sec) {
        let p = &flake.part;
        let light = g.light[at((pose.x as usize).min(W - 1), (pose.y as usize).min(H - 1))].min(1.0);
        let c = shine(g, lerp(ink_of_a_fallen(g, p.grew_on), DRIED, DRIES_ON_THE_GROUND * dried), 0.20 + 0.75 * light, 1.05 * light * (0.35 + 0.65 * pose.faces));
        let (dx, dy) = (pose.turn.cos(), pose.turn.sin());
        let long = (p.long_cells * out).max(1.2);
        let middle = (pose.x * out, pose.y * out);
        match p.tip {
            Tip::Blade | Tip::Bare => {
                let half = |u: f32| if let Some(b) = &p.blade { b.half_wide_at(u) * out } else {
                    0.5 * long * p.wide_over_long * 1.9 * (u * (1.0 - u)).sqrt() * (1.15 - 0.45 * u) * (1.0 - 0.5 * p.cut * (0.5 + 0.5 * (u * 34.0).sin()))
                };
                dabs_through(px, middle, 0.5 * long + 1.0, cover, |x, y| {
                    let (u, aside) = ((x * dx + y * dy) / long + 0.5, y * dx - x * dy);
                    if !(0.0..=1.0).contains(&u) { return None; }
                    let half = (half(u) * pose.faces).max(THINNEST_SEEN_PIXELS);
                    (aside.abs() < half).then(|| mul(c, if aside.abs() < 0.14 * half { 1.20 } else { 0.98 - 0.14 * aside.signum() }))
                });
            }
            Tip::Bead => {
                let r = 0.5 * long;
                dabs_through(px, middle, r + 1.0, cover, |x, y| { let d = x.hypot(y) / r; (d < 1.0).then(|| mul(c, 1.2 - 0.5 * d - 0.25 * y / r)) });
            }
            Tip::Cap => {
                let r = 0.5 * long;
                dabs_through(px, middle, r + 1.0, cover, |x, y| {
                    let (u, v) = ((x * dx + y * dy) / r, (y * dx - x * dy) / (r * p.wide_over_long));
                    (u.hypot(v) < 1.0 && v < 0.25).then(|| mul(c, if v > 0.02 { 0.55 } else { 1.1 - 0.4 * (v + 0.6).abs() }))
                });
            }
            Tip::Star => dabs_through(px, middle, 0.5 * long + 1.0, cover, |x, y| {
                let (along, aside) = (x * dx + y * dy, (y * dx - x * dy) / pose.faces.max(0.45));
                let (turned, far) = (aside.atan2(along), along.hypot(aside));
                let off = ((turned / BETWEEN_ARMS + 0.5).rem_euclid(1.0) - 0.5) * BETWEEN_ARMS;
                let half = (HALF_WIDTH_OF_AN_ARM_OVER_ITS_LENGTH * 0.5 * long).max(THINNEST_SEEN_PIXELS);
                (far < 0.5 * long && (far * off.sin()).abs() < half && off.cos() > 0.0).then_some(c)
            }),
        }
    }
}

fn dabs(px: &mut [[u8; 3]], middle: (f32, f32), reach: f32, inside: impl Fn(f32, f32) -> Option<C>) { dabs_through(px, middle, reach, 1.0, inside) }

fn dabs_through(px: &mut [[u8; 3]], (cx, cy): (f32, f32), reach: f32, cover: f32, inside: impl Fn(f32, f32) -> Option<C>) {
    let (pw, ph) = (W * OUT, H * OUT);
    if cx < 0.0 || cy < 0.0 || cx >= pw as f32 || cy >= ph as f32 { return; }
    let wide = reach.ceil() as usize + 1;
    for y in (cy as usize).saturating_sub(wide)..(cy as usize + wide + 1).min(ph) { for x in (cx as usize).saturating_sub(wide)..(cx as usize + wide + 1).min(pw) {
        let (mut sum, mut hits) = ([0.0f32; 3], 0.0f32);
        for k in 0..16 {
            if let Some(c) = inside(x as f32 + (k % 4) as f32 * 0.25 + 0.125 - cx, y as f32 + (k / 4) as f32 * 0.25 + 0.125 - cy) { hits += 1.0; for (s, v) in sum.iter_mut().zip(c) { *s += v; } }
        }
        if hits > 0.0 { let q = &mut px[y * pw + x]; *q = lerp(q.map(f32::from), sum.map(|v| v / hits), cover * hits / 16.0).map(|v| v.clamp(0.0, 255.0) as u8); }
    } }
}

pub fn crawlers(g: &Ground, crawl: &Crawl, sec: f32, round_seconds: f32, px: &mut [[u8; 3]]) {
    let out = OUT as f32;
    for (n, c) in crawl.at(g.seed, sec, round_seconds) {
        let l = &crawl.lines[n];
        let long = (l.long_cells * out).max(1.8);
        let flat = c.up == (0.0, 0.0);
        let leg = 0.30 * long / (1.0 + 0.08 * l.pairs as f32);
        let off = if flat { (0.0, 0.0) } else { (c.up.0 * 0.55 * leg, c.up.1 * 0.55 * leg) };
        let middle = (c.x * out + off.0, c.y * out + off.1);
        let side = { let s = (-c.way.1, c.way.0); if s.0 * c.up.0 + s.1 * c.up.1 > 0.0 { (-s.0, -s.1) } else { s } };
        let i = at((c.x.max(0.0) as usize).min(W - 1), (c.y.max(0.0) as usize).min(H - 1));
        let light = 0.42 + 0.62 * g.light[i].min(1.0).max(1.0 - g.shut[i]);
        let tone = mul(lively(pigment(l.hue)), light);
        let legs = mul(tone, 0.5);
        dabs(px, middle, 0.5 * long + leg + 0.4 * long, |a, b| {
            let (u, v) = ((a * c.way.0 + b * c.way.1) / long, (a * side.0 + b * side.1) / long);
            if let Some(hue) = c.load.filter(|_| (u - 0.60).hypot(v + 0.10) < 0.19) { return Some(mul(lively(pigment(hue)), 1.25 * light)); }
            let part = ((u + 0.5) * l.parts as f32).clamp(0.0, l.parts as f32 - 0.001);
            let bulge = (1.0 - (2.0 * part.fract() - 1.0).sq()).max(0.0).sqrt();
            let grown = if l.parts > 5 { 1.0 } else { 0.75 + 0.5 * f32::from(part < 1.0) };
            if u.abs() < 0.5 && v.abs() < l.slim * grown * (0.35 + 0.65 * bulge) { return Some(mul(tone, 1.15 - 1.6 * (v + 0.5 * l.slim).abs())); }
            let reach = leg / long;
            let deep = if flat { v.abs() } else { v };
            if u.abs() > 0.5 || deep < 0.0 || deep > reach { return None; }
            let slot = (u + 0.42) / 0.84 * l.pairs as f32;
            let swing = 0.30 * (4.4 * c.walked / l.long_cells + 2.4 * slot.floor() + if v < 0.0 { 3.1 } else { 0.0 }).sin() * deep / reach;
            let from_leg = ((slot + swing).rem_euclid(1.0) - 0.5).abs() * 0.84 / l.pairs as f32;
            ((0.0..l.pairs as f32).contains(&slot) && from_leg * long < 0.34).then_some(legs)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vein_opens_no_wider_than_the_cord_it_meets_nor_than_its_limb() {
        for cells_wide in [0.8f32, 1.5, 3.0, 8.0, 20.0, 60.0] { for share in [0.0, 0.5, 1.0] {
            let (shut, open) = (main_vein_over_its_limb(cells_wide, share, 0.0), main_vein_over_its_limb(cells_wide, share, 1.0));
            assert!(open >= shut && open <= shut.max(0.6) && (open <= shut || open * cells_wide <= WIDEST_CORD_A_VEIN_MEETS_CELLS + 1e-4), "{cells_wide} cells, {share}: {shut} to {open}");
        } }
    }
}
