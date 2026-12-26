use crate::crawl::Crawl;
use crate::draw::{around, dot, lerp, mean, mul, pigment, shine, C, OUT};
use crate::ground::{at, Ground, H, W};
use crate::law::Powers;
use crate::rng::{hash, noise};
use crate::flow::Flow;
use crate::shed::Shed;
use crate::small::{Foliage, Tip};

const THINNEST_STROKE_CELLS: f32 = 0.15;
const LIVELINESS_OF_SMALL_COLOURS: f32 = 1.45;
const BEND_OVER_TALL: f32 = 0.16;
const GLOW_IN_THE_DARK: f32 = 0.9;
const LARGEST_HEAD_CELLS: f32 = 1.5;

fn lively(c: C) -> C {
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

pub fn sprigs(g: &Ground, glow: &[f32], sun: &[f32], push: &dyn Fn(f32) -> f32, o: &mut [C]) {
    let inks: Vec<(C, C)> = g.small.sorts.iter().map(|s| {
        let stem = lively(pigment(s.form.hue));
        (stem, lively(lerp(pigment((s.form.hue + 0.22 + 0.5 * s.form.beat).fract()), [250., 236., 206.], 0.30 * s.form.blade)))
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
        let place = |(x, y): (f32, f32)| {
            let high = -y;
            (s.x + s.tall * (-x * s.up.1 + high * s.up.0 + sway * high * high), s.y + s.tall * (x * s.up.0 + high * s.up.1))
        };
        let buried = |(x, y): (f32, f32)| !s.face && x > 0.0 && y > 0.0 && x < W as f32 && y < H as f32 && g.solid(at(x as usize, y as usize));
        for l in shape.links.iter().filter(|l| l.b.1 > -0.2 || !buried(place(l.b))) {
            let c = mul(lerp(stem, head, 0.35 * -l.b.1), own * (0.62 + 0.4 * -l.b.1));
            stroke(o, place(l.a), place(l.b), (l.r * s.tall).max(THINNEST_STROKE_CELLS), |up| shine(g, c, sky * (0.85 + 0.25 * up), lit * (0.35 + 0.65 * up.max(0.0))));
        }
        let size = (s.tall * sort.tip_over_tall).max(0.24).min(LARGEST_HEAD_CELLS);
        for (x, y, turn) in &shape.tips {
            let (px, py) = place((*x, *y));
            if *y < -0.2 && buried((px, py)) { continue; }
            let bright = shine(g, mul(head, own), sky, lit * 0.8);
            let turned = turn + s.up.0.atan2(-s.up.1);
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

pub fn curtains(g: &Ground, glow: &[f32], sun: &[f32], push: &dyn Fn(f32) -> f32, o: &mut [C]) {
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
        let place = |down: f32| {
            let u = down / s.long;
            let curl = CURL_OVER_LONG * s.long * (6.0 * u + 40.0 * s.luck).sin() * u;
            let swing = BEND_OVER_TALL * shared * push(s.x + 0.25 * down) * u * u * s.long.min(LONGEST_THAT_SWINGS_FREELY_CELLS);
            (s.x + curl + swing, s.y + down)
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

pub fn leaves(g: &Ground, glow: &[f32], sun: &[f32], push: &dyn Fn(f32) -> f32, o: &mut [C]) {
    for (n, Foliage { leaf, twigs }) in g.small.foliage.iter().enumerate() {
        let f = g.land.leaf();
        let hue = pigment(leaf.hue);
        let tone = lively([hue[0] * f[0], hue[1] * f[1], hue[2] * f[2]]);
        for (k, t) in twigs.iter().enumerate() {
            let h = |j: usize, s: i64| hash(g.seed ^ 0x531 ^ (n as u64) << 32, (k * 16 + j) as i64, s);
            let q = around(t.x.clamp(0.0, W as f32 - 1.0), t.y.clamp(0.0, H as f32 - 1.0));
            let (sky, lit) = (0.30 + 0.70 * mean(glow, &q), 0.25 + 0.75 * mean(sun, &q));
            for j in 0..(leaf.each + h(0, 9)) as usize {
                let long = leaf.long_cells * (0.55 + 0.75 * h(j, 0));
                let turn = t.turn + 2.6 * (h(j, 1) - 0.5) + 0.22 * push(t.x) * (0.6 + 0.8 * h(j, 6));
                let turn = turn.sin().atan2(turn.cos());
                let turn = turn + (std::f32::consts::FRAC_PI_2 - turn) * 0.55 * leaf.hang * f32::from(turn > -2.6);
                let depth = 0.55 + 0.5 * h(j, 2);
                let c = mul(lerp(tone, lively(pigment((leaf.hue + 0.12 * (h(j, 3) - 0.5)).clamp(0.0, 1.0))), 0.4), depth);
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

pub fn meals(g: &Ground, flow: &Flow, sec: f32, px: &mut [[u8; 3]]) {
    let out = OUT as f32;
    let (pw, ph) = (W * OUT, H * OUT);
    let mut full = vec![0.0f32; pw * ph];
    for c in &flow.cords {
        let t = &g.net.threads[c.thread];
        let long = (t.b.0 - t.a.0).hypot(t.b.1 - t.a.1) * out;
        let reach = (t.r * out).max(0.8);
        let wide = reach.ceil() as i64;
        for k in 0..=long.ceil() as usize {
            let u = (k as f32 / long.max(1.0)).min(1.0);
            let much = c.much * flow.fullness(t.kind, c.from_hub[0] + (c.from_hub[1] - c.from_hub[0]) * u, sec);
            if much < 0.03 { continue; }
            let (x, y) = ((t.a.0 + (t.b.0 - t.a.0) * u) * out, (t.a.1 + (t.b.1 - t.a.1) * u) * out);
            for dy in -wide..=wide { for dx in -wide..=wide {
                let (qx, qy) = (x as i64 + dx, y as i64 + dy);
                if qx < 0 || qy < 0 || qx >= pw as i64 || qy >= ph as i64 { continue; }
                let off = (qx as f32 + 0.5 - x).hypot(qy as f32 + 0.5 - y) / (reach + 0.5);
                let i = qy as usize * pw + qx as usize;
                full[i] = full[i].max(much * (1.0 - off * off));
            } }
        }
    }
    for (p, f) in px.iter_mut().zip(full) { if f > 0.0 { *p = p.map(|v| { let v = f32::from(v); (v * (1.0 + 0.75 * f) + 0.30 * f * (255.0 - v) * (v / 255.0)).min(255.0) as u8 }); } }
}

pub fn shed(g: &Ground, shed: &Shed, sec: f32, px: &mut [[u8; 3]]) {
    let out = OUT as f32;
    let tint = g.land.leaf();
    for (f, a) in shed.at(sec) {
        let light = 0.45 + 0.65 * g.light[at((a.x as usize).min(W - 1), (a.y as usize).min(H - 1))].min(1.0);
        let c = lively(pigment(f.hue));
        let c = mul([c[0] * tint[0], c[1] * tint[1], c[2] * tint[2]], light);
        let (dx, dy) = (a.turn.cos(), a.turn.sin());
        let long = 0.5 * f.long_cells * out * (0.4 + 0.6 * a.shown);
        let wide = (long * (0.25 + 0.35 * (1.7 * a.turn).sin().abs())).max(0.45);
        dabs(px, (a.x * out, a.y * out), long + 1.0, |x, y| (((x * dx + y * dy) / long).hypot((y * dx - x * dy) / wide) < 1.0).then_some(c));
    }
}

fn dabs(px: &mut [[u8; 3]], (cx, cy): (f32, f32), reach: f32, inside: impl Fn(f32, f32) -> Option<C>) {
    let (pw, ph) = (W * OUT, H * OUT);
    if cx < 0.0 || cy < 0.0 || cx >= pw as f32 || cy >= ph as f32 { return; }
    let wide = reach.ceil() as usize + 1;
    for y in (cy as usize).saturating_sub(wide)..(cy as usize + wide + 1).min(ph) { for x in (cx as usize).saturating_sub(wide)..(cx as usize + wide + 1).min(pw) {
        let (mut sum, mut hits) = ([0.0f32; 3], 0.0f32);
        for k in 0..16 {
            if let Some(c) = inside(x as f32 + (k % 4) as f32 * 0.25 + 0.125 - cx, y as f32 + (k / 4) as f32 * 0.25 + 0.125 - cy) { hits += 1.0; for (s, v) in sum.iter_mut().zip(c) { *s += v; } }
        }
        if hits > 0.0 { let q = &mut px[y * pw + x]; *q = lerp(q.map(f32::from), sum.map(|v| v / hits), hits / 16.0).map(|v| v.clamp(0.0, 255.0) as u8); }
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
