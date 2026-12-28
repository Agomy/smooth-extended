//! How much each program sends and receives. Who does which of the two is told only to administrators, but
//! Windows also counts both together for every process, to know what it costs the battery.
use crate::stats::Process;
use crate::util::{path_of, processes};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use windows::Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// `ProcessEnergyValues`, and the number in it that counts the bytes. Neither is documented.
const ENERGY: PROCESSINFOCLASS = PROCESSINFOCLASS(76);
const BYTES: usize = 11;
/// The numbers move once a second. Over a shorter time they would jump between nothing and double.
const SPAN: Duration = Duration::from_millis(2900);
/// Bytes per second. Less would be shown as nothing.
const LEAST: f32 = 512.0;
/// After a longer pause what was seen before says nothing about now.
const STALE: Duration = Duration::from_secs(5);

/// When each process began, and what it has sent and received since.
type Seen = HashMap<u32, (u64, u64)>;

/// What a process has sent and received since it began; `None` if this Windows does not tell.
fn moved(process: HANDLE) -> Option<u64> {
    let mut b = [0u64; 128];
    let mut n = 0;
    let ok = unsafe { NtQueryInformationProcess(process, ENERGY, b.as_mut_ptr() as _, size_of_val(&b) as u32, &mut n) }.is_ok();
    (ok && n as usize >= (BYTES + 1) * size_of::<u64>()).then_some(b[BYTES])
}
/// Whether this Windows counts at all.
pub fn counts() -> bool {
    moved(unsafe { GetCurrentProcess() }).is_some()
}

/// What a process has moved since `old`. One that has begun since, maybe under the number of another, did all of it since then.
fn since(old: &Seen, pid: u32, now: (u64, u64)) -> u64 {
    match old.get(&pid) {
        Some((began, bytes)) if *began == now.0 => now.1.saturating_sub(*bytes),
        _ => now.1,
    }
}

#[derive(Default)]
pub struct Watch(VecDeque<(Instant, Seen)>);

impl Watch {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    /// The programs that move the most, in bytes per second over the last three seconds. At first there is nothing to compare with.
    pub fn top(&mut self, n: usize) -> Vec<Process> {
        let now = Instant::now();
        if self.0.back().is_some_and(|(t, _)| now.saturating_duration_since(*t) > STALE) {
            self.clear();
        }
        while self.0.get(1).is_some_and(|(t, _)| now.saturating_duration_since(*t) >= SPAN) {
            self.0.pop_front();
        }
        let old = self.0.front();
        let mut seen = Seen::new();
        let mut by_exe: HashMap<String, (u64, usize)> = HashMap::new();
        for pid in processes() {
            let Ok(p) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { continue };
            let (mut began, mut a, mut b, mut c) = Default::default();
            let known = unsafe { GetProcessTimes(p, &mut began, &mut a, &mut b, &mut c) }.is_ok();
            if let Some(bytes) = moved(p).filter(|_| known) {
                let v = ((began.dwHighDateTime as u64) << 32 | began.dwLowDateTime as u64, bytes);
                if let (Some((_, old)), Some(exe)) = (old, path_of(p)) {
                    let e = by_exe.entry(exe).or_default();
                    e.0 += since(old, pid, v);
                    e.1 += 1;
                }
                seen.insert(pid, v);
            }
            let _ = unsafe { CloseHandle(p) };
        }
        let time = old.map_or(1.0, |(t, _)| (now - *t).as_secs_f32().max(0.001));
        self.0.push_back((now, seen));
        let mut out: Vec<_> = by_exe.into_iter().map(|(exe, (bytes, count))| Process { exe, load: bytes as f32 / time, count, ..Default::default() }).collect();
        out.retain(|p| p.load >= LEAST);
        out.sort_by(|a, b| b.load.total_cmp(&a.load).then_with(|| a.exe.cmp(&b.exe)));
        out.truncate(n);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_came_since_counts() {
        let old = Seen::from([(1, (10, 500)), (2, (10, 500))]);
        assert_eq!(since(&old, 1, (10, 800)), 300);
        assert_eq!(since(&old, 1, (10, 400)), 0);
        // Another process under the same number, and one that is new.
        assert_eq!(since(&old, 2, (11, 80)), 80);
        assert_eq!(since(&old, 3, (12, 70)), 70);
    }
    #[test]
    fn the_first_look_compares_with_nothing() {
        let mut w = Watch::default();
        assert!(w.top(9).is_empty());
        assert_eq!(w.0.len(), 1);
        w.top(9);
        assert_eq!(w.0.len(), 2);
        let long_ago = Instant::now().checked_sub(STALE * 2).unwrap();
        w.0.iter_mut().for_each(|s| s.0 = long_ago);
        assert!(w.top(9).is_empty(), "that was too long ago");
        assert_eq!(w.0.len(), 1);
    }
}
