//! Keeping the banners of Windows away while the pill shows notifications, and always being able to bring them back.
//!
//! Windows has "do not disturb" for that: a notification still gets onto its list, where we read it, but nothing pops up and
//! nothing sounds. As with the taskbar, a note is written first. As long as it exists, it is ours to switch that off again.
use crate::taskbar::{ask, finish};
use crate::util::{self, data_dir, reg_delete, reg_set_text, reg_text, take as text};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

// What the switch in the settings of Windows talks to. Microsoft does not document it. If it is gone one day, nothing is
// switched, and the banners and sounds of Windows stay as they are.
const QUIET_HOURS: GUID = GUID::from_u128(0xF53321FA_34F8_4B7F_B9A3_361877CB94CF);
#[interface("6BFF4732-81EC-4FFB-AE67-B6C1BC29631F")]
unsafe trait IQuietHours: IUnknown {
    fn profile(&self, name: *mut PWSTR) -> HRESULT;
    fn set_profile(&self, name: PCWSTR) -> HRESULT;
}
const OPEN: &str = "Microsoft.QuietHoursProfile.Unrestricted";
/// Alarms, calls and reminders still get through, and whatever else the user has let through in Windows. The next one,
/// `AlarmsOnly`, would swallow calls too.
const QUIET: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

fn switch() -> Result<IQuietHours> {
    unsafe { CoCreateInstance(&QUIET_HOURS, None, CLSCTX_LOCAL_SERVER) }
}
fn profile() -> Result<String> {
    let mut p = PWSTR::null();
    unsafe { switch()?.profile(&mut p).ok()? };
    Ok(text(p))
}
/// Windows answers with the old one for about a millisecond, so this waits until it answers with the new one.
fn set(name: &str) -> bool {
    let ok = switch().is_ok_and(|s| unsafe { s.set_profile(PCWSTR(HSTRING::from(name).as_ptr())) }.is_ok());
    ok && (0..100).any(|_| {
        let there = profile().is_ok_and(|p| p == name);
        if !there {
            std::thread::sleep(Duration::from_millis(5));
        }
        there
    })
}

// What says that there is something to give back, in two places. Windows remembers "do not disturb" for good, so neither a power
// cut nor a folder that somebody deletes may make us forget it.

/// Holds the number of the process that switched it on.
fn note() -> PathBuf {
    data_dir().join("banners.txt")
}
/// Windows runs what stands here once, at the next sign-in, whether Smooth starts with Windows or not.
const ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
fn once() -> String {
    // Each data folder has its own instance.
    std::env::var("SMOOTH_HOME").map_or(smooth_core::APP.into(), |dir| format!("{} {dir}", smooth_core::APP))
}
fn sign() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let line = format!("\"{}\" --tidy \"{}\"", exe.display(), data_dir().display());
    smooth_core::store::write_atomic(&note(), std::process::id().to_string().as_bytes()).is_ok() && reg_set_text(HKEY_CURRENT_USER, ONCE, &once(), &line).is_ok()
}
fn unsign() {
    let _ = std::fs::remove_file(note());
    reg_delete(HKEY_CURRENT_USER, ONCE, &once());
}
/// Whether there is something to give back.
pub fn held() -> bool {
    note().exists() || reg_text(HKEY_CURRENT_USER, ONCE, &once()).is_some()
}
/// Who has to do it, if that is known.
fn owner() -> Option<u32> {
    std::fs::read_to_string(note()).ok()?.trim().parse().ok()
}
/// Whether there is something to give back that this process has left behind.
pub fn left_by(pid: u32) -> bool {
    held() && owner().is_none_or(|o| o == pid)
}

/// One at a time, and that among all processes: the guard, a new copy and what Windows runs at the sign-in may meet. Otherwise one
/// could throw away the note that another has only just written, and nobody would know any more what to give back.
struct Turn(HANDLE, bool);
impl Turn {
    /// Somebody who hangs in the middle of it is not waited for longer than that.
    const PATIENCE: u32 = 10_000;
    fn new() -> Turn {
        unsafe {
            let m = CreateMutexW(None, false, w!("Local\\SmoothShell-banners")).unwrap_or_default();
            // Whoever ended in the middle of it leaves it to us.
            let got = !m.is_invalid() && matches!(WaitForSingleObject(m, Self::PATIENCE), WAIT_OBJECT_0 | WAIT_ABANDONED);
            Turn(m, got)
        }
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            if self.1 {
                let _ = ReleaseMutex(self.0);
            }
            if !self.0.is_invalid() {
                let _ = CloseHandle(self.0);
            }
        }
    }
}
/// We are on the way out, so nobody may switch it on again.
static CLOSED: AtomicBool = AtomicBool::new(false);

/// Keep them away. If the user wants quiet already, that is not ours, and stays as it is.
pub(crate) fn take() {
    let turn = Turn::new();
    if !turn.1 || CLOSED.load(SeqCst) {
        return;
    }
    match profile() {
        // Not without a way back.
        Ok(p) if p == OPEN => {
            if !sign() || !set(QUIET) {
                undo();
            }
        }
        // Left on by a copy before us, and not given back yet. From now on that is up to us.
        Ok(p) if p == QUIET && held() => drop(sign()),
        _ => {}
    }
}
/// Switch it off, and forget about it only once Windows has said twice that it is off: somebody who was ended in the middle
/// of it may have switched it on just now. Whatever else the user has chosen in the meantime stays.
fn undo() -> bool {
    let mut off = false;
    for wait in [0, 50, 50, 200, 500, 1000] {
        std::thread::sleep(Duration::from_millis(wait));
        match profile() {
            Ok(p) if p == QUIET => {
                set(OPEN);
                off = false;
            }
            Ok(_) if off => {
                unsign();
                return true;
            }
            Ok(_) => off = true,
            Err(_) => off = false,
        }
    }
    false
}
/// Bring them back. Safe to call at any time, from any process.
pub(crate) fn restore() {
    let _turn = Turn::new();
    if held() {
        undo();
    }
}
/// The same, but without waiting for Windows longer than that. The guard does what is not done by then.
pub fn give_back(time: Duration) {
    ask(restore);
    if !time.is_zero() {
        finish(time);
    }
}
/// The same, but only what this process has left behind. A new copy may have taken them already.
pub fn give_back_from(pid: u32, time: Duration) {
    if left_by(pid) {
        ask(move || {
            let _turn = Turn::new();
            if left_by(pid) {
                undo();
            }
        });
        finish(time);
    }
}
/// Bring them back for good, because we are about to end.
pub fn close(time: Duration) {
    CLOSED.store(true, SeqCst);
    give_back(time);
}
/// What Windows runs at the next sign-in when nobody got to do it before, as after a power cut. By then its line is gone, and
/// maybe the note too. Windows may still be starting, so this has patience.
pub fn tidy() {
    // Nothing else has run in this process yet.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let ours = |pid| util::process_path(pid).is_some_and(|p| std::env::current_exe().is_ok_and(|e| e.as_os_str().eq_ignore_ascii_case(&p)));
    for _ in 0..60 {
        let turn = Turn::new();
        // A copy that runs already has looked after it, and what is there now is its own.
        if owner().is_some_and(ours) || undo() {
            return;
        }
        drop(turn);
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Play one of the sounds chosen in Windows, but only as long as Windows is quiet because of us. Otherwise it makes the sound
/// itself, or the user wants none.
pub(crate) fn ring(name: &str) {
    const ALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
    let mute = util::reg_u32(HKEY_CURRENT_USER, ALL, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND") == Some(0);
    if mute || !held() || !profile().is_ok_and(|p| p == QUIET) {
        return;
    }
    // As loud as the other sounds of Windows are set.
    unsafe {
        let _ = PlaySoundW(&HSTRING::from(name), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let first = Turn::new();
        assert!(first.1);
        let (tx, rx) = std::sync::mpsc::channel();
        let other = std::thread::spawn(move || {
            let turn = Turn::new();
            let _ = tx.send(turn.1);
        });
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        drop(first);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
        other.join().unwrap();
        // Somebody ended in the middle of it.
        std::thread::spawn(|| std::mem::forget(Turn::new())).join().unwrap();
        assert!(Turn::new().1);
    }

    /// Changes a setting of Windows for a moment: `cargo test -p smooth-platform banners -- --ignored`.
    #[test]
    #[ignore = "switches do not disturb"]
    fn only_what_is_ours_is_given_back() {
        let home = std::env::temp_dir().join("smooth-banners");
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("SMOOTH_HOME", &home);
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).unwrap() };
        let before = profile().unwrap();
        // What a failed run of this test may have left.
        unsign();
        assert!(set(OPEN));
        take();
        assert!(held() && profile().unwrap() == QUIET);
        restore();
        assert!(!held() && profile().unwrap() == OPEN);
        // Switched off by hand in the meantime.
        take();
        assert!(set(OPEN));
        restore();
        assert!(!held() && profile().unwrap() == OPEN);
        // Quiet before we came.
        assert!(set(QUIET));
        take();
        assert!(!held());
        restore();
        assert_eq!(profile().unwrap(), QUIET);
        // Either of the two notes is enough.
        assert!(set(OPEN));
        for lose in [|| std::fs::remove_file(note()).unwrap(), || reg_delete(HKEY_CURRENT_USER, ONCE, &once())] {
            take();
            assert!(left_by(std::process::id()));
            lose();
            restore();
            assert!(!held() && profile().unwrap() == OPEN);
        }
        // Left to the next copy by the one before.
        take();
        assert!(!left_by(1));
        // The next copy makes what it finds its own.
        smooth_core::store::write_atomic(&note(), b"1").unwrap();
        take();
        assert!(left_by(std::process::id()) && !left_by(1) && profile().unwrap() == QUIET);
        // As after a power cut, with even the folder gone.
        std::fs::remove_dir_all(&home).unwrap();
        reg_delete(HKEY_CURRENT_USER, ONCE, &once());
        tidy();
        assert!(!held() && profile().unwrap() == OPEN);
        // On the way out nobody takes it again.
        take();
        close(Duration::from_secs(2));
        take();
        assert!(!held() && profile().unwrap() == OPEN);
        assert!(set(&before));
        let _ = std::fs::remove_dir_all(home);
    }
}
