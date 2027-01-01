//! What the threads of a program do, on a card beside its line on the dashboard.
use super::light;
use super::widgets::share;
use crate::ui::{tenths, Ui};
use smooth_core::cores::LIMIT;
use smooth_core::i18n::{percent, tr};
use smooth_core::{rect, Rect};
use smooth_platform::stats::By;

const WIDTH: f32 = 290.0;
const PAD: f32 = 16.0;
/// The name and the two lines below it.
const HEAD: f32 = 60.0;
const TITLE: f32 = 30.0;
const THREAD: f32 = 33.0;
const LINE: f32 = 20.0;

/// How high it is with this many threads, others besides them, and a word about the limit.
fn height(threads: usize, others: bool, full: bool) -> f32 {
    let list = if threads > 0 { TITLE + threads as f32 * THREAD } else { 0.0 };
    PAD * 2.0 + HEAD + list + (others as usize + full as usize) as f32 * LINE
}
/// In the upper corner of `a`, on the side of the list, over what is there.
pub fn card(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(p) = st.studied.as_ref().and_then(|exe| st.list(By::Cpu).iter().find(|p| p.exe == *exe)) else { return };
    let w = p.work;
    let ((rest, sum), shown) = (w.rest(), w.count.min(w.top.len()));
    let h = height(shown, rest > 0, w.full > 0);
    if a.h < h || a.w < WIDTH {
        return;
    }
    let r = rect(a.right() - WIDTH, a.y, WIDTH, h);
    // Nothing of the curves below may show through the words.
    ui.p.fill(r, 16.0, if light::plain(st) { c.solid } else { c.tint.0.alpha(1.0) });
    ui.card(r);
    ui.p.stroke(r, 16.0, 1.0, c.edge.unwrap_or(c.line));
    let mut q = r.inset(PAD, PAD);
    let mut head = q.cut_top(HEAD);
    ui.text(&st.app_name(&p.exe), head.cut_top(22.0), 14.0, 600, c.text);
    ui.text(&tr("{} of the whole processor").replace("{}", &share(p.cpu)), head.cut_top(18.0), 12.0, 400, c.dim);
    let all = st.stats.threads;
    let says = tr("as much as {} of {} threads").replacen("{}", &tenths((p.cpu * all as f32) as f64), 1).replacen("{}", &all.to_string(), 1);
    ui.text(&says, head.cut_top(18.0), 12.0, 400, c.dim);
    let part = |v: f32| percent((v * 100.0).round() as u32);
    if shown > 0 {
        let mut t = q.cut_top(TITLE);
        t.cut_top(6.0);
        ui.text(tr("Busiest threads"), t, 12.5, 600, c.dim);
    }
    for (n, v) in w.top.iter().take(shown).enumerate() {
        let mut t = q.cut_top(THREAD);
        let col = if *v > LIMIT { c.warn } else { c.accent };
        let line = t.cut_top(18.0);
        ui.text(&format!("{}.", n + 1), line, 12.0, 400, c.dim);
        ui.right(&part(*v), line, 12.0, 600, if *v > LIMIT { c.warn } else { c.text });
        light::beam(ui, rect(t.x, t.y + 3.0, t.w, 5.0), *v, col);
    }
    if rest > 0 {
        let mut t = q.cut_top(LINE);
        ui.right(&part(sum), t.cut_right(60.0), 12.0, 400, c.dim);
        ui.text(&tr("{} others together").replace("{}", &rest.to_string()), t, 12.0, 400, c.dim);
    }
    if w.full > 0 {
        ui.text(&tr("{} at the limit").replace("{}", &w.full.to_string()), q.cut_top(LINE), 12.0, 600, c.warn);
    }
}
