//! Several apps may have something to play. They lie on each other like cards, and one is in front.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub key: u64,
    pub playing: bool,
    /// The one Windows would control.
    pub current: bool,
}

/// What the user picked, once `was` has become `now`. The pick lasts until its app is gone, or until it is
/// silent and another one begins to play.
pub fn keep(was: &[Card], now: &[Card], picked: Option<u64>) -> Option<u64> {
    let own = now.iter().find(|c| Some(c.key) == picked)?;
    let began = |c: &&Card| c.playing && !was.iter().any(|w| w.key == c.key && w.playing);
    if own.playing {
        return picked;
    }
    now.iter().find(began).map(|c| c.key).or(picked)
}

/// Which card lies in front.
pub fn front(cards: &[Card], picked: Option<u64>) -> Option<usize> {
    let at = |f: &dyn Fn(&Card) -> bool| cards.iter().position(f);
    at(&|c| Some(c.key) == picked).or_else(|| at(&|c| c.current)).or_else(|| at(&|c| c.playing)).or((!cards.is_empty()).then_some(0))
}

/// The card so many steps behind the one in front, around the whole deck.
pub fn turn(front: usize, by: i32, count: usize) -> usize {
    (front as i64 + by as i64).rem_euclid(count.max(1) as i64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    fn card(key: u64, playing: bool, current: bool) -> Card {
        Card { key, playing, current }
    }

    #[test]
    fn without_a_pick_the_choice_of_windows_lies_in_front() {
        assert_eq!(front(&[], None), None);
        assert_eq!(front(&[card(1, true, false), card(2, false, true)], None), Some(1));
        assert_eq!(front(&[card(1, false, false), card(2, true, false)], None), Some(1));
        assert_eq!(front(&[card(1, false, false), card(2, false, false)], None), Some(0));
        assert_eq!(front(&[card(1, true, true), card(2, false, false)], Some(2)), Some(1));
    }

    #[test]
    fn a_pick_lasts_until_another_app_begins_to_play() {
        let both = [card(1, true, true), card(2, true, false)];
        let paused = [card(1, true, true), card(2, false, false)];
        assert_eq!(keep(&both, &both, Some(2)), Some(2));
        // Pausing it does not turn to the one that has been playing all along.
        assert_eq!(keep(&both, &paused, Some(2)), Some(2));
        assert_eq!(keep(&paused, &paused, Some(2)), Some(2));
        // The other one begins, or a new one comes.
        let silent = [card(1, false, true), card(2, false, false)];
        assert_eq!(keep(&silent, &paused, Some(2)), Some(1));
        assert_eq!(keep(&silent, &[silent[0], silent[1], card(3, true, false)], Some(2)), Some(3));
        // While it plays, nothing takes its place.
        assert_eq!(keep(&[card(1, false, true), card(2, true, false)], &both, Some(2)), Some(2));
        assert_eq!(keep(&both, &[card(1, true, true)], Some(2)), None);
        assert_eq!(keep(&both, &both, None), None);
    }

    #[test]
    fn turning_goes_around() {
        assert_eq!(turn(0, 1, 3), 1);
        assert_eq!(turn(2, 1, 3), 0);
        assert_eq!(turn(0, -1, 3), 2);
        assert_eq!(turn(0, 1, 0), 0);
    }
}
