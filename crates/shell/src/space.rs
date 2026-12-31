//! What takes up the space on a drive: looking for it, and what of it is on show. It is looked for only when somebody asks. The last
//! result is kept in a sealed file, to have something to show at once while the drive is searched anew.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::What;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::space::{File, Tree};
use smooth_platform::space::{self, Search};
use smooth_platform::util;
use std::sync::Arc;
use std::time::Duration;

/// How often what was found so far is shown.
const EVERY: Duration = Duration::from_millis(400);
/// The names of all folders are some megabytes. So long they are kept after somebody has looked at them, in milliseconds.
const KEPT: u64 = 10 * 60 * 1000;
/// A result that is older than this is looked for again when somebody opens it, in seconds.
const OLD: i64 = 5 * 60;
/// Nobody reads on to a folder that is smaller than so many others.
const ROWS: usize = 100;
const LEAST: u64 = 1024;

/// It can be on the dashboard, in the panel of the bar, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Here {
    Dash,
    Panel,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Show this drive. Without a result that means looking for it first.
    Look(char, Here),
    Again,
    /// Stop looking, and forget what was found by that.
    Cancel,
    Leave(Here),
    Go(View),
    Reveal(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The folders in this one.
    Folder(u32),
    /// The files that are directly in it.
    Files(u32),
    /// The largest files of the whole drive.
    Largest,
}
pub enum News {
    /// More was found, or all of it.
    Found,
    /// What was found the last time, and when that was.
    Saved(Arc<Search>, i64),
    Files(u32, Vec<File>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Sort {
    Folder,
    Files,
    File {
        place: Vec<String>,
        written: i64,
    },
    /// What is in use, but can be found nowhere.
    Hidden,
    /// All folders for which there is no line.
    Smaller,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub bytes: u64,
    pub kind: Sort,
    /// Where a click leads.
    pub to: Option<View>,
    pub path: String,
}
#[derive(Default)]
pub struct Space {
    on: [bool; 2],
    pub scan: Option<Scan>,
}
/// One drive, and what is on show of it.
pub struct Scan {
    pub search: Arc<Search>,
    pub view: View,
    pub rows: Vec<Row>,
    /// The folders from the drive to the one on show.
    pub way: Vec<(u32, String)>,
    /// Everything in what is on show; the rows are parts of it.
    pub whole: u64,
    pub files: u64,
    pub found: u64,
    /// When all was found, in seconds of local time.
    pub at: Option<i64>,
    /// The one that will take the place of this result, and how much it has found.
    pub next: Option<(Arc<Search>, u64)>,
}
impl Space {
    pub fn on(&self, h: Here) -> Option<&Scan> {
        self.scan.as_ref().filter(|_| self.on[h as usize])
    }
    pub fn show(&mut self, h: Here, on: bool) {
        self.on[h as usize] = on;
    }
}
impl Scan {
    pub fn new(search: Arc<Search>) -> Self {
        Scan { search, view: View::Folder(0), rows: vec![], way: vec![], whole: 0, files: 0, found: 0, at: None, next: None }
    }
    /// Read what the search has by now. `used`: how much of the drive is taken.
    pub fn read(&mut self, used: u64) {
        if let Some((next, found)) = &mut self.next {
            *found = next.tree().bytes(0).0;
        }
        let t = self.search.tree();
        (self.files, self.found) = (t.files, t.bytes(0).0);
        let at = match self.view {
            View::Folder(at) | View::Files(at) => at,
            View::Largest => 0,
        };
        self.way = t.way(at).into_iter().map(|i| (i, t.title(i).to_string())).collect();
        let (all, own) = t.bytes(at);
        // What is still missing belongs to the drive as well.
        self.whole = if at == 0 { used.max(all) } else { all };
        match self.view {
            View::Folder(at) => {
                // Less than that would be a row with a zero.
                let all: Vec<_> = t.within(at).into_iter().filter(|f| f.1 >= LEAST).collect();
                let row = |(i, bytes): &(u32, u64)| Row { name: t.title(*i).into(), bytes: *bytes, kind: Sort::Folder, to: Some(View::Folder(*i)), path: t.path(*i) };
                self.rows = all.iter().take(ROWS).map(row).collect();
                let plain = |bytes, kind, to| Row { name: String::new(), bytes, kind, to, path: String::new() };
                if own >= LEAST {
                    let i = self.rows.partition_point(|r| r.bytes >= own);
                    self.rows.insert(i, plain(own, Sort::Files, Some(View::Files(at))));
                }
                let rest = all.iter().skip(ROWS).map(|f| f.1).sum();
                if rest > 0 {
                    self.rows.push(plain(rest, Sort::Smaller, None));
                }
                if at == 0 && self.at.is_some() && used > self.found {
                    self.rows.push(plain(used - self.found, Sort::Hidden, None));
                }
            }
            View::Largest => {
                let place = |at| t.way(at).into_iter().map(|i| t.title(i).to_string()).collect::<Vec<_>>();
                self.rows = t.largest().into_iter().map(|f| (place(f.at), f)).map(|(place, f)| file(f, &t, place)).collect();
            }
            // They come from a list of their own.
            View::Files(_) => {}
        }
    }
    /// Everything that is still under way.
    fn searches(&self) -> impl Iterator<Item = &Arc<Search>> {
        std::iter::once(&self.search).chain(self.next.as_ref().map(|n| &n.0))
    }
    /// Show another result of the same drive, at the same place as far as that is still there.
    fn change(&mut self, to: Arc<Search>, at: i64) {
        if !Arc::ptr_eq(&self.search, &to) {
            if let View::Folder(i) | View::Files(i) = self.view {
                let names = self.search.tree().names(i);
                let (i, there) = to.tree().find(&names);
                self.view = if there && matches!(self.view, View::Files(_)) { View::Files(i) } else { View::Folder(i) };
            }
        }
        (self.search, self.at) = (to, Some(at));
    }
    fn direct(&mut self, at: u32, files: Vec<File>) {
        if self.view == View::Files(at) {
            let t = self.search.tree();
            self.rows = files.into_iter().map(|f| file(f, &t, vec![])).collect();
        }
    }
}
fn file(f: File, t: &Tree, place: Vec<String>) -> Row {
    let path = format!("{}\\{}", t.path(f.at).trim_end_matches('\\'), f.name);
    Row { bytes: f.bytes, kind: Sort::File { place, written: f.written }, to: None, path, name: f.name }
}

impl App {
    fn used(&self, letter: char) -> u64 {
        self.st.stats.disks.iter().find(|d| d.letter == letter).map_or(0, |d| d.total - d.free)
    }
    pub fn space(&mut self, does: Do) {
        match does {
            Do::Look(letter, here) => {
                self.st.space.show(here, true);
                let now = util::local_now();
                let fresh = |s: &Scan| s.search.letter == letter && (s.next.is_some() || s.at.is_none_or(|at| (0..OLD).contains(&(now - at))));
                if !self.st.space.scan.as_ref().is_some_and(fresh) {
                    self.search_space(letter);
                }
            }
            Do::Again => {
                if let Some(l) = self.st.space.scan.as_ref().map(|s| s.search.letter) {
                    self.search_space(l);
                }
            }
            Do::Cancel => match self.st.space.scan.as_mut().and_then(|s| s.next.take()) {
                Some((next, _)) => {
                    next.stop();
                    self.later(Tick::Trim, 5000);
                }
                None => self.forget_space(),
            },
            Do::Leave(here) => self.st.space.show(here, false),
            Do::Go(view) => {
                let Some(s) = &mut self.st.space.scan else { return };
                (s.view, s.rows) = (view, vec![]);
                self.list_space();
                self.read_space();
            }
            Do::Reveal(path) => util::reveal(&path),
        }
        self.dirty |= topic::DISKS | topic::VIEW;
    }
    fn search_space(&mut self, letter: char) {
        let search = Arc::new(Search::new(letter));
        search.pause(self.game);
        let link = self.link.clone();
        match &mut self.st.space.scan {
            Some(s) if s.search.letter == letter && s.at.is_some() => {
                if let Some((old, _)) = s.next.replace((search.clone(), 0)) {
                    old.stop();
                }
            }
            scan => {
                if let Some(s) = scan.replace(Scan::new(search.clone())) {
                    s.searches().for_each(|s| s.stop());
                }
                let (link, search) = (link.clone(), search.clone());
                util::thread("space", move || {
                    if let Some((old, at)) = Search::saved(letter) {
                        link.send(Msg::Space(search, News::Saved(Arc::new(old), at)));
                    }
                });
            }
        }
        util::thread("space", move || {
            std::thread::scope(|s| {
                let work = s.spawn(|| search.run());
                while !work.is_finished() {
                    std::thread::sleep(EVERY);
                    // One is on its way when it has ended.
                    if !search.paused() && !work.is_finished() {
                        link.send(Msg::Space(search.clone(), News::Found));
                    }
                }
            });
            link.send(Msg::Space(search.clone(), News::Found));
            if search.done() {
                search.save(util::local_now());
            }
        });
        self.read_space();
    }
    /// The files of a folder are not kept, but read when they are to be seen.
    fn list_space(&self) {
        if let Some((search, at)) = self.st.space.scan.as_ref().and_then(|s| if let View::Files(at) = s.view { Some((s.search.clone(), at)) } else { None }) {
            let link = self.link.clone();
            util::thread("space", move || {
                let path = search.tree().path(at);
                link.send(Msg::Space(search, News::Files(at, space::files(&path, at))));
            });
        }
    }
    fn read_space(&mut self) {
        let used = self.st.space.scan.as_ref().map_or(0, |s| self.used(s.search.letter));
        if let Some(s) = &mut self.st.space.scan {
            s.read(used);
        }
    }
    pub fn forget_space(&mut self) {
        if let Some(s) = self.st.space.scan.take() {
            s.searches().for_each(|s| s.stop());
        }
        self.st.space = Space::default();
        self.later(Tick::Trim, 5000);
    }
    /// Give the memory back if nobody has it on show any more.
    pub fn leave_space(&mut self) {
        let dash = self.dash.is_some() && self.st.space.on(Here::Dash).is_some();
        let panel = self.panel() == Some(&What::Widget(Island::Disk)) && self.st.space.on(Here::Panel).is_some();
        match &self.st.space.scan {
            Some(s) if dash || panel || s.at.is_none() || s.next.is_some() => self.later(Tick::Space, KEPT),
            Some(_) => self.forget_space(),
            None => {}
        }
    }
    /// A game needs the drive for itself.
    pub fn pause_space(&mut self) {
        if let Some(s) = &self.st.space.scan {
            s.searches().for_each(|s| s.pause(self.game));
            self.dirty |= topic::DISKS | topic::VIEW;
        }
    }
    pub fn on_space(&mut self, from: Arc<Search>, news: News) {
        // Another drive may have been chosen in the meantime.
        let Some(s) = self.st.space.scan.as_mut().filter(|s| s.searches().any(|s| Arc::ptr_eq(s, &from))) else { return };
        match news {
            News::Files(at, files) => {
                if Arc::ptr_eq(&s.search, &from) {
                    s.direct(at, files);
                }
            }
            // The new one may have been faster.
            News::Saved(old, at) => {
                if s.at.is_none() {
                    s.change(old, at);
                    s.next = Some((from, 0));
                    self.list_space();
                    self.read_space();
                }
            }
            News::Found => {
                let next = s.next.as_ref().is_some_and(|n| Arc::ptr_eq(&n.0, &from));
                if from.done() && (next || s.at.is_none()) {
                    if next {
                        s.next = None;
                    }
                    s.change(from, util::local_now());
                    self.list_space();
                    self.later(Tick::Trim, 5000);
                    self.later(Tick::Space, KEPT);
                }
                self.read_space();
            }
        }
        self.dirty |= topic::DISKS | topic::VIEW;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scan() -> Scan {
        let search = Arc::new(Search::new('Q'));
        {
            let mut t = search.tree();
            let names: Vec<String> = (0..ROWS + 5).map(|n| format!("f{n}")).collect();
            let first = t.fill(0, names.iter().map(|n| n.as_str()), 500 << 10, 2);
            for n in 0..names.len() as u32 {
                t.fill(first + n, [].into_iter(), if n == 0 { 1000 << 10 } else { 1 << 10 }, 1);
            }
            t.offer(File { bytes: 1000 << 10, at: first, name: "large.bin".into(), written: 0 });
        }
        Scan::new(search)
    }
    #[test]
    fn the_rows_add_up() {
        let mut s = scan();
        s.read(5000 << 10);
        let kinds: Vec<_> = s.rows.iter().take(3).map(|r| (r.kind.clone(), r.bytes >> 10)).collect();
        assert_eq!(kinds, [(Sort::Folder, 1000), (Sort::Files, 500), (Sort::Folder, 1)], "the largest first");
        assert_eq!((s.rows.last().unwrap().kind.clone(), s.rows.last().unwrap().bytes >> 10), (Sort::Smaller, 5));
        assert_eq!((s.found >> 10, s.whole >> 10), (1604, 5000));
        assert_eq!(s.rows.iter().map(|r| r.bytes).sum::<u64>(), s.found);
    }
    #[test]
    fn a_file_says_where_it_is() {
        let mut s = scan();
        s.view = View::Largest;
        s.read(0);
        assert_eq!((s.rows.len(), s.rows[0].path.as_str()), (1, r"Q:\f0\large.bin"));
        assert_eq!(s.rows[0].kind, Sort::File { place: vec!["Q:".into(), "f0".into()], written: 0 });
        // An answer for a folder that was left again is none.
        s.direct(3, vec![]);
        assert_eq!(s.rows.len(), 1);
    }
    #[test]
    fn a_newer_result_opens_at_the_same_folder() {
        let new = |names: &[&str]| {
            let s = Search::new('Q');
            let first = s.tree().fill(0, names.iter().copied(), 0, 0);
            s.tree().fill(first + names.len() as u32 - 1, ["deep"].into_iter(), 5 << 20, 1);
            Arc::new(s)
        };
        let mut s = Scan::new(new(&["a", "b"]));
        s.view = View::Files(3);
        s.change(new(&["new", "a", "b"]), 9);
        assert_eq!((s.view, s.at), (View::Files(4), Some(9)));
        // The first search of a drive takes its own place.
        s.change(s.search.clone(), 9);
        assert_eq!(s.view, View::Files(4));
        s.read(0);
        assert_eq!(s.way.iter().map(|w| w.1.as_str()).collect::<Vec<_>>(), ["Q:", "b", "deep"]);
        s.change(new(&["a", "c"]), 10);
        assert_eq!(s.view, View::Folder(0), "it is gone, and what it was in as well");
    }
    #[test]
    fn it_is_on_show_where_it_was_asked_for() {
        let mut s = Space { scan: Some(scan()), ..Default::default() };
        s.show(Here::Panel, true);
        assert!(s.on(Here::Panel).is_some() && s.on(Here::Dash).is_none());
    }
}
