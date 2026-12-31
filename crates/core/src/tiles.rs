//! The picture of a full drive: every folder is a tile, as large as what is in it. And where the parts of that page go.
use crate::space::Tree;
use crate::{rect, Rect};

/// Between two panels, and between them and the edge.
pub const GAP: f32 = 14.0;
/// A drive, and the pill with what can be done.
const DRIVE: f32 = 76.0;
const DOES: f32 = 58.0;
/// The narrowest a drive can be, and the widest.
const NARROW: f32 = 250.0;
const WIDE: f32 = 452.0;
/// What the choice between folders and files needs.
const HEAD: f32 = 490.0;

/// Where everything is.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub drives: Vec<Rect>,
    pub head: Rect,
    pub list: Rect,
    /// Not next to the files.
    pub map: Option<Rect>,
    /// Room for the pill at the bottom, which is as wide as it needs.
    pub does: Rect,
}
pub fn page(w: f32, h: f32, drives: usize, files: bool) -> Page {
    let room = rect(GAP, GAP, w - 2.0 * GAP, h - 2.0 * GAP);
    let n = drives.max(1);
    let wide = |cols: usize, w: f32| (w - GAP * (cols - 1) as f32) / cols as f32;
    let beside = wide(n, room.w - HEAD - GAP) >= NARROW;
    let (cols, len) = if beside {
        (n, wide(n, room.w - HEAD - GAP).min(WIDE))
    } else {
        let cols = (((room.w + GAP) / (NARROW + GAP)) as usize).clamp(1, n);
        (cols, wide(cols, room.w))
    };
    let step = DRIVE + GAP;
    let top = if beside { 0.0 } else { step };
    let place = |i: usize| rect((room.x + (i % cols) as f32 * (len + GAP)).round(), room.y + top + (i / cols) as f32 * step, len.floor(), DRIVE);
    let places: Vec<Rect> = (0..drives).map(place).collect();
    let from = if beside { room.x + n as f32 * (len + GAP) } else { room.x };
    let head = rect(from.round(), room.y, (room.right() - from).floor(), DRIVE);
    let y = room.y + top + n.div_ceil(cols) as f32 * step;
    let does = rect(room.x, room.bottom() - DOES, room.w, DOES);
    let all = rect(room.x, y, room.w, (does.y - GAP - y).max(100.0));
    let (list, map) = if files {
        (all, None)
    } else if crate::dash::upright(w, h) {
        let half = ((all.h - GAP) / 2.0).floor();
        (rect(all.x, all.y, all.w, half), Some(rect(all.x, all.y + half + GAP, all.w, all.h - half - GAP)))
    } else {
        let left = (all.w * 0.412).floor();
        (rect(all.x, all.y, left, all.h), Some(rect(all.x + left + GAP, all.y, all.w - left - GAP, all.h)))
    };
    Page { drives: places, head, list, map, does }
}

/// Fill `a` with a tile for each of these sizes, the largest first, none longer than it has to be.
pub fn squares(sizes: &[u64], a: Rect) -> Vec<Rect> {
    let total: u64 = sizes.iter().sum();
    let mut out = Vec::with_capacity(sizes.len());
    if total == 0 || a.w <= 0.0 || a.h <= 0.0 {
        return vec![Rect::default(); sizes.len()];
    }
    let of = a.w as f64 * a.h as f64 / total as f64;
    let areas: Vec<f64> = sizes.iter().map(|s| *s as f64 * of).collect();
    let (mut x, mut y, mut w, mut h) = (a.x as f64, a.y as f64, a.w as f64, a.h as f64);
    let mut i = 0;
    while i < areas.len() {
        let side = w.min(h).max(1e-6);
        // How long the longest in the row gets.
        let worst = |sum: f64, most: f64, least: f64| (side * side * most / (sum * sum)).max(sum * sum / (side * side * least.max(1e-9)));
        let (mut n, mut sum) = (1, areas[i]);
        while let Some(next) = areas.get(i + n) {
            if worst(sum + next, areas[i], *next) > worst(sum, areas[i], areas[i + n - 1]) {
                break;
            }
            (n, sum) = (n + 1, sum + next);
        }
        let thick = sum / side;
        let mut at = 0.0;
        for v in &areas[i..i + n] {
            let long = v / thick.max(1e-9);
            let r = if w >= h { (x, y + at, thick, long) } else { (x + at, y, long, thick) };
            out.push(rect(r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32));
            at += long;
        }
        if w >= h {
            (x, w) = (x + thick, (w - thick).max(0.0));
        } else {
            (y, h) = (y + thick, (h - thick).max(0.0));
        }
        i += n;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Folder(u32),
    /// The files that are directly in this folder.
    Files(u32),
    /// All in this folder that are too small for a tile.
    Rest(u32),
    /// What is in use, but can be found nowhere.
    Hidden,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub of: Of,
    pub bytes: u64,
    pub r: Rect,
    pub depth: u8,
    /// There are others in it, below its name.
    pub holds: bool,
}
/// Folders in folders in folders, and no further.
const DEEP: u8 = 4;
/// One with hardly more than another folder in it says nothing, so it does not count. Up to so many.
const MOST: u8 = 9;
/// The name of one that holds others, and the edge around them.
const NAME: f32 = 27.0;
const EDGE: f32 = 5.0;
/// Smaller than this nobody can hit it.
const LEAST: f64 = 110.0;

/// The tiles of all that is in `top`. `hidden`: what of the drive could not be read.
pub fn tiles(t: &Tree, top: u32, hidden: u64, a: Rect) -> Vec<Tile> {
    let mut out = vec![];
    lay(t, top, hidden, a, (0, 0), &mut out);
    out
}
fn lay(t: &Tree, at: u32, hidden: u64, a: Rect, (depth, steps): (u8, u8), out: &mut Vec<Tile>) {
    let mut all: Vec<(Of, u64)> = t.within(at).into_iter().map(|(i, b)| (Of::Folder(i), b)).collect();
    all.extend([(Of::Files(at), t.bytes(at).1), (Of::Hidden, hidden)].into_iter().filter(|v| v.1 > 0));
    all.sort_by_key(|v| std::cmp::Reverse(v.1));
    let total: u64 = all.iter().map(|v| v.1).sum();
    let least = (LEAST / (a.w as f64 * a.h as f64).max(1.0) * total as f64) as u64;
    let n = all.partition_point(|v| v.1 >= least);
    let rest: u64 = all.split_off(n).iter().map(|v| v.1).sum();
    if rest > 0 && rest >= least {
        all.push((Of::Rest(at), rest));
        all.sort_by_key(|v| std::cmp::Reverse(v.1));
    }
    let sizes: Vec<u64> = all.iter().map(|v| v.1).collect();
    for ((of, bytes), r) in all.into_iter().zip(squares(&sizes, a)) {
        let gap = if depth == 0 { 9.0f32 } else { 5.0 };
        let r = r.inset((gap / 2.0).min(r.w * 0.2), (gap / 2.0).min(r.h * 0.2));
        let within = if let Of::Folder(i) = of { t.within(i) } else { vec![] };
        let steps = steps + within.first().is_none_or(|f| f.1 < bytes / 10 * 9) as u8;
        let holds = steps < DEEP && depth + 1 < MOST && r.w > 110.0 && r.h > 74.0 && !within.is_empty();
        out.push(Tile { of, bytes, r, depth, holds });
        if let (true, Of::Folder(i)) = (holds, of) {
            lay(t, i, 0, rect(r.x + EDGE, r.y + NAME, r.w - 2.0 * EDGE, r.h - NAME - EDGE), (depth + 1, steps), out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tile_is_as_large_as_its_part() {
        let a = rect(10.0, 20.0, 600.0, 400.0);
        for sizes in [vec![6, 6, 4, 3, 2, 2, 1], vec![1], vec![1000, 1, 1], vec![u64::MAX / 8, 5, 0]] {
            let all = squares(&sizes, a);
            let total: f64 = sizes.iter().map(|s| *s as f64).sum();
            for (s, r) in sizes.iter().zip(&all) {
                assert!((r.w as f64 * r.h as f64 / (600.0 * 400.0) - *s as f64 / total).abs() < 1e-3, "{r:?} of {sizes:?}");
                assert!(r.x >= 9.9 && r.y >= 19.9 && r.right() <= 610.1 && r.bottom() <= 420.1);
            }
            for (i, a) in all.iter().enumerate() {
                assert!(all[i + 1..].iter().all(|b| a.right() <= b.x + 0.1 || b.right() <= a.x + 0.1 || a.bottom() <= b.y + 0.1 || b.bottom() <= a.y + 0.1));
            }
        }
        assert!(squares(&[6, 6, 4, 3, 2, 2, 1], a).iter().all(|r| r.w / r.h < 3.0 && r.h / r.w < 3.0));
        assert_eq!(squares(&[0, 0], a), [Rect::default(); 2]);
    }
    #[test]
    fn tiles_lie_in_the_one_they_belong_to() {
        let mut t = Tree::new("C:");
        let first = t.fill(0, ["a", "b", "tiny"].into_iter(), 50, 1);
        let deep = t.fill(first, ["c", "d"].into_iter(), 100, 1);
        t.fill(deep, [].into_iter(), 500, 1);
        t.fill(deep + 1, [].into_iter(), 300, 1);
        t.fill(first + 1, [].into_iter(), 400, 1);
        t.fill(first + 2, [].into_iter(), 1, 1);
        let all = tiles(&t, 0, 60, rect(0.0, 0.0, 800.0, 600.0));
        let find = |of| all.iter().find(|x| x.of == of).unwrap();
        let (a, c) = (find(Of::Folder(first)), find(Of::Folder(deep)));
        assert!(a.holds && a.depth == 0 && c.depth == 1 && !c.holds);
        assert!(c.r.x >= a.r.x + EDGE && c.r.y >= a.r.y + NAME && c.r.right() <= a.r.right() - EDGE && c.r.bottom() <= a.r.bottom() - EDGE);
        assert_eq!((find(Of::Files(0)).bytes, find(Of::Files(first)).bytes, find(Of::Hidden).bytes), (50, 100, 60));
        assert_eq!(tiles(&t, deep, 0, rect(0.0, 0.0, 800.0, 600.0)).len(), 1, "one with nothing but files");
        assert!(tiles(&Tree::new("C:"), 0, 0, rect(0.0, 0.0, 800.0, 600.0)).is_empty());
    }
    #[test]
    fn folders_with_only_one_in_them_do_not_count() {
        let mut t = Tree::new("C:");
        let mut at = 0;
        for name in ["users", "me", "games", "all"] {
            at = t.fill(at, [name].into_iter(), 0, 0);
        }
        for _ in 0..5 {
            let first = t.fill(at, ["x", "y"].into_iter(), 0, 0);
            t.fill(first + 1, [].into_iter(), 100, 1);
            at = first;
        }
        t.fill(at, [].into_iter(), 100, 1);
        let all = tiles(&t, 0, 0, rect(0.0, 0.0, 1900.0, 1400.0));
        assert_eq!(all.iter().map(|t| t.depth).max(), Some(6), "three of them, and four that count");
    }
    #[test]
    fn a_drive_with_very_many_folders_has_few_tiles() {
        let mut t = Tree::new("C:");
        let names: Vec<String> = (0..5000).map(|n| n.to_string()).collect();
        let first = t.fill(0, names.iter().map(|n| n.as_str()), 0, 0);
        for i in 0..5000 {
            t.fill(first + i, [].into_iter(), 10 + i as u64 / 1000, 1);
        }
        let all = tiles(&t, 0, 0, rect(0.0, 0.0, 800.0, 600.0));
        assert!(all.len() < 4500 && all.iter().any(|t| t.of == Of::Rest(0)), "{}", all.len());
    }
    #[test]
    fn the_parts_of_the_page_never_meet() {
        for (w, h) in [(1888.0, 1040.0), (1350.0, 780.0), (3440.0, 1360.0), (1080.0, 1870.0)] {
            for drives in 0..9 {
                for files in [false, true] {
                    let p = page(w, h, drives, files);
                    let all: Vec<Rect> = p.drives.iter().copied().chain([p.head, p.list, p.does]).chain(p.map).collect();
                    assert_eq!((p.drives.len(), p.map.is_none()), (drives, files));
                    for (i, a) in all.iter().enumerate() {
                        assert!(a.x >= GAP - 0.5 && a.y >= GAP && a.right() <= w - GAP + 0.6 && a.bottom() <= h - GAP + 0.6 && a.w >= 240.0 && a.h >= 50.0, "{a:?} on {w}x{h} with {drives}");
                        for b in &all[i + 1..] {
                            let apart = a.right() + GAP - 1.1 <= b.x || b.right() + GAP - 1.1 <= a.x || a.bottom() + GAP - 1.1 <= b.y || b.bottom() + GAP - 1.1 <= a.y;
                            assert!(apart, "{a:?} {b:?} on {w}x{h} with {drives}");
                        }
                    }
                }
            }
        }
    }
}
