//! The queue of Spotify, which it hands out only to an app of one's own that one has signed in to.
//! It is asked when somebody looks, never on a clock.
use crate::image::Pixels;
use crate::{util, web, Post};
use smooth_core::spotify::{self as talk, Back, Song, Tokens};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    /// For whoever is in the browser.
    Waiting,
    On,
    /// Whoever was asked said no.
    Refused,
    /// It took too long, or there was no answer.
    Failed,
    /// The account may not use it: no Premium, or not one of the people of that app.
    Barred,
}
pub enum Cmd {
    /// What follows after the song of this name.
    Queue(String),
    /// Sign in with this app. The words are for the page the browser shows in the end.
    Connect(String, String),
    /// The browser has come back, to the attempt with this number.
    Back(u64, String, Result<Tokens, State>),
    Disconnect,
}
#[derive(Clone, PartialEq)]
pub struct Next {
    pub song: Song,
    pub cover: Option<Arc<Pixels>>,
}
pub enum News {
    State(State),
    Queue(Vec<Next>),
}

const PATIENCE: Duration = Duration::from_secs(300);
const TRIES: u32 = 3;
/// So many have a chance to be seen.
const COVERS: usize = 6;

fn kept() -> PathBuf {
    util::data_dir().join("spotify.key")
}
/// Whether somebody has signed in before.
pub fn known() -> State {
    if kept().is_file() {
        State::On
    } else {
        State::Off
    }
}
/// The app and the permission, readable only for this user of this PC.
fn load() -> Option<(String, String)> {
    let plain = util::unlock(&std::fs::read(kept()).ok()?)?;
    let (a, b) = std::str::from_utf8(&plain).ok()?.split_once('\n')?;
    Some((a.into(), b.into()))
}
fn save(client: &str, refresh: &str) {
    if let Some(b) = util::lock(format!("{client}\n{refresh}").as_bytes()) {
        let _ = smooth_core::store::write_atomic(&kept(), &b);
    }
}

struct Account {
    client: String,
    refresh: String,
    access: Option<(String, Instant)>,
}
enum Trouble {
    /// Later it may work.
    Later(Duration),
    Barred,
    Over,
}
impl Account {
    fn new(client: String, t: Tokens) -> Option<Account> {
        let mut a = Account { client, refresh: t.refresh.clone()?, access: None };
        a.take(t);
        Some(a)
    }
    fn take(&mut self, t: Tokens) {
        self.access = Some((t.access, Instant::now() + Duration::from_secs(t.lasts.saturating_sub(60))));
        if let Some(r) = t.refresh {
            self.refresh = r;
        }
        save(&self.client, &self.refresh);
    }
    fn renew(&mut self) -> Result<(), Trouble> {
        let later = Trouble::Later(Duration::from_secs(30));
        let r = web::post_form(talk::TOKEN, &talk::renewal(&self.client, &self.refresh)).map_err(|_| Trouble::Later(Duration::from_secs(30)))?;
        let text = String::from_utf8_lossy(&r.body);
        match talk::tokens(&text).filter(|_| r.code == 200) {
            Some(t) => {
                self.take(t);
                Ok(())
            }
            None if talk::is_over(&text) => Err(Trouble::Over),
            None => Err(later),
        }
    }
    fn queue(&mut self) -> Result<talk::Queue, Trouble> {
        for again in [false, true] {
            if again || self.access.as_ref().is_none_or(|a| a.1 <= Instant::now()) {
                self.renew()?;
            }
            let Some((key, _)) = &self.access else { break };
            let r = web::get_with(talk::QUEUE, &format!("Authorization: Bearer {key}\r\n")).map_err(|_| Trouble::Later(Duration::from_secs(30)))?;
            match r.code {
                200 => return Ok(talk::queue(&String::from_utf8_lossy(&r.body)).unwrap_or_default()),
                204 => return Ok(talk::Queue::default()),
                // The permission may have ended early.
                401 => {}
                403 => return Err(Trouble::Barred),
                429 => return Err(Trouble::Later(Duration::from_secs(r.retry.unwrap_or(30).clamp(5, 3600) as u64))),
                _ => return Err(Trouble::Later(Duration::from_secs(30))),
            }
        }
        Err(Trouble::Over)
    }
}

pub fn start(post: Post<News>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    util::thread("spotify", move || {
        let mut account = None;
        let mut looked = false;
        let attempt = Arc::new(AtomicU64::new(0));
        let mut covers: HashMap<String, Arc<Pixels>> = HashMap::new();
        // What is still to be asked: when, for which song, and how many times it has been.
        let mut wanted: Option<(Instant, String, u32)> = None;
        let mut quiet = Instant::now();
        loop {
            let cmd = match &wanted {
                Some((at, ..)) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match cmd {
                Ok(Cmd::Queue(title)) => {
                    wanted = Some((Instant::now().max(quiet), title, 0));
                    continue;
                }
                Ok(Cmd::Connect(client, words)) => {
                    let n = attempt.fetch_add(1, SeqCst) + 1;
                    post(News::State(State::Waiting));
                    let (tx, attempt) = (own.clone(), attempt.clone());
                    util::thread("spotify sign-in", move || {
                        if let Some(r) = sign_in(&client, &words, || attempt.load(SeqCst) == n) {
                            let _ = tx.send(Cmd::Back(n, client, r));
                        }
                    });
                    continue;
                }
                Ok(Cmd::Back(n, client, r)) => {
                    if n == attempt.load(SeqCst) {
                        let state = match r.map(|t| Account::new(client, t)) {
                            Ok(Some(a)) => {
                                (account, looked, quiet) = (Some(a), true, Instant::now());
                                State::On
                            }
                            Ok(None) => State::Failed,
                            Err(s) => s,
                        };
                        post(News::State(state));
                    }
                    continue;
                }
                Ok(Cmd::Disconnect) => {
                    attempt.fetch_add(1, SeqCst);
                    let _ = std::fs::remove_file(kept());
                    (account, wanted) = (None, None);
                    covers.clear();
                    post(News::Queue(vec![]));
                    post(News::State(State::Off));
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let Some((_, title, tries)) = wanted.take() else { continue };
            if !looked {
                looked = true;
                account = load().map(|(client, refresh)| Account { client, refresh, access: None });
            }
            let Some(a) = &mut account else {
                post(News::State(State::Off));
                continue;
            };
            let q = match a.queue() {
                Ok(q) => q,
                Err(Trouble::Later(t)) => {
                    quiet = Instant::now() + t;
                    continue;
                }
                Err(Trouble::Barred) => {
                    quiet = Instant::now() + Duration::from_secs(60);
                    post(News::State(State::Barred));
                    continue;
                }
                Err(Trouble::Over) => {
                    let _ = std::fs::remove_file(kept());
                    account = None;
                    post(News::Queue(vec![]));
                    post(News::State(State::Off));
                    continue;
                }
            };
            // Right after a change it still tells the old song.
            if q.now.as_ref().is_some_and(|n| *n != title) && tries < TRIES {
                wanted = Some((Instant::now() + Duration::from_millis(1200), title, tries + 1));
                continue;
            }
            let list = |covers: &HashMap<String, Arc<Pixels>>| -> Vec<Next> { q.next.iter().map(|s| Next { song: s.clone(), cover: s.cover.as_ref().and_then(|u| covers.get(u).cloned()) }).collect() };
            post(News::State(State::On));
            post(News::Queue(list(&covers)));
            covers.retain(|u, _| q.next.iter().any(|s| s.cover.as_ref() == Some(u)));
            let mut new = false;
            for u in q.next.iter().take(COVERS).filter_map(|s| s.cover.as_ref()) {
                if !covers.contains_key(u) {
                    if let Some(p) = web::fetch(u, 2 << 20, |_| {}).ok().and_then(|b| crate::image::decode(&b, 160).ok()) {
                        covers.insert(u.clone(), Arc::new(p));
                        new = true;
                    }
                }
            }
            if new {
                post(News::Queue(list(&covers)));
            }
        }
    });
    tx
}

/// Show Spotify's page in the browser and wait until it returns. The password is typed there; what comes back is worth
/// nothing without the secret made here. `None`: another attempt has taken over.
fn sign_in(client: &str, words: &str, wanted: impl Fn() -> bool) -> Option<Result<Tokens, State>> {
    let (Some(secret), Some(state)) = (util::random::<32>(), util::random::<16>()) else { return Some(Err(State::Failed)) };
    let (secret, state) = (talk::base64(&secret), talk::base64(&state));
    let Some(hash) = util::digest(secret.as_bytes()) else { return Some(Err(State::Failed)) };
    // Spotify accepts any port of this address, should somebody else have ours.
    let Ok(door) = TcpListener::bind((Ipv4Addr::LOCALHOST, talk::PORT)).or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0))) else {
        return Some(Err(State::Failed));
    };
    let Ok(port) = door.local_addr().map(|a| a.port()) else { return Some(Err(State::Failed)) };
    let redirect = talk::redirect(port);
    if door.set_nonblocking(true).is_err() || !util::open(&talk::sign_in(client, &redirect, &talk::base64(&hash), &state)) {
        return Some(Err(State::Failed));
    }
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until {
        if !wanted() {
            return None;
        }
        let Ok((mut guest, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let back = first_line(&mut guest).and_then(|l| talk::came_back(&l, &state));
        answer(&mut guest, back.as_ref().map(|_| words));
        match back {
            Some(Back::Code(code)) => {
                let r = web::post_form(talk::TOKEN, &talk::exchange(client, &redirect, &code, &secret)).ok().filter(|r| r.code == 200);
                return Some(r.and_then(|r| talk::tokens(&String::from_utf8_lossy(&r.body))).ok_or(State::Failed));
            }
            Some(Back::Refused) => return Some(Err(State::Refused)),
            None => {}
        }
    }
    Some(Err(State::Failed))
}
fn first_line(s: &mut TcpStream) -> Option<String> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let (mut all, mut b) = (vec![], [0u8; 2048]);
    while all.len() < 16384 && !all.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut b) {
            Ok(n) if n > 0 => all.extend_from_slice(&b[..n]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&all).lines().next().map(String::from)
}
fn answer(s: &mut TcpStream, words: Option<&str>) {
    let (code, body) = match words {
        Some(w) => ("200 OK", format!("<!doctype html><meta charset=utf-8><title>Spotify</title><body style=\"font:18px 'Segoe UI',sans-serif;background:#111114;color:#eee;display:grid;place-items:center;height:90vh\"><p>{w}</p>")),
        None => ("404 Not Found", String::new()),
    };
    let _ = write!(
        s,
        "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks the real server with an app that does not exist: `cargo test -p smooth-platform -- --ignored turned_away`
    #[test]
    #[ignore]
    fn a_made_up_app_is_turned_away() {
        let r = web::post_form(talk::TOKEN, &talk::renewal("0123456789abcdef0123456789abcdef", "none")).unwrap();
        assert_eq!(r.code, 400);
        assert!(talk::is_over(&String::from_utf8_lossy(&r.body)));
        assert_eq!(web::get_with(talk::QUEUE, "Authorization: Bearer none\r\n").unwrap().code, 401);
    }
    #[test]
    fn the_door_reads_one_line_and_answers() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut s = TcpStream::connect(at).unwrap();
            s.write_all(b"GET /spotify?code=c&state=s HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut b = String::new();
            s.read_to_string(&mut b).unwrap();
            b
        });
        let (mut s, _) = door.accept().unwrap();
        assert_eq!(talk::came_back(&first_line(&mut s).unwrap(), "s"), Some(Back::Code("c".into())));
        answer(&mut s, Some("Done"));
        drop(s);
        let b = t.join().unwrap();
        assert!(b.starts_with("HTTP/1.1 200 OK") && b.contains("<p>Done</p>"));
    }
}
