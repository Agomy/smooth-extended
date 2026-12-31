//! What takes up the space on a drive: its folders or its largest files, each with its part of the whole.
use super::bar::*;
use crate::space::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Island;
use smooth_core::date::Date;
use smooth_core::i18n::{month_year, plural, tr};
use smooth_core::{rect, Rect};
use smooth_platform::stats::Disk;
use smooth_platform::util::to_local;

const ROW: f32 = 40.0;
const LINE: f32 = 28.0;
/// The panel of the bar while this is in it.
pub const PANEL: (f32, f32) = (460.0, 640.0);
/// A pie with a piece cut out.
const PIE: char = '\u{EB05}';

/// The way in, at the right end of the line with the name of a drive. Returns how much of it is taken.
pub fn button(ui: &mut Ui, line: Rect, d: &Disk, here: Here) -> f32 {
    let name = tr("What takes up the space?");
    let act = Act::Space(Do::Look(d.letter, here));
    let w = ui.p.measure(name, 12.0, 600) + 24.0;
    if line.w < w + 330.0 {
        ui.icon_button(rect(line.right() - 24.0, line.cy() - 14.0, 28.0, 28.0), PIE, name, act);
        return 30.0;
    }
    let r = rect(line.right() - w, line.cy() - 12.0, w, 24.0);
    ui.plate(r, 12.0, ui.c.track);
    ui.center(name, r, 12.0, 600, ui.c.text);
    ui.spot(r, name, 12.0, act);
    w + 10.0
}

/// A step into a folder brings another list, and leaving another page.
pub fn key(st: &State, w: &What) -> (String, String) {
    let on = st.space.on(if matches!(w, What::Dash(_)) { Here::Dash } else { Here::Panel });
    (
        format!("{w:?}{}", on.is_some()),
        on.map_or(String::new(), |s| {
            // Not the number of the folder: a newer result has others, and the list should stay where it is.
            let of = match s.view {
                View::Folder(_) => 0,
                View::Files(_) => 1,
                View::Largest => 2,
            };
            format!("{}{of}{:?}", s.search.letter, s.way.iter().map(|w| &w.1).collect::<Vec<_>>())
        }),
    )
}

/// The list stands still between two news of it, while everything measured changes every second.
pub fn topics(st: &State, w: &What) -> u32 {
    let on = match w {
        What::Dash(Island::Disk) => st.space.on(Here::Dash).is_some(),
        What::Widget(Island::Disk) => st.space.on(Here::Panel).is_some(),
        _ => false,
    };
    if on {
        super::topic::VIEW | super::topic::ICONS
    } else {
        super::topics(w)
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
/// The names of a way from the drive down. If it is too long the middle goes: its end says the most.
fn shortened(names: &[&str], fits: impl Fn(&str) -> bool) -> String {
    let Some((first, rest)) = names.split_first() else { return String::new() };
    let of = |from: usize| std::iter::once(*first).chain((from > 0).then_some("…")).chain(rest[from..].iter().copied()).collect::<Vec<_>>().join(" › ");
    (0..rest.len()).map(of).find(|s| fits(s)).unwrap_or_else(|| of(rest.len().saturating_sub(1)))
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
fn wide(w: f32) -> bool {
    w > 560.0
}

pub fn draw(ui: &mut Ui, s: &Scan, here: Here, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let letter = s.search.letter;
    let Some(d) = st.stats.disks.iter().find(|d| d.letter == letter) else { return };
    let mut t = a.cut_top(LINE);
    let leave = Act::Space(Do::Leave(here));
    // One step up; from the top it leads out.
    let above = match s.view {
        View::Files(at) => Act::Space(Do::Go(View::Folder(at))),
        View::Folder(_) if s.way.len() > 1 => Act::Space(Do::Go(View::Folder(s.way[s.way.len() - 2].0))),
        _ => leave.clone(),
    };
    ui.icon_button(t.cut_left(LINE).offset(-6.0, 0.0), g::BACK, tr("Back"), above);
    ui.icon_button(t.cut_right(LINE).offset(4.0, 0.0), g::CLOSE, tr("Close"), leave);
    let views = [(tr("Folders"), View::Folder(0), s.view != View::Largest), (tr("Largest files"), View::Largest, s.view == View::Largest)];
    let views = views.map(|(name, v, on)| (name.to_string(), on, Act::Space(Do::Go(v))));
    if wide(a.w) {
        t.cut_right(8.0);
        let one = views.iter().map(|v| ui.p.measure(&v.0, 12.5, 600)).fold(0.0, f32::max) + 24.0;
        let r = t.cut_right(one * 2.0 + 9.0);
        ui.segments(r, &views);
        t.cut_right(12.0);
    } else {
        a.cut_top(4.0);
        let r = a.cut_top(30.0);
        ui.segments(r, &views);
    }
    let drive = d.name();
    let names: Vec<&str> = std::iter::once(drive.as_str()).chain(s.way.iter().skip(1).map(|w| w.1.as_str())).chain(matches!(s.view, View::Files(_)).then(|| tr("Files in this folder"))).collect();
    let way = shortened(&names, |s| ui.p.measure(s, 14.0, 600) <= t.w);
    ui.text(&way, t, 14.0, 600, c.text);
    a.cut_top(8.0);

    let mut foot = a.cut_bottom(26.0);
    let line = |r: Rect| rect(r.x, r.y + 6.0, r.w, 20.0);
    let used = d.total - d.free;
    match s.at {
        Some(at) => {
            let (icon, name, does) = if s.next.is_some() { (g::CLOSE, tr("Cancel"), Do::Cancel) } else { (g::REFRESH, tr("Search again"), Do::Again) };
            ui.icon_button(foot.cut_right(26.0).offset(4.0, 3.0), icon, name, Act::Space(does));
            foot.cut_right(4.0);
            let says = tr("As of {}").replace("{}", &moment(st, at));
            ui.right(&says, line(foot.cut_right(ui.p.measure(&says, 12.0, 400) + 4.0)), 12.0, 400, c.dim);
            let says = match &s.next {
                Some((n, _)) if n.paused() => tr("Paused during a game").into(),
                Some((_, found)) => format!("{} {}", tr("Refreshing…"), percent(part(*found, used).min(1.0))),
                None => format!("{} · {}", tr("{} taken").replace("{}", &bytes(used)), tr("{} free").replace("{}", &bytes(d.free))),
            };
            ui.text(&says, line(foot), 12.0, 400, c.dim);
        }
        None => {
            let name = tr("Cancel");
            let w = ui.p.measure(name, 13.0, 600) + 28.0;
            let mut r = a.cut_top(30.0);
            ui.button(r.cut_right(w), None, name, Kind::Normal, Act::Space(Do::Cancel));
            r.cut_right(12.0);
            let bar = rect(r.x, r.cy() - 2.5, r.w, 5.0);
            ui.p.fill(bar, 2.5, c.track);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * part(s.found, used).min(1.0)).max(5.0), 5.0), 2.5, c.accent);
            a.cut_top(6.0);
            let says = if s.search.paused() { tr("Paused during a game").into() } else { format!("{} / {} · {}", bytes(s.found), bytes(used), grouped(&plural(s.files, "file", "files"))) };
            ui.text(&says, line(foot), 12.0, 400, c.dim);
        }
    }
    ui.out.body = Some((a, s.rows.len() as f32 * ROW));
}

pub fn body(ui: &mut Ui, here: Here) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = st.space.on(here) else { return };
    let mut a = ui.p.area();
    for row in &s.rows {
        let r = a.cut_top(ROW);
        let hit = rect(r.x, r.y + 1.0, r.w, ROW - 2.0);
        let name = match row.kind {
            Sort::Files => tr("Files in this folder"),
            Sort::Hidden => tr("Not readable"),
            Sort::Smaller => tr("Smaller ones"),
            _ => &row.name,
        };
        let size = bytes(row.bytes);
        if let Some(v) = row.to {
            ui.spot(hit, name, 11.0, Act::Space(Do::Go(v))).detail = size.clone();
        }
        let mut q = hit.inset(8.0, 0.0);
        let icon = q.cut_left(20.0).center(20.0, 20.0);
        match row.kind {
            Sort::Folder | Sort::Smaller => ui.picture(&IconRef::File(folder()), icon),
            Sort::Hidden => ui.p.icon(g::LOCK, icon, 15.0, c.dim),
            _ => ui.p.icon(g::FILE, icon, 16.0, c.dim),
        }
        q.cut_left(10.0);
        // The same width for all, so the bars end at one place.
        let end = q.cut_right(28.0);
        if !row.path.is_empty() {
            let label = tr("Show in folder");
            ui.icon_button(end.center(28.0, 28.0), g::FOLDER, label, Act::Space(Do::Reveal(row.path.clone()))).detail = name.into();
        }
        if let Sort::File { place, written } = &row.kind {
            ui.right(&size, q.cut_right(72.0).offset(-4.0, 0.0), 13.0, 600, c.text);
            q.cut_right(6.0);
            let when = month_year(Date::from_days(to_local(*written).div_euclid(86400)));
            let about = |way: &str| if way.is_empty() { when.clone() } else { format!("{way} · {when}") };
            let about = about(&shortened(&place.iter().map(|n| n.as_str()).collect::<Vec<_>>(), |s| ui.p.measure(&about(s), 11.5, 400) <= q.w));
            ui.text(name, rect(q.x, q.y + 2.0, q.w, 18.0), 13.0, 400, c.text);
            ui.text(&about, rect(q.x, q.y + 19.0, q.w, 16.0), 11.5, 400, c.dim);
            continue;
        }
        let v = part(row.bytes, s.whole);
        let says = if v < 0.01 { format!("<{}", percent(0.01)) } else { percent(v) };
        ui.right(&says, q.cut_right(42.0).offset(-4.0, 0.0), 12.0, 400, c.dim);
        ui.right(&size, q.cut_right(72.0), 13.0, 600, c.text);
        q.cut_right(12.0);
        let bar = if wide(r.w) {
            let bar = q.cut_right(q.w * 0.6);
            q.cut_right(12.0);
            ui.text(name, q, 13.0, 400, c.text);
            rect(bar.x, bar.cy() - 3.0, bar.w, 6.0)
        } else {
            ui.text(name, rect(q.x, q.y + 4.0, q.w, 18.0), 13.0, 400, c.text);
            rect(q.x, q.y + 26.0, q.w, 4.0)
        };
        ui.p.fill(bar, bar.h / 2.0, c.track);
        let col = if row.kind == Sort::Hidden { c.faint } else { c.accent };
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v.min(1.0)).max(bar.h), bar.h), bar.h / 2.0, col);
    }
}
/// Any folder has the picture of a folder.
fn folder() -> String {
    std::env::var("PUBLIC").unwrap_or_else(|_| r"C:\Users\Public".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_platform::space::Search;
    use std::sync::Arc;
    #[test]
    fn digits_stand_in_threes() {
        assert_eq!(["7 files", "412 files", "1298051 files", "1000"].map(|s| grouped(s).replace('\u{202f}', "_")), ["7 files", "412 files", "1_298_051 files", "1_000"]);
    }
    #[test]
    fn a_long_way_keeps_its_end() {
        let way = |most: usize| shortened(&["C:", "Games", "Common", "Quest"], |s| s.chars().count() <= most);
        assert_eq!([way(99), way(21), way(1)], ["C: › Games › Common › Quest", "C: › … › Quest", "C: › … › Quest"]);
        assert_eq!((shortened(&["C:"], |_| false), shortened(&[], |_| false)), ("C:".into(), String::new()));
    }
    #[test]
    fn every_folder_leads_on_and_the_way_leads_back() {
        let (easel, mut st) = (Easel::new(), state());
        st.stats.disks = vec![Disk { letter: 'Q', total: 1000 << 30, free: 300 << 30, ..Default::default() }];
        let search = Arc::new(Search::new('Q'));
        let first = search.tree().fill(0, ["Users", "Windows"].into_iter(), 0, 0);
        search.tree().fill(first, ["Alex"].into_iter(), 5 << 30, 1);
        search.tree().fill(first + 2, [].into_iter(), 9 << 30, 1);
        st.space.scan = Some(Scan::new(search));
        for here in [Here::Dash, Here::Panel] {
            st.space.show(here, true);
            for w in [420.0, 950.0] {
                let mut acts = |view| {
                    let s = st.space.scan.as_mut().unwrap();
                    s.view = view;
                    s.read(0);
                    let mut all = vec![];
                    for part in [true, false] {
                        let out = easel.draw(&st, screen(1000.0), (w, 460.0), |ui| if part { draw(ui, st.space.on(here).unwrap(), here, rect(0.0, 0.0, w, 460.0)) } else { body(ui, here) });
                        all.extend(out.spots.into_iter().filter_map(|s| if let Act::Space(d) = s.act { Some(d) } else { None }));
                    }
                    all
                };
                let top = acts(View::Folder(0));
                assert!(top.contains(&Do::Go(View::Folder(first))) && top.contains(&Do::Cancel) && top.contains(&Do::Leave(here)));
                assert!(top.contains(&Do::Reveal(r"Q:\Users".into())) && !top.contains(&Do::Go(View::Folder(first + 1))), "nothing is in the other one");
                let deep = acts(View::Folder(first));
                assert!(deep.contains(&Do::Go(View::Folder(0))) && deep.contains(&Do::Go(View::Files(first))) && deep.contains(&Do::Go(View::Folder(first + 2))));
            }
        }
    }
}
