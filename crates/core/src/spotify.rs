//! What is said to Spotify and what it answers. Everybody signs in with an app of their own, so there is no secret in here.
use crate::search::encode;
use serde_json::Value;

/// Where the browser returns to after signing in. The same address has to be given to Spotify.
pub const PORT: u16 = 8377;
pub const PATH: &str = "/spotify";
pub const DASHBOARD: &str = "https://developer.spotify.com/dashboard";
pub const TOKEN: &str = "https://accounts.spotify.com/api/token";
pub const QUEUE: &str = "https://api.spotify.com/v1/me/player/queue";
/// Only looking at what plays, nothing else.
const SCOPE: &str = "user-read-playback-state user-read-currently-playing";

pub fn redirect(port: u16) -> String {
    format!("http://127.0.0.1:{port}{PATH}")
}
/// The Client ID in what was pasted, if it is one.
pub fn client(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_lowercase())
}
/// Base64 as it is written in addresses.
pub fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = u32::from_be_bytes([0, c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)]);
        (0..=c.len()).for_each(|i| out.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char));
    }
    out
}
fn form(fields: &[(&str, &str)]) -> String {
    fields.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&")
}
/// The page on which somebody allows it. `challenge` is the hash of a secret only this program knows.
pub fn sign_in(client: &str, redirect: &str, challenge: &str, state: &str) -> String {
    let q = form(&[("client_id", client), ("response_type", "code"), ("redirect_uri", redirect), ("scope", SCOPE), ("code_challenge_method", "S256"), ("code_challenge", challenge), ("state", state)]);
    format!("https://accounts.spotify.com/authorize?{q}")
}
pub fn exchange(client: &str, redirect: &str, code: &str, verifier: &str) -> String {
    form(&[("grant_type", "authorization_code"), ("client_id", client), ("redirect_uri", redirect), ("code", code), ("code_verifier", verifier)])
}
pub fn renewal(client: &str, refresh: &str) -> String {
    form(&[("grant_type", "refresh_token"), ("client_id", client), ("refresh_token", refresh)])
}

/// What the browser brings back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Back {
    Code(String),
    /// Whoever was asked said no.
    Refused,
}
/// Read the first line of a request. Anything that does not carry our `state` is not an answer to us.
pub fn came_back(line: &str, state: &str) -> Option<Back> {
    let (path, query) = line.strip_prefix("GET ")?.split(' ').next()?.split_once('?')?;
    if path != PATH {
        return None;
    }
    let find = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|p| p.0 == k)).map(|p| decode(p.1));
    if state.is_empty() || find("state")? != state {
        return None;
    }
    match find("code") {
        Some(c) if !c.is_empty() => Some(Back::Code(c)),
        _ => find("error").map(|_| Back::Refused),
    }
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = || Some((*b.get(i + 1)? as char).to_digit(16)? * 16 + (*b.get(i + 2)? as char).to_digit(16)?);
        match (b[i] == b'%').then(hex).flatten() {
            Some(n) => {
                out.push(n as u8);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Clone, PartialEq, Eq)]
pub struct Tokens {
    pub access: String,
    /// Not every answer brings a new one.
    pub refresh: Option<String>,
    /// For so many seconds.
    pub lasts: u64,
}
pub fn tokens(json: &str) -> Option<Tokens> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
    Some(Tokens { access: text("access_token")?, refresh: text("refresh_token"), lasts: v["expires_in"].as_u64().unwrap_or(3600) })
}
/// The permission has been taken back or has run out. Asking again would not help.
pub fn is_over(json: &str) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|v| v["error"] == "invalid_grant" || v["error"] == "invalid_client")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// Address of a small cover.
    pub cover: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    /// The name of what plays.
    pub now: Option<String>,
    pub next: Vec<Song>,
}
pub fn queue(json: &str) -> Option<Queue> {
    let v: Value = serde_json::from_str(json).ok()?;
    let next = v["queue"].as_array()?.iter().filter_map(song).collect();
    Some(Queue { now: song(&v["currently_playing"]).map(|s| s.title), next })
}
/// A song, or an episode of a podcast.
fn song(v: &Value) -> Option<Song> {
    let title = v["name"].as_str().filter(|t| !t.is_empty())?.to_string();
    let artists: Vec<&str> = v["artists"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()).collect();
    let artist = if artists.is_empty() { v["show"]["name"].as_str().unwrap_or("").into() } else { artists.join(", ") };
    let list = [&v["album"]["images"], &v["images"], &v["show"]["images"]].into_iter().find_map(|l| l.as_array().filter(|l| !l.is_empty()));
    // The smallest that is still sharp in a row.
    let mut covers: Vec<(u64, &str)> = list.into_iter().flatten().filter_map(|i| Some((i["width"].as_u64().unwrap_or(0), i["url"].as_str()?))).collect();
    covers.sort();
    let cover = covers.iter().find(|c| c.0 >= 100).or(covers.last()).map(|c| c.1).filter(|u| u.starts_with("https://")).map(String::from);
    Some(Song { title, artist, cover })
}

/// Which of the songs that follow are shown, and how many steps ahead each is. Each name once: with nothing left to
/// play Spotify fills up the queue with the same song.
pub fn ahead<'a>(titles: impl Iterator<Item = &'a str>, now: &'a str, most: usize) -> Vec<(usize, usize)> {
    let mut seen = vec![now];
    let mut out = vec![];
    for (i, t) in titles.enumerate() {
        if out.len() < most && !seen.contains(&t) {
            seen.push(t);
            out.push((i, i + 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_client_id_is_one() {
        assert_eq!(client(" 0123456789ABCDEF0123456789abcdef\n").as_deref(), Some("0123456789abcdef0123456789abcdef"));
        for s in ["", "0123", "0123456789abcdef0123456789abcdeg", "https://developer.spotify.com/dashboard"] {
            assert_eq!(client(s), None);
        }
    }
    #[test]
    fn base64_for_addresses() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg");
        assert_eq!(base64(b"fo"), "Zm8");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "-__-");
        assert_eq!(base64(&[7; 32]).len(), 43);
    }
    #[test]
    fn the_page_asks_for_no_more_than_looking() {
        let u = sign_in("abc", &redirect(PORT), "hash", "s1");
        assert!(u.starts_with("https://accounts.spotify.com/authorize?client_id=abc&response_type=code&redirect_uri=http%3A%2F%2F127.0.0.1%3A8377%2Fspotify&"));
        assert!(u.contains("&code_challenge_method=S256&code_challenge=hash&state=s1"));
        assert!(!u.contains("modify") && !u.contains("private"));
    }
    #[test]
    fn only_our_own_answer_counts() {
        assert_eq!(came_back("GET /spotify?code=a%2Bb&state=s1 HTTP/1.1", "s1"), Some(Back::Code("a+b".into())));
        assert_eq!(came_back("GET /spotify?error=access_denied&state=s1 HTTP/1.1", "s1"), Some(Back::Refused));
        for l in ["GET /spotify?code=a&state=s2 HTTP/1.1", "GET /spotify?code=a HTTP/1.1", "GET /favicon.ico HTTP/1.1", "GET /x?code=a&state=s1 HTTP/1.1", "POST /spotify?code=a&state=s1 HTTP/1.1", ""]
        {
            assert_eq!(came_back(l, "s1"), None, "{l}");
        }
        assert_eq!(came_back("GET /spotify?code=a&state= HTTP/1.1", ""), None);
        assert_eq!(decode("%zz%4"), "%zz%4");
    }
    #[test]
    fn tokens_and_the_end_of_them() {
        let t = tokens(r#"{"access_token":"a","token_type":"Bearer","expires_in":3600}"#).unwrap();
        assert_eq!((t.access.as_str(), t.refresh, t.lasts), ("a", None, 3600));
        assert!(tokens(r#"{"error":"invalid_grant"}"#).is_none());
        assert!(is_over(r#"{"error":"invalid_grant","error_description":"Refresh token revoked"}"#));
        assert!(!is_over("Bad gateway") && !is_over(r#"{"error":"server_error"}"#));
    }
    #[test]
    fn songs_and_episodes() {
        let q = queue(
            r#"{"currently_playing":{"name":"One","artists":[{"name":"A"}]},"queue":[
            {"name":"Two","artists":[{"name":"A"},{"name":"B"}],"album":{"images":[{"url":"https://i/640","width":640},{"url":"https://i/300","width":300},{"url":"https://i/64","width":64}]}},
            {"name":"Talk","show":{"name":"Radio"},"images":[{"url":"http://i/64","width":64}]},{"artists":[]}]}"#,
        )
        .unwrap();
        assert_eq!(q.now.as_deref(), Some("One"));
        assert_eq!(q.next, [Song { title: "Two".into(), artist: "A, B".into(), cover: Some("https://i/300".into()) }, Song { title: "Talk".into(), artist: "Radio".into(), cover: None }]);
        assert_eq!(queue(r#"{"currently_playing":null,"queue":[]}"#), Some(Queue::default()));
        assert_eq!(queue(r#"{"error":{"status":403}}"#), None);
    }
    #[test]
    fn each_name_once_with_the_right_number_of_steps() {
        assert_eq!(ahead(["b", "a", "b", "c", "d"].into_iter(), "a", 2), [(0, 1), (3, 4)]);
        assert_eq!(ahead(["a", "a"].into_iter(), "a", 4), []);
    }
}
