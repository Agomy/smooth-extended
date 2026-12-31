//! What takes up the space on the drives, on a whole screen: the drives, the folders of one of them as a list and as tiles, its largest
//! files, and what can be done with what is chosen.
use super::bar::*;
use crate::space::{Do, Pick, Scan, Sort, Tab, Throwing, COLORS};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Light, Way};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::Glass;
use smooth_core::date::Date;
use smooth_core::i18n::{plural, tr};
use smooth_core::space::{Kind as Sort2, Tree};
use smooth_core::tiles::{self, Of, Tile};
use smooth_core::{rect, Rect};
use smooth_platform::stats::Disk;
use smooth_platform::trash::Refused;
use smooth_platform::util::to_local;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Drive(char),
    /// What is on show, how old it is, and the way out.
    Head,
    /// The folders, or the largest files.
    List,
    Map,
    /// What can be done with what is chosen.
    Does,
}
/// How round the drives and the pills are.
pub const ROUND: f32 = 38.0;
const ROW: f32 = 37.0;
/// A step into a folder.
const STEP: f32 = 18.0;
/// The buttons of the pill at the bottom.
const KEY: f32 = 38.0;
/// So much wider is one than its words.
const WORDS: f32 = 56.0;

/// The way in, at the right end of the line with the name of a drive. Returns how much of it is taken.
pub fn button(ui: &mut Ui, line: Rect, d: &Disk) -> f32 {
    let name = tr("What takes up the space?");
    let act = Act::Space(Do::Open(Some(d.letter)));
    let w = ui.p.measure(name, 12.0, 600) + 24.0;
    if line.w < w + 330.0 {
        ui.icon_button(rect(line.right() - 24.0, line.cy() - 14.0, 28.0, 28.0), g::PIE, name, act);
        return 30.0;
    }
    let r = rect(line.right() - w, line.cy() - 12.0, w, 24.0);
    ui.plate(r, 12.0, ui.c.track);
    ui.center(name, r, 12.0, 600, ui.c.text);
    ui.spot(r, name, 12.0, act);
    w + 10.0
}

/// All parts of the page, and where they are.
pub fn arrange(st: &State, sh: &Shared, ctx: Ctx) -> Vec<(What, Rect)> {
    let sp = &st.space;
    let p = tiles::page(ctx.w, ctx.h, sp.drives.len(), sp.tab == Tab::Files);
    let mut all: Vec<(Part, Rect)> = sp.drives.iter().map(|d| Part::Drive(d.letter)).zip(p.drives).collect();
    all.extend([(Part::Head, p.head), (Part::List, p.list)]);
    all.extend(p.map.map(|r| (Part::Map, r)));
    if let Some(n) = note(st) {
        let w = n.width(sh, true);
        let w = if w > p.does.w { n.width(sh, false) } else { w }.min(p.does.w).ceil();
        all.push((Part::Does, rect((p.does.cx() - w / 2.0).round(), p.does.y, w, p.does.h)));
    }
    all.into_iter().map(|(p, r)| (What::Space(p), r)).collect()
}

/// Another folder on the map comes out of the one before.
pub fn key(st: &State, p: Part) -> (String, String) {
    let letter = st.space.scan.as_ref().map(|s| s.search.letter);
    match p {
        Part::List => (format!("space{:?}", st.space.tab), format!("{letter:?}{:?}{}", st.space.kind, st.space.age)),
        // Not the number of the folder: a newer result has others.
        Part::Map => ("map".into(), st.space.scan.as_ref().map_or(String::new(), |s| format!("{letter:?}{:?}", s.search.tree().names(s.top)))),
        p => (format!("{p:?}"), String::new()),
    }
}

/// Large numbers are read in groups of three.
fn grouped(s: &str) -> String {
    let all: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, c) in all.iter().enumerate() {
        let rest = all[i..].iter().take_while(|c| c.is_numeric()).count();
        if i > 0 && all[i - 1].is_numeric() && rest > 0 && rest % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(*c);
    }
    out
}
fn files(n: u64) -> String {
    grouped(&plural(n, "file", "files"))
}
/// The time of today, or the day as well. In seconds of local time.
fn moment(st: &State, at: i64) -> String {
    let (day, clock) = (Date::from_days(at.div_euclid(86400)), st.clock(at.rem_euclid(86400) / 60));
    if day == st.today() {
        clock
    } else {
        format!("{} {clock}", st.short_date(day))
    }
}
fn day(st: &State, written: i64) -> String {
    st.short_date(Date::from_days(to_local(written).div_euclid(86400)))
}
/// No light and no colour that runs: where nothing shines through the glass, and while power is short.
fn plain(st: &State) -> bool {
    st.contrast.is_some() || !st.look.transparency || st.cfg.look.glass == Glass::Solid || st.saving()
}
/// The colour of one of the largest folders, or of a kind of file. All others are grey.
fn color(c: &Palette, group: Option<usize>) -> Color {
    if c.edge.is_some() {
        return c.accent;
    }
    let all = if c.dark { [0x5b9dff, 0xffb03a, 0x2fd39a, 0xa897ff] } else { [0x2f6fe0, 0xd98200, 0x14966a, 0x7a5fe8] };
    rgb(group.and_then(|g| all.get(g).copied()).unwrap_or(if c.dark { 0xa9adbb } else { 0x747b90 }))
}
/// A bar that glows.
fn beam(ui: &Ui, r: Rect, share: f32, col: Color, plain: bool) {
    let q = r.h / 2.0;
    ui.p.fill(r, q, ui.c.track);
    let f = rect(r.x, r.y, (r.w * share.clamp(0.0, 1.0)).max(r.h), r.h);
    if plain {
        return ui.p.fill(f, q, col);
    }
    for (d, a) in [(5.0, 0.07), (3.0, 0.11), (1.5, 0.16)] {
        ui.p.fill(f.inset(-d, -d), q + d, col.alpha(a));
    }
    let light = if ui.c.dark { col.mix(Color::WHITE, 0.45) } else { col };
    ui.p.fill_gradient(f, q, &[(0.0, col.alpha(0.6)), (0.75, col), (1.0, light)], true);
}
/// A frame for what is chosen, with its light around it.
fn halo(ui: &Ui, r: Rect, q: f32, col: Color, plain: bool) {
    if ui.c.edge.is_some() {
        return ui.p.stroke(r, q, 2.0, ui.c.accent);
    }
    if !plain {
        for (d, a) in [(7.0, 0.05), (5.0, 0.08), (3.0, 0.13), (1.5, 0.2)] {
            ui.p.stroke(r.inset(-d, -d), q + d, 2.0, col.alpha(a));
        }
    }
    ui.p.stroke(r, q, 1.6, if ui.c.dark { col.mix(Color::WHITE, 0.6) } else { col });
}

pub fn draw(ui: &mut Ui, p: Part) {
    match p {
        Part::Drive(letter) => drive(ui, letter),
        Part::Head => head(ui),
        Part::List => list(ui),
        Part::Map => map(ui),
        Part::Does => does(ui),
    }
}
pub fn body(ui: &mut Ui, p: Part) {
    match (p, ui.st.space.tab) {
        (Part::List, Tab::Folders) => folders(ui),
        (Part::List, Tab::Files) => largest(ui),
        (Part::Map, _) => patches(ui),
        _ => {}
    }
}

fn drive(ui: &mut Ui, letter: char) {
    let (st, c) = (ui.st, ui.c);
    let Some(d) = st.space.drives.iter().find(|d| d.letter == letter) else { return };
    let v = part(d.total - d.free, d.total);
    let on = st.space.scan.as_ref().is_some_and(|s| s.search.letter == letter);
    let all = ui.p.area();
    let col = load_ink(&c, v, c.good);
    if on {
        if c.edge.is_some() {
            ui.p.stroke(all.inset(3.0, 3.0), ROUND - 3.0, 2.0, c.accent);
        } else {
            ui.out.glow = Some(Light::Fill(v, col, if st.rtl { Way::Left } else { Way::Right }));
        }
    }
    let taken = tr("{} taken").replace("{}", &format!("{} / {}", bytes(d.total - d.free), bytes(d.total)));
    let s = ui.spot(all, &d.name(), ROUND, Act::Space(Do::Look(letter)));
    (s.role, s.detail) = (Role::Radio(on), taken.clone());
    let mut a = all.inset(24.0, 0.0);
    let r = a.cut_left(48.0);
    if !plain(st) {
        for (w, o) in [(11.0, 0.07), (8.0, 0.12)] {
            ui.p.ring(r.cx(), r.cy(), 20.0, w, v, col.alpha(o), col.alpha(0.0));
        }
    }
    ui.p.ring(r.cx(), r.cy(), 20.0, 4.5, v, col, c.track);
    ui.center(&percent(v), r, 11.5, 700, c.text);
    a.cut_left(16.0);
    let mut a = a.center(a.w, 40.0);
    let free = tr("{} free");
    let (size, word) = (bytes(d.free), free.replace("{}", "").trim().to_string());
    if a.w > 270.0 {
        let mut e = a.cut_right(ui.p.measure(&size, 17.0, 600).max(ui.p.measure(&word, 12.5, 400)) + 2.0);
        ui.right(&size, e.cut_top(22.0), 17.0, 600, c.text);
        ui.right(&word, e, 12.5, 400, c.dim);
        a.cut_right(12.0);
    }
    ui.text(&d.name(), a.cut_top(21.0), 14.0, 600, c.text);
    let short = free.replace("{}", &size);
    ui.text(if ui.p.measure(&taken, 12.5, 400) <= a.w { &taken } else { &short }, a, 12.5, 400, c.dim);
}

fn head(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let sp = &st.space;
    let mut a = ui.p.area().inset(24.0, 0.0);
    let line = a.h;
    let mut key = |ui: &mut Ui, glyph, name: &str, does| {
        ui.icon_button(a.cut_right(32.0).center(32.0, 32.0), glyph, name, Act::Space(does));
    };
    key(ui, g::CLOSE, tr("Close"), Do::Close);
    let mut says = String::new();
    if let Some(s) = &sp.scan {
        let used = sp.drives.iter().find(|d| d.letter == s.search.letter).map_or(0, |d| d.total - d.free);
        let going = s.next.as_ref().map_or((s.at.is_none()).then_some((&s.search, s.found)), |n| Some((&n.0, n.1)));
        match (going, s.at) {
            (Some((search, found)), at) => {
                // Without anything to fall back to, closing does the same.
                if at.is_some() {
                    key(ui, g::STOP, tr("Cancel"), Do::Cancel);
                }
                let v = part(found, used).min(1.0);
                says = if search.paused() { tr("Paused during a game").into() } else { format!("{} {}", tr("Refreshing…"), percent(v)) };
                if c.edge.is_none() {
                    ui.out.glow = Some(Light::Fill(v, c.accent, if st.rtl { Way::Left } else { Way::Right }));
                }
            }
            (None, Some(at)) => {
                key(ui, g::REFRESH, tr("Search again"), Do::Again);
                says = tr("As of {}").replace("{}", &moment(st, at));
            }
            _ => {}
        }
    }
    let tabs = [(tr("Folders"), Tab::Folders), (tr("Largest files"), Tab::Files)].map(|(n, t)| (n.to_string(), sp.tab == t, Act::Space(Do::Tab(t))));
    let w = tabs.iter().map(|t| ui.p.measure(&t.0, 12.5, 600) + 30.0).sum::<f32>() + 9.0;
    let r = a.cut_left(w.min(a.w)).center(w.min(a.w), 36.0);
    a.cut_left(12.0);
    a.cut_right(6.0);
    if a.w > 40.0 {
        ui.right(&says, rect(a.x, 0.0, a.w, line), 12.5, 400, c.dim);
    }
    ui.segments(r, &tabs);
}

/// Where the columns of the folders end, from the right: number of files, share, size, and how wide the bar is.
fn columns(w: f32) -> (f32, f32, f32, f32) {
    if w > 640.0 {
        (78.0, 58.0, 78.0, w * 0.2)
    } else if w > 460.0 {
        (0.0, 54.0, 76.0, w * 0.18)
    } else {
        (0.0, 50.0, 74.0, 0.0)
    }
}

fn list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let sp = &st.space;
    let mut a = ui.p.area().inset(14.0, 14.0);
    if sp.tab == Tab::Files {
        choose(ui, &mut a);
    }
    let mut t = a.cut_top(26.0).inset(12.0, 0.0);
    let small = |ui: &Ui, s: &str, r: Rect, right: bool| if right { ui.right(s, r, 11.5, 400, c.dim) } else { ui.text(s, r, 11.5, 400, c.dim) };
    let rows = if sp.tab == Tab::Files {
        let w = Wide::of(t.w);
        small(ui, tr("Changed"), t.cut_right(w.day), true);
        if w.kind > 0.0 {
            small(ui, tr("Kind"), t.cut_right(w.kind), false);
        }
        small(ui, tr("Size"), t.cut_right(w.size).offset(-22.0, 0.0), true);
        t.cut_right(w.bar);
        if w.place > 0.0 {
            small(ui, tr("Folder"), t.cut_right(w.place), false);
        }
        t.cut_left(30.0);
        sp.scan.as_ref().map_or(0, |s| s.largest.len())
    } else {
        let (files, share, size, bar) = columns(t.w);
        if files > 0.0 {
            small(ui, tr("Files"), t.cut_right(files), true);
        }
        small(ui, tr("Share"), t.cut_right(share), true);
        small(ui, tr("Size"), t.cut_right(size), true);
        t.cut_right(bar);
        sp.scan.as_ref().map_or(0, |s| s.rows.len())
    };
    small(ui, tr("Name"), t, false);
    if rows == 0 {
        let going = sp.scan.as_ref().is_some_and(|s| s.at.is_none());
        ui.center(if going { tr("Refreshing…") } else { tr("Nothing found") }, a.center(a.w, 30.0), 13.0, 400, c.dim);
    }
    ui.out.body = Some((a, rows as f32 * ROW));
}
/// What of the largest files is wanted.
fn choose(ui: &mut Ui, a: &mut Rect) {
    let sp = &ui.st.space;
    let kinds: Vec<_> = std::iter::once(None).chain(Sort2::ALL.map(Some)).map(|k| (k.map_or(tr("All"), of_kind).to_string(), sp.kind == k, Act::Space(Do::Kind(k)))).collect();
    let ages: Vec<_> =
        [tr("Any age"), tr("Over six months"), tr("Over a year"), tr("Over three years")].iter().enumerate().map(|(i, n)| (n.to_string(), sp.age == i, Act::Space(Do::Age(i)))).collect();
    let need = |ui: &Ui, all: &[(String, bool, Act)]| all.iter().map(|k| ui.p.measure(&k.0, 12.5, 600) + 27.0).sum::<f32>() + 3.0;
    let (k, g2) = (need(ui, &kinds), need(ui, &ages));
    let mut line = a.cut_top(36.0);
    let one = line.w >= k + g2 + 24.0 + 240.0;
    let field = if one { line.cut_left((line.w - k - g2 - 24.0).min(380.0)) } else { line };
    ui.field(field, Field::Files, tr("Search files and folders"), Some(g::SEARCH), 13.0);
    if !one {
        a.cut_top(8.0);
        line = a.cut_top(36.0);
        if line.w < k + g2 + 12.0 {
            ui.segments(rect(line.x, line.y, k.min(line.w), line.h), &kinds);
            a.cut_top(8.0);
            line = a.cut_top(36.0);
            ui.segments(rect(line.x, line.y, g2.min(line.w), line.h), &ages);
            a.cut_top(6.0);
            return;
        }
    } else {
        line.cut_left(12.0);
    }
    ui.segments(line.cut_left(k), &kinds);
    ui.segments(line.cut_right(g2), &ages);
    a.cut_top(6.0);
}
fn of_kind(k: Sort2) -> &'static str {
    match k {
        Sort2::Video => tr("Videos"),
        Sort2::Game => tr("Games"),
        Sort2::Archive => tr("Archives"),
        Sort2::Image => tr("Disk images"),
        Sort2::Other => tr("Others"),
    }
}
/// How wide the columns of the files are.
struct Wide {
    day: f32,
    kind: f32,
    size: f32,
    bar: f32,
    place: f32,
}
impl Wide {
    fn of(w: f32) -> Wide {
        let far = w > 900.0;
        Wide { day: 88.0, kind: if far { 130.0 } else { 0.0 }, size: 100.0, bar: if w > 620.0 { w * 0.19 } else { 0.0 }, place: if far { w * 0.3 } else { 0.0 } }
    }
}

/// A line that can be chosen, and whether it is.
fn choice(ui: &mut Ui, r: Rect, p: &Pick, name: &str, detail: &str, col: Color, plain: bool) -> bool {
    let (st, c) = (ui.st, ui.c);
    let s = st.space.scan.as_ref();
    let on = s.is_some_and(|s| s.pick.as_ref() == Some(p));
    if on {
        if s.is_some_and(|s| s.follow) {
            ui.out.centre = Some(r);
        }
        if ui.p.sees(r) {
            if c.edge.is_none() {
                ui.p.fill_gradient(r, 11.0, &[(0.0, col.alpha(0.34)), (1.0, col.alpha(0.14))], true);
                if !plain {
                    ui.p.fill_light(r, 11.0, (r.cx(), r.bottom()), (r.w * 0.6, r.h * 1.1), col.alpha(0.22), col.alpha(0.0));
                }
            }
            halo(ui, r, 11.0, col, plain);
        }
    }
    let s = ui.spot(r, name, 11.0, Act::Space(Do::Pick(p.clone(), false)));
    (s.role, s.detail) = (Role::Radio(on), detail.into());
    on
}
fn folders(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = &st.space.scan else { return };
    let (plain, all) = (plain(st), ui.p.area());
    for (n, row) in s.rows.iter().enumerate() {
        let r = rect(all.x, n as f32 * ROW, all.w, ROW).inset(3.0, 1.0);
        let col = color(&c, row.group);
        let name = match &row.sort {
            Sort::One(Pick::Files(_)) => tr("Files in this folder"),
            Sort::Hidden => tr("Not readable"),
            Sort::Smaller => tr("Smaller ones"),
            _ => &row.name,
        };
        let size = bytes(row.bytes);
        if let Sort::One(p) = &row.sort {
            choice(ui, r, p, name, &size, col, plain);
        }
        let mut q = r.inset(9.0, 0.0);
        // Very deep ones would have no room for a name.
        q.cut_left((row.depth as f32 * STEP).min(q.w * 0.25));
        let arrow = q.cut_left(20.0);
        if let (Some(open), Sort::One(p)) = (row.open, &row.sort) {
            let to = arrow.center(26.0, 26.0);
            ui.p.icon(if open { g::DOWN } else { g::RIGHT }, arrow, 10.0, c.dim);
            let s = ui.spot(to, name, 13.0, Act::Space(Do::Fold(p.clone())));
            s.role = Role::Toggle(open);
        }
        if !ui.p.sees(r.inset(-8.0, -8.0)) {
            continue;
        }
        let icon = q.cut_left(22.0).center(20.0, 20.0);
        match row.sort {
            Sort::One(Pick::Folder(_)) | Sort::Smaller => ui.picture(&IconRef::File(folder()), icon),
            Sort::Hidden => ui.p.icon(g::LOCK, icon, 15.0, c.dim),
            _ => ui.p.icon(g::FILE, icon, 15.0, c.dim),
        }
        q.cut_left(9.0);
        let (files, share, wide, bar) = columns(all.w - 24.0);
        if files > 0.0 {
            let r = q.cut_right(files);
            if let Some(n) = row.files {
                ui.right(&grouped(&n.to_string()), r, 12.5, 400, c.dim);
            }
        }
        let says = if row.share < 0.01 { format!("<{}", percent(0.01)) } else { percent(row.share) };
        ui.right(&says, q.cut_right(share), 12.5, 400, c.dim);
        ui.right(&size, q.cut_right(wide), 13.0, 600, c.text);
        if bar > 0.0 {
            let b = q.cut_right(bar);
            beam(ui, rect(b.x + 8.0, b.cy() - 2.5, b.w - 12.0, 5.0), row.share, col, plain);
            q.cut_right(6.0);
        } else {
            q.cut_right(6.0);
            beam(ui, rect(q.x, r.bottom() - 6.0, q.w, 3.0), row.share, col, plain);
        }
        ui.text(name, q, 13.0, 400, c.text);
    }
}
fn largest(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = &st.space.scan else { return };
    let (plain, all) = (plain(st), ui.p.area());
    for (n, row) in s.largest.iter().enumerate() {
        let Sort::One(p @ Pick::File(f)) = &row.sort else { continue };
        let r = rect(all.x, n as f32 * ROW, all.w, ROW).inset(3.0, 1.0);
        let col = color(&c, row.group);
        let size = bytes(row.bytes);
        choice(ui, r, p, &row.name, &size, col, plain);
        if !ui.p.sees(r.inset(-8.0, -8.0)) {
            continue;
        }
        let mut q = r.inset(9.0, 0.0);
        let w = Wide::of(q.w);
        ui.right(&day(st, f.written), q.cut_right(w.day), 12.5, 400, c.dim);
        if w.kind > 0.0 {
            let mut k = q.cut_right(w.kind);
            ui.p.circle(k.x + 4.0, k.cy(), 3.5, col);
            k.cut_left(14.0);
            ui.text(of_kind(row.group.map_or(Sort2::Other, |g| Sort2::ALL[g])), k, 12.5, 400, c.text);
        }
        ui.right(&size, q.cut_right(w.size).offset(-22.0, 0.0), 13.0, 600, c.text);
        if w.bar > 0.0 {
            let b = q.cut_right(w.bar);
            beam(ui, rect(b.x, b.cy() - 2.5, b.w, 5.0), row.share, col, plain);
        }
        if w.place > 0.0 {
            let mut k = q.cut_right(w.place);
            k.cut_right(14.0);
            ui.text(&row.place, k, 12.5, 400, c.dim);
        }
        ui.p.icon(g::FILE, q.cut_left(20.0), 15.0, c.dim);
        q.cut_left(10.0);
        q.cut_right(14.0);
        ui.text(&row.name, q, 13.0, 400, c.text);
    }
}

fn hidden(s: &Scan) -> u64 {
    if s.top == 0 {
        s.hidden
    } else {
        0
    }
}
/// The tile this folder has, or the smallest one it is in.
fn tile_of<'a>(t: &Tree, all: &'a [Tile], at: u32, own: bool) -> Option<&'a Tile> {
    let fits = |x: &&Tile| match x.of {
        Of::Folder(i) => t.below(at, i),
        Of::Files(i) => own && i == at,
        _ => false,
    };
    all.iter().filter(fits).max_by_key(|x| (x.depth, matches!(x.of, Of::Files(_))))
}
fn map(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = &st.space.scan else { return };
    let mut a = ui.p.area().inset(14.0, 14.0);
    let mut t = a.cut_top(28.0).inset(6.0, 0.0);
    // From the drive down. If it is too long the middle goes: its end says the most.
    let drive = st.space.drives.iter().find(|d| d.letter == s.search.letter).map_or(String::new(), |d| d.name());
    let name = |i: usize| if i == 0 { drive.as_str() } else { s.way[i].1.as_str() };
    let last = s.way.len().saturating_sub(1);
    let sh = ui.p.shared();
    let wide = |i: usize| sh.measure(name(i), 13.5, if i == last { 600 } else { 400 }, None).0 + 10.0;
    let gap = 16.0;
    let mut from = 1;
    while from < last && wide(0) + (from..=last).map(|i| wide(i) + gap).sum::<f32>() + if from > 1 { 30.0 } else { 0.0 } > t.w {
        from += 1;
    }
    for i in (0..s.way.len()).filter(|i| *i == 0 || *i >= from) {
        if i > 0 {
            if i == from && from > 1 {
                ui.text("…", t.cut_left(14.0), 13.5, 400, c.dim);
            }
            ui.p.icon(g::RIGHT, t.cut_left(gap), 9.0, c.dim);
        }
        let r = t.cut_left(wide(i).min(t.w));
        ui.text(name(i), rect(r.x + 5.0, r.y, (r.w - 8.0).max(0.0), r.h), 13.5, if i == last { 600 } else { 400 }, if i == last { c.text } else { c.dim });
        ui.spot(r, name(i), 9.0, Act::Space(Do::Into(s.way[i].0)));
    }
    a.cut_top(6.0);
    let tree = s.search.tree();
    // The new picture grows out of the tile it was, or the old one shrinks to the tile it is now.
    if let Some(came) = s.came {
        let area = rect(0.0, 0.0, a.w, a.h);
        let within = tree.below(s.top, came);
        let (big, small) = if within { (came, s.top) } else { (s.top, came) };
        let all = tiles::tiles(&tree, big, if big == 0 { s.hidden } else { 0 }, area);
        if let Some(r) = tile_of(&tree, &all, small, false).map(|t| t.r) {
            let k = (r.w * r.h / (a.w * a.h)).sqrt().clamp(0.1, 0.9);
            let still = |at: f32, c: f32| (at - k * c) / (1.0 - k);
            ui.out.zoom = Some((still(r.cx(), area.cx()), still(r.cy(), area.cy()), if within { k } else { 1.0 / k }));
        }
    }
    ui.out.body = Some((a, a.h));
}
fn patches(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = &st.space.scan else { return };
    let (plain, tree) = (plain(st), s.search.tree());
    let all = tiles::tiles(&tree, s.top, hidden(s), ui.p.area());
    let on = s.pick.as_ref().filter(|p| **p != Pick::Folder(s.top)).and_then(|p| tile_of(&tree, &all, p.at(), !matches!(p, Pick::Folder(_))));
    // Everything in what is chosen is brighter.
    let chosen = |x: &Tile| match (&s.pick, x.of) {
        (Some(Pick::Folder(p)), Of::Folder(i) | Of::Files(i) | Of::Rest(i)) => tree.below(i, *p),
        _ => on.is_some_and(|o| std::ptr::eq(o, x)),
    };
    for x in &all {
        let (name, group, pick) = match x.of {
            Of::Folder(i) => (tree.title(i).to_string(), s.group(&tree, i), Some(Pick::Folder(i))),
            Of::Files(i) => (tr("Files in this folder").into(), s.group(&tree, i), Some(Pick::Files(i))),
            Of::Rest(i) => (tr("Smaller ones").into(), s.group(&tree, i), None),
            Of::Hidden => (tr("Not readable").into(), None, None),
        };
        // Within one of them, those at the top have the colour of the whole.
        let col = color(&c, group);
        let bright = chosen(x);
        let q = (if x.depth == 0 { 13.0 } else { 9.0f32 }).min(x.r.w / 3.0).min(x.r.h / 3.0);
        patch(ui, x, q, col, bright, plain);
        let size = bytes(x.bytes);
        if let Some(p) = pick {
            let s = ui.spot(x.r, &name, q, Act::Space(Do::Pick(p, true)));
            s.detail = size.clone();
        }
        if x.r.w < 58.0 || x.r.h < 24.0 || !ui.p.sees(x.r) {
            continue;
        }
        let mut t = x.r.inset(8.0, 5.0);
        if x.holds {
            let line = t.cut_top(17.0);
            let w = ui.p.measure(&name, 12.0, 600);
            ui.text(&name, line, 12.0, 600, c.text);
            if w + 50.0 < line.w {
                ui.text(&size, rect(line.x + w + 6.0, line.y, line.w - w - 6.0, line.h), 12.0, 400, c.dim);
            }
        } else {
            ui.text(&name, t.cut_top(16.0), 12.0, 600, c.text);
            if t.h >= 15.0 && ui.p.measure(&size, 11.5, 400) <= t.w {
                ui.text(&size, t.cut_top(16.0), 11.5, 400, c.dim);
            }
        }
    }
    if let Some(x) = on {
        halo(ui, x.r, if x.depth == 0 { 13.0 } else { 9.0 }, color(&c, tile_group(s, &tree, x)), plain);
    }
}
fn tile_group(s: &Scan, t: &Tree, x: &Tile) -> Option<usize> {
    match x.of {
        Of::Folder(i) | Of::Files(i) | Of::Rest(i) => s.group(t, i),
        Of::Hidden => None,
    }
}
/// A tile of coloured glass, lit from below.
fn patch(ui: &Ui, x: &Tile, q: f32, col: Color, bright: bool, plain: bool) {
    let (r, more) = (x.r, if bright { 1.0 } else { 0.0 });
    if ui.c.edge.is_some() {
        ui.p.stroke(r, q, 1.0, ui.c.line);
        return;
    }
    if x.holds {
        ui.p.fill(r, q, col.alpha(0.07 + 0.09 * more));
        ui.p.stroke(r, q, 1.0, col.alpha(0.32 + 0.3 * more));
        return;
    }
    if plain {
        ui.p.fill(r, q, col.alpha(0.26 + 0.2 * more));
        ui.p.stroke(r, q, 1.0, col.alpha(0.55));
        return;
    }
    ui.p.fill_gradient(r, q, &[(0.0, col.alpha(0.17 + 0.17 * more)), (1.0, col.alpha(0.24 + 0.2 * more))], false);
    ui.p.fill_light(r, q, (r.cx(), r.bottom() + r.h * 0.06), (r.w * 0.8, (r.h * 0.75).max(26.0)), col.alpha(0.48 + 0.26 * more), col.alpha(0.0));
    ui.p.stroke(r, q, 1.0, col.alpha(0.42 + 0.35 * more));
    // Light falls on its upper edge.
    if r.w > 2.0 * q + 4.0 {
        let shine = Color::WHITE.alpha(if ui.c.dark { 0.22 } else { 0.55 });
        let none = shine.alpha(0.0);
        ui.p.fill_gradient(rect(r.x + q, r.y, r.w - 2.0 * q, 1.0), 0.0, &[(0.0, none), (0.5, shine), (1.0, none)], true);
    }
}

/// What the pill at the bottom says, and its buttons.
struct Note {
    sign: Result<Color, (char, Color)>,
    name: String,
    more: String,
    keys: Vec<(char, String, Act, bool)>,
}
impl Note {
    /// `words`: whether the buttons say what they do.
    fn width(&self, sh: &Shared, words: bool) -> f32 {
        let w = |s: &str, size, weight| sh.measure(s, size, weight, None).0.ceil();
        let keys: f32 = self.keys.iter().map(|k| if words { w(&k.1, 13.0, 600) + WORDS } else { KEY } + 8.0).sum();
        22.0 + 26.0 + w(&self.name, 13.5, 600).min(MOST) + if self.more.is_empty() { 0.0 } else { 9.0 + w(&self.more, 13.0, 400) } + 28.0 + keys + 2.0
    }
}
/// The longest name.
const MOST: f32 = 340.0;
fn note(st: &State) -> Option<Note> {
    let c = st.pal;
    let sp = &st.space;
    let does = |g, name: &str, does| (g, name.to_string(), Act::Space(does), false);
    let ok = does(g::CHECK, tr("Close"), Do::Keep);
    let ask = |name: &str| tr("Move {} to the Recycle Bin?").replace("{}", name);
    Some(match &sp.throwing {
        Some(Throwing::Busy(name)) => Note { sign: Err((g::DELETE, c.dim)), name: name.clone(), more: tr("On its way to the Recycle Bin…").into(), keys: vec![] },
        Some(Throwing::Gone(_)) => Note { sign: Err((g::CHECK, c.good)), name: tr("Moved to the Recycle Bin").into(), more: tr("The space is free once it is emptied").into(), keys: vec![ok] },
        Some(Throwing::Refused(name, why)) => {
            let more = if *why == Refused::Needed { tr("Windows or a program needs it") } else { tr("It is in use, protected or too large for the Recycle Bin") };
            Note { sign: Err((g::INFO, c.warn)), name: name.clone(), more: more.into(), keys: vec![ok] }
        }
        sure => {
            let ch = sp.scan.as_ref()?.chosen.as_ref()?;
            let name = if ch.name.is_empty() { tr("Files in this folder") } else { &ch.name };
            let mut more = vec![bytes(ch.bytes)];
            more.extend(ch.files.map(|n| files(n as u64)));
            more.extend(ch.written.map(|w| day(st, w)));
            if !ch.may_go && !ch.name.is_empty() {
                more.push(tr("Windows or a program needs it").into());
            }
            let more = more.join(" · ");
            if sure.is_some() {
                let keys = vec![does(g::CLOSE, tr("Cancel"), Do::Keep), (g::DELETE, tr("Move to the Recycle Bin").to_string(), Act::Space(Do::Throw), true)];
                return Some(Note { sign: Err((g::DELETE, c.bad)), name: ask(name), more, keys });
            }
            let mut keys = vec![does(g::FOLDER, tr("Show in folder"), Do::Reveal(ch.path.clone())), (g::COPY, tr("Copy the path").to_string(), Act::Copy(ch.path.clone()), false)];
            if ch.may_go {
                keys.push(does(g::DELETE, tr("Move to the Recycle Bin"), Do::Ask));
            }
            // In the list of files each has the colour of its kind.
            let kind = || Sort2::ALL.iter().position(|k| *k == Sort2::of(&ch.path)).filter(|i| *i < COLORS);
            Note { sign: Ok(color(&c, if sp.tab == Tab::Files { kind() } else { ch.group })), name: name.into(), more, keys }
        }
    })
}
fn does(ui: &mut Ui) {
    let (c, plain) = (ui.c, plain(ui.st));
    let Some(n) = note(ui.st) else { return };
    let all = ui.p.area();
    let words = n.width(ui.p.shared(), true) <= all.w + 1.0;
    let mut a = all;
    a.cut_left(22.0);
    a.cut_right(10.0);
    let sign = a.cut_left(18.0);
    a.cut_left(8.0);
    match n.sign {
        Ok(col) => {
            if !plain {
                for (r, o) in [(9.0, 0.10), (6.5, 0.2)] {
                    ui.p.circle(sign.cx(), sign.cy(), r, col.alpha(o));
                }
            }
            ui.p.circle(sign.cx(), sign.cy(), 4.0, col);
        }
        Err((glyph, col)) => ui.p.icon(glyph, sign, 15.0, col),
    }
    for (glyph, label, act, bad) in n.keys.into_iter().rev() {
        let w = if words { ui.p.measure(&label, 13.0, 600).ceil() + WORDS } else { KEY };
        let r = a.cut_right(w).center(w, KEY);
        a.cut_right(8.0);
        let ink = if bad { c.bad } else { c.text };
        ui.plate(r, KEY / 2.0, if bad { c.bad.alpha(0.2) } else { c.track });
        if !plain && !bad {
            let shine = Color::WHITE.alpha(if c.dark { 0.10 } else { 0.5 });
            ui.p.fill_gradient(r, KEY / 2.0, &[(0.0, shine), (0.6, shine.alpha(0.0))], false);
        }
        if words {
            let mut q = r.inset(16.0, 0.0);
            ui.p.icon(glyph, q.cut_left(16.0), 14.0, ink);
            q.cut_left(7.0);
            ui.text(&label, rect(q.x, q.y, q.w + 4.0, q.h), 13.0, 600, ink);
        } else {
            ui.p.icon(glyph, r, 14.0, ink);
        }
        ui.spot(r, &label, KEY / 2.0, act);
    }
    a.cut_right(14.0);
    let w = ui.p.measure(&n.name, 13.5, 600).ceil() + 1.0;
    let rest = if n.more.is_empty() { 0.0 } else { ui.p.measure(&n.more, 13.0, 400).ceil() + 9.0 };
    let w = w.min(MOST).min((a.w - rest).max(80.0));
    ui.text(&n.name, a.cut_left(w), 13.5, 600, c.text);
    a.cut_left(9.0);
    ui.text(&n.more, a, 13.0, 400, c.dim);
}

/// Any folder has the picture of a folder.
fn folder() -> String {
    std::env::var("PUBLIC").unwrap_or_else(|_| r"C:\Users\Public".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::Wanted;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_core::space::File;
    use smooth_platform::space::Search;
    use std::sync::Arc;

    fn page() -> State {
        let mut st = state();
        st.space.drives = vec![Disk { letter: 'Q', total: 1000 << 30, free: 300 << 30, ..Default::default() }];
        let search = Arc::new(Search::new('Q'));
        {
            let mut t = search.tree();
            let first = t.fill(0, ["Users", "Windows"].into_iter(), 0, 0);
            t.fill(first, ["Alex"].into_iter(), 5 << 30, 1);
            t.fill(first + 1, [].into_iter(), 40 << 30, 7);
            t.fill(first + 2, [].into_iter(), 9 << 30, 1);
            t.offer(File { bytes: 9 << 30, at: first + 2, name: "old.zip".into(), written: 5 });
        }
        let mut s = Scan::new(search);
        s.at = Some(1);
        st.space.scan = Some(s);
        st
    }
    fn read(st: &mut State) {
        st.space.scan.as_mut().unwrap().read(700 << 30, &Wanted { kind: None, before: None, text: "" }, &[]);
    }
    /// Everything that can be done on a part of that size.
    fn acts(easel: &Easel, st: &State, p: Part, (w, h): (f32, f32)) -> Vec<String> {
        let out = easel.draw(st, screen(1000.0), (w, h), |ui| draw(ui, p));
        let mut all: Vec<Act> = out.spots.into_iter().map(|s| s.act).collect();
        if let Some((r, h)) = out.body {
            all.extend(easel.draw(st, screen(1000.0), (r.w, h.max(1.0)), |ui| body(ui, p)).spots.into_iter().map(|s| s.act));
        }
        all.iter().map(name).collect()
    }
    fn name(a: &Act) -> String {
        match a {
            Act::Space(d) => format!("{d:?}"),
            Act::Copy(p) => format!("copy {p}"),
            Act::Field(f) => format!("field {f:?}"),
            _ => String::new(),
        }
    }
    fn has(all: &[String], d: Do) -> bool {
        all.contains(&format!("{d:?}"))
    }

    #[test]
    fn digits_stand_in_threes() {
        assert_eq!(["7 files", "412 files", "1298051 files", "1000"].map(|s| grouped(s).replace('\u{202f}', "_")), ["7 files", "412 files", "1_298_051 files", "1_000"]);
    }
    #[test]
    fn list_and_map_offer_the_same_folders() {
        let (easel, mut st) = (Easel::new(), page());
        read(&mut st);
        for w in [300.0, 520.0, 900.0] {
            let list = acts(&easel, &st, Part::List, (w, 500.0));
            let map = acts(&easel, &st, Part::Map, (w, 500.0));
            for i in [1, 2] {
                assert!(has(&list, Do::Pick(Pick::Folder(i), false)) && has(&map, Do::Pick(Pick::Folder(i), true)), "{i} at {w}");
            }
            assert!(has(&list, Do::Fold(Pick::Folder(1))) && has(&map, Do::Into(0)));
        }
        assert!(!has(&acts(&easel, &st, Part::List, (900.0, 500.0)), Do::Pick(Pick::Folder(3), false)), "it is in a closed one");
    }
    #[test]
    fn nothing_goes_without_a_question() {
        let (easel, mut st) = (Easel::new(), page());
        read(&mut st);
        assert!(note(&st).is_none());
        let keys = |st: &State| acts(&easel, st, Part::Does, (1200.0, 58.0));
        st.space.scan.as_mut().unwrap().pick = Some(Pick::Folder(2));
        read(&mut st);
        assert!(!has(&keys(&st), Do::Ask), "Windows stays");
        st.space.scan.as_mut().unwrap().pick = Some(Pick::File(File { bytes: 9 << 30, at: 3, name: "old.zip".into(), written: 5 }));
        read(&mut st);
        let all = keys(&st);
        assert!(has(&all, Do::Ask) && !has(&all, Do::Throw) && all.contains(&r"copy Q:\Users\Alex\old.zip".to_string()));
        st.space.throwing = Some(Throwing::Sure);
        let all = keys(&st);
        assert!(has(&all, Do::Throw) && has(&all, Do::Keep) && !has(&all, Do::Ask));
        st.space.throwing = Some(Throwing::Busy("old.zip".into()));
        assert!(keys(&st).is_empty());
    }
    #[test]
    fn the_map_grows_out_of_the_tile_it_was() {
        let (easel, mut st) = (Easel::new(), page());
        read(&mut st);
        let zoom = |st: &State| easel.draw(st, screen(1000.0), (900.0, 500.0), |ui| draw(ui, Part::Map)).zoom;
        assert_eq!(zoom(&st), None);
        let s = st.space.scan.as_mut().unwrap();
        (s.came, s.top) = (Some(0), 1);
        read(&mut st);
        let (x, y, k) = zoom(&st).unwrap();
        assert!(k < 1.0);
        let s = st.space.scan.as_mut().unwrap();
        (s.came, s.top) = (Some(1), 0);
        read(&mut st);
        let back = zoom(&st).unwrap();
        assert!((back.0 - x).abs() < 0.1 && (back.1 - y).abs() < 0.1 && (back.2 * k - 1.0).abs() < 1e-3, "and back the same way");
    }
    #[test]
    fn the_parts_come_and_go_with_what_is_on_show() {
        let (easel, mut st) = (Easel::new(), page());
        read(&mut st);
        let ctx = screen(1888.0);
        let parts = |st: &State| arrange(st, &easel.gfx.shared, Ctx { h: 1040.0, ..ctx }).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(parts(&st), [Part::Drive('Q'), Part::Head, Part::List, Part::Map].map(What::Space));
        st.space.tab = Tab::Files;
        st.space.scan.as_mut().unwrap().pick = Some(Pick::Folder(1));
        read(&mut st);
        assert_eq!(parts(&st), [Part::Drive('Q'), Part::Head, Part::List, Part::Does].map(What::Space));
        let all = acts(&easel, &st, Part::List, (1800.0, 500.0));
        assert!(has(&all, Do::Kind(Some(Sort2::Video))) && has(&all, Do::Age(3)) && all.contains(&"field Files".to_string()));
        assert_eq!(all.iter().filter(|a| a.starts_with("Pick(File")).count(), 1);
    }
}
