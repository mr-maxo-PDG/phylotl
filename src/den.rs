use crate::growth::{grow_drawn, Habit};
use crate::history::{Canvas, Made, CH, CW};
use crate::rng::{fbm, noise, Rng};
use crate::warren;

const SMALLEST_BORE_OVER_PERSON: f32 = 0.10;
const LARGEST_BORE_OVER_PERSON: f32 = 0.9;
const NARROWEST_BORE_CELLS: f32 = 1.1;
const WIDEST_BORE_CELLS: f32 = 13.0;
const MOUTHS_TIMES_BORE_CELLS: f32 = 26.0;
const MOST_MOUTHS: usize = 14;
const WALL_BETWEEN_DENS_OVER_BORE: f32 = 2.6;
const NARROWEST_SHARE_OF_BORE: f32 = 0.6;
const ROOF_OVER_BORE: f32 = 1.6;
const TRODDEN_FLOOR: f32 = 0.62;
const FEWEST_KINDS: usize = 2;
const MOST_KINDS: usize = 5;
const SHARE_THAT_CLING_TO_ROOTS: f32 = 0.5;
const SHARE_THAT_EAT_WOOD: f32 = 0.45;
const STRONGEST_CLING: f32 = 9.0;
const REACH_OF_BARK_OVER_BORE: f32 = 5.0;
const MOST_ROOMS_A_LINK: f32 = 0.35;
const NARROWEST_TOWN_OVER_LAND: f32 = 0.12;
const HARDEST_ANY_CAN_DIG: f32 = 0.85;
const SOFTEST_ANY_NEED: f32 = 0.35;
const DEPTH_TRIED_CELLS: usize = 90;
const LOOKS_FOR_A_MOUTH: usize = 12;
const MOST_OF_THE_GROUND_DUG: f32 = 0.22;
const CELLS_DUG_A_TURN_OVER_BORE_AND_STEP: f32 = 2.8;
const FEWEST_TURNS: usize = 8;
const DEPTH_OF_DUG_GROUND_CELLS: usize = 160;

#[derive(Clone, Copy, Debug)]
pub struct Digger { pub habit: Habit, pub bore_cells: f32, pub digs_up_to_hardness: f32, pub turns: usize, pub room_over_bore: f32, pub rooms_a_link: f32, pub clings: f32, pub eats_wood: bool }

impl Digger {
    pub fn born(person_cells: f32, hardness_near_the_top: &[f32], rng: &mut Rng) -> Self {
        let bore = person_cells * SMALLEST_BORE_OVER_PERSON * (LARGEST_BORE_OVER_PERSON / SMALLEST_BORE_OVER_PERSON).powf(rng.unit());
        let habit = Habit {
            greed: rng.range(0.0, 3.2),
            stiff: rng.range(0.0, 5.0),
            curl: rng.range(-0.5, 0.5),
            sinks: rng.range(-0.2, 1.4),
            pulse_sites: 0,
            plumb: true,
            ..Habit::born(rng)
        };
        let suited_to = hardness_near_the_top.get((rng.range(0.25, 1.0) * hardness_near_the_top.len() as f32) as usize).copied().unwrap_or(0.0);
        let digs_up_to_hardness = (suited_to + 0.01).clamp(SOFTEST_ANY_NEED, HARDEST_ANY_CAN_DIG);
        Digger {
            habit,
            bore_cells: bore.clamp(NARROWEST_BORE_CELLS, WIDEST_BORE_CELLS),
            digs_up_to_hardness,
            turns: 14 + (190.0 * rng.unit() * rng.unit() * (1.35 - digs_up_to_hardness).min(1.0)) as usize,
            room_over_bore: rng.range(1.5, 3.0),
            rooms_a_link: MOST_ROOMS_A_LINK * rng.unit() * rng.unit(),
            clings: if rng.unit() < SHARE_THAT_CLING_TO_ROOTS { STRONGEST_CLING * rng.range(0.4, 1.0) } else { 0.0 },
            eats_wood: rng.unit() < SHARE_THAT_EAT_WOOD,
        }
    }
}

pub fn hollow_out(c: &mut Canvas, (x, y): (f32, f32), wide: f32, high: f32, digs: &impl Fn(&Canvas, usize) -> bool) {
    for b in (y - high).max(0.0) as usize..=((y + high) as usize).min(CH - 1) { for a in (x - wide).max(0.0) as usize..=((x + wide) as usize).min(CW - 1) {
        let i = b * CW + a;
        let (u, v) = ((a as f32 - x) / wide, (b as f32 - y) / high);
        let scraped = 0.72 + 0.5 * fbm(c.seed ^ 98, a as f32 / (0.9 * high + 2.0), b as f32 / (0.9 * high + 2.0));
        if v < TRODDEN_FLOOR && u.hypot(v) <= scraped && digs(c, i) { c.mat[i] = 0; }
    } }
}

fn hollow_near(c: &Canvas, x: f32, y: f32, off: f32) -> bool {
    (0..8).any(|k| {
        let (s, t) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let (a, b) = ((x + off * t).clamp(0.0, CW as f32 - 1.0) as usize, (y + off * s).clamp(0.0, CH as f32 - 1.0) as usize);
        c.mat[b * CW + a] == 0
    })
}

fn nearness_to_bark(c: &Canvas, bore: f32) -> Option<Vec<f32>> {
    let bark: Vec<f32> = (0..CW * CH).map(|i| f32::from(c.of(i).is_some_and(|m| m.made == Made::Root))).collect();
    if bark.iter().all(|b| *b == 0.0) { return None; }
    Some(crate::history::blur(&bark, CW, CH, (REACH_OF_BARK_OVER_BORE * bore) as usize).iter().map(|b| (4.0 * b).min(1.0)).collect())
}

pub fn dig(c: &mut Canvas, who: &Digger, mouth: usize, bark: Option<&[f32]>, rng: &mut Rng) -> usize {
    let tops = c.ground_tops();
    let bore = who.bore_cells;
    let digs = |c: &Canvas, i: usize| c.of(i).is_some_and(|m| m.hard <= who.digs_up_to_hardness || (who.eats_wood && m.made == Made::Root));
    let from = (mouth as f32, tops[mouth] as f32);
    let ways = {
        let land: &Canvas = c;
        let enters = |x: f32, y: f32| {
            if x < bore || y < bore || x >= CW as f32 - bore || y >= CH as f32 - bore { return false; }
            let deep = y - tops[x as usize] as f32;
            let just_inside = (x - from.0).hypot(y - from.1) < 5.0 * bore;
            let clear = just_inside || !hollow_near(land, x, y, WALL_BETWEEN_DENS_OVER_BORE * bore);
            clear && deep >= if just_inside { 0.3 * bore } else { ROOF_OVER_BORE * bore } && digs(land, y as usize * CW + x as usize)
        };
        let draws = |x: f32, y: f32| bark.map_or(1.0, |b| (who.clings * b[y as usize * CW + x as usize]).exp());
        grow_drawn(from, &who.habit, who.turns, bore, enters, draws, rng)
    };
    let widest = ways.iter().map(|w| w.r).fold(1e-6, f32::max);
    for w in &ways {
        let r = bore * (w.r / widest).sqrt().max(NARROWEST_SHARE_OF_BORE);
        let long = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
        let bend = |x: f32, y: f32| {
            let sway = |salt: u64| 2.6 * bore * (fbm(c.seed ^ salt, x / (7.0 * bore), y / (7.0 * bore)) - 0.5);
            (x + sway(99), y + sway(100))
        };
        let path: Vec<(f32, f32)> = (0..=long.ceil() as usize).map(|k| { let t = (k as f32 / long.max(1.0)).min(1.0); bend(w.a.0 + (w.b.0 - w.a.0) * t, w.a.1 + (w.b.1 - w.a.1) * t) }).collect();
        for (x, y) in path {
            let r = (r * (0.7 + 0.75 * noise(c.seed ^ 101, x / (5.0 * bore), y / (5.0 * bore)))).max(1.0);
            hollow_out(c, (x, y), 1.15 * r, r, &digs);
        }
    }
    for w in &ways {
        let ends = !ways.iter().any(|o| o.a == w.b);
        let room = who.room_over_bore * bore * rng.range(0.7, 1.2);
        if (ends || rng.unit() < who.rooms_a_link) && w.b.1 - tops[w.b.0 as usize] as f32 > room { hollow_out(c, w.b, room, 0.62 * room, &digs); }
    }
    ways.len()
}

fn hardness_near_the_top(c: &Canvas) -> Vec<f32> {
    let tops = c.ground_tops();
    let mut hard: Vec<f32> = (0..CW).step_by(6).flat_map(|x| (tops[x]..(tops[x] + DEPTH_TRIED_CELLS).min(CH)).step_by(6).filter_map(move |y| c.of(y * CW + x)).map(|m| m.hard)).collect();
    hard.sort_by(f32::total_cmp);
    hard
}

pub fn settle_diggers(c: &mut Canvas, seed: u64) -> usize {
    let mut rng = Rng::new(seed ^ 0xDE45);
    let mut dens = 0;
    let hard = hardness_near_the_top(c);
    let kinds = FEWEST_KINDS + ((MOST_KINDS - FEWEST_KINDS + 1) as f32 * rng.unit()) as usize;
    let solid = |c: &Canvas| c.mat.iter().filter(|m| **m != 0).count();
    let share_for_one_kind = MOST_OF_THE_GROUND_DUG * (CW * DEPTH_OF_DUG_GROUND_CELLS) as f32 / kinds as f32;
    for _ in 0..kinds {
        let who = Digger::born(c.person_cells(), &hard, &mut rng);
        let before = solid(c);
        let bark = if who.clings > 0.0 { nearness_to_bark(c, who.bore_cells) } else { None };
        let (middle, half) = (rng.unit(), 0.5 * rng.range(NARROWEST_TOWN_OVER_LAND, 1.0));
        for _ in 0..((MOUTHS_TIMES_BORE_CELLS / who.bore_cells).ceil() as usize).min(MOST_MOUTHS) {
            let left = share_for_one_kind - (before - solid(c)) as f32;
            let turns_left = (left / (CELLS_DUG_A_TURN_OVER_BORE_AND_STEP * who.bore_cells.powf(2.0) * who.habit.step_cells)).max(0.0) as usize;
            if turns_left < FEWEST_TURNS { break; }
            let who = Digger { turns: who.turns.min(turns_left), ..who };
            let tops = c.ground_tops();
            let somewhere = |rng: &mut Rng| 20 + ((middle + half * rng.range(-1.0, 1.0)).rem_euclid(1.0) * (CW - 40) as f32) as usize;
            let soft_below = |x: usize| (1..4).all(|k| c.of((tops[x] + (k as f32 * 1.5 * who.bore_cells) as usize).min(CH - 1) * CW + x).is_some_and(|m| m.hard <= who.digs_up_to_hardness));
            let Some(mouth) = (0..LOOKS_FOR_A_MOUTH).map(|_| somewhere(&mut rng)).find(|x| soft_below(*x)) else { continue };
            dens += usize::from(dig(c, &who, mouth, bark.as_deref(), &mut rng) >= who.turns / 2);
        }
        dens += usize::from(warren::for_kind(c, &who, middle * CW as f32, bark.as_deref(), warren::MOST_CELLS_DUG_OVER_CANVAS * (CW * CH) as f32 / kinds as f32, &mut rng) > 0.0);
    }
    dens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worlds() -> Vec<Canvas> { [521, 833].map(|seed| crate::tests::plain_canvas(seed).clone()).into() }

    #[test]
    fn a_digger_never_opens_ground_harder_than_it_can_dig() {
        for (k, before) in worlds().into_iter().enumerate() {
            let mut after = before.clone();
            let mut rng = Rng::new(k as u64);
            let who = Digger { digs_up_to_hardness: 0.6, turns: 60, eats_wood: false, ..Digger::born(40.0, &[0.5], &mut rng) };
            for mouth in (40..CW - 40).step_by(90) { dig(&mut after, &who, mouth, None, &mut rng); }
            let hardest = (0..CW * CH).filter(|i| after.mat[*i] == 0).filter_map(|i| before.of(i)).map(|m| m.hard).fold(0.0, f32::max);
            assert!(hardest > 0.0 && hardest <= who.digs_up_to_hardness, "opened ground of hardness {hardest}");
        }
    }

    #[test]
    fn a_kind_that_clings_digs_nearer_to_bark_than_one_that_does_not() {
        let mut land = crate::tests::plain_canvas(521).clone();
        let soft = land.kinds.iter().position(|m| m.hard < 0.5).expect("a soft kind") as u8 + 1;
        let bark = land.add_kind(Made::Root, [120.0; 3], 0.92);
        for i in 0..CW * CH { land.mat[i] = if i / CW < 200 { 0 } else if (CW / 2 + 60..CW / 2 + 80).contains(&(i % CW)) { bark } else { soft }; }
        let mean_way_off = |clings: f32| (0..6).map(|seed| {
            let mut c = crate::tests::plain_canvas(521).clone();
            (c.mat, c.kinds) = (land.mat.clone(), land.kinds.clone());
            let mut rng = Rng::new(seed);
            let who = Digger { digs_up_to_hardness: 0.6, bore_cells: 5.0, turns: 60, clings, ..Digger::born(40.0, &[0.5], &mut rng) };
            let near = nearness_to_bark(&c, 5.0);
            dig(&mut c, &who, CW / 2, near.as_deref(), &mut rng);
            let dug: Vec<f32> = (200 * CW..CW * CH).filter(|i| c.mat[*i] == 0).map(|i| ((i % CW) as f32 - (CW / 2 + 70) as f32).abs()).collect();
            dug.iter().sum::<f32>() / dug.len() as f32
        }).sum::<f32>();
        let (clinging, free) = (mean_way_off(STRONGEST_CLING), mean_way_off(0.0));
        assert!(clinging < 0.85 * free, "{clinging} {free}");
    }

    #[test]
    fn diggers_leave_most_of_the_ground_standing() {
        for seed in [6, 28, 521] {
            let mut c = crate::tests::plain_canvas(seed).clone();
            let near_the_top = |c: &Canvas, tops: &[usize]| (0..CW).map(|x| (tops[x]..(tops[x] + DEPTH_OF_DUG_GROUND_CELLS).min(CH)).filter(|y| c.mat[y * CW + x] != 0).count()).sum::<usize>() as f32;
            let tops = c.tops();
            let before = near_the_top(&c, &tops);
            settle_diggers(&mut c, seed);
            let left = near_the_top(&c, &tops) / before;
            assert!(left > 0.65, "seed {seed}: {left} left standing");
        }
    }

    #[test]
    fn a_den_in_soft_ground_is_one_hollow_with_a_way_out() {
        let mut c = crate::tests::plain_canvas(521).clone();
        let soft = c.kinds.iter().position(|m| m.hard < 0.5).expect("a soft kind") as u8 + 1;
        for i in 0..CW * CH { c.mat[i] = if i / CW < 200 { 0 } else { soft }; }
        let mut rng = Rng::new(4);
        let who = Digger { digs_up_to_hardness: 0.6, bore_cells: 6.0, turns: 40, ..Digger::born(40.0, &[0.5], &mut rng) };
        assert!(dig(&mut c, &who, CW / 2, None, &mut rng) >= 20);
        let dug: Vec<usize> = (200 * CW..CW * CH).filter(|i| c.mat[*i] == 0).collect();
        let (mut seen, mut stack) = (vec![false; CW * CH], vec![199 * CW + CW / 2]);
        while let Some(i) = stack.pop() {
            if i < 199 * CW || i + CW >= CW * CH || seen[i] || c.mat[i] != 0 { continue; }
            seen[i] = true;
            stack.extend([i - 1, i + 1, i - CW, i + CW]);
        }
        let reached = dug.iter().filter(|i| seen[**i]).count();
        assert!(dug.len() > 1000 && reached == dug.len(), "{reached} of {} dug cells open to the air", dug.len());
    }
}
