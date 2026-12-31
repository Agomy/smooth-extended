//! What takes up the space on a drive: how much there is in each folder, and which files are the largest.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// How many of the largest files are kept.
pub const LARGEST: usize = 100;
/// Beyond this a number of a file is none of NTFS, which counts them from the start of its table.
const RECORDS: u64 = 1 << 28;
/// In front of a tree in a file. Another number for another order.
const MARK: &[u8] = b"Smooth space 1\n";

/// A drive has hundreds of thousands of folders, so each is small and all names are in one text.
struct Folder {
    parent: u32,
    name: (u32, u16),
    /// The files that are directly in it, and everything below it.
    own: u64,
    all: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct File {
    pub bytes: u64,
    /// The folder it is in.
    pub at: u32,
    pub name: String,
    /// When it was written to, in seconds since 1970.
    pub written: i64,
}
/// The folders of a drive. The first, 0, is the drive itself.
pub struct Tree {
    folders: Vec<Folder>,
    names: String,
    /// What the Explorer calls those that it calls something else.
    called: HashMap<u32, String>,
    largest: BinaryHeap<Reverse<File>>,
    pub files: u64,
}

impl Tree {
    /// `root`: as in a path, `C:`.
    pub fn new(root: &str) -> Self {
        let mut t = Tree { folders: vec![], names: String::new(), called: HashMap::new(), largest: BinaryHeap::new(), files: 0 };
        t.push(0, root);
        t
    }
    fn push(&mut self, parent: u32, name: &str) -> u32 {
        let from = self.names.len() as u32;
        self.names.push_str(name);
        self.folders.push(Folder { parent, name: (from, name.len() as u16), own: 0, all: 0 });
        self.folders.len() as u32 - 1
    }
    /// What was found in a folder. The numbers of the folders in it count up from the one that is returned.
    pub fn fill<'a>(&mut self, at: u32, folders: impl Iterator<Item = &'a str>, own: u64, files: u64) -> u32 {
        let first = self.folders.len() as u32;
        for name in folders {
            self.push(at, name);
        }
        self.files += files;
        self.folders[at as usize].own += own;
        let mut up = Some(at);
        while let Some(i) = up {
            self.folders[i as usize].all += own;
            up = self.above(i);
        }
        first
    }
    /// How large a file has to be to be one of the largest.
    pub fn least(&self) -> u64 {
        self.largest.peek().filter(|_| self.largest.len() >= LARGEST).map_or(1, |f| f.0.bytes + 1)
    }
    pub fn offer(&mut self, f: File) {
        if f.bytes >= self.least() {
            self.largest.push(Reverse(f));
            if self.largest.len() > LARGEST {
                self.largest.pop();
            }
        }
    }
    pub fn call(&mut self, at: u32, name: String) {
        self.called.insert(at, name);
    }
    /// The largest files, the very largest first.
    pub fn largest(&self) -> Vec<File> {
        let mut all: Vec<File> = self.largest.iter().map(|f| f.0.clone()).collect();
        all.sort_by(|a, b| b.cmp(a));
        all
    }
    /// The folders in this one that have something in them, the largest first.
    pub fn within(&self, at: u32) -> Vec<(u32, u64)> {
        let mut all: Vec<_> = (1..).zip(self.folders.iter().skip(1)).filter(|(_, f)| f.parent == at && f.all > 0).map(|(i, f)| (i, f.all)).collect();
        all.sort_by_key(|(i, all)| (Reverse(*all), *i));
        all
    }
    pub fn above(&self, at: u32) -> Option<u32> {
        (at > 0).then(|| self.folders[at as usize].parent)
    }
    /// Everything in it, and what lies directly in it.
    pub fn bytes(&self, at: u32) -> (u64, u64) {
        let f = &self.folders[at as usize];
        (f.all, f.own)
    }
    fn name(&self, at: u32) -> &str {
        let (from, len) = self.folders[at as usize].name;
        &self.names[from as usize..][..len as usize]
    }
    /// The name to show.
    pub fn title(&self, at: u32) -> &str {
        self.called.get(&at).map_or_else(|| self.name(at), |s| s)
    }
    /// From the drive down to this folder.
    pub fn way(&self, at: u32) -> Vec<u32> {
        let mut all: Vec<u32> = std::iter::successors(Some(at), |i| self.above(*i)).collect();
        all.reverse();
        all
    }
    pub fn path(&self, at: u32) -> String {
        let names: Vec<&str> = self.way(at).into_iter().map(|i| self.name(i)).collect();
        // A drive alone is not its first folder: that needs the stroke.
        if names.len() == 1 {
            format!("{}\\", names[0])
        } else {
            names.join("\\")
        }
    }
    /// The folder with these names from the drive down, or how far one gets, and whether that is all the way.
    pub fn find(&self, names: &[String]) -> (u32, bool) {
        let mut at = 0;
        for name in names {
            match (1..self.folders.len() as u32).find(|i| self.folders[*i as usize].parent == at && self.name(*i) == name) {
                Some(i) => at = i,
                None => return (at, false),
            }
        }
        (at, true)
    }
    /// The names `find` wants.
    pub fn names(&self, at: u32) -> Vec<String> {
        self.way(at).into_iter().skip(1).map(|i| self.name(i).to_string()).collect()
    }
    /// All of it, to be read again by `from_bytes`. `serial`: the number of the drive, as another one may get its letter.
    pub fn to_bytes(&self, serial: u32, at: i64) -> Vec<u8> {
        let mut b = Vec::with_capacity(MARK.len() + self.names.len() + self.folders.len() * 14 + 16384);
        b.extend_from_slice(MARK);
        b.extend_from_slice(&serial.to_le_bytes());
        b.extend_from_slice(&at.to_le_bytes());
        b.extend_from_slice(&self.files.to_le_bytes());
        let text = |b: &mut Vec<u8>, s: &str| {
            b.extend_from_slice(&(s.len() as u16).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        };
        b.extend_from_slice(&(self.folders.len() as u32).to_le_bytes());
        for (i, f) in self.folders.iter().enumerate() {
            b.extend_from_slice(&f.parent.to_le_bytes());
            b.extend_from_slice(&f.own.to_le_bytes());
            text(&mut b, self.name(i as u32));
        }
        b.extend_from_slice(&(self.called.len() as u32).to_le_bytes());
        for (i, name) in &self.called {
            b.extend_from_slice(&i.to_le_bytes());
            text(&mut b, name);
        }
        b.extend_from_slice(&(self.largest.len() as u32).to_le_bytes());
        for Reverse(f) in &self.largest {
            b.extend_from_slice(&f.at.to_le_bytes());
            b.extend_from_slice(&f.bytes.to_le_bytes());
            b.extend_from_slice(&f.written.to_le_bytes());
            text(&mut b, &f.name);
        }
        b
    }
    /// A tree and when it was made. Nothing if it is of another drive or damaged.
    pub fn from_bytes(b: &[u8], serial: u32) -> Option<(Tree, i64)> {
        let mut r = Reader(b.strip_prefix(MARK)?);
        if r.u32()? != serial {
            return None;
        }
        let at = r.u64()? as i64;
        let mut t = Tree { folders: vec![], names: String::new(), called: HashMap::new(), largest: BinaryHeap::new(), files: r.u64()? };
        for i in 0..r.u32()? {
            let (parent, own) = (r.u32()?, r.u64()?);
            // Every folder comes after the one it is in.
            if parent >= i.max(1) {
                return None;
            }
            t.push(parent, r.text()?);
            let f = t.folders.last_mut()?;
            (f.own, f.all) = (own, own);
        }
        for i in (1..t.folders.len()).rev() {
            let (parent, all) = (t.folders[i].parent as usize, t.folders[i].all);
            t.folders[parent].all = t.folders[parent].all.checked_add(all)?;
        }
        let known = |i: u32| ((i as usize) < t.folders.len()).then_some(i);
        let (mut called, mut largest) = (HashMap::new(), vec![]);
        for _ in 0..r.u32()? {
            called.insert(known(r.u32()?)?, r.text()?.to_string());
        }
        for _ in 0..r.u32()? {
            largest.push(File { at: known(r.u32()?)?, bytes: r.u64()?, written: r.u64()? as i64, name: r.text()?.into() });
        }
        t.called = called;
        largest.into_iter().for_each(|f| t.offer(f));
        t.settle();
        (!t.folders.is_empty()).then_some((t, at))
    }
    /// Give back what was kept ready for more.
    pub fn settle(&mut self) {
        self.folders.shrink_to_fit();
        self.names.shrink_to_fit();
    }
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn text(&mut self) -> Option<&'a str> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().ok()?);
        std::str::from_utf8(self.take(n as usize)?).ok()
    }
}

/// Files that were counted already. One can have several names, as thousands in the folder of Windows do, but it is there only once.
#[derive(Default)]
pub struct Seen(Vec<u64>);
impl Seen {
    /// Whether this is the first time. `id`: its number on an NTFS drive.
    pub fn first(&mut self, id: u64) -> bool {
        // What is in front says how often the place was used again.
        let n = id & 0xffff_ffff_ffff;
        if n >= RECORDS {
            return true;
        }
        let (word, bit) = ((n / 64) as usize, 1 << (n % 64));
        if word >= self.0.len() {
            self.0.resize((word + 1).next_multiple_of(4096), 0);
        }
        let new = self.0[word] & bit == 0;
        self.0[word] |= bit;
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(bytes: u64, name: &str) -> File {
        File { bytes, at: 0, name: name.into(), written: 0 }
    }
    #[test]
    fn a_folder_counts_all_that_is_below_it() {
        let mut t = Tree::new("C:");
        let a = t.fill(0, ["Users", "Windows", "Empty"].into_iter(), 5, 1);
        let deep = t.fill(a, ["Alex"].into_iter(), 0, 0);
        t.fill(deep, [].into_iter(), 100, 3);
        t.fill(a + 1, [].into_iter(), 40, 2);
        assert_eq!((t.bytes(0), t.bytes(a), t.files), ((145, 5), (100, 0), 6));
        assert_eq!(t.within(0), [(a, 100), (a + 1, 40)], "the largest first, and nothing empty");
        assert_eq!((t.path(deep), t.path(0)), (r"C:\Users\Alex".into(), r"C:\".into()));
        t.call(a, "Benutzer".into());
        assert_eq!((t.title(a), t.title(deep), t.path(a)), ("Benutzer", "Alex", r"C:\Users".into()), "the path stays the real one");
        assert_eq!((t.way(deep), t.above(0)), (vec![0, a, deep], None));
    }
    #[test]
    fn what_was_found_is_there_again() {
        let mut t = Tree::new("C:");
        let a = t.fill(0, ["Users", "Grüße 👍"].into_iter(), 5, 1);
        let deep = t.fill(a, ["Alex"].into_iter(), 7, 1);
        t.fill(deep, [].into_iter(), 100, 3);
        t.call(a, "Benutzer".into());
        t.offer(File { bytes: 90, at: deep, name: "ü.bin".into(), written: -5 });
        let b = t.to_bytes(77, 1234);
        let (r, at) = Tree::from_bytes(&b, 77).unwrap();
        assert_eq!((at, r.files, r.bytes(0), r.bytes(a), r.title(a), r.title(a + 1)), (1234, 5, (112, 5), (107, 7), "Benutzer", "Grüße 👍"));
        assert_eq!((r.largest(), r.path(deep)), (t.largest(), t.path(deep)));
        assert!(Tree::from_bytes(&b, 78).is_none(), "another drive");
        for n in 0..b.len() {
            assert!(Tree::from_bytes(&b[..n], 77).is_none(), "cut off at {n}");
        }
        // Whatever is wrong in it, it ends nothing.
        for n in MARK.len()..b.len() {
            let mut b = b.clone();
            b[n] ^= 0xff;
            let _ = Tree::from_bytes(&b, 77);
        }
        assert_eq!((r.find(&r.names(deep)), r.find(&["Users".into(), "gone".into()])), ((deep, true), (a, false)));
    }
    #[test]
    fn only_the_largest_files_are_kept() {
        let mut t = Tree::new("C:");
        assert_eq!(t.least(), 1, "an empty one takes up nothing");
        for n in 0..LARGEST as u64 * 3 {
            t.offer(file(n * 7919 % 301, "x"));
        }
        let all = t.largest();
        assert_eq!((all.len(), all[0].bytes, t.least()), (LARGEST, 300, all[LARGEST - 1].bytes + 1));
        assert!(all.windows(2).all(|w| w[0].bytes >= w[1].bytes));
    }
    #[test]
    fn a_file_with_two_names_counts_once() {
        let mut s = Seen::default();
        assert!(s.first(7) && !s.first(7) && s.first(8) && s.first(1_000_000) && !s.first(1_000_000));
        assert!(!s.first(3 << 48 | 7), "the same place in the table");
        assert!(s.first(RECORDS) && s.first(RECORDS), "not a number of NTFS");
    }
}
