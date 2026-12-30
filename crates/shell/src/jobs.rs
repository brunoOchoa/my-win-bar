//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use mybar_core::agents::Agent;
use mybar_core::color::Color;
use mybar_core::date::{self, Date};
use mybar_core::feeds::{self, Town, Weather};
use mybar_core::i18n::tr;
use mybar_core::ics::{self, Event};
use mybar_core::removal::Remove;
use mybar_core::stash::{is_shot, Picture, StashKind};
use mybar_core::usage::{self, Plan};
use mybar_platform as os;
use mybar_platform::image::Pixels;
use mybar_platform::util::{data_dir, hwnd, thread, to_local};
use mybar_platform::Post;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    /// Teams could not be told.
    NoPresence,
    /// By the name it was asked for.
    Poster(String, Option<os::image::Pixels>),
    /// Whether the program took an answer to a message.
    Answered(u64, bool),
    /// So many bytes of memory have become free.
    Freed(u64),
    Sessions(Vec<mybar_core::claude::Session>, Vec<String>),
    /// What they have done, those of whom something new is known.
    Trails(Vec<(String, mybar_core::trail::Trail)>),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Spotify(os::spotify::News),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Teams(os::teams::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<mybar_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => mybar_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

#[derive(Clone, Copy)]
pub struct StatsAsk {
    pub disks: bool,
    pub disk_activity: bool,
    pub top: Option<bool>,
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<StatsAsk> {
    let (tx, rx) = channel::<StatsAsk>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let now = s.sample(ask.disks, ask.disk_activity);
            let list = match ask.top {
                Some(m) => Some(s.top(6, m)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

pub fn free_up(link: &Link) {
    let link = link.clone();
    thread("memory", move || link.send(Msg::Freed(os::stats::free_up())));
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(a) = v.iter_mut().find(|a| mybar_core::tasks::same_steam_game(&a.id, &a.name, &g.id, &g.name)) {
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| mybar_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn poster(link: &Link, name: String, series: bool) {
    let link = link.clone();
    thread("poster", move || {
        let find = || {
            let kind = if series { "series" } else { "movie" };
            let list = os::web::get(&format!("https://v3-cinemeta.strem.io/catalog/{kind}/top/search={}.json", mybar_core::search::encode(&name))).ok()?;
            let b = os::web::fetch(&feeds::poster(&list, &name)?, 4 << 20, |_| {}).ok()?;
            os::image::decode(&b, 600).ok().map(square)
        };
        let p = find();
        link.send(Msg::Poster(name, p));
    });
}
/// Hand an answer to the program the message came from.
pub fn answer(link: &Link, id: u64, aumid: String, r: mybar_core::toast::Reply, text: String) {
    let link = link.clone();
    thread("answer", move || link.send(Msg::Answered(id, os::notify::answer(&aumid, &r, &text).is_ok())));
}
/// Covers are square. Of a poster that is the upper part, below a little sky: there the faces are.
fn square(p: os::image::Pixels) -> os::image::Pixels {
    if p.h <= p.w {
        return p;
    }
    let (row, top) = (p.w as usize * 4, (p.h - p.w) as usize / 4);
    os::image::Pixels { w: p.w, h: p.w, bgra: p.bgra[top * row..(top + p.w as usize) * row].to_vec() }
}
pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = mybar_core::i18n::language_code().split('-').next().unwrap_or("en");
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", mybar_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = mybar_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
/// Where its hooks leave what the sessions have to say, for a moment.
pub fn claude_news() -> PathBuf {
    data_dir().join("claude-news")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What each session of Claude Code said last, and when.
/// What was chosen from the options of a question, for the hook that waits for it.
pub fn claude_picked(key: &str) -> PathBuf {
    claude_news().join(format!("{key}.answer"))
}
#[derive(Clone, Default)]
pub struct Heard {
    pub said: HashMap<String, (mybar_core::claude::News, i64)>,
    /// How many tokens each model can keep in mind.
    pub windows: HashMap<String, u64>,
    /// What the user took off the list, and when.
    pub gone: HashMap<String, i64>,
}
pub fn claude_models() -> PathBuf {
    data_dir().join("claude-models.json")
}
/// Where a conversation is, when it was last written to, and what the end of it says about the context.
type Read = (PathBuf, i64, Option<(String, u64)>);
/// Read again only what has changed.
fn conversation(id: &str, told: &str) -> Option<Read> {
    static SEEN: std::sync::Mutex<Option<HashMap<String, Read>>> = std::sync::Mutex::new(None);
    let mut seen = SEEN.lock().ok()?;
    let seen = seen.get_or_insert_default();
    let known = seen.get(id).filter(|r| r.0.is_file());
    let path = known.map(|r| r.0.clone()).or_else(|| Some(PathBuf::from(told)).filter(|p| p.is_file())).or_else(|| crate::install::claude_conversation(id))?;
    let written = age(&path)?;
    if let Some(r) = known.filter(|r| r.1 == written) {
        return Some(r.clone());
    }
    // An answer with a picture before it may be far from the end.
    let context = [1 << 18, 1 << 23].iter().find_map(|n| mybar_core::claude::context(&tail(&path, *n)?));
    let r = (path, written, context);
    seen.insert(id.into(), r.clone());
    Some(r)
}
pub fn tail(p: &std::path::Path, most: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(p).ok()?;
    let from = f.metadata().ok()?.len().saturating_sub(most);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut b = vec![];
    f.take(most).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}
/// The sessions of Claude Code that are open now.
pub fn sessions(heard: &Heard) -> Vec<mybar_core::claude::Session> {
    let mut all = crate::install::claude_sessions();
    if all.is_empty() {
        return all;
    }
    let running = os::util::processes();
    // A number may have been given to another program since.
    let runs = |pid| running.get(&pid).is_some_and(|p| ["claude", "node", "bun"].iter().any(|n| p.1.to_ascii_lowercase().starts_with(n)));
    all.retain(|s| runs(s.pid));
    let settings = crate::install::claude_config();
    for s in &mut all {
        s.pids.extend(os::util::ancestors(&running, s.pid));
        let said = heard.said.get(&s.id);
        let file = conversation(&s.id, said.map_or("", |n| &n.0.transcript));
        if let Some((n, at)) = said {
            s.told(n, *at, file.as_ref().map_or(0, |f| f.1));
        }
        s.context = file.and_then(|f| f.2).map(|(model, n)| {
            s.model = model.clone();
            let window = heard.windows.get(&model).copied().filter(|w| *w >= n);
            (n, window.map_or(0, |w| mybar_core::claude::room(&model, w, n, &settings)))
        });
    }
    let now = os::util::now();
    all.retain(|s| s.counts(now, heard.gone.get(&s.id).copied()));
    mybar_core::claude::order(&mut all);
    all
}
/// The keys of the questions that have been answered elsewhere.
fn answered(heard: &Heard) -> Vec<String> {
    let over = |n: &mybar_core::claude::News, at: i64| {
        let (ask, path) = (n.ask.as_ref()?, std::path::Path::new(&n.transcript));
        let known = age(path)? >= at - 1 && mybar_core::claude::settled(&tail(path, 1 << 20)?, ask, at);
        known.then(|| ask.key.clone())
    };
    heard.said.values().filter_map(|(n, at)| over(n, *at)).collect()
}
pub fn look_for_sessions(link: &Link, heard: &Heard) {
    let (link, heard) = (link.clone(), heard.clone());
    thread("sessions", move || {
        let over = answered(&heard);
        link.send(Msg::Sessions(sessions(&heard), over));
    });
}
/// Read on where the last look at these conversations ended.
pub fn look_at_trails(link: &Link, of: Vec<(String, String)>) {
    use mybar_core::trail::Trail;
    /// A conversation, how far it has been read, and what is known of it.
    type Known = HashMap<String, (PathBuf, u64, Trail)>;
    static KNOWN: std::sync::Mutex<Option<Known>> = std::sync::Mutex::new(None);
    let link = link.clone();
    thread("trails", move || {
        let Ok(mut known) = KNOWN.lock() else { return };
        let known = known.get_or_insert_default();
        known.retain(|id, _| of.iter().any(|o| o.0 == *id));
        let mut new = vec![];
        for (id, told) in of {
            if !known.contains_key(&id) {
                let path = Some(PathBuf::from(told)).filter(|p| p.is_file()).or_else(|| crate::install::claude_conversation(&id));
                let Some(path) = path else { continue };
                known.insert(id.clone(), (path, u64::MAX, Trail::default()));
            }
            let Some((path, at, trail)) = known.get_mut(&id) else { continue };
            if read_on(path, at).is_some_and(|text| {
                !text.is_empty() && {
                    trail.read(&text);
                    true
                }
            }) {
                new.push((id, trail.clone()));
            }
        }
        if !new.is_empty() {
            link.send(Msg::Trails(new));
        }
    });
}
/// The whole lines of a file from `at` on, which moves along; at first only the end of it.
fn read_on(path: &std::path::Path, at: &mut u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    /// A turn may be longer. Then it seems to have begun later.
    const FIRST: u64 = 4 << 20;
    let long = path.metadata().ok()?.len();
    if long == *at {
        return None;
    }
    // Somebody may have written it anew.
    let from = if long < *at { long.saturating_sub(FIRST) } else { *at };
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut b = vec![];
    f.take(long - from).read_to_end(&mut b).ok()?;
    // The last line may still be on its way.
    b.truncate(b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1));
    *at = from + b.len() as u64;
    Some(String::from_utf8_lossy(&b).into_owned())
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| mybar_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
/// `watched`: somebody looks at them.
pub fn limits(link: &Link, cfg: &mybar_core::config::Ai, watched: bool) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        read_limits(&link, &cfg);
        if cfg.claude && claude_asks(watched) {
            read_limits(&link, &cfg);
        }
    });
}
fn claude_kept() -> Option<Plan> {
    usage::claude_kept(&std::fs::read_to_string(crate::install::claude_memory()).ok()?)
}
/// Have Claude Code find out how much of the plan is used, if what it knows is old and somebody works with it. That is a command
/// of its own: no message is sent, so it uses up nothing. But it is a program of 300 MB, which the virus scanner reads every time,
/// so it is asked rarely, and not at all while the Claude app writes the numbers down itself.
fn claude_asks(watched: bool) -> bool {
    /// When to try again; none if it is not to be tried any more.
    static NEXT: Mutex<Option<Option<Instant>>> = Mutex::new(None);
    let Ok(mut next) = NEXT.try_lock() else { return false };
    let now = Instant::now();
    if next.is_some_and(|n| n.is_none_or(|t| t > now)) {
        return false;
    }
    let old = |p: Option<Plan>| p.map_or(i64::MAX, |p| os::util::now() - p.seen);
    let age = || old(claude_kept());
    let known = age().min(old(claude_app_file().and_then(claude_app)));
    if known < if watched { 290 } else { 1790 } {
        return false;
    }
    let busy = || sessions(&Heard::default()).iter().any(|s| s.phase == mybar_core::agents::Phase::Working || os::util::now() - s.since < 600);
    if !watched && !busy() {
        return false;
    }
    let done = crate::install::claude_usage();
    *next = Some(match done {
        Some(true) if age() < 120 => Some(now + Duration::from_secs(290)),
        // An old one took it for a message.
        Some(false) => None,
        // Not every account has such limits.
        _ => Some(now + Duration::from_secs(1800)),
    });
    done == Some(true)
}
fn read_limits(link: &Link, cfg: &mybar_core::config::Ai) {
    {
        let f = claude_file();
        let app = claude_app_file();
        let claude = app.is_some();
        let mut all = vec![];
        if cfg.claude {
            all.extend(std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)));
            all.extend(app.and_then(claude_app));
            all.extend(claude_kept());
        }
        let home = cfg.codex.then(codex_home).flatten();
        let codex_since = home.as_ref().and_then(|p| age(&p.join("auth.json")));
        if let Some(home) = &home {
            all.extend(codex(home.join("sessions"), codex_since));
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { codex_since, t3: files.map(|_| t3.len()), claude, own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        // A slow custom source may have kept this worker alive across an account switch.
        if home.as_ref().and_then(|p| age(&p.join("auth.json"))) == codex_since {
            link.send(Msg::Limits(all, found));
        }
    }
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
type Dated = (std::time::SystemTime, PathBuf);
/// In the folder of the Claude app: there is one for each edition of it.
fn claude_app_file() -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let editions = std::fs::read_dir(dir("LOCALAPPDATA")?.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path());
    let files = editions.chain(dir("APPDATA").map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = std::fs::read_to_string(&f.1).ok()?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(5);
    usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        Some(b)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = mybar_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}
