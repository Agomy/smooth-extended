//! The tabs of Explorer among the pictures of its windows: each has one of its own, and a click leads right to it.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::ui::Ctx;
use crate::views::topic;
use smooth_compose::Bitmap;
use smooth_core::i18n::tr;
use smooth_platform::image::Pixels;
use smooth_platform::tabs::{self, Tab};
use smooth_platform::util;
use smooth_platform::wins::{self, Win};
use std::collections::HashMap;
use std::rc::Rc;

/// What the user does with a tab: first its window, then itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Show(isize, isize),
    Close(isize, isize),
}
pub enum News {
    /// What stands on the tabs of a window from left to right, and how those behind the one in front look.
    Read(isize, Vec<String>, Vec<(isize, Pixels)>),
    /// All windows have been read.
    Done,
    /// A tab was to be closed, and whether it is.
    Closed(bool),
}
/// Windows with only one tab are not in here.
#[derive(Default)]
pub struct Book {
    pub of: HashMap<isize, Vec<Tab>>,
    /// How they looked the last time. For a minimized window there is nothing newer.
    pub pictures: HashMap<isize, Rc<Bitmap>>,
    /// The window that is pointed at, and which of its tabs. That one shows all it has.
    pub over: Option<(isize, isize)>,
    /// How many tabs of it are above those that have room, if somebody has turned the wheel.
    pub from: Option<usize>,
    busy: bool,
    /// Something has changed while they were read.
    again: bool,
}
/// One picture in the list of windows.
pub struct Tile<'a> {
    pub win: &'a Win,
    pub tab: Option<&'a Tab>,
}
impl Tile<'_> {
    pub fn title(&self) -> &str {
        self.tab.map_or(&self.win.title, |t| &t.title)
    }
    pub fn show(&self) -> Act {
        self.tab.map_or(Act::Window(self.win.hwnd), |t| Act::Folder(Do::Show(self.win.hwnd, t.id)))
    }
    pub fn close(&self) -> Act {
        self.tab.map_or(Act::CloseWindow(self.win.hwnd), |t| Act::Folder(Do::Close(self.win.hwnd, t.id)))
    }
}

impl State {
    /// The windows of an app on that screen, each with its tabs if it has several.
    pub fn stacks(&self, id: &str, monitor: isize) -> Vec<(&Win, &[Tab])> {
        let tabs = |win: &Win| self.tabs.of.get(&win.hwnd).filter(|t| t.len() > 1).map_or(&[][..], |t| t);
        self.windows_on(id, monitor).into_iter().map(|w| (w, tabs(w))).collect()
    }
    /// The window that a picture shows, if it is the window as it is now.
    pub fn whole(&self, act: &Act) -> Option<isize> {
        match act {
            Act::Window(h) | Act::CloseWindow(h) => Some(*h),
            Act::Folder(Do::Show(h, tab) | Do::Close(h, tab)) => self.tabs.of.get(h)?.iter().any(|t| t.id == *tab && t.front).then_some(*h),
            _ => None,
        }
    }
}

impl App {
    /// See which tabs the windows of this app have. `anew`: somebody is about to look at them, so they need new pictures.
    pub fn look_at_tabs(&mut self, id: &str, anew: bool) {
        let st = &mut self.st;
        let mut read = vec![];
        let mut changed = false;
        for h in st.wins.iter().map(|w| w.hwnd).filter(|h| st.owner.get(h).is_some_and(|o| o == id)) {
            let now = tabs::of(h);
            if now.len() < 2 {
                changed |= st.tabs.of.remove(&h).is_some();
                continue;
            }
            let before: Vec<isize> = st.tabs.of.get(&h).into_iter().flatten().map(|t| t.id).collect();
            let now = smooth_core::tabs::keep(now, |t| t.id, &before);
            let other = st.tabs.of.get(&h) != Some(&now);
            if other || anew {
                read.push((h, now.iter().filter(|t| !t.front).map(|t| t.id).collect::<Vec<_>>()));
            }
            if other {
                st.tabs.of.insert(h, now);
                changed = true;
            }
        }
        let (wins, book) = (&st.wins, &mut st.tabs);
        book.of.retain(|h, _| wins.iter().any(|w| w.hwnd == *h));
        let all = &book.of;
        book.pictures.retain(|id, _| all.values().flatten().any(|t| t.id == *id));
        if changed {
            self.dirty |= topic::APPS;
        }
        if read.is_empty() {
            return;
        }
        if std::mem::replace(&mut self.st.tabs.busy, true) {
            self.st.tabs.again = true;
            return;
        }
        let link = self.link.clone();
        util::thread("tabs", move || {
            for (h, behind) in read {
                let names = tabs::names(h);
                let pictures = behind.into_iter().filter_map(|t| Some((t, tabs::picture(h, t)?))).collect();
                link.send(Msg::Tabs(News::Read(h, names, pictures)));
            }
            link.send(Msg::Tabs(News::Done));
        });
    }
    pub fn on_tabs(&mut self, news: News) {
        match news {
            News::Read(h, names, pictures) => {
                let book = &mut self.st.tabs;
                // The window may be gone by now.
                let Some(all) = book.of.remove(&h) else { return };
                book.pictures.extend(pictures.into_iter().filter(|p| all.iter().any(|t| t.id == p.0)).map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))));
                book.of.insert(h, smooth_core::tabs::sort(all, |t| &t.title, &names));
                self.dirty |= topic::APPS;
            }
            News::Done => {
                self.st.tabs.busy = false;
                if std::mem::take(&mut self.st.tabs.again) {
                    if let Some(What::Windows(id)) = self.panel().cloned() {
                        self.look_at_tabs(&id, true);
                    }
                }
            }
            News::Closed(ok) => {
                if !ok {
                    self.say(tr("Windows did not allow it"), "");
                }
                self.tabs_again();
                self.after(Tick::Windows, 50);
            }
        }
    }
    /// The windows have changed while somebody may be looking at their pictures.
    pub fn tabs_again(&mut self) {
        if let Some(What::Windows(id)) = self.panel().cloned() {
            self.look_at_tabs(&id, false);
        }
    }
    /// The pointer or the keyboard is on that in the list of windows. Nothing: between two things there, which changes nothing.
    pub fn over_tabs(&mut self, inside: bool, act: Option<&Act>) {
        let old = self.st.tabs.over;
        let new = match act.filter(|_| inside) {
            Some(Act::Folder(Do::Show(h, tab) | Do::Close(h, tab))) => Some((*h, *tab)),
            None if inside => old,
            _ => None,
        };
        if new == old {
            return;
        }
        if new.map(|n| n.0) != old.map(|o| o.0) {
            self.st.tabs.from = None;
        }
        self.st.tabs.over = new;
        self.dirty |= topic::APPS;
    }
    /// The wheel turns over the list of windows. Returns whether there were tabs to turn.
    pub fn turn_tabs(&mut self, ctx: Ctx, height: f32, steps: isize) -> bool {
        let Some(What::Windows(id)) = self.panel().cloned() else { return false };
        let st = &self.st;
        let all = crate::views::tabs::cells(st, ctx, &id, height);
        let Some(c) = all.iter().find(|c| all.len() == 1 || st.tabs.over.is_some_and(|o| o.0 == c.win.hwnd)) else { return false };
        let last = c.tabs.len() - c.fits;
        if last == 0 {
            return false;
        }
        let from = Some(c.from(st.tabs.from).saturating_add_signed(steps).min(last));
        if std::mem::replace(&mut self.st.tabs.from, from) != from {
            self.dirty |= topic::APPS;
        }
        true
    }
    pub fn tab(&mut self, what: Do) {
        match what {
            Do::Show(h, tab) => {
                self.close(false);
                wins::activate(h);
                util::thread("tab", move || {
                    tabs::show(h, tab);
                });
            }
            Do::Close(h, tab) => {
                let link = self.link.clone();
                util::thread("tab", move || link.send(Msg::Tabs(News::Closed(tabs::close(h, tab)))));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_tabs() -> State {
        let mut st = crate::ui::tests::state();
        let h = 5;
        st.owner.insert(h, "explorer".into());
        st.wins = vec![Win { hwnd: h, title: "Pictures".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 }];
        let tab = |id, title: &str, front| Tab { id, title: title.into(), front };
        st.tabs.of.insert(h, vec![tab(7, "Music", false), tab(8, "Pictures", true)]);
        st
    }

    #[test]
    fn a_window_with_tabs_is_worth_a_look() {
        let mut st = with_tabs();
        st.cfg.bar.previews = smooth_core::config::Previews::Several;
        let m = st.wins[0].monitor;
        assert!(matches!(&st.stacks("explorer", m)[..], [(w, [a, b])] if w.hwnd == 5 && (a.id, b.id) == (7, 8)));
        assert!(st.previewed("explorer", m), "one window, but something to choose from");
        st.tabs.of.clear();
        assert!(matches!(&st.stacks("explorer", m)[..], [(_, [])]));
        assert!(!st.previewed("explorer", m));
    }
    #[test]
    fn only_the_tab_in_front_stands_for_its_window() {
        let st = with_tabs();
        let h = st.wins[0].hwnd;
        assert_eq!(st.whole(&Act::Folder(Do::Show(h, 8))), Some(h));
        assert_eq!(st.whole(&Act::Folder(Do::Show(h, 7))), None);
        assert_eq!(st.whole(&Act::Window(3)), Some(3));
    }
}
