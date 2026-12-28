use crate::history::{CH, CW};
use crate::law::adapt;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

pub const GW: usize = CW / 2;
pub const GH: usize = CH / 2;
pub const GN: usize = GW * GH;
const ROUNDS_OF_USE: usize = 5;
const GAIN_OF_USE: f32 = 9.0;
const TOO_FAR: u32 = 64 * 4000;

pub type Used = BTreeMap<(usize, usize), f32>;
pub type Places = BTreeMap<usize, (f32, f32)>;

#[derive(Clone, Copy, Debug)]
pub struct Ways { pub along: f32, pub upright: f32, pub slanting: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Hub { pub at: usize, pub weight: f32 }

pub fn cell(n: usize) -> usize { n / GW * 2 * CW + n % GW * 2 }
pub fn node(x: f32, y: f32) -> usize { (y.max(2.0) as usize / 2).min(GH - 2) * GW + (x.max(2.0) as usize / 2).min(GW - 2) }

fn trodden_lazy(k: &mut [f32], init: &impl Fn(usize) -> f32, dear: &Ways, sites: &[usize], hub: usize, far: &mut [u32], next: &mut [u32], wanted: &[bool], want_count: usize, touched: &mut Vec<usize>) -> Used {
    for &i in touched.iter() { far[i] = u32::MAX; next[i] = u32::MAX; }
    touched.clear();
    let mut heap = BinaryHeap::from([Reverse((0u32, hub as u32))]);
    far[hub] = 0;
    touched.push(hub);
    let mut waiting = want_count;
    let diagonal = 1.41 * dear.slanting;
    let steps = [(-1i64, 0i64, dear.along), (1, 0, dear.along), (0, -1, dear.upright), (0, 1, dear.upright), (-1, -1, diagonal), (1, -1, diagonal), (-1, 1, diagonal), (1, 1, diagonal)];
    while let Some(Reverse((d, i))) = heap.pop() {
        let i = i as usize;
        if d > far[i] { continue; }
        if d > TOO_FAR { break; }
        if wanted[i] { waiting -= 1; if waiting == 0 { break; } }
        let (ix, iy) = ((i % GW) as i64, (i / GW) as i64);
        for (dx, dy, l) in steps {
            let (a, b) = (ix + dx, iy + dy);
            if a < 1 || b < 1 || a >= GW as i64 - 1 || b >= GH as i64 - 1 { continue; }
            let n = b as usize * GW + a as usize;
            let mut kn = k[n];
            if kn < 0.0 { kn = init(n); k[n] = kn; }
            if kn == 0.0 { continue; }
            let cost = d.saturating_add((l * 64.0 / kn) as u32 + 1);
            if cost < far[n] {
                if far[n] == u32::MAX { touched.push(n); }
                far[n] = cost;
                next[n] = i as u32;
                heap.push(Reverse((cost, n as u32)));
            }
        }
    }
    let mut used = Used::new();
    for s in sites.iter().filter(|s| far[**s] <= TOO_FAR) {
        let mut i = *s;
        while next[i] != u32::MAX {
            let n = next[i] as usize;
            *used.entry((i.min(n), i.max(n))).or_insert(0.0) += 1.0;
            i = n;
        }
    }
    used
}

#[cfg(test)]
fn trodden(k: &[f32], dear: &Ways, sites: &[usize], hub: usize) -> Used {
    let mut k_copy = k.to_vec();
    let (mut far, mut next) = (vec![u32::MAX; GN], vec![u32::MAX; GN]);
    let mut wanted = vec![false; GN];
    for s in sites { wanted[*s] = true; }
    let want_count = wanted.iter().filter(|w| **w).count();
    let mut touched = Vec::new();
    trodden_lazy(&mut k_copy, &|_| 0.0, dear, sites, hub, &mut far, &mut next, &wanted, want_count, &mut touched)
}

pub fn settle(k: &mut [f32], dear: &Ways, sites: &[usize], hubs: &[Hub], gathers: f32) -> Used {
    settle_with(k, &|_| 0.0, dear, sites, hubs, gathers)
}

pub fn settle_lazy(dear: &Ways, sites: &[usize], hubs: &[Hub], gathers: f32, init: impl Fn(usize) -> f32) -> Used {
    let mut k = vec![-1.0f32; GN];
    settle_with(&mut k, &init, dear, sites, hubs, gathers)
}

pub fn settle_with_cache(k: &mut [f32], dear: &Ways, sites: &[usize], hubs: &[Hub], gathers: f32, init: impl Fn(usize) -> f32) -> Used {
    settle_with(k, &init, dear, sites, hubs, gathers)
}

fn settle_with(k: &mut [f32], init: &impl Fn(usize) -> f32, dear: &Ways, sites: &[usize], hubs: &[Hub], gathers: f32) -> Used {
    let mut last = Used::new();
    let all = sites.len() as f32 * hubs.iter().map(|h| h.weight).sum::<f32>();
    let (mut far, mut next) = (vec![u32::MAX; GN], vec![u32::MAX; GN]);
    let mut wanted = vec![false; GN];
    for s in sites { wanted[*s] = true; }
    let want_count = wanted.iter().filter(|w| **w).count();
    let mut touched = Vec::with_capacity(4096);
    for _ in 0..ROUNDS_OF_USE {
        last = Used::new();
        for h in hubs { for (link, f) in trodden_lazy(k, init, dear, sites, h.at, &mut far, &mut next, &wanted, want_count, &mut touched) { *last.entry(link).or_insert(0.0) += f * h.weight; } }
        let mut borne: BTreeMap<usize, f32> = BTreeMap::new();
        for ((a, b), f) in &last { for n in [*a, *b] { *borne.entry(n).or_insert(0.0) += 0.5 * f; } }
        for (n, f) in borne {
            if k[n] < 0.0 { k[n] = init(n); }
            k[n] = adapt(k[n], f / all, GAIN_OF_USE, gathers, 0.0);
        }
    }
    last
}

pub fn smoothed(used: &Used, pulls: usize, held: &[usize], enters: impl Fn(f32, f32) -> bool) -> Places {
    let mut places: Places = used.keys().flat_map(|(a, b)| [*a, *b]).map(|n| (n, ((n % GW * 2) as f32, (n / GW * 2) as f32))).collect();
    for _ in 0..pulls {
        let mut drawn: BTreeMap<usize, (f32, f32, f32, u32)> = BTreeMap::new();
        for ((a, b), f) in used { for (one, other) in [(a, b), (b, a)] {
            let (p, to) = (places[other], drawn.entry(*one).or_default());
            *to = (to.0 + f * p.0, to.1 + f * p.1, to.2 + f, to.3 + 1);
        } }
        for (n, (x, y, f, links)) in drawn {
            let p = places[&n];
            let next = (0.5 * (p.0 + x / f), 0.5 * (p.1 + y / f));
            if links > 1 && !held.contains(&n) && enters(next.0, next.1) { places.insert(n, next); }
        }
    }
    places
}

pub fn way_from(used: &Used, places: &Places, start: usize) -> BTreeMap<usize, f32> {
    let mut beside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (a, b) in used.keys() { beside.entry(*a).or_default().push(*b); beside.entry(*b).or_default().push(*a); }
    let mut way = BTreeMap::from([(start, 0.0)]);
    let mut next = VecDeque::from([start]);
    while let Some(n) = next.pop_front() {
        for o in beside.get(&n).into_iter().flatten() {
            if way.contains_key(o) { continue; }
            let (p, q) = (places[&n], places[o]);
            way.insert(*o, way[&n] + (p.0 - q.0).hypot(p.1 - q.1));
            next.push_back(*o);
        }
    }
    way
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVEN: Ways = Ways { along: 1.0, upright: 1.0, slanting: 1.0 };

    fn sites() -> Vec<usize> { (0..20).map(|k| node(300.0 + 30.0 * k as f32, 500.0 + 40.0 * (k % 3) as f32)).collect() }

    #[test]
    fn use_gathers_many_ways_into_few() {
        let hub = [Hub { at: node(600.0, 200.0), weight: 1.0 }];
        let uneven = || (0..GN).map(|n| 0.3 + crate::rng::noise(7, (n % GW) as f32 / 9.0, (n / GW) as f32 / 9.0)).collect::<Vec<f32>>();
        let after = settle(&mut uneven(), &EVEN, &sites(), &hub, 0.4).len();
        let bare = trodden(&uneven(), &EVEN, &sites(), hub[0].at).len();
        assert!((after as f32) < 0.93 * bare as f32, "{after} links after use, {bare} before");
    }

    #[test]
    fn several_hubs_share_one_network() {
        let hubs: Vec<Hub> = [300.0, 600.0, 900.0].map(|x| Hub { at: node(x, 200.0), weight: 1.0 }).into();
        let used = settle(&mut vec![1.0; GN], &EVEN, &sites(), &hubs, 0.5);
        let way = way_from(&used, &smoothed(&used, 0, &[], |_, _| true), hubs[0].at);
        assert!(hubs.iter().map(|h| h.at).chain(sites()).all(|n| way.contains_key(&n)));
    }
}
