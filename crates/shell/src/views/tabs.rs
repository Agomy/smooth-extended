//! The windows of an app side by side. One with several tabs is a stack: pointed at, it shows a strip for each of them, and below the
//! picture of the one that is pointed at. Nothing moves while it opens, so the room for the strips is there from the start.
use super::widgets::{abreast, picture, plays, preview, PREVIEW};
use crate::state::*;
use crate::tabs::{Do, Tile};
use crate::ui::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};
use smooth_platform::media::Player;
use smooth_platform::tabs::Tab;
use smooth_platform::wins::Win;

/// From one window to the next, and from one row to the next.
const ACROSS: f32 = 236.0;
const DOWN: f32 = 176.0;
const EDGE: f32 = 13.0;
/// From one strip to the next. The last of them takes the place of the name of the window.
const STRIP: f32 = 28.0;
/// Of more tabs than these the others are a turn of the wheel away.
const MOST: usize = 8;
/// What a picture needs at least, with the name above it.
const LEAST: f32 = 100.0;
/// How far the tabs behind look out from behind the one in front.
const PEEK: f32 = 6.0;

pub struct Cell<'a> {
    pub r: Rect,
    pub win: &'a Win,
    /// None if it has only one.
    pub tabs: &'a [Tab],
    /// So many strips have room.
    pub fits: usize,
}
impl Cell<'_> {
    /// How many tabs are above those with room. As long as nobody has turned the wheel, the one in front is among these.
    pub fn from(&self, turned: Option<usize>) -> usize {
        let front = self.tabs.iter().position(|t| t.front).unwrap_or(0);
        turned.unwrap_or((front + 1).saturating_sub(self.fits)).min(self.tabs.len() - self.fits)
    }
}
/// A window, and its tabs if it has several.
type Stack<'a> = (&'a Win, &'a [Tab]);

fn strips(tabs: &[Tab]) -> f32 {
    tabs.len().clamp(1, MOST).saturating_sub(1) as f32 * STRIP
}
fn rows<'a>(st: &'a State, ctx: Ctx, id: &str) -> Vec<(f32, Vec<Stack<'a>>)> {
    let all = st.stacks(id, ctx.monitor);
    all.chunks(abreast(st, ctx)).map(|row| (DOWN + row.iter().map(|s| strips(s.1)).fold(0.0, f32::max), row.to_vec())).collect()
}
pub fn size(st: &State, ctx: Ctx, id: &str) -> (f32, f32) {
    let rows = rows(st, ctx, id);
    let across = rows.first().map_or(1, |r| r.1.len());
    (across as f32 * ACROSS + 20.0, rows.iter().map(|r| r.0).sum::<f32>().max(DOWN) + 20.0)
}
/// Where each window is if there is so much height for all of them.
pub fn cells<'a>(st: &'a State, ctx: Ctx, id: &str, height: f32) -> Vec<Cell<'a>> {
    let rows = rows(st, ctx, id);
    let k = ((height - 20.0) / rows.iter().map(|r| r.0).sum::<f32>()).min(1.0);
    let (mut out, mut y) = (vec![], EDGE);
    for (tall, row) in rows {
        let h = (tall * k - 6.0).max(0.0);
        for (n, (win, tabs)) in row.into_iter().enumerate() {
            let fits = (((h - LEAST) / STRIP).max(0.0) as usize + 1).min(tabs.len()).min(MOST);
            // Those without strips stand on the same line as the others.
            let own = h.min(PREVIEW.1 + fits.saturating_sub(1) as f32 * STRIP);
            out.push(Cell { r: rect(EDGE + n as f32 * ACROSS, y + h - own, PREVIEW.0, own), win, tabs, fits });
        }
        y += tall * k;
    }
    out
}

pub fn draw(ui: &mut Ui, id: &str, height: f32, player: Option<&Player>) {
    let st = ui.st;
    let all = cells(st, ui.ctx, id, height);
    let alone = all.len() == 1;
    for c in &all {
        let on = c.win.hwnd == st.active;
        if c.tabs.is_empty() {
            if on {
                ui.chosen(c.r, 15.0, 0.18);
            }
            let t = Tile { win: c.win, tab: None };
            ui.spot(c.r, t.title(), 15.0, t.show()).role = Role::Radio(on);
            preview(ui, &t, c.r, true, player.filter(|_| plays(st, id, c.win)));
        } else {
            stack(ui, c, on, alone, player.filter(|_| plays(st, id, c.win)));
        }
    }
}
fn stack(ui: &mut Ui, c: &Cell, on: bool, alone: bool, player: Option<&Player>) {
    let (st, r) = (ui.st, c.r);
    let own = r.h - c.fits.saturating_sub(1) as f32 * STRIP;
    let body = rect(r.x, r.bottom() - own, r.w, own);
    let shot = rect(r.x + 8.0, body.y + 34.0, r.w - 16.0, body.h - 42.0);
    let over = st.tabs.over.filter(|o| o.0 == c.win.hwnd);
    let Some(front) = c.tabs.iter().find(|t| t.front).or(c.tabs.first()) else { return };
    if over.is_none() && !alone {
        let many = plural(c.tabs.len() as u64, "tab", "tabs");
        let behind = (c.tabs.len() - 1).min(2);
        let up = behind as f32 * PEEK;
        // The room for the strips stays empty.
        let whole = rect(r.x, (body.y - up).max(r.y), r.w, body.h + up.min(body.y - r.y));
        if on {
            ui.chosen(whole, 15.0, 0.18);
        }
        let s = ui.spot(whole, &front.title, 15.0, Act::Folder(Do::Show(c.win.hwnd, front.id)));
        s.role = Role::Radio(on);
        s.detail = many.clone();
        for i in (1..=behind).rev() {
            let d = i as f32;
            let p = rect(shot.x + d * 10.0, shot.y - d * PEEK, shot.w - d * 20.0, 30.0);
            // Only what looks out: glass would show the rest through the one in front of it.
            ui.p.clip(rect(p.x, p.y, p.w, PEEK));
            ui.plate(p, 9.0, ui.c.track);
            ui.p.unclip();
        }
        let mut h = rect(r.x + 10.0, body.y + 4.0 - up, r.w - 20.0, 28.0);
        let w = ui.p.measure(&many, 11.0, 600) + 16.0;
        let tag = h.cut_right(w).center(w, 20.0);
        ui.plate(tag, 10.0, ui.c.track);
        ui.center(&many, tag, 11.0, 600, ui.c.text);
        h.cut_right(6.0);
        ui.text(&front.title, h, 12.0, 400, ui.c.text);
        return picture(ui, &Tile { win: c.win, tab: Some(front) }, shot, player);
    }
    if on {
        ui.chosen(r, 15.0, 0.18);
    }
    let seen = over.and_then(|o| c.tabs.iter().find(|t| t.id == o.1)).unwrap_or(front);
    let from = c.from(st.tabs.from);
    let top = body.y + 5.0 - c.fits.saturating_sub(1) as f32 * STRIP;
    let more = c.tabs.len() > c.fits;
    for (i, t) in c.tabs[from..from + c.fits].iter().enumerate() {
        let tile = Tile { win: c.win, tab: Some(t) };
        let s = rect(shot.x, top + i as f32 * STRIP, shot.w - if more { 8.0 } else { 0.0 }, STRIP - 3.0);
        ui.plate(s, 8.0, ui.c.card);
        if t.id == seen.id {
            ui.chosen(s, 8.0, 0.34);
        }
        ui.spot(s, &t.title, 8.0, tile.show()).role = Role::Radio(on && t.front);
        let mut h = rect(s.x + 9.0, s.y, s.w - 11.0, s.h);
        let x = h.cut_right(24.0);
        ui.icon_button(x.center(22.0, 22.0), g::CLOSE, &format!("{} {}", tr("Close"), t.title), tile.close()).tip = None;
        ui.text(&t.title, h, 12.0, if t.front { 600 } else { 400 }, ui.c.text);
    }
    if more {
        let all = c.fits as f32 * STRIP - 3.0;
        let (n, bar) = (c.tabs.len() as f32, rect(shot.right() - 4.0, top, 4.0, all));
        ui.p.fill(bar, 2.0, ui.c.track);
        ui.p.fill(rect(bar.x, bar.y + all * from as f32 / n, bar.w, all * c.fits as f32 / n), 2.0, ui.c.dim);
    }
    if shot.h > 0.0 {
        let tile = Tile { win: c.win, tab: Some(seen) };
        ui.spot(shot, &seen.title, 9.0, tile.show()).role = Role::Radio(on && seen.front);
        picture(ui, &tile, shot, player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(counts: &[usize]) -> State {
        let mut st = crate::ui::tests::state();
        for (n, tabs) in counts.iter().enumerate() {
            let h = n as isize + 1;
            st.owner.insert(h, "e".into());
            st.wins.push(Win { hwnd: h, title: format!("Window {h}"), aumid: String::new(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            if *tabs > 1 {
                let tab = |i| Tab { id: h * 100 + i as isize, title: format!("Folder {i}"), front: i == 1 };
                st.tabs.of.insert(h, (0..*tabs).map(tab).collect());
            }
        }
        st
    }
    const CTX: Ctx = Ctx { w: 1920.0, h: 1080.0, monitor: 1, apps: 1 };
    fn acts(st: &State, height: Option<f32>) -> Vec<Spot> {
        let (w, h) = size(st, CTX, "e");
        let h = height.unwrap_or(h);
        crate::ui::tests::Easel::new().draw(st, CTX, (w, h), |ui| draw(ui, "e", h, None)).spots
    }

    #[test]
    fn each_window_has_one_place_however_many_tabs_it_has() {
        let st = with(&[3, 1, 1]);
        assert_eq!(size(&st, CTX, "e"), (3.0 * ACROSS + 20.0, DOWN + 2.0 * STRIP + 20.0));
        let all = cells(&st, CTX, "e", size(&st, CTX, "e").1);
        assert_eq!(all.iter().map(|c| (c.tabs.len(), c.fits)).collect::<Vec<_>>(), [(3, 3), (0, 0), (0, 0)]);
        assert!(all.iter().all(|c| c.r.bottom() == all[0].r.bottom()), "all stand on one line");
        assert_eq!(size(&with(&[1, 1]), CTX, "e"), (2.0 * ACROSS + 20.0, DOWN + 20.0), "without tabs all is as it was");
        assert_eq!(size(&with(&[20]), CTX, "e").1, DOWN + 7.0 * STRIP + 20.0);
    }
    #[test]
    fn on_a_low_screen_the_picture_keeps_its_room() {
        let st = with(&[8]);
        for height in [60.0, 150.0, 200.0, 300.0] {
            let c = &cells(&st, CTX, "e", height)[0];
            assert!(c.fits >= 1 && c.r.y >= EDGE - 0.01 && c.r.bottom() <= height, "{height}: {:?}", c.r);
            acts(&st, Some(height));
        }
    }
    #[test]
    fn a_stack_opens_where_somebody_points() {
        let mut st = with(&[3, 2]);
        let closed = acts(&st, None);
        assert!(matches!(&closed[..], [a, b] if matches!(a.act, Act::Folder(Do::Show(1, 101))) && matches!(b.act, Act::Folder(Do::Show(2, 201)))));
        st.tabs.over = Some((1, 102));
        let open = acts(&st, None);
        // Three strips that can be closed, the picture, and the other window as before.
        assert_eq!(open.len(), 3 * 2 + 1 + 1);
        assert!(matches!(open[6].act, Act::Folder(Do::Show(1, 102))), "the picture is the one that is pointed at");
        let cell = cells(&st, CTX, "e", size(&st, CTX, "e").1)[0].r;
        assert!(open[..7].iter().all(|s| s.r.y >= cell.y && s.r.bottom() <= cell.bottom()));
        assert_eq!(closed[0].r.bottom(), cell.bottom());
        // The only window has nothing beside it to choose from.
        assert_eq!(acts(&with(&[3]), None).len(), 3 * 2 + 1);
    }
    #[test]
    fn the_wheel_leads_to_the_tabs_without_room() {
        let mut st = with(&[12]);
        assert_eq!(acts(&st, None)[0].label, "Folder 0");
        st.tabs.of.get_mut(&1).unwrap().iter_mut().enumerate().for_each(|(i, t)| t.front = i == 9);
        assert_eq!(acts(&st, None)[14].label, "Folder 9", "the one in front can be seen");
        st.tabs.from = Some(99);
        let all = acts(&st, None);
        assert_eq!(all.len(), MOST * 2 + 1);
        assert_eq!(all[14].label, "Folder 11");
    }
}
