//! The buttons of a notification, the field for a reply and its lists, on a card of their own and in the list of all.
use crate::answers::{Answering, Do, Stage};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::answers::{Answers, Does};
use smooth_core::i18n::{pair, tr};
use smooth_core::{rect, Rect};

const W: f32 = 380.0;
const PAD: f32 = 16.0;
/// Where the words begin, and how wide they may be.
const X: f32 = 66.0;
const WORDS: f32 = W - X - 18.0;
const TOP: f32 = 54.0;
/// Eight lines.
const MOST: f32 = 136.0;
const ROW: f32 = 32.0;
const FIELD: f32 = 36.0;
const CHOICE: f32 = 30.0;
const GAP: f32 = 8.0;

/// Three short ones next to each other, or two.
fn per_row(a: &Answers) -> usize {
    if a.buttons.len() == 3 && (0..3).all(|i| label(a, i).chars().count() <= 11) {
        3
    } else {
        2
    }
}
fn label(a: &Answers, i: usize) -> &str {
    let b = &a.buttons[i];
    match b.does {
        _ if !b.label.is_empty() => &b.label,
        Does::Later => tr("Remind me later"),
        _ => tr("Dismiss"),
    }
}
/// Whether the field has a button that opens it. Without one it is always there.
fn opens(a: &Answers) -> Option<usize> {
    let id = &a.text.as_ref()?.id;
    a.sends().filter(|i| a.buttons[*i].of.as_ref() == Some(id))
}
fn writing(st: &State, a: &Answering) -> bool {
    a.answers.text.is_some() && opens(&a.answers).is_some() && (st.field == Some(Field::Reply) || a.stage == Stage::Failed && !st.draft(Field::Reply).is_empty())
}
/// How much room all of it takes, one below the other.
pub fn height(st: &State, a: &Answering) -> f32 {
    let mut h = 0.0;
    for (i, l) in a.answers.lists.iter().enumerate() {
        h += ROW + GAP + if a.list == Some(i) { l.choices.len() as f32 * CHOICE + GAP } else { 0.0 };
    }
    let field = a.answers.text.is_some();
    h += if writing(st, a) {
        FIELD
    } else {
        let rows = a.answers.buttons.len().div_ceil(per_row(&a.answers)) as f32;
        rows * (ROW + GAP) - GAP + if field && opens(&a.answers).is_none() { FIELD + GAP } else { 0.0 }
    };
    h + if a.stage == Stage::Failed { 22.0 } else { 0.0 }
}
/// How much taller the list of notifications is for the one that is being answered there.
pub fn extra(st: &State) -> f32 {
    st.book.on.as_ref().filter(|a| st.note_rows().iter().any(|r| st.notes[r.i].id == a.note.id)).map_or(0.0, |a| height(st, a) + 2.0 * GAP)
}

pub fn strip(ui: &mut Ui, mut r: Rect, a: &Answering) {
    let (st, c) = (ui.st, ui.c);
    let told = a.stage == Stage::Told;
    for (i, l) in a.answers.lists.iter().enumerate() {
        let b = r.cut_top(ROW);
        r.cut_top(GAP);
        let open = a.list == Some(i);
        let chosen = l.choices.get(a.picks[i]).map_or("", |c| &c.1);
        ui.plate(b, 14.0, c.well);
        let mut t = b.inset(14.0, 0.0);
        ui.p.icon(if open { g::UP } else { g::DOWN }, t.cut_right(14.0), 10.0, c.dim);
        t.cut_right(8.0);
        ui.text(chosen, t, 13.0, 400, c.text);
        ui.spot(b, &pair(&l.title, chosen), 14.0, Act::Answer(Do::List(i))).role = Role::Toggle(open);
        if open {
            for (k, (_, words)) in l.choices.iter().enumerate() {
                let q = r.cut_top(CHOICE).inset(0.0, 1.0);
                let on = k == a.picks[i];
                if on {
                    ui.chosen(q, 10.0, 0.18);
                }
                ui.text(words, q.inset(14.0, 0.0), 13.0, if on { 600 } else { 400 }, c.text);
                ui.spot(q, words, 10.0, Act::Answer(Do::Choose(i, k))).role = Role::Radio(on);
            }
            r.cut_top(GAP);
        }
    }
    let field = |ui: &mut Ui, mut r: Rect| {
        let Some(t) = &a.answers.text else { return };
        if a.answers.sends().is_some() {
            let b = r.cut_right(FIELD);
            r.cut_right(GAP);
            let empty = told || st.draft(Field::Reply).trim().is_empty();
            if empty {
                ui.plate(b, FIELD / 2.0, c.track);
            } else {
                ui.p.fill(b, FIELD / 2.0, c.accent);
            }
            ui.p.icon(g::SEND, b, 15.0, if empty { c.faint } else { c.on_accent });
            ui.spot(b, tr("Send"), FIELD / 2.0, if empty { Act::None } else { Act::Submit(Field::Reply) }).tip = Some(tr("Send").into());
        }
        ui.field(r, Field::Reply, if t.hint.is_empty() { tr("Your reply") } else { &t.hint }, None, 13.0);
    };
    if writing(st, a) {
        field(ui, r.cut_top(FIELD));
    } else {
        if a.answers.text.is_some() && opens(&a.answers).is_none() {
            field(ui, r.cut_top(FIELD));
            r.cut_top(GAP);
        }
        let n = per_row(&a.answers);
        for from in (0..a.answers.buttons.len()).step_by(n) {
            let here = n.min(a.answers.buttons.len() - from);
            for (k, b) in r.cut_top(ROW).columns(here, GAP).into_iter().enumerate() {
                let i = from + k;
                let act = match () {
                    _ if told => Act::None,
                    _ if opens(&a.answers) == Some(i) => Act::Field(Field::Reply),
                    _ => Act::Answer(Do::Press(i)),
                };
                ui.button(b, None, label(&a.answers, i), if told { Kind::Quiet } else { Kind::Normal }, act);
            }
            r.cut_top(GAP);
        }
    }
    if a.stage == Stage::Failed {
        ui.text(&tr("{} did not take it").replace("{}", &a.note.app), rect(r.x, r.bottom() - 18.0, r.w, 18.0), 12.0, 400, c.warn);
    }
}

fn words(sh: &Shared, body: &str) -> f32 {
    if body.is_empty() {
        0.0
    } else {
        sh.measure(body, 12.5, 400, Some(WORDS)).1.min(MOST).ceil() + 1.0
    }
}
pub fn size(st: &State, sh: &Shared, id: u32) -> (f32, f32) {
    let Some(a) = st.book.on(id) else { return (W, 120.0) };
    (W, TOP + words(sh, &a.note.body) + 13.0 + height(st, a) + PAD)
}
pub fn draw(ui: &mut Ui, id: u32) {
    let (st, c, area) = (ui.st, ui.c, ui.p.area());
    let Some(a) = st.book.on(id) else { return };
    let n = &a.note;
    let h = words(ui.p.shared(), &n.body);
    let top = rect(0.0, 0.0, area.w, TOP + h + 6.0);
    ui.spot(top, &pair(n.whole_sender(), format!("{}. {}", n.title, n.body)), 24.0, Act::NoteOpen(n.id)).alt = super::note::about(st, n, false).unwrap_or(Act::None);
    ui.sender(n, rect(PAD, PAD, 36.0, 36.0).center(34.0, 34.0));
    ui.text(&n.app, rect(X, 13.0, WORDS - 28.0, 17.0), 11.5, 400, c.faint);
    ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(X, 31.0, WORDS, 20.0), 13.5);
    ui.p.text(&n.body, rect(X, TOP, WORDS, h), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    ui.icon_button(rect(area.w - 38.0, 8.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    strip(ui, rect(PAD, TOP + h + 13.0, area.w - 2.0 * PAD, height(st, a)), a);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_core::answers::read;
    use smooth_core::edit::TextBox;
    use smooth_platform::notify::Note;

    fn note(id: u32) -> Note {
        Note { id, app: "Chat".into(), aumid: String::new(), title: "Mira".into(), body: "Hi".into(), at: 0, face: None, click: None, source: None, tray: None, asks: false }
    }
    fn asked(st: &mut State, inside: &str) {
        let answers = read(&format!("<toast>{inside}</toast>"), true).unwrap();
        st.notes = vec![note(1)];
        st.book.known = [(1, answers.clone())].into();
        st.book.on = Some(Answering { note: note(1), picks: answers.picks(), answers, list: None, stage: Stage::Open });
    }
    /// What can be done on the card, all of which has to lie inside.
    fn acts(easel: &Easel, st: &State) -> String {
        let mut need = (0.0, 0.0);
        easel.draw(st, screen(1080.0), (10.0, 10.0), |ui| need = size(st, ui.p.shared(), 1));
        let out = easel.draw(st, screen(1080.0), need, |ui| draw(ui, 1));
        assert!(out.spots.iter().all(|s| s.r.x >= 0.0 && s.r.right() <= need.0 && s.r.bottom() <= need.1), "something sticks out");
        let name = |a: &Act| match a {
            Act::Field(Field::Reply) => Some("write".to_string()),
            Act::Submit(Field::Reply) => Some("send".to_string()),
            Act::Answer(Do::List(i)) => Some(format!("list{i}")),
            Act::Answer(Do::Choose(i, k)) => Some(format!("choose{i}{k}")),
            Act::Answer(Do::Press(i)) => Some(format!("press{i}")),
            _ => None,
        };
        out.spots.iter().filter_map(|s| name(&s.act)).collect::<Vec<_>>().join(" ")
    }
    const REPLY: &str = "<input id='w' type='text'/><action content='Reply' arguments='r' hint-inputId='w'/><action content='Read' arguments='d'/>";

    #[test]
    fn a_reply_takes_the_place_of_the_buttons() {
        let (easel, mut st) = (Easel::new(), state());
        asked(&mut st, REPLY);
        assert_eq!(acts(&easel, &st), "write press1");
        st.field = Some(Field::Reply);
        assert_eq!(acts(&easel, &st), "write", "nothing to send yet");
        st.drafts.insert(Field::Reply, TextBox::new("Yes"));
        assert_eq!(acts(&easel, &st), "send write");
        // Not twice, and what was written stays if it fails.
        st.book.on.as_mut().unwrap().stage = Stage::Told;
        assert_eq!(acts(&easel, &st), "write");
        st.field = None;
        st.book.on.as_mut().unwrap().stage = Stage::Failed;
        assert!(acts(&easel, &st).starts_with("send write"));
    }
    #[test]
    fn a_list_opens_and_every_button_has_its_place() {
        let (easel, mut st) = (Easel::new(), state());
        let buttons: String = (0..5).map(|i| format!("<action content='A button with many words {i}' arguments='{i}'/>")).collect();
        asked(&mut st, &format!("<input id='l' type='selection' defaultInput='b'><selection id='a' content='A'/><selection id='b' content='B'/></input>{buttons}"));
        assert_eq!(acts(&easel, &st), "list0 press0 press1 press2 press3 press4");
        st.book.on.as_mut().unwrap().list = Some(0);
        assert!(acts(&easel, &st).starts_with("list0 choose00 choose01 press0"));
    }
    #[test]
    fn the_list_makes_room_only_for_what_is_in_it() {
        let mut st = state();
        assert_eq!(extra(&st), 0.0);
        asked(&mut st, REPLY);
        assert!(extra(&st) >= ROW);
        st.notes.clear();
        assert_eq!(extra(&st), 0.0, "its program took it back");
    }
}
