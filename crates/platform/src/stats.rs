//! Processor, memory, disks, network traffic. Read only while something shows them.
use crate::gpu::Gpu;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation, SystemProcessorPerformanceInformation, SYSTEM_INFORMATION_CLASS};
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WindowsProgramming::{SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION, SYSTEM_PROCESS_INFORMATION, SYSTEM_THREAD_INFORMATION};
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
    /// Bytes per second, of that drive as well.
    pub read: f64,
    pub written: f64,
}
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
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub cores: Vec<Core>,
    /// How many threads the processor runs at once.
    pub threads: usize,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// Whether Windows can tell which program that is.
    pub net_programs: bool,
    /// Only if it was asked for, and if there is one.
    pub gpu: Option<Gpu>,
    /// How fast the processor runs, in GHz. Only if it was asked for.
    pub clock: Option<f32>,
}
/// What the programs are listed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Top {
    Memory,
    Cpu,
    Gpu,
    Network,
    Disk,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Process {
    pub exe: String,
    /// Its part of the processor, or of the graphics card if that was asked for. For the network and the disks, bytes per second, both ways together.
    pub load: f32,
    /// What it alone has in the memory right now, as in Task Manager. Not what it has reserved: much of that may lie on the disk.
    /// For the graphics card, what it has there.
    pub memory: u64,
    /// How many of its threads have a thread of the processor to themselves, and could use more.
    pub full: usize,
    /// How many processes it has.
    pub count: usize,
    /// The two ways, for the disks.
    pub read: f32,
    pub written: f32,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    /// Idle time and clock of each thread of the processor, and which of them make up a core.
    logical: Vec<(i64, i64)>,
    cores: Vec<u64>,
    net: Option<(u64, u64, Instant)>,
    /// What each drive has done, by its number.
    drives: HashMap<u32, Work>,
    /// `(creation_time, kernel + user)` per PID for `top()`.
    per_process: HashMap<u32, (u64, u64)>,
    process_total: u64,
    /// The same for each thread of the programs, by its number.
    per_thread: HashMap<usize, (i64, i64)>,
    top_at: Option<Instant>,
    gpu: crate::gpu::Watch,
    network: crate::traffic::Watch,
    access: crate::access::Watch,
    clock: Option<crate::clock::Clock>,
}

/// Idle time and clock of a drive, and the bytes read from it and written to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Work {
    time: (i64, i64),
    read: i64,
    written: i64,
}
impl Work {
    /// How busy it was since then, and the bytes per second in both directions.
    fn since(self, was: Work) -> (f32, f64, f64) {
        // The clock counts tenths of a microsecond.
        let secs = (self.time.1 - was.time.1) as f64 / 1e7;
        let rate = |now: i64, was: i64| if secs > 0.0 { (now - was).max(0) as f64 / secs } else { 0.0 };
        (busy(was.time, self.time), rate(self.read, was.read), rate(self.written, was.written))
    }
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

/// Ask Windows for a list of any length. It is made of parts that begin at multiples of 8.
/// The loads are only given to a buffer that holds a whole number of them, 48 bytes each.
pub(crate) fn list(what: SYSTEM_INFORMATION_CLASS) -> Vec<u64> {
    let (mut b, mut n) = (vec![0u64; 6 * 100], 0u32);
    for _ in 0..8 {
        let r = unsafe { NtQuerySystemInformation(what, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n) };
        if r.is_ok() {
            b.truncate(n as usize / 8);
            return b;
        }
        if r != STATUS_INFO_LENGTH_MISMATCH {
            break;
        }
        // It may have grown by the next time.
        b = vec![0; (n as usize / 8 + 8192).next_multiple_of(6)];
    }
    vec![]
}
pub(crate) fn read<T: Copy>(b: &[u64], at: usize) -> Option<T> {
    // Every bit pattern is fine for what is read here: numbers and pointers nobody follows.
    (at + size_of::<T>() <= size_of_val(b)).then(|| unsafe { (b.as_ptr() as *const u8).add(at).cast::<T>().read_unaligned() })
}
/// Idle time and clock of each thread of the processor.
fn logical() -> Vec<(i64, i64)> {
    let b = list(SystemProcessorPerformanceInformation);
    let one = |i| read::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>(&b, i * size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>());
    (0..).map_while(one).map(|p| (p.IdleTime, p.KernelTime + p.UserTime)).collect()
}
/// Which threads of the processor make up a core, as bits.
fn cores() -> Vec<u64> {
    let (mut n, mut out) = (0u32, vec![]);
    unsafe {
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut n);
        let mut b = vec![0u64; n as usize / 8 + 1];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(b.as_mut_ptr() as _), &mut n).is_err() {
            return out;
        }
        let mut at = 0;
        while at < n as usize {
            // Not read as a whole: the last one may be shorter than its type.
            let Some(size) = read::<u32>(&b, at + std::mem::offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Size)).filter(|s| *s > 0) else { break };
            let mask = std::mem::offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous) + std::mem::offset_of!(PROCESSOR_RELATIONSHIP, GroupMask);
            if let Some(g) = read::<GROUP_AFFINITY>(&b, at + mask).filter(|g| g.Group == 0) {
                out.push(g.Mask as u64);
            }
            at += size as usize;
        }
    }
    out
}
/// The load of each core, by its threads.
fn per_core(cores: &[u64], logical: &[f32]) -> Vec<Core> {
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
/// `(creation time, time worked)` of every thread, by its number, with the process it belongs to.
fn threads() -> Vec<(usize, u32, (i64, i64))> {
    let b = list(SystemProcessInformation);
    let (mut out, mut at) = (Vec::with_capacity(8192), 0);
    while let Some(p) = read::<SYSTEM_PROCESS_INFORMATION>(&b, at) {
        let pid = p.UniqueProcessId.0 as usize as u32;
        for i in 0..p.NumberOfThreads as usize {
            let Some(t) = read::<SYSTEM_THREAD_INFORMATION>(&b, at + size_of::<SYSTEM_PROCESS_INFORMATION>() + i * size_of::<SYSTEM_THREAD_INFORMATION>()) else { break };
            // Kernel, user and creation time.
            let [k, u, made] = t.Reserved1;
            out.push((t.ClientId.UniqueThread.0 as usize, pid, (made, k + u)));
        }
        if p.NextEntryOffset == 0 {
            break;
        }
        at += p.NextEntryOffset as usize;
    }
    out
}
/// Has a thread worked nearly all of the time `dt`?
fn full(old: Option<&(i64, i64)>, now: (i64, i64), dt: i64) -> bool {
    old.is_some_and(|o| o.0 == now.0 && dt > 0 && (now.1 - o.1) as f64 / dt as f64 > 0.9)
}

impl Sampler {
    pub fn sample(&mut self, disks: bool, disk_activity: bool, gpu: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let now = logical();
        let loads: Vec<f32> = now.iter().enumerate().map(|(i, n)| self.logical.get(i).map_or(0.0, |was| busy(*was, *n))).collect();
        self.logical = now;
        if self.cores.is_empty() {
            self.cores = self::cores();
        }
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if disks { self::disks() } else { vec![] };
        if disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        Stats {
            cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 },
            cores: per_core(&self.cores, &loads),
            threads: loads.len(),
            mem_used: m.ullTotalPhys - m.ullAvailPhys,
            mem_total: m.ullTotalPhys,
            disks: list,
            down,
            up,
            net_programs: crate::traffic::counts(),
            gpu: if gpu { self.gpu.sample() } else { None },
            clock: None,
        }
    }
    /// The speed of the processor, or nothing and no trace of it if that is not wanted.
    pub fn clock(&mut self, wanted: bool) -> Option<f32> {
        if !wanted {
            self.clock = None;
            return None;
        }
        if self.clock.is_none() {
            self.clock = crate::clock::Clock::new();
            // It takes two looks.
            return None;
        }
        self.clock.as_ref()?.now()
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_work(n)) else { continue };
            seen.insert(n, now);
            (d.busy, d.read, d.written) = self.drives.get(&n).map_or((0.0, 0.0, 0.0), |was| now.since(*was));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.per_thread = Default::default();
        self.process_total = 0;
        self.top_at = None;
        self.gpu.clear_top();
        self.network.clear();
        self.access.clear();
    }

    /// The hungriest programs by each of these, processes of one program added together.
    pub fn tops(&mut self, n: usize, by: &[Top]) -> Vec<(Top, Vec<Process>)> {
        let wanted = |t| by.contains(&t);
        // Both are read at once: a second look right after the first would have no time to compare over.
        let programs = if wanted(Top::Cpu) || wanted(Top::Memory) { self.programs(wanted(Top::Cpu)) } else { vec![] };
        by.iter()
            .map(|t| {
                let mut list = match t {
                    Top::Gpu => self.gpu.top(n),
                    Top::Network => self.network.top(n),
                    Top::Disk => self.access.top(n),
                    Top::Memory | Top::Cpu => programs.clone(),
                };
                match t {
                    Top::Memory => list.sort_by_key(|p| std::cmp::Reverse(p.memory)),
                    Top::Cpu => list.sort_by(|a, b| b.load.total_cmp(&a.load).then(b.memory.cmp(&a.memory))),
                    _ => {}
                }
                list.truncate(n);
                (*t, list)
            })
            .collect()
    }
    /// All programs that can be read. `threads`: also how many of theirs are at their limit.
    fn programs(&mut self, with_threads: bool) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.per_process.clear();
            self.per_thread.clear();
            self.process_total = 0;
            self.top_at = None;
        }
        let mut by_exe: HashMap<String, (f32, u64, usize, usize)> = HashMap::new();
        let mut busy_threads: HashMap<u32, usize> = HashMap::new();
        if with_threads {
            let past = now.saturating_duration_since(self.top_at.unwrap_or(now)).as_nanos() as i64 / 100;
            let all = threads();
            for (id, pid, t) in &all {
                if full(self.per_thread.get(id), *t, past) {
                    *busy_threads.entry(*pid).or_default() += 1;
                }
            }
            self.per_thread = all.into_iter().map(|t| (t.0, t.2)).collect();
        } else {
            // By the next time they would be from another moment than the rest.
            self.per_thread.clear();
        }
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let mut buf = [0u16; 1024];
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let memory = in_memory(p);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let mut len = buf.len() as u32;
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let (created, used) = (ft(a), ft(k) + ft(u));
                    let cpu = process_cpu(self.per_process.get(&pid).copied(), created, used, dt);
                    seen.insert(pid, (created, used));
                    if !exe.is_empty() {
                        let entry = by_exe.entry(exe).or_default();
                        entry.0 += cpu;
                        entry.1 += memory;
                        entry.2 += busy_threads.get(&pid).copied().unwrap_or(0);
                        entry.3 += 1;
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        by_exe.into_iter().map(|(exe, (cpu, memory, full, count))| Process { exe, load: cpu, memory, full, count, ..Default::default() }).collect()
    }
}

/// What a process alone has in the memory.
fn in_memory(p: HANDLE) -> u64 {
    let mut c = PROCESS_MEMORY_COUNTERS_EX2::default();
    unsafe {
        if GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32).is_ok() {
            return c.PrivateWorkingSetSize as u64;
        }
        // Before 2023 Windows did not tell. It is at most the smaller of these two.
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        c.PrivateUsage.min(c.WorkingSetSize) as u64
    }
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_work(n: u32) -> Option<Work> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| Work { time: (p.IdleTime, p.QueryTime), read: p.BytesRead, written: p.BytesWritten })
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, ..Default::default() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn a_drive_tells_what_it_read_and_wrote() {
        let at = |idle, clock, read, written| Work { time: (idle, clock), read, written };
        // Half a second, a quarter of it at work.
        assert_eq!(at(3_750_000, 5_000_000, 4000, 100).since(at(0, 0, 1000, 100)), (0.25, 6000.0, 0.0));
        assert_eq!(at(0, 100, 5, 5).since(at(0, 100, 0, 0)), (0.0, 0.0, 0.0), "no time has passed");
        assert_eq!(at(0, 10_000_000, 5, 5).since(at(0, 0, 900, 900)).1, 0.0, "another drive has its number");
    }
    #[test]
    fn several_lists_are_read_at_once() {
        let mut s = Sampler::default();
        s.tops(5, &[Top::Memory]);
        std::thread::sleep(Duration::from_millis(50));
        let all = s.tops(5, &[Top::Memory, Top::Cpu, Top::Disk]);
        assert_eq!(all.iter().map(|l| l.0).collect::<Vec<_>>(), [Top::Memory, Top::Cpu, Top::Disk]);
        assert!(all[0].1.is_sorted_by(|a, b| a.memory >= b.memory) && all[1].1.is_sorted_by(|a, b| a.load >= b.load));
        assert!(all[0].1.len() == 5 && all[1].1.iter().all(|p| (0.0..=1.0).contains(&p.load)));
    }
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
        assert!(full(Some(&(5, 100)), (5, 195), 100));
        assert!(!full(Some(&(5, 100)), (5, 150), 100));
        assert!(!full(Some(&(4, 0)), (5, 195), 100), "another thread that got the number");
        assert!(!full(None, (5, 195), 100));
        // One that works all the time, in this very process.
        let mut s = Sampler::default();
        s.tops(1000, &[Top::Cpu]);
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(400) {
            std::hint::spin_loop();
        }
        let me = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        let all = s.tops(1000, &[Top::Cpu]).remove(0).1;
        let p = all.iter().find(|p| p.exe.to_lowercase() == me).unwrap();
        assert!(p.load > 0.0 && threads().iter().any(|t| t.1 == std::process::id()));
    }
    #[test]
    fn only_memory_that_is_used_counts() {
        const MB: usize = 1 << 20;
        let now = || in_memory(unsafe { GetCurrentProcess() }) as usize;
        let before = now();
        let mut v = vec![0u8; 256 * MB];
        assert!(now() < before + 64 * MB, "reserved, but never touched");
        for i in (0..128 * MB).step_by(4096) {
            v[i] = 1;
        }
        std::hint::black_box(&v);
        assert!(now() > before + 100 * MB);
    }
    #[test]
    fn every_core_is_read() {
        let mut s = Sampler::default();
        s.sample(false, false, false);
        std::thread::sleep(Duration::from_millis(100));
        let v = s.sample(false, false, false);
        assert!(!v.cores.is_empty() && v.cores.len() <= v.threads);
        assert!(v.cores.iter().all(|c| (0.0..=1.0).contains(&c.load())));
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, (10, 20));
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, Work::default());
        let out = s.sample(false, false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
