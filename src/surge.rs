use crate::ground::{at, Ground, H, N, W};
use crate::history::{blur, person_cells_at};
use crate::net::Thread;
use crate::sealed::Shut;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

const CELLS_PER_SECOND_IN_A_THREAD_ONE_CELL_WIDE: f32 = 26.0;
const RUSH_FOR_A_PERSON_SQUARE_HELD: f32 = 1.2;
const SECONDS_THE_FRONT_STAYS_BRIGHT: f32 = 0.8;
const SECONDS_TO_BE_EATEN: f32 = 9.0;
const BRIGHTNESS_SEEN_FOR_FULLNESS: f32 = 0.25;
const BRIGHTNESS_SEEN_FOR_WHAT_STAYS: f32 = 0.5;
const LEAST_SEEN: f32 = 0.03;
const HALO_CELLS: usize = 7;
const TICKS_IN_A_SECOND: f32 = 10_000.0;

type Knot = (usize, i32, i32);

struct Reached { thread: usize, seconds_at: [f32; 2] }

/// What was gathered in the hollow, let go through every thread that touches it.
pub struct Surge { reached: Vec<Reached>, food_squares: f32, food_cells: f32, filled_at: Vec<(f32, f32)>, thread_before: Vec<f32>, middle: (f32, f32), leaks_cells: f32 }

fn knot(t: &Thread, p: (f32, f32)) -> Knot { (t.kind, (p.0 * 4.0).round() as i32, (p.1 * 4.0).round() as i32) }

fn cell(p: (f32, f32)) -> usize { at((p.0.max(0.0) as usize).min(W - 1), (p.1.max(0.0) as usize).min(H - 1)) }

fn long(t: &Thread) -> f32 { (t.b.0 - t.a.0).hypot(t.b.1 - t.a.1) }

fn running_sum(filled_at: &[(f32, f32)]) -> Vec<f32> { filled_at.iter().scan(0.0, |all, (_, cells)| { *all += cells; Some(*all) }).collect() }

impl Surge {
    pub fn of(g: &Ground, s: &Shut) -> Self {
        let rush = 1.0 + RUSH_FOR_A_PERSON_SQUARE_HELD * s.held.food.sqrt();
        let ticks_along = |t: &Thread| (long(t) / (CELLS_PER_SECOND_IN_A_THREAD_ONE_CELL_WIDE * t.r.sqrt() * rush) * TICKS_IN_A_SECOND) as u64 + 1;
        let inside: BTreeSet<usize> = s.cells.iter().copied().collect();
        let touches = |p: (f32, f32)| { let i = cell(p); [i, i.saturating_sub(1), i + 1, i.saturating_sub(W), i + W].iter().any(|n| inside.contains(n)) };
        let mut meets: BTreeMap<Knot, Vec<usize>> = BTreeMap::new();
        for (n, t) in g.net.threads.iter().enumerate() { for p in [t.a, t.b] { meets.entry(knot(t, p)).or_default().push(n); } }
        let mut arrives: BTreeMap<Knot, u64> = BTreeMap::new();
        let mut next = BinaryHeap::new();
        for t in &g.net.threads { for p in [t.a, t.b] { if touches(p) { next.push(Reverse((0u64, knot(t, p)))); } } }
        while let Some(Reverse((when, k))) = next.pop() {
            if arrives.contains_key(&k) { continue; }
            arrives.insert(k, when);
            for n in &meets[&k] {
                let t = &g.net.threads[*n];
                for p in [t.a, t.b] { if !arrives.contains_key(&knot(t, p)) { next.push(Reverse((when + ticks_along(t), knot(t, p)))); } }
            }
        }
        let when = |k: Knot| arrives.get(&k).map(|t| *t as f32 / TICKS_IN_A_SECOND);
        let reached: Vec<Reached> = g.net.threads.iter().enumerate().filter_map(|(thread, t)| Some(Reached { thread, seconds_at: [when(knot(t, t.a))?, when(knot(t, t.b))?] })).collect();
        let mut filled_at: Vec<(f32, f32)> = reached.iter().map(|r| { let t = &g.net.threads[r.thread]; (r.seconds_at[0].min(r.seconds_at[1]), 2.0 * t.r * long(t)) }).collect();
        filled_at.sort_by(|a, b| a.0.total_cmp(&b.0));
        let thread_before = running_sum(&filled_at);
        Surge { reached, thread_before, food_squares: s.held.food, food_cells: s.held.food * person_cells_at(g.zoom).powi(2), filled_at, middle: s.middle, leaks_cells: 0.5 * (s.cells.len() as f32).sqrt() + crate::sealed::FARTHEST_A_THREAD_TELLS_IN_PERSON_HEIGHTS * person_cells_at(g.zoom) }
    }

    pub fn tell(&self) -> String { format!("{} threads reached, the last after {:.1} s", self.reached.len(), self.filled_at.last().map_or(0.0, |f| f.0)) }

    /// The same food is thinner the more thread it has filled.
    pub fn fullness(&self, since: f32) -> f32 {
        let filled: f32 = self.filled_at.iter().take_while(|(when, _)| *when <= since).map(|(_, cells)| cells).sum();
        (self.food_cells / filled.max(1.0)).min(1.0)
    }

    fn food_left(&self, since: f32) -> f32 { self.food_cells * (-since.max(0.0) / SECONDS_TO_BE_EATEN).exp() }

    fn thread_reached_before(&self, arrived: f32) -> f32 {
        let earlier = self.filled_at.partition_point(|(when, _)| *when < arrived);
        if earlier == 0 { 0.0 } else { self.thread_before[earlier - 1] }
    }

    /// What stays lies fullest beside the hollow and less with every cell of thread between, and adds up to the food that is left.
    fn stays(&self, since: f32) -> impl Fn(f32) -> f32 + '_ {
        let left = self.food_left(since);
        let lies = move |arrived: f32| (1.0 - self.thread_reached_before(arrived) / (2.0 * left).max(1.0)).max(0.0);
        let would_take: f32 = self.filled_at.iter().take_while(|(when, _)| *when <= since).map(|(when, cells)| cells * lies(*when)).sum();
        let thinned = (left / would_take.max(1.0)).min(1.0);
        move |arrived| thinned * lies(arrived)
    }

    pub fn cells_of_thread_still_lit(&self, since: f32) -> f32 {
        let stays = self.stays(since);
        self.filled_at.iter().take_while(|(when, _)| *when <= since).map(|(when, cells)| cells * stays(*when)).sum()
    }

    fn let_go(&self, since: f32) -> impl Fn(f32, (f32, f32)) -> f32 + '_ {
        let left = if since < 0.0 || self.food_cells <= 0.0 { 0.0 } else { self.fullness(since).powf(BRIGHTNESS_SEEN_FOR_FULLNESS) * (-since / SECONDS_TO_BE_EATEN).exp() };
        let stays = self.stays(since);
        move |arrived, _| {
            let behind = since - arrived;
            if behind < 0.0 || self.food_cells <= 0.0 { 0.0 } else { (left * (-behind / SECONDS_THE_FRONT_STAYS_BRIGHT).exp()).max(stays(arrived).powf(BRIGHTNESS_SEEN_FOR_WHAT_STAYS)) }
        }
    }

    /// The little that gets out while the wall still holds: one slow beat after another, fainter the further it has come.
    pub fn leaking(&self, sec: f32, round_seconds: f32) -> impl Fn(f32, (f32, f32)) -> f32 {
        const SECONDS_BETWEEN_BEATS: f32 = 3.2;
        let between = crate::vessel::beat_in_a_round(SECONDS_BETWEEN_BEATS, round_seconds);
        const SECONDS_A_BEAT_IS_SEEN: f32 = 0.9;
        const BEAT_FROM_A_PERSON_SQUARE_OF_FOOD: f32 = 0.45;
        const BRIGHTEST_BEAT: f32 = 0.75;
        const SLOWER_THAN_WHEN_LET_GO: f32 = 1.6;
        let (middle, reach) = (self.middle, self.leaks_cells);
        let beat = (BEAT_FROM_A_PERSON_SQUARE_OF_FOOD * self.food_squares.sqrt()).min(BRIGHTEST_BEAT);
        move |arrived, p| {
            let near = 1.0 - (p.0 - middle.0).hypot(p.1 - middle.1) / reach;
            if near <= 0.0 { return 0.0; }
            let since_the_beat = (sec - arrived * SLOWER_THAN_WHEN_LET_GO).rem_euclid(between);
            beat * near.sqrt() * (-since_the_beat / SECONDS_A_BEAT_IS_SEEN).exp()
        }
    }

    fn along(&self, g: &Ground, steps_per_cell: f32, bright: &impl Fn(f32, (f32, f32)) -> f32, mut each: impl FnMut(&Thread, (f32, f32), f32)) {
        for r in &self.reached {
            let t = &g.net.threads[r.thread];
            let steps = (long(t) * steps_per_cell).ceil().max(1.0);
            for k in 0..=steps as usize {
                let u = k as f32 / steps;
                let p = (t.a.0 + (t.b.0 - t.a.0) * u, t.a.1 + (t.b.1 - t.a.1) * u);
                if g.open(cell(p)) { continue; }
                let much = bright(r.seconds_at[0] + (r.seconds_at[1] - r.seconds_at[0]) * u, p);
                if much > LEAST_SEEN { each(t, p, much); }
            }
        }
    }

    #[cfg(feature = "default_look")]
    pub fn draw(&self, g: &Ground, since: f32, px: &mut [[u8; 3]]) { self.light_up(g, &self.let_go(since), px); }

    #[cfg(feature = "default_look")]
    pub fn draw_leak(&self, g: &Ground, sec: f32, round_seconds: f32, px: &mut [[u8; 3]]) { self.light_up(g, &self.leaking(sec, round_seconds), px); }

    /// Middle of what filled in this stretch of time, and how many cells of thread it was.
    pub fn front(&self, g: &Ground, from: f32, to: f32) -> Option<(f32, f32, f32)> {
        let (mut x, mut y, mut cells) = (0.0, 0.0, 0.0);
        for r in self.reached.iter().filter(|r| { let first = r.seconds_at[0].min(r.seconds_at[1]); first >= from && first < to }) {
            let t = &g.net.threads[r.thread];
            let here = 2.0 * t.r * long(t);
            (x, y, cells) = (x + 0.5 * (t.a.0 + t.b.0) * here, y + 0.5 * (t.a.1 + t.b.1) * here, cells + here);
        }
        (cells > 0.0).then(|| (x / cells, y / cells, cells))
    }

    pub fn lamps(&self, g: &Ground, since: f32) -> Vec<f32> {
        const LAMP_OF_A_FULL_THREAD: f32 = 9.0;
        const WIDEST_THREAD_COUNTED: f32 = 2.5;
        const BRIGHTEST: f32 = 0.6;
        let mut lamp = vec![0.0f32; N];
        self.along(g, 1.0, &self.let_go(since), |t, p, much| { let i = cell(p); lamp[i] = lamp[i].max(much * t.r.min(WIDEST_THREAD_COUNTED)); });
        blur(&lamp, W, H, HALO_CELLS).iter().map(|v| (v * LAMP_OF_A_FULL_THREAD).min(BRIGHTEST)).collect()
    }

    #[cfg(feature = "default_look")]
    fn light_up(&self, g: &Ground, bright: &impl Fn(f32, (f32, f32)) -> f32, px: &mut [[u8; 3]]) {
        use crate::draw::pigment;
        use crate::pixels::OUT;
        use crate::miniature::lively;
        const HALO_OF_A_FULL_THREAD: f32 = 8.0;
        const STRONGEST_HALO: f32 = 0.72;
        const WIDEST_THREAD_COUNTED: f32 = 2.0;
        const HUE_LEFT_IN_THE_CORE: f32 = 0.35;
        let hues: Vec<[f32; 3]> = g.net.kinds.iter().map(|k| lively(pigment(k.form.hue))).collect();
        if hues.is_empty() { return; }
        let (pw, ph, out) = (W * OUT, H * OUT, OUT as f32);
        let (mut full, mut whose, mut halo) = (vec![0.0f32; pw * ph], vec![0u8; pw * ph], [vec![0.0f32; N], vec![0.0f32; N], vec![0.0f32; N]]);
        self.along(g, out, bright, |t, p, much| {
            for k in 0..3 { let v = &mut halo[k][cell(p)]; *v = v.max(much * t.r.min(WIDEST_THREAD_COUNTED) * hues[t.kind][k] / 255.0); }
            let reach = (t.r * out).max(0.9);
            let (x, y, wide) = (p.0 * out, p.1 * out, reach.ceil() as i64);
            for dy in -wide..=wide { for dx in -wide..=wide {
                let (qx, qy) = (x as i64 + dx, y as i64 + dy);
                if qx < 0 || qy < 0 || qx >= pw as i64 || qy >= ph as i64 { continue; }
                let off = (qx as f32 + 0.5 - x).hypot(qy as f32 + 0.5 - y) / (reach + 0.5);
                let (i, v) = (qy as usize * pw + qx as usize, much * (1.0 - off * off));
                if v > full[i] { (full[i], whose[i]) = (v, t.kind as u8); }
            } }
        });
        let halo = halo.map(|h| blur(&h, W, H, HALO_CELLS));
        for (i, c) in px.iter_mut().enumerate() {
            let near = at((i % pw) / OUT, i / pw / OUT);
            for k in 0..3 {
                let v = f32::from(c[k]);
                let lit = v + (255.0 - v) * (halo[k][near] * HALO_OF_A_FULL_THREAD).min(STRONGEST_HALO);
                let core = hues[whose[i] as usize][k] * HUE_LEFT_IN_THE_CORE + 255.0 * (1.0 - HUE_LEFT_IN_THE_CORE);
                c[k] = (lit + (core - lit).max(0.0) * full[i].min(1.0)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_food_is_thinner_the_further_it_has_gone_and_more_food_stays_brighter() {
        let filled_at: Vec<(f32, f32)> = (0..100).map(|k| (k as f32 * 0.1, 50.0)).collect();
        let surge = |food_cells: f32| Surge { reached: vec![], food_squares: 1.0, food_cells, thread_before: running_sum(&filled_at), filled_at: filled_at.clone(), middle: (0.0, 0.0), leaks_cells: 1.0 };
        assert!(surge(500.0).fullness(1.5) > surge(500.0).fullness(5.0));
        assert!(surge(2500.0).fullness(6.0) > surge(500.0).fullness(6.0));
        let spread = |since: f32| surge(500.0).fullness(since) * filled_at.iter().filter(|f| f.0 <= since).map(|f| f.1).sum::<f32>();
        assert!((spread(3.0) - 500.0).abs() < 1.0 && (spread(8.0) - 500.0).abs() < 1.0, "food was made or lost");
    }

    #[test]
    fn what_stays_beside_the_hollow_adds_up_to_the_food_and_a_bigger_store_lights_more_thread() {
        let filled_at: Vec<(f32, f32)> = (0..4000).map(|k| (k as f32 * 0.001, 5.0)).collect();
        let surge = |food_cells: f32| Surge { reached: vec![], food_squares: 1.0, food_cells, thread_before: running_sum(&filled_at), filled_at: filled_at.clone(), middle: (0.0, 0.0), leaks_cells: 1.0 };
        let all_touch_at_once = Surge { filled_at: vec![(0.0, 50.0); 100], thread_before: running_sum(&[(0.0, 50.0); 100]), ..surge(300.0) };
        assert!((all_touch_at_once.cells_of_thread_still_lit(5.0) - all_touch_at_once.food_left(5.0)).abs() < 1.0, "threads that touch at once share what is left");
        for food in [300.0, 2000.0] {
            let (lit, left) = (surge(food).cells_of_thread_still_lit(5.0), surge(food).food_left(5.0));
            assert!((lit - left).abs() < 0.05 * left, "{lit} lit of {left} left");
        }
        assert!(surge(2000.0).cells_of_thread_still_lit(6.0) > 4.0 * surge(300.0).cells_of_thread_still_lit(6.0));
    }
}
