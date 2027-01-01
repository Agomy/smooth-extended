//! The cores of the processor, and the threads that work on them.
use std::collections::HashMap;

/// The load of the threads of a core, 0–1. Some cores have only one.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Core {
    pub first: f32,
    pub second: Option<f32>,
}
impl Core {
    /// A core is as busy as the busier one of its threads: the mean would make one that has no time left look half idle.
    pub fn load(&self) -> f32 {
        self.second.map_or(self.first, |s| s.max(self.first))
    }
}
/// The load of each core, by its threads. `cores`: which of `logical` belong to each, as bits.
pub fn per_core(cores: &[u64], logical: &[f32]) -> Vec<Core> {
    let of = |m: &u64| {
        let mut l = logical.iter().take(64).enumerate().filter(|(i, _)| m >> i & 1 == 1).map(|l| *l.1);
        Some(Core { first: l.next()?, second: l.next() })
    };
    let v: Vec<Core> = cores.iter().filter_map(of).collect();
    if v.is_empty() {
        logical.iter().map(|l| Core { first: *l, second: None }).collect()
    } else {
        v
    }
}

/// A thread of a program. Its number alone may soon belong to another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thread {
    pub id: u32,
    pub pid: u32,
    pub started: u64,
    /// Processor time so far, in units of 100 ns.
    pub used: u64,
}
/// What the threads of a program do, each as a part of what one could do at most.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    /// The busiest ones, those first.
    pub top: [f32; 3],
    /// All of them together.
    pub sum: f32,
    pub count: usize,
    /// How many have a thread of the processor to themselves, and could use more.
    pub full: usize,
}
impl Work {
    fn rank(&mut self, v: f32) {
        if let Some(at) = self.top.iter().position(|t| v > *t) {
            self.top[at..].rotate_right(1);
            self.top[at] = v;
        }
    }
    pub fn add(&mut self, v: f32) {
        self.rank(v);
        self.sum += v;
        self.count += 1;
        self.full += (v > LIMIT) as usize;
    }
    /// Those of another process of the same program.
    pub fn join(&mut self, o: &Work) {
        o.top.iter().for_each(|v| self.rank(*v));
        self.sum += o.sum;
        self.count += o.count;
        self.full += o.full;
    }
    /// How many there are besides the busiest, and what they do together.
    pub fn rest(&self) -> (usize, f32) {
        (self.count.saturating_sub(self.top.len()), (self.sum - self.top.iter().sum::<f32>()).max(0.0))
    }
}
/// From here on a thread could use more than there is.
pub const LIMIT: f32 = 0.9;
/// Finds out how busy the threads are, from one look to the next.
#[derive(Default)]
pub struct Limits(HashMap<u32, (u64, u64)>);
impl Limits {
    /// Those of each process. `past`: how long ago the last look was, in units of 100 ns.
    pub fn next(&mut self, past: u64, all: &[Thread]) -> HashMap<u32, Work> {
        let mut out: HashMap<u32, Work> = HashMap::new();
        // The first time there is nothing to compare with.
        for t in all.iter().filter(|_| past > 0 && !self.0.is_empty()) {
            let worked = self.0.get(&t.id).filter(|o| o.0 == t.started).map_or(0, |o| t.used.saturating_sub(o.1));
            out.entry(t.pid).or_default().add((worked as f64 / past as f64).min(1.0) as f32);
        }
        self.0 = all.iter().map(|t| (t.id, (t.started, t.used))).collect();
        out
    }
    pub fn clear(&mut self) {
        self.0 = HashMap::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_core_is_as_busy_as_the_busier_of_its_threads() {
        let core = |first, second| Core { first, second };
        assert_eq!(per_core(&[0b0011, 0b1100], &[1.0, 0.0, 0.2, 0.3]), [core(1.0, Some(0.0)), core(0.2, Some(0.3))]);
        assert_eq!(per_core(&[0b011, 0b100, 0b1000], &[0.5, 0.25, 0.1]), [core(0.5, Some(0.25)), core(0.1, None)], "one that is not there does not count");
        assert_eq!(per_core(&[], &[0.5, 0.25]), [core(0.5, None), core(0.25, None)]);
        assert_eq!((core(0.2, Some(0.3)).load(), core(0.2, None).load()), (0.3, 0.2));
    }
    #[test]
    fn a_thread_at_its_limit_is_found() {
        let t = |id, started, used| Thread { id, pid: 7, started, used };
        let mut l = Limits::default();
        assert!(l.next(100, &[t(1, 5, 100), t(2, 5, 100), t(3, 4, 0)]).is_empty(), "nothing to compare with yet");
        let all = [t(1, 5, 195), t(2, 5, 150), t(3, 5, 195), t(4, 5, 195)];
        let w = l.next(100, &all)[&7];
        assert_eq!((w.full, w.count), (1, 4), "neither a new one nor another that got the number is at its limit");
        assert_eq!(w.top, [0.95, 0.5, 0.0]);
        assert!(l.next(0, &all).is_empty());
    }
    #[test]
    fn the_busiest_threads_of_all_processes_come_first() {
        let of = |all: &[f32]| {
            let mut w = Work::default();
            all.iter().for_each(|v| w.add(*v));
            w
        };
        let mut a = of(&[0.125, 0.5, 0.25, 0.0625]);
        assert_eq!((a.top, a.rest()), ([0.5, 0.25, 0.125], (1, 0.0625)));
        a.join(&of(&[1.0, 0.25]));
        assert_eq!((a.top, a.count, a.full, a.rest()), ([1.0, 0.5, 0.25], 6, 1, (3, 0.4375)));
        assert_eq!(of(&[0.5]).rest(), (0, 0.0));
    }
}
