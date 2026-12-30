//! How the dashboard fills a screen, whatever its size and shape.
use crate::{rect, Rect};

/// Between two panels, and between them and the edge.
pub const GAP: f32 = 14.0;

/// How high the batteries are, and how much the network above them needs.
const GEAR: f32 = 150.0;
const ABOVE: f32 = 200.0;

/// Too narrow for two panels with everything in them.
pub fn upright(w: f32, h: f32) -> bool {
    w <= h * 1.2
}
/// Where the processor, the graphics card, the memory, the disks and the network go, and the batteries of devices, if there are any and
/// there is room for them.
pub fn arrange(w: f32, h: f32, gear: bool) -> Vec<Rect> {
    let row = |y: f32, h: f32, parts: &[f32]| {
        let free = w - GAP * (parts.len() + 1) as f32;
        let mut x = GAP;
        parts
            .iter()
            .map(|p| {
                let r = rect(x.round(), y.round(), (x + free * p).round() - x.round(), (y + h).round() - y.round());
                x += free * p + GAP;
                r
            })
            .collect::<Vec<_>>()
    };
    let mut all = if !upright(w, h) {
        let free = h - GAP * 3.0;
        let top = row(GAP, free * 0.525, &[0.63, 0.37]);
        let low = row(GAP * 2.0 + free * 0.525, free * 0.475, &[0.235, 0.53, 0.235]);
        vec![top[0], top[1], low[0], low[1], low[2]]
    } else {
        // On a screen that stands upright they lie on top of each other.
        let free = h - GAP * 5.0;
        let (a, b, c, d) = (free * 0.27, free * 0.25, free * 0.24, free * 0.24);
        let low = row(GAP * 3.0 + a + b, c, &[0.5, 0.5]);
        vec![row(GAP, a, &[1.0])[0], row(GAP * 2.0 + a, b, &[1.0])[0], low[0], row(GAP * 4.0 + a + b + c, d, &[1.0])[0], low[1]]
    };
    if gear && all[4].h >= ABOVE + GAP + GEAR {
        let below = all[4].cut_bottom(GEAR);
        all[4].cut_bottom(GAP);
        all.push(below);
    }
    all
}

/// How `n` equal boxes, `ratio` times as wide as high, get as large as possible: columns and rows.
pub fn grid(n: usize, w: f32, h: f32, ratio: f32, gap: f32) -> (usize, usize) {
    let size = |cols: usize| {
        let rows = n.div_ceil(cols);
        ((w + gap) / cols as f32 - gap).min(((h + gap) / rows as f32 - gap) * ratio)
    };
    let cols = (1..=n.max(1)).max_by(|a, b| size(*a).total_cmp(&size(*b)).then(b.cmp(a))).unwrap_or(1);
    (cols, n.div_ceil(cols))
}

/// How large the dashboard is drawn, given the size of the rest and that of the screen in pixels. It gets smaller to have room for
/// everything, but not so small that it could not be read.
pub fn zoom(wanted: f32, screen: f32, w: f32, h: f32) -> f32 {
    let (long, short) = if !upright(w, h) { (w / 1888.0, h / 1110.0) } else { (w / 1040.0, h / 1700.0) };
    wanted.min(long).min(short).max(screen * 0.8)
}

/// The top of a scale for bytes: the next round number, so that it does not change with every look.
pub fn ceiling(peak: f64, least: f64) -> f64 {
    let v = peak.max(least).max(1.0);
    let unit = 1024f64.powf((v.ln() / 1024f64.ln()).floor());
    [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0].into_iter().map(|n| n * unit).find(|n| *n >= v).unwrap_or(unit * 1024.0)
}

/// How many minutes the curves can go back.
pub const SPANS: [u32; 3] = [5, 15, 60];
/// Longer than this without a look, in seconds, and nothing is known of the time in between. Next to a game there is one every five.
const BREAK: f64 = 12.0;
/// The most seconds that a peak may stand for. In a small picture of an hour a point is most of a minute, and a thread that is busy now
/// and then would look as if it never had been anything else.
const SHORT: f64 = 8.0;

/// The curves through what was measured in the last `span` seconds until `now`: the times are seconds, and of each point it tells how
/// far to the right it is, 0–1. No more points than one for each of `width`: what comes together there is their average,
/// unless one of them reached `peak`. That would be lost, and then the highest one stands for all, as long as these are only some seconds.
pub fn strokes(points: &[(f64, f32)], now: f64, span: f64, width: f32, peak: f32) -> Vec<Vec<(f32, f32)>> {
    let step = span / width.max(1.0) as f64;
    let mut all: Vec<Vec<(f32, f32)>> = vec![];
    let mut was: Option<f64> = None;
    // The part of the time that the last point stands for, and of how many it is the average. These parts stay where they are while time
    // goes on, or the whole curve would tremble.
    let (mut part, mut n, mut mean, mut most) = (0.0, 0.0, 0.0, 0.0f32);
    for &(t, v) in points.iter().filter(|p| p.0 >= now - span) {
        let x = (1.0 - (now - t) / span) as f32;
        let its = (t / step).floor();
        let whole = was.is_some_and(|w| t - w <= BREAK);
        match all.last_mut().filter(|_| whole) {
            // Every second has a place of its own.
            Some(l) if step > 1.5 && its == part => {
                n += 1.0;
                mean += (v - mean) / n;
                most = most.max(v);
                if let Some(p) = l.last_mut() {
                    *p = (x, if most >= peak && step <= SHORT { most } else { mean });
                }
            }
            Some(l) => {
                l.push((x, v));
                (n, mean, most) = (1.0, v, v);
            }
            None => {
                all.push(vec![(x, v)]);
                (n, mean, most) = (1.0, v, v);
            }
        }
        (was, part) = (Some(t), its);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    const NEVER: f32 = f32::INFINITY;

    #[test]
    fn a_curve_lies_where_its_time_is() {
        // Looked at every five seconds for a minute, then not for two minutes, then every second.
        let mut all: Vec<_> = (0..12).map(|i| (1000.0 + i as f64 * 5.0, 0.5)).collect();
        all.extend((0..61).map(|i| (1180.0 + i as f64, 0.2)));
        let s = strokes(&all, 1240.0, 300.0, 600.0, NEVER);
        assert_eq!(s.iter().map(Vec::len).collect::<Vec<_>>(), [12, 61], "nothing is known of the time in between");
        assert!((s[0][0].0 - 0.2).abs() < 1e-3 && (s[1][0].0 - 0.8).abs() < 1e-3 && s[1][60].0 == 1.0, "{s:?}");
        assert!(strokes(&all, 1240.0, 60.0, 600.0, NEVER).iter().flatten().all(|p| p.0 >= 0.0 && p.1 == 0.2), "what is older is not in it");
        assert!(strokes(&[], 0.0, 300.0, 600.0, NEVER).is_empty());
    }
    #[test]
    fn an_hour_has_no_more_points_than_room_and_stays_calm() {
        let all: Vec<_> = (0..3600).map(|i| (i as f64, if i % 2 == 0 { 0.0 } else { 1.0 })).collect();
        let s = strokes(&all, 3599.0, 3600.0, 100.0, NEVER);
        assert!(s.len() == 1 && s[0].len() <= 101, "{}", s[0].len());
        assert!(s[0].iter().all(|p| (p.1 - 0.5).abs() < 0.03), "the average of what comes together");
        // One second later only the ends are different.
        let later = strokes(&all, 3600.0, 3600.0, 100.0, NEVER);
        assert!(s[0][2..90].iter().zip(&later[0][2..90]).all(|(a, b)| a.1 == b.1));
    }
    #[test]
    fn a_short_peak_is_still_there_in_an_hour() {
        let all: Vec<_> = (0..3600).map(|i| (i as f64, [0.3, 0.7, 0.95][(i == 1000) as usize + (i == 1801) as usize * 2])).collect();
        let highest = |peak| strokes(&all, 3599.0, 3600.0, 600.0, peak)[0].iter().map(|p| p.1).fold(0.0, f32::max);
        assert!(highest(NEVER) < 0.45);
        assert_eq!(highest(0.8), 0.95);
        let s = strokes(&all, 3599.0, 3600.0, 600.0, 0.8);
        assert_eq!(s[0].iter().filter(|p| p.1 > 0.45).count(), 1, "what did not reach it is an average as before");
        let small = strokes(&all, 3599.0, 3600.0, 80.0, 0.8);
        assert!(small[0].iter().all(|p| p.1 < 0.35), "one second does not stand for most of a minute");
    }
    #[test]
    fn only_spans_that_can_be_chosen() {
        let span = |minutes| crate::config::Dashboard { minutes, ..Default::default() }.span();
        assert_eq!([0, 5, 15, 60, 9999].map(span), [5, 5, 15, 60, 60]);
    }

    #[test]
    fn panels_neither_meet_nor_leave_the_screen() {
        for (w, h) in [(1888.0, 1118.0), (1707.0, 890.0), (3440.0, 1360.0), (1350.0, 2330.0), (1200.0, 1200.0)] {
            let all = arrange(w, h, true);
            assert_eq!(all[..4], arrange(w, h, false)[..4], "a device that comes or goes only moves the network");
            assert_eq!(all.len(), if w == h { 5 } else { 6 });
            for (i, a) in all.iter().enumerate() {
                assert!(a.x >= GAP && a.y >= GAP && a.right() <= w - GAP + 1.0 && a.bottom() <= h - GAP + 1.0, "{a:?} on {w}x{h}");
                assert!(a.w > 300.0 && a.h >= if i == 5 { GEAR } else { ABOVE }, "{a:?} on {w}x{h}");
                for b in &all[i + 1..] {
                    let apart = a.right() + GAP - 2.0 <= b.x || b.right() + GAP - 2.0 <= a.x || a.bottom() + GAP - 2.0 <= b.y || b.bottom() + GAP - 2.0 <= a.y;
                    assert!(apart, "{a:?} {b:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn boxes_get_as_large_as_possible() {
        assert_eq!(grid(16, 850.0, 380.0, 2.2, 8.0), (4, 4));
        assert_eq!(grid(6, 850.0, 380.0, 2.2, 8.0), (3, 2));
        assert_eq!(grid(1, 850.0, 380.0, 2.2, 8.0), (1, 1));
        let (cols, rows) = grid(128, 850.0, 380.0, 2.2, 8.0);
        assert!(cols * rows >= 128 && (cols - 1) * rows < 128);
        assert_eq!(grid(0, 850.0, 380.0, 2.2, 8.0), (1, 0));
    }
    #[test]
    fn it_gets_smaller_only_as_far_as_it_can_be_read() {
        assert!((zoom(1.14, 1.0, 1920.0, 1135.0) - 1.0169).abs() < 0.001);
        assert_eq!(zoom(1.14, 1.0, 2560.0, 1375.0), 1.14, "never larger than the rest");
        assert_eq!(zoom(1.0, 1.0, 1366.0, 700.0), 0.8);
        assert_eq!(zoom(1.5, 1.5, 3840.0, 2070.0), 1.5);
    }
    #[test]
    fn scales_end_with_a_round_number() {
        const MB: f64 = 1024.0 * 1024.0;
        assert_eq!(ceiling(3.0 * MB, 0.0), 5.0 * MB);
        assert_eq!(ceiling(5.0 * MB, 0.0), 5.0 * MB);
        assert_eq!(ceiling(700.0 * MB, 0.0), 1024.0 * MB);
        assert_eq!(ceiling(0.0, MB), MB, "nothing at all does not fill the picture");
        assert_eq!(ceiling(0.0, 0.0), 1.0);
    }
}
