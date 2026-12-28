//! How fast the processor runs right now, and what it is called.
use crate::util::{reg_text, reg_u32};
use windows::core::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

const ABOUT: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";

/// Without what every processor has in its name.
pub fn name() -> String {
    short(&reg_text(HKEY_LOCAL_MACHINE, ABOUT, "ProcessorNameString").unwrap_or_default())
}
fn short(name: &str) -> String {
    let s = name.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let s = s.split(" @ ").next().unwrap_or_default();
    let words: Vec<&str> = s.split_whitespace().filter(|w| !matches!(*w, "CPU" | "Processor") && !w.ends_with("-Core")).collect();
    words.join(" ")
}

/// The other ways to ask always answer with the speed on the label.
pub struct Clock {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    /// In GHz.
    label: f32,
}
impl Clock {
    pub fn new() -> Option<Clock> {
        let label = reg_u32(HKEY_LOCAL_MACHINE, ABOUT, "~MHz")? as f32 / 1000.0;
        let mut c = Clock { query: Default::default(), counter: Default::default(), label };
        unsafe {
            if PdhOpenQueryW(None, 0, &mut c.query) != 0 {
                return None;
            }
            // Dropping `c` closes the query.
            let ok = PdhAddEnglishCounterW(c.query, w!(r"\Processor Information(_Total)\% Processor Performance"), 0, &mut c.counter) == 0;
            (ok && PdhCollectQueryData(c.query) == 0).then_some(c)
        }
    }
    /// The mean since the last time, in GHz.
    pub fn now(&self) -> Option<f32> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        unsafe {
            let ok = PdhCollectQueryData(self.query) == 0 && PdhGetFormattedCounterValue(self.counter, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), None, &mut v) == 0;
            // 0x8000: more than 100% is what this is about.
            let ghz = v.Anonymous.doubleValue as f32 / 100.0 * self.label;
            (ok && v.CStatus == 0 && ghz > 0.0).then_some(ghz)
        }
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_short() {
        assert_eq!(short("AMD Ryzen 9 5950X 16-Core Processor            "), "AMD Ryzen 9 5950X");
        assert_eq!(short("Intel(R) Core(TM) i7-10700K CPU @ 3.80GHz"), "Intel Core i7-10700K");
        assert_eq!(short("13th Gen Intel(R) Core(TM) i5-13600K"), "13th Gen Intel Core i5-13600K");
    }
}
