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
/// Finds the threads that have a thread of the processor to themselves, and could use more.
#[derive(Default)]
pub struct Limits(HashMap<u32, (u64, u64)>);
impl Limits {
    /// How many each process has. `past`: how long ago the last look was, in units of 100 ns.
    pub fn next(&mut self, past: u64, all: &[Thread]) -> HashMap<u32, usize> {
        let mut out = HashMap::new();
        for t in all {
            let worked = self.0.get(&t.id).filter(|o| o.0 == t.started).map_or(0, |o| t.used.saturating_sub(o.1));
            if past > 0 && worked as f64 / past as f64 > 0.9 {
                *out.entry(t.pid).or_default() += 1;
            }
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
        assert_eq!(l.next(100, &all), HashMap::from([(7, 1)]), "neither a new one nor another that got the number");
        assert!(l.next(0, &all).is_empty());
    }
}
