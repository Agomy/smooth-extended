//! How full the batteries of devices have been in the last days, and how long they will last.
use crate::gear::{Device, Kind};
use crate::refill::{self, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HOUR: i64 = 3600;
/// How far back it goes, in days and in seconds.
pub const DAYS: i64 = 7;
const KEPT: i64 = DAYS * 24 * HOUR;
/// Charging is remembered for longer: the next time it will go much the same way, and that may be weeks later.
const CHARGES: i64 = 60 * 24 * HOUR;
/// Not heard of for longer than this, a device was off or asleep, or the PC was. Looks are two minutes apart.
const GAP: i64 = 15 * 60;
/// A level worked out from a voltage goes up and down by one all the time. That is no change.
const FLUTTER: u8 = 2;
/// So much more than before, and it has been charged, even if nobody saw it.
const RISE: i64 = 5;
/// A battery has to fall by this much, and over this time, before it says anything about the rest.
const FALLEN: i64 = 10;
/// Points of a curve over all days.
const POINTS: f32 = 240.0;

/// A time in which the level was the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Level {
    from: i64,
    to: i64,
    percent: u8,
    charging: bool,
}

/// By the names of the devices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History(BTreeMap<String, Vec<Level>>);

/// A part of the curve without a gap: where it begins and ends, from 0 for the first of the days to 1 for now, and levels at equal distances.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub from: f32,
    pub to: f32,
    pub levels: Vec<f32>,
}

/// How long a battery will last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Hours(u64),
    Days(u64),
}

/// These are switched on to be used, so what counts is the time they are on. A mouse lies there and is ready all day.
fn by_use(k: Kind) -> bool {
    matches!(k, Kind::Headset | Kind::Earbuds | Kind::Gamepad)
}

impl History {
    /// What the devices say now. Says whether there is something new to save.
    pub fn look(&mut self, all: &[Device], now: i64) -> bool {
        let mut new = false;
        for d in all {
            let Some(percent) = d.charge.percent else { continue };
            let list = self.0.entry(d.name.clone()).or_default();
            // The clock was put back.
            list.retain(|l| l.from <= now);
            let charging = d.charge.charging;
            if let Some(l) = list.last_mut() {
                l.to = l.to.min(now);
                let same = if d.charge.guessed { l.percent.abs_diff(percent) < FLUTTER } else { l.percent == percent };
                if same && l.charging == charging && now - l.to <= GAP {
                    l.to = now;
                    continue;
                }
            }
            list.push(Level { from: now, to: now, percent, charging });
            new = true;
        }
        self.0.retain(|_, list| {
            list.retain(|l| l.to > now - if l.charging { CHARGES } else { KEPT });
            !list.is_empty()
        });
        new
    }

    /// The curve of a device.
    pub fn curve(&self, name: &str, now: i64) -> Vec<Run> {
        let Some(list) = self.0.get(name) else { return vec![] };
        let begin = now - KEPT;
        list.chunk_by(|a, b| b.from - a.to <= GAP)
            .filter_map(|run| {
                let (first, last) = (run.first()?, run.last()?);
                let (from, to) = (first.from.max(begin), last.to.min(now));
                if to < from {
                    return None;
                }
                let share = |t: i64| (t - begin) as f32 / KEPT as f32;
                let steps = ((share(to) - share(from)) * POINTS).ceil().max(1.0) as i64;
                let levels = (0..=steps).map(|i| level_at(run, from + (to - from) * i / steps) / 100.0).collect();
                Some(Run { from: share(from), to: share(to), levels })
            })
            .collect()
    }

    /// How long the battery of a device lasts if things go on as in the last days. Nothing while that cannot be said.
    pub fn left(&self, d: &Device) -> Option<Left> {
        let percent = d.charge.percent.filter(|_| !d.charge.charging)?;
        let on = by_use(d.kind);
        let (mut fallen, mut time) = (0, 0);
        for part in discharges(self.0.get(&d.name)?) {
            if on {
                for p in part.windows(2).filter(|p| p[1].from - p[0].to <= GAP) {
                    fallen += p[0].percent as i64 - p[1].percent as i64;
                    time += p[1].from - p[0].to;
                }
                time += part.iter().map(|l| l.to - l.from).sum::<i64>();
            } else {
                fallen += part[0].percent as i64 - part[part.len() - 1].percent as i64;
                time += part[part.len() - 1].to - part[0].from;
            }
        }
        // One evening says nothing about a mouse that is not used at night.
        if fallen < FALLEN || time < if on { HOUR } else { 24 * HOUR } {
            return None;
        }
        let hours = percent as f64 * time as f64 / fallen as f64 / HOUR as f64;
        Some(if on || hours < 36.0 { Left::Hours(hours.round().max(1.0) as u64) } else { Left::Days((hours / 24.0).round() as u64) })
    }

    /// Seconds until a battery that is being charged is full. Nothing while that cannot be said, or if its level is only guessed.
    pub fn full(&self, d: &Device, now: i64) -> Option<i64> {
        d.charge.percent.filter(|_| d.charge.charging && !d.charge.guessed)?;
        let mut all = charges(self.0.get(&d.name)?);
        let this = all.pop().filter(|c| now - c.to <= GAP)?;
        refill::left(&this.points, all.iter().rev().find(|c| c.full()).map(|c| &c.points[..]), now)
    }
}

/// One time on the cable.
struct Filling {
    points: Vec<Point>,
    to: i64,
}
impl Filling {
    fn full(&self) -> bool {
        self.points.last().is_some_and(|p| p.1 >= refill::DONE)
    }
}
/// All of them, the oldest first.
fn charges(list: &[Level]) -> Vec<Filling> {
    let mut all: Vec<Filling> = vec![];
    let mut on = false;
    for l in list {
        let goes_on = on && all.last().is_some_and(|c| l.from - c.to <= GAP);
        on = l.charging;
        // When it is done it no longer says that it is charged.
        if !goes_on && l.charging {
            all.push(Filling { points: vec![], to: 0 });
        } else if !goes_on || !l.charging && l.percent < refill::DONE {
            continue;
        }
        if let Some(c) = all.last_mut() {
            c.points.push((l.from, l.percent));
            c.to = l.to;
        }
    }
    all
}

/// Between two levels it goes straight from one to the other.
fn level_at(run: &[Level], t: i64) -> f32 {
    let n = run.partition_point(|l| l.from <= t).max(1);
    let a = run[n - 1];
    let Some(b) = run.get(n) else { return a.percent as f32 };
    let k = (t - a.from) as f32 / (b.from - a.from).max(1) as f32;
    a.percent as f32 + (b.percent as f32 - a.percent as f32) * k.clamp(0.0, 1.0)
}

/// The times between two charges.
fn discharges(list: &[Level]) -> Vec<&[Level]> {
    let mut parts = vec![];
    let (mut from, mut least) = (0, i64::MAX);
    for (i, l) in list.iter().enumerate() {
        let p = l.percent as i64;
        if l.charging || p >= least.saturating_add(RISE) {
            parts.push(&list[from..i]);
            from = if l.charging { i + 1 } else { i };
            least = i64::MAX;
        }
        if !l.charging {
            least = least.min(p);
        }
    }
    parts.push(&list[from..]);
    parts.retain(|p| !p.is_empty());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::Charge;

    const START: i64 = 1_800_000_000;
    fn dev(kind: Kind, percent: u8) -> Device {
        Device { name: "It".into(), kind, charge: Charge { percent: Some(percent), ..Default::default() }, bluetooth: false }
    }
    /// Looks every two minutes for so many hours, at a level that falls by `per` percent an hour.
    fn hours(h: &mut History, d: &mut Device, from: i64, hours: i64, level: f64, per: f64) -> f64 {
        for t in (0..=hours * HOUR).step_by(120) {
            d.charge.percent = Some((level - per * t as f64 / HOUR as f64).round() as u8);
            h.look(std::slice::from_ref(d), from + t);
        }
        level - per * hours as f64
    }

    #[test]
    fn only_a_change_is_worth_saving() {
        let (mut h, mut d) = (History::default(), dev(Kind::Mouse, 60));
        assert!(h.look(&[d.clone()], START));
        assert!(!h.look(&[d.clone()], START + 120));
        d.charge.percent = Some(59);
        assert!(h.look(&[d.clone()], START + 240));
        assert!(h.look(&[d.clone()], START + 240 + GAP + 1), "it was away");
        assert_eq!(h.0["It"].len(), 3);
        d.charge.percent = None;
        assert!(!h.look(&[d], START + 5000), "a level nobody knows");
    }
    #[test]
    fn a_guess_may_flutter() {
        let (mut h, mut d) = (History::default(), dev(Kind::Headset, 60));
        d.charge.guessed = true;
        for (i, p) in [60, 61, 60, 59, 60].into_iter().enumerate() {
            d.charge.percent = Some(p);
            assert_eq!(h.look(&[d.clone()], START + 120 * i as i64), i == 0);
        }
        d.charge.percent = Some(58);
        assert!(h.look(&[d], START + 700));
    }
    #[test]
    fn a_week_is_kept() {
        let (mut h, d) = (History::default(), dev(Kind::Mouse, 60));
        h.look(std::slice::from_ref(&d), START);
        h.look(&[], START + KEPT - 1);
        assert_eq!(h.0.len(), 1);
        h.look(&[], START + KEPT);
        assert_eq!(h, History::default());
        // And nothing from the future, once the clock is right again.
        h.look(std::slice::from_ref(&d), START + KEPT);
        h.look(std::slice::from_ref(&d), START);
        assert_eq!(h.0["It"], [Level { from: START, to: START, percent: 60, charging: false }]);
    }
    #[test]
    fn a_curve_has_gaps_and_ends_now() {
        let (mut h, mut d) = (History::default(), dev(Kind::Headset, 100));
        hours(&mut h, &mut d, START, 5, 100.0, 5.0);
        hours(&mut h, &mut d, START + 24 * HOUR, 5, 75.0, 5.0);
        let c = h.curve("It", START + 29 * HOUR);
        assert_eq!(c.len(), 2);
        assert!(c[0].to < c[1].from && c[1].to == 1.0);
        assert_eq!((c[0].levels[0], *c[0].levels.last().unwrap(), *c[1].levels.last().unwrap()), (1.0, 0.75, 0.5));
        assert!(c.iter().all(|r| r.levels.len() > 1 && r.levels.is_sorted_by(|a, b| a >= b)));
        // What began before the first of the days begins at the edge.
        let later = h.curve("It", START + KEPT + 2 * HOUR);
        assert_eq!(later[0].from, 0.0);
        assert!((later[0].levels[0] - 0.9).abs() < 0.02);
        assert!(h.curve("Another", START).is_empty());
        // One look is a curve as well.
        let mut one = History::default();
        one.look(&[d], START);
        assert_eq!(one.curve("It", START), [Run { from: 1.0, to: 1.0, levels: vec![0.5; 2] }]);
    }
    #[test]
    fn a_mouse_lasts_days_and_a_headset_hours() {
        // Eight hours a day, twelve percent each time.
        for (kind, left) in [(Kind::Mouse, Left::Days(4)), (Kind::Headset, Left::Hours(35))] {
            let (mut h, mut d, mut level) = (History::default(), dev(kind, 100), 100.0);
            hours(&mut h, &mut d, START, 4, level, 1.5);
            assert_eq!(h.left(&d), None, "too early for {kind:?}");
            h = History::default();
            for day in 0..4 {
                level = hours(&mut h, &mut d, START + day * 24 * HOUR, 8, level, 1.5);
            }
            assert_eq!((d.charge.percent, h.left(&d)), (Some(52), Some(left)));
            d.charge.charging = true;
            assert_eq!(h.left(&d), None);
        }
    }
    #[test]
    fn charging_ends_sooner_or_later() {
        let (mut h, mut d) = (History::default(), dev(Kind::Mouse, 20));
        hours(&mut h, &mut d, START, 1, 21.0, 1.0);
        assert_eq!(h.full(&d, START + HOUR), None, "it is not charged");
        d.charge.charging = true;
        let from = START + HOUR + 120;
        hours(&mut h, &mut d, from, 1, 30.0, -60.0);
        let guess = h.full(&d, from + HOUR).unwrap();
        assert!((600..2400).contains(&guess), "{guess}");
        assert_eq!(h.full(&d, from + HOUR + GAP + 1), None, "it is gone");
        // It takes its time at the end, and says that it is done by no longer being charged.
        hours(&mut h, &mut d, from + HOUR + 120, 1, 90.0, -8.0);
        d.charge = Charge { percent: Some(100), ..Default::default() };
        h.look(&[d.clone()], from + 2 * HOUR + 240);
        assert_eq!(h.full(&d, from + 2 * HOUR + 240), None);
        // Three weeks later that is still known.
        let later = from + 21 * 24 * HOUR;
        d.charge.charging = true;
        hours(&mut h, &mut d, later, 1, 30.0, -60.0);
        let knows = h.full(&d, later + HOUR).unwrap();
        assert!((HOUR - 300..HOUR + 600).contains(&knows), "{knows}");
        d.charge.guessed = true;
        assert_eq!(h.full(&d, later + HOUR), None);
    }
    #[test]
    fn charging_does_not_count() {
        // Seen or not: three days down, filled up, another three days down.
        for seen in [true, false] {
            let (mut h, mut d) = (History::default(), dev(Kind::Mouse, 100));
            hours(&mut h, &mut d, START, 72, 60.0, 0.5);
            if seen {
                d.charge.charging = true;
                hours(&mut h, &mut d, START + 72 * HOUR + 120, 2, 24.0, -38.0);
                d.charge.charging = false;
            }
            hours(&mut h, &mut d, START + 75 * HOUR, 72, 100.0, 0.5);
            assert_eq!((d.charge.percent, h.left(&d)), (Some(64), Some(Left::Days(5))), "seen: {seen}");
        }
    }
}
