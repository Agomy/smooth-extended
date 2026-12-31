//! What takes up the space on a drive: how much there is in each folder, and which files are the largest.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// How many of the largest files are kept.
pub const LARGEST: usize = 100;
/// Beyond this a number of a file is none of NTFS, which counts them from the start of its table.
const RECORDS: u64 = 1 << 28;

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
    /// Give back what was kept ready for more.
    pub fn settle(&mut self) {
        self.folders.shrink_to_fit();
        self.names.shrink_to_fit();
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
