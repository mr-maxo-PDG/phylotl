const FASTEST_CATCHING_UP_OVER_FAIR: f32 = 4.0;
const SHIFT_NOBODY_SEES_CELLS: f32 = 1.5;
const STEPS_TO_SLOW_AND_TURN: f32 = 12.0;

type Spot = (f32, f32);

fn apart(a: Spot, b: Spot) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }

pub fn bent_home(way: &[Spot], most_bent_over_its_way: f32, clear: impl Fn(Spot) -> bool) -> Option<Vec<Spot>> {
    let (start, end) = (*way.first()?, *way.last()?);
    let steps: Vec<f32> = std::iter::once(0.0).chain(way.windows(2).map(|w| apart(w[0], w[1]))).collect();
    let all: f32 = steps.iter().sum();
    if all == 0.0 { return Some(way.to_vec()); }
    if apart(start, end) > SHIFT_NOBODY_SEES_CELLS && apart(start, end) > most_bent_over_its_way * all { return None; }
    let nobody_sees = apart(start, end) < SHIFT_NOBODY_SEES_CELLS;
    let shifted = |k: usize, share: f32| (way[k].0 + share * (start.0 - end.0), way[k].1 + share * (start.1 - end.1));
    let (mut share, mut so_far) = (0.0f32, 0.0f32);
    let mut bent = vec![start];
    for k in 1..way.len() {
        let fair = steps[k] / all.max(1e-6);
        so_far += fair;
        let reach = FASTEST_CATCHING_UP_OVER_FAIR * fair;
        let wanted = so_far.clamp(share - reach, share + reach);
        let tries = [1.0, 0.75, 0.5, 0.25, 0.0, -0.25, -0.5, -1.0].map(|t: f32| if t > 0.0 { share + t * (wanted - share) } else { share + t * reach });
        share = tries.into_iter().find(|s| clear(shifted(k, *s))).or(nobody_sees.then_some(0.0))?;
        bent.push(shifted(k, share));
    }
    if !nobody_sees && (1.0 - share) * apart(start, end) > 0.5 { return None; }
    *bent.last_mut()? = start;
    Some(bent)
}

pub fn round_and_round(way: &[Spot], most_apart: f32, tightest: f32, clear: impl Fn(Spot) -> bool) -> Option<Vec<Spot>> {
    const TWICE_AS_LOOSE_BEFORE_IT_TURNS_BACK: f32 = 2.0;
    [1.0, TWICE_AS_LOOSE_BEFORE_IT_TURNS_BACK].into_iter().find_map(|loose| round_this_loose(way, most_apart, tightest, loose, &clear))
}

fn round_this_loose(way: &[Spot], most_apart: f32, tightest: f32, loose: f32, clear: impl Fn(Spot) -> bool) -> Option<Vec<Spot>> {
    const SHORTEST_ROUND_OVER_THE_WHOLE: f32 = 0.12;
    const MOST_OFF_ITS_PACE: f32 = 0.3;
    const MOST_OFF_ITS_HEADING: f32 = 0.6;
    const LOOKS_APART: usize = 3;
    let many = way.len() - 1;
    let heading = |k: usize| { let (a, b) = (way[k.saturating_sub(2)], way[(k + 2).min(many)]); (b.1 - a.1).atan2(b.0 - a.0) };
    let off = |a: f32, b: f32| { let d = heading(b as usize) - heading(a as usize); d.sin().atan2(d.cos()).abs() };
    let mut rounds: Vec<(f32, usize, usize, usize)> = vec![];
    for i in (0..many).step_by(LOOKS_APART) { for j in (i + (SHORTEST_ROUND_OVER_THE_WHOLE * many as f32) as usize..=many).step_by(LOOKS_APART) {
        let gap = apart(way[i], way[j]);
        if gap > loose * most_apart || off(i as f32, j as f32) > loose * MOST_OFF_ITS_HEADING { continue; }
        let times = (many as f32 / (j - i) as f32).round().max(1.0);
        let pace = times * (j - i) as f32 / many as f32;
        if (pace - 1.0).abs() > loose.sqrt() * MOST_OFF_ITS_PACE { continue; }
        rounds.push((gap / most_apart + 2.0 * (pace - 1.0).abs() + off(i as f32, j as f32) + 0.15 * times, i, j, times as usize));
    } }
    rounds.sort_by(|a, b| a.0.total_cmp(&b.0));
    rounds.into_iter().take(48).find_map(|(_, i, j, times)| {
        let length: f32 = way[i..=j].windows(2).map(|w| apart(w[0], w[1])).sum();
        if length < std::f32::consts::TAU * tightest / loose { return None; }
        let one = bent_home(&way[i..=j], 0.35, &clear)?;
        let steps = (one.len() - 1) as f32;
        Some((0..=many).map(|k| {
            let at = (k as f32 / many as f32 * times as f32).fract() * steps;
            let (n, t) = (at as usize, at.fract());
            let (a, b) = (one[n], one[(n + 1).min(one.len() - 1)]);
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        }).collect())
    })
}

pub fn steps_to_turn(needed: f32, steps: usize) -> f32 { (0.5 * needed).clamp(STEPS_TO_SLOW_AND_TURN, (0.2 * steps as f32).max(STEPS_TO_SLOW_AND_TURN)) }

pub fn beside_its_own_way(k: usize, steps: usize, slows: f32) -> f32 {
    let half = 0.5 * steps as f32;
    let smooth = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let past_the_turn = (k as f32 - half) / slows;
    smooth(0.5 + 0.35 * past_the_turn) * (1.0 - smooth((k as f32 / steps as f32 - 0.7) / 0.3))
}

pub fn there_and_back(steps: usize, slows: f32) -> Vec<f32> {
    let half = 0.5 * steps as f32;
    let softly = |k: f32| (k * k + slows * slows).sqrt();
    (0..=steps).map(|k| (softly(half) - softly(k as f32 - half)).max(0.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_bends_home_round_a_rock_without_a_jump() {
        let way: Vec<Spot> = (0..=240).map(|k| { let a = 0.024 * k as f32; (40.0 * a.sin(), 40.0 - 40.0 * a.cos()) }).collect();
        let clear = |p: Spot| apart(p, (3.0, 79.0)) > 1.0;
        let bent = bent_home(&way, 0.35, clear).expect("a way home");
        assert_eq!(bent[0], bent[240]);
        assert!(bent.iter().all(|p| clear(*p)));
        for (new, old) in bent.windows(2).zip(way.windows(2)) { assert!(apart(new[0], new[1]) < 1.6 * apart(old[0], old[1]) + 0.05); }
    }

    #[test]
    fn a_way_that_ends_far_off_is_not_bent() {
        let away: Vec<Spot> = (0..=100).map(|k| (k as f32, 0.0)).collect();
        assert!(bent_home(&away, 0.35, |_| true).is_none());
    }

    #[test]
    fn a_swimmer_comes_back_beside_the_way_it_went() {
        assert_eq!(beside_its_own_way(0, 240, 12.0), 0.0);
        assert_eq!(beside_its_own_way(240, 240, 12.0), 0.0);
        assert!(beside_its_own_way(100, 240, 12.0) < 0.01 && beside_its_own_way(142, 240, 12.0) > 0.99);
        assert!((1..=240).all(|k| (beside_its_own_way(k, 240, 12.0) - beside_its_own_way(k - 1, 240, 12.0)).abs() < 0.05));
    }

    #[test]
    fn one_that_circles_its_pool_goes_on_circling_and_never_turns_back() {
        let way: Vec<Spot> = (0..=240).map(|k| { let a = 0.09 * k as f32; ((14.0 + 0.004 * k as f32) * a.cos(), 9.0 * a.sin()) }).collect();
        let round = round_and_round(&way, 6.0, 2.0, |_| true).expect("a round");
        assert!(apart(round[0], round[240]) < 0.3);
        let middle_side = |w: &[Spot]| (w[1].0 - w[0].0) * w[0].1 - (w[1].1 - w[0].1) * w[0].0;
        assert!(round.windows(2).all(|w| middle_side(w) < 0.0), "it turned back");
        for w in round.windows(2) { assert!(apart(w[0], w[1]) < 1.4 * 0.09 * 15.0); }
    }

    #[test]
    fn there_and_back_slows_before_it_turns_and_ends_where_it_began() {
        let at = there_and_back(240, 12.0);
        assert!(at[0].abs() < 1e-3 && at[240].abs() < 1e-3);
        assert!(at.windows(2).all(|w| (w[1] - w[0]).abs() <= 1.0));
        assert!((at[121] - at[120]).abs() < 0.1);
    }
}
