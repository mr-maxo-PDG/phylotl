use crate::body::{touching, Body, Life};
use crate::ear::{sides, Ear, Heard};
use crate::fly::{wingbeat, Flight, Flock, OFFERS};
use crate::ground::{at, Cell, Ground, H, N, W};
use crate::law::Powers;
use crate::motion::{speed_at, Motion};
use crate::rng::Rng;
use crate::sea::Sea;
use crate::shoal::Shoals;
use crate::tone::{bubble, hold, howl, lean, loudness, ring, shaped, thin, wait, Filter, Part, Wander, SAMPLES_PER_LOOK, RATE};
use crate::wind::{metres_per_cell, Wind};
use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::TAU;

struct Sort { name: &'static str, most_voices: usize, source_width_metres: f32 }

const SORTS: [Sort; 15] = [
    Sort { name: "breeze", most_voices: 5, source_width_metres: 1.0 },
    Sort { name: "leaves", most_voices: 26, source_width_metres: 0.8 },
    Sort { name: "stems", most_voices: 10, source_width_metres: 0.8 },
    Sort { name: "mouths", most_voices: 10, source_width_metres: 0.6 },
    Sort { name: "waves", most_voices: 14, source_width_metres: 1.0 },
    Sort { name: "falls", most_voices: 10, source_width_metres: 0.5 },
    Sort { name: "drips", most_voices: 30, source_width_metres: 0.3 },
    Sort { name: "pumps", most_voices: 8, source_width_metres: 0.4 },
    Sort { name: "limbs", most_voices: 40, source_width_metres: 0.3 },
    Sort { name: "creaks", most_voices: 10, source_width_metres: 0.6 },
    Sort { name: "wings", most_voices: 14, source_width_metres: 0.14 },
    Sort { name: "rain", most_voices: 16, source_width_metres: 0.9 },
    Sort { name: "breaks", most_voices: 24, source_width_metres: 0.8 },
    Sort { name: "bubbles", most_voices: 30, source_width_metres: 0.3 },
    Sort { name: "swims", most_voices: 24, source_width_metres: 0.5 },
];

pub const STEMS: [&str; SORTS.len()] = {
    let mut names = [""; SORTS.len()];
    let mut k = 0;
    while k < SORTS.len() { names[k] = SORTS[k].name; k += 1; }
    names
};
const BREEZE: usize = 0; const LEAVES: usize = 1; const STALKS: usize = 2; const MOUTHS: usize = 3; const WAVES: usize = 4; const FALLS: usize = 5;
const DRIPS: usize = 6; const PUMPS: usize = 7; const LIMBS: usize = 8; const CREAKS: usize = 9; const WINGS: usize = 10; const RAIN: usize = 11; const BREAKS: usize = 12; const BUBBLES: usize = 13; const SWIMS: usize = 14;
const MOST_VOICES_PER_STEM_OFF_THE_SCREEN: usize = 2;
const SHARE_HEARD_OF_WHAT_IS_OFF_THE_SCREEN: f32 = 0.3;
const FARTHEST_A_THING_ON_SCREEN_SOUNDS_OVER_THE_WIDTH_SHOWN: f32 = 0.2;
const SOUND_FADES_PAST_THE_EDGE_OVER_THE_WIDTH_SHOWN: f32 = 0.12;
const WIDTH_OF_FALLING_WATER_DRAWN_CELLS: f32 = 2.0;
const WIDTH_OF_A_FULL_FALL_OVER_THE_WIDTH_SHOWN: f32 = 0.012;
const FARTHEST_THE_CAMERA_STANDS_METRES: f32 = 9.0;
const THE_CAMERA_STANDS_BACK_BY_THIS_SHARE_OF_THE_WIDTH_SHOWN: f32 = 0.08;
const LOUDER_BECAUSE_THE_LISTENER_STANDS_BACK: f32 = 3.0;
const SHARE_OF_A_LOUDNESS_GAP_BETWEEN_SORTS_CLOSED: f32 = 0.5;
const WHAT_IS_SEEN_TO_HAPPEN_STANDS_OUT_BY: f32 = 2.2;
const NEVER_LIFTED_AS_NO_ONE_SEES_THEM_SOUND: [usize; 3] = [STALKS, MOUTHS, PUMPS];
const WATER_SOUNDS: [usize; 4] = [WAVES, FALLS, DRIPS, BUBBLES];
const SWIMMERS_OVER_THE_LOUDEST_WATER_SEEN: f32 = 0.708;
const LOUDEST_SWIMMERS_WITH_NO_WATER_HEARD: f32 = 0.0024;
const HEARD_ONLY_AS_SEPARATE_EVENTS: [usize; 4] = [DRIPS, LIMBS, BUBBLES, BREAKS];
const FRESH_BREEZE_METRES_PER_SECOND: f32 = 7.0;
const LANES: usize = 6;
const SHARE_OF_WIND_HEARD_AS_STEADY: f32 = 0.55;
const SHARE_OF_WIND_PITCH_THAT_HOLDS_STILL: f32 = 0.15;
const LOUDNESS_GROWS_WITH_WIND_SPEED_TO_THE: f32 = 1.2;
const EACH_NARROWER_EDGE_NEEDS_MORE_WIND_BY: f32 = 0.5;
const LOUDNESS_OF_A_FRESH_BREEZE_PLACE: f32 = 0.08;
const LOUDNESS_A_FRESH_BREEZE_PLACE_IS_PLAYED_AT: f32 = 0.086;
const SHARE_OF_QUIET_THAT_STAYS_QUIET: f32 = 0.65;
const LOUDER_THAN_USUAL_BEFORE_THE_EAR_EASES: f32 = 1.5;
const SHARE_OF_A_SUDDEN_SWELL_EASED: f32 = 0.7;
const LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND: f32 = 0.35;
const LEAST_SWELL_SEEN_CELLS: f32 = 0.5;
const LEAST_RUB_HEARD_METRES_PER_SECOND: f32 = 0.01;
const CELLS_ONE_VOICE_OF_STEPS_COVERS: usize = 40;
const SHARE_OF_LEAF_SOUND_THAT_IS_SMOOTH: f32 = 0.04;
const MOST_LEAF_CONTACTS_TOLD_APART_IN_A_SECOND: f32 = 22.0;
const ONE_CONTACT_IS_LOUDER_WHEN_FEW_SOUND_BY: f32 = 2.5;
const AIR_HEARD_WHERE_NOTHING_MOVES: f32 = 0.3;
const SHARE_OF_THE_WIDTH_SHOWN_AT_WHICH_A_BODY_IS_CLOSE: f32 = 0.05;
const SHARE_OF_A_TRICKLE_THAT_HISSES: f32 = 0.2;

pub struct World<'a> { pub g: &'a Ground, pub life: &'a Life, pub flock: &'a Flock, pub flight: &'a Flight, pub wind: &'a Wind, pub motion: &'a Motion, pub sea: Option<&'a Sea>, pub shoals: Option<&'a Shoals>, pub given: &'a [Given], pub shown: Shown }

#[derive(Clone, Copy, Debug)]
pub struct Shown { pub left: f32, pub top: f32, pub wide: f32, pub high: f32 }

impl Shown {
    pub fn whole() -> Self { Shown { left: 0.0, top: 0.0, wide: W as f32, high: H as f32 } }

    fn share_in_view(&self, x: f32, y: f32) -> f32 {
        let past = (self.left - x).max(x - self.left - self.wide).max(self.top - y).max(y - self.top - self.high).max(0.0);
        (1.0 - past / (SOUND_FADES_PAST_THE_EDGE_OVER_THE_WIDTH_SHOWN * self.wide)).clamp(0.0, 1.0)
    }

    fn holds(&self, x: f32, y: f32) -> bool { x >= self.left && y >= self.top && x <= self.left + self.wide && y <= self.top + self.high }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives { Rock { hard: f32 }, Fluid, Front { full: f32 } }

#[derive(Clone, Copy, Debug)]
pub struct Given { pub sec: f32, pub x: f32, pub y: f32, pub what: Gives, pub cells: f32, pub cells_per_second: f32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight { Drawn, Air, Unseen }

#[derive(Clone, Copy, Debug)]
pub struct Share { pub stem: usize, pub x: f32, pub y: f32, pub metres: f32, pub power: f32, pub sight: Sight }

#[derive(Clone, Debug)]
enum Kind {
    Edge { rough: f32, open: f32, moves: f32 },
    Leaf { mass: f32, long: f32, dry: f32, open: f32, speeds: Vec<f32> },
    Stalk { thick: f32, run: f32, open: f32, seen: f32 },
    Mouth { hz: [f32; 3], wide: f32, open: f32, sharp: f32 },
    Wave { high: f32, every: f32, steep: f32, loose: bool, shore: bool },
    Fall { drop: f32, flow: f32, pool: bool },
    Drip { every: f32, seen_landing_first: f32, drop: f32, pool: bool, hard: f32, bead: f32 },
    Pump { hz: f32, wide: f32, phase: f32, close: f32 },
    Steps { steps: Vec<Step> },
    Rub { s: f32, loose: bool, speeds: Vec<f32> },
    Creak { load: f32, thick: f32, tall: f32 },
    Wing { who: usize },
    Rain { onto: Onto, rain: Rainfall, wide_metres: f32 },
    Breaks { given: Vec<Given> },
    Pops { first: f32, every: f32, radius: f32 },
    Swim { who: usize },
}

#[derive(Clone, Copy, Debug)]
struct Step { sec: f32, force: f32, wide_metres: f32, metres_per_second: f32, drags: bool, onto: Underfoot }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Underfoot { Water, Leaves, Loose, Rock { hard: f32 } }

#[derive(Clone, Copy, Debug)]
enum Onto { Pool, Stone { hard: f32 }, Soil, Leaf { long_metres: f32 } }

#[derive(Clone, Copy, Debug)]
struct Rainfall { drop_millimetres: f32, metres_per_second: f32, drops_per_square_metre_second: f32 }

impl Rainfall {
    fn of(g: &Ground) -> Option<Self> {
        let mm_per_hour = g.day.falls_mm_per_hour * (1.0 - g.day.falls_as_snow);
        if mm_per_hour < 0.02 { return None; }
        let drop_millimetres = 1.1 * mm_per_hour.powf(0.21);
        let metres_per_second = (9.65 - 10.3 * (-0.6 * drop_millimetres).exp()).max(1.0) * g.land.gravity().sqrt();
        let drop_cubic_millimetres = 0.5236 * drop_millimetres.cube();
        Some(Rainfall { drop_millimetres, metres_per_second, drops_per_square_metre_second: mm_per_hour * 1e6 / 3600.0 / drop_cubic_millimetres })
    }

    fn strike(&self) -> f32 { (self.drop_millimetres / 1.5).powf(1.5) * self.metres_per_second / 5.0 }

    fn loud(&self, wide_metres: f32) -> f32 { 0.006 * self.strike() * (self.drops_per_square_metre_second * wide_metres).sqrt() }
}

#[derive(Clone, Debug)]
pub struct Voice { pub stem: usize, pub x: f32, pub y: f32, loud: f32, kind: Kind }

pub struct Take { pub dry: Vec<[f32; 2]>, pub wet: Vec<f32>, pub shares: Vec<Share> }

#[derive(Default, Clone, Copy)]
struct Heap { sum: f32, x: f32, y: f32, a: f32, b: f32, c: f32 }
impl Heap {
    fn add(&mut self, w: f32, x: f32, y: f32, a: f32, b: f32, c: f32) {
        self.sum += w; self.x += w * x; self.y += w * y; self.a += w * a; self.b += w * b; self.c += w * c;
    }
    fn mean(&self) -> Heap { let s = self.sum.max(1e-9); Heap { sum: self.sum, x: self.x / s, y: self.y / s, a: self.a / s, b: self.b / s, c: self.c / s } }
}

fn spot(x: f32, y: f32) -> usize { at((x.max(1.0) as usize).min(W - 2), (y.max(1.0) as usize).min(H - 2)) }

impl<'a> World<'a> {
    pub fn of(g: &'a Ground, life: &'a Life, flock: &'a Flock, flight: &'a Flight, wind: &'a Wind, motion: &'a Motion) -> Self { World { g, life, flock, flight, wind, motion, sea: None, shoals: None, given: &[], shown: Shown::whole() } }
}

fn air_heard_where(moves: f32) -> f32 { AIR_HEARD_WHERE_NOTHING_MOVES + (1.0 - AIR_HEARD_WHERE_NOTHING_MOVES) * moves }


impl World<'_> {
    pub fn voices(&self) -> Vec<Voice> {
        let mut v = vec![];
        self.edges(&mut v);
        self.growth(&mut v);
        self.mouths(&mut v);
        self.water(&mut v);
        self.drops(&mut v);
        self.bodies(&mut v);
        self.breaks(&mut v); self.bubbles(&mut v); self.swims(&mut v);
        self.rain(&mut v);
        let m = metres_per_cell(self.g);
        for (who, f) in self.flock.flyers.iter().enumerate() {
            let s = &self.flock.sites[f.home];
            v.push(Voice { stem: WINGS, x: s.x, y: s.y, loud: wing_level(f.s, m), kind: Kind::Wing { who } });
        }
        v
    }

    fn edges(&self, v: &mut Vec<Voice>) {
        const WIDE: usize = 72;
        let g = self.g;
        let top: Vec<usize> = (0..W).map(|x| (0..H).find(|y| g.cell[at(x, *y)] != Cell::Air).unwrap_or(H)).collect();
        for x0 in (0..W).step_by(WIDE) {
            let xs: Vec<usize> = (x0..(x0 + WIDE).min(W - 1)).filter(|x| top[*x] > 2 && top[*x] < H).collect();
            if xs.len() < 12 { continue; }
            let climb = xs.iter().map(|x| top[*x].abs_diff(top[x + 1]).min(12)).sum::<usize>() as f32 / xs.len() as f32;
            let hard = xs.iter().map(|x| if g.cell[at(*x, top[*x])] == Cell::Water { 0.0 } else { g.hard[at(*x, top[*x])] }).sum::<f32>() / xs.len() as f32;
            let open = xs.iter().map(|x| 1.0 - g.shut[at(*x, top[*x] - 1)]).sum::<f32>() / xs.len() as f32;
            let rough = (0.25 + 0.45 * hard + 0.3 * climb.min(1.5)).min(1.2);
            let y = xs.iter().map(|x| top[*x]).sum::<usize>() as f32 / xs.len() as f32;
            v.push(Voice { stem: BREEZE, x: x0 as f32 + WIDE as f32 * 0.5, y: y - 6.0, loud: 0.10 * open, kind: Kind::Edge { rough, open, moves: self.moves_between(x0 as f32, (x0 + WIDE) as f32) } });
        }
    }

    fn moves_between(&self, left: f32, right: f32) -> f32 {
        let parts: Vec<(usize, usize, f32)> = self.life.bodies.iter().enumerate().filter(|(_, b)| b.alive && b.walk.is_none())
            .flat_map(|(who, b)| b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air && (left..right).contains(&n.x)).map(move |(node, _)| (who, node, 1.0))).collect();
        self.how_much_moves(&parts)
    }

    fn how_much_moves(&self, parts: &[(usize, usize, f32)]) -> f32 {
        let speeds = if parts.is_empty() { vec![] } else { self.motion.mean_speeds(parts) };
        let usual = speeds.iter().sum::<f32>() / speeds.len().max(1) as f32;
        (usual / LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND).min(1.0).sqrt()
    }

    fn breaks(&self, v: &mut Vec<Voice>) {
        let mut near: BTreeMap<(usize, usize), Vec<Given>> = BTreeMap::new();
        for e in self.given { near.entry((e.x.max(0.0) as usize / CELLS_ONE_VOICE_OF_STEPS_COVERS, e.y.max(0.0) as usize / CELLS_ONE_VOICE_OF_STEPS_COVERS)).or_default().push(*e); }
        for given in near.into_values() {
            let many = given.len() as f32;
            let (x, y) = given.iter().fold((0.0, 0.0), |s, e| (s.0 + e.x / many, s.1 + e.y / many));
            let loud = given.iter().map(|e| self.blow(e)).fold(0.0, f32::max);
            v.push(Voice { stem: BREAKS, x, y, loud, kind: Kind::Breaks { given } });
        }
    }

    fn blow(&self, e: &Given) -> f32 {
        let m = metres_per_cell(self.g);
        if matches!(e.what, Gives::Front { .. }) { return 0.2; }
        (1.2 * (e.cells.max(0.0).sqrt() * m).powf(0.8) * (e.cells_per_second * m).max(0.05).sqrt()).min(0.8)
    }

    fn breaking(&self, e: &Given, o: &mut [f32], rng: &mut Rng) {
        let wide_metres = e.cells.max(0.0).sqrt() * metres_per_cell(self.g);
        let force = self.blow(e);
        match e.what {
            Gives::Rock { hard } => {
                let thud = (95.0 * (wide_metres / 0.10).max(0.05).powf(-0.45)).clamp(32.0, 420.0);
                ring(o, e.sec, force, thud, (2.6 / thud).min(0.08), 0.45, -0.15, rng);
                ring(o, e.sec, 0.7 * force, (2.8 * thud).min(900.0), 1.6 / thud, 0.75, -0.10, rng);
                for _ in 0..(8.0 + 50.0 * wide_metres).min(60.0) as usize {
                    ring(o, e.sec + 0.6 * rng.unit().sq(), 0.60 * force * rng.unit().sq(), (420.0 + 700.0 * hard) * (0.5 + 1.2 * rng.unit()), 0.003 + 0.004 * rng.unit(), 0.95, 0.0, rng);
                }
            }
            Gives::Front { .. } => {}
            Gives::Fluid => {
                const BUBBLES_FROM_ONE_CELL: f32 = 3.0;
                const MOST_BUBBLES: f32 = 80.0;
                const LOUDNESS_OF_ONE_AT_A_METRE_PER_SECOND: f32 = 0.13;
                const SECONDS_IT_GOES_ON: f32 = 0.25;
                let wanted = BUBBLES_FROM_ONE_CELL * e.cells.max(0.0);
                let many = wanted.min(MOST_BUBBLES);
                let one = LOUDNESS_OF_ONE_AT_A_METRE_PER_SECOND * (e.cells_per_second * metres_per_cell(self.g)).clamp(0.05, 4.0).sqrt() * (wanted / many.max(1e-6)).sqrt();
                for _ in 0..many.round() as usize {
                    let r = 0.0022 * (1.0 - 0.99 * rng.unit()).powf(-0.62).min(8.0);
                    bubble(o, e.sec + SECONDS_IT_GOES_ON * rng.unit(), one * rng.unit().sq(), r, 0.04 + 0.10 * rng.unit(), rng);
                }
            }
        }
    }

    fn front(&self, given: &[Given], seed: u64, o: &mut [f32]) {
        const SECONDS_ONE_STEP_IS_HEARD: f32 = 0.22;
        const SECONDS_A_STEP_TAKES_TO_RISE: f32 = 0.04;
        const FRONT_OF_USUAL_SIZE: f32 = 0.22;
        const THREAD_FILLED_IN_A_SECOND_AT_THAT_VOICE_METRES: f32 = 12.0;
        const LOUDNESS_GROWS_WITH_WHAT_RUNS_OUT_TO_THE: f32 = 0.4;
        let m = metres_per_cell(self.g);
        let steps: Vec<(f32, f32, f32)> = given.iter().filter_map(|e| if let Gives::Front { full } = e.what { Some((e.sec, full.clamp(0.0, 1.0), (e.cells_per_second * m / THREAD_FILLED_IN_A_SECOND_AT_THAT_VOICE_METRES).clamp(0.0, 25.0).powf(LOUDNESS_GROWS_WITH_WHAT_RUNS_OUT_TO_THE))) } else { None }).collect();
        if steps.is_empty() { return; }
        let mut slow = Wander::new(seed ^ 0xF7, 1.1);
        shaped(o, seed ^ 0xF6, Part::Low, 0.9, move |sec| {
            let (mut near, mut full, mut much) = (0.0f32, 0.0f32, 0.0f32);
            for (at, f, q) in &steps { let since = sec - at; let k = if since < 0.0 { 0.0 } else { (since / SECONDS_A_STEP_TAKES_TO_RISE).min(1.0) * (1.0 - since / SECONDS_ONE_STEP_IS_HEARD).max(0.0) }; near += k; full += k * f; much = much.max(k * q); }
            let full = full / near.max(1e-6);
            (FRONT_OF_USUAL_SIZE * full * much * (1.0 + 0.2 * slow.next()).max(0.2), 170.0 + 230.0 * full)
        });
    }

    fn swims(&self, v: &mut Vec<Voice>) {
        const SHORTEST_HEARD_METRES: f32 = 0.05;
        let Some(shoals) = self.shoals else { return };
        let m = metres_per_cell(self.g);
        for (who, s) in shoals.at(0.5 * crate::wind::ROUND_SECONDS).iter().enumerate() {
            let long_metres = shoals.each[who].long * m;
            if long_metres > SHORTEST_HEARD_METRES && self.shown.share_in_view(s.x, s.y) > 0.0 { v.push(Voice { stem: SWIMS, x: s.x, y: s.y, loud: stroke_loudness(long_metres, s.vx.hypot(s.vy) * m), kind: Kind::Swim { who } }); }
        }
    }

    fn swim(&self, ear: &Ear, voice: &Voice, who: usize, seed: u64, secs: f32, dry: &mut [[f32; 2]], wet: &mut [f32]) {
        const LOOKS_A_SECOND: f32 = 15.0;
        const SHARE_OF_LOUDNESS_LEFT_BETWEEN_STROKES: f32 = 0.12;
        const SHARE_HEARD_ABOVE_THE_WATER: f32 = 0.4;
        const HIGHEST_HEARD_ABOVE_THE_WATER_HZ: f32 = 1200.0;
        let Some(shoals) = self.shoals else { return };
        let (one, m) = (shoals.each[who], ear.m);
        let line = &shoals.lines[one.line];
        let long_metres = one.long * m;
        let out_of_the_water = self.g.cell[spot(ear.x, ear.y)] != Cell::Water;
        let track: Vec<(Heard, f32, f32)> = (0..=(secs * LOOKS_A_SECOND).ceil() as usize).map(|k| {
            let s = shoals.at(k as f32 / LOOKS_A_SECOND)[who];
            let mut h = self.reaches(ear, &Voice { x: s.x, y: s.y, ..voice.clone() });
            let in_view = self.shown.share_in_view(s.x, s.y);
            h = Heard { gain: in_view * h.gain, room: in_view * h.room, ..h };
            if out_of_the_water { h = Heard { gain: SHARE_HEARD_ABOVE_THE_WATER * h.gain, room: SHARE_HEARD_ABOVE_THE_WATER * h.room, cut: h.cut.min(HIGHEST_HEARD_ABOVE_THE_WATER_HZ), ..h }; }
            (h, s.vx.hypot(s.vy) * m, s.strokes)
        }).collect();
        let at = |sec: f32| { let k = (sec * LOOKS_A_SECOND).clamp(0.0, track.len() as f32 - 1.001); (track[k as usize], track[(k as usize + 1).min(track.len() - 1)], k.fract()) };
        let tail_behind = TAU / line.wave_over_long();
        let tone = (420.0 * (long_metres / 0.1).powf(-0.4)).clamp(60.0, 900.0);
        let mut mono = vec![0.0f32; dry.len()];
        shaped(&mut mono, seed, Part::Mid, 0.8, |sec| {
            let (a, b, t) = at(sec);
            let swept = (TAU * (a.2 + (b.2 - a.2) * t + one.luck) - tail_behind).cos().sq();
            let stroke = SHARE_OF_LOUDNESS_LEFT_BETWEEN_STROKES + (1.0 - SHARE_OF_LOUDNESS_LEFT_BETWEEN_STROKES) * swept;
            (stroke_loudness(long_metres, a.1 + (b.1 - a.1) * t) * stroke, tone * (0.8 + 0.5 * swept))
        });
        thin_above(&mut mono, track.iter().map(|k| k.0.cut).fold(f32::MAX, f32::min));
        for (i, x) in mono.iter().enumerate() {
            let (a, b, t) = at(i as f32 / RATE as f32);
            let mix = |f: fn(&Heard) -> f32| f(&a.0) + (f(&b.0) - f(&a.0)) * t;
            let (left, right) = sides(mix(|h| h.side));
            let gain = mix(|h| h.gain);
            dry[i][0] += x * left * gain;
            dry[i][1] += x * right * gain;
            wet[i] += x * mix(|h| h.room);
        }
    }

    fn bubbles(&self, v: &mut Vec<Voice>) {
        let Some(sea) = self.sea else { return };
        let m = metres_per_cell(self.g);
        let round = if self.wind.round_seconds > 0.0 { self.wind.round_seconds } else { crate::wind::ROUND_SECONDS };
        for b in sea.bubbles.iter().filter(|b| b.to >= 2.0 && self.g.cell[spot(b.x, b.to - 1.5)] == Cell::Air) {
            let (first, every) = b.first_and_every(round);
            v.push(Voice { stem: BUBBLES, x: b.x, y: b.to - 1.0, loud: 0.035 * b.r / 0.3, kind: Kind::Pops { first: (first + b.seconds_to_the_top()).rem_euclid(every), every, radius: b.r * m } });
        }
    }

    fn rain(&self, v: &mut Vec<Voice>) {
        const WIDE: usize = 48;
        let (g, m) = (self.g, metres_per_cell(self.g));
        let Some(rain) = Rainfall::of(g) else { return };
        let mut struck: BTreeMap<(usize, usize, u8), Heap> = BTreeMap::new();
        for i in W..N {
            let open = 1.0 - g.shut[i - W];
            if g.cell[i] == Cell::Air || g.cell[i - W] != Cell::Air || open < 0.5 { continue; }
            let kind = match g.cell[i] { Cell::Water => 0, Cell::Loose => 1, _ => 2 };
            struck.entry((i % W / WIDE, i / W / WIDE, kind)).or_default().add(open, (i % W) as f32, (i / W) as f32 - 1.0, g.hard[i], 0.0, 0.0);
        }
        for ((_, _, kind), h) in struck {
            let (h, wide_metres) = (h.mean(), h.sum * m);
            let onto = match kind { 0 => Onto::Pool, 1 => Onto::Soil, _ => Onto::Stone { hard: h.a } };
            v.push(Voice { stem: RAIN, x: h.x, y: h.y, loud: rain.loud(wide_metres), kind: Kind::Rain { onto, rain, wide_metres } });
        }
    }

    fn growth(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let mut leaf: BTreeMap<(usize, usize, i32), Heap> = BTreeMap::new();
        let mut borne_by: BTreeMap<(usize, usize, i32), Vec<(usize, usize, f32)>> = BTreeMap::new();
        for (who, b) in self.life.bodies.iter().enumerate().filter(|(_, b)| b.alive) {
            let (f, dry) = (b.t.form, ((b.price[1] - 1.0) / 0.9).clamp(0.0, 1.0));
            let big = (0.55 + 2.6 * f.blade * f.blade) * (1.0 - 0.5 * dry) * if f.tuft > 0.6 { 1.5 } else { 1.0 };
            let mut bare = Heap::default();
            for (node, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air) {
                let i = spot(n.x, n.y);
                if g.cell[i] != Cell::Air { continue; }
                let open = 1.0 - g.shut[i];
                if b.t.taste < 0.62 && n.light > n.dead && n.light > 0.004 && n.fringe > 0.06 && n.r <= 1.5 * n.s {
                    let long = 0.62 * 1.15 * (1.5 + 2.6 * n.fringe) * n.s.powf(if n.s > 1.0 { 0.45 } else { 0.85 }) * big * (0.75 + 0.75 * b.t.reach) * m;
                    let w = n.fringe * n.s.powf(1.2);
                    let group = (n.x as usize / 54, n.y as usize / 54, long.log2().floor() as i32);
                    borne_by.entry(group).or_default().push((who, node, w));
                    leaf.entry(group).or_default().add(w, n.x, n.y, long, 0.35 * dry + 0.65 * b.t.stiff, open);
                } else if n.run > 0.0 { bare.add(2.0 * n.s * m, n.x, n.y, 2.0 * n.r * m, open, 0.0); }
            }
            let h = bare.mean();
            if h.sum > 0.3 && b.t.stiff > 0.2 {
                let parts: Vec<(usize, usize, f32)> = b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air).map(|(node, _)| (who, node, 1.0)).collect();
                let seen = air_heard_where(self.how_much_moves(&parts));
                v.push(Voice { stem: STALKS, x: h.x, y: h.y, loud: 0.035 * seen * h.sum.sqrt() * h.b, kind: Kind::Stalk { thick: h.a, run: h.sum, open: h.b, seen } });
            }
        }
        for i in 4 * W..N - W {
            if g.film[i] < 0.12 || g.cell[i - W] != Cell::Air || g.shut[i - W] > 0.6 { continue; }
            leaf.entry((i % W / 54, i / W / 54, -99)).or_default().add(0.05 * g.film[i], (i % W) as f32, (i / W) as f32 - 1.0, 0.7 * m, 0.45, 1.0 - g.shut[i - W]);
        }
        let rain = Rainfall::of(g);
        for (group, h) in leaf.iter().map(|(k, h)| (k, h.mean())).filter(|(_, h)| h.sum > 0.15 && h.c > 0.05) {
            if let Some(rain) = rain.filter(|_| h.c > 0.5 && h.a > 1.5 * m) {
                let wide_metres = (h.sum * h.a).min(54.0 * m);
                v.push(Voice { stem: RAIN, x: h.x, y: h.y, loud: rain.loud(wide_metres), kind: Kind::Rain { onto: Onto::Leaf { long_metres: h.a }, rain, wide_metres } });
            }
            let speeds = borne_by.get(group).map_or_else(Vec::new, |parts| self.motion.mean_speeds(parts));
            v.push(Voice { stem: LEAVES, x: h.x, y: h.y, loud: 0.045 * h.sum.sqrt() * h.c, kind: Kind::Leaf { mass: h.sum, long: h.a, dry: h.b, open: h.c, speeds } });
        }
    }

    fn mouths(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let hollow = |i: usize| g.cell[i] == Cell::Air && g.under[i];
        let mut part = vec![0u32; N];
        let mut size = vec![0u32];
        for i in W..N - W {
            if part[i] != 0 || !hollow(i) { continue; }
            let id = size.len() as u32;
            let (mut line, mut count) = (VecDeque::from([i]), 0);
            part[i] = id;
            while let Some(a) = line.pop_front() {
                count += 1;
                for n in [a - 1, a + 1, a - W, a + W] { if n >= W && n < N - W && part[n] == 0 && hollow(n) { part[n] = id; line.push_back(n); } }
            }
            size.push(count);
        }
        let mut lips: BTreeMap<(u32, usize, usize), Heap> = BTreeMap::new();
        for i in W..N - W {
            if part[i] == 0 { continue; }
            if let Some(o) = [i - 1, i + 1, i - W, i + W].into_iter().find(|n| g.cell[*n] == Cell::Air && !g.under[*n]) {
                lips.entry((part[i], i % W / 40, i / W / 40)).or_default().add(1.0, (i % W) as f32, (i / W) as f32, 1.0 - g.shut[o], 0.0, 0.0);
            }
        }
        for ((id, _, _), h) in lips {
            let (h, area, wide) = (h.mean(), size[id as usize] as f32 * m * m, h.sum * m);
            if size[id as usize] < 60 || h.sum < 3.0 { continue; }
            let low = 54.6 * (wide / (area * (0.12 + 0.6 * wide))).sqrt();
            let sharp = (2.0 + 5.0 * area.sqrt() / wide).min(11.0);
            v.push(Voice { stem: MOUTHS, x: h.x, y: h.y, loud: 0.17 * h.a * (sharp / 11.0), kind: Kind::Mouth { hz: [low, low * 2.63, low * 4.41], wide, open: h.a, sharp } });
        }
        for x in (3..W - 3).step_by(2) { for y in 4..H - 40 {
            let i = at(x, y);
            if g.cell[i] != Cell::Rock || g.cell[i - W] != Cell::Air || g.under[i - W] || g.k[i] <= 0.03 { continue; }
            let deep = (0..40).take_while(|d| g.k[i + d * W] > 0.03 && g.cell[i + d * W] == Cell::Rock).count() as f32 * m;
            if deep < 0.09 { continue; }
            let hz = 343.0 / (4.0 * deep);
            v.push(Voice { stem: MOUTHS, x: x as f32, y: y as f32, loud: 0.03, kind: Kind::Mouth { hz: [hz, hz * 3.02, hz * 5.05], wide: m, open: 1.0 - g.shut[i - W], sharp: 9.0 } });
        } }
    }

    fn water(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let pull = 9.81 * g.land.gravity();
        for y in 2..H - 2 {
            let mut x = 0;
            while x < W {
                let top = |x: usize| g.cell[at(x, y)] == Cell::Water && g.cell[at(x, y - 1)] == Cell::Air;
                if !top(x) { x += 1; continue; }
                let a = x;
                while x < W && top(x) { x += 1; }
                let (long, out) = ((x - a) as f32, (a == 0) as u8 + (x == W) as u8);
                let open = (a..x).map(|q| 1.0 - g.shut[at(q, y - 1)]).sum::<f32>() / long;
                if long < 5.0 || open < 0.15 { continue; }
                let fetch = long * m * (1.0 + out as f32);
                let blow = (FRESH_BREEZE_METRES_PER_SECOND * 0.62 * self.wind.force * open).max(1e-3);
                let deep = |q: usize| (0..H - y).take_while(|d| g.cell[at(q, y + d)] == Cell::Water).count() as f32;
                let floor = (0..5).map(|k| deep(a + (x - a - 1) * k / 4)).fold(0.0, f32::max) * m;
                let high = if self.wind.force > 0.0 { (0.0016 * blow * (fetch / pull).sqrt()).min(0.55 * floor.max(m)).min(0.045 * long * m * (1.0 + out as f32)) } else { 0.0 };
                if high < 5e-4 { continue; }
                let every = (blow / (3.5 * pull) * (pull * fetch / blow.sq()).powf(0.33)).clamp(0.28, 9.0);
                let loud = 0.75 * high.powf(0.62);
                for (end, dir) in [(a, 1i64), (x - 1, -1i64)] {
                    if (dir == 1 && a == 0) || (dir == -1 && x == W) { continue; }
                    let reach = (long as usize / 2).clamp(1, 14);
                    let steep = (deep((end as i64 + dir * reach as i64) as usize) / reach as f32).min(1.6) / 1.6;
                    let bank = spot(end as f32 - dir as f32, y as f32 + 1.0);
                    v.push(Voice { stem: WAVES, x: end as f32 + dir as f32 * 3.0, y: y as f32, loud, kind: Kind::Wave { high, every, steep, loose: g.cell[bank] == Cell::Loose, shore: true } });
                }
                for q in 0..(long / 150.0) as usize {
                    let x = a as f32 + long * (q as f32 + 0.5) / (long / 150.0).floor();
                    v.push(Voice { stem: WAVES, x, y: y as f32, loud: 0.35 * loud, kind: Kind::Wave { high, every: every * 0.9, steep: 0.5, loose: false, shore: false } });
                }
            }
        }
        let mut line = 0;
        while line < g.fall.len() {
            let from = line;
            while line + 1 < g.fall.len() && g.fall[line].0.abs_diff(g.fall[line + 1].0) <= 1 && g.fall[line + 1].1 >= g.fall[line].1 && g.fall[line + 1].1 - g.fall[line].1 <= 5 { line += 1; }
            line += 1;
            let run = &g.fall[from..line];
            let (fx, fy) = run[0];
            let near = (0..9).flat_map(|d| [at(fx.saturating_sub(d), fy), at((fx + d).min(W - 1), fy)]).map(|i| g.flux[i]).fold(0.0, f32::max);
            let as_wide_as_drawn = (WIDTH_OF_FALLING_WATER_DRAWN_CELLS / (WIDTH_OF_A_FULL_FALL_OVER_THE_WIDTH_SHOWN * self.shown.wide)).min(1.0).sqrt();
            let flow = (near * 140.0).clamp(0.0, 1.0) * (0.35 + 0.9 * g.land.wet) * as_wide_as_drawn;
            if flow <= 0.0 { continue; }
            let mut k = 0;
            while k < run.len() {
                let top = k;
                while k + 1 < run.len() && run[k + 1].0 == run[k].0 { k += 1; }
                let drop = (run[k].1 - run[top].1) as f32 * m;
                let end = at(run[k].0, (run[k].1 + 1).min(H - 1));
                let pool = g.cell[end] == Cell::Water;
                if drop > 1.5 * m { v.push(Voice { stem: FALLS, x: run[k].0 as f32, y: run[k].1 as f32, loud: 0.13 * flow * (0.3 + drop).sqrt(), kind: Kind::Fall { drop, flow, pool } }); }
                k += 1;
            }
        }
    }

    fn drops(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        for (n, e) in g.seep.exits.iter().enumerate() {
            let d = e.dripping(g.seed, n, self.wind.round_seconds, 9.8 * g.land.gravity() / m);
            let end = spot(e.x, e.floor + 1.0);
            let drop = (e.floor - e.ceiling) * m;
            v.push(Voice { stem: DRIPS, x: e.x, y: e.floor - 1.0, loud: 0.17 * drop.min(4.0).sqrt() / d.wait.sqrt(), kind: Kind::Drip { every: d.wait, seen_landing_first: (d.falls - d.lead).rem_euclid(d.wait), drop, pool: g.cell[end] == Cell::Water, hard: g.hard[end], bead: 0.0013 + 0.0016 * e.flow.min(1.0) } });
        }
    }

    fn bodies(&self, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        for (who, b) in self.life.bodies.iter().enumerate().filter(|(_, b)| b.alive) {
            let soft = 1.0 - b.t.stiff;
            if let Some(throb) = b.throb(self.wind) {
                let n = &b.n[throb.heart];
                let widest = b.n.iter().filter(|n| n.alive && n.air).map(|n| n.r).fold(0.0, f32::max);
                if throb.swell * widest > LEAST_SWELL_SEEN_CELLS {
                    let close = (widest / (SHARE_OF_THE_WIDTH_SHOWN_AT_WHICH_A_BODY_IS_CLOSE * self.shown.wide)).min(1.0).sq();
                    let loud = (0.25 * (throb.swell * widest * m / 0.2).powf(0.7)).min(0.35) * close.sqrt();
                    v.push(Voice { stem: PUMPS, x: n.x, y: n.y, loud, kind: Kind::Pump { hz: throb.hz, wide: widest * m, phase: who as f32 * 2.4, close } });
                }
            }
            if b.walk.is_some() { self.steps(b, v); continue; }
            for (i, n) in b.n.iter().enumerate().filter(|(_, n)| n.alive && n.air && n.inner.flex > 0.3 && n.run < 4.0 * n.s) {
                let beside = spot(n.x, n.y);
                if b.t.stiff > 0.6 || !touching(g, beside) { continue; }
                let speeds = self.motion.mean_speeds(&[(who, i, 1.0)]);
                if speeds.iter().copied().fold(0.0, f32::max) < LEAST_RUB_HEARD_METRES_PER_SECOND { continue; }
                let loose = [beside, beside + W, beside - W, beside + 1, beside - 1].iter().any(|i| g.cell[*i] == Cell::Loose);
                v.push(Voice { stem: LIMBS, x: n.x, y: n.y, loud: 0.10 * n.s.powf(0.8) * soft.sq(), kind: Kind::Rub { s: n.s, loose, speeds } });
            }
            let up: Vec<_> = b.n.iter().filter(|n| n.alive && n.air && n.run > 0.0).collect();
            let Some(base) = up.iter().max_by(|a, b| a.r.total_cmp(&b.r)) else { continue };
            let tall = (up.iter().map(|n| n.y).fold(0.0, f32::max) - up.iter().map(|n| n.y).fold(H as f32, f32::min)) * m;
            let i = spot(base.x, base.y);
            if tall < 0.6 || b.t.stiff < 0.4 || g.cell[i] != Cell::Air { continue; }
            let thick = base.r * m;
            let load = (tall / (14.0 * thick)).clamp(0.15, 1.6) * (1.0 - g.shut[i]);
            v.push(Voice { stem: CREAKS, x: base.x, y: base.y, loud: 0.32 * load * tall.min(8.0).sqrt() * b.t.stiff, kind: Kind::Creak { load, thick, tall } });
        }
    }

    fn steps(&self, b: &Body, v: &mut Vec<Voice>) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let body_metres = b.n.iter().filter(|n| n.alive && n.air).map(|n| n.r.sq()).sum::<f32>().sqrt() * m;
        let mut heard: BTreeMap<(usize, usize), (f32, f32, Vec<Step>)> = BTreeMap::new();
        for t in b.touches(g, self.wind.round_seconds) {
            let r = b.n[t.node as usize].r;
            let metres_per_second = t.cells_per_second * m;
            let force = (0.55 * body_metres.powf(0.9) * t.carries.sqrt() * metres_per_second.max(0.05).sqrt() * if t.drags { 0.35 } else { 1.0 }).min(0.8);
            let here = heard.entry((t.x as usize / CELLS_ONE_VOICE_OF_STEPS_COVERS, t.y as usize / CELLS_ONE_VOICE_OF_STEPS_COVERS)).or_default();
            here.0 += t.x;
            here.1 += t.y;
            here.2.push(Step { sec: t.sec, force, wide_metres: 2.0 * r * m, metres_per_second, drags: t.drags, onto: self.underfoot(t.x, t.y, r) });
        }
        for (x, y, steps) in heard.into_values() {
            let many = steps.len() as f32;
            let loud = steps.iter().map(|s| s.force).fold(0.0, f32::max);
            v.push(Voice { stem: LIMBS, x: x / many, y: y / many, loud, kind: Kind::Steps { steps } });
        }
    }

    fn underfoot(&self, x: f32, y: f32, r: f32) -> Underfoot {
        let g = self.g;
        let from = spot(x, y);
        if g.cell[from] == Cell::Water { return Underfoot::Water; }
        let below = (0..(r + 3.0) as usize).map(|d| from + d * W).take_while(|i| *i < N).find(|i| g.solid(*i)).unwrap_or(from);
        if g.film[below] > 0.12 { Underfoot::Leaves } else if g.cell[below] == Cell::Loose { Underfoot::Loose } else { Underfoot::Rock { hard: g.hard[below] } }
    }

    fn step(&self, s: &Step, o: &mut [f32], rng: &mut Rng) {
        let thud = (95.0 * (s.wide_metres / 0.10).powf(-0.45)).clamp(30.0, 420.0);
        let press = (0.5 * s.wide_metres / s.metres_per_second.max(0.05)).clamp(0.02, if s.drags { 0.5 } else { 0.22 });
        let (grains, grain_hz, grain_dies, body) = match s.onto {
            Underfoot::Water => (0.0, 0.0, 0.0, 0.35),
            Underfoot::Leaves => (26.0, 2600.0, 0.0030, 0.55),
            Underfoot::Loose => (34.0, 900.0, 0.0040, 0.80),
            Underfoot::Rock { hard } => (9.0, 1500.0 + 2400.0 * hard, 0.0015 + 0.002 * hard, 0.9),
        };
        if !s.drags {
            ring(o, s.sec, body * s.force * (thud / 95.0).min(1.0), thud, (2.2 / thud).min(0.06), 0.30, -0.15, rng);
            ring(o, s.sec, 0.45 * body * s.force, 3.2 * thud, 1.5 / thud, 0.6, 0.0, rng);
        }
        for _ in 0..(grains * (0.5 + s.wide_metres.sqrt()).min(3.0)) as usize {
            let late = if s.drags { rng.unit() } else { rng.unit().sq() };
            ring(o, s.sec + press * late, 0.40 * s.force * rng.unit().sq(), grain_hz * (0.5 + 1.2 * rng.unit()), grain_dies * (0.5 + rng.unit()), 0.9, 0.0, rng);
        }
        if s.onto == Underfoot::Water {
            for _ in 0..8 { bubble(o, s.sec + 0.02 + press * rng.unit(), 0.6 * s.force * rng.unit(), (0.04 * s.wide_metres * (0.3 + rng.unit())).clamp(0.0015, 0.02), 0.2, rng); }
        }
    }

    pub fn place(&self, v: &[Voice], like: Option<usize>) -> (f32, f32) {
        let (g, m) = (self.g, metres_per_cell(self.g));
        let mut best = (-1.0f32, (self.shown.left + self.shown.wide * 0.5, self.shown.top + self.shown.high * 0.3));
        for y in (14..H - 14).step_by(9) { for x in (24..W - 24).step_by(9) {
            let i = at(x, y);
            if !self.shown.holds(x as f32, y as f32) { continue; }
            if g.cell[i] != Cell::Air || [i - 6, i + 6, i - 6 * W, i + 6 * W].iter().any(|n| g.cell[*n] != Cell::Air) { continue; }
            if !(8..56).any(|d| i + d * W < N && g.cell[i + d * W] != Cell::Air) { continue; }
            let mut got = [0.0f32; STEMS.len()];
            for o in v {
                let j = spot(o.x, o.y);
                let wall = if g.under[j] == g.under[i] { 1.0 } else { 0.12 };
                got[o.stem] += (o.loud * wall / (1.0 + (o.x - x as f32).hypot(o.y - y as f32) * m)).sq();
            }
            let score = match like { Some(k) => got[k].sqrt(), None => got.iter().map(|s| (s.sqrt() * 12.0).min(1.0).sqrt()).sum() };
            if score > best.0 { best = (score, (x as f32 + 0.5, y as f32 + 0.5)); }
        } }
        best.1
    }

    fn air(&self, seed: u64, x: f32, open: f32) -> impl FnMut(f32) -> f32 + '_ {
        let (mut slow, mut quick) = (Wander::new(seed ^ 0xA1, 1.3), Wander::new(seed ^ 0xA2, 6.0));
        let steady = SHARE_OF_WIND_HEARD_AS_STEADY * 0.5 * self.wind.force;
        move |sec| (steady + (1.0 - SHARE_OF_WIND_HEARD_AS_STEADY) * self.wind.at(x, sec)) * open * (1.0 + 0.26 * slow.next() + 0.15 * quick.next()).max(0.05)
    }

    fn gust(&self, seed: u64, x: f32, open: f32, share_steady: f32) -> impl FnMut(f32) -> f32 + '_ {
        let mut drift = Wander::new(seed ^ 0xA1, 0.7);
        let steady = share_steady * 0.5 * self.wind.force;
        move |sec| (steady + (1.0 - share_steady) * self.wind.at(x, sec)) * open * (1.0 + 0.10 * drift.next()).max(0.05)
    }

    fn strength_beside_a_fresh_breeze(&self, narrower: f32) -> f32 {
        self.wind.force.powf(LOUDNESS_GROWS_WITH_WIND_SPEED_TO_THE + EACH_NARROWER_EDGE_NEEDS_MORE_WIND_BY * narrower)
    }

    fn play(&self, v: &Voice, seed: u64, secs: f32, o: &mut [f32]) {
        let mut rng = Rng::new(seed);
        match v.kind.clone() {
            Kind::Edge { rough, open, moves } => {
                let (steady, seen) = (1.0 - (1.0 - SHARE_OF_WIND_HEARD_AS_STEADY) * moves, air_heard_where(moves));
                let wide = 0.0095 - 0.0050 * rough.min(1.0);
                for (k, up, level, q) in [(0u64, 1.0, 0.085, 3.0), (1, 2.3, 0.110, 9.0), (2, 4.1, 0.075, 14.0), (3, 7.3, 0.026, 20.0)] {
                    let (mut heard, mut felt) = (self.gust(seed, v.x, open, steady), self.gust(seed, v.x, open, SHARE_OF_WIND_PITCH_THAT_HOLDS_STILL));
                    let level = level * seen * self.strength_beside_a_fresh_breeze(k as f32);
                    howl(o, seed ^ 0xE0 ^ k, q, |s| (level * rough.sqrt() * heard(s).powf(1.1).min(2.0), up * (60.0 + 0.2 * FRESH_BREEZE_METRES_PER_SECOND * felt(s) / wide)));
                }
            }
            Kind::Leaf { mass, long, dry, open, speeds } => {
                let shaken = |sec: f32| speed_at(&speeds, sec) / LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND;
                let hz = 3600.0 * (long / 0.03).powf(-0.52);
                let level = 0.045 * mass.sqrt();
                let (smooth, most, each) = (SHARE_OF_LEAF_SOUND_THAT_IS_SMOOTH, most_leaf_contacts_a_second(mass, long, dry), ONE_CONTACT_IS_LOUDER_WHEN_FEW_SOUND_BY);
                let lag = 1.0 - (-(SAMPLES_PER_LOOK as f32) / RATE as f32 / (0.05 + 0.9 * long.sqrt() * 0.4)).exp();
                for (k, up, part, q) in [(0u64, 1.0, 0.75, 0.9), (1, 2.2, 0.20, 0.8), (2, 0.40, 0.30, 0.8)] {
                    let (mut air, mut held) = (self.air(seed ^ k << 8, v.x, open), 0.0f32);
                    let (mut stir, mut lull) = (Wander::new(seed ^ 0x5E ^ k, 8.0), Wander::new(seed ^ 0x5F, 1.1));
                    shaped(o, seed ^ 0x1E ^ k, Part::Mid, q, |s| {
                        held += (air(s) - held) * lag;
                        let blown = shaken(s);
                        let u = blown.sq() / (1.0 + 0.35 * blown) * (0.16 * stir.next() + 0.08 * lull.next()).exp();
                        (smooth * part * level * u, up * hz * (0.75 + 0.35 * held.min(1.6)))
                    });
                }
                let mut t = wait(&mut rng, most);
                while t < secs {
                    let u = share_of_leaf_contacts_made(shaken(t));
                    if rng.unit() < u {
                        let near = rng.unit().cube();
                        ring(o, t, each * level * (0.2 + 2.6 * near) * (0.5 + u), hz * (0.45 + 1.9 * rng.unit()), 0.0012 + 0.011 * rng.unit().sq() * (long / 0.03).sqrt().min(3.0), 0.85, 0.0, &mut rng);
                    }
                    t += wait(&mut rng, most);
                }
            }
            Kind::Stalk { thick, run, open, seen } => {
                let mut air = self.air(seed, v.x, open);
                let strength = self.strength_beside_a_fresh_breeze(0.0);
                shaped(o, seed ^ 0x57, Part::Mid, 2.2, |s| { let u = air(s); (0.030 * seen * strength * run.min(60.0).sqrt() * u.powf(1.2).min(2.0), 0.2 * FRESH_BREEZE_METRES_PER_SECOND * u / thick.max(0.002)) });
            }
            Kind::Mouth { hz, wide, open, sharp } => {
                for (k, f) in hz.into_iter().enumerate().filter(|(_, f)| (48.0..3800.0).contains(f)) {
                    let mut air = self.air(seed ^ (k as u64) << 8, v.x, open);
                    let mut drift = Wander::new(seed ^ 0x40 ^ k as u64, 0.5);
                    let level = 0.24 * self.strength_beside_a_fresh_breeze(0.0) * wide.min(1.5).powf(0.4) / (1.0 + 1.1 * k as f32);
                    shaped(o, seed ^ 0x41 ^ k as u64, Part::Mid, sharp, |s| { let u = air(s); (level * (u - 0.25 * open).max(0.0).powf(1.6).min(3.0), f * (1.0 + 0.03 * drift.next() + 0.05 * u)) });
                }
            }
            Kind::Wave { high, every, steep, loose, shore } => self.wave(v, seed, secs, o, [high, every, steep], loose, shore),
            Kind::Fall { drop, flow, pool } => {
                let mut swell = Wander::new(seed ^ 0xFA, 2.4);
                let mut slow = Wander::new(seed ^ 0xFB, 0.45);
                let speed = (2.0 * 9.81 * self.g.land.gravity() * drop).sqrt();
                let force = 0.05 * flow * (0.3 + drop).sqrt();
                let hiss = SHARE_OF_A_TRICKLE_THAT_HISSES * force;
                shaped(o, seed ^ 0xF0, Part::Mid, 0.5, |_| ((hiss * (0.5 + 0.22 * swell.next()).max(0.05)), 1700.0 + 260.0 * speed + 500.0 * slow.next()));
                let mut roll = Wander::new(seed ^ 0xFC, 5.0);
                shaped(o, seed ^ 0xF1, Part::Mid, 0.6, |_| (hiss * 0.55 * (0.8 + 0.3 * roll.next()).max(0.0), (620.0 / (0.6 + drop)).clamp(140.0, 800.0)));
                let rate = (40.0 + 260.0 * flow) * if pool { 1.0 } else { 0.55 };
                let (mut t, mut burst) = (0.0, 1.0f32);
                while t < secs {
                    if rng.unit() < 0.02 { burst = 0.25 + 1.6 * rng.unit(); }
                    t += wait(&mut rng, rate * burst);
                    let r = 0.00045 * (1.0 - 0.995 * rng.unit()).powf(-0.62).min(if pool { 14.0 } else { 7.0 }) * (0.7 + 0.5 * flow);
                    let level = force * 1.5 * (r / 0.001).powf(0.8).min(5.0) * rng.unit().sq();
                    bubble(o, t, level, r, 0.03 + 0.12 * rng.unit().sq(), &mut rng);
                }
            }
            Kind::Drip { every, seen_landing_first, drop, pool, hard, bead } => {
                let hit = (0.30 * drop.min(4.0).sqrt() * (bead / 0.002)).min(0.8);
                let mut t = seen_landing_first;
                while t < secs {
                    let k = hit * (0.55 + 0.6 * rng.unit());
                    if pool {
                        ring(o, t, 0.25 * k, 4200.0 + 2500.0 * rng.unit(), 0.0009, 0.8, 0.0, &mut rng);
                        let mut late = t + 0.006 + 0.016 * rng.unit();
                        for n in 0..2 { if rng.unit() < [0.85, 0.3][n] {
                            let r = bead * (0.75 + 0.75 * rng.unit()) * if n == 0 { 1.0 } else { 0.6 };
                            bubble(o, late, k * 0.9, r, 0.05 + 0.10 * rng.unit(), &mut rng);
                            late += 0.012 + 0.05 * rng.unit();
                        } }
                    } else {
                        ring(o, t, 0.5 * k, (900.0 + 2300.0 * hard) * (0.8 + 0.4 * rng.unit()), 0.0016 + 0.002 * hard, 0.7, 0.0, &mut rng);
                        for _ in 0..(3.0 + 6.0 * rng.unit()) as usize { ring(o, t + 0.004 + 0.045 * rng.unit().sq(), 0.11 * k * rng.unit(), 2400.0 + 5200.0 * rng.unit(), 0.0009 + 0.002 * rng.unit(), 0.75, 0.0, &mut rng); }
                    }
                    t += every;
                }
            }
            Kind::Pump { hz, wide, phase, close } => {
                let mut t = ((0.25 - phase / TAU).rem_euclid(1.0)) / hz;
                let tone = (46.0 * (wide / 0.12).powf(-0.40)).clamp(32.0, 190.0);
                while t < secs {
                    let (k, late) = (v.loud * (0.85 + 0.3 * rng.unit()), (0.30 / hz).min(0.34));
                    for (at, level, up) in [(t, 1.0, 1.0), (t + late, 0.55, 1.35)] {
                        ring(o, at, k * level, tone * up, 2.6 / tone, 0.12, -0.10, &mut rng);
                        ring(o, at + 0.004, 0.30 * k * level, tone * up * 3.1, 1.6 / tone, 0.85, 0.0, &mut rng);
                    }
                    for squeezed in 0..3 {
                        let r = (wide * (0.035 + 0.05 * rng.unit())).clamp(0.0022, 0.012);
                        bubble(o, t + 0.03 + 0.045 * squeezed as f32 + 0.02 * rng.unit(), 0.5 * close * k * (0.5 + 0.5 * rng.unit()), r, 0.16, &mut rng);
                    }
                    t += 1.0 / hz;
                }
            }
            Kind::Steps { steps } => for s in &steps { self.step(s, o, &mut rng); },
            Kind::Breaks { given } => { for e in &given { self.breaking(e, o, &mut rng); } self.front(&given, seed, o); }
            Kind::Pops { first, every, radius } => {
                let mut t = first;
                while t < secs { bubble(o, t, v.loud * (0.6 + 0.5 * rng.unit()), radius, 0.12 + 0.10 * rng.unit(), &mut rng); t += every; }
            }
            Kind::Rub { s, loose, speeds } => {
                const MOST_GRAINS_PER_SECOND: f32 = 160.0;
                const SPEED_OF_A_FULL_RUB_METRES_PER_SECOND: f32 = 0.25;
                let mut t = wait(&mut rng, MOST_GRAINS_PER_SECOND);
                while t < secs {
                    let u = (speed_at(&speeds, t) / SPEED_OF_A_FULL_RUB_METRES_PER_SECOND).min(1.5);
                    if rng.unit() < u { ring(o, t, v.loud * u * rng.unit().sq(), if loose { 700.0 } else { 1700.0 } * s.powf(-0.3) * (0.5 + 1.5 * rng.unit()), 0.003 + 0.010 * rng.unit().sq(), 0.95, 0.0, &mut rng); }
                    t += wait(&mut rng, MOST_GRAINS_PER_SECOND);
                }
            }
            Kind::Creak { load, thick, tall } => {
                let base = (215.0 * (thick / 0.10).powf(-0.45)).clamp(70.0, 900.0);
                let (mut t, mut wound, mut give) = (0.0f32, 0.0f32, 0.4 + 0.9 * rng.unit());
                while t < secs {
                    let bend = (self.wind.push(v.x, t + 0.05) - self.wind.push(v.x, t)).abs();
                    wound += bend * load * 1.6;
                    t += 0.05;
                    if wound < give { continue; }
                    let long = 0.12 + 0.55 * rng.unit() * tall.min(6.0).sqrt() * 0.5;
                    let (mut s, k) = (0.0, v.loud * (0.35 + 0.8 * rng.unit()));
                    let (first, last) = (22.0 + 60.0 * rng.unit(), 22.0 + 60.0 * rng.unit());
                    while s < long {
                        let p = s / long;
                        let e = k * (p * (1.0 - p) * 4.0).sqrt() * (0.35 + 0.65 * rng.unit());
                        for (up, part) in [(1.0, 1.0), (2.32, 0.55), (4.1, 0.30), (6.7, 0.14)] { ring(o, t + s, e * part, base * up * (0.96 + 0.08 * rng.unit()), 0.020 / up.sqrt(), 0.25, 0.0, &mut rng); }
                        s += (0.55 + 0.9 * rng.unit()) / (first + (last - first) * p);
                    }
                    t += long;
                    (wound, give) = (0.0, 0.5 + 1.8 * rng.unit());
                }
            }
            Kind::Wing { .. } | Kind::Swim { .. } => {}
            Kind::Rain { onto, rain, wide_metres } => {
                let (hz, spread, near_share, dies_seconds) = match onto {
                    Onto::Pool => (5200.0, 0.5, 0.8, 0.0),
                    Onto::Stone { hard } => (2300.0 + 2600.0 * hard, 0.6, 0.7, 0.0012 + 0.0016 * hard),
                    Onto::Soil => (950.0, 0.6, 0.45, 0.0022),
                    Onto::Leaf { long_metres } => ((1500.0 * (long_metres / 0.05).powf(-0.45)).clamp(260.0, 4200.0), 0.8, 1.0, 0.0035),
                };
                let force = rain.loud(wide_metres);
                let (mut gust, mut sheet) = (self.air(seed ^ 0x3A, v.x, 1.0), Wander::new(seed ^ 0x3B, 0.35));
                shaped(o, seed ^ 0x3C, Part::Mid, spread, |s| { let k = (0.75 + 0.25 * sheet.next() + 0.15 * gust(s)).max(0.1); (0.55 * force * k, hz * (0.9 + 0.1 * k)) });
                shaped(o, seed ^ 0x3D, Part::Mid, 0.5, |_| (0.16 * force, 2.4 * hz));
                let heard_apart = (rain.drops_per_square_metre_second * wide_metres * 0.6).min(420.0);
                let mut t = wait(&mut rng, heard_apart);
                while t < secs {
                    let size = 0.45 + 1.1 * rng.unit() + 0.9 * rng.unit().cube();
                    let level = near_share * 0.06 * rain.strike() * size.powf(1.5) * (0.1 + 1.5 * rng.unit().cube());
                    if matches!(onto, Onto::Pool) {
                        ring(o, t, 0.5 * level, 5200.0 + 5200.0 * rng.unit(), 0.0007, 0.85, 0.0, &mut rng);
                        if rng.unit() < 0.45 { bubble(o, t + 0.004 + 0.012 * rng.unit(), 0.8 * level, 0.00032 * rain.drop_millimetres * size.powf(1.6), 0.04 + 0.1 * rng.unit(), &mut rng); }
                    } else {
                        ring(o, t, level, hz * (0.6 + 0.9 * rng.unit()) / size.sqrt(), dies_seconds * (0.7 + 0.6 * rng.unit()), 0.72, 0.0, &mut rng);
                    }
                    t += wait(&mut rng, heard_apart);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn wave(&self, v: &Voice, seed: u64, secs: f32, o: &mut [f32], [high, every, steep]: [f32; 3], loose: bool, shore: bool) {
        let mut rng = Rng::new(seed ^ 0x5EA);
        let long = (0.42 * every).clamp(0.16, 2.6);
        let mut sets = Wander::new(seed ^ 0x5EB, 0.06);
        let mut come: Vec<(f32, f32, f32)> = vec![];
        let mut t = -3.0 * every * rng.unit() - 2.0;
        while t < secs + every {
            for _ in 0..every.ceil() as usize * 8 { sets.next(); }
            let h = (0.62 + 0.30 * sets.next() + 0.45 * (rng.unit() - 0.35)).clamp(0.08, 1.7);
            for _ in 0..3 { come.push((t + long * 1.1 * (rng.unit() - 0.5), h * (0.35 + 0.65 * rng.unit()), 0.7 + 0.7 * rng.unit())); }
            t += every * (0.62 + 0.76 * rng.unit());
        }
        come.sort_by(|a, b| a.0.total_cmp(&b.0));
        let shape = |x: f32, rise: f32, fall: f32| if x <= 0.0 { 0.0 } else { (1.0 - (-x / rise).exp()).sq() * (-x / fall).exp() };
        let sum = |s: f32, start: f32, rise: f32, fall: f32| -> f32 {
            come.iter().take_while(|c| c.0 + start * long < s).map(|c| c.1 * shape(s - c.0 - start * long, rise * long * c.2, fall * long * c.2)).sum()
        };
        let (loud, small) = (v.loud, (high / 0.4).powf(-0.22).clamp(0.8, 3.0));
        let far = if shore { 1.0 } else { 0.4 };
        let slap = 0.5 + 0.5 * steep;
        shaped(o, seed ^ 1, Part::Low, 0.7, |s| (loud * 0.42 * slap * sum(s, -0.9, 0.55, 0.60), 105.0 * small));
        shaped(o, seed ^ 2, Part::Mid, 0.55, |s| { let b = sum(s, 0.0, 0.13 + 0.12 * (1.0 - steep), 0.42); (loud * 0.55 * slap * b, (330.0 + 520.0 * b.min(1.6)) * small) });
        shaped(o, seed ^ 3, Part::Mid, 0.5, |s| { let b = sum(s, 0.08, 0.20, 0.75); (loud * 0.42 * far * b, (1250.0 + 700.0 * b.min(1.6)) * small.sqrt()) });
        let run = 0.9 + 1.5 * (1.0 - steep);
        let mut fizz = Wander::new(seed ^ 0x5EC, 9.0);
        shaped(o, seed ^ 4, Part::Mid, 0.5, |s| { let b = sum(s, 0.25, 0.45, run); (loud * 0.20 * far * b * (1.0 + 0.22 * fizz.next()), 5200.0 - 1500.0 * b.min(1.5)) });
        if shore && loose { shaped(o, seed ^ 5, Part::Mid, 0.8, |s| (loud * 0.16 * sum(s, 1.3, 0.8, 0.8), 2300.0)); }
        let mut air = Rng::new(seed ^ 6);
        for c in &come {
            let n = (60.0 * c.1 * high.powf(0.25) * far * (0.5 + long)) as usize;
            for _ in 0..n {
                let late = long * c.2 * (0.15 - 0.9 * (1.0 - air.unit()).max(1e-4).ln());
                let r = (0.0011 * (1.0 - 0.99 * air.unit()).powf(-0.6)).min(0.004 + 0.02 * high);
                bubble(o, c.0 + late, loud * 0.22 * c.1 * (r / 0.003).min(1.6) * air.unit().sq(), r, 0.12 * air.unit(), &mut air);
            }
        }
    }

    fn wing(&self, ear: &Ear, who: usize, seed: u64, track: &[crate::fly::Seen], dry: &mut [[f32; 2]], wet: &mut [f32]) {
        let mut rng = Rng::new(seed);
        let (m, s) = (ear.m, self.flock.flyers[who].s);
        let beat = wingbeat(s, m);
        let loud = wing_level(s, m);
        let parts: Vec<f32> = (1..=9).map(|k| if beat * k as f32 > 9000.0 { 0.0 } else { (0.35 + 0.65 * rng.unit()) * [0.8, 1.0, 0.55, 0.42, 0.24, 0.17, 0.11, 0.07, 0.05][k - 1] }).collect();
        let own = 1.0 + 0.10 * (rng.unit() - 0.5);
        let mut stray = Wander::new(seed ^ 0xB1, 1.6);
        let mut shake = Wander::new(seed ^ 0xB2, 14.0);
        let mut deep = Wander::new(seed ^ 0xB3, 5.0);
        let (mut puff, mut air, mut soft) = (Filter::default(), Rng::new(seed ^ 0xB4), [0.0f32; 4]);
        let c = 1.0 - (-TAU * 9.0 * SAMPLES_PER_LOOK as f32 / RATE as f32).exp();
        let (mut now, mut hard): (Option<[f32; 5]>, f32) = (None, 0.0);
        let (mut phase, mut dull) = (rng.unit(), [0.0f32; 2]);
        let hiss = lean((beat * 11.0).clamp(500.0, 7000.0));
        let tone = (beat / 70.0).powf(1.2).min(1.0);
        for (b, from) in (0..dry.len()).step_by(SAMPLES_PER_LOOK).enumerate() {
            let p = &track[b.min(track.len() - 1)];
            let h: Heard = self.from_where_the_camera_stands(ear, ear.hear(p.x, p.y));
            let d = (p.x - ear.x).hypot(p.y - ear.y).max(4.0);
            let toward = -((p.x - ear.x) * p.vx + (p.y - ear.y) * p.vy) / d * m;
            let was = &track[b.saturating_sub(1).min(track.len() - 1)];
            let turn = (p.vx - was.vx).hypot(p.vy - was.vy) * m * RATE as f32 / SAMPLES_PER_LOOK as f32;
            hard += ((turn / 5.0).min(1.5) - hard) * c;
            let work = 0.95 + 0.12 * hard + 0.13 * (-p.vy * m).clamp(-1.0, 1.0) + 0.10 * (p.vx.hypot(p.vy) * m).min(2.5);
            let aim = [h.gain * p.up * (1.0 + h.far) / (SORTS[WINGS].source_width_metres + h.far), h.side, h.cut, h.room * p.up];
            if now.is_none() { soft = aim; }
            for k in 0..4 { soft[k] += (aim[k] - soft[k]) * c; }
            let hz = beat * own * work * (0.75 + 0.25 * p.up) * (1.0 + toward / 343.0) * (1.0 + 0.030 * stray.next() + 0.008 * shake.next());
            let next = [soft[0] * loud * (1.0 + 0.16 * deep.next()).max(0.2), soft[1], soft[2], soft[3] * loud, hz];
            let was = now.unwrap_or(next);
            now = Some(next);
            if was[0].max(next[0]).max(was[3]).max(next[3]) < 2e-6 { continue; }
            let pole = 1.0 - (-TAU * next[2] / RATE as f32).exp();
            let ((l0, r0), (l1, r1)) = (sides(was[1]), sides(next[1]));
            for i in 0..SAMPLES_PER_LOOK.min(dry.len() - from) {
                let t = i as f32 / SAMPLES_PER_LOOK as f32;
                let mix = |a: f32, b: f32| a + (b - a) * t;
                phase = (phase + mix(was[4], next[4]) / RATE as f32).fract();
                let a = TAU * phase;
                let mut v = 0.0;
                for (k, p) in parts.iter().enumerate() { if *p > 0.0 { v += p * (a * (k + 1) as f32 + k as f32 * 1.7).sin(); } }
                let stroke = (0.5 + 0.5 * a.sin()).sq();
                let breath = puff.run(air.unit() * 2.0 - 1.0, hiss, 1.4).1;
                let v = 0.55 * tone * v + breath * (0.10 + 2.85 * (1.0 - tone)) * (0.25 + stroke);
                dull[0] += (v - dull[0]) * pole;
                dull[1] += (dull[0] - dull[1]) * pole;
                let v = dull[1];
                let gain = mix(was[0], next[0]);
                dry[from + i][0] += v * gain * mix(l0, l1);
                dry[from + i][1] += v * gain * mix(r0, r1);
                wet[from + i] += v * mix(was[3], next[3]);
            }
        }
    }

    fn sight(&self, v: &Voice) -> Sight {
        if matches!(v.kind, Kind::Edge { .. }) { Sight::Air } else if self.shown.holds(v.x, v.y) { Sight::Drawn } else { Sight::Unseen }
    }

    fn from_where_the_camera_stands(&self, ear: &Ear, h: Heard) -> Heard {
        let back = (THE_CAMERA_STANDS_BACK_BY_THIS_SHARE_OF_THE_WIDTH_SHOWN * self.shown.wide * ear.m).min(FARTHEST_THE_CAMERA_STANDS_METRES);
        let far = h.far.hypot(back);
        Heard { far, gain: LOUDER_BECAUSE_THE_LISTENER_STANDS_BACK * h.gain * (1.0 + h.far) / (1.0 + far), ..h }
    }

    fn reaches(&self, ear: &Ear, v: &Voice) -> Heard { self.from_where_the_camera_stands(ear, self.reaches_a_listener_inside(ear, v)) }

    fn reaches_a_listener_inside(&self, ear: &Ear, v: &Voice) -> Heard {
        let h = ear.hear(v.x, v.y);
        let off = Heard { gain: SHARE_HEARD_OF_WHAT_IS_OFF_THE_SCREEN * h.gain, room: SHARE_HEARD_OF_WHAT_IS_OFF_THE_SCREEN * h.room, ..h };
        let seen = self.shown.share_in_view(v.x, v.y);
        if seen <= 0.0 { return off; }
        let straight = (v.x - ear.x).hypot(v.y - ear.y) * ear.m;
        let seen_to_happen = matches!(v.kind, Kind::Drip { .. } | Kind::Steps { .. } | Kind::Breaks { .. } | Kind::Pops { .. });
        let far = if !seen_to_happen { straight } else { straight.min(FARTHEST_A_THING_ON_SCREEN_SOUNDS_OVER_THE_WIDTH_SHOWN * self.shown.wide * ear.m).min(FARTHEST_THE_CAMERA_STANDS_METRES) };
        let side = (v.x - self.shown.left - 0.5 * self.shown.wide) / (0.6 * self.shown.wide);
        let on = Heard { far, gain: 1.0 / (1.0 + far), cut: 20_000.0 / (1.0 + far / 45.0), side: side.clamp(-0.92, 0.92), room: 1.0 / (1.0 + (far / (4.0 * ear.room.free_metres)).sq()) };
        let between = |a: f32, b: f32| a + (b - a) * seen;
        Heard { far: between(off.far, on.far), gain: between(off.gain, on.gain), cut: between(off.cut, on.cut), side: between(off.side, on.side), room: between(off.room, on.room) }
    }

    pub fn choose(&self, ear: &Ear, v: &[Voice]) -> Vec<(Voice, Heard)> {
        let mut near: Vec<(Voice, Heard)> = v.iter().map(|v| { let mut h = self.reaches(ear, v); h.gain *= (1.0 + h.far) / (SORTS[v.stem].source_width_metres + h.far); (v.clone(), h) }).collect();
        let worth = |p: &(Voice, Heard)| p.0.loud * (p.1.gain + 0.3 * p.1.room * ear.room.back) * (p.1.cut / 2500.0).min(1.0);
        near.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        let mut left = SORTS.each_ref().map(|s| s.most_voices);
        let mut left_off_screen = [MOST_VOICES_PER_STEM_OFF_THE_SCREEN; STEMS.len()];
        near.retain(|p| {
            if !self.shown.holds(p.0.x, p.0.y) { if left_off_screen[p.0.stem] == 0 { return false; } left_off_screen[p.0.stem] -= 1; }
            let ok = left[p.0.stem] > 0 && worth(p) > 2e-6; if ok { left[p.0.stem] -= 1; } ok });
        near.sort_by_key(|p| p.0.stem);
        near
    }

    fn seed_of(&self, v: &Voice) -> u64 { crate::rng::mix(self.g.seed ^ (v.stem as u64) << 40 ^ (v.x * 8.0) as u64 ^ ((v.y * 8.0) as u64) << 20) }

    pub fn takes(&self, ear: &Ear, near: &[(Voice, Heard)], secs: f32) -> Vec<Take> {
        let n = (secs * RATE as f32) as usize;
        let mut stems: Vec<Take> = STEMS.iter().map(|_| Take { dry: vec![[0.0; 2]; n], wet: vec![0.0; n], shares: vec![] }).collect();
        let seen: Vec<Vec<crate::fly::Seen>> = if near.iter().any(|p| p.0.stem == WINGS) { (0..n / SAMPLES_PER_LOOK + 1).map(|b| self.flight.at((b * SAMPLES_PER_LOOK) as f32 / RATE as f32)).collect() } else { vec![] };
        let one = |p: &(Voice, Heard)| {
            let (v, h) = p;
            let seed = self.seed_of(v);
            let (mut dry, mut wet) = (vec![[0.0f32; 2]; n], vec![0.0f32; n]);
            if let Kind::Wing { who } = v.kind {
                let track: Vec<_> = seen.iter().map(|s| s[who]).collect();
                self.wing(ear, who, seed ^ who as u64, &track, &mut dry, &mut wet);
            } else if let Kind::Swim { who } = v.kind {
                self.swim(ear, v, who, seed ^ who as u64, secs, &mut dry, &mut wet);
            } else {
                let mut mono = vec![0.0f32; n];
                self.play(v, seed, secs, &mut mono);
                ear.put(&mut mono, h, &mut dry, &mut wet);
            }
            let back = ear.room.back.sq();
            let power = dry.iter().zip(&wet).map(|(d, w)| 0.5 * (d[0].sq() + d[1].sq()) + back * w.sq()).sum::<f32>() / n.max(1) as f32;
            (Share { stem: v.stem, x: v.x, y: v.y, metres: (v.x - ear.x).hypot(v.y - ear.y) * ear.m, power, sight: self.sight(v) }, dry, wet)
        };
        let one = &one;
        for batch in near.chunks(LANES) {
            let done: Vec<_> = std::thread::scope(|t| batch.iter().map(|p| t.spawn(move || one(p))).collect::<Vec<_>>().into_iter().map(|h| h.join().expect("voice")).collect());
            for (share, dry, wet) in done {
                let k = share.stem;
                stems[k].shares.push(share);
                for (a, b) in stems[k].dry.iter_mut().zip(&dry) { a[0] += b[0]; a[1] += b[1]; }
                for (a, b) in stems[k].wet.iter_mut().zip(&wet) { *a += b; }
            }
        }
        stems
    }

    pub fn tell(&self, ear: &Ear, near: &[(Voice, Heard)]) -> String {
        let r = &ear.room;
        let mut o = format!("ear at {:.0},{:.0}; a cell is {:.1} cm; wind {:.2}; place: rings {:.2} s, {:.1} m between walls, {:.0}% shut in", ear.x, ear.y, ear.m * 100.0, self.wind.force, r.ring_seconds, r.free_metres, r.shut * 100.0);
        for (k, name) in STEMS.iter().enumerate() {
            let of: Vec<_> = near.iter().filter(|p| p.0.stem == k).collect();
            let Some((v, h)) = of.first() else { continue };
            let what = match &v.kind {
                Kind::Wing { who } => {
                    let f = &self.flock.flyers[*who];
                    let top = (0..4).max_by(|a, b| { let s = &self.flock.sites[f.home]; (s.gives[*a] * f.taste[*a]).total_cmp(&(s.gives[*b] * f.taste[*b])) }).unwrap_or(0);
                    format!("{:.1} cm long, {:.0} beats a second, there for {}", 35.0 * f.s * ear.m, wingbeat(f.s, ear.m), OFFERS[top])
                }
                k => format!("{k:.3?}"),
            };
            if k == DRIPS { for (v, _) in of.iter().take(5) { if let Kind::Drip { every, seen_landing_first: first, pool, .. } = v.kind { o += &format!("\n    a drop lands at {:.0},{:.0} first at {first:.2} s, then every {every:.2} s, on {}", v.x, v.y, if pool { "water" } else { "ground" }); } } }
            o += &format!("\n    {name}: {} voices, loudest {:.1} m off, cut {:.0} Hz: {what}", of.len(), ((v.x - ear.x).hypot(v.y - ear.y)) * ear.m, h.cut);
        }
        o
    }
}

fn stroke_loudness(long_metres: f32, metres_per_second: f32) -> f32 { (0.06 * long_metres.powf(0.7) * metres_per_second.max(0.0).sqrt()).min(0.35) }

fn thin_above(x: &mut [f32], hz: f32) {
    let c = 1.0 - (-TAU * hz.clamp(40.0, 20_000.0) / RATE as f32).exp();
    let (mut one, mut two) = (0.0f32, 0.0f32);
    for v in x.iter_mut() { one += (*v - one) * c; two += (one - two) * c; *v = two; }
}

fn wing_level(s: f32, m: f32) -> f32 { (0.0032 * (s * m / 0.03).powf(1.1)).min(0.019) }

fn most_leaf_contacts_a_second(mass: f32, long: f32, dry: f32) -> f32 {
    let wanted = 30.0 * mass.sqrt() * (0.25 + dry) / (long / 0.03).sqrt().max(0.3);
    wanted / (1.0 + wanted / MOST_LEAF_CONTACTS_TOLD_APART_IN_A_SECOND)
}

fn share_of_leaf_contacts_made(over_a_fresh_breeze: f32) -> f32 { over_a_fresh_breeze.sq().min(2.2) / 2.2 }

pub fn tell_shares(takes: &[Take]) -> String {
    let mut all: Vec<Share> = takes.iter().flat_map(|t| t.shares.iter().copied()).collect();
    all.sort_by(|a, b| b.power.total_cmp(&a.power));
    let whole = all.iter().map(|s| s.power).sum::<f32>().max(1e-12);
    let of = |sight: Sight| 100.0 * all.iter().filter(|s| s.sight == sight).map(|s| s.power).fold(0.0, |a, b| a + b) / whole;
    let mut o = format!("{:.0}% of the loudness from things drawn on screen, {:.0}% from the wind itself, {:.0}% from things not seen", of(Sight::Drawn), of(Sight::Air), of(Sight::Unseen));
    for s in all.iter().take(14) { o += &format!("\n    {:.1}% {} at {:.0},{:.0}, {:.1} m off, {:?}", 100.0 * s.power / whole, STEMS[s.stem], s.x, s.y, s.metres, s.sight); }
    o
}

pub fn arrive(ear: &Ear, takes: &[Take], seed: u64) -> Vec<Vec<[f32; 2]>> {
    let clap = ear.room.clap(seed);
    let sig_len = takes.iter().map(|t| t.wet.len()).max().unwrap_or(0);
    let reverb = crate::tone::StereoReverb::new(&clap, sig_len);
    takes.iter().map(|t| arrive_one(reverb.as_ref(), t)).collect()
}

fn arrive_one(reverb: Option<&crate::tone::StereoReverb>, t: &Take) -> Vec<[f32; 2]> {
    let mut back = match reverb {
        Some(r) => r.convolve(&t.wet),
        None => [vec![0.0; t.wet.len()], vec![0.0; t.wet.len()]],
    };
    for (s, ch) in back.iter_mut().enumerate() {
        for (b, d) in ch.iter_mut().zip(&t.dry) { *b += d[s]; }
        thin(ch, 28.0);
    }
    back[0].iter().zip(&back[1]).map(|(l, r)| [*l, *r]).collect()
}

fn loudest_moments(x: &[[f32; 2]]) -> f32 {
    const BLOCK: usize = RATE / 50;
    const SHARE_OF_THE_TIME: f32 = 0.05;
    let mut power: Vec<f32> = x.chunks(BLOCK).map(|b| b.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / (2 * b.len()) as f32).collect();
    power.sort_by(|a, b| b.total_cmp(a));
    let many = ((power.len() as f32 * SHARE_OF_THE_TIME) as usize).max(1).min(power.len());
    (power[..many].iter().sum::<f32>() / many.max(1) as f32).sqrt()
}

pub fn balance(parts: &mut [Vec<[f32; 2]>], takes: &[Take]) {
    const LEAST_HEARD: f32 = 1e-6;
    let whole = |parts: &[Vec<[f32; 2]>]| parts.iter().map(|p| loudness(p).sq()).sum::<f32>().sqrt();
    let before = whole(parts);
    let loud: Vec<f32> = parts.iter().map(|p| loudest_moments(p)).collect();
    let heard: Vec<f32> = loud.iter().filter(|l| **l > LEAST_HEARD).map(|l| l.ln()).collect();
    if heard.len() < 2 { return; }
    let middle = (heard.iter().sum::<f32>() / heard.len() as f32).exp();
    for (k, part) in parts.iter_mut().enumerate().filter(|(k, _)| loud[*k] > LEAST_HEARD) {
        let of = |drawn: bool| takes[k].shares.iter().filter(|s| (s.sight == Sight::Drawn) == drawn).map(|s| s.power).fold(0.0, |a, b| a + b);
        let toward_the_others = (middle / loud[k]).powf(SHARE_OF_A_LOUDNESS_GAP_BETWEEN_SORTS_CLOSED);
        let gain = if of(true) <= of(false) { toward_the_others.min(1.0) } else if NEVER_LIFTED_AS_NO_ONE_SEES_THEM_SOUND.contains(&k) { toward_the_others.min(1.0) } else if k == BREAKS { toward_the_others.max(1.0) } else { toward_the_others };
        let gain = gain * if HEARD_ONLY_AS_SEPARATE_EVENTS.contains(&k) { WHAT_IS_SEEN_TO_HAPPEN_STANDS_OUT_BY } else { 1.0 };
        part.iter_mut().for_each(|v| { v[0] *= gain; v[1] *= gain; });
    }
    let same = before / whole(parts).max(1e-9);
    parts.iter_mut().flatten().for_each(|v| { v[0] *= same; v[1] *= same; });
}

pub fn hold_swimmers_under_the_water(parts: &mut [Vec<[f32; 2]>], takes: &[Take]) {
    const STEPS_A_SECOND: usize = 4;
    const STEP: usize = RATE / STEPS_A_SECOND;
    const PIECE_STEPS: usize = 2 * STEPS_A_SECOND;
    const STEPS_EACH_SIDE: usize = 3 * STEPS_A_SECOND;
    const GLIDE_STEPS_EACH_SIDE: usize = STEPS_A_SECOND;
    let power = |stem: usize| -> Vec<f32> { parts[stem].chunks(STEP).map(|c| c.iter().map(|v| v[0].sq() + v[1].sq()).sum::<f32>() / (2 * c.len()) as f32).collect() };
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let swimmers = power(SWIMS);
    let many = swimmers.len();
    if many == 0 { return; }
    let around = |step: usize, reach: usize| step.saturating_sub(reach)..(step + reach + 1).min(many);
    let seen_share = |stem: usize| {
        let of = |seen_only: bool| takes[stem].shares.iter().filter(|s| !seen_only || s.sight == Sight::Drawn).map(|s| s.power).fold(0.0, |a, b| a + b);
        of(true) / of(false).max(1e-12)
    };
    let water: Vec<Vec<f32>> = WATER_SOUNDS.iter().map(|&stem| {
        let (each, seen) = (power(stem), seen_share(stem));
        let pieces: Vec<f32> = each.windows(PIECE_STEPS.min(many)).map(|p| seen * mean(p)).collect();
        (0..many).map(|step| {
            let first = step.saturating_sub(STEPS_EACH_SIDE + PIECE_STEPS / 2).min(pieces.len() - 1);
            let last = (step + STEPS_EACH_SIDE).saturating_sub(PIECE_STEPS / 2).clamp(first, pieces.len() - 1);
            let mut near = pieces[first..=last].to_vec();
            near.sort_by(f32::total_cmp);
            near[near.len() / 2].sqrt()
        }).collect()
    }).collect();
    let held: Vec<f32> = (0..many).map(|step| {
        let loudest = water.iter().map(|w| w[step]).fold(0.0, f32::max);
        let most = (SWIMMERS_OVER_THE_LOUDEST_WATER_SEEN * loudest).max(LOUDEST_SWIMMERS_WITH_NO_WATER_HEARD);
        (most / mean(&swimmers[around(step, STEPS_EACH_SIDE)]).sqrt().max(1e-9)).min(1.0)
    }).collect();
    let gliding: Vec<f32> = (0..many).map(|step| mean(&held[around(step, GLIDE_STEPS_EACH_SIDE)])).collect();
    for (i, v) in parts[SWIMS].iter_mut().enumerate() {
        let at = (i as f32 / STEP as f32 - 0.5).clamp(0.0, (many - 1) as f32);
        let (from, to) = (gliding[at as usize], gliding[(at as usize + 1).min(many - 1)]);
        let gain = from + (to - from) * at.fract();
        v[0] *= gain;
        v[1] *= gain;
    }
}

pub fn level(x: &[[f32; 2]]) -> f32 {
    let l = loudness(x);
    if l < 1e-7 { 0.0 } else { (LOUDNESS_A_FRESH_BREEZE_PLACE_IS_PLAYED_AT / l * (l / LOUDNESS_OF_A_FRESH_BREEZE_PLACE).powf(SHARE_OF_QUIET_THAT_STAYS_QUIET)).min(60.0) }
}

pub fn finish(x: &[[f32; 2]], gain: f32) -> Vec<[f32; 2]> { finish_as_part_of(x, x, gain) }

pub fn finish_as_part_of(whole: &[[f32; 2]], x: &[[f32; 2]], gain: f32) -> Vec<[f32; 2]> {
    let n = x.len();
    let (a, z) = ((RATE * 2 / 5).min(n / 4) as f32, (RATE * 6 / 5).min(n / 3) as f32);
    let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let faded = |x: &[[f32; 2]]| -> Vec<[f32; 2]> { x.iter().enumerate().map(|(i, v)| { let e = gain * ease(i as f32 / a) * ease((n - 1 - i) as f32 / z); [v[0] * e, v[1] * e] }).collect() };
    let mut o = faded(x);
    let eased = ease_of_sudden_swells(&faded(whole));
    turn_down(&mut o, &eased);
    hold(&mut o, 0.84);
    o
}

const BLOCK: usize = RATE / 50;

fn ease_of_sudden_swells(o: &[[f32; 2]]) -> Vec<f32> {
    const BLOCKS_HEARD_AHEAD: usize = 4;
    const LET_GO_PER_BLOCK: f32 = 0.94;
    let loud: Vec<f32> = o.chunks(BLOCK).map(|b| (b.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / (2 * b.len()) as f32).sqrt()).collect();
    if loud.len() < 3 { return vec![1.0; loud.len().max(1)]; }
    let mut heard = vec![0.0f32; loud.len()];
    let mut held = 0.0f32;
    for k in 0..loud.len() {
        let near = &loud[k.saturating_sub(BLOCKS_HEARD_AHEAD)..(k + BLOCKS_HEARD_AHEAD + 1).min(loud.len())];
        held = (near.iter().map(|v| v * v).sum::<f32>() / near.len() as f32).sqrt().max(held * LET_GO_PER_BLOCK);
        heard[k] = held;
    }
    let mut sorted = heard.clone();
    sorted.sort_by(f32::total_cmp);
    let calm = LOUDER_THAN_USUAL_BEFORE_THE_EAR_EASES * sorted[sorted.len() / 2].max(1e-6);
    heard.iter().map(|h| (calm / h.max(calm)).powf(SHARE_OF_A_SUDDEN_SWELL_EASED)).collect()
}

fn turn_down(o: &mut [[f32; 2]], eased: &[f32]) {
    for (i, v) in o.iter_mut().enumerate() {
        let at = (i as f32 / BLOCK as f32 - 0.5).clamp(0.0, (eased.len() - 1) as f32);
        let (k, t) = (at as usize, at.fract());
        let e = eased[k] + (eased[(k + 1).min(eased.len() - 1)] - eased[k]) * t;
        v[0] *= e; v[1] *= e;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{land, law};

    fn grown(seed: u64) -> (Ground, Life) {
        static LIVED_IN: crate::tests::GrownOnce<(Ground, Life)> = crate::tests::GrownOnce::new();
        LIVED_IN.world(seed, || grow(seed)).clone()
    }

    fn grow(seed: u64) -> (Ground, Life) {
        let mut r = law::Rates::default();
        let land = land::Land::born(seed);
        land.bend(&mut r);
        let mut g = crate::tests::plain_ground(seed).clone();
        let mut life = Life::seed(&g, seed, 24);
        for _ in 0..240 { life.step(&mut g, &r, seed); }
        (g, life)
    }

    fn hear(g: &Ground, life: &Life, force: Option<f32>, like: usize, spot: Option<(f32, f32)>) -> (Vec<f32>, (f32, f32), Vec<u8>) {
        let mut wind = Wind::of(g, 0.0);
        if let Some(f) = force { wind.force = f; }
        let flock = Flock::settle(g, life, g.seed);
        let flight = flock.fly(g, &wind, g.seed, 3.0, false);
        let motion = if force == Some(0.0) { Motion::default() } else { Motion::of(g, life, &wind, 3.0) };
        let w = World::of(g, life, &flock, &flight, &wind, &motion);
        let all = w.voices();
        let at = spot.unwrap_or_else(|| w.place(&all, Some(like)));
        let ear = Ear::new(g, at.0, at.1);
        let parts = arrive(&ear, &w.takes(&ear, &w.choose(&ear, &all), 3.0), g.seed);
        let mix: Vec<[f32; 2]> = (0..parts[0].len()).map(|i| parts.iter().fold([0.0; 2], |s, p| [s[0] + p[i][0], s[1] + p[i][1]])).collect();
        (parts.iter().map(|p| crate::tone::loudness(p)).collect(), at, crate::tone::wav(&finish(&mix, level(&mix))))
    }

    #[test]
    fn stopped_wind_and_still_branches_quiet_the_leaves_and_the_same_seed_sounds_the_same() {
        let (g, life) = grown(502);
        let (a, at, x) = hear(&g, &life, None, LEAVES, None);
        let (_, _, y) = hear(&g, &life, None, LEAVES, None);
        assert!(x == y, "one seed gave two sounds");
        let (b, _, _) = hear(&g, &life, Some(0.0), LEAVES, Some(at));
        for k in [BREEZE, LEAVES] { assert!(a[k] > 1e-4 && b[k] < 0.05 * a[k], "{}: windy {} still {}", STEMS[k], a[k], b[k]); }
    }

    fn decibels_apart(loud: f32, quiet: f32) -> f32 { 20.0 * (loud.max(1e-9) / quiet.max(1e-9)).log10() }

    fn mean_loudness(v: &[[f32; 2]]) -> f32 { (v.iter().map(|v| v[0] * v[0]).sum::<f32>() / v.len() as f32).sqrt() }

    #[test]
    fn a_sudden_loud_stretch_is_eased_and_an_even_sound_is_left_alone() {
        let hum = |i: usize| (i as f32 * 0.05).sin();
        let mut sudden: Vec<[f32; 2]> = (0..8 * RATE).map(|i| [hum(i) * if i > 6 * RATE { 0.6 } else { 0.05 }; 2]).collect();
        let mut even: Vec<[f32; 2]> = (0..8 * RATE).map(|i| [hum(i) * 0.05; 2]).collect();
        let before = even.clone();
        let ease = |x: &mut Vec<[f32; 2]>| { let eased = ease_of_sudden_swells(x); turn_down(x, &eased); };
        ease(&mut sudden);
        ease(&mut even);
        let jump = decibels_apart(mean_loudness(&sudden[7 * RATE..]), mean_loudness(&sudden[2 * RATE..4 * RATE]));
        assert!((3.0..11.0).contains(&jump), "{jump} dB");
        assert!(even == before);
    }

    fn breeze_alone(seed: u64, secs: f32, force: Option<f32>) -> (Wind, f32, Vec<f32>) {
        let (g, life) = grown(seed);
        let mut wind = Wind::of(&g, 0.0);
        if let Some(f) = force { wind.force = f; }
        let flock = Flock::settle(&g, &life, seed);
        let flight = flock.fly(&g, &wind, seed, secs, false);
        let motion = Motion::default();
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let v = w.voices().into_iter().filter(|v| v.stem == BREEZE).max_by(|a, b| a.loud.total_cmp(&b.loud)).expect("an open edge");
        let mut sound = vec![0.0f32; (secs * RATE as f32) as usize];
        w.play(&v, 7, secs, &mut sound);
        (wind.clone(), v.x, sound)
    }

    fn root_mean_square(v: &[f32]) -> f32 { (v.iter().map(|v| v * v).sum::<f32>() / v.len() as f32).sqrt() }

    #[test]
    fn a_breeze_does_not_swell_like_surf() {
        for seed in [833, 405] {
            let (_, _, sound) = breeze_alone(seed, 16.0, None);
            let seconds: Vec<f32> = sound.chunks_exact(RATE).map(root_mean_square).collect();
            let (most, least) = (seconds.iter().copied().fold(0.0, f32::max), seconds.iter().copied().fold(f32::MAX, f32::min));
            assert!(most > 0.0 && decibels_apart(most, least) < 12.0, "seed {seed}: {seconds:?}");
        }
    }

    #[test]
    fn a_breeze_rises_in_pitch_with_the_gust_and_has_no_hiss_like_rain() {
        const HISS_STARTS_HZ: f32 = 3000.0;
        for seed in [833, 405] {
            let (wind, x, sound) = breeze_alone(seed, 16.0, None);
            let half = RATE / 2;
            let crossings: Vec<f32> = sound.chunks_exact(half).map(|s| s.windows(2).filter(|p| p[0] < 0.0 && p[1] >= 0.0).count() as f32).collect();
            let gusts: Vec<f32> = (0..crossings.len()).map(|k| wind.at(x, 0.5 * k as f32 + 0.25)).collect();
            let follows = alike(&crossings, &gusts);
            let mut hiss = sound.clone();
            for _ in 0..3 { thin(&mut hiss, HISS_STARTS_HZ); }
            let below = decibels_apart(root_mean_square(&sound), root_mean_square(&hiss));
            println!("seed {seed}: pitch follows gust {follows:.2}, hiss {below:.0} dB below");
            assert!(follows > 0.6 && below > 34.0, "seed {seed}: pitch follows gust {follows}, hiss {below} dB below");
        }
    }

    #[test]
    fn a_light_wind_is_played_far_more_quietly_than_a_fresh_one() {
        let played = |force: f32| {
            let both: Vec<[f32; 2]> = breeze_alone(833, 4.0, Some(force)).2.iter().map(|v| [*v; 2]).collect();
            mean_loudness(&both) * level(&both)
        };
        let quieter = decibels_apart(played(1.0), played(0.5));
        println!("half the wind is played {quieter:.1} dB quieter");
        assert!(quieter > 7.0, "half the wind is played only {quieter:.1} dB quieter");
    }

    #[test]
    fn a_seep_is_heard_when_its_drop_is_seen_to_land() {
        let (g, _) = grown(405);
        let e = &g.seep.exits[0];
        let d = e.dripping(g.seed, 0, 8.0, 100.0);
        let first = (d.falls - d.lead).rem_euclid(d.wait);
        assert!(((first + d.lead - d.falls) / d.wait).fract().abs() < 1e-3);
        assert!(((8.0 / d.wait).round() - 8.0 / d.wait).abs() < 1e-3);
    }

    fn alike(a: &[f32], b: &[f32]) -> f32 {
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (ma, mb) = (mean(a), mean(b));
        let of = |x: &[f32], mx: f32, y: &[f32], my: f32| x.iter().zip(y).map(|(p, q)| (p - mx) * (q - my)).sum::<f32>();
        of(a, ma, b, mb) / (of(a, ma, a, ma) * of(b, mb, b, mb)).sqrt().max(1e-12)
    }

    fn smooth(v: &[f32], half: usize) -> Vec<f32> { (0..v.len()).map(|i| { let s = &v[i.saturating_sub(half)..(i + half + 1).min(v.len())]; s.iter().sum::<f32>() / s.len() as f32 }).collect() }

    const CONTACTS_TO_JUDGE_A_PLANT_BY: f32 = 20.0;
    const MOST_HEARINGS_OF_ONE_PLANT: f32 = 20.0;

    struct Plant { cells_per_second: f32, contacts_in_one_hearing: f32, seen: Vec<f32>, heard: Vec<f32>, heard_if_contacts_ignored_the_branch: Vec<f32> }

    impl Plant {
        fn is_sparse(&self) -> bool { self.contacts_in_one_hearing < CONTACTS_TO_JUDGE_A_PLANT_BY }

        fn likeness_to(&self, heard: &[f32], heard_late_by_looks: usize) -> f32 {
            const LOOKS_LEFT_OUT_AT_THE_START: usize = 10;
            const LOOKS_LEFT_OUT_AT_THE_END: usize = 20;
            let many = self.seen.len().min(heard.len()) - LOOKS_LEFT_OUT_AT_THE_END;
            alike(&self.seen[LOOKS_LEFT_OUT_AT_THE_START..many - heard_late_by_looks], &heard[LOOKS_LEFT_OUT_AT_THE_START + heard_late_by_looks..many])
        }
    }

    const MOST_UNLIKE_THEIR_SOUND: f32 = 0.05;

    fn share_unlike(likenesses: impl Iterator<Item = f32>) -> f32 {
        const LEAST_LIKENESS: f32 = 0.6;
        let all: Vec<f32> = likenesses.collect();
        all.iter().filter(|l| **l <= LEAST_LIKENESS).count() as f32 / all.len().max(1) as f32
    }

    fn loudness_at_each_look(w: &World, ear: &Ear, reverb: Option<&crate::tone::StereoReverb>, (v, h): &(Voice, Heard), luck: u64, secs: f32) -> Vec<f32> {
        let n = (secs * RATE as f32) as usize;
        let (mut mono, mut leaves) = (vec![0.0f32; n], Take { dry: vec![[0.0; 2]; n], wet: vec![0.0; n], shares: vec![] });
        w.play(v, luck, secs, &mut mono);
        ear.put(&mut mono, h, &mut leaves.dry, &mut leaves.wet);
        let step = (RATE as f32 / crate::motion::LOOKS_PER_SECOND) as usize;
        arrive_one(reverb, &leaves).chunks(step).map(|c| (c.iter().map(|v| v[0].sq() + v[1].sq()).sum::<f32>() / c.len() as f32).sqrt()).collect()
    }

    fn luck_of_each_hearing(first: u64, many: usize) -> impl Iterator<Item = u64> { std::iter::successors(Some(first), |s| Some(crate::rng::mix(*s))).take(many) }

    struct PreparedWorld {
        g: Ground,
        life: Life,
        wind: Wind,
        flock: Flock,
        flight: Flight,
        motion: Motion,
        ear: Ear,
        reverb: Option<crate::tone::StereoReverb>,
        plants: Vec<(Voice, Heard)>,
    }

    fn prepare_moving_world(seed: u64) -> PreparedWorld {
        const SECS: f32 = 16.0;
        let (g, life) = grown(seed);
        let wind = Wind::of(&g, SECS);
        let flock = Flock::settle(&g, &life, seed);
        let flight = flock.fly(&g, &wind, seed, SECS, true);
        let motion = Motion::of(&g, &life, &wind, SECS);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let all = w.voices();
        let at = w.place(&all, Some(LEAVES));
        let ear = Ear::new(&g, at.0, at.1);
        let clap = ear.room.clap(w.g.seed);
        let reverb = crate::tone::StereoReverb::new(&clap, (SECS * RATE as f32) as usize);
        let plants = w.choose(&ear, &all).into_iter().filter(|p| p.0.stem == LEAVES).collect();
        PreparedWorld { g, life, wind, flock, flight, motion, ear, reverb, plants }
    }

    fn evaluate_moving_plant(pw: &PreparedWorld, p: &(Voice, Heard)) -> Option<Plant> {
        const PLAINLY_MOVING_CELLS_PER_SECOND: f32 = 0.3;
        const LOOKS_SMOOTHED_OVER_EACH_SIDE: usize = 10;
        const SECS: f32 = 16.0;
        let w = World::of(&pw.g, &pw.life, &pw.flock, &pw.flight, &pw.wind, &pw.motion);
        let m = metres_per_cell(&pw.g);
        let Kind::Leaf { mass, long, dry, open, speeds } = p.0.kind.clone() else { return None };
        if speeds.is_empty() { return None; }
        let seen = smooth(&speeds, LOOKS_SMOOTHED_OVER_EACH_SIDE);
        let cells_per_second = seen.iter().sum::<f32>() / seen.len() as f32 / m;
        if cells_per_second <= PLAINLY_MOVING_CELLS_PER_SECOND { return None; }
        let made = speeds.iter().map(|s| share_of_leaf_contacts_made(s / LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND)).sum::<f32>() / speeds.len() as f32;
        let contacts_in_one_hearing = made * most_leaf_contacts_a_second(mass, long, dry) * SECS;
        let hearings = (CONTACTS_TO_JUDGE_A_PLANT_BY / contacts_in_one_hearing.max(1e-3)).ceil().clamp(1.0, MOST_HEARINGS_OF_ONE_PLANT) as usize;
        let on_average = |p: &(Voice, Heard)| {
            let mut sum = vec![0.0f32; (SECS * crate::motion::LOOKS_PER_SECOND) as usize];
            for luck in luck_of_each_hearing(w.seed_of(&p.0), hearings) { for (s, l) in sum.iter_mut().zip(loudness_at_each_look(&w, &pw.ear, pw.reverb.as_ref(), p, luck, SECS)) { *s += l / hearings as f32; } }
            smooth(&sum, LOOKS_SMOOTHED_OVER_EACH_SIDE)
        };
        let heard = on_average(p);
        let speed_that_makes_as_many_contacts = LEAF_SPEED_THAT_RUSTLES_LIKE_A_FRESH_BREEZE_METRES_PER_SECOND * (2.2 * made).sqrt();
        let mut heedless = p.clone();
        heedless.0.kind = Kind::Leaf { mass, long, dry, open, speeds: vec![speed_that_makes_as_many_contacts; speeds.len()] };
        let heard_if_contacts_ignored_the_branch = on_average(&heedless);
        Some(Plant { cells_per_second, contacts_in_one_hearing, seen, heard, heard_if_contacts_ignored_the_branch })
    }

    #[test]
    fn leaf_contacts_follow_the_branch_on_average_over_many_hearings() {
        const FEWEST_MOVING_WORLDS: usize = 4;
        const FEWEST_SPARSE_PLANTS: usize = 20;
        const LOOKS_CLEARLY_LATE: usize = 25;
        const WORKERS: usize = 12;
        let seeds = [1u64, 2, 4, 6, 11, 14, 17, 20, 28, 405, 422, 473, 482, 521, 541, 562, 709, 811, 833, 837];
        let next_seed = std::sync::atomic::AtomicUsize::new(0);
        let mut prepared: Vec<(usize, PreparedWorld)> = std::thread::scope(|t| {
            let (seeds, next_seed) = (&seeds, &next_seed);
            (0..WORKERS).map(|_| t.spawn(move || {
                let mut out = Vec::new();
                loop {
                    let idx = next_seed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if idx >= seeds.len() { break; }
                    out.push((idx, prepare_moving_world(seeds[idx])));
                }
                out
            })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().expect("world")).collect()
        });
        prepared.sort_by_key(|(idx, _)| *idx);
        let prepared: Vec<PreparedWorld> = prepared.into_iter().map(|(_, w)| w).collect();
        let tasks: Vec<(usize, usize)> = prepared.iter().enumerate().flat_map(|(wi, w)| (0..w.plants.len()).map(move |pi| (wi, pi))).collect();
        let next_task = std::sync::atomic::AtomicUsize::new(0);
        let mut done: Vec<(usize, usize, Option<Plant>)> = std::thread::scope(|t| {
            let (prepared, tasks, next_task) = (&prepared, &tasks, &next_task);
            (0..WORKERS.min(tasks.len().max(1))).map(|_| t.spawn(move || {
                let mut out = Vec::new();
                loop {
                    let idx = next_task.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if idx >= tasks.len() { break; }
                    let (wi, pi) = tasks[idx];
                    out.push((wi, pi, evaluate_moving_plant(&prepared[wi], &prepared[wi].plants[pi])));
                }
                out
            })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().expect("plant")).collect()
        });
        done.sort_by_key(|(wi, pi, _)| (*wi, *pi));
        let mut worlds: Vec<Vec<Plant>> = (0..prepared.len()).map(|_| Vec::new()).collect();
        for (wi, _, plant) in done { if let Some(p) = plant { worlds[wi].push(p); } }
        let moving = worlds.iter().filter(|w| !w.is_empty()).count();
        let plants: Vec<&Plant> = worlds.iter().flatten().collect();
        let sparse: Vec<&Plant> = plants.iter().copied().filter(|p| p.is_sparse()).collect();
        let mut worst: Vec<(f32, f32, f32)> = plants.iter().map(|p| (p.likeness_to(&p.heard, 0), p.contacts_in_one_hearing, p.cells_per_second)).collect();
        worst.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("worst (likeness, contacts in one hearing, cells a second): {:.2?}", &worst[..worst.len().min(12)]);
        let too_few = plants.iter().filter(|p| p.contacts_in_one_hearing * MOST_HEARINGS_OF_ONE_PLANT < CONTACTS_TO_JUDGE_A_PLANT_BY).count();
        println!("each plant heard at most {MOST_HEARINGS_OF_ONE_PLANT} times; {too_few} of {} plants make fewer than {CONTACTS_TO_JUDGE_A_PLANT_BY} contacts even so", plants.len());
        assert!(moving >= FEWEST_MOVING_WORLDS && sparse.len() >= FEWEST_SPARSE_PLANTS, "{moving} worlds move, {} sparse plants", sparse.len());
        for (which, plants) in [("all", &plants), ("sparse", &sparse)] {
            let own = share_unlike(plants.iter().map(|p| p.likeness_to(&p.heard, 0)));
            let faults = [
                ("late", share_unlike(plants.iter().map(|p| p.likeness_to(&p.heard, LOOKS_CLEARLY_LATE)))),
                ("another plant's", share_unlike(plants.iter().enumerate().map(|(i, p)| p.likeness_to(&plants[(i + plants.len() / 2) % plants.len()].heard, 0)))),
                ("heedless of the branch", share_unlike(plants.iter().map(|p| p.likeness_to(&p.heard_if_contacts_ignored_the_branch, 0)))),
            ];
            println!("{which}: {} plants, unlike their own sound {own:.3}, with a faulty sound {faults:.3?}", plants.len());
            for (fault, unlike) in faults { assert!(unlike > MOST_UNLIKE_THEIR_SOUND, "{which} plants: a sound that is {fault} goes unnoticed: {unlike}"); }
        }
        let own = share_unlike(worst.iter().map(|w| w.0));
        assert!(own <= MOST_UNLIKE_THEIR_SOUND, "{own} of {} plants do not match their own sound", plants.len());
    }

    #[test]
    fn each_sort_keeps_its_own_name_and_limit() {
        let named = [(BREEZE, "breeze"), (LEAVES, "leaves"), (STALKS, "stems"), (MOUTHS, "mouths"), (WAVES, "waves"), (FALLS, "falls"), (DRIPS, "drips"), (PUMPS, "pumps"), (LIMBS, "limbs"), (CREAKS, "creaks"), (WINGS, "wings"), (RAIN, "rain"), (BREAKS, "breaks")];
        for (k, name) in named { assert_eq!(STEMS[k], name); }
        assert_eq!([WINGS, RAIN, BREAKS].map(|k| SORTS[k].most_voices), [14, 16, 24]);
    }

    #[test]
    fn a_step_is_heard_when_a_moving_foot_is_drawn_coming_to_rest() {
        const FRAME_SECONDS: f32 = 1.0 / 30.0;
        let (mut before, mut after, mut feet) = (0.0f32, 0.0f32, 0);
        for seed in [521, 482, 422, 833] {
            let (g, mut life) = grown(seed);
            life.set_out(&g, seed, 8.0);
            for b in life.bodies.iter().filter(|b| b.alive && b.walk.is_some()) {
                for t in b.touches(&g, 7.0).iter().filter(|t| !t.drags && t.sec > 4.0 * FRAME_SECONDS) {
                    let drawn = |frames: f32| { let n = &b.stride_at(&g, t.sec + (frames + 0.5) * FRAME_SECONDS).n[t.node as usize]; (n.x, n.y) };
                    let went = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) / b_cells_a_frame(t.cells_per_second);
                    before += went(drawn(-4.0), drawn(-1.0)).min(9.0);
                    after += went(drawn(1.0), drawn(4.0)).min(9.0);
                    feet += 1;
                }
            }
        }
        println!("{feet} footfalls; foot speed over body speed {:.2} before, {:.2} after", before / feet as f32 / 3.0, after / feet as f32 / 3.0);
        assert!(feet > 20 && before > 2.0 * after, "{feet} footfalls, {before} before, {after} after");
    }

    fn b_cells_a_frame(cells_per_second: f32) -> f32 { cells_per_second / 30.0 }

    #[test]
    fn a_heart_is_heard_only_when_its_body_is_drawn_swelling() {
        for seed in [521, 541] {
            let (g, life) = grown(seed);
            let wind = Wind::of(&g, 8.0);
            let swings = life.swings(&g, &wind, 8.0);
            let looks: Vec<Life> = (0..40).map(|k| swings.at(k as f32 * 0.2)).collect();
            let (flock, motion) = (Flock::settle(&g, &life, seed), Motion::default());
            let flight = flock.fly(&g, &wind, seed, 8.0, true);
            let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
            for v in w.voices().iter().filter(|v| v.stem == PUMPS) {
                let who = life.bodies.iter().position(|b| b.alive && b.throb(&wind).is_some_and(|t| (b.n[t.heart].x, b.n[t.heart].y) == (v.x, v.y))).expect("a body for each heart");
                let swings = (0..life.bodies[who].n.len()).filter(|n| life.bodies[who].n[*n].alive).map(|n| {
                    let wide = looks.iter().map(|l| l.bodies[who].n[n].r);
                    wide.clone().fold(0.0, f32::max) - wide.fold(f32::MAX, f32::min)
                }).fold(0.0, f32::max);
                assert!(swings > 0.8, "seed {seed}: a heart is heard but its body swells {swings} cells");
            }
        }
    }

    #[test]
    fn a_heart_far_from_the_camera_does_not_gurgle_like_a_stream() {
        const SECS: f32 = 6.0;
        let (g, life) = grown(502);
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, SECS, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let above_the_thump = |close: f32| {
            let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
            w.play(&Voice { stem: PUMPS, x: 0.0, y: 0.0, loud: 0.3, kind: Kind::Pump { hz: 1.0, wide: 0.08, phase: 2.4, close } }, 7, SECS, &mut o);
            for _ in 0..3 { thin(&mut o, 500.0); }
            root_mean_square(&o)
        };
        let (close, far) = (above_the_thump(1.0), above_the_thump(0.0));
        assert!(close > 2.0 * far, "close {close} far {far}");
    }

    #[test]
    fn a_thing_leaving_the_picture_fades_and_never_cuts_off() {
        const PLACES: usize = 200;
        let shown = Shown { left: 100.0, top: 0.0, wide: 400.0, high: 300.0 };
        let shares: Vec<f32> = (0..PLACES).map(|k| shown.share_in_view(450.0 + k as f32, 100.0)).collect();
        assert!(shares[0] == 1.0 && shares[PLACES - 1] == 0.0);
        assert!(shares.windows(2).all(|p| p[0] >= p[1] && p[0] - p[1] < 0.05));
    }

    #[test]
    fn leaf_contacts_keep_no_even_beat() {
        const SECS: f32 = 12.0;
        let (g, life) = grown(502);
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, SECS, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
        w.play(&Voice { stem: LEAVES, x: 200.0, y: 100.0, loud: 0.3, kind: Kind::Leaf { mass: 9.0, long: 0.05, dry: 0.5, open: 1.0, speeds: vec![0.35; 300] } }, 7, SECS, &mut o);
        let most = strongest_even_beat(&o);
        assert!(most < MOST_REPEAT_WITHOUT_AN_EVEN_BEAT, "the contacts repeat: {most}");
    }

    #[test]
    fn an_even_beat_is_noticed() {
        const BEATS_A_SECOND: usize = 8;
        const CLICK_SAMPLES: usize = RATE as usize / 50;
        let every = RATE as usize / BEATS_A_SECOND;
        let beat: Vec<f32> = (0..12 * RATE as usize).map(|i| if i % every < CLICK_SAMPLES { if i % 2 == 0 { 0.3 } else { -0.3 } } else { 0.0 }).collect();
        let most = strongest_even_beat(&beat);
        assert!(most >= MOST_REPEAT_WITHOUT_AN_EVEN_BEAT, "an even beat goes unnoticed: {most}");
    }

    const MOST_REPEAT_WITHOUT_AN_EVEN_BEAT: f32 = 0.35;

    fn strongest_even_beat(o: &[f32]) -> f32 {
        const LOOKS_A_SECOND: usize = 100;
        let level: Vec<f32> = o.chunks(RATE as usize / LOOKS_A_SECOND).map(root_mean_square).collect();
        (4..LOOKS_A_SECOND).map(|late| alike(&level[..level.len() - late], &level[late..])).fold(0.0, f32::max)
    }

    fn short_clear_tones_share(o: &[f32]) -> f32 {
        let mut above = o.to_vec();
        for _ in 0..3 { thin(&mut above, 400.0); }
        root_mean_square(&above) / root_mean_square(o).max(1e-9)
    }

    #[test]
    fn small_bodies_seen_from_afar_beat_without_bubbling() {
        const SECS: f32 = 6.0;
        const SMALL_BESIDE_THE_WIDTH_SHOWN: f32 = 0.01;
        let mut heard = 0;
        for seed in [502, 521, 541, 833] {
            let (g, life) = grown(seed);
            let m = metres_per_cell(&g);
            let wind = Wind::of(&g, SECS);
            let (flock, motion) = (Flock::settle(&g, &life, seed), Motion::default());
            let flight = flock.fly(&g, &wind, seed, SECS, true);
            let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
            for v in w.voices().iter().filter(|v| matches!(v.kind, Kind::Pump { wide, .. } if wide < SMALL_BESIDE_THE_WIDTH_SHOWN * W as f32 * m)).take(3) {
                let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
                w.play(v, 7, SECS, &mut o);
                let mut with_bubbles = vec![0.0f32; o.len()];
                let Kind::Pump { hz, wide, phase, .. } = v.kind else { continue };
                w.play(&Voice { kind: Kind::Pump { hz, wide, phase, close: 1.0 }, ..v.clone() }, 7, SECS, &mut with_bubbles);
                heard += 1;
                assert!(short_clear_tones_share(&o) < 0.9 * short_clear_tones_share(&with_bubbles), "seed {seed}: a small far body bubbles");
            }
        }
        assert!(heard > 0, "no small body beats in any of the worlds");
    }

    #[test]
    fn leaves_are_separate_contacts_and_no_steady_hiss() {
        const SECS: f32 = 12.0;
        let (g, life) = grown(502);
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, SECS, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
        w.play(&Voice { stem: LEAVES, x: 200.0, y: 100.0, loud: 0.3, kind: Kind::Leaf { mass: 9.0, long: 0.05, dry: 0.5, open: 1.0, speeds: vec![0.35; 300] } }, 7, SECS, &mut o);
        let mut level: Vec<f32> = o.chunks(RATE as usize / 200).map(root_mean_square).collect();
        let whole = root_mean_square(&level);
        level.sort_by(f32::total_cmp);
        let steady = level[level.len() / 2] / whole;
        assert!(steady < 0.5, "the leaves hiss without a break: {steady}");
    }

    #[test]
    fn a_tiny_thing_beside_the_listener_is_heard_from_where_the_camera_stands() {
        let (g, life) = grown(833);
        let wind = Wind::of(&g, 3.0);
        let (flock, motion) = (Flock::settle(&g, &life, 833), Motion::default());
        let flight = flock.fly(&g, &wind, 833, 3.0, true);
        let ear = Ear::new(&g, 466.0, 392.0);
        let beside = Voice { stem: STALKS, x: 468.0, y: 392.0, loud: 0.1, kind: Kind::Stalk { thick: 0.1, run: 4.0, open: 1.0, seen: 1.0 } };
        let gain = |shown: Shown| World { shown, ..World::of(&g, &life, &flock, &flight, &wind, &motion) }.reaches(&ear, &beside).gain;
        let (whole, close) = (gain(Shown::whole()), gain(Shown { left: 440.0, top: 370.0, wide: 80.0, high: 50.0 }));
        assert!(close > 2.5 * whole, "whole world shown {whole}, shown close {close}");
    }

    #[test]
    fn what_passes_the_listener_swells_smoothly_and_stays_louder_near_than_far_without_covering_the_rest() {
        let (g, life) = grown(833);
        let wind = Wind::of(&g, 3.0);
        let (flock, motion) = (Flock::settle(&g, &life, 833), Motion::default());
        let flight = flock.fly(&g, &wind, 833, 3.0, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let ear = Ear::new(&g, 466.0, 392.0);
        let at_distance = |metres: f32| w.from_where_the_camera_stands(&ear, Heard { far: metres, gain: 1.0 / (1.0 + metres), cut: 20_000.0, side: 0.0, room: 0.1 }).gain;
        let passing: Vec<f32> = (-300..=300).map(|k| at_distance((k as f32 * 0.1).abs())).collect();
        assert!(passing[..=300].windows(2).all(|p| p[1] >= p[0]) && passing[300..].windows(2).all(|p| p[1] <= p[0]), "not nearest at its loudest");
        assert!(passing.windows(2).all(|p| decibels_apart(p[0].max(p[1]), p[0].min(p[1])) < 0.5), "the passing thing jumps");
        assert!(decibels_apart(at_distance(0.0), at_distance(30.0)) > 6.0, "near and far sound alike");
        let several_beside = 5.0f32.sqrt() * at_distance(0.3);
        assert!(decibels_apart(several_beside, at_distance(10.0)) < 12.0, "five things beside the listener cover one ten metres off");
    }

    #[test]
    fn a_pour_is_heard_by_how_much_runs_and_stops_when_it_stops() {
        const SECS: f32 = 4.0;
        let (g, life) = grown(502);
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, SECS, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let poured = |cells: f32| {
            let given: Vec<Given> = (0..30).map(|k| Given { sec: 1.0 + k as f32 / 30.0, x: 300.0, y: 200.0, what: Gives::Fluid, cells, cells_per_second: 25.0 }).collect();
            let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
            w.play(&Voice { stem: BREAKS, x: 300.0, y: 200.0, loud: 0.3, kind: Kind::Breaks { given } }, 7, SECS, &mut o);
            o
        };
        let (rush, trickle) = (poured(25.0), poured(1.0));
        let during = |o: &[f32]| root_mean_square(&o[RATE..2 * RATE]);
        assert!(decibels_apart(during(&rush), during(&trickle)) > 8.0, "a rush sounds no louder than a trickle");
        assert!(during(&rush) > 20.0 * root_mean_square(&rush[(2.6 * RATE as f32) as usize..]), "it runs on after the water has stopped");
        assert!(root_mean_square(&rush[..(0.99 * RATE as f32) as usize]) < 1e-6, "it is heard before it runs");
    }

    fn heard_in_a_sea(sounds: &[(usize, Sight, &dyn Fn(f32) -> f32)]) -> Vec<[f32; 2]> {
        const SECS: usize = 12;
        let mut parts = vec![vec![[0.0f32; 2]; SECS * RATE]; STEMS.len()];
        let mut takes: Vec<Take> = STEMS.iter().map(|_| Take { dry: vec![], wet: vec![], shares: vec![] }).collect();
        for (stem, sight, loud) in sounds {
            for (i, v) in parts[*stem].iter_mut().enumerate() { *v = [loud(i as f32 / RATE as f32) * if i % 2 == 0 { 1.0 } else { -1.0 }; 2]; }
            takes[*stem].shares.push(Share { stem: *stem, x: 0.0, y: 0.0, metres: 1.0, power: 1.0, sight: *sight });
        }
        hold_swimmers_under_the_water(&mut parts, &takes);
        parts.swap_remove(SWIMS)
    }

    fn one_side(x: &[[f32; 2]]) -> Vec<f32> { x.iter().map(|v| v[0]).collect() }

    fn quarter_seconds(x: &[[f32; 2]]) -> Vec<f32> { one_side(x).chunks(RATE / 4).map(root_mean_square).collect() }

    #[test]
    fn swimmers_stay_under_the_water_that_is_seen() {
        const DROP_LOUD: f32 = 0.2;
        const DROP_SECONDS: f32 = 0.05;
        let steady = |_: f32| 0.02;
        let dripping = |sec: f32| if sec.fract() < DROP_SECONDS { DROP_LOUD } else { 0.0 };
        let water: [(usize, &dyn Fn(f32) -> f32, f32); 2] = [(WAVES, &steady, 0.02), (DRIPS, &dripping, DROP_LOUD * DROP_SECONDS.sqrt())];
        for (stem, loud, level) in water {
            let held = root_mean_square(&one_side(&heard_in_a_sea(&[(stem, Sight::Drawn, loud), (SWIMS, Sight::Drawn, &|_| 0.1)])));
            assert!((decibels_apart(level, held) - 3.0).abs() < 0.5, "{} at {level}, swimmers at {held}", STEMS[stem]);
        }
    }

    #[test]
    fn a_lone_loud_drop_does_not_make_the_swimmers_jump() {
        let drop = |sec: f32| if (6.0..6.05).contains(&sec) { 0.5 } else { 0.0 };
        let without = quarter_seconds(&heard_in_a_sea(&[(WAVES, Sight::Drawn, &|_| 0.02), (SWIMS, Sight::Drawn, &|_| 0.1)]));
        let with = quarter_seconds(&heard_in_a_sea(&[(WAVES, Sight::Drawn, &|_| 0.02), (DRIPS, Sight::Drawn, &drop), (SWIMS, Sight::Drawn, &|_| 0.1)]));
        assert!(without.iter().zip(&with).all(|(a, b)| decibels_apart(a.max(*b), a.min(*b)) < 0.5), "{without:?} {with:?}");
    }

    #[test]
    fn the_swimmers_follow_the_water_slowly() {
        let rising = |sec: f32| if sec < 6.0 { 0.01 } else { 0.05 };
        let held = quarter_seconds(&heard_in_a_sea(&[(WAVES, Sight::Drawn, &rising), (SWIMS, Sight::Drawn, &|_| 0.1)]));
        assert!(held.windows(2).all(|p| decibels_apart(p[0].max(p[1]), p[0].min(p[1])) < 3.5), "{held:?}");
        assert!(decibels_apart(held[held.len() - 1], held[0]) > 10.0, "they never follow it: {held:?}");
    }

    #[test]
    fn swimmers_are_only_ever_turned_down() {
        let quiet = heard_in_a_sea(&[(WAVES, Sight::Drawn, &|_| 0.05), (SWIMS, Sight::Drawn, &|_| 0.01)]);
        assert!(quiet.iter().all(|v| (v[0].abs() - 0.01).abs() < 1e-6));
    }

    #[test]
    fn swimmers_keep_a_low_level_where_no_water_is_heard() {
        let faint = |_: f32| 1e-4;
        let off_the_screen = |_: f32| 0.05;
        let swimming = |_: f32| 0.1;
        let views: [&[(usize, Sight, &dyn Fn(f32) -> f32)]; 3] = [
            &[(SWIMS, Sight::Drawn, &swimming)],
            &[(WAVES, Sight::Drawn, &faint), (SWIMS, Sight::Drawn, &swimming)],
            &[(WAVES, Sight::Unseen, &off_the_screen), (SWIMS, Sight::Drawn, &swimming)],
        ];
        for view in views {
            let held = root_mean_square(&one_side(&heard_in_a_sea(view)));
            assert!((held / LOUDEST_SWIMMERS_WITH_NO_WATER_HEARD - 1.0).abs() < 0.02, "{held}");
        }
    }

    #[test]
    fn the_parts_of_a_sound_are_eased_as_the_whole_is() {
        let hum = |i: usize, step: f32| (i as f32 * step).sin();
        let calm: Vec<[f32; 2]> = (0..8 * RATE).map(|i| [0.02 * hum(i, 0.05); 2]).collect();
        let burst: Vec<[f32; 2]> = (0..8 * RATE).map(|i| [if (4 * RATE..5 * RATE).contains(&i) { 0.3 * hum(i, 0.11) } else { 0.0 }; 2]).collect();
        let whole: Vec<[f32; 2]> = calm.iter().zip(&burst).map(|(a, b)| [a[0] + b[0], a[1] + b[1]]).collect();
        let (all, one, two) = (finish(&whole, 1.0), finish_as_part_of(&whole, &calm, 1.0), finish_as_part_of(&whole, &burst, 1.0));
        assert!(all.iter().zip(one.iter().zip(&two)).all(|(w, (a, b))| (w[0] - a[0] - b[0]).abs() < 1e-3));
    }

    fn a_sea_and_its_swimmers(seed: u64, secs: f32) -> (Ground, Life, Sea, Shoals) {
        let (g, life) = grown(seed);
        let sea = Sea::settle(&g);
        let shoals = Shoals::settle(&g, &sea, &life, secs, true, |_| vec![]);
        (g, life, sea, shoals)
    }

    #[test]
    fn a_swimmer_is_heard_at_each_stroke_of_its_tail_and_a_large_one_lower_and_louder() {
        const SECS: f32 = 8.0;
        let (g, life, sea, shoals) = [215, 182, 198, 197, 195].into_iter().map(|seed| a_sea_and_its_swimmers(seed, SECS)).find(|w| w.3.each.len() > 40).expect("a sea with swimmers");
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, g.seed), Motion::default());
        let flight = flock.fly(&g, &wind, g.seed, SECS, true);
        let w = World { sea: Some(&sea), shoals: Some(&shoals), ..World::of(&g, &life, &flock, &flight, &wind, &motion) };
        let voices: Vec<Voice> = w.voices().into_iter().filter(|v| v.stem == SWIMS).collect();
        let long = |v: &Voice| if let Kind::Swim { who } = v.kind { shoals.each[who].long } else { 0.0 };
        let largest = voices.iter().max_by(|a, b| long(a).total_cmp(&long(b))).expect("a large swimmer");
        let smallest = voices.iter().min_by(|a, b| long(a).total_cmp(&long(b))).expect("a small swimmer");
        assert!(largest.loud > 1.5 * smallest.loud, "large {} small {}", largest.loud, smallest.loud);
        let Kind::Swim { who } = largest.kind else { unreachable!() };
        let ear = Ear::new(&g, largest.x, largest.y);
        let (mut dry, mut wet) = (vec![[0.0f32; 2]; SECS as usize * RATE], vec![0.0f32; SECS as usize * RATE]);
        w.swim(&ear, largest, who, 7, SECS, &mut dry, &mut wet);
        let (one, line) = (shoals.each[who], &shoals.lines[shoals.each[who].line]);
        let sweeps = |sec: f32| (TAU * (shoals.at(sec)[who].strokes + one.luck) - TAU / line.wave_over_long()).cos().sq();
        let (mut on, mut off) = (0.0f32, 0.0f32);
        let sweeping: Vec<bool> = (0..=dry.len() / 200).map(|k| sweeps(k as f32 * 200.0 / RATE as f32) > 0.5).collect();
        for (i, x) in dry.iter().enumerate() { if sweeping[i / 200] { on += x[0].sq() + x[1].sq(); } else { off += x[0].sq() + x[1].sq(); } }
        assert!(on > 2.0 * off && on > 0.0, "{on} while the tail sweeps, {off} while it turns");
    }

    #[test]
    fn a_drop_out_of_the_picture_is_far_quieter_than_one_in_it() {
        let (g, life) = grown(833);
        let wind = Wind::of(&g, 3.0);
        let (flock, motion) = (Flock::settle(&g, &life, 833), Motion::default());
        let flight = flock.fly(&g, &wind, 833, 3.0, true);
        let w = World { shown: Shown { left: 300.0, top: 200.0, wide: 300.0, high: 200.0 }, ..World::of(&g, &life, &flock, &flight, &wind, &motion) };
        let ear = Ear::new(&g, 450.0, 300.0);
        let drop = |x: f32| Voice { stem: DRIPS, x, y: 300.0, loud: 0.2, kind: Kind::Drip { every: 1.0, seen_landing_first: 0.5, drop: 1.0, pool: true, hard: 0.5, bead: 0.002 } };
        let (seen, unseen) = (w.reaches(&ear, &drop(590.0)).gain, w.reaches(&ear, &drop(660.0)).gain);
        assert!(unseen < 0.35 * seen, "in the picture {seen}, out of it {unseen}");
    }

    #[test]
    fn leaves_that_no_branch_moves_make_no_sound() {
        let (g, life) = grown(502);
        let wind = Wind::of(&g, 3.0);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, 3.0, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let mut o = vec![0.0f32; 3 * RATE as usize];
        w.play(&Voice { stem: LEAVES, x: 200.0, y: 100.0, loud: 0.3, kind: Kind::Leaf { mass: 9.0, long: 0.05, dry: 0.5, open: 1.0, speeds: vec![] } }, 7, 3.0, &mut o);
        assert!(root_mean_square(&o) < 1e-6);
    }

    #[test]
    fn a_beat_is_heard_each_time_the_pulse_is_drawn_and_on_small_speakers() {
        const SECS: f32 = 12.0;
        let (g, life) = grown(502);
        let wind = Wind::of(&g, SECS);
        let (flock, motion) = (Flock::settle(&g, &life, 502), Motion::default());
        let flight = flock.fly(&g, &wind, 502, SECS, true);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let (hz, phase) = (1.0, 2.4);
        let v = Voice { stem: PUMPS, x: 0.0, y: 0.0, loud: 0.3, kind: Kind::Pump { hz, wide: 0.08, phase, close: 1.0 } };
        let mut o = vec![0.0f32; (SECS * RATE as f32) as usize];
        w.play(&v, 7, SECS, &mut o);
        let mut high = o.iter().map(|x| [*x; 2]).collect::<Vec<_>>();
        for s in 0..2 { let mut one: Vec<f32> = high.iter().map(|v| v[s]).collect(); thin(&mut one, 300.0); for (h, x) in high.iter_mut().zip(one) { h[s] = x; } }
        let near_beat = |sec: f32| { let widest = (TAU * hz * sec + phase).sin(); widest > 0.0 };
        let (mut on, mut off) = (0.0f32, 0.0f32);
        for (i, x) in high.iter().enumerate() { if near_beat(i as f32 / RATE as f32) { on += x[0].sq(); } else { off += x[0].sq(); } }
        assert!(on > 1.5 * off && on > 0.0, "above 300 Hz: {on} while swollen, {off} while not");
        assert!(crate::tone::loudness(&high) > 0.10 * crate::tone::loudness(&o.iter().map(|x| [*x; 2]).collect::<Vec<_>>()), "nothing left on a small speaker");
    }

    #[test]
    fn branches_near_rock_bend_without_jumping() {
        for seed in [833, 521] {
            let (g, life) = grown(seed);
            let jump = Motion::of(&g, &life, &Wind::of(&g, 8.0), 8.0).sharpest_jump();
            println!("sharpest jump, seed {seed}: {jump:.2} m/s");
            assert!(jump < 0.6, "seed {seed}: a branch jumps at {jump} m/s for one look");
        }
    }

    fn one_break(what: Gives) -> Vec<f32> {
        let (g, life) = grown(3);
        let (wind, motion) = (Wind::of(&g, 0.0), Motion::of(&g, &life, &Wind::of(&g, 0.0), 1.0));
        let flock = Flock::settle(&g, &life, g.seed);
        let flight = flock.fly(&g, &wind, g.seed, 1.0, false);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let mut o = vec![0.0; 2 * RATE];
        w.breaking(&Given { sec: 0.5, x: 200.0, y: 200.0, what, cells: 120.0, cells_per_second: 90.0 }, &mut o, &mut Rng::new(5));
        o
    }

    #[test]
    fn a_break_is_heard_from_its_own_second_and_never_rings_high() {
        for what in [Gives::Rock { hard: 1.0 }, Gives::Rock { hard: 0.1 }, Gives::Fluid] {
            let o = one_break(what);
            assert!(o[..RATE / 2].iter().all(|v| *v == 0.0), "{what:?} before it breaks");
            let all = root_mean_square(&o[RATE / 2..]);
            let steps: Vec<f32> = o.windows(2).map(|w| w[1] - w[0]).collect();
            let hz = root_mean_square(&steps[RATE / 2..]) / all * RATE as f32 / TAU;
            assert!(all > 1e-3 && hz < 1500.0, "{what:?} loudness {all}, middle pitch {hz}");
        }
    }

    #[test]
    fn a_front_swells_low_and_fades_as_the_threads_empty() {
        let (g, life) = grown(3);
        let wind = Wind::of(&g, 0.0);
        let (flock, motion) = (Flock::settle(&g, &life, g.seed), Motion::of(&g, &life, &wind, 1.0));
        let flight = flock.fly(&g, &wind, g.seed, 1.0, false);
        let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
        let steps: Vec<Given> = (0..90).map(|k| Given { sec: 1.0 + k as f32 / 30.0, x: 200.0, y: 200.0, what: Gives::Front { full: 1.0 - k as f32 / 90.0 }, cells: 8.0, cells_per_second: 240.0 }).collect();
        let mut o = vec![0.0; 5 * RATE];
        w.front(&steps, 7, &mut o);
        let loud = |a: f32, b: f32| root_mean_square(&o[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        assert!(loud(0.0, 0.7) < 0.02 * loud(1.2, 2.0), "before {} during {}", loud(0.0, 0.7), loud(1.2, 2.0));
        assert!(loud(3.2, 3.9) < 0.5 * loud(1.2, 2.0), "late {} early {}", loud(3.2, 3.9), loud(1.2, 2.0));
        let steps: Vec<f32> = o.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(root_mean_square(&steps) / root_mean_square(&o) * (RATE as f32) / TAU < 900.0);
        assert!(o[..RATE].iter().all(|v| v.abs() < 1e-4), "heard before it starts");
    }

    #[test]
    fn with_the_whole_world_shown_nothing_unseen_is_heard() {
        for seed in [833, 3] {
            let (g, life) = grown(seed);
            let wind = Wind::of(&g, 0.0);
            let (flock, motion) = (Flock::settle(&g, &life, g.seed), Motion::of(&g, &life, &wind, 1.0));
            let flight = flock.fly(&g, &wind, g.seed, 1.0, false);
            let w = World::of(&g, &life, &flock, &flight, &wind, &motion);
            assert!(w.voices().iter().all(|v| w.sight(v) != Sight::Unseen), "seed {seed}");
        }
    }

    #[test]
    fn far_water_off_the_screen_stays_faint_however_much_there_is() {
        let (g, life) = grown(833);
        let wind = Wind::of(&g, 0.0);
        let (flock, motion) = (Flock::settle(&g, &life, g.seed), Motion::of(&g, &life, &wind, 1.0));
        let flight = flock.fly(&g, &wind, g.seed, 1.0, false);
        let w = World { shown: Shown { left: 0.0, top: 0.0, wide: 240.0, high: 140.0 }, ..World::of(&g, &life, &flock, &flight, &wind, &motion) };
        let ear = Ear::new(&g, 120.0, 70.0);
        let far = |many: usize| w.choose(&ear, &(0..many).map(|k| Voice { stem: FALLS, x: 900.0 + k as f32, y: 80.0, loud: 0.5, kind: Kind::Fall { drop: 3.0, flow: 1.0, pool: true } }).collect::<Vec<_>>()).len();
        assert_eq!(far(200), far(2));
    }

    #[test]
    fn no_sort_covers_the_rest_and_what_is_off_the_screen_is_not_lifted() {
        let share = |stem: usize, sight: Sight| Share { stem, x: 0.0, y: 0.0, metres: 1.0, power: 1.0, sight };
        let steady = |level: f32| (0..RATE).map(|i| { let v = level * (i as f32 * 0.05).sin(); [v, v] }).collect::<Vec<_>>();
        let (loud, middling, faint, unseen) = (1.0, 0.1, 0.01, 0.01);
        let sorts = [(BREEZE, loud, Sight::Drawn), (LEAVES, middling, Sight::Drawn), (WAVES, faint, Sight::Drawn), (FALLS, unseen, Sight::Unseen)];
        let mut parts: Vec<_> = STEMS.iter().map(|_| steady(0.0)).collect();
        let mut takes: Vec<Take> = STEMS.iter().map(|_| Take { dry: vec![], wet: vec![], shares: vec![] }).collect();
        for (k, level, sight) in sorts { parts[k] = steady(level); takes[k].shares.push(share(k, sight)); }
        balance(&mut parts, &takes);
        let now: Vec<f32> = sorts.iter().map(|(k, _, _)| mean_loudness(&parts[*k])).collect();
        assert!(now[0] > now[1] && now[1] > now[2], "the order changed: {now:?}");
        assert!(now[0] < 15.0 * now[2], "one sort still covers another: {now:?}");
        assert!(now[3] < 0.7 * now[2], "what is not seen was lifted: {now:?}");
    }

    #[test]
    fn no_water_no_sound_of_water() {
        let (mut g, life) = grown(563);
        let (a, at, _) = hear(&g, &life, None, WAVES, None);
        assert!(a[WAVES] > 1e-4, "no waves to take away: {a:?}");
        for c in g.cell.iter_mut().filter(|c| **c == Cell::Water) { *c = Cell::Air; }
        g.water.iter_mut().for_each(|w| *w = 0.0);
        g.flux.iter_mut().for_each(|w| *w = 0.0);
        g.fall.clear();
        g.seep.exits.clear();
        let (b, _, _) = hear(&g, &life, None, WAVES, Some(at));
        for k in [WAVES, FALLS, DRIPS] { assert!(b[k] == 0.0, "{} without water: {}", STEMS[k], b[k]); }
    }

    #[test]
    fn harder_rain_is_louder_and_snow_falls_silently() {
        let (mut g, life) = grown(563);
        let mut at = None;
        let mut wet = |falls_mm_per_hour: f32, falls_as_snow: f32| {
            g.day = crate::day::Day { falls_mm_per_hour, falls_as_snow, ..Default::default() };
            let (loud, ear, _) = hear(&g, &life, None, RAIN, at);
            at = Some(ear);
            loud[RAIN]
        };
        let (hard, light, snow, dry) = (wet(8.0, 0.0), wet(0.4, 0.0), wet(8.0, 1.0), wet(0.0, 0.0));
        assert!(hard > 1.5 * light && light > 1e-4, "hard {hard} light {light}");
        assert!(snow == 0.0 && dry == 0.0, "snow {snow} dry {dry}");
    }

    #[test]
    fn a_larger_cave_rings_longer_and_a_wall_dulls_what_is_behind_it() {
        let (mut g, _) = grown(405);
        let (x, y) = (W / 2, H / 2);
        let mut cave = |half: usize| {
            for i in 0..N {
                let inside = (i % W).abs_diff(x) < half && (i / W).abs_diff(y) < half / 2;
                g.cell[i] = if inside { Cell::Air } else { Cell::Loose };
                g.under[i] = inside;
            }
            Ear::new(&g, x as f32, y as f32).room.ring_seconds
        };
        let (small, large) = (cave(14), cave(140));
        assert!(large > 2.0 * small, "ring small {small} large {large}");
        let mut wall = |thick: usize| {
            for i in 0..N { g.cell[i] = if i % W >= x + 30 && i % W < x + 30 + thick { Cell::Loose } else { Cell::Air }; g.under[i] = false; }
            Ear::new(&g, x as f32, y as f32).hear(x as f32 + 90.0, y as f32)
        };
        let (free, shut) = (wall(0), wall(30));
        assert!(shut.gain < 0.5 * free.gain && shut.cut < 0.5 * free.cut, "free {free:?} walled {shut:?}");
    }

    #[test]
    fn flyers_need_food_and_the_small_hum_higher_and_none_holds_one_note() {
        let (mut g, mut life) = grown(502);
        let m = metres_per_cell(&g);
        assert!(crate::fly::wingbeat(0.5, m) > 2.0 * crate::fly::wingbeat(2.0, m));
        let (flock, wind) = (Flock::settle(&g, &life, 502), Wind::of(&g, 0.0));
        assert!(flock.flyers.len() > 20);
        let flight = flock.fly(&g, &wind, 502, 8.0, false);
        let speeds: Vec<Vec<f32>> = (0..160).map(|k| flight.at(k as f32 * 0.05).iter().map(|p| p.vx.hypot(p.vy) * m).collect()).collect();
        let lively = (0..flock.flyers.len()).filter(|n| { let v = speeds.iter().map(|s| s[*n]); v.clone().fold(0.0, f32::max) - v.fold(9.0, f32::min) > 0.5 }).count();
        assert!(lively * 2 > flock.flyers.len(), "only {lively} of {} change speed", flock.flyers.len());
        life.bodies.clear();
        g.net.fruits.clear();
        g.fall.clear();
        g.dead.iter_mut().for_each(|d| *d = 0.0);
        assert!(Flock::settle(&g, &life, 502).flyers.is_empty(), "flyers with nothing to live on");
    }

    #[test]
    fn looped_wind_and_flight_end_where_they_began() {
        let (g, life) = grown(502);
        let wind = Wind::of(&g, 8.0);
        for x in [10.0, 500.0, 1000.0] { assert!((wind.at(x, 0.0) - wind.at(x, 8.0)).abs() < 1e-3); }
        let flight = Flock::settle(&g, &life, 502).fly(&g, &wind, 502, 8.0, true);
        let far = flight.at(0.0).iter().zip(&flight.at(8.0)).map(|(a, b)| (a.x - b.x).hypot(a.y - b.y)).fold(0.0, f32::max);
        assert!(far < 1.0, "a flyer jumps {far} cells where the loop starts again");
    }

    #[test]
    fn flyers_fly_home_and_are_never_dragged_there() {
        const LOOKS_A_SECOND: usize = 30;
        let (g, life) = grown(502);
        let flock = Flock::settle(&g, &life, 502);
        let flight = flock.fly(&g, &Wind::of(&g, 8.0), 502, 8.0, true);
        let looks: Vec<Vec<crate::fly::Seen>> = (0..=8 * LOOKS_A_SECOND).map(|k| flight.at(k as f32 / LOOKS_A_SECOND as f32)).collect();
        let step = |k: usize, n: usize| (looks[k + 1][n].x - looks[k][n].x, looks[k + 1][n].y - looks[k][n].y);
        let along = |k: usize, n: usize| { let (d, a, b) = (step(k, n), &looks[k][n], &looks[k + 1][n]); d.0 * (a.vx + b.vx) + d.1 * (a.vy + b.vy) };
        let (steps, flyers) = (looks.len() - 1, flock.flyers.len());
        let backwards = (0..steps).map(|k| (0..flyers).filter(|n| along(k, *n) < -0.01).count()).sum::<usize>();
        assert!(backwards * 100 < steps * flyers, "{backwards} of {} steps go backwards", steps * flyers);
        let speed = |from: usize, to: usize| (from * LOOKS_A_SECOND..to * LOOKS_A_SECOND).map(|k| (0..flyers).map(|n| step(k, n).0.hypot(step(k, n).1)).sum::<f32>()).sum::<f32>() / (to - from) as f32;
        assert!(speed(6, 8) < 1.5 * speed(0, 6), "flyers go home {} times as fast as they went out", speed(6, 8) / speed(0, 6));
    }

    #[cfg(feature = "default_look")]
    #[test]
    fn drawn_flyers_mark_the_picture_only_near_where_they_are_heard() {
        let (g, life) = grown(502);
        let flock = Flock::settle(&g, &life, 502);
        let seen = flock.fly(&g, &Wind::of(&g, 0.0), 502, 1.0, false).at(0.5);
        let lines: Vec<usize> = flock.flyers.iter().map(|f| f.line).collect();
        let (wide, plain) = (W * crate::draw::OUT, [120u8; 3]);
        let mut px = vec![plain; wide * H * crate::draw::OUT];
        crate::draw::flyers(&g, &seen, &lines, &mut px);
        let marked: Vec<usize> = (0..px.len()).filter(|i| px[*i] != plain).collect();
        assert!(marked.len() > seen.len(), "{} pixels for {} flyers", marked.len(), seen.len());
        for i in marked {
            let (x, y) = ((i % wide) as f32 / crate::draw::OUT as f32, (i / wide) as f32 / crate::draw::OUT as f32);
            assert!(seen.iter().any(|p| (p.x - x).hypot(p.y - y) < 2.0 + p.s), "a mark at {x},{y} with no flyer");
        }
    }
}
