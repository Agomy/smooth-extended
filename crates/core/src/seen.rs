//! Which notifications have been looked at. Windows only knows which ones there are.
use serde::{Deserialize, Serialize};

/// Seconds that still count as new once the clock turns out to have been put back.
const AHEAD: i64 = 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// Everything up to this time, in seconds since 1970.
    upto: i64,
    /// And these, one by one.
    also: Vec<u32>,
}

impl Seen {
    pub fn has(&self, id: u32, at: i64) -> bool {
        at <= self.upto || self.also.contains(&id)
    }
    /// The user has this list in front of them. Says whether anything in it was new.
    pub fn all(&mut self, list: &[(u32, i64)], now: i64) -> bool {
        if list.iter().all(|n| self.has(n.0, n.1)) {
            return false;
        }
        // One from the future, after the clock was put back, must not hide those that are still to come.
        let (late, past): (Vec<_>, Vec<_>) = list.iter().copied().partition(|n: &(u32, i64)| n.1 > now);
        self.upto = past.iter().map(|n| n.1).fold(self.upto.min(now), i64::max);
        self.also = late.iter().map(|n| n.0).collect();
        true
    }
    /// This one needs no further look.
    pub fn one(&mut self, id: u32) {
        if !self.also.contains(&id) {
            self.also.push(id);
        }
    }
    /// The first start ever: what is there already is not news. Says whether it was that.
    pub fn begin(&mut self, now: i64) -> bool {
        let first = self.upto == 0;
        if first {
            self.upto = now;
        }
        first
    }
    /// What there is now. Says whether there is something to save.
    pub fn listed(&mut self, list: &[(u32, i64)], now: i64) -> bool {
        let ahead = self.upto > now;
        self.upto = self.upto.min(now - ahead as i64 * AHEAD);
        // Windows may use the number of one that is gone again.
        let before = self.also.len();
        self.also.retain(|i| list.iter().any(|n| n.0 == *i));
        ahead || self.also.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_notification_is_new_until_it_was_looked_at() {
        let mut s = Seen::default();
        assert!(s.begin(100));
        assert!(s.has(1, 90), "what was there before Smooth is not news");
        assert!(!s.has(2, 110), "but the very first one after that is");
        assert!(!s.begin(105) && !s.has(2, 110), "also when it came while Smooth was closed");
        let list = [(1, 90), (2, 110), (3, 120)];
        assert!(!s.listed(&list, 125));
        assert!(!s.has(2, 110) && !s.has(3, 120));
        s.one(3);
        assert!(!s.has(2, 110) && s.has(3, 120));
        assert!(s.all(&list, 130));
        assert!(!s.all(&list, 131), "only once");
        assert!(list.iter().all(|n| s.has(n.0, n.1)));
        assert!(!s.has(4, 121));
    }
    #[test]
    fn numbers_are_forgotten_with_their_notifications() {
        let mut s = Seen { upto: 100, also: vec![7, 8] };
        assert!(s.listed(&[(8, 110)], 120));
        assert!(!s.has(7, 115) && s.has(8, 110));
    }
    #[test]
    fn a_clock_that_was_put_back_hides_nothing() {
        let mut s = Seen { upto: 100, also: vec![] };
        assert!(s.all(&[(1, 9000)], 200));
        assert!(s.has(1, 9000) && !s.has(2, 210));
        let mut s = Seen { upto: 9000, also: vec![] };
        assert!(s.has(2, 210));
        assert!(s.listed(&[(2, 210)], 220));
        assert!(!s.has(2, 210));
    }
}
