//! Mice, headsets and the like, and how full their batteries are.

/// Below this a battery is low, and below that nearly empty. In percent.
pub const LOW: u8 = 20;
pub const EMPTY: u8 = 10;
/// From here on it counts as filled up again, and the next time it is low is worth a word. Not right above `LOW`:
/// a battery whose level is worked out from its voltage goes up and down a little.
const REFILLED: u8 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Keyboard,
    Headset,
    Earbuds,
    Gamepad,
    #[default]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Charge {
    /// Nothing while it is charged, if it can only be worked out from the voltage: that is too high then.
    pub percent: Option<u8>,
    pub charging: bool,
    /// Worked out, not told by the device.
    pub guessed: bool,
}
impl Charge {
    pub fn low(&self) -> bool {
        !self.charging && self.percent.is_some_and(|p| p < LOW)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub kind: Kind,
    pub charge: Charge,
    pub bluetooth: bool,
}

/// Those on the bar.
pub fn shown<'a>(all: &'a [Device], hidden: &'a [String]) -> impl Iterator<Item = &'a Device> {
    all.iter().filter(|d| !hidden.contains(&d.name))
}

/// The name without what its kind says already.
pub fn short(name: &str) -> String {
    let s = name.trim();
    let s = s.strip_prefix("Logitech ").unwrap_or(s);
    let end = [" Wireless Gaming Headset", " Wireless Gaming Mouse", " Gaming Headset", " Gaming Mouse", " Gaming Keyboard"].iter().find_map(|e| s.strip_suffix(e));
    end.unwrap_or(s).trim().to_string()
}

/// What a Bluetooth device is, by its class (the major one, then the minor one) and its name. The class knows no earbuds,
/// and devices with low energy have none.
pub fn kind_of(class: Option<(u8, u8)>, name: &str) -> Kind {
    let n = name.to_lowercase();
    let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |all: &[&str]| all.iter().any(|w| n.contains(w));
    if words.iter().any(|w| matches!(*w, "ear" | "buds" | "earbuds" | "earphones")) || has(&["airpods", "buds"]) {
        return Kind::Earbuds;
    }
    match class {
        Some((4, 1 | 2 | 6)) => return Kind::Headset,
        // The two upper bits say what it is typed or pointed with, the others what it is besides.
        Some((5, minor)) => match (minor >> 4, minor & 15) {
            (_, 1 | 2) => return Kind::Gamepad,
            (1 | 3, _) => return Kind::Keyboard,
            (2, _) => return Kind::Mouse,
            _ => {}
        },
        _ => {}
    }
    if has(&["mouse", "trackball"]) {
        Kind::Mouse
    } else if has(&["keyboard"]) {
        Kind::Keyboard
    } else if has(&["headset", "headphone"]) {
        Kind::Headset
    } else if has(&["controller", "gamepad"]) {
        Kind::Gamepad
    } else {
        Kind::Other
    }
}

/// Seconds from one look to the next. A mouse that sleeps says nothing, not even that it is there. So if one is `silent` that was not
/// heard before, for so many looks in a row, the next comes sooner, but less so each time: it may just be switched off.
pub fn pause(silent: u32) -> u64 {
    const USUAL: u64 = 120;
    match silent {
        0 => USUAL,
        n => (5 << (n - 1).min(5)).min(USUAL),
    }
}

/// Which devices are to be told about, each once until it has been charged.
#[derive(Default)]
pub struct Watch(Vec<String>);
impl Watch {
    /// Those that are low since the last look.
    pub fn look<'a>(&mut self, all: impl Iterator<Item = &'a Device>) -> Vec<&'a Device> {
        let mut new = vec![];
        for d in all {
            if d.charge.low() {
                if !self.0.contains(&d.name) {
                    self.0.push(d.name.clone());
                    new.push(d);
                }
            } else if d.charge.charging || d.charge.percent.is_some_and(|p| p >= REFILLED) {
                self.0.retain(|n| *n != d.name);
            }
        }
        new
    }
}

/// HID++, the language of Logitech's devices, as far as their batteries are concerned. A device has numbered features, and says for
/// each the place where it can be asked. All this is only read.
pub mod hidpp {
    use super::{Charge, Kind};

    /// The features that know of a battery, the best first.
    pub const UNIFIED: u16 = 0x1004;
    pub const LEVELS: u16 = 0x1000;
    pub const VOLTAGE: u16 = 0x1001;
    pub const ADC: u16 = 0x1F20;
    pub const BATTERIES: [u16; 4] = [UNIFIED, LEVELS, VOLTAGE, ADC];
    /// Its name and kind.
    pub const NAME: u16 = 0x0005;

    /// The function of a feature that tells the state of the battery.
    pub fn function(feature: u16) -> u8 {
        (feature == UNIFIED) as u8
    }
    /// What the answer means. `None`: the device is off, or makes no sense.
    pub fn charge(feature: u16, a: &[u8]) -> Option<Charge> {
        let &[a0, a1, a2, ..] = a else { return None };
        let told = |percent: u8, charging| Charge { percent: Some(percent.min(100)), charging, guessed: false };
        let volts = |charging: bool| {
            let mv = u16::from_be_bytes([a0, a1]);
            // Anything else is no battery with a cell of lithium.
            (2800..=4500).contains(&mv).then(|| Charge { percent: (!charging).then(|| by_voltage(mv)), charging, guessed: true })
        };
        match feature {
            UNIFIED => {
                let charging = matches!(a2, 1 | 2);
                match (a0, a1) {
                    // Some only know about how full they are: critical, low, good, full.
                    (0, 0) => None,
                    (0, 1) => Some(Charge { guessed: true, ..told(5, charging) }),
                    (0, 2) => Some(Charge { guessed: true, ..told(15, charging) }),
                    (0, 4) => Some(Charge { guessed: true, ..told(55, charging) }),
                    (0, _) => Some(Charge { guessed: true, ..told(95, charging) }),
                    (p, _) => Some(told(p, charging)),
                }
            }
            LEVELS => match a2 {
                0 => (a0 > 0).then(|| told(a0, false)),
                1 | 2 | 4 => Some(Charge { percent: (a0 > 0).then_some(a0.min(100)), charging: true, guessed: false }),
                3 => Some(told(100, false)),
                _ => None,
            },
            VOLTAGE => volts(a2 & 0x80 != 0),
            // The receiver answers for a headset that is off, but without this bit.
            ADC if a2 & 1 != 0 => volts(a2 & 2 != 0),
            _ => None,
        }
    }

    /// How full a lithium cell is that has this voltage while it is in light use.
    fn by_voltage(mv: u16) -> u8 {
        const CURVE: [(u16, u8); 13] = [(3500, 0), (3579, 2), (3646, 5), (3671, 10), (3717, 20), (3751, 30), (3778, 40), (3811, 50), (3859, 60), (3922, 70), (3989, 80), (4067, 90), (4186, 100)];
        let above = CURVE.iter().position(|p| p.0 > mv).unwrap_or(CURVE.len());
        match above {
            0 => 0,
            13 => 100,
            n => {
                let ((v0, p0), (v1, p1)) = (CURVE[n - 1], CURVE[n]);
                p0 + ((mv - v0) as f32 / (v1 - v0) as f32 * (p1 - p0) as f32).round() as u8
            }
        }
    }

    pub fn kind(n: u8) -> Kind {
        match n {
            0 | 2 => Kind::Keyboard,
            3..=5 => Kind::Mouse,
            8 => Kind::Headset,
            11 | 12 => Kind::Gamepad,
            _ => Kind::Other,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        fn full(percent: u8) -> Option<Charge> {
            Some(Charge { percent: Some(percent), charging: false, guessed: false })
        }

        #[test]
        fn a_mouse_and_a_headset_say_how_full_they_are() {
            // Answers of a G502 X PLUS and a G733.
            assert_eq!(charge(UNIFIED, &[0x44, 4, 0, 0]), full(68));
            assert_eq!(charge(ADC, &[0x0f, 0x7b, 1, 0]), Some(Charge { percent: Some(76), charging: false, guessed: true }));
        }
        #[test]
        fn what_is_charged_or_off_is_told_apart() {
            assert!(charge(UNIFIED, &[45, 4, 1]).unwrap().charging);
            assert_eq!(charge(UNIFIED, &[100, 8, 3]), full(100), "it is plugged in, but done");
            assert_eq!(charge(ADC, &[0x0f, 0x7b, 3]), Some(Charge { percent: None, charging: true, guessed: true }), "the voltage says nothing then");
            assert_eq!(charge(ADC, &[0x0f, 0x7b, 0]), None);
            assert_eq!(charge(ADC, &[0, 0, 1]), None);
            assert_eq!(charge(VOLTAGE, &[0x0f, 0x7b, 0x80]).unwrap().percent, None);
            assert_eq!(charge(LEVELS, &[50, 20, 0]), full(50));
            assert_eq!(charge(LEVELS, &[0, 0, 1]), Some(Charge { percent: None, charging: true, guessed: false }));
            assert_eq!((charge(LEVELS, &[0, 0, 0]), charge(LEVELS, &[50, 20, 6]), charge(UNIFIED, &[1])), (None, None, None));
        }
        #[test]
        fn one_that_knows_only_words_gets_a_rough_number() {
            let c = charge(UNIFIED, &[0, 2, 0]).unwrap();
            assert!(c.guessed && c.low());
        }
        #[test]
        fn voltages_rise_with_the_level() {
            assert_eq!([3000, 3500, 3717, 3811, 4186, 4300].map(by_voltage), [0, 0, 20, 50, 100, 100]);
            assert!((3400..4300).map(by_voltage).is_sorted());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device(name: &str, percent: u8, charging: bool) -> Device {
        Device { name: name.into(), charge: Charge { percent: Some(percent), charging, guessed: false }, ..Default::default() }
    }

    #[test]
    fn a_low_battery_is_told_about_once() {
        let mut w = Watch::default();
        let mut told = |p, charging| w.look([device("mouse", p, charging)].iter()).len();
        assert_eq!([told(25, false), told(19, false), told(18, false)], [0, 1, 0]);
        assert_eq!([told(21, false), told(19, false)], [0, 0], "it only wavers");
        assert_eq!([told(19, true), told(60, false), told(19, false)], [0, 0, 1], "it has been charged");
        assert_eq!([told(30, false), told(5, false)], [0, 1], "nobody saw it being charged");
    }
    #[test]
    fn one_that_is_away_for_a_while_is_not_told_about_again() {
        let mut w = Watch::default();
        assert_eq!(w.look([device("mouse", 9, false)].iter()).len(), 1);
        assert_eq!(w.look([].iter()).len(), 0);
        assert_eq!(w.look([device("mouse", 9, false)].iter()).len(), 0);
    }
    #[test]
    fn a_silent_device_is_asked_again_soon_but_not_all_the_time() {
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 90].map(pause), [120, 5, 10, 20, 40, 80, 120, 120]);
    }
    #[test]
    fn kinds_of_bluetooth_devices() {
        assert_eq!(kind_of(Some((4, 1)), "Ear (2)"), Kind::Earbuds);
        assert_eq!(kind_of(Some((4, 6)), "WH-1000XM5"), Kind::Headset);
        assert_eq!(kind_of(None, "Gear mouse"), Kind::Mouse, "not an ear");
        assert_eq!([0x10, 0x20, 0x02, 0x30].map(|m| kind_of(Some((5, m)), "X")), [Kind::Keyboard, Kind::Mouse, Kind::Gamepad, Kind::Keyboard]);
        assert_eq!(kind_of(None, "Xbox Wireless Controller"), Kind::Gamepad);
        assert_eq!(kind_of(Some((2, 3)), "Phone"), Kind::Other);
    }
    #[test]
    fn names_are_kept_short() {
        assert_eq!(short("G733 Gaming Headset"), "G733");
        assert_eq!(short("Logitech G502 X PLUS"), "G502 X PLUS");
        assert_eq!(short("MX Master 3S"), "MX Master 3S");
    }
    #[test]
    fn hidden_ones_stay_off_the_bar() {
        let all = [device("a", 1, false), device("b", 2, false)];
        assert_eq!(shown(&all, &["a".into()]).map(|d| d.name.as_str()).collect::<Vec<_>>(), ["b"]);
    }
}
