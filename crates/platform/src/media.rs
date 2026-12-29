//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Media::MediaPlaybackAutoRepeatMode;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// Whether the order is mixed up, if it can be.
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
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
            && (&self.app, &self.title, &self.artist, &self.album, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.shuffle, self.repeat)
                == (&o.app, &o.title, &o.artist, &o.album, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.shuffle, o.repeat)
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover of this one changed.
    Song(u64),
    Toggle,
    Next,
    Prev,
    Seek(f64),
    /// So many seconds on, or back.
    Skip(f64),
    Shuffle,
    Repeat,
    /// So many songs further.
    Ahead(usize),
    /// Follow this one from now on.
    Pick(u64),
    Players,
    Preview(u64, Button),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

/// One of all that have something to play, current or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub key: u64,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
}

struct Transport {
    key: u64,
    app: String,
    session: Session,
    tokens: [i64; 2],
    song: Song,
}
#[derive(Clone, Default)]
struct Song {
    title: String,
    artist: String,
    album: String,
    cover: Option<Arc<Pixels>>,
}
impl Song {
    /// Read it again. The picture stays the same object as long as it is the same picture, so nothing is redrawn.
    fn renew(&mut self, s: &Session) {
        let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) else { return };
        let text = |t: Result<HSTRING>| t.map(|t| t.to_string()).unwrap_or_default();
        (self.title, self.artist, self.album) = (text(p.Title()), text(p.Artist()), text(p.AlbumTitle()));
        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
        if self.cover.as_deref() != new.as_ref() {
            self.cover = new.map(Arc::new);
        }
    }
}
impl Transport {
    /// `old`: what is known about it from before.
    fn new(key: u64, session: Session, tx: &Sender<Cmd>, old: &[Transport]) -> Result<Self> {
        let app = session.SourceAppUserModelId()?.to_string();
        let (tx, send) = (tx.clone(), tx.clone());
        let song = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Song(key));
            Ok(())
        }))?;
        let token = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Players);
            Ok(())
        }))?;
        let mut known = old.iter().find(|o| o.app == app).map(|o| o.song.clone()).unwrap_or_default();
        known.renew(&session);
        Ok(Self { key, app, session, tokens: [token, song], song: known })
    }

    fn state(&self) -> Result<Player> {
        let info = self.session.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Ok(Player {
            key: self.key,
            app: self.app.clone(),
            title: self.song.title.clone(),
            artist: self.song.artist.clone(),
            cover: self.song.cover.clone(),
            playing,
            can_play_pause: c.IsPlayPauseToggleEnabled()? || if playing { c.IsPauseEnabled()? } else { c.IsPlayEnabled()? },
            can_prev: c.IsPreviousEnabled()?,
            can_next: c.IsNextEnabled()?,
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
impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[0]);
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[1]);
    }
}

const TICKS: f64 = 1e7;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

struct Watch {
    session: Session,
    tokens: [i64; 2],
}
impl Watch {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (b, c) = (send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?, session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?];
        Ok(Watch { session, tokens })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[0]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[1]);
    }
}

fn read(s: &Session, song: &Song) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let t = s.GetTimelineProperties()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
    // The position is as old as its timestamp says.
    let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.title.clone(),
        artist: song.artist.clone(),
        album: song.album.clone(),
        cover: song.cover.clone(),
        playing,
        position: (t.Position()?.Duration as f64 / TICKS + age).max(0.0),
        duration: end.max(0.0),
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
        shuffle: c.IsShuffleEnabled()?.then(|| i.IsShuffleActive().and_then(|b| b.Value()).unwrap_or(false)),
        repeat: c.IsRepeatEnabled()?.then(|| repeat(&i)),
    })
}

fn repeat(i: &GlobalSystemMediaTransportControlsSessionPlaybackInfo) -> Repeat {
    match i.AutoRepeatMode().and_then(|m| m.Value()) {
        Ok(MediaPlaybackAutoRepeatMode::List) => Repeat::All,
        Ok(MediaPlaybackAutoRepeatMode::Track) => Repeat::One,
        _ => Repeat::Off,
    }
}

pub fn start(post: Post<Option<Track>>, post_players: Post<Vec<Player>>) -> Sender<Cmd> {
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
        let mut watch: Option<Watch> = None;
        let mut picked: Option<String> = None;
        let mut last: Option<Track> = None;
        let mut cmd = Cmd::Sessions;
        let mut transports: Vec<Transport> = Vec::new();
        let mut players = Vec::new();
        let mut sequence = 0;
        let mut all: Vec<Session> = vec![];
        loop {
            if cmd == Cmd::Sessions {
                all = m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                // A stale preview click must never control a replacement session.
                transports = all
                    .iter()
                    .filter_map(|s| {
                        sequence += 1;
                        Transport::new(sequence, s.clone(), &own, &transports).ok()
                    })
                    .collect();
            }
            if let Cmd::Preview(key, button) = cmd {
                if let Some(p) = transports.iter().find(|p| p.key == key) {
                    let _ = p.press(button);
                }
            }
            if let Cmd::Song(key) = cmd {
                if let Some(p) = transports.iter_mut().find(|p| p.key == key) {
                    p.song.renew(&p.session);
                }
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Players | Cmd::Song(_)) {
                let next: Vec<_> = transports.iter().filter_map(|p| p.state().ok()).collect();
                if players != next {
                    players = next;
                    post_players(players.clone());
                }
            }
            let name = |s: &Session| s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            if let Cmd::Pick(key) = cmd {
                picked = transports.iter().find(|p| p.key == key).map(|p| p.app.clone()).or(picked);
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Pick(_)) || watch.is_none() {
                let chosen = picked.as_ref().and_then(|p| all.iter().find(|s| name(s) == *p).cloned()).or_else(|| m.GetCurrentSession().ok());
                let same = matches!((&watch, &chosen), (Some(w), Some(c)) if w.session == *c);
                if !same {
                    watch = chosen.and_then(|c| Watch::new(c, &own).ok());
                }
            }
            if let Some(w) = &watch {
                let s = &w.session;
                let _ = match cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Ahead(n) => {
                        for i in 0..n {
                            if i > 0 {
                                // A player that is told everything at once skips once.
                                std::thread::sleep(std::time::Duration::from_millis(150));
                            }
                            if !s.TrySkipNextAsync().and_then(|a| a.join()).unwrap_or(false) {
                                break;
                            }
                        }
                        Ok(())
                    }
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) => s.TryChangePlaybackPositionAsync((t * TICKS) as i64).map(|_| ()),
                    Cmd::Skip(by) => read(s, &Song::default()).and_then(|t| s.TryChangePlaybackPositionAsync(((t.now() + by).clamp(0.0, t.duration) * TICKS) as i64)).map(|_| ()),
                    Cmd::Shuffle => s.GetPlaybackInfo().and_then(|i| s.TryChangeShuffleActiveAsync(!i.IsShuffleActive().and_then(|b| b.Value()).unwrap_or(false))).map(|_| ()),
                    Cmd::Repeat => s
                        .GetPlaybackInfo()
                        .and_then(|i| {
                            s.TryChangeAutoRepeatModeAsync(match repeat(&i) {
                                Repeat::Off => MediaPlaybackAutoRepeatMode::List,
                                Repeat::All => MediaPlaybackAutoRepeatMode::Track,
                                Repeat::One => MediaPlaybackAutoRepeatMode::None,
                            })
                        })
                        .map(|_| ()),
                    _ => Ok(()),
                };
            }
            let now = watch.as_ref().and_then(|w| read(&w.session, transports.iter().find(|p| p.app == name(&w.session)).map_or(&Song::default(), |p| &p.song)).ok()).filter(|t| !t.title.is_empty());
            if now != last {
                last = now.clone();
                post(now);
            }
            cmd = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}
