//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, room, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// How much wider the first and the last island of a joined row are, because of the round ends.
pub const END: f32 = 4.0;
/// The room that has to be left before a row shows its curves again.
const SPARE: f32 = 40.0;
/// How far the bar is from the edge it is at.
pub fn off(st: &State) -> f32 {
    if st.cfg.bar.full() {
        0.0
    } else {
        MARGIN
    }
}
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    bar::PILL_H + if st.cfg.bar.full() { 0.0 } else { MARGIN * 2.0 - 4.0 }
}

fn gap(st: &State) -> f32 {
    if st.cfg.bar.joined() {
        0.0
    } else {
        GAP
    }
}
/// What stays free beside the row.
fn margin(st: &State) -> f32 {
    off(st) + if st.cfg.bar.joined() { END } else { 0.0 }
}
/// The one piece of glass behind a joined row, on a screen of width `w`. What stands apart from the row has its own.
pub fn plate(st: &State, w: f32, row: &[(Island, Rect)]) -> Option<Rect> {
    let first = row.first().filter(|_| st.cfg.bar.joined())?.1;
    let right = row.iter().fold(first.x, |x, (_, r)| if (r.x - x).abs() < 0.5 { r.right() } else { x });
    // Whatever is taller than the rest, the pill or a panel, grows away from the edge.
    let h = bar::height(st);
    let y = if st.cfg.bar.edge == Edge::Bottom { first.bottom() - h } else { first.y };
    let (x, w) = if st.cfg.bar.full() { (0.0, w) } else { (first.x, right - first.x) };
    Some(rect(x, y, w, h))
}
/// Give both ends of a joined row what they need for being round, or with `-1` take it back.
fn round_off(st: &State, ctx: &mut Ctx, row: &mut [(Island, Rect)], sign: f32) {
    ctx.first = None;
    let Some(all) = plate(st, ctx.w, row).filter(|_| !st.cfg.bar.full()) else { return };
    let by = END * sign;
    if let Some((_, r)) = row.iter_mut().find(|(_, r)| (r.right() - all.right()).abs() < 0.5) {
        r.w += by;
    }
    let (i, r) = &mut row[0];
    (r.x, r.w) = (r.x - by, r.w + by);
    ctx.first = Some(*i);
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let (gap, margin) = (gap(st), margin(st));
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let sizes = |ctx: Ctx| -> Vec<_> {
        let all = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, ctx, *i).0 } });
        // Keep the user's position in the order even when all favourite apps are closed.
        all.filter(|i| !matches!(i.kind, Island::Tray | Island::Gear) || i.w > 0.0).collect()
    };
    // What was too tight has to have a little more room than it needs, or a song title could make it go back and forth.
    let spare = if ctx.compact && !st.cfg.bar.compact { SPARE } else { 0.0 };
    ctx.compact = st.cfg.bar.compact;
    let mut items = sizes(*ctx);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let least = 10.0 + bar::SLOT;
        let room = ctx.w - margin * 2.0 - others - if ctx.compact { 0.0 } else { spare };
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: first the curves and further words go, on this screen only.
        if !ctx.compact {
            ctx.compact = true;
            items = sizes(*ctx);
            continue;
        }
        // Still too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - off(st) - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, gap);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, gap);
        }
        room
    });
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, margin);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - off(st) - bar::PILL_H / 2.0 } else { off(st) + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::height(st) };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::height(st),
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    let mut row: Vec<_> = placed.into_iter().map(place).collect();
    round_off(st, ctx, &mut row, 1.0);
    row
}

/// How many app buttons fit in `row` once their neighbours step aside. The pill stays.
pub fn most_apps(st: &State, ctx: &Ctx, row: &[(Island, Rect)]) -> usize {
    let mut row = row.to_vec();
    round_off(st, &mut ctx.clone(), &mut row, -1.0);
    let placed: Vec<_> = row.iter().map(|(i, r)| Placed { kind: *i, x: r.x, w: r.w }).collect();
    fit_apps(st.tasks_on(ctx.monitor).len(), bar::SLOT, 10.0 + bar::SLOT, room(&placed, Island::Apps, Island::Pill, ctx.w, gap(st), margin(st)))
}
/// Which edge of the apps stays while they grow, 0 or 1: the one towards the pill.
pub fn apps_hold(st: &State) -> f32 {
    let at = |i: Island| st.cfg.bar.order.iter().position(|o| *o == i);
    if at(Island::Apps) < at(Island::Pill) {
        1.0
    } else {
        0.0
    }
}
/// The row with all apps out, or as many as there is room for. The ones that were there stay where they are, as long as that is
/// possible. Fills in `ctx.apps`.
pub fn spread(st: &State, sh: &Shared, ctx: &mut Ctx, row: &[(Island, Rect)]) -> Vec<(Island, Rect)> {
    ctx.apps = ctx.apps.max(most_apps(st, ctx, row));
    let w = bar::size(st, sh, *ctx, Island::Apps).0;
    let mut row = row.to_vec();
    round_off(st, ctx, &mut row, -1.0);
    let mut placed: Vec<_> = row.iter().map(|(i, r)| Placed { kind: *i, x: r.x, w: r.w }).collect();
    let corner = placed.pop_if(|p| p.kind == Island::ShowDesktop && p.x + p.w > ctx.w - MARGIN - 1.0);
    placed = grow(&placed, Island::Apps, w, apps_hold(st), ctx.w, gap(st), margin(st));
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let rest = |i: Island| row.iter().find(|r| r.0 == i).map_or(Rect::default(), |r| r.1);
    let mut out: Vec<_> = placed.into_iter().map(|p| (p.kind, rect(p.x, rest(p.kind).y, p.w, rest(p.kind).h))).collect();
    round_off(st, ctx, &mut out, 1.0);
    out
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = off(st) + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - off(st) - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(off(st) + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let strip = strip(st);
    if if bottom { y > ctx.h - strip } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip } else { strip }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h, first: None, compact: false }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn devices_only_take_space_while_one_is_there_and_wanted() {
        use smooth_core::gear::{Charge, Device};
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let without = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.insert(0, Island::Gear);
        assert_eq!(islands(&st, &sh, &mut ctx, None), without);
        let level = |p| Charge { percent: Some(p), ..Default::default() };
        st.gear = vec![Device { name: "Mouse".into(), charge: level(68), ..Default::default() }];
        let w = bar::size(&st, &sh, ctx, Island::Gear).0;
        assert_eq!(w, bar::H, "a circle");
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|i| i.0 == Island::Gear));
        st.gear[0].charge = level(12);
        assert!(bar::size(&st, &sh, ctx, Island::Gear).0 > w, "now it says how much is left");
        st.cfg.gear.hidden = vec!["Mouse".into()];
        assert_eq!(islands(&st, &sh, &mut ctx, None), without);
    }

    #[test]
    fn curves_go_before_any_island_does() {
        let sh = shared();
        let order = [Island::Disk, Island::Memory, Island::Cpu, Island::Gpu, Island::Pill, Island::Apps, Island::Network, Island::Status, Island::Ai];
        let look = |w: f32, was: bool| {
            let (mut ctx, mut st) = screen(w, 1052.0);
            st.cfg.bar.order = order.to_vec();
            ctx.compact = was;
            let row = islands(&st, &sh, &mut ctx, None);
            (row.len(), ctx.compact)
        };
        let widths = || (600..2400).map(|w| w as f32);
        assert_eq!(look(2400.0, false), (order.len(), false), "room for everything");
        assert!(widths().all(|w| look(w, false).1 || look(w, false).0 == order.len()), "none is missing while there are curves");
        assert!(widths().any(|w| look(w, false) == (order.len(), true)), "without them all fit on a smaller screen");
        // It does not go back and forth at the limit.
        let limit = |was| widths().find(|w| !look(*w, was).1).unwrap();
        assert_eq!(limit(true) - limit(false), SPARE);
    }

    #[test]
    fn a_joined_row_is_one_piece_and_has_room_for_more() {
        let sh = shared();
        for w in [1684.0, 1366.0, 1080.0] {
            let (mut ctx, mut st) = screen(w, 1080.0);
            st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Gpu, Island::Pill, Island::Apps, Island::Network, Island::Status, Island::Ai];
            let apart = islands(&st, &sh, &mut ctx, None);
            assert_eq!(plate(&st, ctx.w, &apart), None);
            st.cfg.bar.form = smooth_core::config::Form::Joined;
            let row = islands(&st, &sh, &mut ctx, None);
            let p = plate(&st, ctx.w, &row).unwrap();
            assert!(row.windows(2).all(|w| w[0].1.right() == w[1].1.x), "{row:?}");
            assert!(row.iter().all(|(_, r)| (r.y, r.h) == (p.y, p.h)));
            assert_eq!((row[0].1.x, row.last().unwrap().1.right()), (p.x, p.right()));
            assert_eq!(ctx.first, Some(row[0].0));
            assert_eq!(row[0].1.w, bar::size(&st, &sh, ctx, row[0].0).0 + END);
            assert!(p.x >= MARGIN && p.right() <= w - MARGIN);
            assert!(row.len() >= apart.len());
            if row.len() == apart.len() {
                assert!(p.w < apart.last().unwrap().1.right() - apart[0].1.x);
            }
            let already = ctx.compact;
            st.cfg.bar.compact = true;
            let compact = islands(&st, &sh, &mut ctx, None);
            assert!(if already { compact == row } else { plate(&st, ctx.w, &compact).unwrap().w < p.w });
        }
    }
    #[test]
    fn any_island_can_become_a_panel_in_every_form() {
        use smooth_core::config::Form;
        let sh = shared();
        for (form, edge) in [Form::Pills, Form::Joined, Form::Full].into_iter().flat_map(|f| [(f, Edge::Bottom), (f, Edge::Top)]) {
            for w in [900.0, 1684.0] {
                let (mut ctx, mut st) = screen(w, 1052.0);
                (st.cfg.bar.form, st.cfg.bar.edge) = (form, edge);
                let rest = islands(&st, &sh, &mut ctx, None);
                for (i, was) in &rest {
                    let size = (366.0, 700.0);
                    let row = islands(&st, &sh, &mut ctx, Some((*i, size)));
                    let r = row.iter().find(|r| r.0 == *i).unwrap().1;
                    assert!(r.w >= size.0 && r.h == size.1, "{form:?} {i:?}");
                    assert!(r.x >= 0.0 && r.right() <= ctx.w && r.y >= 0.0 && r.bottom() <= ctx.h);
                    assert!(row.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01));
                    if edge == Edge::Bottom {
                        assert_eq!(r.bottom(), was.bottom());
                    } else {
                        assert_eq!(r.y, was.y);
                    }
                    let (a, b) = (plate(&st, ctx.w, &rest), plate(&st, ctx.w, &row));
                    assert_eq!(a.map(|p| (p.y, p.h)), b.map(|p| (p.y, p.h)), "the bar stays as high as it is");
                }
            }
        }
    }
    #[test]
    fn a_full_bar_lies_at_the_edge_and_keeps_the_row_in_the_middle() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1684.0, 1052.0);
            st.cfg.bar.edge = edge;
            st.cfg.bar.form = smooth_core::config::Form::Joined;
            let joined = islands(&st, &sh, &mut ctx, None);
            st.cfg.bar.form = smooth_core::config::Form::Full;
            let row = islands(&st, &sh, &mut ctx, None);
            let p = plate(&st, ctx.w, &row).unwrap();
            let y = if edge == Edge::Bottom { ctx.h - bar::PILL_H } else { 0.0 };
            assert_eq!(p, rect(0.0, y, ctx.w, bar::PILL_H));
            assert!(row.iter().all(|(_, r)| (r.y, r.h) == (p.y, p.h)));
            let kinds = |v: &[(Island, Rect)]| v.iter().map(|i| i.0).collect::<Vec<_>>();
            assert_eq!(kinds(&row), kinds(&joined), "the order is all that counts, in every form");
            assert!((row[0].1.x - (ctx.w - row.last().unwrap().1.right())).abs() <= 1.0);
            for (_, r) in &row {
                let panel = popover(&st, ctx, *r, (400.0, 500.0));
                assert!(if edge == Edge::Bottom { panel.bottom() + 10.0 <= p.y } else { panel.y >= p.bottom() + 10.0 });
            }
            // The button for the desktop has the corner itself.
            st.cfg.bar.order.push(Island::ShowDesktop);
            let last = islands(&st, &sh, &mut ctx, None).pop().unwrap();
            assert_eq!((last.0, last.1.right()), (Island::ShowDesktop, ctx.w));
        }
    }
    #[test]
    fn what_stands_in_the_corner_is_not_part_of_the_joined_row() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.form = smooth_core::config::Form::Joined;
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let after = islands(&st, &sh, &mut ctx, None);
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(plate(&st, ctx.w, &after), plate(&st, ctx.w, &before));
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn the_apps_unfold_where_they_are() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let task = |i: usize| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![i as isize + 1], pinned: false };
        st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Gpu, Island::Pill, Island::Apps, Island::Network, Island::Status, Island::Ai];
        for (n, all) in [(20, true), (26, true), (80, false)] {
            st.tasks = (0..n).map(task).collect();
            let before = islands(&st, &sh, &mut ctx, None);
            let few = ctx.apps;
            assert!(few < n && most_apps(&st, &ctx, &before) > few, "{few} of {n}, {}", most_apps(&st, &ctx, &before));
            let after = spread(&st, &sh, &mut ctx, &before);
            assert_eq!(ctx.apps == n, all, "{} of {n}", ctx.apps);
            let find = |v: &[(Island, Rect)], i| v.iter().find(|x| x.0 == i).map(|x| x.1);
            assert!(find(&after, Island::Pill).is_some());
            if n == 20 {
                assert_eq!(find(&after, Island::Pill), find(&before, Island::Pill));
                assert_eq!(find(&after, Island::Apps).unwrap().x, find(&before, Island::Apps).unwrap().x);
            }
            for w in after.windows(2) {
                assert!(w[0].1.right() + GAP <= w[1].1.x + 0.5, "{after:?}");
            }
            assert!(after.iter().all(|(_, r)| r.x >= MARGIN && r.right() <= ctx.w - MARGIN), "{after:?}");
        }
        // On the other side of the pill they grow away from it as well.
        st.tasks = (0..20).map(task).collect();
        st.cfg.bar.order.reverse();
        let before = islands(&st, &sh, &mut ctx, None);
        let after = spread(&st, &sh, &mut ctx, &before);
        let right = |v: &[(Island, Rect)]| v.iter().find(|x| x.0 == Island::Apps).unwrap().1.right();
        assert_eq!(right(&after), right(&before));
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
