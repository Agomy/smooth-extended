//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    /// Tells the players apart, for as long as they are there.
    pub key: u64,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// Windows would control this one.
    pub current: bool,
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (self.key, &self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.current)
                == (o.key, &o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.current)
            && (self.now() - o.now()).abs() < 1.5
    }
}

/// Every command but the first says by its key which player it is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about a player changed.
    Changed(u64),
    /// Title or cover changed.
    Song(u64),
    /// The answer about that came too late to be waited for.
    Late(u64),
    Toggle(u64),
    Next(u64),
    Prev(u64),
    Seek(u64, f64),
    Preview(u64, Button),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

/// Window previews need only the transport state, even of players without a title.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub key: u64,
    pub app: String,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
}

const TICKS: f64 = 1e7;

/// A player that hangs must not hold up the others for longer than this.
const PATIENCE: Duration = Duration::from_secs(2);

type Done<T> = Box<dyn FnOnce(Result<T>) + Send>;

/// What Windows answers on a thread of its own. That and ours are both of the kind that may use each other's objects.
struct Answer<T>(Option<T>);
unsafe impl<T> Send for Answer<T> {}

/// How long a player still has for its answers, and what to do if one comes after that.
struct Wait {
    until: Instant,
    late: Arc<dyn Fn() + Send + Sync>,
}
impl Wait {
    fn on<T: 'static>(&self, ask: impl FnOnce(Done<T>) -> Result<()>) -> Option<T> {
        let (tx, rx) = channel();
        let late = self.late.clone();
        ask(Box::new(move |found| {
            if tx.send(Answer(found.ok())).is_err() {
                late();
            }
        }))
        .ok()?;
        rx.recv_timeout(self.until.saturating_duration_since(Instant::now())).ok()?.0
    }
}

fn cover(r: &IRandomAccessStreamReference, wait: &Wait) -> Option<Pixels> {
    let s = wait.on(|done| r.OpenReadAsync()?.when(done))?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    wait.on(|done| rd.LoadAsync(n as u32)?.when(done))?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

/// One player and what is known about it.
struct Source {
    key: u64,
    app: String,
    session: Session,
    tokens: [i64; 3],
    title: String,
    artist: String,
    cover: Option<Arc<Pixels>>,
    track: Option<Track>,
    player: Option<Player>,
}
impl Source {
    fn new(key: u64, session: Session, tx: &Sender<Cmd>) -> Result<Source> {
        let app = session.SourceAppUserModelId()?.to_string();
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song(key)), send(Cmd::Changed(key)), send(Cmd::Changed(key)));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Source { key, app, session, tokens, title: String::new(), artist: String::new(), cover: None, track: None, player: None })
    }

    /// `again`: whether to ask once more when an answer comes too late. Only once, or a player that is always slow would hold up
    /// the others all the time.
    fn song(&mut self, tx: &Sender<Cmd>, again: bool) {
        let (tx, key) = (tx.clone(), self.key);
        let late = Arc::new(move || {
            if again {
                let _ = tx.send(Cmd::Late(key));
            }
        });
        let wait = Wait { until: Instant::now() + PATIENCE, late };
        let Some(p) = wait.on(|done| self.session.TryGetMediaPropertiesAsync()?.when(done)) else { return };
        self.title = p.Title().map(|t| t.to_string()).unwrap_or_default();
        self.artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
        let new = p.Thumbnail().ok().and_then(|t| cover(&t, &wait));
        // Keep the same picture object when nothing changed, so nothing is redrawn.
        if self.cover.as_deref() != new.as_ref() {
            self.cover = new.map(Arc::new);
        }
    }

    fn look(&mut self) {
        self.player = self.state().ok();
        self.track = self.read().ok().filter(|t| !t.title.is_empty());
    }

    fn state(&self) -> Result<Player> {
        let info = self.session.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Ok(Player {
            key: self.key,
            app: self.app.clone(),
            playing,
            can_play_pause: c.IsPlayPauseToggleEnabled()? || if playing { c.IsPauseEnabled()? } else { c.IsPlayEnabled()? },
            can_prev: c.IsPreviousEnabled()?,
            can_next: c.IsNextEnabled()?,
        })
    }

    fn read(&self) -> Result<Track> {
        let i = self.session.GetPlaybackInfo()?;
        let c = i.Controls()?;
        let t = self.session.GetTimelineProperties()?;
        let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
        // The position is as old as its timestamp says.
        let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
        Ok(Track {
            key: self.key,
            app: self.app.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            cover: self.cover.clone(),
            playing,
            position: (t.Position()?.Duration as f64 / TICKS + age).max(0.0),
            duration: end.max(0.0),
            at: Instant::now(),
            can_next: c.IsNextEnabled()?,
            can_prev: c.IsPreviousEnabled()?,
            can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
            current: false,
        })
    }

    fn press(&self, button: Button) -> Result<()> {
        let s = &self.session;
        let info = s.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        match button {
            Button::Previous if c.IsPreviousEnabled()? => {
                s.TrySkipPreviousAsync()?;
            }
            Button::Next if c.IsNextEnabled()? => {
                s.TrySkipNextAsync()?;
            }
            Button::Pause if playing && c.IsPauseEnabled()? => {
                s.TryPauseAsync()?;
            }
            Button::Play if !playing && c.IsPlayEnabled()? => {
                s.TryPlayAsync()?;
            }
            Button::Play | Button::Pause if playing == (button == Button::Pause) && c.IsPlayPauseToggleEnabled()? => {
                s.TryTogglePlayPauseAsync()?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

/// Tells about every player that has a title, in the order they came.
pub fn start(post: Post<Vec<Track>>, post_players: Post<Vec<Player>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut all: Vec<Source> = vec![];
        let mut current = None;
        let mut sequence = 0;
        let (mut tracks, mut players) = (vec![], vec![]);
        let mut cmds = vec![Cmd::Sessions];
        loop {
            for cmd in cmds {
                if cmd == Cmd::Sessions {
                    let there: Vec<Session> = m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                    // Another session of the same app gets another key: a stale click must never control it.
                    all.retain(|s| there.contains(&s.session));
                    for s in there {
                        if !all.iter().any(|o| o.session == s) {
                            sequence += 1;
                            if let Ok(mut new) = Source::new(sequence, s, &own) {
                                new.song(&own, true);
                                new.look();
                                all.push(new);
                            }
                        }
                    }
                    // Windows hands this one out as another object, so only its app can be compared.
                    let app = m.GetCurrentSession().and_then(|s| s.SourceAppUserModelId()).map(|a| a.to_string()).ok();
                    let of_app = || all.iter().filter(|s| Some(&s.app) == app.as_ref());
                    current = of_app().find(|s| s.player.as_ref().is_some_and(|p| p.playing)).or_else(|| of_app().next()).map(|s| s.key);
                    continue;
                }
                let (Cmd::Changed(key) | Cmd::Song(key) | Cmd::Late(key) | Cmd::Toggle(key) | Cmd::Next(key) | Cmd::Prev(key) | Cmd::Seek(key, _) | Cmd::Preview(key, _)) = cmd else { continue };
                let Some(source) = all.iter_mut().find(|s| s.key == key) else { continue };
                let s = &source.session;
                let _ = match cmd {
                    Cmd::Toggle(_) => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next(_) => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev(_) => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(_, t) => s.TryChangePlaybackPositionAsync((t * TICKS) as i64).map(|_| ()),
                    Cmd::Preview(_, button) => source.press(button),
                    _ => Ok(()),
                };
                if matches!(cmd, Cmd::Song(_) | Cmd::Late(_)) {
                    source.song(&own, cmd == Cmd::Song(key));
                }
                source.look();
            }
            let next: Vec<_> = all.iter().filter_map(|s| s.player.clone()).collect();
            if players != next {
                players = next;
                post_players(players.clone());
            }
            let next: Vec<_> = all.iter().filter_map(|s| s.track.clone().map(|t| Track { current: current == Some(s.key), ..t })).collect();
            if tracks != next {
                tracks = next;
                post(tracks.clone());
            }
            let Ok(first) = rx.recv() else { break };
            // Players announce every change several times over.
            cmds = vec![first];
            for c in rx.try_iter() {
                if !(matches!(c, Cmd::Sessions | Cmd::Changed(_) | Cmd::Song(_)) && cmds.contains(&c)) {
                    cmds.push(c);
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_player_is_not_waited_for_but_heard_later() {
        let (tx, rx) = channel();
        let wait = Wait { until: Instant::now() + Duration::from_millis(200), late: Arc::new(move || tx.send(()).unwrap()) };
        let after = |ms: u64| {
            move |done: Done<u32>| {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(ms));
                    done(Ok(7));
                });
                Ok(())
            }
        };
        assert_eq!(wait.on(after(0)), Some(7));
        assert!(rx.try_recv().is_err(), "that one was in time");
        let since = Instant::now();
        assert_eq!(wait.on(after(1000)), None);
        assert!(since.elapsed() < Duration::from_millis(900));
        // One patience for all questions to a player, not one for each.
        assert_eq!(wait.on(after(1000)), None);
        assert!(since.elapsed() < Duration::from_millis(900));
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
    }
}
