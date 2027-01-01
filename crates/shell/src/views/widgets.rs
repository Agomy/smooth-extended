//! The panels that open above the smaller islands.
use super::bar::*;
use super::light;
use crate::state::*;
use crate::tabs::Tile;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Count, Island, Showing, Units};
use smooth_core::date::{Date, DAY};
use smooth_core::drain::{Left, DAYS};
use smooth_core::feeds::air_level;
use smooth_core::gear::{self, Device, Kind as Gear};
use smooth_core::i18n::{capital, pair, plural, span, tr, weekday, weekday_short};
use smooth_core::parts;
use smooth_core::strain::reads_as;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::stats::{By, Core, Disk, Gpu};
use smooth_platform::wins::Win;

pub const PAD: f32 = 18.0;
const TOP: usize = 6;
/// The most that are asked for.
pub const LISTED: usize = 10;
/// How high a program is in its list, and what stands above them.
const ROW: f32 = 38.0;
const LIST_HEAD: f32 = 34.0;
/// A disk with what is read from it and written to it, and the note below the programs that do.
const DISK: f32 = 98.0;
const NOTE: f32 = 38.0;
const TRANSPORT: f32 = 44.0;
/// A device with a battery, and the switch below them.
const DEVICE: f32 = 50.0;
/// The same with the last days of its battery, and what is between two of them.
const DRAIN: f32 = 122.0;
const BETWEEN: f32 = 10.0;
const WARN: f32 = 58.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

/// How many windows of an app stand next to each other: not so many that they cover the icon at an upright bar.
pub fn abreast(st: &State, ctx: Ctx) -> usize {
    if st.cfg.bar.edge.upright() {
        (((ctx.w - crate::layout::strip(st, ctx.monitor) - 36.0) / 236.0) as usize).clamp(1, 4)
    } else {
        4
    }
}

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, WEATHER + forecast(st, max) as f32 * FORECAST),
        What::Windows(id) => {
            let (w, h) = super::tabs::size(st, ctx, id);
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (w, (h + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory => (340.0, (PAD * 2.0 + 30.0 + 92.0 + LIST_HEAD + (TOP + 1) as f32 * ROW).min(max)),
            Island::Cpu => (340.0, (PAD * 2.0 + 30.0 + 92.0 + cores_height(st) + LIST_HEAD + TOP as f32 * ROW).min(max)),
            Island::Gpu => (340.0, (PAD * 2.0 + 30.0 + 92.0 + CARD + st.stats.gpus.len().saturating_sub(1) as f32 * LINE + LIST_HEAD + TOP as f32 * ROW).min(max)),
            Island::Network => {
                let list = if st.stats.net_programs { 12.0 + LIST_HEAD + (TOP + 1) as f32 * ROW } else { 0.0 };
                (340.0, (PAD * 2.0 + 30.0 + 150.0 + 66.0 + list).min(max))
            }
            Island::Disk => (366.0, (PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * DISK + 52.0 + LIST_HEAD + TOP as f32 * ROW + NOTE).min(max)),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) }).min(max)),
            Island::Gear => {
                let (n, rest) = (st.gear.len() as f32, PAD * 2.0 + 34.0 + 10.0 + WARN);
                let tall = n * (DRAIN + BETWEEN) - BETWEEN;
                // Of very many there is only the list.
                let list = if n == 0.0 {
                    96.0
                } else if rest + tall <= max {
                    tall
                } else {
                    n * DEVICE
                };
                (360.0, (rest + list).min(max))
            }
            Island::Github => (400.0, 260.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Tray => super::quick::tray_size(st, ctx),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

pub fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

/// The same with ways to the Task Manager and the dashboard, for those who want to know more.
fn meter_title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    ui.icon_button(rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0), g::SPEED, tr("Task Manager"), Act::Url(smooth_platform::util::system("taskmgr.exe")));
    ui.icon_button(rect(a.right() - 56.0, a.y - 3.0, 30.0, 30.0), g::EXPAND, tr("Open the dashboard"), Act::Dash(true));
    let mut t = rect(a.x, a.y, a.w - 62.0, a.h);
    title(ui, &mut t, s, right);
    *a = rect(a.x, t.y, a.w, t.h);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, &Tile { win: w, tab: None }, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(Island::Tray) => return super::quick::tray_panel(ui),
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            meter_title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            shares(ui, &mut a, tr("in use"), s.mem_used, s.mem_total, By::Memory);
            top(ui, a, By::Memory, room(a.h, By::Memory, TOP));
        }
        Island::Cpu => {
            let up = if st.stats.uptime > 0 { tr("Up for {}").replace("{}", &span(st.stats.uptime)) } else { String::new() };
            meter_title(ui, &mut a, tr("Processor"), &up);
            lately(ui, &mut a, st.stats.cpu, &st.cpu);
            cores(ui, a.cut_top(cores_height(st)));
            top(ui, a, By::Cpu, room(a.h, By::Cpu, TOP));
        }
        Island::Gpu => {
            meter_title(ui, &mut a, tr("Graphics card"), "");
            let Some((g, others)) = st.stats.gpus.split_first() else {
                return ui.empty(a, g::INFO, tr("No graphics card found"), "");
            };
            lately(ui, &mut a, g.load, st.gpu.of(g.id));
            let r = a.cut_top(CARD);
            card(ui, rect(r.x, r.y - 4.0, r.w, r.h - 4.0), g);
            for g in others {
                let mut r = a.cut_top(LINE);
                ui.right(&percent(g.load), r.cut_right(48.0).offset(-14.0, 0.0), 12.0, 600, c.dim);
                ui.text(&g.name, r.inset(14.0, 0.0), 12.0, 400, c.dim);
            }
            top(ui, a, By::Gpu, room(a.h, By::Gpu, TOP));
        }
        Island::Network => {
            let bar = &st.cfg.bar;
            let name = if bar.adapter.is_empty() { &st.net.name } else { &st.stats.adapter };
            meter_title(ui, &mut a, tr("Network"), if name.is_empty() { tr("Not connected") } else { name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.second())] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(bar, peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.cut_top(66.0).columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.second())]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(bar, v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
            if st.stats.net_programs {
                a.cut_top(12.0);
                top(ui, a, By::Network, room(a.h, By::Network, TOP));
            }
        }
        Island::Disk => {
            meter_title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(DISK).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                ui.spot(r, &d.name(), 16.0, Act::Url(format!("{}:\\", d.letter)));
                disk(ui, &mut q, d);
                q.cut_top(10.0);
                for (r, (l, v, col)) in q.cut_top(20.0).columns(2, 10.0).into_iter().zip([(tr("Read"), d.read, c.accent), (tr("Write"), d.written, c.second())]) {
                    flow(ui, r, l, v, col);
                }
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
            a.cut_top(12.0);
            let note = a.cut_bottom(NOTE);
            top(ui, a, By::Disk, room(a.h, By::Disk, TOP));
            access_note(ui, note);
        }
        Island::Ai => limits(ui, a),
        Island::Gear => gear(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let n = st.tasks_on(ui.ctx.monitor).len().saturating_sub(ui.ctx.apps);
            ui.out.body = Some((ui.p.area().inset(12.0, 12.0), n.div_ceil(5) as f32 * 86.0));
        }
        _ => {}
    }
}

/// The apps there was no room for on the bar.
fn more_apps(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let tasks = st.tasks_on(ui.ctx.monitor);
    let mut a = ui.p.area();
    for row in tasks[ui.ctx.apps.min(tasks.len())..].chunks(5) {
        let mut line = a.cut_top(86.0);
        for t in row {
            let r = line.cut_left(84.0).inset(2.0, 2.0);
            let AppButton { name, act, menu, .. } = button(st, t);
            let badge = st.badge(t, smooth_core::config::Edge::Bottom);
            let s = ui.spot(r, &name, 14.0, act);
            s.alt = menu;
            if let Some(Badge::Notches { count, .. }) = badge.as_ref().filter(|_| st.cfg.bar.labels) {
                s.tip = (!count.is_empty()).then(|| format!("{name} · {count}"));
            }
            let icon = rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0);
            ui.picture(&IconRef::App(t.id.clone()), icon);
            if let Some(b) = badge {
                b.draw(ui.p, icon, b.place(icon));
            }
            ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
            if !t.windows.is_empty() {
                let col = if st.alert(t) { c.warn } else { c.accent };
                ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
            }
        }
    }
}

/// The name of a disk, how much of it is free, and how full it is.
pub fn disk(ui: &mut Ui, a: &mut Rect, d: &Disk) {
    let mut t = a.cut_top(20.0);
    t.cut_right(super::space::button(ui, t, d));
    let says = format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free)));
    ui.right(&says, t.cut_right(ui.p.measure(&says, 12.0, 400) + 6.0), 12.0, 400, ui.c.dim);
    ui.text(&d.name(), t, 13.0, 600, ui.c.text);
    a.cut_top(5.0);
    level(ui, a.cut_top(7.0), 1.0 - part(d.free, d.total));
}
/// One direction of something that flows, in one line, with the colour of its curve.
pub fn flow(ui: &mut Ui, r: Rect, name: &str, v: f64, col: Color) {
    ui.p.circle(r.x + 4.0, r.cy(), 4.0, col);
    let w = ui.p.measure(name, 12.0, 400) + 22.0;
    ui.text(name, rect(r.x + 14.0, r.y, w - 14.0, r.h), 12.0, 400, ui.c.dim);
    ui.text(&speed(&ui.st.cfg.bar, v), rect(r.x + w, r.y, r.w - w, r.h), 13.0, 600, ui.c.text);
}
/// What the list of programs by their reading and writing leaves open.
pub fn access_note(ui: &mut Ui, r: Rect) {
    ui.para(tr("Includes the cache and what programs exchange with each other"), rect(r.x, r.y + 6.0, r.w, r.h - 6.0), 11.5, ui.c.faint);
}

/// The place of the graphics card that is shown.
const CARD: f32 = 84.0;
fn card(ui: &mut Ui, r: Rect, g: &Gpu) {
    let c = ui.c;
    ui.card(r);
    let mut q = r.inset(14.0, 10.0);
    let mut t = q.cut_top(20.0);
    if let Some(v) = g.celsius {
        ui.right(&temperature(ui.st, v), t.cut_right(60.0), 13.0, 600, load_ink(&c, v / 100.0, c.text));
    }
    ui.text(&g.name, t, 13.0, 600, c.text);
    t = q.cut_top(20.0);
    ui.right(&format!("{} / {}", bytes(g.used), bytes(g.total)), t.cut_right(150.0), 12.0, 400, c.dim);
    ui.text(tr("Video memory"), t, 12.0, 400, c.dim);
    level(ui, rect(q.x, q.y + 5.0, q.w, 7.0), part(g.used, g.total));
}
fn level(ui: &Ui, r: Rect, v: f32) {
    light::beam(ui, r, v, load_color(&ui.c, v));
}
/// A load now, and how it was in the last minute.
fn lately(ui: &mut Ui, a: &mut Rect, load: f32, loads: &std::collections::VecDeque<f32>) {
    let mut r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    r = r.inset(14.0, 12.0);
    ui.text(&percent(load), r.cut_left(86.0), 26.0, 600, load_ink(&ui.c, load, ui.c.text));
    curve(ui, r, loads, 60, 2.0);
}
/// The colour of a program in the picture of the memory.
fn part_color(st: &State, c: &Palette, exe: &str, by: By) -> Color {
    let (colours, other) = c.parts();
    st.lists.get(&by).and_then(|l| l.colours.of(exe)).and_then(|n| colours.get(n).copied()).unwrap_or(other)
}
/// How many programs a list of this height shows, below its title and above what is left.
pub fn room(h: f32, by: By, most: usize) -> usize {
    let rest = matches!(by, By::Memory | By::Network) as usize;
    (((h - LIST_HEAD + 1.0) / ROW) as usize).saturating_sub(rest).min(if by == By::Memory { TOP } else { most })
}
/// The memory in use that belongs to no program of the list.
fn everything_else(st: &State, used: u64, by: By, n: usize) -> u64 {
    parts::rest(used, st.list(by).iter().take(n).map(|p| p.memory))
}
/// The traffic that belongs to no program of the list, over the same time as theirs.
fn other_traffic(st: &State, n: usize) -> f64 {
    let last: Vec<f64> = st.traffic.iter().rev().take(3).map(|t| (t.0 + t.1) as f64).collect();
    let all = last.iter().sum::<f64>() / last.len().max(1) as f64;
    (all - st.list(By::Network).iter().take(n).map(|p| p.traffic as f64).sum::<f64>()).max(0.0)
}
/// The memory as a bar: a part for each program of the list, in its order, then everything else. What is left empty is free.
fn shares(ui: &mut Ui, a: &mut Rect, says: &str, used: u64, total: u64, by: By) {
    let c = ui.c;
    let v = part(used, total);
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let q = r.inset(16.0, 0.0);
    let s = percent(v);
    let w = ui.p.measure(&s, 26.0, 600) + 8.0;
    // The parts keep their colours, so this is what turns yellow and red.
    ui.text(&s, rect(q.x, q.y + 11.0, w, 32.0), 26.0, 600, load_ink(&c, v, c.text));
    ui.text(says, rect(q.x + w, q.y + 20.0, q.w - w, 18.0), 12.5, 400, c.dim);
    parts_bar(ui, rect(q.x, r.bottom() - 27.0, q.w, 13.0), used, total, by, TOP);
}
/// Only that bar, with `n` programs.
pub fn parts_bar(ui: &mut Ui, b: Rect, used: u64, total: u64, by: By, n: usize) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(b, 4.0, c.track);
    let programs = st.list(by).iter().take(n).map(|p| (p.memory, part_color(st, &c, &p.exe, by)));
    let mut x = b.x;
    for (n, col) in programs.chain([(everything_else(st, used, by, n), c.parts().1)]) {
        let w = b.w * n as f32 / total.max(1) as f32;
        // A gap between two parts, but nothing disappears in it.
        let p = rect(x, b.y, (w - 1.0).max(1.0).min(b.right() - x), b.h);
        if x == b.x {
            ui.p.fill(p, 4.0, col);
            ui.p.fill(rect(p.x + p.w / 2.0, p.y, p.w / 2.0, p.h), 0.0, col);
        } else {
            ui.p.fill(p, 0.0, col);
        }
        x += w;
    }
}

/// Small loads with a digit after the point, or everything would be 0%.
pub fn share(v: f32) -> String {
    let p = v * 100.0;
    smooth_core::i18n::percent(if p < 9.95 { tenths(p as f64) } else { format!("{p:.0}") })
}
/// How many cores stand side by side, and how high each is. Of many there is only the curve.
fn cores_grid(n: usize) -> (usize, f32) {
    match n {
        0..=16 => (4, 42.0),
        17..=32 => (8, 26.0),
        _ => (12, 18.0),
    }
}
/// The colours of the two curves are explained only where there are two.
fn cores_legend(st: &State) -> f32 {
    let two = st.cores.iter().any(|c| c.back().is_some_and(|c| c.second.is_some()));
    if two {
        22.0
    } else {
        0.0
    }
}
fn cores_height(st: &State) -> f32 {
    let n = st.cores.len();
    let (cols, h) = cores_grid(n);
    match n.div_ceil(cols) {
        0 => 0.0,
        rows => cores_legend(st) + rows as f32 * (h + 6.0) + 6.0,
    }
}
/// A small curve for each thread of each core. They keep their colours under load, or they could not be told apart; only the number turns red.
fn cores(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (cols, h) = cores_grid(st.cores.len());
    let mut legend = a.cut_top(cores_legend(st));
    if legend.h > 0.0 {
        legend = rect(legend.x + 4.0, legend.y, legend.w - 4.0, 16.0);
        for (n, col) in [("1", c.accent), ("2", c.second())] {
            let s = tr("Thread {}").replace("{}", n);
            let r = legend.cut_left(ui.p.measure(&s, 11.0, 400) + 26.0);
            ui.p.circle(r.x + 4.0, r.cy(), 3.0, col);
            ui.text(&s, rect(r.x + 12.0, r.y, r.w - 12.0, r.h), 11.0, 400, c.dim);
        }
    }
    for (n, row) in st.cores.chunks(cols).enumerate() {
        let places = a.cut_top(h).columns(cols, 6.0);
        a.cut_top(6.0);
        for (i, (r, all)) in places.into_iter().zip(row).enumerate() {
            let now = all.back().copied().unwrap_or_default();
            ui.p.fill(r, 8.0, c.card);
            let past = |of: fn(&Core) -> f32| {
                let mut v = vec![0.0; 60usize.saturating_sub(all.len())];
                v.extend(all.iter().map(of));
                v
            };
            let mut curve = r.inset(6.0, 5.0);
            if cols == 4 {
                curve.cut_top(12.0);
            }
            ui.p.chart(curve, &past(|c| c.first), 1.3, c.accent, true);
            if now.second.is_some() {
                ui.p.chart(curve, &past(|c| c.second.unwrap_or(0.0)), 1.1, c.second(), false);
            }
            if cols == 4 {
                let t = rect(r.x + 7.0, r.y + 3.0, r.w - 14.0, 13.0);
                ui.text(&(n * cols + i + 1).to_string(), t, 9.5, 600, c.faint);
                let v = now.load();
                ui.right(&percent(v), t, 9.5, 600, load_ink(&c, v, c.dim));
            }
        }
    }
}
/// The first `n` programs of a list.
pub fn top(ui: &mut Ui, a: Rect, by: By, n: usize) {
    list(ui, a, by, n, false);
}
/// The same with the threads of each, which the dashboard shows when one points at it.
pub fn top_threads(ui: &mut Ui, a: Rect, n: usize) {
    list(ui, a, By::Cpu, n, true);
}
fn list(ui: &mut Ui, mut a: Rect, by: By, n: usize, threads: bool) {
    let (st, c) = (ui.st, ui.c);
    let (memory, network) = (by == By::Memory, by == By::Network);
    let title = match by {
        By::Memory => tr("Takes the most memory"),
        By::Cpu => tr("Works the hardest"),
        By::Gpu => tr("Uses it the most"),
        By::Network => tr("Moves the most data"),
        By::Disk => tr("Reads and writes the most"),
    };
    let head = a.cut_top(28.0);
    ui.text(title, head, 12.5, 600, c.dim);
    if network {
        // One number for both ways.
        ui.right("↓ + ↑", head, 12.5, 400, c.faint);
    }
    a.cut_top(6.0);
    let flows = |v: f32| speed(&st.cfg.bar, v as f64);
    for p in st.list(by).iter().take(n) {
        let mut r = a.cut_top(ROW);
        let name = st.app_name(&p.exe);
        let all = rect(a.x - 8.0, r.y, a.w + 16.0, r.h);
        if memory {
            // The parts of what the bar above shows.
            ui.p.circle(r.x + 4.0, r.cy(), 4.0, part_color(st, &c, &p.exe, by));
            r.cut_left(17.0);
        }
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        let says = match by {
            By::Memory => bytes(p.memory),
            By::Cpu => share(p.cpu),
            By::Gpu => share(p.gpu),
            By::Network => flows(p.traffic),
            By::Disk => flows(p.read + p.written),
        };
        let menu = super::menu::program(p);
        if threads || menu.is_some() {
            let menu = menu.unwrap_or(Act::None);
            let act = st.windows_of_program(p).first().map_or(menu.clone(), |w| Act::Window(*w));
            let s = ui.spot(all, &name, 11.0, act);
            (s.alt, s.detail) = (menu, says.clone());
            s.about = threads.then(|| p.exe.clone());
        }
        ui.right(&says, r.cut_right(74.0), 12.5, 600, c.text);
        let mut low = rect(r.x, r.y + 19.0, r.w, 15.0);
        let two = rect(r.x, r.y + 2.0, r.w, 18.0);
        // The share of the whole processor says little about a program that cannot spread its work.
        let used = p.cpu * st.stats.threads as f32;
        if by == By::Cpu && (used >= if threads { 0.05 } else { 0.95 } || p.work.full > 0) {
            let s = tr("≈ {} threads").replace("{}", &tenths(used as f64));
            ui.text(&s, low.cut_left(ui.p.measure(&s, 11.0, 400) + 8.0), 11.0, 400, c.dim);
            if p.work.full > 0 {
                ui.text(&tr("{} at the limit").replace("{}", &p.work.full.to_string()), low, 11.0, 600, c.warn);
            }
            r = two;
        }
        if by == By::Disk {
            let s = tr("{} read · {} written").replacen("{}", &flows(p.read), 1).replacen("{}", &flows(p.written), 1);
            ui.text(&s, low, 11.0, 400, c.dim);
            r = two;
        }
        ui.text(&name, r, 13.0, 400, c.text);
    }
    let rest = match by {
        By::Memory => bytes(everything_else(st, st.stats.mem_used, by, n)),
        By::Network => speed(&st.cfg.bar, other_traffic(st, n)),
        _ => return,
    };
    if !st.list(by).is_empty() {
        let mut r = a.cut_top(ROW);
        if memory {
            ui.p.circle(r.x + 4.0, r.cy(), 4.0, c.parts().1);
            r.cut_left(17.0);
        }
        r.cut_left(36.0);
        ui.right(&rest, r.cut_right(74.0), 12.5, 600, c.dim);
        ui.text(tr("Everything else"), r, 13.0, 400, c.dim);
    }
}

/// All but the days, and one of them.
const WEATHER: f32 = PAD * 2.0 + 64.0 + 8.0 + 46.0 + 10.0 + 92.0 + 10.0;
const FORECAST: f32 = 27.0;
fn forecast(st: &State, max: f32) -> usize {
    st.weather.as_ref().map_or(0, |w| w.days.len()).min(((max - WEATHER) / FORECAST) as usize)
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let fahrenheit = st.cfg.weather.units == Units::Fahrenheit;
    let mut facts = vec![
        (tr("Feels like"), degrees(st, w.feels), c.dim),
        (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h")), c.dim),
        (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()), c.dim),
        (tr("UV index"), w.days.first().and_then(|d| d.uv).map_or("–".into(), |v| format!("{v:.0}")), c.dim),
    ];
    facts.extend(w.sun().map(|(rises, at)| (if rises { tr("Sunrise") } else { tr("Sunset") }, st.clock(at), c.dim)));
    if let Some(v) = w.air.map(|v| v[fahrenheit as usize]) {
        let (word, col) = [(tr("good"), c.dim), (tr("moderate"), c.dim), (tr("poor"), c.warn), (tr("very poor"), c.warn)][air_level(v, fahrenheit)];
        facts.push((tr("Air"), format!("{v:.0} {word}"), col));
    }
    // The longest of each column decides how wide it is.
    let wide = |ui: &Ui, n: usize| facts.iter().skip(n).step_by(3).map(|(l, v, _)| ui.p.measure(l, 12.0, 400) + 5.0 + ui.p.measure(v, 12.0, 600)).fold(0.0, f32::max).ceil() + 1.0;
    let cols = [0, 1, 2].map(|n| wide(ui, n));
    let gap = ((a.w - cols.iter().sum::<f32>()) / 2.0).clamp(6.0, 40.0);
    for row in facts.chunks(3) {
        let mut line = a.cut_top(23.0);
        for ((l, v, col), w) in row.iter().zip(cols) {
            let mut r = line.cut_left(w);
            line.cut_left(gap);
            let lw = ui.p.measure(l, 12.0, 400) + 5.0;
            ui.text(l, r.cut_left(lw), 12.0, 400, c.faint);
            ui.text(v, r, 12.0, 600, *col);
        }
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    // `10:00 p. m.` is wider than a column.
    let size = 10.8 * ((hours.w - 16.0) / 7.0 / (ui.p.measure(&st.clock(22 * 60), 10.8, 400) + 5.0)).min(1.0);
    let chance = |rain: f32| if rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() };
    for (r, h) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours(st.forecast)) {
        ui.center(&st.clock(h.hour as i64 * 60), rect(r.x, r.y, r.w, 16.0), size, 400, c.faint);
        ui.p.text(sky_glyph(h.sky, h.light), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, h.temp), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&chance(h.rain), rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let shown = &w.days[..((a.h / FORECAST + 0.5) as usize).min(w.days.len())];
    let (lo, hi) = shown.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.low), m.1.max(d.high)));
    for (n, d) in shown.iter().enumerate() {
        let mut r = a.cut_top(FORECAST);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.date.weekday())) };
        let row = rect(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
        if n == st.forecast {
            ui.plate(row, 9.0, c.card);
        }
        ui.spot(row, &name, 9.0, Act::Forecast(n)).role = Role::Radio(n == st.forecast);
        ui.text(&name, r.cut_left(106.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(d.sky, true), r.cut_left(28.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&chance(d.rain), r.cut_left(36.0), 11.5, 400, c.accent);
        ui.right(&degrees(st, d.low), r.cut_left(36.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, d.high), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        light::run(ui, rect(b.x + b.w * (d.low - lo) / k, b.y, (b.w * (d.high - d.low) / k).max(5.0), 5.0), &[(0.0, c.accent), (1.0, c.warn)]);
    }
}
pub fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Showing::Hidden).map(|x| x.0)
}
const GAP: f32 = 10.0;
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// Two limits side by side.
const PAIR: f32 = 32.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().map(|w| w.current(now)).filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| pair(window_name(&w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8 + p.balance.is_some() as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE
}
/// The accounts of the panel by service.
fn groups(st: &State) -> Vec<Vec<&Plan>> {
    let mut all: Vec<Vec<&Plan>> = vec![];
    for p in plans(st) {
        match all.iter_mut().find(|g| g[0].maker == p.maker) {
            Some(g) => g.push(p),
            None => all.push(vec![p]),
        }
    }
    all
}
/// An account that is alone and called like its service needs no line for its name.
fn named(group: &[&Plan]) -> bool {
    group.len() > 1 || group[0].name != group[0].maker
}
const NEXT: f32 = 8.0;
fn group_height(group: &[&Plan]) -> f32 {
    let line = if named(group) { LINE } else { 0.0 };
    26.0 + HEAD + group.iter().map(|p| line + p.windows.len().div_ceil(2) as f32 * PAIR + NEXT).sum::<f32>() - NEXT
}
fn plans_height(st: &State) -> f32 {
    // The scroll extent and the space reserved by size() must agree. A gap
    // belongs between cards, never after the last one.
    let now = utc(st);
    let all: Vec<f32> = if st.cfg.ai.grouped { groups(st).iter().map(|g| group_height(g)).collect() } else { plans(st).map(|p| plan_height(p, now)).collect() };
    all.iter().sum::<f32>() + GAP * all.len().saturating_sub(1) as f32
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
/// The card of a service, with its icon. What is left of its first line, and what is below.
fn service(ui: &mut Ui, r: Rect, maker: &str) -> (Rect, Rect) {
    let st = ui.st;
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None if super::marks::known(maker).is_some() => super::marks::draw(ui.p, maker, icon.center(18.0, 18.0), ui.c.text),
        None => letter(ui.p, &ui.c, maker, icon),
    }
    h.cut_left(9.0);
    (h, q)
}
fn old(p: &Plan, now: i64) -> Option<String> {
    (now - p.seen > 1800).then(|| tr("Last seen {} ago").replace("{}", &span(now - p.seen)))
}
/// How full a limit is, and where an even pace would be by now.
fn limit_bar(ui: &Ui, bar: Rect, w: &Window) {
    let (c, v, ai) = (&ui.c, w.used / 100.0, &ui.st.cfg.ai);
    light::beam_on(ui, bar, ai.shown(v), load_color(c, v), load_track(c, v));
    if let Some(g) = w.gone(utc(ui.st)) {
        let x = bar.x + bar.w * ai.shown(g);
        ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, bar.h + 4.0), 1.0, c.text.alpha(0.55));
    }
}
fn group(ui: &mut Ui, r: Rect, group: &[&Plan]) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let (mut head, mut q) = service(ui, r, &group[0].maker);
    let named = named(group);
    if !named {
        rest(ui, &mut head, group[0], 14.0);
    }
    ui.text(&group[0].maker, head, 14.0, 600, c.text);
    for p in group {
        if named {
            let mut l = q.cut_top(LINE);
            rest(ui, &mut l, p, 13.0);
            ui.text(&p.name, l, 13.0, 600, c.text);
        }
        for pair in p.windows.chunks(2) {
            for (w, r) in pair.iter().zip(q.cut_top(PAIR).columns(2, 14.0)) {
                let w = w.current(now);
                let v = w.used / 100.0;
                let mut t = rect(r.x, r.y, r.w, 20.0);
                // There is no room to say when it will be over, only that it will be too early.
                let col = load_ink(&c, v, w.runs_out(now).map_or(c.text, |_| c.warn));
                ui.right(&percent(st.cfg.ai.shown(v)), t.cut_right(40.0), 12.5, 600, col);
                let name = window_name(&w);
                let long = ui.p.measure(&name, 12.5, 400) + 6.0;
                ui.text(&name, t.cut_left(long), 12.5, 400, c.dim);
                // Of a limit on spending the sum says more than the time.
                let more = w.money(st.cfg.ai.shown(v)).map(|m| m.text()).or_else(|| (w.resets_at > now).then(|| span(w.resets_at - now)));
                ui.text(&more.unwrap_or_default(), t, 12.0, 400, c.faint);
                limit_bar(ui, rect(r.x, r.y + 22.0, r.w, 5.0), &w);
            }
        }
        q.cut_top(NEXT);
    }
}
/// What there is to say about an account besides its limits, at the end of its line, as far as its name leaves room.
fn rest(ui: &Ui, line: &mut Rect, p: &Plan, size: f32) {
    let name = ui.p.measure(&p.name, size, 600) + 8.0;
    let c = &ui.c;
    let balance = p.balance.as_ref().map(|b| (b.text(), if b.amount > 0.0 { c.text } else { c.bad }));
    let spare = (p.spare > 0).then(|| (plural(p.spare as u64, "reset left to use", "resets left to use"), c.dim));
    for (t, col) in [balance, spare, old(p, utc(ui.st)).map(|t| (t, c.faint))].into_iter().flatten() {
        let w = ui.p.measure(&t, 12.0, 400) + 4.0;
        if line.w < name + w {
            break;
        }
        ui.right(&t, line.cut_right(w), 12.0, 400, col);
        line.cut_right(8.0);
    }
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let (mut h, mut q) = service(ui, r, &p.maker);
    if let Some(old) = old(p, now) {
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, load_ink(&c, v, c.text));
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        let name = window_name(&w);
        let long = ui.p.measure(&name, 13.0, 400) + 8.0;
        ui.text(&name, t.cut_left(long), 13.0, 400, c.dim);
        if let Some(m) = w.money(shown) {
            ui.text(&words(&st.cfg.ai).replace("{}", &m.text()), t, 12.0, 400, c.faint);
        }
        limit_bar(ui, rect(l.x, l.y + 5.0, l.w, 7.0), &w);
    }
    if let Some(b) = &p.balance {
        let mut l = q.cut_top(LINE);
        let b = (b.text(), if b.amount > 0.0 { c.text } else { c.bad });
        let w = ui.p.measure(&b.0, 13.0, 600) + 4.0;
        ui.right(&b.0, l.cut_right(w), 13.0, 600, b.1);
        ui.text(tr("Balance"), l, 13.0, 400, c.dim);
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    let profile = Act::Url(format!("https://github.com/{user}"));
    if !user.is_empty() {
        // Also the way to see whether the name is right, as long as there is nothing else.
        let w = ui.p.measure(user, 12.5, 400) + 16.0;
        ui.spot(rect(a.right() + 8.0 - w, a.y, w, 24.0), tr("Open profile"), 8.0, profile.clone());
    }
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(4, 8.0);
    let days = |n| plural(n, "day", "days");
    for (r, (l, v)) in row.into_iter().zip([(tr("Today").into(), sum(1)), (days(7), sum(7)), (days(30), sum(30)), (tr("Streak").into(), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 11.0, r.y + 7.0, r.w - 14.0, 24.0), 18.0, 600, c.text);
        ui.text(&l, rect(r.x + 11.0, r.y + 31.0, r.w - 14.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.first_day()).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, profile).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => st.long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.first_day());
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.plate(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &pair(weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// Whether it is this window that plays. Windows only names the program, so of several it is the one with the song in its title.
pub fn plays(st: &State, id: &str, w: &Win) -> bool {
    st.owner.values().filter(|o| *o == id).count() < 2 || st.track.as_ref().is_some_and(|t| smooth_core::tasks::names(&w.title, &t.title))
}

/// All windows of one app, as live pictures, and the tabs in them.
fn app_windows(ui: &mut Ui, id: &str) {
    let st = ui.st;
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    super::tabs::draw(ui, id, area.h, player);
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
pub fn preview(ui: &mut Ui, tile: &Tile, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), tile.title()), tile.close()).tip = None;
    }
    ui.text(tile.title(), h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    picture(ui, tile, shot, player);
}
/// What it looks like, live if that is possible.
pub fn picture(ui: &mut Ui, tile: &Tile, shot: Rect, player: Option<&Player>) {
    let w = tile.win;
    if shot.h <= 0.0 {
        return;
    }
    ui.plate(shot, 9.0, ui.c.card);
    if let Some(tab) = tile.tab.filter(|t| !t.front) {
        return match (ui.st.tabs.pictures.get(&tab.id), ui.st.owner.get(&w.hwnd)) {
            (Some(b), _) => {
                let k = (shot.w / b.w as f32).min(shot.h / b.h as f32);
                ui.p.image(b, shot.center(b.w as f32 * k, b.h as f32 * k), 9.0, 1.0);
            }
            (None, Some(id)) => ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0)),
            _ => {}
        };
    }
    if w.minimized {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.wash(shot, 9.0, tint, 0.08);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        // The window manager keeps the last picture of it, which covers this. One that was never open has none.
        if let Some(id) = ui.st.owner.get(&w.hwnd) {
            ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
        }
    }
    ui.out.thumbs.push((w.hwnd, shot));
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        if st.cfg.ai.grouped {
            for g in groups(st) {
                group(ui, a.cut_top(group_height(&g)), &g);
                a.cut_top(GAP);
            }
            return;
        }
        let all: Vec<_> = plans(st).cloned().collect();
        let now = utc(st);
        for (i, p) in all.iter().enumerate() {
            if i > 0 {
                a.cut_top(GAP);
            }
            plan(ui, a.cut_top(plan_height(p, now)), p);
        }
        return;
    }
    if *w == What::Widget(Island::Apps) {
        return more_apps(ui);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.plate(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

/// How far back the batteries go.
pub fn days() -> String {
    plural(DAYS as u64, "day", "days")
}
/// How long a battery will last, or how long it takes until it is full.
pub fn lasts(st: &State, d: &Device) -> Option<String> {
    if d.charge.charging {
        let m = smooth_core::refill::rough(st.drain.full(d, utc(st))?);
        let time = if m < 60 { plural(m, "minute", "minutes") } else { smooth_core::i18n::span(m as i64 * 60) };
        return Some(tr("Full in about {}").replace("{}", &time));
    }
    d.charge.percent?;
    let time = match st.drain.left(d) {
        None => return Some(tr("Working out how long it lasts").into()),
        Some(Left::Hours(n)) => plural(n, "hour", "hours"),
        Some(Left::Days(n)) => plural(n, "day", "days"),
    };
    Some(tr("Lasts about {} more").replace("{}", &time))
}
/// The battery of a device in the last days. Where nobody knows, dashes lead from one part to the next.
pub fn drain(ui: &Ui, r: Rect, d: &Device) {
    let c = ui.c;
    for k in [0.0, 0.5, 1.0] {
        ui.p.fill(rect(r.x, (r.y + r.h * k).round(), r.w, 1.0), 0.0, c.track.alpha(c.track.a * 0.5));
    }
    let runs = ui.st.drain.curve(&d.name, utc(ui.st));
    for p in runs.windows(2) {
        let (Some(a), Some(b)) = (p[0].levels.last(), p[1].levels.first()) else { continue };
        let w = (p[1].from - p[0].to) * r.w;
        let n = ((w + 3.0) / 7.0).round().max(1.0);
        let at = |k: f32| a + (b - a) * k;
        for i in 0..n as usize {
            let (k, l) = (i as f32 / n, (i as f32 + 0.57) / n);
            ui.p.chart(rect(r.x + p[0].to * r.w + k * w, r.y, (l - k) * w, r.h), &[at(k), at(l)], 1.2, c.dim, false);
        }
    }
    // As the ring of the device: what stands out is that it was low.
    let bands = [(0.0, c.bad), (reads_as(gear::EMPTY as f32), c.warn), (reads_as(gear::LOW as f32), c.accent)];
    for p in &runs {
        // One look alone would be too short to see.
        let w = ((p.to - p.from) * r.w).max(2.0);
        let last = p.levels.len().saturating_sub(1).max(1) as f32;
        let all: Vec<_> = p.levels.iter().enumerate().map(|(i, v)| (i as f32 / last, *v)).collect();
        ui.p.chart_at(rect((r.x + p.from * r.w).min(r.right() - w), r.y, w, r.h), &all, 1.8, &bands, true);
    }
}

/// The devices with a battery, and which of them are on the bar.
fn gear(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, tr("Devices"), &if st.gear.is_empty() { String::new() } else { days() });
    a.cut_top(4.0);
    let foot = a.cut_bottom(WARN);
    a.cut_bottom(10.0);
    if st.gear.is_empty() {
        ui.empty(a, g::BATTERY[5], tr("No device with a battery"), tr("None that is on and says how full it is"));
    }
    let tall = st.gear.len() as f32 * (DRAIN + BETWEEN) - BETWEEN <= a.h + 0.1;
    let room = if tall { st.gear.len() } else { (a.h / DEVICE + 0.01) as usize };
    for d in st.gear.iter().take(room) {
        let mut r = if tall {
            let card = a.cut_top(DRAIN);
            a.cut_top(BETWEEN);
            ui.card(card);
            let mut q = card.inset(12.0, 4.0);
            let r = q.cut_top(DEVICE);
            q.cut_bottom(4.0);
            let t = q.cut_bottom(16.0);
            ui.text(&tr("{} days ago").replace("{}", &DAYS.to_string()), t, 11.0, 400, c.dim);
            ui.right(tr("now"), t, 11.0, 400, c.dim);
            q.cut_bottom(3.0);
            drain(ui, q, d);
            r
        } else {
            a.cut_top(DEVICE)
        };
        battery_ring(ui, r.cut_left(36.0), d, 15.0);
        r.cut_left(12.0);
        let on = !st.cfg.gear.hidden.contains(&d.name);
        let eye = r.cut_right(30.0).center(30.0, 30.0);
        let name = d.name.clone();
        let act = Act::Set(std::rc::Rc::new(move |c| if on { c.gear.hidden.push(name.clone()) } else { c.gear.hidden.retain(|n| *n != name) }));
        let says = if on { tr("Hide from the bar") } else { tr("Show on the bar") };
        let s = ui.icon_button(eye, if on { g::SEE } else { g::HIDE }, says, act);
        (s.tip, s.detail) = (Some(says.into()), d.name.clone());
        r.cut_right(8.0);
        // Then the line below says that it is charged.
        if d.charge.percent.is_some() {
            let v = charge(d);
            ui.right(&v, r.cut_right(ui.p.measure(&v, 14.0, 600) + 4.0), 14.0, 600, c.text);
        }
        let kind = match d.kind {
            Gear::Mouse => tr("Mouse"),
            Gear::Keyboard => tr("Keyboard"),
            Gear::Headset => tr("Headset"),
            Gear::Earbuds => tr("Earbuds"),
            Gear::Gamepad => tr("Controller"),
            Gear::Speaker | Gear::Phone | Gear::Other => "",
        };
        let more = [kind, if d.bluetooth { "Bluetooth" } else { "" }, if d.charge.charging { tr("Charging") } else { "" }, if d.charge.guessed && !d.charge.charging { tr("estimated") } else { "" }];
        let more: Vec<_> = more.into_iter().filter(|s| !s.is_empty()).collect();
        ui.text(&d.name, rect(r.x, r.cy() - 19.0, r.w, 20.0), 13.5, 600, c.text);
        let below = lasts(st, d).filter(|_| tall || d.charge.charging).unwrap_or_else(|| more.join(" · "));
        ui.text(&below, rect(r.x, r.cy() + 1.0, r.w, 17.0), 12.0, 400, c.dim);
    }
    ui.card(foot);
    let label = tr("Tell me when a battery is low");
    let w = foot.w - 14.0 * 2.0 - 52.0;
    ui.text(label, rect(foot.x + 14.0, foot.y + 10.0, w, 20.0), 13.0, 400, c.text);
    let below = tr("Once, below {}").replace("{}", &smooth_core::i18n::percent(smooth_core::gear::LOW));
    ui.text(&below, rect(foot.x + 14.0, foot.y + 30.0, w, 17.0), 12.0, 400, c.dim);
    ui.toggle(foot, 14.0, 16.0, st.cfg.gear.warn, label, Act::Set(std::rc::Rc::new(|c| c.gear.warn ^= true)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Easel;
    use smooth_core::feeds::{Day, Sky, Weather};
    use smooth_platform::wins::Win;

    #[test]
    fn limits_fit_the_last_warning_and_scroll_only_at_the_screen_edge() {
        let mut st = example();
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let panel = What::Widget(Island::Ai);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + 210.0);
        for i in 1..=5 {
            let w = Window { used: 87.0, resets_at: utc(&st) + 4000, length: 7200, ..Default::default() };
            st.accounts.push(Plan { id: i.to_string(), windows: vec![w], spare: 1, ..Default::default() });
            let cards = i as f32 * (26.0 + HEAD + LIMIT + 2.0 * LINE) + (i - 1) as f32 * GAP;
            assert_eq!(plans_height(&st), cards);
            assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + cards);
        }
        assert_eq!(size(&st, Ctx { h: 520.0, ..ctx }, &panel).1, 430.0);
        st.cfg.ai.accounts.insert("5".into(), Showing::Hidden);
        assert_eq!(plans(&st).count(), 4);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + plans_height(&st));
    }

    #[test]
    fn accounts_of_one_service_share_a_card() {
        let mut st = example();
        st.cfg.ai.grouped = true;
        let plan = |name: &str, maker: &str, n| Plan { id: name.into(), name: name.into(), maker: maker.into(), windows: vec![Window::default(); n], ..Default::default() };
        st.accounts = vec![plan("Claude", "Claude", 3), plan("Codex", "Codex", 2), plan("Claude work", "Claude", 2)];
        assert_eq!(groups(&st).iter().map(|g| (g[0].maker.as_str(), g.len(), named(g))).collect::<Vec<_>>(), [("Claude", 2, true), ("Codex", 1, false)]);
        assert_eq!(plans_height(&st), 2.0 * (26.0 + HEAD) + GAP + 2.0 * LINE + 4.0 * PAIR + NEXT);
    }

    #[test]
    fn the_weather_fits_and_each_day_can_be_chosen() {
        let easel = Easel::new();
        let mut st = example();
        let first = Date::new(2026, 12, 24);
        let day = |i| Day { date: first.add(i), low: -20.0, high: 30.0, sky: Sky::Rain, rain: 100.0, uv: None, sun: None };
        let days: Vec<_> = (0..7).map(day).collect();
        st.weather = Some(Weather { at: (first, 0), temp: 1.0, feels: 1.0, wind: 1.0, humidity: 1.0, sky: Sky::Rain, day: true, air: None, hours: vec![], days });
        for (h, n) in [(1080.0, 7), (540.0, 6), (480.0, 4)] {
            let ctx = Ctx { apps: 10, monitor: 1, w: 960.0, h };
            let (w, tall) = size(&st, ctx, &What::Weather);
            let days: Vec<_> = easel.draw(&st, ctx, (w, tall), |ui| draw(ui, &What::Weather)).spots.into_iter().filter(|s| matches!(s.act, Act::Forecast(_))).collect();
            assert_eq!(days.len(), n, "on {h}");
            assert!(tall <= h - 90.0 && days.iter().all(|d| d.r.bottom() <= tall - PAD + 1.0));
        }
    }

    #[test]
    fn previews_of_windows_leave_the_icons_of_an_upright_bar_free() {
        use smooth_core::config::Edge;
        let mut st = example();
        for hwnd in 10..16 {
            st.owner.insert(hwnd, "Player".into());
            st.wins.push(Win { hwnd, ..st.wins[0].clone() });
        }
        let what = What::Windows("Player".into());
        for (w, cols) in [(1920.0, 4), (1080.0, 4), (900.0, 3), (720.0, 2), (400.0, 1)] {
            let ctx = Ctx { apps: 10, monitor: 1, w, h: 1920.0 };
            for (edge, off) in [(Edge::Left, 12.0), (Edge::Right, w - 12.0 - 38.0)] {
                st.cfg.bar.edge = edge;
                let s = size(&st, ctx, &what);
                assert_eq!(s.0, cols as f32 * 236.0 + 20.0, "on {w}");
                let (icon, r) = (rect(off, 900.0, 38.0, 38.0), crate::layout::above(&st, ctx, rect(off, 900.0, 38.0, 38.0), s, 10.0));
                assert!(r.x >= icon.right() || r.right() <= icon.x, "{edge:?} on {w}: {r:?}");
            }
        }
        st.cfg.bar.edge = Edge::Bottom;
        assert_eq!(size(&st, Ctx { apps: 10, monitor: 1, w: 720.0, h: 1280.0 }, &what).0, 4.0 * 236.0 + 20.0);
    }

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn whole_numbers_have_no_zero_behind_them() {
        assert_eq!([80 << 20, 900 << 20, 3 << 29, 16 << 30].map(bytes), ["80 MB", "900 MB", "1.5 GB", "16 GB"]);
        assert_eq!([0.0, 0.004, 0.06, 0.0999, 0.12].map(share), ["0%", "0.4%", "6%", "10%", "12%"]);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }

    #[test]
    fn minimized_windows_have_a_picture_too_unless_they_play() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let ctx = Ctx { w: 1920.0, h: 1080.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let shown = |st: &State| {
            let (w, h) = size(st, ctx, &what);
            let mut list = vec![];
            gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    draw(&mut ui, &what);
                    list = ui.out.thumbs.iter().map(|t| t.0).collect();
                })
            })
            .unwrap();
            list
        };
        let mut st = example();
        let open = shown(&st);
        st.wins.iter_mut().for_each(|w| w.minimized = true);
        assert!(!open.is_empty());
        assert_eq!(shown(&st), open);
        // The cover of what plays says more than the window did.
        let app = st.wins[0].aumid.clone();
        st.players[1].app = app.clone();
        st.cover = Some((std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }), smooth_compose::Bitmap::new(1, 1, vec![255; 4]), None));
        st.track = Some(smooth_platform::media::Track {
            app,
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            sources: 1,
            source: None,
        });
        assert!(shown(&st).is_empty());
        // Of several windows only the one that plays has it, also when that one is not shown here.
        st.owner.insert(2, "Player".into());
        st.wins.push(Win { hwnd: 2, title: "(3) SONG - Videos".into(), ..st.wins[0].clone() });
        assert_eq!(shown(&st), [1]);
        st.away = vec![2];
        assert_eq!(shown(&st), [1]);
        st.track.as_mut().unwrap().title = " ".into();
        st.away.clear();
        assert_eq!(shown(&st), [1, 2], "nobody knows which one it is");
    }
}
