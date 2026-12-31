//! The dashboard: everything that is measured, side by side, with its last minutes.
use super::bar::*;
use super::space;
use super::widgets::{access_note, days, disk, drain, flow, lasts, parts_bar, room, title, top, LISTED, PAD};
use crate::space::Here;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::Island;
use smooth_core::dash::{ceiling, grid, strokes, SPANS};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::stats::{By, Disk, Gpu, Stats};
use std::rc::Rc;

/// The parts, in the order of `smooth_core::dash::arrange`.
pub const PARTS: [Island; 6] = [Island::Cpu, Island::Gpu, Island::Memory, Island::Disk, Island::Network, Island::Gear];
pub const LISTS: [By; 5] = [By::Cpu, By::Gpu, By::Memory, By::Disk, By::Network];
/// The line below a curve that says how far back it goes.
const AXIS: f32 = 17.0;

/// When something was measured, in seconds, and what it was.
type Past<T = f32> = Vec<(f64, T)>;

/// How far back the curves go, in seconds.
fn span(st: &State) -> f64 {
    st.cfg.dashboard.span() as f64 * 60.0
}
/// The values of the last minutes; those that are not known are left out.
fn past<T>(st: &State, of: impl Fn(&Stats) -> Option<T>) -> Past<T> {
    let from = st.past.back().map_or(0.0, |m| m.at) - span(st);
    st.past.range(st.past.partition_point(|m| m.at < from)..).filter_map(|m| Some((m.at, of(&m.stats)?))).collect()
}
/// All of them as parts of `most`.
fn parts(v: &Past, most: f32) -> Past {
    v.iter().map(|(t, v)| (*t, v / most)).collect()
}
/// A curve that ends now. It begins further to the right if less is known, and has a gap where nothing was measured. In a `load` only what
/// is too much has the colours for that, so one sees when it was.
fn curve(ui: &Ui, r: Rect, v: &Past, width: f32, col: Color, fill: bool, load: bool) {
    let now = ui.st.past.back().map_or(0.0, |m| m.at);
    let bands = load_bands(&ui.c, col);
    for part in strokes(v, now, span(ui.st), r.w, if load { bands[1].0 } else { f32::INFINITY }) {
        ui.p.chart_at(r, &part, width, &bands[..if load { 3 } else { 1 }], fill);
    }
}
fn lines(ui: &Ui, r: Rect) {
    for k in [0.25, 0.5, 0.75] {
        ui.p.fill(rect(r.x, (r.y + r.h * k).round(), r.w, 1.0), 0.0, ui.c.track.alpha(ui.c.track.a * 0.5));
    }
}
/// Curves over all of `r`, with the time below them if there is room.
fn curves(ui: &Ui, mut r: Rect, axis: bool, all: &[(Past, Color)], load: bool) {
    if axis {
        let t = r.cut_bottom(AXIS);
        let t = rect(t.x, t.y + 3.0, t.w, t.h - 3.0);
        ui.text(&tr("{} min ago").replace("{}", &ui.st.cfg.dashboard.span().to_string()), t, 11.0, 400, ui.c.dim);
        ui.right(tr("now"), t, 11.0, 400, ui.c.dim);
    }
    lines(ui, r);
    for (n, (v, col)) in all.iter().enumerate() {
        curve(ui, r, v, 1.8, *col, n == 0, load);
    }
}
/// A large number with its name, next to its curve.
fn main(ui: &mut Ui, r: Rect, says: &str, v: f32, all: Past) {
    let c = ui.c;
    ui.card(r);
    let mut q = r.inset(14.0, 11.0);
    let left = q.cut_left((q.w * 0.17).clamp(92.0, 120.0));
    ui.text(&percent(v), rect(left.x, left.y, left.w, 38.0), 30.0, 600, load_ink(&c, v, c.text));
    ui.text(says, rect(left.x, left.y + 38.0, left.w - 6.0, 18.0), 12.0, 400, c.dim);
    curves(ui, q, true, &[(all, c.accent)], true);
}
/// A name and a value above their curve. `load`: how much that is of what is possible, if there is such a thing.
fn small(ui: &mut Ui, r: Rect, name: &str, value: &str, load: Option<f32>, all: Past) {
    let c = ui.c;
    ui.card(r);
    let mut q = r.inset(12.0, 9.0);
    let t = q.cut_top(20.0);
    ui.text(name, t, 12.5, 400, c.dim);
    ui.right(value, t, 14.0, 600, load.map_or(c.text, |v| load_ink(&c, v, c.text)));
    q.cut_top(4.0);
    if q.h > 10.0 {
        curves(ui, q, q.h > 60.0, &[(all, c.accent)], load.is_some());
    }
}
/// Two directions in one picture, on one scale that is written above it.
fn both(ui: &Ui, mut r: Rect, axis: bool, least: f64, of: impl Fn(&Stats) -> Option<(f64, f64)>) {
    let v = past(ui.st, of);
    let most = ceiling(v.iter().flat_map(|(_, v)| [v.0, v.1]).fold(0.0, f64::max), least);
    ui.right(&speed(&ui.st.cfg.bar, most), r.cut_top(15.0), 11.0, 400, ui.c.dim);
    let part = |f: fn(&(f64, f64)) -> f64| v.iter().map(|(t, v)| (*t, (f(v) / most) as f32)).collect();
    curves(ui, r, axis, &[(part(|v| v.0), ui.c.accent), (part(|v| v.1), ui.c.second())], false);
}

/// The way out, in the panel at the top right, and beside it how far back all curves go.
fn close(ui: &mut Ui, a: Rect) -> Rect {
    let mut t = a;
    t.cut_right(32.0);
    let now = ui.st.cfg.dashboard.span();
    let items = SPANS.map(|m| (format!("{m} {}", tr("min")), m == now, Act::Set(Rc::new(move |c| c.dashboard.minutes = m))));
    let one = items.iter().map(|i| ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 16.0;
    let r = t.cut_right(one * items.len() as f32 + 12.0);
    ui.segments(rect(r.x, a.y - 2.0, r.w, 28.0), &items);
    t.cut_right(12.0);
    let name = tr("Close the dashboard");
    ui.icon_button(rect(a.right() - 26.0, a.y - 2.0, 28.0, 28.0), g::CLOSE, name, Act::Dash(false));
    t
}

pub fn draw(ui: &mut Ui, i: Island) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    let upright = smooth_core::dash::upright(ui.ctx.w, ui.ctx.h);
    let mut a = ui.p.area().inset(PAD, 15.0);
    match i {
        Island::Cpu => {
            let about = tr("{} cores, {} threads").replacen("{}", &s.cores.len().to_string(), 1).replacen("{}", &s.threads.to_string(), 1);
            let mut t = if upright { close(ui, a) } else { a };
            a.cut_top(30.0);
            title(ui, &mut t, tr("Processor"), &if st.processor.is_empty() { about } else { format!("{} · {about}", st.processor) });
            let mut side = if a.w > 760.0 { a.cut_right(276.0) } else { a.cut_bottom((a.h * 0.42).min(270.0)) };
            if side.h == a.h {
                a.cut_right(16.0);
                if let Some(v) = s.clock {
                    let r = side.cut_bottom((side.h * 0.25).clamp(70.0, 130.0));
                    side.cut_bottom(8.0);
                    // As far as the fastest it has been, so the lowest shows as well.
                    let all = past(st, |s| s.clock);
                    let most = all.iter().fold(v, |a, b| a.max(b.1)) * 1.15;
                    small(ui, r, tr("Clock speed"), &ghz(v), None, parts(&all, most));
                }
            }
            main(ui, a.cut_top((a.h * 0.25).clamp(92.0, 126.0)), tr("Total load"), s.cpu, past(st, |s| Some(s.cpu)));
            a.cut_top(10.0);
            cores(ui, a);
            top(ui, side, By::Cpu, room(side.h, By::Cpu, LISTED));
        }
        Island::Gpu => {
            let mut t = if upright { a } else { close(ui, a) };
            a.cut_top(30.0);
            let Some(g) = s.gpus.first() else {
                title(ui, &mut t, tr("Graphics card"), "");
                ui.text(tr("No graphics card found"), a.cut_top(20.0), 13.0, 400, c.dim);
                return;
            };
            title(ui, &mut t, tr("Graphics card"), &g.name);
            // Another one may have stood for all some minutes ago.
            let of = |f: fn(&Gpu) -> Option<f32>| past(st, |s| s.gpus.iter().find(|x| x.id == g.id).and_then(f));
            main(ui, a.cut_top((a.h * 0.25).clamp(92.0, 126.0)), tr("Load"), g.load, of(|g| Some(g.load)));
            a.cut_top(10.0);
            let mut all = vec![(tr("Video memory"), format!("{} / {}", bytes(g.used), bytes(g.total)), Some(part(g.used, g.total)), of(|g| Some(part(g.used, g.total))))];
            all.extend(g.celsius.map(|t| (tr("Temperature"), temperature(st, t), Some(t / 100.0), of(|g| g.celsius.map(|t| t / 100.0)))));
            if let Some(n) = g.fan {
                let v = of(|g| g.fan.map(|n| n as f32));
                let most = v.iter().fold(2000.0f32, |a, b| a.max(b.1 * 1.1));
                all.push((tr("Fan"), tr("{} rpm").replace("{}", &n.to_string()), None, parts(&v, most)));
            }
            all.extend(g.power.map(|p| (tr("Power draw"), percent(p), Some(p), of(|g| g.power))));
            let side = a.cut_right((a.w * 0.42).clamp(230.0, 300.0));
            a.cut_right(14.0);
            let h = ((a.h + 8.0) / all.len() as f32 - 8.0).min(150.0);
            for (name, value, load, v) in all {
                small(ui, a.cut_top(h), name, &value, load, v);
                a.cut_top(8.0);
            }
            top(ui, side, By::Gpu, room(side.h, By::Gpu, LISTED));
        }
        Island::Memory => {
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            let share = |s: &Stats| s.mem_used as f32 / s.mem_total.max(1) as f32;
            main(ui, a.cut_top((a.h * 0.25).clamp(92.0, 126.0)), tr("Load"), share(s), past(st, |s| Some(share(s))));
            a.cut_top(12.0);
            parts_bar(ui, a.cut_top(12.0), s.mem_used, s.mem_total, By::Memory, room(a.h - 6.0, By::Memory, LISTED));
            a.cut_top(6.0);
            top(ui, a, By::Memory, room(a.h, By::Memory, LISTED));
        }
        Island::Disk => {
            if let Some(s) = st.space.on(Here::Dash) {
                return space::draw(ui, s, Here::Dash, a);
            }
            title(ui, &mut a, tr("Disks"), "");
            let mut side = a.cut_right((a.w * 0.34).clamp(250.0, 330.0));
            a.cut_right(16.0);
            // Of more than three there are two next to each other.
            let n = s.disks.len().max(1);
            let cols = if n > 3 { 2 } else { 1 };
            let h = ((a.h + 10.0) / n.div_ceil(cols) as f32 - 10.0).min(260.0);
            for row in s.disks.chunks(cols) {
                let places = a.cut_top(h).columns(cols, 10.0);
                a.cut_top(10.0);
                for (r, d) in places.into_iter().zip(row) {
                    drive(ui, r, d);
                }
            }
            let note = side.cut_bottom(38.0);
            top(ui, side, By::Disk, room(side.h, By::Disk, LISTED));
            access_note(ui, note);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top((a.h * 0.4).clamp(120.0, 200.0));
            a.cut_top(10.0);
            ui.card(r);
            let mut q = r.inset(14.0, 10.0);
            let t = q.cut_top(20.0);
            for (r, (l, v, col)) in t.columns(2, 8.0).into_iter().zip([(tr("Download"), s.down, c.accent), (tr("Upload"), s.up, c.second())]) {
                flow(ui, r, l, v, col);
            }
            both(ui, q, true, 65536.0, |s| Some((s.down, s.up)));
            if s.net_programs {
                top(ui, a, By::Network, room(a.h, By::Network, LISTED));
            }
        }
        Island::Gear => {
            title(ui, &mut a, tr("Devices"), &days());
            // Two have room, so those that need it first.
            let mut all: Vec<_> = smooth_core::gear::shown(&st.gear, &st.cfg.gear.hidden).collect();
            all.sort_by_key(|d| d.charge.percent.unwrap_or(100));
            all.truncate(2);
            for (r, d) in a.columns(all.len().max(1), 8.0).into_iter().zip(all) {
                ui.card(r);
                let mut q = r.inset(12.0, 7.0);
                let mut t = q.cut_top(18.0);
                let says = charge(d);
                ui.right(&says, t.cut_right(ui.p.measure(&says, 13.0, 600) + 2.0), 13.0, 600, charge_ink(&c, d, c.text));
                t.cut_right(6.0);
                ui.text(&d.name, t, 12.5, 400, c.text);
                ui.text(&lasts(st, d).unwrap_or_else(|| tr("Charging").into()), q.cut_bottom(16.0), 11.5, 400, c.dim);
                drain(ui, q.inset(0.0, 5.0), d);
            }
        }
        _ => {}
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    if matches!(w, What::Dash(Island::Disk)) {
        space::body(ui, Here::Dash);
    }
}

fn ghz(v: f32) -> String {
    let s = format!("{v:.2} GHz");
    if smooth_core::i18n::decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}

fn drive(ui: &mut Ui, r: Rect, d: &Disk) {
    let c = ui.c;
    ui.card(r);
    let mut q = r.inset(14.0, 10.0);
    disk(ui, &mut q, d, Here::Dash);
    q.cut_top(8.0);
    for (r, (l, v, col)) in q.cut_top(20.0).columns(2, 10.0).into_iter().zip([(tr("Read"), d.read, c.accent), (tr("Write"), d.written, c.second())]) {
        flow(ui, r, l, v, col);
    }
    let letter = d.letter;
    if q.h > 36.0 {
        both(ui, q, q.h > 90.0, 1048576.0, |s| s.disks.iter().find(|d| d.letter == letter).map(|d| (d.read, d.written)));
    }
}

/// A box for each core, with a curve for each of its threads.
fn cores(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = &st.stats.cores;
    let two = all.iter().any(|c| c.second.is_some());
    let gap = if all.len() > 40 { 5.0 } else { 8.0 };
    let (cols, rows) = grid(all.len(), a.w, a.h, if two { 2.4 } else { 1.6 }, gap);
    if rows == 0 {
        return;
    }
    let h = ((a.h + gap) / rows as f32 - gap).min(150.0);
    let mut a = a;
    let mut thread = 1;
    for (n, row) in all.chunks(cols).enumerate() {
        let places = a.cut_top(h).columns(cols, gap);
        a.cut_top(gap);
        for (i, (r, core)) in places.into_iter().zip(row).enumerate() {
            let k = n * cols + i;
            ui.p.fill(r, 11.0f32.min(h / 4.0), c.card);
            let mut q = r.inset(if r.w > 120.0 { 9.0 } else { 5.0 }, if h > 60.0 { 6.0 } else { 4.0 });
            if h > 74.0 {
                ui.text(&tr("Core {}").replace("{}", &(k + 1).to_string()), q.cut_top(15.0), 11.0, 400, c.dim);
            }
            let of: [fn(&smooth_platform::stats::Core) -> Option<f32>; 2] = [|c| Some(c.first), |c| c.second];
            let threads: Vec<_> = of.into_iter().zip([c.accent, c.second()]).filter_map(|(f, col)| Some((f, col, f(core)?))).collect();
            for (mut r, (f, col, v)) in q.columns(threads.len(), 9.0).into_iter().zip(threads) {
                if h > 44.0 {
                    let mut t = r.cut_top(15.0);
                    let says = percent(v);
                    let w = ui.p.measure(&says, 11.5, 600) + 1.0;
                    if t.w > w + 26.0 {
                        ui.text(&format!("T{thread}"), t, 11.0, 400, c.dim);
                    }
                    ui.right(&says, t.cut_right(w), 11.5, 600, load_ink(&c, v, c.text));
                    r.cut_top(3.0);
                }
                lines(ui, r);
                curve(ui, r, &past(st, |s| s.cores.get(k).and_then(f)), 1.4, col, true, true);
                thread += 1;
            }
        }
    }
}
