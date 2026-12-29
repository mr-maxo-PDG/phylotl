use crate::law::adapt;
use std::collections::BinaryHeap;

const GAIN_OF_A_LUMEN: f32 = 0.2;
const DECAY_OF_A_LUMEN: f32 = 0.2;
const LUMEN_GROWS_WITH_FLOW_TO_THE: f32 = 0.5;
const STEPS_TO_SETTLE_A_LUMEN: usize = 12;
const CELLS_PER_SECOND_THROUGH_AN_EVEN_LUMEN: f32 = 13.0;
const SLOWEST_CELLS_PER_SECOND: f32 = 1.2;
const FASTEST_CELLS_PER_SECOND: f32 = 150.0;
const BEAT_OF_A_TREE_ONE_SECOND_LONG: f32 = 0.9;
const BEAT_GROWS_WITH_TRANSIT_TO_THE: f32 = 0.6;
const SHORTEST_BEAT_SECONDS: f32 = 0.35;
const CELLS_A_BEAT_TRAVELS_AT_HALF_ITS_SWING: f32 = 12.0;
const THINNEST_WIDTH_COUNTED_CELLS: f32 = 0.8;
const LEAST_FLOW: f32 = 1e-4;
const WIDTH_THAT_STAYS_OPEN_UNUSED: f32 = 0.1;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Through { Ground, Wood, Stalk, Flesh }

#[derive(Clone, Copy, Debug)]
pub struct Vessel { pub a: usize, pub b: usize, pub wide: f32, pub through: Through }

#[derive(Clone, Default, Debug)]
pub struct Web { pub at: Vec<(f32, f32)>, pub vessels: Vec<Vessel>, pub gives: Vec<f32>, pub pace: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Run { pub vessel: usize, pub carries: f32, pub seconds: [f32; 2], pub meets_midway: bool }

#[derive(Clone, Debug)]
pub struct Tree { pub runs: Vec<Run>, pub made: f32, pub transit_seconds: f32, pub beat_seconds: f32, pub lead: f32 }

#[derive(Clone, Debug)]
pub struct Streams { pub trees: Vec<Tree>, pub tree_of: Vec<usize>, pub seconds: Vec<f32>, pub widths_along: Vec<f32>, pub taken: Vec<f32>, pub dry: Vec<f32> }

struct Grown { order: Vec<usize>, before: Vec<Option<(usize, usize)>>, spare: Vec<usize> }

pub fn lumen(carries: f32) -> f32 {
    (0..STEPS_TO_SETTLE_A_LUMEN).fold(carries.sqrt(), |k, _| adapt(k, carries, GAIN_OF_A_LUMEN, LUMEN_GROWS_WITH_FLOW_TO_THE, DECAY_OF_A_LUMEN))
}

pub fn cells_per_second(carries: f32, pace: f32) -> f32 {
    let free = CELLS_PER_SECOND_THROUGH_AN_EVEN_LUMEN * pace * carries / lumen(carries).max(1e-6);
    (free / (1.0 + free / FASTEST_CELLS_PER_SECOND)).max(SLOWEST_CELLS_PER_SECOND)
}

pub fn beat_seconds(transit_seconds: f32) -> f32 {
    (BEAT_OF_A_TREE_ONE_SECOND_LONG * transit_seconds.powf(BEAT_GROWS_WITH_TRANSIT_TO_THE)).max(SHORTEST_BEAT_SECONDS)
}

pub fn swing_left(cells_a_beat_travels: f32) -> f32 {
    let far = (cells_a_beat_travels / CELLS_A_BEAT_TRAVELS_AT_HALF_ITS_SWING).powi(2);
    far / (1.0 + far)
}

pub fn beat_in_a_round(own: f32, round_seconds: f32) -> f32 {
    if round_seconds > 0.0 { round_seconds / (round_seconds / own).round().max(1.0) } else { own }
}

pub fn beat_that_fits(own: f32, host: f32, round_seconds: f32) -> f32 {
    if own <= host { return host / (host / own).round(); }
    if round_seconds <= 0.0 { return host * (own / host).round(); }
    let beats_of_the_host = (round_seconds / host).round().max(1.0) as usize;
    let off = |many: &usize| (*many as f32 * host / own).ln().abs();
    host * (1..=beats_of_the_host).filter(|many| beats_of_the_host % many == 0).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(1) as f32
}

impl Web {
    pub fn place(&mut self, at: (f32, f32)) -> usize {
        self.at.push(at);
        self.gives.push(0.0);
        self.at.len() - 1
    }

    pub fn beside(&self) -> Vec<Vec<usize>> {
        let mut beside = vec![vec![]; self.at.len()];
        for (n, v) in self.vessels.iter().enumerate() { if v.a != v.b { beside[v.a].push(n); beside[v.b].push(n); } }
        beside
    }

    fn long(&self, v: usize) -> f32 {
        let (p, q) = (self.at[self.vessels[v].a], self.at[self.vessels[v].b]);
        (p.0 - q.0).hypot(p.1 - q.1).max(1e-3)
    }

    fn widest_first(&self, beside: &[Vec<usize>], start: usize, tree: usize, tree_of: &mut [usize], grown: &mut Grown) {
        let mut heap: BinaryHeap<(u32, usize, usize)> = BinaryHeap::new();
        let width = |v: usize| (self.vessels[v].wide.max(0.0) * 4096.0) as u32;
        (grown.order, grown.spare) = (vec![start], vec![]);
        tree_of[start] = tree;
        for v in &beside[start] { heap.push((width(*v), usize::MAX - *v, start)); }
        while let Some((_, turned, from)) = heap.pop() {
            let v = usize::MAX - turned;
            let to = if self.vessels[v].a == from { self.vessels[v].b } else { self.vessels[v].a };
            if tree_of[to] != usize::MAX {
                let used = |n: usize| grown.before[n].is_some_and(|b| b.1 == v);
                if !used(from) && !used(to) { grown.spare.push(v); }
                continue;
            }
            (tree_of[to], grown.before[to]) = (tree, Some((from, v)));
            grown.order.push(to);
            for n in &beside[to] { if *n != v { heap.push((width(*n), usize::MAX - *n, to)); } }
        }
        grown.spare.sort_unstable();
        grown.spare.dedup();
    }

    pub fn flow(&self) -> Streams {
        let many = self.at.len();
        let beside = self.beside();
        let mut out = Streams { trees: vec![], tree_of: vec![usize::MAX; many], seconds: vec![0.0; many], widths_along: vec![0.0; many], taken: vec![0.0; many], dry: vec![0.0; many] };
        let mut grown = Grown { order: vec![], before: vec![None; many], spare: vec![] };
        let mut widest: Vec<usize> = (0..self.vessels.len()).filter(|v| self.vessels[*v].a != self.vessels[*v].b).collect();
        widest.sort_by(|a, b| self.vessels[*b].wide.total_cmp(&self.vessels[*a].wide).then(a.cmp(b)));
        let (mut passes, mut resists) = (vec![0.0f32; many], vec![0.0f32; many]);
        for v in widest {
            let start = self.vessels[v].a;
            if out.tree_of[start] != usize::MAX { continue; }
            self.widest_first(&beside, start, out.trees.len(), &mut out.tree_of, &mut grown);
            let tree = self.settle(&grown, &mut out, &mut passes, &mut resists);
            out.trees.push(tree);
        }
        out
    }

    fn settle(&self, grown: &Grown, out: &mut Streams, passes: &mut [f32], resists: &mut [f32]) -> Tree {
        let made: f32 = grown.order.iter().map(|n| self.gives[*n].max(0.0)).sum();
        let wanted: f32 = grown.order.iter().map(|n| (-self.gives[*n]).max(0.0)).sum();
        let mut tree = Tree { runs: vec![], made, transit_seconds: 0.0, beat_seconds: 1.0, lead: 0.0 };
        if made <= LEAST_FLOW { return tree; }
        let served = if wanted > 0.0 { made / wanted } else { 0.0 };
        for n in &grown.order {
            out.taken[*n] = (-self.gives[*n]).max(0.0) * served;
            passes[*n] = self.gives[*n].max(0.0) - out.taken[*n];
        }
        for n in grown.order.iter().rev() { if let Some((from, _)) = grown.before[*n] { passes[from] += passes[*n]; } }
        let mut held = 0.0;
        for n in &grown.order {
            let Some((from, v)) = grown.before[*n] else { continue };
            let (carries, long, toward_the_start) = (passes[*n].abs(), self.long(v), passes[*n] >= 0.0);
            let takes = long / cells_per_second(carries, self.pace);
            out.seconds[*n] = out.seconds[from] + if toward_the_start { -takes } else { takes };
            out.widths_along[*n] = out.widths_along[from] + long / self.vessels[v].wide.max(THINNEST_WIDTH_COUNTED_CELLS);
            tree.runs.push(Run { vessel: v, carries, seconds: [self.vessels[v].a, self.vessels[v].b].map(|p| out.seconds[p]), meets_midway: false });
            held += carries * takes;
            let open = lumen(carries.max(LEAST_FLOW)) + WIDTH_THAT_STAYS_OPEN_UNUSED * self.vessels[v].wide;
            resists[*n] = resists[from] + long / (open * open);
        }
        for v in &grown.spare {
            let own = self.vessels[*v];
            tree.runs.push(Run { vessel: *v, carries: own.wide * own.wide, seconds: [own.a, own.b].map(|p| out.seconds[p]), meets_midway: true });
        }
        let usual = (grown.order.iter().map(|n| resists[*n]).sum::<f32>() / grown.order.len() as f32).max(1e-6);
        for n in &grown.order { out.dry[*n] = resists[*n] / (resists[*n] + usual); }
        tree.transit_seconds = held / made;
        tree.beat_seconds = beat_seconds(tree.transit_seconds);
        tree
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(xs: &[f32], wide: f32, gives: &[(usize, f32)]) -> Web {
        let mut w = Web { pace: 1.0, ..Web::default() };
        for x in xs { w.place((*x, 5.0)); }
        for n in 1..xs.len() { w.vessels.push(Vessel { a: n - 1, b: n, wide, through: Through::Ground }); }
        for (n, g) in gives { w.gives[*n] = *g; }
        w
    }

    #[test]
    fn food_runs_from_where_it_is_made_to_where_it_is_wanted_whichever_end_that_is() {
        for (gives, forward) in [([(0, 1.0), (3, -1.0)], true), ([(3, 1.0), (0, -1.0)], false)] {
            let s = chain(&[0.0, 10.0, 20.0, 30.0], 1.0, &gives).flow();
            assert!(s.seconds.windows(2).all(|p| (p[1] > p[0]) == forward), "{:?}", s.seconds);
        }
    }

    #[test]
    fn nothing_is_lost_where_two_vessels_join() {
        let mut w = chain(&[0.0, 10.0, 20.0], 1.0, &[(0, 2.0), (2, -5.0)]);
        let side = w.place((10.0, 15.0));
        w.gives[side] = 3.0;
        w.vessels.push(Vessel { a: side, b: 1, wide: 0.5, through: Through::Ground });
        let s = w.flow();
        let carried = |v: usize| s.trees[0].runs.iter().find(|r| r.vessel == v).expect("a run").carries;
        assert_eq!([carried(0), carried(1), carried(2)], [2.0, 5.0, 3.0]);
    }

    #[test]
    fn a_vessel_that_carries_a_hundredfold_runs_far_faster() {
        assert!(cells_per_second(10.0, 1.0) > 6.0 * cells_per_second(0.1, 1.0));
    }

    #[test]
    fn a_small_tree_beats_fast_and_a_large_one_slowly() {
        let beat = |size: f32| chain(&[0.0, 10.0 * size, 20.0 * size, 30.0 * size], size, &[(0, size), (3, -size)]).flow().trees[0].beat_seconds;
        assert!(beat(12.0) > 2.0 * beat(0.3), "{} {}", beat(0.3), beat(12.0));
    }

    #[test]
    fn beats_of_joined_trees_always_divide() {
        for host in [0.5f32, 2.3, 7.0, 31.0] { for own in [0.4f32, 0.9, 3.1, 12.0, 40.0] { let many = beat_that_fits(own, host, 0.0) / host; let whole = many.max(1.0 / many); assert!((whole - whole.round()).abs() < 1e-3, "{own} on {host} gave {many}"); } }
    }

    fn times_in(round: f32, beat: f32) -> f32 { round / beat }

    fn is_whole(many: f32) -> bool { many > 0.5 && (many - many.round()).abs() < 1e-3 * many }

    #[test]
    fn a_beat_fits_a_round_a_whole_number_of_times_and_stays_near_its_own_length() {
        for round in [8.0f32, 20.0] { for own in [0.3f32, 0.9, 1.7, 3.1] {
            let beat = beat_in_a_round(own, round);
            assert!(is_whole(times_in(round, beat)), "{own} in {round} gave {beat}");
            assert!((beat / own).ln().abs() < 0.30, "{own} became {beat}");
        } }
    }

    #[test]
    fn a_guest_faster_or_slower_than_its_host_closes_the_same_round() {
        for round in [8.0f32, 20.0] { for host in [0.4f32, 1.1, 2.6, 7.0] { for own in [0.3f32, 0.9, 3.1, 12.0, 40.0] {
            let host = beat_in_a_round(host, round);
            let guest = beat_that_fits(own, host, round);
            assert!(is_whole(times_in(round, guest)), "{own} on {host} in {round} gave {guest}");
            assert!(is_whole((guest / host).max(host / guest)), "{own} on {host} gave {guest}");
        } } }
    }

    #[test]
    fn without_a_round_a_beat_keeps_its_own_length() {
        for own in [0.3f32, 2.7, 31.0] { assert_eq!(beat_in_a_round(own, 0.0), own); }
    }

    #[test]
    fn the_finest_vessels_run_steady_and_wide_ones_pulse() {
        assert!(swing_left(3.0) < 0.1 && swing_left(60.0) > 0.9);
    }

    #[test]
    fn a_loop_is_filled_from_both_sides() {
        let mut w = chain(&[0.0, 10.0, 20.0], 1.0, &[(0, 1.0), (2, -1.0)]);
        w.vessels.push(Vessel { a: 0, b: 2, wide: 0.2, through: Through::Ground });
        let s = w.flow();
        assert_eq!(s.trees[0].runs.iter().filter(|r| r.meets_midway).count(), 1);
    }

    #[test]
    fn the_far_end_of_a_long_vessel_runs_dry_first() {
        let s = chain(&[0.0, 10.0, 60.0, 200.0], 1.0, &[(3, 1.0), (0, -1.0)]).flow();
        assert!(s.dry[3] - s.dry[0] > 0.3, "{:?}", s.dry);
    }
}
