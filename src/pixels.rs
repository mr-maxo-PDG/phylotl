use crate::ground::{at, Cell, Ground, H, W};

pub const OUT: usize = 2;

pub type C = [f32; 3];

pub fn around(x: f32, y: f32) -> [(usize, f32); 4] {
    let (x, y) = ((x - 0.5).clamp(0.0, W as f32 - 1.001), (y - 0.5).clamp(0.0, H as f32 - 1.001));
    let (a, b) = (x as usize, y as usize);
    let (u, v) = (x - a as f32, y - b as f32);
    [(at(a, b), (1. - u) * (1. - v)), (at(a + 1, b), u * (1. - v)), (at(a, b + 1), (1. - u) * v), (at(a + 1, b + 1), u * v)]
}

pub fn mean(f: &[f32], q: &[(usize, f32); 4]) -> f32 { q.iter().map(|(i, w)| f[*i] * w).sum() }

pub fn figures(g: &Ground, tall: f32, px: &mut [[u8; 3]]) {
    let (pw, out) = (W * OUT, OUT as f32);
    let half = (tall * 0.16) as usize + 1;
    for cave in [false, true] {
        let fits = |x: usize, y: usize| {
            let i = at(x, y);
            g.solid(i) && !g.solid(i - W) && g.under[i - W] == cave && (y as f32) > tall + 4.0
                && (1..(tall as usize)).all(|d| [x - half, x, x + half].iter().all(|a| !g.solid(at(*a, y - d - 3)) && g.cell[at(*a, y - d)] != Cell::Water))
                && g.solid(at(x - half, y + 3)) && g.solid(at(x + half, y + 3))
        };
        let mut spots: Vec<(usize, usize, usize)> = vec![];
        for x in half + 2..W - half - 2 { for y in 4..H - 5 { if fits(x, y) { spots.push((x.abs_diff(W * 2 / 5), x, y)); break; } } }
        let Some(&(_, x, y)) = spots.iter().min() else { continue };
        let (fx, fy) = (x as f32, y as f32);
        for b in ((fy - tall - 1.0) * out) as usize..(fy * out) as usize { for a in ((fx - half as f32 * 1.6) * out) as usize..((fx + half as f32 * 1.6) * out) as usize {
            let (u, v) = ((a as f32 / out - fx) / tall, (fy - b as f32 / out) / tall);
            let head = (u / 0.075).hypot((v - 0.915) / 0.085) < 1.0;
            let trunk = (0.44..0.83).contains(&v) && u.abs() < 0.075 + 0.055 * ((v - 0.44) / 0.39);
            let legs = v < 0.46 && (u.abs() - 0.055).abs() < 0.036;
            let arms = (0.42..0.80).contains(&v) && (u.abs() - 0.155).abs() < 0.024;
            if head || trunk || legs || arms { let p = &mut px[b * pw + a]; *p = [p[0] / 5 + 190, p[1] / 5 + 190, p[2] / 5 + 184]; }
        } }
    }
}

pub fn png(px: &[[u8; 3]], w: usize, h: usize, s: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * s * 3 + 1) * h * s);
    for y in 0..h * s { raw.push(0); for x in 0..w * s { raw.extend_from_slice(&px[y / s * w + x / s]); } }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for v in &raw { a = (a + *v as u32) % 65521; b = (b + a) % 65521; }
    z.extend((b << 16 | a).to_be_bytes());
    let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |t: &[u8], d: &[u8]| {
        out.extend((d.len() as u32).to_be_bytes());
        let mut v = t.to_vec();
        v.extend(d);
        let c = !v.iter().fold(!0u32, |c, b| table[((c ^ *b as u32) & 255) as usize] ^ (c >> 8));
        out.extend(&v);
        out.extend(c.to_be_bytes());
    };
    let mut hd = ((w * s) as u32).to_be_bytes().to_vec();
    hd.extend(((h * s) as u32).to_be_bytes());
    hd.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &hd);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
