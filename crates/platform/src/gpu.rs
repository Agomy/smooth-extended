//! The graphics card: how busy it is, its memory, what its sensors say, and which programs use it.
//!
//! Asked of the graphics kernel itself, as Task Manager does. The performance counters of Windows say the same, but cost 8 MB and half a
//! second to open, and count memory of the desktop's compositor several times.
use crate::stats::Process;
use crate::util::{path_of, processes};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub load: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    /// In °C. Not every driver tells.
    pub temp: Option<f32>,
    /// Turns per minute; nothing also while it stands still.
    pub fan: Option<u32>,
    /// The part of the power it may draw.
    pub power: Option<f32>,
}

struct Card {
    luid: LUID,
    name: String,
    total: u64,
    nodes: u32,
    /// The parts of its memory that count.
    segments: Vec<u32>,
    was: Vec<i64>,
    at: Instant,
}

/// What was read before, as a load needs two looks.
#[derive(Default)]
pub struct Watch {
    card: Option<Card>,
    looked: Option<Instant>,
    /// When a process was started, and how long it has kept each engine busy.
    per_process: HashMap<u32, (u64, Vec<i64>)>,
    top_at: Option<Instant>,
}

/// The busiest engine stands for the card: they do different things, and a game waits for one while the others rest.
fn busiest(spent: &[i64], past: i64) -> f32 {
    spent.iter().copied().max().map_or(0.0, |s| (s as f32 / past.max(1) as f32).clamp(0.0, 1.0))
}
/// How long each engine was busy since the last look. Nothing if they are not the same engines.
fn since(was: &[i64], now: &[i64]) -> Vec<i64> {
    if was.len() != now.len() {
        return vec![0; now.len()];
    }
    was.iter().zip(now).map(|(a, b)| (b - a).max(0)).collect()
}
/// Without what everybody knows or nobody reads.
fn short(name: &str) -> String {
    name.replace("(R)", "").replace("(TM)", "").trim_start_matches("NVIDIA ").split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The clock engines are measured with.
fn ticks(d: Duration) -> i64 {
    (d.as_nanos() / 100) as i64
}

/// `id` is the number of an engine or of a part of the memory.
fn ask(kind: D3DKMT_QUERYSTATISTICS_TYPE, luid: LUID, process: HANDLE, id: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    let mut q = D3DKMT_QUERYSTATISTICS { Type: kind, AdapterLuid: luid, hProcess: process, ..Default::default() };
    // All that are used here begin with that number.
    q.Anonymous.QueryNode.NodeId = id;
    unsafe { D3DKMTQueryStatistics(&raw mut q) }.is_ok().then_some(q.QueryResult)
}
fn sensors(luid: LUID) -> Option<D3DKMT_ADAPTER_PERFDATA> {
    let mut a = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, ..Default::default() };
    let mut p = D3DKMT_ADAPTER_PERFDATA::default();
    unsafe {
        D3DKMTOpenAdapterFromLuid(&mut a).ok().ok()?;
        let mut q =
            D3DKMT_QUERYADAPTERINFO { hAdapter: a.hAdapter, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &raw mut p as _, PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32 };
        let r = D3DKMTQueryAdapterInfo(&mut q);
        let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
        r.is_ok().then_some(p)
    }
}

impl Card {
    /// The one with the most memory of its own. A laptop may have a second one in its processor.
    fn find() -> Option<Card> {
        let f: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
        let all = (0..).map_while(|i| unsafe { f.EnumAdapters1(i) }.ok()).filter_map(|a| unsafe { a.GetDesc1() }.ok());
        let d = all.filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory)?;
        let luid = d.AdapterLuid;
        let info = ask(D3DKMT_QUERYSTATISTICS_ADAPTER, luid, HANDLE::default(), 0)?;
        let (nodes, count) = unsafe { (info.AdapterInformation.NodeCount, info.AdapterInformation.NbSegments) };
        // One inside the processor has next to nothing of its own and works with the memory of the computer.
        let own = d.DedicatedVideoMemory >= 1 << 30;
        let counts = |s: &u32| !own || ask(D3DKMT_QUERYSTATISTICS_SEGMENT, luid, HANDLE::default(), *s).is_some_and(|r| unsafe { r.SegmentInformation.Aperture } == 0);
        Some(Card {
            luid,
            name: short(&crate::util::text(&d.Description)),
            total: (d.DedicatedVideoMemory + if own { 0 } else { d.SharedSystemMemory }) as u64,
            nodes,
            segments: (0..count).filter(counts).collect(),
            was: vec![],
            at: Instant::now(),
        })
    }
    fn look(&mut self) -> Option<Gpu> {
        let none = HANDLE::default();
        let now: Option<Vec<i64>> = (0..self.nodes).map(|n| ask(D3DKMT_QUERYSTATISTICS_NODE, self.luid, none, n).map(|r| unsafe { r.NodeInformation.GlobalInformation.RunningTime })).collect();
        let (now, at) = (now?, Instant::now());
        let load = busiest(&since(&self.was, &now), ticks(at - self.at));
        (self.was, self.at) = (now, at);
        let used = |s: &u32| ask(D3DKMT_QUERYSTATISTICS_SEGMENT, self.luid, none, *s).map_or(0, |r| unsafe { r.SegmentInformation.BytesResident });
        let p = sensors(self.luid).unwrap_or_default();
        let (temp, fan, power) = (p.Temperature, p.FanRPM, p.Power);
        Some(Gpu {
            name: self.name.clone(),
            load,
            mem_used: self.segments.iter().map(used).sum(),
            mem_total: self.total,
            // Both come in tenths. Whatever a card does not know is 0.
            temp: (temp > 0).then_some(temp as f32 / 10.0),
            fan: (fan > 0).then_some(fan),
            power: (power > 0).then_some(power as f32 / 1000.0),
        })
    }
}

impl Watch {
    pub fn sample(&mut self) -> Option<Gpu> {
        if self.card.is_none() && self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            self.looked = Some(Instant::now());
            self.card = Card::find();
        }
        let g = self.card.as_mut().and_then(Card::look);
        if g.is_none() && self.card.take().is_some() {
            // It has another number after its driver was updated.
            self.looked = None;
        }
        g
    }
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.top_at = None;
    }
    /// The programs that take the most of its memory. Those of an administrator and of Windows itself cannot be read.
    pub fn top(&mut self, n: usize) -> Vec<Process> {
        let now = Instant::now();
        if self.top_at.is_some_and(|t| now - t > Duration::from_secs(5)) {
            self.clear_top();
        }
        let Some(card) = &self.card else { return vec![] };
        let past = self.top_at.map_or(0, |t| ticks(now - t));
        let mut by_exe: HashMap<String, (Vec<i64>, u64, usize)> = HashMap::new();
        let mut seen = HashMap::with_capacity(self.per_process.len());
        for pid in processes() {
            let open = |rights| unsafe { OpenProcess(rights, false, pid) }.ok();
            let whole = open(PROCESS_QUERY_INFORMATION);
            let Some(p) = whole.or_else(|| open(PROCESS_QUERY_LIMITED_INFORMATION)) else { continue };
            if let Some(exe) = path_of(p) {
                let e = by_exe.entry(exe).or_insert_with(|| (vec![0; card.nodes as usize], 0, 0));
                e.2 += 1;
                if whole.is_some() {
                    let memory = |s: &u32| ask(D3DKMT_QUERYSTATISTICS_PROCESS_SEGMENT, card.luid, p, *s).map_or(0, |r| unsafe { r.ProcessSegmentInformation.BytesCommitted });
                    e.1 += card.segments.iter().map(memory).sum::<u64>();
                    let time = |n| ask(D3DKMT_QUERYSTATISTICS_PROCESS_NODE, card.luid, p, n).map_or(0, |r| unsafe { r.ProcessNodeInformation.RunningTime });
                    let times: Vec<i64> = (0..card.nodes).map(time).collect();
                    let (mut born, mut b, mut c, mut d) = Default::default();
                    let _ = unsafe { GetProcessTimes(p, &mut born, &mut b, &mut c, &mut d) };
                    let born = (born.dwHighDateTime as u64) << 32 | born.dwLowDateTime as u64;
                    // Another one may have the number by now.
                    if let Some((_, was)) = self.per_process.get(&pid).filter(|w| w.0 == born) {
                        e.0.iter_mut().zip(since(was, &times)).for_each(|(sum, t)| *sum += t);
                    }
                    seen.insert(pid, (born, times));
                }
            }
            let _ = unsafe { CloseHandle(p) };
        }
        self.per_process = seen;
        self.top_at = Some(now);
        let mut out: Vec<Process> = by_exe
            .into_iter()
            .filter(|(_, e)| e.1 > 0)
            .map(|(exe, (spent, memory, count))| Process { exe, load: if past > 0 { busiest(&spent, past) } else { 0.0 }, memory, count, ..Default::default() })
            .collect();
        out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        out.truncate(n);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_busiest_engine_counts() {
        assert_eq!(busiest(&since(&[100, 0, 50], &[125, 50, 50]), 100), 0.5);
        assert_eq!(busiest(&since(&[], &[125, 50]), 100), 0.0, "the first look says nothing");
        assert_eq!(busiest(&since(&[500], &[3]), 100), 0.0, "a new driver begins at zero");
        assert_eq!(busiest(&[250], 100), 1.0, "the clocks are not read at the very same moment");
        assert_eq!(busiest(&[], 0), 0.0);
    }
    #[test]
    fn names_are_short() {
        assert_eq!(short("NVIDIA GeForce RTX 3090"), "GeForce RTX 3090");
        assert_eq!(short("Intel(R) UHD Graphics 770"), "Intel UHD Graphics 770");
        assert_eq!(short("AMD Radeon(TM) Graphics"), "AMD Radeon Graphics");
    }
    #[test]
    fn what_the_card_says_makes_sense() {
        let mut w = Watch::default();
        // A computer without one, such as that of the tests on GitHub, has nothing to say.
        let Some(first) = w.sample() else { return assert!(w.top(6).is_empty()) };
        assert_eq!(first.load, 0.0);
        w.top(6);
        std::thread::sleep(Duration::from_millis(300));
        let g = w.sample().unwrap();
        assert!((0.0..=1.0).contains(&g.load) && !g.name.is_empty() && g.mem_total > 0, "{g:?}");
        assert!(g.temp.is_none_or(|t| (1.0..130.0).contains(&t)) && g.power.is_none_or(|p| p < 2.0), "{g:?}");
        let top = w.top(1000);
        assert!(top.iter().all(|p| p.memory > 0 && p.count > 0 && (0.0..=1.0).contains(&p.load)));
        assert!(top.windows(2).all(|p| p[0].memory >= p[1].memory));
    }
}
