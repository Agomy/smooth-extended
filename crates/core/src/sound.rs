//! Which programs can be heard: not each short tone, and no flicker between two songs.
use std::time::{Duration, Instant};

/// A shorter sound is not worth telling.
const BEGIN: Duration = Duration::from_millis(1200);
/// It may be silent for so long and still counts.
const END: Duration = Duration::from_millis(900);

/// A program with sound of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub exe: String,
    /// It plays, but nothing of it comes out.
    pub muted: bool,
}

struct Known {
    voice: Voice,
    from: Instant,
    silent: Option<Instant>,
}
impl Known {
    fn shows(&self, now: Instant) -> bool {
        self.silent.unwrap_or(now) >= self.from + BEGIN
    }
}

#[derive(Default)]
pub struct Heard(Vec<Known>);
impl Heard {
    /// These play right now. A program with several sounds is only muted when all of them are.
    pub fn look(&mut self, playing: &[Voice], now: Instant) {
        self.0.retain(|k| k.silent.is_none_or(|s| now < s + END));
        for k in &mut self.0 {
            let mut own = playing.iter().filter(|v| v.exe == k.voice.exe).peekable();
            if own.peek().is_some() {
                (k.voice.muted, k.silent) = (own.all(|v| v.muted), None);
            } else if k.silent.is_none() {
                k.silent = Some(now);
            }
        }
        for v in playing {
            match self.0.iter_mut().find(|k| k.voice.exe == v.exe) {
                Some(k) if k.from == now => k.voice.muted &= v.muted,
                Some(_) => {}
                None => self.0.push(Known { voice: v.clone(), from: now, silent: None }),
            }
        }
    }
    /// Those to show.
    pub fn voices(&self, now: Instant) -> Vec<Voice> {
        let mut out: Vec<_> = self.0.iter().filter(|k| k.shows(now) && k.silent.is_none_or(|s| now < s + END)).map(|k| k.voice.clone()).collect();
        out.sort_by(|a, b| a.exe.cmp(&b.exe));
        out
    }
    /// When that changes by itself.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        self.0.iter().filter_map(|k| Some(k.silent.map_or(k.from + BEGIN, |s| s + END)).filter(|t| *t > now)).min()
    }
}

/// Programs that play, but also load files. What they say about their progress is worth showing.
pub fn is_browser(exe: &str) -> bool {
    const KNOWN: [&str; 20] = [
        "arc",
        "brave",
        "browser",
        "chrome",
        "chromium",
        "firefox",
        "floorp",
        "helium",
        "iexplore",
        "iridium",
        "librewolf",
        "maxthon",
        "msedge",
        "opera",
        "palemoon",
        "thorium",
        "vivaldi",
        "waterfox",
        "whale",
        "zen",
    ];
    let file = exe.rsplit('\\').next().unwrap_or_default().to_lowercase();
    KNOWN.contains(&file.trim_end_matches(".exe"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn voice(exe: &str, muted: bool) -> Voice {
        Voice { exe: exe.into(), muted }
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_short_tone_is_not_told() {
        let (t, mut h) = (Instant::now(), Heard::default());
        h.look(&[voice("a", false)], t);
        assert!(h.voices(t).is_empty());
        assert_eq!(h.next(t), Some(t + BEGIN));
        h.look(&[], t + ms(400));
        assert!(h.voices(t + ms(400)).is_empty() && h.voices(t + ms(1250)).is_empty(), "it was over before that");
        h.look(&[], t + ms(1400));
        assert_eq!(h.next(t + ms(1400)), None, "nothing left to wait for");
    }
    #[test]
    fn a_song_shows_until_it_has_been_silent_for_a_moment() {
        let (t, mut h) = (Instant::now(), Heard::default());
        h.look(&[voice("a", false)], t);
        assert_eq!(h.voices(t + BEGIN), [voice("a", false)]);
        assert_eq!(h.next(t + BEGIN), None, "nothing runs while it plays");
        h.look(&[], t + ms(5000));
        assert_eq!(h.voices(t + ms(5500)).len(), 1);
        h.look(&[voice("a", false)], t + ms(5600));
        assert_eq!((h.voices(t + ms(9000)).len(), h.next(t + ms(9000))), (1, None), "the next song");
        h.look(&[], t + ms(10000));
        assert_eq!(h.next(t + ms(10000)), Some(t + ms(10000) + END));
        assert!(h.voices(t + ms(10000) + END).is_empty());
        assert_eq!(h.next(t + ms(10000) + END), None, "and then it rests");
    }
    #[test]
    fn it_is_muted_when_nothing_of_it_can_be_heard() {
        let (t, mut h) = (Instant::now(), Heard::default());
        h.look(&[voice("a", true), voice("a", false), voice("b", true)], t);
        assert_eq!(h.voices(t + BEGIN), [voice("a", false), voice("b", true)]);
        h.look(&[voice("a", true), voice("b", false)], t + ms(2000));
        assert_eq!(h.voices(t + ms(2000)), [voice("a", true), voice("b", false)]);
    }
    #[test]
    fn browsers_are_known_by_their_file() {
        assert!(is_browser(r"C:\Program Files\BraveSoftware\brave.exe") && is_browser(r"C:\x\MSEdge.exe"));
        assert!(!is_browser(r"C:\Users\ada\AppData\Roaming\Spotify\Spotify.exe") && !is_browser(""));
    }
}
