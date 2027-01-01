//! How long a battery that is being charged takes until it is full.

/// Right after the cable is plugged in a level jumps, as the voltage does. That is not charge.
const SETTLE: i64 = 4 * 60;
/// What counts is how fast it went in the last minutes.
const WINDOW: i64 = 15 * 60;
/// It has to rise by this much, over this time, before that says anything.
const RISEN: u8 = 3;
const TIME: i64 = 4 * 60;
/// From here on a lithium cell takes less and less, until a percent takes so many times as long.
const SLOWER: f64 = 80.0;
const SLOWEST: f64 = 4.0;

/// Full enough: some say that they are done instead of the last percent.
pub const DONE: u8 = 97;

/// When it was how full, the oldest first: seconds and percent.
pub type Point = (i64, u8);

/// Without the jump at the beginning.
fn settled(all: &[Point]) -> &[Point] {
    let n = all.first().map_or(0, |f| all.partition_point(|p| p.0 < f.0 + SETTLE));
    &all[n..]
}
/// How long it takes from one level to another, in a measure of its own, as cells usually do it.
fn usual(from: f64, to: f64) -> f64 {
    let sum = |p: f64| {
        let over = (p - SLOWER).max(0.0);
        p + (SLOWEST - 1.0) * over * over / (2.0 * (100.0 - SLOWER))
    };
    sum(to) - sum(from)
}
/// When a battery reached a level.
fn reached(all: &[Point], percent: u8) -> f64 {
    let n = all.partition_point(|p| p.1 < percent).min(all.len() - 1);
    match n.checked_sub(1).map(|b| (all[b], all[n])) {
        Some((a, b)) if b.1 > a.1 => a.0 as f64 + (b.0 - a.0) as f64 * (percent.min(b.1) - a.1) as f64 / (b.1 - a.1) as f64,
        _ => all[n].0 as f64,
    }
}

/// Seconds until it is full. `before`: the last time it was filled up, if somebody saw it. Nothing while that cannot be said.
pub fn left(points: &[Point], before: Option<&[Point]>, now: i64) -> Option<i64> {
    let points = settled(points);
    let &(at, percent) = points.last().filter(|p| p.1 < 100)?;
    // It may have begun higher up than this one is.
    let before = before.map(settled).filter(|b| b.is_sorted_by_key(|p| p.1) && b.first().is_some_and(|p| p.1 <= percent) && b.last().is_some_and(|p| p.1 >= DONE));
    let lowest = before.map_or(0, |b| b[0].1);
    let cost = |from: u8, to: u8| match before {
        Some(b) => reached(b, to) - reached(b, from),
        None => usual(from as f64, to as f64),
    };
    let &(since, low) = points.iter().find(|p| p.0 >= at - WINDOW && p.1 >= lowest)?;
    let pace = if percent >= low.saturating_add(RISEN) && at - since >= TIME {
        (at - since) as f64 / cost(low, percent).max(1.0)
    } else {
        // Then it goes as it did before.
        before.map(|_| 1.0)?
    };
    // Some of the way to the next percent is done already.
    let done = ((now - at).max(0) as f64).min(pace * cost(percent, percent + 1));
    Some((pace * cost(percent, 100) - done).max(0.0) as i64)
}

/// In minutes, and so roughly that it does not change all the time.
pub fn rough(secs: i64) -> u64 {
    let step = if secs > 3600 { 15 } else { 5 };
    (secs.max(1) as u64).div_ceil(step * 60) * step
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A G502 X PLUS, as it was charged once.
    const MOUSE: [Point; 18] = [
        (0, 37),
        (120, 43),
        (136, 44),
        (256, 48),
        (376, 50),
        (496, 53),
        (616, 56),
        (746, 60),
        (866, 64),
        (991, 68),
        (1111, 72),
        (1231, 76),
        (1351, 78),
        (1471, 81),
        (1591, 83),
        (1711, 85),
        (1830, 87),
        (1901, 88),
    ];
    fn minutes(s: Option<i64>) -> f64 {
        s.unwrap() as f64 / 60.0
    }

    #[test]
    fn the_jump_at_the_beginning_says_nothing() {
        assert_eq!(left(&MOUSE[..3], None, 136), None);
        assert_eq!(left(&MOUSE[..5], None, 376), None, "too early");
        assert!(left(&MOUSE[..7], None, 616).is_some());
        assert_eq!(left(&[], None, 0), None);
    }
    #[test]
    fn a_mouse_gets_there_step_by_step() {
        let end: Vec<f64> = (6..MOUSE.len()).map(|n| (MOUSE[n].0 as f64) / 60.0 + minutes(left(&MOUSE[..=n], None, MOUSE[n].0))).collect();
        let (low, high) = end.iter().fold((f64::MAX, 0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(low > 45.0 && high < 70.0, "{end:?}");
    }
    #[test]
    fn it_goes_as_it_did_before() {
        // Ten minutes for the last two percent, which nobody would have guessed.
        let full: Vec<Point> = MOUSE.into_iter().chain([(2500, 95), (2900, 98), (3500, 100)]).collect();
        let at = |n: usize, speed: i64| {
            let now: Vec<Point> = MOUSE[..=n].iter().map(|p| (p.0 * speed, p.1)).collect();
            minutes(left(&now, Some(&full), now[n].0)) / speed as f64
        };
        for n in [3, 8, 17] {
            let truth = (3500 - MOUSE[n].0) as f64 / 60.0;
            assert!((at(n, 1) - truth).abs() < 1.5, "{n}: {} {truth}", at(n, 1));
        }
        assert!((at(17, 2) - 26.6).abs() < 1.5, "a weaker charger");
        // One that began higher up, or was not finished, is no help.
        assert_eq!(left(&MOUSE[..5], Some(&full[10..]), 376), None);
        assert_eq!(left(&MOUSE[..5], Some(&MOUSE), 376), None);
    }
    #[test]
    fn time_goes_by_between_two_levels() {
        let at = |now| left(&MOUSE, None, now).unwrap();
        assert_eq!(at(1901) - at(1921), 20);
        assert_eq!(at(2901), at(3901), "but it is not done before it says so");
        assert_eq!(left(&[(0, 90), (400, 100)], None, 400), None);
    }
    #[test]
    fn nobody_needs_to_know_it_to_the_minute() {
        assert_eq!([0, 60, 301, 1140, 3600, 3700, 5400].map(rough), [5, 5, 10, 20, 60, 75, 90]);
    }
}
