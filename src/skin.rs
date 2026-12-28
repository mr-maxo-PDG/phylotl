use crate::body::Body;
use crate::ground::{at, Ground};
use crate::law::{adapt, Powers, Rates};
use crate::organ::GUT;
use crate::walk::Walk;

const MOST_FORKS: u8 = 5;
const MOST_TWIGS: usize = 47;
const SHORTER_PER_FORK: f32 = 0.74;

#[derive(Clone, Debug)]
pub struct Twig { pub from: Option<usize>, pub turn: f32, pub long: f32, pub flux: f32, pub forks: u8 }

#[derive(Clone, Debug)]
pub struct Shoot { pub at: f32, pub twigs: Vec<Twig> }

#[derive(Clone, Debug, Default)]
pub struct Skin { pub shoots: Vec<Shoot>, pub stretch: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Stroke { pub from: (f32, f32), pub mid: (f32, f32), pub to: (f32, f32), pub wide: f32, pub thin: f32, pub parent: Option<usize>, pub last: bool }

struct Flows { crowded: f32, bitten: f32, strained_by_weather: f32, thrust: f32, light: Vec<f32> }

fn near(u: f32, middle: f32, wide: f32) -> f32 { (-((u - middle) / wide).sq()).exp() }

impl Flows {
    fn at(&self, u: f32, taste: f32) -> f32 {
        let light = self.light[((u * self.light.len() as f32) as usize).min(self.light.len() - 1)];
        1.1 * light * (1.0 - taste) + self.crowded * near(u, 0.32, 0.38) + 0.7 * self.thrust * (0.25 + u) + self.bitten + self.strained_by_weather
    }
}

impl Body {
    pub fn drawn_out(&self) -> f32 { self.walk.as_ref().map_or(0.5, |w| self.drawn_out_by(w)) }

    pub fn drawn_out_by(&self, w: &Walk) -> f32 { (0.55 * w.skin.stretch.min(1.0) + 0.60 * self.t.reach).min(1.0) }

    pub fn grow_skin(&mut self, g: &Ground, w: &mut Walk, r: &Rates, moved: f32) {
        w.skin.stretch = adapt(w.skin.stretch, moved / (2.2 * self.s.sqrt()), r.skin_gain, 1.0, r.skin_gain);
        self.grow_back_and_belly(w, r);
        let flows = self.flows(g, w, moved);
        self.grow_shoots(w, &flows, r);
    }

    fn flows(&self, g: &Ground, w: &Walk, moved: f32) -> Flows {
        let girth = w.trunk.iter().map(|i| self.n[*i as usize].r).sum::<f32>() / w.trunk.len() as f32;
        Flows {
            crowded: (girth / (1.3 * self.s) - 0.35).clamp(0.0, 1.0),
            bitten: self.guard,
            strained_by_weather: 0.6 * self.hardy,
            thrust: if w.swims { (moved / (2.0 * self.s.sqrt())).min(1.0) } else { 0.0 },
            light: w.trunk.iter().map(|i| { let n = &self.n[*i as usize]; g.light[at(n.x as usize, n.y as usize)].min(1.0) }).collect(),
        }
    }

    fn grow_back_and_belly(&mut self, w: &Walk, r: &Rates) {
        let (t, count) = (self.t, w.trunk.len());
        let neck_ends = w.limbs.iter().map(|l| l.at).fold(1.0, f32::min);
        let guts: Vec<f32> = w.trunk.iter().map(|i| self.n[*i as usize].inner.organ[GUT]).collect();
        for (j, i) in w.trunk.iter().enumerate() {
            let u = (j as f32 + 0.5) / count as f32;
            let muscle = w.limbs.iter().map(|l| (1.35 - l.at) * near(u, l.at, 0.07)).sum::<f32>() * 0.9 * t.stiff;
            let hump = 1.9 * (t.hoard + 0.5 * self.hardy - 0.35).max(0.0) * near(u, 0.15 + 0.7 * t.form.tip, 0.17);
            let gut = guts.iter().enumerate().map(|(k, o)| o.sqrt() * near(j as f32, k as f32, 1.6)).sum::<f32>() * 0.32;
            let sag = 0.5 * (1.0 - t.stiff) * (std::f32::consts::PI * u).sin();
            let on_neck = !w.limbs.is_empty() && u < 0.8 * neck_ends;
            let narrow = if j == 0 { 0.72 + 1.1 * self.jaw + 0.5 * w.eye } else if on_neck { 0.62 } else if u > 0.72 { 0.55 + 1.3 * t.form.tuft.sq() } else { 1.0 };
            let n = &mut self.n[*i as usize];
            n.back = adapt(n.back, ((0.85 + muscle + hump) * narrow).min(2.5), r.skin_gain, 1.0, r.skin_gain);
            n.belly = adapt(n.belly, ((0.80 + gut + sag) * narrow).min(2.0), r.skin_gain, 1.0, r.skin_gain);
        }
    }

    fn grow_shoots(&mut self, w: &mut Walk, flows: &Flows, r: &Rates) {
        let f = self.t.form;
        if w.skin.shoots.is_empty() {
            let many = 1 + ((1.0 - f.blade) * 13.0) as usize;
            let bud = Twig { from: None, turn: 0.0, long: 0.0, flux: 0.0, forks: 0 };
            w.skin.shoots = (0..many).map(|k| Shoot { at: (k as f32 + 0.5) / many as f32, twigs: vec![bud.clone()] }).collect();
        }
        let between_forks = self.s * (1.1 + 3.2 * self.t.reach);
        let lead = 0.5 + 0.55 * (f.coil - 0.5).abs();
        let mut kept = 0;
        for shoot in &mut w.skin.shoots {
            let habit = 0.65 + 0.35 * (shoot.at * (4.0 + 14.0 * f.beat) + 6.0 * f.tuft).sin();
            let whole = flows.at(shoot.at, self.t.taste) * habit;
            let mut born = vec![];
            for i in 0..shoot.twigs.len() {
                let from = shoot.twigs[i].from;
                let flux = from.map_or(whole, |p| {
                    let eldest = shoot.twigs.iter().position(|k| k.from == from) == Some(i);
                    shoot.twigs[p].flux * if eldest { lead } else { 1.0 - lead }
                });
                let childless = !shoot.twigs.iter().any(|k| k.from == Some(i));
                let twig = &mut shoot.twigs[i];
                twig.flux = flux;
                let room = between_forks * (0..twig.forks).fold(1.0, |l, _| l * SHORTER_PER_FORK);
                twig.long = (adapt(twig.long / self.s, flux, r.shoot_gain, 0.7, r.shoot_decay) * self.s).min(room);
                if childless && twig.long >= room && flux > r.shoot_forks && twig.forks < MOST_FORKS { born.push((i, twig.forks + 1)); }
            }
            let apart = 0.22 + 0.85 * f.spread;
            for (from, forks) in born {
                if shoot.twigs.len() + 2 > MOST_TWIGS { break; }
                for turn in [0.7 * apart, -1.1 * apart] { shoot.twigs.push(Twig { from: Some(from), turn, long: 0.0, flux: 0.0, forks }); }
            }
            kept += shoot.twigs.len();
        }
        self.store -= 0.05 * r.upkeep * kept as f32;
    }

    pub fn strokes(&self, w: &Walk, shoot: &Shoot, under: bool) -> Vec<Stroke> {
        let f = self.t.form;
        let last_part = w.trunk.len() - 1;
        let place = (shoot.at * w.trunk.len() as f32 - 0.5).clamp(0.0, last_part as f32);
        let (a, b) = (&self.n[w.trunk[place as usize] as usize], &self.n[w.trunk[(place as usize + 1).min(last_part)] as usize]);
        let t = place.fract();
        let mix = |p: f32, q: f32| p + (q - p) * t;
        let side = if under { -1.0 } else { 1.0 };
        let up = (side * mix(a.up.0, b.up.0), side * mix(a.up.1, b.up.1));
        let out = 0.8 * mix(a.r, b.r) * if under { mix(a.belly, b.belly) } else { mix(a.back, b.back) };
        let root = (mix(a.x, b.x) + up.0 * out, mix(a.y, b.y) + up.1 * out);
        let tailward = self.tailward(w, place as usize);
        let hand = if up.0 * tailward.1 - up.1 * tailward.0 > 0.0 { 1.0 } else { -1.0 };
        let sway = 0.10 * (w.walked * 0.5 / self.s - shoot.at * 7.0).sin();
        let first = up.1.atan2(up.0) + hand * (1.15 * (1.0 - f.lift) + sway);
        let bend = hand * 0.75 * (f.coil - 0.35);
        let mut strokes: Vec<Stroke> = vec![];
        let mut ways: Vec<f32> = vec![];
        for (i, twig) in shoot.twigs.iter().enumerate() {
            let (from, way) = twig.from.map_or((root, first), |p| (strokes[p].to, ways[p] + hand * twig.turn + 0.6 * sway));
            let half = 0.5 * twig.long;
            let mid = (from.0 + half * way.cos(), from.1 + half * way.sin());
            let bent = way + bend;
            let to = (mid.0 + half * bent.cos(), mid.1 + half * bent.sin());
            let last = !shoot.twigs.iter().any(|k| k.from == Some(i));
            let wide = self.s * (0.10 + 0.42 * twig.flux.min(1.2).sqrt());
            strokes.push(Stroke { from, mid, to, wide, thin: if last { 0.25 * wide } else { 0.75 * wide }, parent: twig.from, last });
            ways.push(bent);
        }
        strokes
    }

    pub fn tailward(&self, w: &Walk, j: usize) -> (f32, f32) {
        let j = j.min(w.trunk.len() - 2);
        let (a, b) = (&self.n[w.trunk[j] as usize], &self.n[w.trunk[j + 1] as usize]);
        (b.x - a.x, b.y - a.y)
    }

    pub fn point_up(&mut self, off_the_ground: Option<&[(f32, f32)]>) {
        let Some(w) = self.walk.take() else { return };
        let many = w.trunk.len() as f32;
        let middle = w.trunk.iter().map(|i| &self.n[*i as usize]).fold((0.0, 0.0), |a, n| (a.0 + n.x / many, a.1 + n.y / many));
        for j in 0..w.trunk.len() {
            let (x, y) = self.tailward(&w, j);
            let l = x.hypot(y).max(1e-3);
            let across = (y / l, -x / l);
            if w.manner == crate::walk::Manner::Rolls {
                let (x, y) = (self.n[w.trunk[j] as usize].x - middle.0, self.n[w.trunk[j] as usize].y - middle.1);
                let out = x.hypot(y).max(1e-3);
                self.n[w.trunk[j] as usize].up = (x / out, y / out);
                continue;
            }
            let sign = match off_the_ground {
                _ if w.swims => if across.1 <= 0.0 { 1.0 } else { -1.0 },
                Some(off) => {
                    let (l, off) = (off[j].0.hypot(off[j].1).max(1e-3), off[j]);
                    let off = (off.0 / l, off.1 / l);
                    let lies_along_the_ground = across.0 * off.0 + across.1 * off.1;
                    let up = (across.0 * lies_along_the_ground + off.0 * (1.0 - lies_along_the_ground.abs()), across.1 * lies_along_the_ground + off.1 * (1.0 - lies_along_the_ground.abs()));
                    let l = up.0.hypot(up.1).max(1e-3);
                    self.n[w.trunk[j] as usize].up = (up.0 / l, up.1 / l);
                    continue;
                }
                None => -w.side(),
            };
            self.n[w.trunk[j] as usize].up = (sign * across.0, sign * across.1);
        }
        self.walk = Some(w);
    }
}
