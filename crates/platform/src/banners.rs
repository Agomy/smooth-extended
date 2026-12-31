//! Giving back what this fork changed in Windows up to 0.6.0+3.
//!
//! It kept the banners of Windows away by switching "do not disturb" on. Now their window is moved off the screen instead (see
//! `ask`), so nothing here switches that on any more. But a version from before may have been ended before it could switch it off.
//! It left a note then, and as long as that exists, it is ours to give back.
use crate::util::{data_dir, reg_delete, reg_text, take as text};
use std::path::PathBuf;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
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

// The note was in two places, so that neither a power cut nor a folder that somebody deletes could lose it.
fn note() -> PathBuf {
    data_dir().join("banners.txt")
}
/// Windows runs what stands here once, at the next sign-in: us, with `--tidy`.
const ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
fn once() -> String {
    // Each data folder has its own instance.
    std::env::var("SMOOTH_HOME").map_or(smooth_core::APP.into(), |dir| format!("{} {dir}", smooth_core::APP))
}
fn unsign() {
    let _ = std::fs::remove_file(note());
    reg_delete(HKEY_CURRENT_USER, ONCE, &once());
}
/// Does the user want no banners and sounds from Windows now? If it does not say, nobody has asked for that.
pub fn quiet() -> bool {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    profile().is_ok_and(|p| p != OPEN)
}
/// Whether there is something to give back.
pub fn held() -> bool {
    note().exists() || reg_text(HKEY_CURRENT_USER, ONCE, &once()).is_some()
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
/// Give it back, trying as often as that. Windows may still be starting, and one try takes a few seconds then.
pub fn give_back(tries: u32) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // Windows takes its line away before it runs it, so with `--tidy` there may be no note any more.
    for _ in 0..tries {
        let turn = Turn::new();
        if undo() {
            return;
        }
        drop(turn);
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Changes a setting of Windows for a moment: `cargo test -p smooth-platform banners -- --ignored`.
    #[test]
    #[ignore = "switches do not disturb"]
    fn what_an_older_version_left_is_given_back() {
        let home = std::env::temp_dir().join(format!("smooth-banners-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("SMOOTH_HOME", &home);
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).unwrap() };
        let before = profile().unwrap();
        assert!(!held() && set(QUIET));
        std::fs::write(note(), "1").unwrap();
        assert!(held());
        give_back(5);
        assert!(!held() && profile().unwrap() == OPEN);
        assert!(set(&before));
        let _ = std::fs::remove_dir_all(home);
    }
}
