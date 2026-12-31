//! Walks through a drive to see what takes up its space. It only reads the lists of the folders, never a file, and only what the user may see.
use smooth_core::space::{File, Seen, Tree};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;

/// Drives answer several questions at once, and more than this brings little.
const WALKERS: usize = 4;
/// What a list of files is read into.
const BUFFER: usize = 64 * 1024;
/// The Explorer has names of its own for some folders. Deeper than this they are of no interest.
const NAMED: usize = 3;

pub struct Search {
    pub letter: char,
    tree: Mutex<Tree>,
    seen: Option<Mutex<Seen>>,
    least: AtomicU64,
    queue: Mutex<Queue>,
    more: Condvar,
    stop: AtomicBool,
    pause: AtomicBool,
    done: AtomicBool,
}
#[derive(Default)]
struct Queue {
    left: Vec<u32>,
    /// Who may still find more.
    busy: usize,
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Search {
    pub fn new(letter: char) -> Self {
        Search {
            letter,
            tree: Mutex::new(Tree::new(&format!("{letter}:"))),
            // Only there the numbers of files are places in a table.
            seen: (file_system(letter) == "NTFS").then(Default::default),
            least: AtomicU64::new(1),
            queue: Mutex::new(Queue { left: vec![0], busy: 0 }),
            more: Condvar::new(),
            stop: AtomicBool::new(false),
            pause: AtomicBool::new(false),
            done: AtomicBool::new(false),
        }
    }
    /// One that is over, with what was found then and when that was, in local time.
    pub fn saved(letter: char) -> Option<(Self, i64)> {
        let b = crate::vault::read(place(letter)).ok()?;
        let (tree, at) = Tree::from_bytes(&b, serial(letter))?;
        let s = Search { tree: Mutex::new(tree), seen: None, ..Search::new(letter) };
        s.done.store(true, Relaxed);
        Some((s, at))
    }
    /// Keep it for the next time. The names of files say a lot, so it is sealed.
    pub fn save(&self, at: i64) {
        let b = self.tree().to_bytes(serial(self.letter), at);
        let b = crate::vault::seal(b);
        if crate::vault::sealed(&b) {
            let _ = smooth_core::store::write_atomic(&place(self.letter), &b);
        }
    }
    pub fn tree(&self) -> MutexGuard<'_, Tree> {
        lock(&self.tree)
    }
    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
        self.more.notify_all();
    }
    pub fn stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }
    pub fn pause(&self, on: bool) {
        self.pause.store(on, Relaxed);
    }
    pub fn paused(&self) -> bool {
        self.pause.load(Relaxed)
    }
    /// It has been everywhere.
    pub fn done(&self) -> bool {
        self.done.load(Relaxed)
    }
    /// Go through the whole drive. Comes back when that is done, or when it was stopped.
    pub fn run(&self) {
        std::thread::scope(|s| {
            for _ in 0..WALKERS {
                // Without one of them it takes longer, that is all.
                let _ = std::thread::Builder::new().name("space".into()).stack_size(256 * 1024).spawn_scoped(s, || self.walk());
            }
        });
        if !self.stopped() {
            self.tree().settle();
            self.done.store(true, Relaxed);
        }
    }
    fn walk(&self) {
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        // Of 8 bytes each, as the entries want it.
        let mut buffer = vec![0u64; BUFFER / 8];
        while let Some(at) = self.next() {
            while self.paused() && !self.stopped() {
                std::thread::sleep(Duration::from_millis(250));
            }
            let found = if self.stopped() { 0..0 } else { self.look(at, &mut buffer) };
            let mut q = lock(&self.queue);
            q.left.extend(found);
            q.busy -= 1;
            drop(q);
            self.more.notify_all();
        }
    }
    fn next(&self) -> Option<u32> {
        let mut q = lock(&self.queue);
        loop {
            if self.stopped() {
                return None;
            }
            if let Some(at) = q.left.pop() {
                q.busy += 1;
                return Some(at);
            }
            if q.busy == 0 {
                self.more.notify_all();
                return None;
            }
            q = self.more.wait(q).unwrap_or_else(PoisonError::into_inner);
        }
    }
    /// Look at one folder. Returns those in it.
    fn look(&self, at: u32, buffer: &mut [u64]) -> std::ops::Range<u32> {
        let (path, depth) = {
            let t = self.tree();
            (t.path(at), t.way(at).len())
        };
        let (mut folders, mut files, mut ids) = (vec![], vec![], vec![]);
        let least = self.least.load(Relaxed);
        list(&path, buffer, |e| match e.kind() {
            Kind::Folder => folders.push((e.name(), e.special())),
            Kind::File => {
                let bytes = e.bytes();
                ids.push((e.0.FileId as u64, bytes));
                if bytes >= least {
                    files.push((ids.len() - 1, e.file(at)));
                }
            }
            Kind::Elsewhere => {}
        });
        let called: Vec<Option<String>> = folders.iter().map(|(n, special)| (*special && depth <= NAMED).then(|| title(&format!("{}\\{n}", path.trim_end_matches('\\')), n)).flatten()).collect();
        let count = ids.len() as u64;
        if let Some(seen) = &self.seen {
            let mut seen = lock(seen);
            // A list may not know the size of a file yet that has just got another name. Then the other name tells it.
            let mut first = |(id, bytes): &(u64, u64)| *bytes > 0 && seen.first(*id);
            let new: Vec<bool> = ids.iter().map(&mut first).collect();
            let mut keep = new.iter();
            ids.retain(|_| *keep.next().unwrap());
            files.retain(|(n, _)| new[*n]);
        }
        let mut t = self.tree();
        let first = t.fill(at, folders.iter().map(|f| f.0.as_str()), ids.iter().map(|i| i.1).sum(), count);
        for (i, name) in (first..).zip(called) {
            if let Some(name) = name {
                t.call(i, name);
            }
        }
        for (_, f) in files {
            t.offer(f);
        }
        self.least.store(t.least(), Relaxed);
        first..first + folders.len() as u32
    }
}

/// The largest files that lie directly in this folder.
pub fn files(path: &str, at: u32) -> Vec<File> {
    let mut all = vec![];
    list(path, &mut vec![0u64; BUFFER / 8], |e| {
        if matches!(e.kind(), Kind::File) && e.bytes() >= 1024 {
            all.push(e.file(at));
        }
    });
    all.sort_by(|a, b| b.cmp(a));
    all.truncate(smooth_core::space::LARGEST);
    all
}

struct Entry<'a>(&'a FILE_ID_BOTH_DIR_INFO, &'a [u16]);
enum Kind {
    File,
    Folder,
    /// A way to another place, which is counted there, or something that is only in the cloud.
    Elsewhere,
}
impl Entry<'_> {
    fn has(&self, what: FILE_FLAGS_AND_ATTRIBUTES) -> bool {
        self.0.FileAttributes & what.0 != 0
    }
    fn kind(&self) -> Kind {
        if !self.has(FILE_ATTRIBUTE_DIRECTORY) {
            return Kind::File;
        }
        // For such a folder this says what sort of way it is. Those of OneDrive are folders like others.
        let cloud = self.0.EaSize & 0xffff_0fff == 0x9000_001a;
        // Looking into one that is not here would fetch it.
        if self.has(FILE_ATTRIBUTE_REPARSE_POINT) && !cloud || self.has(FILE_ATTRIBUTE_RECALL_ON_OPEN) {
            return Kind::Elsewhere;
        }
        Kind::Folder
    }
    /// What it takes up here: less than its size if it is compressed, and nothing if it is only in the cloud.
    fn bytes(&self) -> u64 {
        self.0.AllocationSize.max(0) as u64
    }
    fn name(&self) -> String {
        String::from_utf16_lossy(self.1)
    }
    /// Windows marks folders that have a look or a name of their own.
    fn special(&self) -> bool {
        self.has(FILE_ATTRIBUTE_READONLY) || self.has(FILE_ATTRIBUTE_SYSTEM)
    }
    fn file(&self, at: u32) -> File {
        File { bytes: self.bytes(), at, name: self.name(), written: self.0.LastWriteTime / 10_000_000 - 11_644_473_600 }
    }
}

/// Tell what is in a folder. Nothing, if it may not be read.
fn list(path: &str, buffer: &mut [u64], mut tell: impl FnMut(Entry)) {
    // In front of a path this allows it to be of any length.
    let path = HSTRING::from(format!(r"\\?\{path}"));
    unsafe {
        let all = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let Ok(h) = CreateFileW(&path, FILE_LIST_DIRECTORY.0, all, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else { return };
        let size = size_of_val(buffer);
        while GetFileInformationByHandleEx(h, FileIdBothDirectoryInfo, buffer.as_mut_ptr() as _, size as u32).is_ok() {
            let mut at = 0usize;
            loop {
                // Windows puts each of them at a multiple of eight, and its name behind it.
                let from = (buffer.as_ptr() as *const u8).add(at);
                let info = &*(from as *const FILE_ID_BOTH_DIR_INFO);
                let name = std::slice::from_raw_parts(from.add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName)) as *const u16, info.FileNameLength as usize / 2);
                if name != [b'.' as u16] && name != [b'.' as u16; 2] {
                    tell(Entry(info, name));
                }
                if info.NextEntryOffset == 0 {
                    break;
                }
                at += info.NextEntryOffset as usize;
            }
        }
        let _ = CloseHandle(h);
    }
}
/// What the Explorer calls a folder, if that is not its name.
fn title(path: &str, name: &str) -> Option<String> {
    let mut f = SHFILEINFOW::default();
    let done = unsafe { SHGetFileInfoW(&HSTRING::from(path), Default::default(), Some(&mut f), size_of::<SHFILEINFOW>() as u32, SHGFI_DISPLAYNAME) };
    let called = crate::util::text(&{ f.szDisplayName });
    (done != 0 && !called.is_empty() && called != name).then_some(called)
}
fn place(letter: char) -> std::path::PathBuf {
    crate::util::data_dir().join(format!("space-{letter}.bin"))
}
/// A number the drive got when it was formatted.
fn serial(letter: char) -> u32 {
    let mut n = 0;
    unsafe {
        let _ = GetVolumeInformationW(&HSTRING::from(format!("{letter}:\\")), None, Some(&mut n), None, None, None);
    }
    n
}
fn file_system(letter: char) -> String {
    let mut b = [0u16; 32];
    unsafe {
        let _ = GetVolumeInformationW(&HSTRING::from(format!("{letter}:\\")), None, None, None, None, Some(&mut b));
    }
    crate::util::text(&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A search that begins somewhere else than at the top of a drive.
    fn search(dir: &std::path::Path) -> Search {
        let path = dir.to_str().unwrap();
        Search { tree: Mutex::new(Tree::new(path)), ..Search::new(path.chars().next().unwrap()) }
    }
    #[test]
    fn a_folder_is_added_up_with_all_that_is_below_it() {
        let dir = std::env::temp_dir().join(format!("smooth-space-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(r"a\deep")).unwrap();
        std::fs::create_dir_all(dir.join("b")).unwrap();
        std::fs::write(dir.join(r"a\deep\large.bin"), vec![7; 3_000_000]).unwrap();
        std::fs::write(dir.join(r"b\grüße 👍.bin"), vec![7; 1_000_000]).unwrap();
        // The same file once more, under another name.
        std::fs::hard_link(dir.join(r"a\deep\large.bin"), dir.join(r"a\deep\again.bin")).unwrap();
        for n in 0..700 {
            std::fs::write(dir.join(format!(r"b\{n:0100}")), "").unwrap();
        }
        let s = search(&dir);
        s.run();
        let t = s.tree();
        let within: Vec<_> = t.within(0).into_iter().map(|(i, b)| (t.title(i).to_string(), b / 1_000_000)).collect();
        let largest = t.largest();
        let ntfs = s.seen.is_some();
        assert!(s.done() && t.files == 703, "{}", t.files);
        if ntfs {
            assert_eq!(within, [("a".into(), 3), ("b".into(), 1)]);
            assert_eq!(largest.len(), 2, "one with two names is there once");
        }
        let small = largest.last().unwrap();
        assert_eq!((small.name.as_str(), t.path(small.at)), ("grüße 👍.bin", dir.join("b").to_str().unwrap().into()));
        assert!((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 - small.written).abs() < 60);
        let direct = files(&t.path(small.at), small.at);
        assert_eq!(direct.len(), 1, "empty ones take up nothing");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn a_search_can_be_stopped() {
        let s = search(&std::env::temp_dir());
        s.stop();
        s.run();
        assert!(s.stopped() && !s.done() && s.tree().files == 0);
    }
    /// How long a whole drive takes: `cargo test -p smooth-platform --release space -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn measure_every_drive() {
        for d in crate::stats::disks() {
            let (s, from) = (Search::new(d.letter), std::time::Instant::now());
            s.run();
            let t = s.tree();
            let gb = |b: u64| b as f64 / 1073741824.0;
            println!("{}: {:.1?}, {} files, {:.1} of {:.1} GB", d.letter, from.elapsed(), t.files, gb(t.bytes(0).0), gb(d.total - d.free));
            let from = std::time::Instant::now();
            let b = t.to_bytes(1, 1);
            let (plain, made) = (b.len() >> 20, from.elapsed());
            let sealed = crate::vault::seal(b);
            let from = std::time::Instant::now();
            assert!(Tree::from_bytes(&crate::vault::unseal(sealed).unwrap(), 1).unwrap().0.bytes(0) == t.bytes(0));
            println!("{plain} MB, made in {made:.1?}, read in {:.1?}", from.elapsed());
            println!("{:?}", t.within(0).iter().take(12).map(|(i, b)| (t.title(*i), gb(*b) as u32)).collect::<Vec<_>>().len());
        }
    }
}
