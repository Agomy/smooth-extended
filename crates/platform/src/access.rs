//! How much each program reads and writes. What of that a disk had to do is told only to administrators. Windows also counts, for
//! everybody, all that a program reads and writes: from the cache as well, and what it exchanges with other programs.
use crate::stats::{list, read, Process};
use crate::util::path_of;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use windows::Wdk::System::SystemInformation::SystemProcessInformation;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;

/// Over a shorter time the numbers would jump too much to be read.
const SPAN: Duration = Duration::from_millis(1900);
/// Bytes per second. Less would be shown as nothing.
const LEAST: f32 = 1024.0;
/// After a longer pause what was seen before says nothing about now.
const STALE: Duration = Duration::from_secs(5);

/// When a process began, and what it has read and written since.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Moved {
    began: i64,
    read: u64,
    written: u64,
}
type Seen = HashMap<u32, Moved>;

fn look() -> Seen {
    let b = list(SystemProcessInformation);
    let (mut seen, mut at) = (Seen::new(), 0);
    while let Some(p) = read::<SYSTEM_PROCESS_INFORMATION>(&b, at) {
        let pid = p.UniqueProcessId.0 as usize as u32;
        if pid > 4 {
            // The time it began, after its memory and the clock cycles; then operations and bytes: read, written, other.
            let began = i64::from_le_bytes(p.Reserved1[24..32].try_into().unwrap());
            seen.insert(pid, Moved { began, read: p.Reserved7[3] as u64, written: p.Reserved7[4] as u64 });
        }
        if p.NextEntryOffset == 0 {
            break;
        }
        at += p.NextEntryOffset as usize;
    }
    seen
}

/// What a process has read and written since `old`. One that has begun since did all of it since then.
fn since(old: &Seen, pid: u32, now: &Moved) -> (u64, u64) {
    match old.get(&pid) {
        Some(o) if o.began == now.began => (now.read.saturating_sub(o.read), now.written.saturating_sub(o.written)),
        _ => (now.read, now.written),
    }
}

#[derive(Default)]
pub struct Watch(VecDeque<(Instant, Seen)>);

impl Watch {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    /// The programs that read and write the most, in bytes per second over the last two seconds. At first there is nothing to compare with.
    pub fn top(&mut self, n: usize) -> Vec<Process> {
        let now = Instant::now();
        if self.0.back().is_some_and(|(t, _)| now.saturating_duration_since(*t) > STALE) {
            self.clear();
        }
        while self.0.get(1).is_some_and(|(t, _)| now.saturating_duration_since(*t) >= SPAN) {
            self.0.pop_front();
        }
        let seen = look();
        let mut by_exe: HashMap<String, Process> = HashMap::new();
        if let Some((at, old)) = self.0.front() {
            let time = (now - *at).as_secs_f32().max(0.001);
            for (pid, v) in &seen {
                let (read, written) = since(old, *pid, v);
                if read + written == 0 {
                    continue;
                }
                // Only those that did something are asked for their name.
                let Ok(p) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *pid) }) else { continue };
                if let Some(exe) = path_of(p) {
                    let e = by_exe.entry(exe.clone()).or_insert_with(|| Process { exe, ..Default::default() });
                    e.read += read as f32 / time;
                    e.written += written as f32 / time;
                    e.count += 1;
                }
                let _ = unsafe { CloseHandle(p) };
            }
        }
        self.0.push_back((now, seen));
        let mut out: Vec<_> = by_exe.into_values().map(|p| Process { load: p.read + p.written, ..p }).filter(|p| p.load >= LEAST).collect();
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
        let v = |began, read, written| Moved { began, read, written };
        let old = Seen::from([(1, v(10, 500, 50))]);
        assert_eq!(since(&old, 1, &v(10, 800, 60)), (300, 10));
        assert_eq!(since(&old, 1, &v(11, 80, 7)), (80, 7), "another process under the same number");
        assert_eq!(since(&old, 2, &v(12, 70, 0)), (70, 0));
    }
    #[test]
    fn what_this_process_reads_and_writes_is_seen() {
        let me = std::process::id();
        let was = look()[&me];
        let file = std::env::temp_dir().join(format!("smooth-access-{me}"));
        std::fs::write(&file, vec![1u8; 3 << 20]).unwrap();
        let back = std::fs::read(&file).unwrap().len() as u64;
        std::fs::remove_file(&file).unwrap();
        let now = look()[&me];
        assert_eq!(was.began, now.began);
        assert!(now.written - was.written >= 3 << 20 && now.read - was.read >= back);
    }
}
