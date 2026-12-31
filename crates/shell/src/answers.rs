//! Answering notifications: the card with their buttons, a reply, and reminders that stay until somebody has seen them.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::overlay::Slot;
use crate::state::*;
use crate::views::topic;
use smooth_core::answers::{due, Answers, Does, Late};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::{store, Rect};
use smooth_platform::notify::Note;
use smooth_platform::{answer, banners, tone, util, vault, wins};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

const LATE: &str = "later.json";
/// Reminders of our own count down from here, far from the numbers that Windows gives.
const OWN: u32 = u32::MAX - 100_000;
/// How long a reminder waits in the pill. Nobody gets that far.
const STAYS: Duration = Duration::from_secs(24 * 3600);

/// Something the user does with a notification that can be answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Show the card with its buttons, or put it away again.
    Card(u32),
    /// The same for the buttons below it in the list.
    Unfold(u32),
    /// Show what a list has to choose from.
    List(usize),
    Choose(usize, usize),
    Press(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Open,
    /// The program is being told.
    Told,
    /// It did not take it.
    Failed,
}
/// The one that is being answered. It is kept whole: its program may take it back while somebody is still writing.
#[derive(Clone, Debug)]
pub struct Answering {
    pub note: Note,
    pub answers: Answers,
    /// What is chosen in each list, and which of them is open.
    pub picks: Vec<usize>,
    pub list: Option<usize>,
    pub stage: Stage,
}
#[derive(Default)]
pub struct Book {
    /// What the notifications can be answered with, by their number.
    pub known: HashMap<u32, Answers>,
    /// Those Windows plays no sound for, because their programs want none.
    silent: HashSet<u32>,
    pub on: Option<Answering>,
    /// Reminders nobody has done anything about, the newest last.
    waiting: Vec<Note>,
    late: Vec<Late>,
    own: u32,
}
impl Book {
    pub fn on(&self, id: u32) -> Option<&Answering> {
        self.on.as_ref().filter(|a| a.note.id == id)
    }
    pub fn has(&self, id: u32) -> bool {
        self.known.contains_key(&id)
    }
}

impl App {
    /// At the start: what was put off before.
    pub fn answers_begin(&mut self) {
        self.st.book.late = store::load_with(&util::data_dir().join(LATE), vault::unseal);
        self.answers_later();
    }
    pub fn answers_known(&mut self, new: answer::Known) {
        self.st.book.known.retain(|id, _| *id > OWN);
        self.st.book.known.extend(new.answers);
        self.st.book.silent = new.silent;
    }
    /// Let these new ones be heard if Windows does not do it. Once is enough for all that come together.
    pub fn sound_for(&self, new: &[Note]) {
        let silent = !new.is_empty() && new.iter().all(|n| self.st.book.silent.contains(&n.id));
        if self.st.cfg.alerts.silent_too && silent && !self.quiet() {
            // Asking Windows may take a moment.
            util::thread("sound", || {
                if !banners::quiet() {
                    tone::play();
                }
            });
        }
    }
    /// Whether the pill takes this one in place of the banner of Windows, which would wait for an answer.
    pub fn reminds(&self, n: &Note) -> bool {
        let ours = self.st.book.known.get(&n.id).is_some_and(|a| a.reminder && !a.lacks);
        ours && wins::NO_BANNERS.load(Relaxed) && !self.quiet() && !self.game && !self.st.mutes(n)
    }
    /// It stays in the pill until somebody has done something about it.
    pub fn stay(&mut self, n: Note) {
        self.st.book.waiting.retain(|w| w.id != n.id);
        if let Some(t) = self.st.toast.as_mut().filter(|t| t.note.id == n.id) {
            t.until = Instant::now() + STAYS;
        }
        self.st.book.waiting.push(n);
        self.wait_on();
    }
    /// The pill has nothing else to tell: back to a reminder that waits.
    pub fn wait_on(&mut self) {
        let (notes, book) = (&self.st.notes, &mut self.st.book);
        // One that its program took back needs no answer.
        book.waiting.retain(|w| w.id > OWN || notes.iter().any(|n| n.id == w.id));
        if self.st.toast.is_some() {
            return;
        }
        if let Some(n) = self.st.book.waiting.last().cloned() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + STAYS, to: To::Sender });
            self.st.told_on = self.teller();
            self.dirty |= topic::NOTES;
        }
    }
    /// That notification is over, whatever became of it.
    pub fn answers_over(&mut self, id: u32) {
        self.st.book.waiting.retain(|w| w.id != id);
        if self.st.book.on(id).is_some() {
            if self.panel() == Some(&What::Answer(id)) {
                self.close(!self.soft);
            } else if self.st.field == Some(Field::Reply) {
                self.set_field(None);
            }
            self.st.book.on = None;
            self.st.drafts.remove(&Field::Reply);
        }
        if id > OWN && self.st.book.known.remove(&id).is_some() {
            self.keep_late();
        }
    }
    /// While its card is open or it is pointed at, the pill goes on saying it.
    pub fn hold_answer(&mut self, now: Instant) {
        let open = match self.panel() {
            Some(What::Answer(id)) => Some(*id),
            _ => None,
        };
        if let Some(t) = self.st.toast.as_mut().filter(|t| Some(t.note.id) == open) {
            t.until = t.until.max(now + Duration::from_secs(1));
        }
    }

    /// The notification in the pill, or on the card in a corner, that has a card with buttons, if that is what this is.
    pub fn answer_at(&self, slot: Slot, act: &Act) -> Option<u32> {
        match (slot, act) {
            (Slot::Bar(_) | Slot::Note, Act::NoteOpen(id) | Act::Answer(Do::Card(id))) => Some(*id).filter(|id| self.st.book.has(*id)),
            _ => None,
        }
    }
    /// Open by pointing: it leaves with the pointer and does not take the keyboard.
    pub fn show_answer(&mut self, id: u32, monitor: isize, from: Rect) {
        let free = self.shown.panel.is_none() || self.soft && self.panel() != Some(&What::Answer(id));
        if free && self.answering(id) {
            self.open_soft(What::Answer(id), monitor, from);
        }
    }
    /// Make this the one that is being answered. What was written to it before is still there.
    fn answering(&mut self, id: u32) -> bool {
        if self.st.book.on(id).is_some() {
            return true;
        }
        let (Some(note), Some(answers)) = (self.st.note(id).cloned(), self.st.book.known.get(&id).cloned()) else { return false };
        let words = answers.text.as_ref().map_or("", |t| &t.words);
        self.st.drafts.insert(Field::Reply, TextBox::new(words));
        self.st.book.on = Some(Answering { note, picks: answers.picks(), answers, list: None, stage: Stage::Open });
        true
    }

    pub fn answer(&mut self, does: Do, at: At) {
        match does {
            Do::Card(id) if self.panel() == Some(&What::Answer(id)) && !self.soft => self.close(true),
            Do::Card(id) => {
                if self.answering(id) {
                    self.open_soft(What::Answer(id), at.monitor, at.from);
                }
            }
            Do::Unfold(id) => {
                self.set_field(None);
                if self.st.book.on(id).is_some() {
                    self.st.book.on = None;
                } else {
                    self.answering(id);
                }
            }
            Do::List(i) => {
                if let Some(a) = &mut self.st.book.on {
                    a.list = Some(i).filter(|i| a.list != Some(*i));
                }
            }
            Do::Choose(list, choice) => {
                if let Some(a) = &mut self.st.book.on {
                    a.list = None;
                    if let Some(p) = a.picks.get_mut(list) {
                        *p = choice;
                    }
                }
            }
            Do::Press(i) => self.press_answer(i, at),
        }
        self.dirty |= topic::NOTES | topic::VIEW;
    }
    /// Enter in the field, or the arrow beside it.
    pub fn send_reply(&mut self, at: At) {
        if let Some(i) = self.st.book.on.as_ref().and_then(|a| a.answers.sends()) {
            self.press_answer(i, at);
        }
    }
    fn press_answer(&mut self, i: usize, at: At) {
        let words = self.st.draft(Field::Reply).to_string();
        let Some(a) = self.st.book.on.as_mut().filter(|a| a.stage != Stage::Told) else { return };
        let Some(b) = a.answers.buttons.get(i) else { return };
        let id = a.note.id;
        match b.does.clone() {
            Does::Tell(means) => {
                if a.answers.sends() == Some(i) && words.trim().is_empty() {
                    return;
                }
                let (given, aumid) = (a.answers.given(&a.picks, &words), a.note.aumid.clone());
                a.stage = Stage::Told;
                // Automatic checks press nothing in other programs.
                if self.run.hands_off {
                    return;
                }
                self.expect();
                let link = self.link.clone();
                util::thread("answer", move || link.send(Msg::Answered(id, answer::press(&aumid, &means, &given))));
            }
            Does::Open(link) => {
                self.dismiss(id);
                self.act(Act::Url(link), at);
            }
            Does::Later => {
                let (n, answers) = (a.note.clone(), a.answers.clone());
                let due = util::now() + answers.minutes(i, &a.picks) * 60;
                self.st.book.late.push(Late { due, app: n.app, aumid: n.aumid, title: n.title, body: n.body, answers });
                self.keep_late();
                self.dismiss(id);
            }
            Does::Dismiss => self.dismiss(id),
        }
    }
    /// Whether the program took it.
    pub fn answered(&mut self, id: u32, ok: bool) {
        if ok {
            return self.dismiss(id);
        }
        let seen = matches!(self.panel(), Some(What::Answer(_) | What::Home));
        let Some(a) = self.st.book.on.as_mut().filter(|a| a.note.id == id) else { return };
        a.stage = Stage::Failed;
        let app = a.note.app.clone();
        self.dirty |= topic::NOTES | topic::VIEW;
        if !seen {
            self.say(tr("That did not work"), &app);
        }
    }

    fn keep_late(&mut self) {
        let book = &self.st.book;
        // Also those that wait in the pill again: Windows no longer knows them, and we may be gone in a moment.
        let again = book.waiting.iter().filter_map(|n| {
            let answers = book.known.get(&n.id).filter(|_| n.id > OWN)?.clone();
            Some(Late { due: n.at, app: n.app.clone(), aumid: n.aumid.clone(), title: n.title.clone(), body: n.body.clone(), answers })
        });
        let all: Vec<Late> = again.chain(book.late.iter().cloned()).collect();
        if let Ok(b) = serde_json::to_vec(&all) {
            let _ = self.writer.write(util::data_dir().join(LATE), b, vault::seal);
        }
        self.answers_later();
    }
    fn answers_later(&mut self) {
        // The clock can be set, and the computer can sleep, so look now and then.
        if let Some(next) = self.st.book.late.iter().map(|l| l.due).min() {
            self.later(Tick::Late, (next - util::now()).clamp(0, 600) as u64 * 1000);
        }
    }
    /// Say again what was put off until now.
    pub fn say_late(&mut self) {
        let all = due(&mut self.st.book.late, util::now());
        for l in &all {
            let own = self.st.book.own;
            self.st.book.own = own.wrapping_add(1) % 99_999;
            let id = u32::MAX - own;
            let n =
                Note { id, app: l.app.clone(), aumid: l.aumid.clone(), title: l.title.clone(), body: l.body.clone(), at: util::now(), face: None, click: None, source: None, tray: None, asks: true };
            self.st.book.known.insert(id, l.answers.clone());
            self.stay(n);
        }
        if all.is_empty() {
            self.answers_later();
        } else {
            self.keep_late();
        }
    }
}
