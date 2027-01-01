//! What takes up the space on a drive: looking for it, and what of it is on show. It is looked for only when somebody asks. The last
//! result is kept in a sealed file, to have something to show at once while the drive is searched anew.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::Field;
use crate::views::topic;
use smooth_core::i18n::tr;
use smooth_core::space::{File, Kind, Tree};
use smooth_platform::space::{self, Search};
use smooth_platform::stats::{self, Disk};
use smooth_platform::trash::{self, Refused};
use smooth_platform::tray;
use smooth_platform::util;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often what was found so far is shown.
const EVERY: Duration = Duration::from_millis(400);
/// The names of all folders are some megabytes. So long they are kept after somebody has looked at them, in milliseconds.
const KEPT: u64 = 10 * 60 * 1000;
/// A result that is older than this is looked for again when somebody opens it, in seconds.
const OLD: i64 = 5 * 60;
/// Nobody reads on to a folder that is smaller than so many others.
const ROWS: usize = 100;
const LEAST: u64 = 1024;
/// So many folders at the top of the drive have a colour of their own.
pub const COLORS: usize = 4;
/// Files that nobody has written to for so many days.
pub const AGES: [i64; 4] = [0, 183, 365, 3 * 365];

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Fill the screen with it, and with this drive.
    Open(Option<char>),
    Close,
    Look(char),
    Again,
    /// Stop looking, and forget what was found by that.
    Cancel,
    Tab(Tab),
    /// Choose it. `true`: on the map, so the list has to follow. Once more leads into it.
    Pick(Pick, bool),
    /// Show or hide what is in it.
    Fold(Pick),
    /// Choose this folder and fill the map with it.
    Into(u32),
    Kind(Option<Kind>),
    Age(usize),
    Reveal(String),
    /// Into the recycle bin with what is chosen: ask first, then do it, or leave it.
    Ask,
    Throw,
    Keep,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Folders,
    /// The largest of the whole drive.
    Files,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Folder(u32),
    /// All that are directly in this folder.
    Files(u32),
    File(File),
}
impl Pick {
    /// The folder it is, or is in.
    pub fn at(&self) -> u32 {
        match self {
            Pick::Folder(i) | Pick::Files(i) => *i,
            Pick::File(f) => f.at,
        }
    }
    fn at_mut(&mut self) -> &mut u32 {
        match self {
            Pick::Folder(i) | Pick::Files(i) => i,
            Pick::File(f) => &mut f.at,
        }
    }
}
/// How far something has got on its way into the recycle bin.
#[derive(Clone, Debug, PartialEq)]
pub enum Throwing {
    Sure,
    Busy(String),
    Gone(String),
    Refused(String, Refused),
}
pub enum News {
    /// More was found, or all of it.
    Found,
    /// What was found the last time, and when that was.
    Saved(Arc<Search>, i64),
    Files(u32, Vec<File>),
    Thrown(Pick, String, Result<(), Refused>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Sort {
    One(Pick),
    /// What is in use, but can be found nowhere.
    Hidden,
    /// All folders for which there is no line.
    Smaller,
}
/// One line of the folders, or of the largest files.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub sort: Sort,
    pub depth: u8,
    pub name: String,
    pub bytes: u64,
    /// Of what it is in, or of the largest file.
    pub share: f32,
    pub files: Option<u32>,
    /// Which of the coloured folders it belongs to.
    pub group: Option<usize>,
    /// Whether what is in it is on show, if there is anything.
    pub open: Option<bool>,
    /// The folder a file is in.
    pub place: String,
}
/// What is chosen, in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub files: Option<u32>,
    pub written: Option<i64>,
    pub group: Option<usize>,
    /// Whether it may go into the recycle bin.
    pub may_go: bool,
}
#[derive(Default)]
pub struct Space {
    pub drives: Vec<Disk>,
    pub scan: Option<Scan>,
    pub tab: Tab,
    pub kind: Option<Kind>,
    /// Which of `AGES`.
    pub age: usize,
    pub throwing: Option<Throwing>,
    /// Since when it asks whether that may go.
    pub asked: Option<Instant>,
    /// The folders that have to stay.
    pub homes: Vec<String>,
}
/// One drive, and what is on show of it.
pub struct Scan {
    pub search: Arc<Search>,
    /// The folder that fills the map, and the one before it.
    pub top: u32,
    pub came: Option<u32>,
    pub pick: Option<Pick>,
    pub chosen: Option<Chosen>,
    /// The list has to follow what was chosen elsewhere.
    pub follow: bool,
    open: HashSet<u32>,
    /// The files that are directly in one folder.
    inside: Option<(u32, Vec<File>)>,
    pub rows: Vec<Row>,
    pub largest: Vec<Row>,
    /// The folders from the drive to what is chosen, or to what fills the map.
    pub way: Vec<(u32, String)>,
    pub groups: Vec<u32>,
    pub files: u64,
    pub found: u64,
    /// What is in use, but was not found.
    pub hidden: u64,
    /// When all was found, in seconds of local time.
    pub at: Option<i64>,
    /// The one that will take the place of this result, and how much it has found.
    pub next: Option<(Arc<Search>, u64)>,
}
/// What of the largest files is wanted.
pub struct Wanted<'a> {
    pub kind: Option<Kind>,
    /// Written to before that, in seconds since 1970.
    pub before: Option<i64>,
    pub text: &'a str,
}
impl Scan {
    pub fn new(search: Arc<Search>) -> Self {
        Scan {
            search,
            top: 0,
            came: None,
            pick: None,
            chosen: None,
            follow: false,
            open: HashSet::new(),
            inside: None,
            rows: vec![],
            largest: vec![],
            way: vec![],
            groups: vec![],
            files: 0,
            found: 0,
            hidden: 0,
            at: None,
            next: None,
        }
    }
    /// Read what the search has by now. `used`: how much of the drive is taken.
    pub fn read(&mut self, used: u64, wanted: &Wanted, homes: &[String]) {
        if let Some((next, found)) = &mut self.next {
            *found = next.tree().bytes(0).0;
        }
        let t = self.search.tree();
        (self.files, self.found) = (t.files, t.bytes(0).0);
        self.hidden = if self.at.is_some() { used.saturating_sub(self.found) } else { 0 };
        self.groups = t.within(0).into_iter().filter(|f| f.1 >= LEAST).take(COLORS).map(|f| f.0).collect();
        let at = self.pick.as_ref().map_or(self.top, Pick::at);
        self.way = t.way(at).into_iter().map(|i| (i, t.title(i).to_string())).collect();
        let mut rows = vec![];
        self.list(&t, 0, 0, used, &mut rows);
        self.rows = rows;
        self.largest = self.wanted(&t, wanted);
        self.chosen = self.pick.as_ref().map(|p| {
            let i = p.at();
            let path = t.path(i);
            let (group, (all, own), (files, own_files)) = (self.group(&t, i), t.bytes(i), t.count(i));
            let plain = Chosen { name: t.title(i).into(), path, bytes: all, files: Some(files), written: None, group, may_go: false };
            match p {
                // There is no way back for something that was never looked through.
                Pick::Folder(_) => Chosen { may_go: self.at.is_some() && trash::may_go(&plain.path, homes), ..plain },
                Pick::Files(_) => Chosen { name: String::new(), bytes: own, files: Some(own_files), ..plain },
                Pick::File(f) => {
                    let path = format!("{}\\{}", plain.path.trim_end_matches('\\'), f.name);
                    Chosen { name: f.name.clone(), may_go: self.at.is_some() && trash::may_go(&path, homes), path, bytes: f.bytes, files: None, written: Some(f.written), ..plain }
                }
            }
        });
    }
    /// Which colour a folder has: that of the one at the top of the drive it is in.
    pub fn group(&self, t: &Tree, at: u32) -> Option<usize> {
        let top = *t.way(at).get(1)?;
        self.groups.iter().position(|g| *g == top)
    }
    fn list(&self, t: &Tree, at: u32, depth: u8, used: u64, rows: &mut Vec<Row>) {
        let ((all, own), (_, own_files)) = (t.bytes(at), t.count(at));
        let whole = if at == 0 { used.max(all) } else { all };
        let group = self.group(t, at);
        let row = |sort, name: &str, bytes: u64| Row { sort, depth, name: name.into(), bytes, share: bytes as f32 / whole.max(1) as f32, files: None, group, open: None, place: String::new() };
        // Less than that would be a line with a zero.
        let within: Vec<_> = t.within(at).into_iter().filter(|f| f.1 >= LEAST).collect();
        let mut here: Vec<Row> = within
            .iter()
            .take(ROWS)
            .map(|(i, bytes)| {
                // One with nothing but files shows these at once.
                let alone = t.within(*i).is_empty();
                let more = !alone || t.bytes(*i).1 >= LEAST;
                let open = if alone { self.shows_files(*i) } else { self.open.contains(i) };
                Row { files: Some(t.count(*i).0), group: self.group(t, *i), open: more.then_some(open), ..row(Sort::One(Pick::Folder(*i)), t.title(*i), *bytes) }
            })
            .collect();
        if own >= LEAST {
            here.push(Row { files: Some(own_files), open: Some(self.shows_files(at)), ..row(Sort::One(Pick::Files(at)), "", own) });
        }
        if at == 0 && self.hidden >= LEAST {
            here.push(row(Sort::Hidden, "", self.hidden));
        }
        here.sort_by_key(|r| std::cmp::Reverse(r.bytes));
        let rest = within.iter().skip(ROWS).map(|f| f.1).sum();
        if rest > 0 {
            here.push(row(Sort::Smaller, "", rest));
        }
        for r in here {
            let (sort, open, whole, its) = (r.sort.clone(), r.open == Some(true), r.bytes, r.group);
            rows.push(r);
            match sort {
                Sort::One(Pick::Folder(i)) if open && !t.within(i).is_empty() => self.list(t, i, depth.saturating_add(1), used, rows),
                Sort::One(Pick::Files(_) | Pick::Folder(_)) if open => {
                    let group = its;
                    for f in self.inside.iter().flat_map(|f| &f.1).filter(|f| f.bytes >= LEAST).take(ROWS) {
                        rows.push(Row { depth: depth + 1, group, share: f.bytes as f32 / whole.max(1) as f32, ..row(Sort::One(Pick::File(f.clone())), &f.name, f.bytes) });
                    }
                }
                _ => {}
            }
        }
    }
    fn shows_files(&self, at: u32) -> bool {
        self.inside.as_ref().is_some_and(|f| f.0 == at)
    }
    fn wanted(&self, t: &Tree, w: &Wanted) -> Vec<Row> {
        let text = w.text.trim().to_lowercase();
        let mut most = 0;
        t.largest()
            .into_iter()
            .filter_map(|f| {
                let place = t.path(f.at);
                let path = format!("{}\\{}", place.trim_end_matches('\\'), f.name);
                let kind = Kind::of(&path);
                let ok = w.kind.is_none_or(|k| k == kind) && w.before.is_none_or(|b| f.written < b) && (text.is_empty() || path.to_lowercase().contains(&text));
                ok.then(|| {
                    most = most.max(f.bytes);
                    let group = Kind::ALL.iter().position(|k| *k == kind).filter(|i| *i < COLORS);
                    Row { depth: 0, name: f.name.clone(), bytes: f.bytes, share: f.bytes as f32 / most.max(1) as f32, files: None, group, open: None, place, sort: Sort::One(Pick::File(f)) }
                })
            })
            .collect()
    }
    /// Everything that is still under way.
    fn searches(&self) -> impl Iterator<Item = &Arc<Search>> {
        std::iter::once(&self.search).chain(self.next.as_ref().map(|n| &n.0))
    }
    /// Show another result of the same drive, at the same place as far as that is still there.
    fn change(&mut self, to: Arc<Search>, at: i64) {
        if !Arc::ptr_eq(&self.search, &to) {
            let names = {
                let t = self.search.tree();
                let of = |i: u32| t.names(i);
                (of(self.top), self.open.iter().map(|i| of(*i)).collect::<Vec<_>>(), self.pick.as_ref().map(|p| of(p.at())))
            };
            let t = to.tree();
            let same = |names: &Vec<String>| Some(t.find(names)).filter(|f| f.1).map(|f| f.0);
            self.top = t.find(&names.0).0;
            self.open = names.1.iter().filter_map(same).collect();
            self.pick = self.pick.take().zip(names.2.as_ref().and_then(same)).map(|(mut p, i)| {
                *p.at_mut() = i;
                p
            });
            drop(t);
            (self.came, self.inside) = (None, None);
        }
        (self.search, self.at) = (to, Some(at));
    }
    /// Open all folders above this one.
    pub fn unfold(&mut self, at: u32) {
        self.open.extend(self.search.tree().way(at));
    }
    /// The one before or after what is chosen.
    fn beside(&self, tab: Tab, by: isize) -> Option<Pick> {
        let rows = if tab == Tab::Files { &self.largest } else { &self.rows };
        let all: Vec<&Pick> = rows.iter().filter_map(|r| if let Sort::One(p) = &r.sort { Some(p) } else { None }).collect();
        let now = self.pick.as_ref().and_then(|p| all.iter().position(|q| *q == p));
        let i = now.map_or(0, |i| (i as isize + by).clamp(0, all.len() as isize - 1) as usize);
        all.get(i).map(|p| (*p).clone())
    }
}

/// Yes comes up where one has just asked for the question, so the second click of a double click would be the answer. `twice`: how
/// long after the first one Windows still takes it for one. It counts once the button is let go, a little later.
fn hasty(since: Duration, twice: Duration) -> bool {
    since < twice + Duration::from_millis(250)
}

impl App {
    fn used(&self, letter: char) -> u64 {
        self.st.space.drives.iter().find(|d| d.letter == letter).map_or(0, |d| d.total - d.free)
    }
    pub fn space(&mut self, does: Do, monitor: isize) {
        let sp = &mut self.st.space;
        // The answer to the last question is read by now.
        if !matches!(does, Do::Throw | Do::Again | Do::Cancel) && !matches!(sp.throwing, Some(Throwing::Busy(_))) {
            sp.throwing = None;
        }
        match does {
            Do::Open(letter) => return self.open_room(monitor, letter),
            Do::Close => return self.close_room(),
            Do::Look(letter) => self.look_into(letter),
            Do::Again => {
                if let Some(l) = sp.scan.as_ref().map(|s| s.search.letter) {
                    self.ask_drives();
                    self.search_space(l);
                }
            }
            Do::Cancel => match sp.scan.as_mut().and_then(|s| s.next.take()) {
                Some((next, _)) => {
                    next.stop();
                    self.later(Tick::Trim, 5000);
                }
                None => return self.close_room(),
            },
            Do::Tab(tab) => {
                sp.tab = tab;
                if tab == Tab::Folders {
                    self.set_field(None);
                    // What was found among the files is somewhere in the folders.
                    if let Some(at) = self.st.space.scan.as_ref().and_then(|s| s.pick.as_ref()).map(Pick::at) {
                        self.pick(Pick::Folder(at), true);
                    }
                } else if let Some(s) = &mut sp.scan {
                    s.pick = None;
                }
                self.read_space();
            }
            Do::Pick(p, map) => {
                let Some(s) = &sp.scan else { return };
                let again = s.pick.as_ref() == Some(&p);
                match (&p, map) {
                    (Pick::Folder(i), true) if again => self.fill_map(*i),
                    (Pick::Folder(_) | Pick::Files(_), false) if again => self.fold(p),
                    _ => self.pick(p, map),
                }
                self.read_space();
            }
            Do::Fold(p) => {
                self.fold(p);
                self.read_space();
            }
            Do::Into(i) => {
                self.pick(Pick::Folder(i), true);
                self.fill_map(i);
                self.read_space();
            }
            Do::Kind(k) => {
                sp.kind = k;
                self.read_space();
            }
            Do::Age(n) => {
                sp.age = n;
                self.read_space();
            }
            Do::Reveal(path) => {
                util::reveal(&path);
            }
            Do::Ask => {
                if sp.throwing.is_none() && sp.scan.as_ref().and_then(|s| s.chosen.as_ref()).is_some_and(|c| c.may_go) {
                    (sp.throwing, sp.asked) = (Some(Throwing::Sure), Some(Instant::now()));
                }
            }
            // The question stays.
            Do::Throw if sp.asked.is_some_and(|t| hasty(t.elapsed(), tray::double_click_time())) => {}
            Do::Throw => self.throw(),
            Do::Keep => {}
        }
        self.dirty |= topic::DISKS | topic::VIEW;
    }
    fn look_into(&mut self, letter: char) {
        let now = util::local_now();
        let fresh = |s: &Scan| s.search.letter == letter && (s.next.is_some() || s.at.is_none_or(|at| (0..OLD).contains(&(now - at))));
        if !self.st.space.scan.as_ref().is_some_and(fresh) {
            self.search_space(letter);
        }
    }
    fn pick(&mut self, p: Pick, follow: bool) {
        let Some(s) = &mut self.st.space.scan else { return };
        if follow {
            s.unfold(p.at());
        }
        s.follow = follow;
        // It has to be somewhere on the map.
        let top = {
            let t = s.search.tree();
            t.way(s.top).into_iter().rev().find(|i| t.below(p.at(), *i)).unwrap_or(0)
        };
        if top != s.top {
            (s.came, s.top) = (Some(s.top), top);
        }
        s.pick = Some(p);
    }
    fn fill_map(&mut self, i: u32) {
        let Some(s) = &mut self.st.space.scan else { return };
        // One without anything in it would be an empty map.
        if i != s.top && s.search.tree().bytes(i).0 > 0 {
            (s.came, s.top) = (Some(s.top), i);
        }
    }
    fn fold(&mut self, p: Pick) {
        let Some(s) = &mut self.st.space.scan else { return };
        s.follow = false;
        let alone = |i: u32| s.search.tree().within(i).is_empty();
        let p = match p {
            Pick::Folder(i) if alone(i) => Pick::Files(i),
            p => p,
        };
        match p {
            Pick::Folder(i) => {
                if !s.open.remove(&i) {
                    s.open.insert(i);
                }
            }
            Pick::Files(i) if s.inside.take_if(|f| f.0 == i).is_none() => {
                // The files of a folder are not kept, but read when they are to be seen.
                let (link, search) = (self.link.clone(), s.search.clone());
                util::thread("space", move || {
                    let path = search.tree().path(i);
                    link.send(Msg::Space(search, News::Files(i, space::files(&path, i))));
                });
            }
            _ => {}
        }
    }
    fn throw(&mut self) {
        let sp = &mut self.st.space;
        let Some((s, c)) = sp.scan.as_ref().and_then(|s| Some((s, s.chosen.clone()?))).filter(|x| x.1.may_go && sp.throwing == Some(Throwing::Sure)) else { return };
        let Some(pick) = s.pick.clone() else { return };
        let (link, search) = (self.link.clone(), s.search.clone());
        sp.throwing = Some(Throwing::Busy(c.name.clone()));
        util::thread("throw", move || {
            let done = trash::throw(&c.path, c.bytes).map(|_| ());
            link.send(Msg::Space(search, News::Thrown(pick, c.name, done)));
        });
    }
    fn thrown(&mut self, from: Arc<Search>, p: Pick, name: String, done: Result<(), Refused>) {
        if self.room.is_none() {
            self.say(if done.is_ok() { tr("Moved to the Recycle Bin") } else { tr("That did not work") }, &name);
        }
        self.st.space.throwing = Some(match done {
            Ok(()) => Throwing::Gone(name),
            Err(why) => Throwing::Refused(name, why),
        });
        self.dirty |= topic::VIEW;
        if done.is_err() {
            return;
        }
        let names = from.tree().names(p.at());
        let Some(s) = self.st.space.scan.as_mut().filter(|s| s.search.letter == from.letter) else { return };
        {
            // Another result may be on show by now.
            let mut t = s.search.tree();
            let (i, there) = t.find(&names);
            match &p {
                _ if !there => {}
                Pick::Folder(_) => t.throw_folder(i),
                Pick::File(f) => t.throw_file(i, &f.name, f.bytes),
                Pick::Files(_) => {}
            }
            let gone = |at: u32| t.below(at, i);
            if matches!(p, Pick::Folder(_)) && there && gone(s.top) {
                (s.top, s.came) = (t.way(i).into_iter().rev().nth(1).unwrap_or(0), None);
            }
        }
        (s.pick, s.follow) = (None, false);
        if let (Some(inside), Pick::File(f)) = (&mut s.inside, &p) {
            inside.1.retain(|x| x.name != f.name);
        }
        match (&s.next, s.at) {
            // It may have been there already, and would have counted it.
            (Some(_), _) => self.search_space(from.letter),
            (None, Some(at)) => {
                let search = s.search.clone();
                util::thread("space", move || search.save(at));
            }
            _ => {}
        }
        self.read_space();
    }
    /// How full the drives are.
    pub fn ask_drives(&self) {
        let link = self.link.clone();
        util::thread("space", move || link.send(Msg::Full(stats::disks())));
    }
    pub fn on_drives(&mut self, all: Vec<Disk>) {
        if self.room.is_none() || all.is_empty() {
            return;
        }
        self.st.space.drives = all;
        if self.st.space.scan.is_none() {
            let first = self.st.space.drives[0].letter;
            self.look_into(first);
        }
        self.read_space();
        self.dirty |= topic::VIEW;
    }
    fn open_room(&mut self, monitor: isize, letter: Option<char>) {
        self.close(false);
        if !self.show_room(monitor) {
            return;
        }
        let sp = &mut self.st.space;
        if sp.drives.is_empty() {
            sp.drives = self.st.stats.disks.clone();
        }
        sp.homes = trash::homes();
        let letter = letter.or(sp.scan.as_ref().map(|s| s.search.letter)).or(sp.drives.first().map(|d| d.letter));
        self.ask_drives();
        if let Some(l) = letter {
            self.look_into(l);
        }
        self.read_space();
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
    pub fn read_space(&mut self) {
        let used = self.st.space.scan.as_ref().map_or(0, |s| self.used(s.search.letter));
        let text = self.st.draft(Field::Files).to_string();
        let sp = &mut self.st.space;
        let before = (sp.age > 0).then(|| util::now() - AGES[sp.age.min(AGES.len() - 1)] * 86400);
        if let Some(s) = &mut sp.scan {
            s.read(used, &Wanted { kind: sp.kind, before, text: &text }, &sp.homes);
        }
    }
    fn forget_space(&mut self) {
        if let Some(s) = self.st.space.scan.take() {
            s.searches().for_each(|s| s.stop());
        }
        self.st.space = Space::default();
        self.later(Tick::Trim, 5000);
    }
    /// Nobody has it on show any more. What was found stays for a while, and what is still looked for is found.
    pub fn left_space(&mut self) {
        let sp = &mut self.st.space;
        if !matches!(sp.throwing, Some(Throwing::Busy(_))) {
            sp.throwing = None;
        }
        self.st.drafts.remove(&Field::Files);
        (self.st.space.kind, self.st.space.age) = (None, 0);
        self.later(Tick::Space, KEPT);
    }
    /// Give the memory back if nobody has it on show any more.
    pub fn leave_space(&mut self) {
        match &self.st.space.scan {
            Some(s) if self.room.is_some() || s.at.is_none() || s.next.is_some() => self.later(Tick::Space, KEPT),
            Some(_) => self.forget_space(),
            None => {}
        }
    }
    /// A game needs the drive for itself.
    pub fn pause_space(&mut self) {
        if let Some(s) = &self.st.space.scan {
            s.searches().for_each(|s| s.pause(self.game));
            self.dirty |= topic::DISKS;
        }
    }
    pub fn on_space(&mut self, from: Arc<Search>, news: News) {
        let news = match news {
            News::Thrown(p, name, done) => return self.thrown(from, p, name, done),
            n => n,
        };
        // Another drive may have been chosen in the meantime.
        let Some(s) = self.st.space.scan.as_mut().filter(|s| s.searches().any(|s| Arc::ptr_eq(s, &from))) else { return };
        let mut dirty = topic::DISKS | topic::VIEW;
        match news {
            News::Files(at, files) => {
                if Arc::ptr_eq(&s.search, &from) {
                    s.inside = Some((at, files));
                    self.read_space();
                }
            }
            // The new one may have been faster.
            News::Saved(old, at) => {
                if s.at.is_none() {
                    s.change(old, at);
                    s.next = Some((from, 0));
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
                    self.later(Tick::Trim, 5000);
                    self.later(Tick::Space, KEPT);
                    self.ask_drives();
                    self.read_space();
                } else if next {
                    // Only how far it has got is news.
                    dirty = topic::DISKS;
                    if let Some((n, found)) = &mut s.next {
                        *found = n.tree().bytes(0).0;
                    }
                } else if self.room.is_some() {
                    self.read_space();
                }
            }
            News::Thrown(..) => {}
        }
        self.dirty |= dirty;
    }
    /// A key while the keyboard belongs to this page.
    pub fn space_key(&mut self, k: SpaceKey) {
        let Some(monitor) = self.room.as_ref().map(|r| r.m.id) else { return };
        let sure = self.st.space.throwing == Some(Throwing::Sure);
        let Some(s) = &self.st.space.scan else {
            return if k == SpaceKey::Leave {
                self.close_room()
            };
        };
        let does = match (k, &s.pick) {
            (SpaceKey::Leave, _) if sure => Do::Keep,
            (SpaceKey::Leave, _) if !self.st.draft(Field::Files).is_empty() => {
                self.st.drafts.remove(&Field::Files);
                self.dirty |= topic::EDIT;
                return self.edited(Field::Files);
            }
            (SpaceKey::Leave, _) => Do::Close,
            (SpaceKey::Next(by), _) => {
                let Some(p) = s.beside(self.st.space.tab, by) else { return };
                self.pick(p, true);
                self.read_space();
                self.st.space.throwing.take_if(|t| !matches!(t, Throwing::Busy(_)));
                self.dirty |= topic::VIEW;
                return;
            }
            (SpaceKey::Open(on), Some(p)) if s.rows.iter().any(|r| r.sort == Sort::One(p.clone()) && r.open == Some(!on)) => Do::Fold(p.clone()),
            (SpaceKey::Into, Some(Pick::Folder(i))) if !sure => Do::Into(*i),
            // Enter must not throw anything away by a slip.
            (SpaceKey::Throw, Some(_)) => Do::Ask,
            _ => return,
        };
        self.space(does, monitor);
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpaceKey {
    Leave,
    Next(isize),
    Open(bool),
    Into,
    Throw,
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: Wanted = Wanted { kind: None, before: None, text: "" };
    fn scan() -> Scan {
        let search = Arc::new(Search::new('Q'));
        {
            let mut t = search.tree();
            let names: Vec<String> = (0..ROWS + 5).map(|n| format!("f{n}")).collect();
            let first = t.fill(0, names.iter().map(|n| n.as_str()), 500 << 10, 2);
            for n in 0..names.len() as u32 {
                t.fill(first + n, [].into_iter(), if n == 0 { 1000 << 10 } else { 1 << 10 }, 1);
            }
            for (name, bytes, written) in [("large.zip", 700, 5), ("clip.mp4", 300, 50)] {
                t.offer(File { bytes: bytes << 10, at: first, name: name.into(), written });
            }
        }
        Scan::new(search)
    }
    #[test]
    fn a_double_click_is_no_answer() {
        let ms = Duration::from_millis;
        assert!(hasty(ms(0), ms(500)) && hasty(ms(600), ms(500)));
        assert!(!hasty(ms(750), ms(500)));
    }
    #[test]
    fn the_rows_add_up() {
        let mut s = scan();
        s.at = Some(1);
        s.read(5000 << 10, &ALL, &[]);
        let kinds: Vec<_> = s.rows.iter().take(4).map(|r| (r.sort.clone(), r.bytes >> 10)).collect();
        assert_eq!(kinds[..3], [(Sort::Hidden, 3396), (Sort::One(Pick::Folder(1)), 1000), (Sort::One(Pick::Files(0)), 500)], "the largest first");
        assert_eq!((s.rows.last().unwrap().sort.clone(), s.rows.last().unwrap().bytes >> 10), (Sort::Smaller, 5));
        assert_eq!(s.rows.iter().map(|r| r.bytes).sum::<u64>(), 5000 << 10);
        assert!((s.rows.iter().map(|r| r.share).sum::<f32>() - 1.0).abs() < 1e-3);
        assert_eq!((s.groups.len(), s.rows[1].group, s.rows[2].group), (COLORS, Some(0), None));
    }
    #[test]
    fn a_folder_shows_what_is_in_it_only_while_it_is_open() {
        let mut s = scan();
        {
            let mut t = s.search.tree();
            let deep = t.fill(2, ["deep"].into_iter(), 3000 << 10, 4);
            t.fill(deep, [].into_iter(), 10 << 10, 1);
        }
        s.read(0, &ALL, &[]);
        let n = s.rows.len();
        assert_eq!((s.rows[0].sort.clone(), s.rows[0].open), (Sort::One(Pick::Folder(2)), Some(false)));
        s.open.insert(2);
        s.read(0, &ALL, &[]);
        assert_eq!((s.rows.len(), s.rows[1].depth, s.rows[1].sort.clone(), s.rows[1].group), (n + 2, 1, Sort::One(Pick::Files(2)), Some(0)));
        // One with nothing but files has them right below it.
        s.inside = Some((1, vec![File { bytes: 700 << 10, at: 1, name: "large.zip".into(), written: 5 }]));
        s.read(0, &ALL, &[]);
        assert_eq!((s.rows[3].sort.clone(), s.rows[3].open), (Sort::One(Pick::Folder(1)), Some(true)));
        assert_eq!((s.rows[4].depth, s.rows[4].name.as_str(), (s.rows[4].share * 10.0).round(), s.rows[4].group), (1, "large.zip", 7.0, Some(1)));
        (s.open, s.inside) = (HashSet::new(), None);
        s.read(0, &ALL, &[]);
        assert_eq!(s.rows.len(), n);
    }
    #[test]
    fn only_the_files_that_are_wanted() {
        let mut s = scan();
        let mut names = |w: Wanted| {
            s.read(0, &w, &[]);
            s.largest.iter().map(|r| r.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(ALL), ["large.zip", "clip.mp4"]);
        assert_eq!(names(Wanted { kind: Some(Kind::Video), ..ALL }), ["clip.mp4"]);
        assert_eq!(names(Wanted { before: Some(20), ..ALL }), ["large.zip"]);
        assert_eq!(names(Wanted { text: " F0\\CL", ..ALL }), ["clip.mp4"], "the folder counts as well");
        assert!(names(Wanted { text: "none", ..ALL }).is_empty());
        // The longest line belongs to the largest of those on show.
        s.read(0, &Wanted { kind: Some(Kind::Video), ..ALL }, &[]);
        assert_eq!((s.largest[0].share, s.largest[0].place.as_str(), s.largest[0].group), (1.0, r"Q:\f0", Some(0)));
    }
    #[test]
    fn what_is_chosen_says_what_it_is() {
        let mut s = scan();
        s.pick = Some(Pick::File(s.search.tree().largest()[0].clone()));
        s.read(0, &ALL, &[]);
        let c = s.chosen.clone().unwrap();
        assert_eq!((c.path.as_str(), c.files, c.written, c.may_go), (r"Q:\f0\large.zip", None, Some(5), false), "not before all was found");
        s.at = Some(1);
        s.read(0, &ALL, &[]);
        assert!(s.chosen.as_ref().unwrap().may_go);
        s.read(0, &ALL, &[r"Q:\f0\large.zip".into()]);
        assert!(!s.chosen.as_ref().unwrap().may_go);
        assert_eq!(s.way.iter().map(|w| w.1.as_str()).collect::<Vec<_>>(), ["Q:", "f0"]);
        s.pick = Some(Pick::Folder(0));
        s.read(0, &ALL, &[]);
        assert!(!s.chosen.unwrap().may_go, "a whole drive");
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
        (s.top, s.pick, s.open) = (3, Some(Pick::Files(2)), HashSet::from([1, 2]));
        s.change(new(&["new", "a", "b"]), 9);
        assert_eq!((s.top, s.pick.clone(), s.at), (4, Some(Pick::Files(3)), Some(9)));
        assert_eq!(s.open, HashSet::from([2, 3]));
        // The first search of a drive takes its own place.
        s.change(s.search.clone(), 9);
        assert_eq!(s.top, 4);
        s.change(new(&["a", "c"]), 10);
        assert_eq!((s.top, s.pick.clone(), s.open.clone()), (0, None, HashSet::from([1])), "it is gone, and what it was in as well");
    }
    #[test]
    fn the_arrows_go_from_line_to_line() {
        let mut s = scan();
        s.read(0, &ALL, &[]);
        assert_eq!(s.beside(Tab::Folders, 1), Some(Pick::Folder(1)), "the first, if nothing is chosen");
        s.pick = Some(Pick::Folder(1));
        assert_eq!((s.beside(Tab::Folders, 1), s.beside(Tab::Folders, -1)), (Some(Pick::Files(0)), Some(Pick::Folder(1))));
        s.largest.clear();
        assert_eq!(s.beside(Tab::Files, 1), None);
    }
}
