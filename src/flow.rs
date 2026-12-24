use crate::net::{Net, Thread};
use crate::rng::hash;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

const CELLS_PER_SECOND_IN_A_CORD_ONE_CELL_WIDE: f32 = 26.0;
const SLOWEST_CELLS_PER_SECOND: f32 = 5.0;
const SECONDS_BETWEEN_MEALS: f32 = 2.6;
const SHARE_OF_A_CORD_IN_A_MEAL: f32 = 0.20;
const THINNEST_CORD_SEEN_TO_CARRY: f32 = 0.22;

pub struct Carrying { pub thread: usize, pub from_hub: [f32; 2], pub much: f32 }

pub struct Flow { pub cords: Vec<Carrying>, seconds_between_meals: f32 }

type Place = (usize, i32, i32);

fn place(t: &Thread, p: (f32, f32)) -> Place { (t.kind, (p.0 * 4.0).round() as i32, (p.1 * 4.0).round() as i32) }

fn seconds_along(t: &Thread) -> f32 {
    (t.b.0 - t.a.0).hypot(t.b.1 - t.a.1) / (CELLS_PER_SECOND_IN_A_CORD_ONE_CELL_WIDE * t.r.sqrt()).max(SLOWEST_CELLS_PER_SECOND)
}

impl Flow {
    pub fn of(net: &Net, round_seconds: f32) -> Self {
        let mut meets: BTreeMap<Place, Vec<usize>> = BTreeMap::new();
        for (n, t) in net.threads.iter().enumerate() { for p in [t.a, t.b] { meets.entry(place(t, p)).or_default().push(n); } }
        let mut thickest: Vec<usize> = (0..net.threads.len()).collect();
        thickest.sort_by(|a, b| net.threads[*b].r.total_cmp(&net.threads[*a].r));
        let mut reached: BTreeMap<Place, u32> = BTreeMap::new();
        for hub in thickest {
            let start = place(&net.threads[hub], net.threads[hub].a);
            if reached.contains_key(&start) { continue; }
            let mut heap = BinaryHeap::from([Reverse((0u32, start))]);
            while let Some(Reverse((so_far, p))) = heap.pop() {
                if reached.contains_key(&p) { continue; }
                reached.insert(p, so_far);
                for n in &meets[&p] {
                    let t = &net.threads[*n];
                    let other = if place(t, t.a) == p { place(t, t.b) } else { place(t, t.a) };
                    if !reached.contains_key(&other) { heap.push(Reverse((so_far + (seconds_along(t) * 1000.0) as u32, other))); }
                }
            }
        }
        let cords = net.threads.iter().enumerate().filter(|(_, t)| t.r > THINNEST_CORD_SEEN_TO_CARRY).map(|(thread, t)| {
            let from_hub = [t.a, t.b].map(|p| reached[&place(t, p)] as f32 / 1000.0);
            Carrying { thread, from_hub, much: (t.r / 1.4).sqrt().min(1.0) }
        }).collect();
        Flow { cords, seconds_between_meals: round_seconds / (round_seconds / SECONDS_BETWEEN_MEALS).round().max(1.0) }
    }

    pub fn fullness(&self, kind: usize, seconds_from_hub: f32, sec: f32) -> f32 {
        let toward_the_hub = (sec + seconds_from_hub) / self.seconds_between_meals + hash(0xF10, kind as i64, 0);
        let off = (toward_the_hub.rem_euclid(1.0) - 0.5) / (0.5 * SHARE_OF_A_CORD_IN_A_MEAL);
        (1.0 - off * off).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cord(a: f32, b: f32, r: f32) -> Thread { Thread { a: (a, 5.0), b: (b, 5.0), r, kind: 0 } }

    #[test]
    fn meals_travel_toward_the_thickest_cord_and_a_film_closes() {
        let net = Net { threads: vec![cord(0.0, 10.0, 3.0), cord(10.0, 20.0, 1.0), cord(20.0, 30.0, 0.3)], fruits: vec![], kinds: vec![] };
        let flow = Flow::of(&net, 8.0);
        let far: Vec<[f32; 2]> = flow.cords.iter().map(|c| c.from_hub).collect();
        assert!(far[0][1] < far[1][1] && far[1][1] < far[2][1], "{far:?}");
        let gone = |k: usize| far[k][1] - far[k][0];
        assert!(gone(0) < gone(1) && gone(1) < gone(2), "a thick cord is not the faster: {far:?}");
        let at = (0..400).map(|k| k as f32 * 0.01).find(|s| flow.fullness(0, *s, 0.0) > 0.99).expect("a meal somewhere");
        assert!(flow.fullness(0, at - 0.1, 0.1) > 0.98);
        assert!((flow.fullness(0, at, 0.0) - flow.fullness(0, at, 8.0)).abs() < 0.01);
    }
}
