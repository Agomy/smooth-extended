//! The tabs of an Explorer window: each is a window of its own inside of it, the one in front first. What they are called on the strip of
//! tabs, and how to get from one to another, is only told to screen readers.
use crate::image::{from_hbitmap, Pixels};
use crate::util::hwnd;
use crate::wins;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TAB: PCWSTR = w!("ShellTabWindowClass");
/// What Explorer itself sends to close the tab in front.
const CLOSE: usize = 0xA021;
/// How long a tab may take to come to the front.
const PATIENCE: Duration = Duration::from_millis(1500);
/// As wide as a picture gets. It is shown much smaller.
const WIDE: i32 = 480;

#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub id: isize,
    pub title: String,
    pub front: bool,
}

fn name(h: HWND) -> String {
    // Without asking the window, which may be busy.
    let mut b = [0u16; 512];
    let n = unsafe { InternalGetWindowText(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn children(h: isize, class: PCWSTR) -> Vec<HWND> {
    let (mut all, mut last) = (vec![], None);
    // Without a window it would be all there are on the desktop.
    if h == 0 {
        return all;
    }
    // Windows can come and go meanwhile, so this must end by itself.
    while let (Ok(c), true) = (unsafe { FindWindowExW(Some(hwnd(h)), last, class, None) }, all.len() < 200) {
        all.push(c);
        last = Some(c);
    }
    all
}
/// The tabs of this window, the one in front first. None if it is not one of Explorer.
pub fn of(h: isize) -> Vec<Tab> {
    if wins::class(hwnd(h)) != "CabinetWClass" {
        return vec![];
    }
    children(h, TAB).into_iter().enumerate().map(|(i, t)| Tab { id: t.0 as isize, title: name(t), front: i == 0 }).collect()
}
fn in_front(h: isize) -> Option<isize> {
    children(h, TAB).first().map(|t| t.0 as isize)
}

/// The elements of the strip of tabs, from left to right.
fn strip(h: isize) -> Result<Vec<IUIAutomationElement>> {
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetConnectionTimeout(1000)?;
        ui.SetTransactionTimeout(1000)?;
        let tab = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TabItemControlTypeId.0))?;
        // Not in the whole window: below a tab are all the files that it shows.
        for c in children(h, PCWSTR::null()).into_iter().filter(|c| wins::class(*c) != "ShellTabWindowClass") {
            let Ok(found) = ui.ElementFromHandle(c).and_then(|e| e.FindAll(TreeScope_Descendants, &tab)) else { continue };
            let all: Vec<_> = (0..found.Length()?).filter_map(|i| found.GetElement(i).ok()).collect();
            if !all.is_empty() {
                return Ok(all);
            }
        }
        Ok(vec![])
    }
}
/// What stands on the tabs, from left to right. Takes a moment.
pub fn names(h: isize) -> Vec<String> {
    if wins::hung(h) {
        return vec![];
    }
    strip(h).unwrap_or_default().iter().filter_map(|e| unsafe { e.CurrentName() }.ok().map(|n| n.to_string())).collect()
}

/// What a tab behind the one in front looks like now. There is no live picture of those, and none at all while the window is minimized.
pub fn picture(h: isize, tab: isize) -> Option<Pixels> {
    if wins::hung(h) || wins::minimized(h) {
        return None;
    }
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(hwnd(tab), &mut r).ok()?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 2 || h < 2 {
            return None;
        }
        let screen = GetDC(None);
        let (big, small) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let k = (WIDE as f32 / w as f32).min(1.0);
        let (sw, sh) = ((w as f32 * k).round() as i32, ((h as f32 * k).round() as i32).max(1));
        let (a, b) = (CreateCompatibleBitmap(screen, w, h), CreateCompatibleBitmap(screen, sw, sh));
        let (was_a, was_b) = (SelectObject(big, a.into()), SelectObject(small, b.into()));
        // Not with what the window manager has: that is the tab in front, whichever one asks for.
        let drawn = PrintWindow(hwnd(tab), big, PRINT_WINDOW_FLAGS(0)).as_bool();
        SetStretchBltMode(small, HALFTONE);
        let made = drawn && StretchBlt(small, 0, 0, sw, sh, Some(big), 0, 0, w, h, SRCCOPY).as_bool();
        SelectObject(big, was_a);
        SelectObject(small, was_b);
        let p = made.then(|| from_hbitmap(b)).flatten();
        let _ = (DeleteObject(a.into()), DeleteObject(b.into()), DeleteDC(big), DeleteDC(small));
        ReleaseDC(None, screen);
        let mut p = p?;
        p.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|q| q[3] = 255);
        Some(p)
    }
}

fn wait(what: impl Fn() -> bool, long: Duration) -> bool {
    let end = Instant::now() + long;
    while !what() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    true
}
/// Bring this tab to the front of its window, which stays where it is. Returns whether it is there now.
pub fn show(h: isize, tab: isize) -> bool {
    if in_front(h) == Some(tab) {
        return true;
    }
    if !children(h, TAB).iter().any(|t| t.0 as isize == tab) || wins::hung(h) {
        return false;
    }
    let title = name(hwnd(tab));
    // A window that is just coming back has no strip yet.
    let mut all = vec![];
    for _ in 0..5 {
        all = strip(h).unwrap_or_default();
        if !all.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut before = in_front(h);
    // Two folders can have the same name. Only the window itself tells whether it was the right one.
    for e in all.iter().filter(|e| unsafe { e.CurrentName() }.is_ok_and(|n| n == title.as_str())) {
        let Ok(item) = (unsafe { e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) }) else { continue };
        // That one is in front already, so it is not the one.
        if unsafe { item.CurrentIsSelected() }.is_ok_and(|on| on.as_bool()) {
            continue;
        }
        if unsafe { item.Select() }.is_ok() && wait(|| in_front(h) != before, Duration::from_millis(400)) {
            if in_front(h) == Some(tab) {
                return true;
            }
            before = in_front(h);
        }
    }
    false
}
/// Close this tab. Explorer only closes the one in front, so it comes there first, and the one that was there comes back afterwards.
/// Nothing is closed if it does not get there.
pub fn close(h: isize, tab: isize) -> bool {
    let all = of(h);
    let Some(front) = all.first().map(|t| t.id).filter(|_| all.iter().any(|t| t.id == tab)) else { return false };
    if all.len() == 1 {
        wins::close(h);
        return true;
    }
    if !show(h, tab) || in_front(h) != Some(tab) {
        return false;
    }
    if unsafe { PostMessageW(Some(hwnd(tab)), WM_COMMAND, WPARAM(CLOSE), LPARAM(0)) }.is_err() {
        return false;
    }
    let gone = wait(|| !unsafe { IsWindow(Some(hwnd(tab))) }.as_bool() || of(h).iter().all(|t| t.id != tab), PATIENCE);
    if front != tab {
        show(h, front);
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_of_explorer_has_no_tabs() {
        assert!(of(0).is_empty());
        assert!(!show(0, 0) && !close(0, 1));
        assert!(picture(0, 0).is_none() && names(0).is_empty());
    }
    /// SMOOTH_TABS=<number of an Explorer window> cargo test -p smooth-platform tabs -- --ignored --nocapture
    #[test]
    #[ignore = "needs a window of Explorer with tabs"]
    fn tabs_of_a_window() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let h: isize = std::env::var("SMOOTH_TABS").unwrap().parse().unwrap();
        let t = Instant::now();
        println!("{:?} {:?}", of(h), t.elapsed());
        println!("{:?} {:?}", names(h), t.elapsed());
        for tab in of(h).iter().filter(|t| !t.front) {
            println!("{:?} {:?}", picture(h, tab.id), t.elapsed());
            println!("shown {}: {} {:?}", tab.id, show(h, tab.id), t.elapsed());
        }
        println!("{:?}", of(h));
    }
}
