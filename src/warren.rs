use crate::den::{hollow_out, Digger};
use crate::history::{Canvas, Made, Matter, CH, CW};
use crate::law::Powers;
use crate::rng::{fbm, noise, Rng};
use crate::traffic::{cell, node, settle_with_cache, smoothed, Hub, Ways, GN};

const SHARE_OF_KINDS_THAT_BUILD_WARRENS: f32 = 0.8;
const FEWEST_ROOMS: f32 = 6.0;
const MOST_ROOMS: f32 = 44.0;
const TOIL_BY_HARDNESS: f32 = 3.0;
const EASE_OF_WOOD_TO_ITS_EATERS: f32 = 1.4;
const BORE_KEPT_IN_HARD_GROUND: f32 = 0.35;
const ROOMS_STOP_WIDENING_AT_BORE_CELLS: f32 = 5.0;
const SHALLOWEST_OVER_PERSON: f32 = 3.0;
const DEEPEST_OVER_PERSON: f32 = 40.0;
const SHALLOWEST_CELLS: f32 = 90.0;
const DEEPEST_CELLS: f32 = 560.0;
const NARROWEST_WARREN_CELLS: f32 = 140.0;
const WIDEST_WARREN_CELLS: f32 = 1200.0;
const MOST_STOREYS: f32 = 6.0;
const MOST_HUBS: f32 = 6.0;
const DEAREST_WAY: f32 = 3.5;
const EASE_OF_AN_OPEN_WAY: f32 = 6.0;
const EASE_OF_OPEN_AIR: f32 = 0.02;
const REACH_OF_A_WALL_CELLS: usize = 3;
const DRAWS_FOR_A_ROOM: usize = 60;
const WIDEST_BORE_CELLS: f32 = 7.0;
const BUSIEST_OVER_BORE: f32 = 1.9;
const QUIETEST_OVER_BORE: f32 = 0.6;
pub const MOST_CELLS_DUG_OVER_CANVAS: f32 = 0.05;
const PULLS_TO_SMOOTH: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Builder { pub dear: Ways, pub rooms: usize, pub storeys: usize, pub hubs: usize, pub gathers: f32, pub deep_cells: f32, pub wide_cells: f32, pub winds: f32, pub doors_into_caverns: usize }

impl Builder {
    pub fn born(person_cells: f32, rng: &mut Rng) -> Self {
        let mut dear = || 1.0 + (DEAREST_WAY - 1.0) * rng.unit().sq();
        let dear = Ways { along: dear(), upright: dear(), slanting: dear() };
        let deep = person_cells * SHALLOWEST_OVER_PERSON * (DEEPEST_OVER_PERSON / SHALLOWEST_OVER_PERSON).powf(rng.unit());
        Builder {
            dear,
            rooms: (FEWEST_ROOMS + (MOST_ROOMS - FEWEST_ROOMS) * rng.unit().sq()) as usize,
            storeys: 1 + (MOST_STOREYS * rng.unit()) as usize,
            hubs: 1 + (MOST_HUBS * rng.unit()) as usize,
            gathers: rng.range(0.35, 0.95),
            deep_cells: deep.clamp(SHALLOWEST_CELLS, DEEPEST_CELLS),
            wide_cells: rng.range(NARROWEST_WARREN_CELLS, WIDEST_WARREN_CELLS),
            winds: rng.range(0.2, 1.6),
            doors_into_caverns: (4.0 * rng.unit()) as usize,
        }
    }
}

struct Room { at: usize, dug: bool }

fn beside_solid(c: &Canvas, i: usize) -> bool {
    let (x, y, r) = (i % CW, i / CW, REACH_OF_A_WALL_CELLS);
    [(x.saturating_sub(r), y), ((x + r).min(CW - 1), y), (x, y.saturating_sub(r)), (x, (y + r).min(CH - 1))].iter().any(|(a, b)| c.mat[b * CW + a] != 0)
}

fn toil(who: &Digger, m: &Matter) -> f32 { (-TOIL_BY_HARDNESS * (m.hard - who.digs_up_to_hardness).max(0.0)).exp() }

fn gives_way(who: &Digger, m: &Matter) -> bool { m.made != Made::Root || who.eats_wood }

fn ease_at(c: &Canvas, tops: &[usize], who: &Digger, how: &Builder, bark: Option<&[f32]>, salt: u64, n: usize) -> f32 {
    let i = cell(n);
    let (x, y) = (i % CW, i / CW);
    if y < tops[x] { return 0.0; }
    let Some(m) = c.of(i) else { return if y >= c.level { 0.0 } else if beside_solid(c, i) { EASE_OF_AN_OPEN_WAY } else { EASE_OF_OPEN_AIR } };
    if !gives_way(who, m) { return 0.0; }
    let toil = if m.made == Made::Root { EASE_OF_WOOD_TO_ITS_EATERS } else { toil(who, m) };
    let uneven = (0.35 + 1.3 * fbm(c.seed ^ salt, x as f32 / 38.0, y as f32 / 38.0)).powf(2.0 * how.winds);
    toil * uneven * (1.0 + bark.map_or(0.0, |b| 0.35 * who.clings * b[i]))
}

fn choose_rooms(c: &Canvas, tops: &[usize], how: &Builder, middle: f32, k: &mut [f32], init: &impl Fn(usize) -> f32, rng: &mut Rng) -> Vec<Room> {
    let mut get = |n: usize| {
        if k[n] < 0.0 { k[n] = init(n); }
        k[n]
    };
    let across = |rng: &mut Rng| (middle + how.wide_cells * (rng.unit() - 0.5)).clamp(12.0, CW as f32 - 12.0);
    let mut rooms = vec![];
    for storey_i in 0..how.rooms {
        let storey = (storey_i % how.storeys + 1) as f32 / how.storeys as f32;
        let found = (0..DRAWS_FOR_A_ROOM).find_map(|_| {
            let x = across(rng);
            let y = tops[x as usize] as f32 + how.deep_cells * storey * rng.range(0.92, 1.08) + 6.0;
            let n = node(x, y);
            (y < CH as f32 - 12.0 && c.mat[cell(n)] != 0 && get(n) > 0.02).then_some(n)
        });
        rooms.extend(found.map(|at| Room { at, dug: true }));
    }
    for _ in 0..how.doors_into_caverns {
        let found = (0..DRAWS_FOR_A_ROOM * 4).find_map(|_| {
            let x = across(rng);
            let y = tops[x as usize] as f32 + how.deep_cells * rng.range(0.3, 1.4);
            let n = node(x, y);
            (y < CH as f32 - 12.0 && c.mat[cell(n)] == 0 && get(n) == EASE_OF_AN_OPEN_WAY).then_some(n)
        });
        rooms.extend(found.map(|at| Room { at, dug: false }));
    }
    rooms
}

pub fn build(c: &mut Canvas, who: &Digger, how: &Builder, middle: f32, bark: Option<&[f32]>, most_cells: f32, rng: &mut Rng) -> f32 {
    let tops = c.ground_tops();
    let salt = rng.unit().to_bits() as u64;
    let mut k = vec![-1.0f32; GN];
    let init = |n: usize| ease_at(c, &tops, who, how, bark, salt, n);
    let rooms = choose_rooms(c, &tops, how, middle, &mut k, &init, rng);
    if rooms.len() < 3 { return 0.0; }
    let sites: Vec<usize> = rooms.iter().map(|r| r.at).collect();
    let hubs: Vec<Hub> = (0..how.hubs).map(|h| Hub { at: sites[h * sites.len() / how.hubs], weight: 1.0 }).collect();
    let used = settle_with_cache(&mut k, &how.dear, &sites, &hubs, how.gathers, init);
    let places = smoothed(&used, PULLS_TO_SMOOTH, &[], |x, y| c.of(y as usize * CW + x as usize).is_none_or(|m| gives_way(who, m)));
    let most = used.values().copied().fold(1.0, f32::max);
    let mut busiest_first: Vec<(&(usize, usize), &f32)> = used.iter().collect();
    busiest_first.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
    let digs = |c: &Canvas, i: usize| c.of(i).is_some_and(|m| gives_way(who, m));
    let (mut left, mut dug) = (most_cells, 0.0);
    let tight: Vec<f32> = busiest_first.iter().map(|((a, _), _)| { let (x, y) = places[a]; c.of(y as usize * CW + x as usize).map_or(1.0, |m| toil(who, m).powf(BORE_KEPT_IN_HARD_GROUND)) }).collect();
    let bore = who.bore_cells.min(WIDEST_BORE_CELLS);
    for (((a, b), f), tight) in busiest_first.into_iter().zip(tight) {
        if left <= 0.0 { break; }
        let swayed = |(x, y): (f32, f32)| {
            let by = |salt: u64| 2.2 * bore * how.winds * (fbm(c.seed ^ salt, x / (8.0 * bore), y / (8.0 * bore)) - 0.5);
            (x + by(0x99A), y + by(0x99B))
        };
        let (from, to) = (swayed(places[a]), swayed(places[b]));
        let long = (to.0 - from.0).hypot(to.1 - from.1);
        let wide = bore * (QUIETEST_OVER_BORE + (BUSIEST_OVER_BORE - QUIETEST_OVER_BORE) * (f / most).sqrt());
        let wide = wide * tight;
        for s in 0..=long.ceil() as usize {
            let t = (s as f32 / long.max(1.0)).min(1.0);
            let (x, y) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            let r = (wide * (0.75 + 0.5 * noise(c.seed ^ 0x99C, x / (5.0 * bore), y / (5.0 * bore)))).max(1.0);
            hollow_out(c, (x, y), 1.1 * r, r, &digs);
        }
        left -= 2.0 * wide * long;
        dug += long;
    }
    for room in rooms.iter().filter(|r| r.dug && places.contains_key(&r.at)) {
        let (x, y) = places[&room.at];
        let r = who.room_over_bore * bore * rng.range(0.8, 1.6) * (ROOMS_STOP_WIDENING_AT_BORE_CELLS / bore).min(1.0).sqrt();
        if left <= 0.0 { break; }
        left -= 2.8 * r * r;
        if y - tops[x as usize] as f32 > r { hollow_out(c, (x, y), 1.3 * r, 0.7 * r, &digs); }
    }
    dug
}

pub fn for_kind(c: &mut Canvas, who: &Digger, middle: f32, bark: Option<&[f32]>, most_cells: f32, rng: &mut Rng) -> f32 {
    let how = Builder::born(c.person_cells(), rng);
    if rng.unit() > SHARE_OF_KINDS_THAT_BUILD_WARRENS { return 0.0; }
    build(c, who, &how, middle, bark, most_cells, rng)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dug_in(hard: f32, how: &Builder) -> (Canvas, f32) {
        let mut c = crate::tests::plain_canvas(521).clone();
        let one = c.add_kind(Made::Settled, [120.0; 3], hard);
        c.level = CH;
        for i in 0..CW * CH { c.mat[i] = if i / CW < 150 { 0 } else { one }; }
        let mut rng = Rng::new(3);
        let who = Digger { digs_up_to_hardness: 0.4, bore_cells: 4.0, eats_wood: false, ..Digger::born(20.0, &[0.4], &mut rng) };
        let long = build(&mut c, &who, how, 0.5 * CW as f32, None, 60_000.0, &mut rng);
        (c, long)
    }

    fn builder() -> Builder { Builder { dear: Ways { along: 1.0, upright: 1.0, slanting: 1.0 }, rooms: 24, storeys: 3, hubs: 4, gathers: 0.6, deep_cells: 400.0, wide_cells: 700.0, winds: 0.6, doors_into_caverns: 0 } }

    fn hollow(c: &Canvas) -> usize { (150 * CW..CW * CH).filter(|i| c.mat[*i] == 0).count() }

    #[test]
    fn galleries_are_tighter_in_hard_ground() {
        let ((soft, long), (hard, _)) = (dug_in(0.4, &builder()), dug_in(0.95, &builder()));
        assert!(long > 1000.0 && hollow(&hard) * 10 < hollow(&soft) * 8, "{} cells in soft ground, {} in hard", hollow(&soft), hollow(&hard));
    }

    #[test]
    fn several_busy_places_make_rings_of_ways() {
        let islands = |hubs: usize| {
            let (c, _) = dug_in(0.4, &Builder { hubs, ..builder() });
            let (mut seen, mut many) = (vec![false; CW * CH], 0);
            for first in 0..CW * CH {
                if seen[first] || c.mat[first] == 0 { continue; }
                let (mut stack, mut cells) = (vec![first], 0);
                seen[first] = true;
                while let Some(i) = stack.pop() {
                    cells += 1;
                    for n in [i.saturating_sub(1), (i + 1).min(CW * CH - 1), i.saturating_sub(CW), (i + CW).min(CW * CH - 1)] { if !seen[n] && c.mat[n] != 0 { seen[n] = true; stack.push(n); } }
                }
                many += usize::from(cells > 200);
            }
            many
        };
        assert!(islands(6) > islands(1), "{} pieces of ground ringed with six hubs, {} with one", islands(6), islands(1));
    }
}
