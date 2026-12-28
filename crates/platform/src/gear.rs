//! The batteries of mice, headsets and the like. Windows knows those of Bluetooth devices. Logitech's own receivers are asked directly,
//! in the way their devices understand (HID++); nothing is ever set, and no program of Logitech's is needed.
use crate::Post;
use smooth_core::gear::{hidpp, kind_of, short, Charge, Device, Kind};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::*;

/// How long an answer may take. The slowest seen took 34 ms, but a mouse at rest may take its time.
const PATIENCE: Duration = Duration::from_millis(300);
/// A mouse that sleeps is silent, like one that is switched off. Its last level stays for so long.
const ASLEEP: Duration = Duration::from_secs(30 * 60);
/// A message with all its bytes.
const LONG: usize = 20;
/// Marks our questions, so that the answers to other programs are not taken for ours.
const US: u8 = 0x0B;
/// The device itself, not one behind a receiver.
const ITSELF: u8 = 0xFF;

#[derive(Debug)]
enum Reply {
    Answer([u8; 16]),
    Refused,
    Silent,
}

/// What there is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub devices: Vec<Device>,
    /// There is a receiver, but nothing behind it has answered yet: its mouse sleeps or is switched off.
    pub silent: bool,
}

/// One end of a receiver or a device that takes long messages. And whether anything there has answered.
struct Line(HANDLE, Cell<bool>);
impl Drop for Line {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Line {
    fn open(path: &HSTRING) -> Option<Line> {
        unsafe {
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
            // With no rights at first: mice and keyboards belong to Windows, and nobody else may be bothered by a look.
            let l = Line(CreateFileW(path, 0, share, None, OPEN_EXISTING, Default::default(), None).ok()?, Cell::default());
            let mut about = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(l.0, &mut about) {
                return None;
            }
            let mut caps = HIDP_CAPS::default();
            let ok = HidP_GetCaps(about, &mut caps) == HIDP_STATUS_SUCCESS;
            let _ = HidD_FreePreparsedData(about);
            if !ok || caps.UsagePage < 0xFF00 || (caps.InputReportByteLength, caps.OutputReportByteLength) != (LONG as u16, LONG as u16) {
                return None;
            }
            CreateFileW(path, (GENERIC_READ | GENERIC_WRITE).0, share, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok().map(|h| Line(h, Cell::default()))
        }
    }

    /// Read or write one message, but not for longer than this.
    fn pass(&self, b: &mut [u8; LONG], write: bool, time: Duration) -> bool {
        unsafe {
            let Ok(event) = CreateEventW(None, true, false, None) else { return false };
            let mut o = OVERLAPPED { hEvent: event, ..Default::default() };
            let begun = if write { WriteFile(self.0, Some(b), None, Some(&mut o)) } else { ReadFile(self.0, Some(b), None, Some(&mut o)) };
            let ok = match begun {
                Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => false,
                _ => {
                    let late = WaitForSingleObject(event, time.as_millis() as u32) != WAIT_OBJECT_0;
                    if late {
                        let _ = CancelIoEx(self.0, Some(&o));
                    }
                    // Windows writes to both until it says that it is done.
                    let mut n = 0;
                    GetOverlappedResult(self.0, &o, &mut n, true).is_ok() && n as usize == LONG
                }
            };
            let _ = CloseHandle(event);
            ok
        }
    }

    fn ask(&self, slot: u8, place: u8, function: u8, with: [u8; 3]) -> Reply {
        let f = function << 4 | US;
        let mut m = [0; LONG];
        m[..7].copy_from_slice(&[0x11, slot, place, f, with[0], with[1], with[2]]);
        if !self.pass(&mut m, true, PATIENCE) {
            return Reply::Silent;
        }
        let end = Instant::now() + PATIENCE;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.pass(&mut m, false, left) {
                return Reply::Silent;
            }
            self.1.set(self.1.get() || m[1] == slot);
            match m {
                [0x11, s, p, g, ..] if (s, p, g) == (slot, place, f) => return Reply::Answer(m[4..].try_into().unwrap()),
                [0x11, s, 0xFF | 0x8F, p, g, ..] if (s, p, g) == (slot, place, f) => return Reply::Refused,
                // Something the device says by itself, or to another program.
                _ => {}
            }
        }
    }
    /// The place of a feature. The device has none: `Some(0)`.
    fn place(&self, slot: u8, feature: u16) -> Option<u8> {
        let [a, b] = feature.to_be_bytes();
        match self.ask(slot, 0, 0, [a, b, 0]) {
            Reply::Answer(r) => Some(r[0]),
            Reply::Refused => Some(0),
            Reply::Silent => None,
        }
    }
    fn name(&self, slot: u8) -> Option<(String, Kind)> {
        let at = self.place(slot, hidpp::NAME).filter(|p| *p > 0)?;
        let Reply::Answer(n) = self.ask(slot, at, 0, [0; 3]) else { return None };
        let long = n[0].min(64) as usize;
        let mut name = vec![];
        while name.len() < long {
            let Reply::Answer(part) = self.ask(slot, at, 1, [name.len() as u8, 0, 0]) else { return None };
            name.extend(part);
        }
        name.truncate(long);
        let Reply::Answer(k) = self.ask(slot, at, 2, [0; 3]) else { return None };
        let name = short(String::from_utf8_lossy(&name).trim_matches('\0'));
        (!name.is_empty()).then(|| (name, hidpp::kind(k[0])))
    }
}

/// A device that has answered before, and where it is asked.
struct Known {
    name: String,
    kind: Kind,
    feature: u16,
    place: u8,
    charge: Charge,
    seen: Instant,
}

/// All ends of Logitech's devices that are plugged in.
fn paths() -> Vec<HSTRING> {
    unsafe {
        let (id, mut n) = (HidD_GetHidGuid(), 0);
        if CM_Get_Device_Interface_List_SizeW(&mut n, &id, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&id, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        b.split(|c| *c == 0).map(HSTRING::from_wide).filter(|p| p.to_string().to_lowercase().contains("vid_046d")).collect()
    }
}

#[derive(Default)]
pub struct Watch(HashMap<(String, u8), Known>);

impl Watch {
    /// Everything with a battery that is there now.
    pub fn look(&mut self) -> Found {
        let (mut there, mut silent) = (vec![], false);
        for path in paths() {
            let Some(line) = Line::open(&path) else { continue };
            let (path, before) = (path.to_string(), there.len());
            let itself = self.0.contains_key(&(path.clone(), ITSELF)) || line.place(ITSELF, hidpp::NAME).is_some();
            for slot in if itself { ITSELF..=ITSELF } else { 1..=6 } {
                let key = (path.clone(), slot);
                if self.see(&line, &key).is_some() {
                    there.push(key);
                }
            }
            silent |= there.len() == before && !line.1.get();
        }
        self.0.retain(|k, _| there.contains(k));
        let mut all: Vec<&Known> = self.0.values().collect();
        // One with a cable is there twice: by itself, and silent behind its receiver.
        all.sort_by_key(|k| std::cmp::Reverse(k.seen));
        let mut out: Vec<Device> = vec![];
        for k in all {
            if !out.iter().any(|d| d.name == k.name) {
                out.push(Device { name: k.name.clone(), kind: k.kind, charge: k.charge, bluetooth: false });
            }
        }
        for b in crate::net::paired() {
            if let Some(p) = b.battery.filter(|_| b.connected && !out.iter().any(|d| d.name == b.name)) {
                out.push(Device { kind: kind_of(b.class, &b.name), charge: Charge { percent: Some(p), ..Default::default() }, name: b.name, bluetooth: true });
            }
        }
        out.sort_by_key(|d| (d.kind as u8, d.name.to_lowercase()));
        Found { devices: out, silent }
    }

    /// Ask one of them. Nothing: it is not there, or has no battery.
    fn see(&mut self, line: &Line, key: &(String, u8)) -> Option<()> {
        if let Some(k) = self.0.get_mut(key) {
            return match line.ask(key.1, k.place, hidpp::function(k.feature), [0; 3]) {
                Reply::Answer(a) => {
                    k.charge = hidpp::charge(k.feature, &a)?;
                    k.seen = Instant::now();
                    Some(())
                }
                Reply::Silent => (k.seen.elapsed() < ASLEEP).then_some(()),
                Reply::Refused => None,
            };
        }
        for feature in hidpp::BATTERIES {
            let place = line.place(key.1, feature)?;
            if place == 0 {
                continue;
            }
            let Reply::Answer(a) = line.ask(key.1, place, hidpp::function(feature), [0; 3]) else { return None };
            let charge = hidpp::charge(feature, &a)?;
            let (name, kind) = line.name(key.1)?;
            self.0.insert(key.clone(), Known { name, kind, feature, place, charge, seen: Instant::now() });
            return Some(());
        }
        None
    }
}

/// Looks whenever it is asked to.
pub fn start(post: Post<Found>) -> Sender<()> {
    let (tx, rx) = channel();
    crate::util::thread("gear", move || {
        let mut w = Watch::default();
        while rx.recv().is_ok() {
            while rx.try_recv().is_ok() {}
            post(w.look());
        }
    });
    tx
}
