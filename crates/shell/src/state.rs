//! Everything the interface can show, and everything it can ask for.
use mybar_compose::Bitmap;
use mybar_core::agents::{Agent, Phase};
use mybar_core::color::{Color, Palette};
use mybar_core::config::{Agents, AppsOn, Config, Island};
use mybar_core::date::{minutes, Date};
use mybar_core::edit::TextBox;
use mybar_core::feeds::{Town, Weather};
use mybar_core::ics::Event;
use mybar_core::release::{Release, Version};
use mybar_core::search::Scope;
use mybar_core::stash::{Sort, Stash};
use mybar_core::store::{OwnEvent, ScreenTime, Todo};
use mybar_core::tasks::Task;
use mybar_core::usage::Plan;
use mybar_platform as os;
use mybar_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    /// What is playing.
    Media,
    /// What somebody wrote, and a field to answer.
    Chat,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    /// A message on the stack, and whether it can be read or lies below another.
    Note(u32, bool),
    Settings(Page),
    Welcome(u8),
}

/// A song that is still to come.
pub struct Upcoming {
    pub next: os::spotify::Next,
    pub picture: Option<Rc<Bitmap>>,
}
/// A cover, and what it is of.
pub struct Art {
    pub title: String,
    pub source: Arc<Pixels>,
    pub picture: Rc<Bitmap>,
    /// How much black it needs over it to be a ground for words.
    pub veil: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Windows,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Messages,
    Keys,
    Ai,
    Feeds,
    Music,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 13] =
        [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Messages, Page::Keys, Page::Ai, Page::Feeds, Page::Music, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Spotify,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// An answer to a message.
    Reply,
    /// One more of those to choose from.
    Phrase,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    /// Bring it to the front, or start it. Unlike a click on its button this never puts it away.
    Front(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    /// Share a screen among its windows in this way.
    Tile(isize, mybar_core::tile::Tiling),
    /// The screen somebody works on; all of them; as it was before.
    TileNext,
    TileAll,
    TileBack,
    /// Show another screen on the map.
    Room(isize),
    /// What Teams says about its user.
    Presence(mybar_core::presence::Presence),
    /// Give a minimised window its place back.
    Bring(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    Scope(Scope),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// The same for a card on the stack, by its own number.
    CardOpen(u32),
    CardDismiss(u32),
    /// Answer the message of a card: with these words at once, or in a panel.
    CardReply(u32, Option<String>),
    /// Send this to whoever the panel is about.
    ChatSend(String),
    ChatOpen,
    /// Go on with somebody: the program and the name. Or forget them until they write again.
    Talk(String, String),
    TalkDrop(String, String),
    /// Spread the stack out.
    CardsSpread,
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    /// Sign in to Spotify, or forget it again.
    Spotify(bool),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Which news of its sessions to tell. Writes the hooks, or takes them out.
    ClaudeNews(mybar_core::config::Agents),
    /// Go to one of its sessions.
    ClaudeGo(String),
    /// Show its steps, or no longer.
    ClaudeSteps(String),
    /// Take it off the list. It goes on as it is.
    ClaudeDrop(String),
    FreeMemory,
    /// Let it do what it asks for, or not: the key of the question.
    ClaudeAnswer(String, bool),
    /// Choose one of the options of a question.
    ClaudePick(String, usize),
    /// To the next question, or send the answers; or back to the one before.
    ClaudeStep(String, bool),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Where else than among everything it is shown.
    pub scope: Scope,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
/// Something that was written to somebody or by them, while we ran. Kept nowhere else.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub aumid: String,
    /// The conversation, see `Note::talk`.
    pub talk: String,
    pub who: String,
    pub text: String,
    /// `None`: they wrote it.
    pub mine: Option<Sent>,
    /// To find it again once we know how that went.
    pub id: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Going,
    /// The program took it. More is not told.
    Passed,
    Failed,
}
/// Messages of Teams have numbers from here on. Windows, which knows nothing of them, counts from one.
pub const TEAMS_NOTES: u32 = 1 << 31;
/// The program behind a part of the bar for messages.
pub fn chat_app(i: Island) -> Option<&'static str> {
    match i {
        Island::Chats => Some(os::notify::WHATSAPP),
        Island::Teams => Some(os::apps::TEAMS),
        _ => None,
    }
}
pub fn chat_island(app: &str) -> Island {
    if app == os::apps::TEAMS {
        Island::Teams
    } else {
        Island::Chats
    }
}
pub fn same_talk(a: &os::notify::Note, b: &os::notify::Note) -> bool {
    (&a.aumid, a.talk()) == (&b.aumid, b.talk())
}
/// The messages that have just come, on one screen.
#[derive(Clone, Debug)]
pub struct Stack {
    /// The newest first, each with a number of its own: not every message has one.
    pub cards: Vec<(u32, os::notify::Note)>,
    pub open: bool,
    pub until: Instant,
    /// When the last one came. A click right after that was meant for something else.
    pub since: Instant,
    pub monitor: isize,
    /// The cards that are about a session of Claude Code.
    pub sessions: HashMap<u32, mybar_core::claude::News>,
    last: u32,
}
impl Stack {
    fn new() -> Stack {
        Stack { cards: vec![], open: false, until: Instant::now(), since: Instant::now(), monitor: 0, sessions: Default::default(), last: 0 }
    }
    pub fn put(&mut self, n: os::notify::Note, until: Instant) -> u32 {
        self.last += 1;
        self.cards.insert(0, (self.last, n));
        self.cards.truncate(mybar_core::stack::MOST);
        self.until = until;
        self.since = Instant::now();
        self.tidy();
        self.last
    }
    /// The session has something else to say, or nothing any more.
    pub fn forget(&mut self, session: &str) {
        let of = &self.sessions;
        self.cards.retain(|c| of.get(&c.0).is_none_or(|n| n.session != session));
        self.tidy();
    }
    fn tidy(&mut self) {
        self.open &= !self.cards.is_empty();
        let cards = &self.cards;
        self.sessions.retain(|id, _| cards.iter().any(|c| c.0 == *id));
    }
    pub fn card(&self, id: u32) -> Option<&os::notify::Note> {
        self.cards.iter().find(|c| c.0 == id).map(|c| &c.1)
    }
    pub fn keep(&mut self, f: impl Fn(&os::notify::Note) -> bool) {
        self.cards.retain(|c| f(&c.1));
        self.tidy();
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<mybar_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub spotify: os::spotify::State,
    /// What follows in Spotify.
    pub queue: Vec<Upcoming>,
    /// The cover of each player, by app, with the name of what it is the cover of.
    pub arts: HashMap<String, Art>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    pub stack: Stack,
    /// The message that is being answered, and what was said, the oldest first.
    pub chat: Option<os::notify::Note>,
    pub said: Vec<Said>,
    /// The last message of everybody who has written since we run, the newest first.
    pub talks: Vec<os::notify::Note>,
    /// Its panel is open: what that came out of stays, even once nothing waits any more.
    pub chatting: Option<Island>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    /// The open sessions of Claude Code. Up to date while somebody looks at them or one of them waits.
    pub sessions: Vec<mybar_core::claude::Session>,
    /// What each of them does, step by step. Up to date while one is at work.
    pub trails: HashMap<String, mybar_core::trail::Trail>,
    /// Something the bar says about them for a moment.
    pub flash: Option<crate::views::steps::Flash>,
    /// The session whose steps are listed.
    pub unfolded: Option<String>,
    /// What was copied last in the settings: its button says so.
    pub copied: Option<String>,
    /// The news that opened the panel by itself. Then the panel shows nothing else.
    pub told: Option<mybar_core::claude::News>,
    /// What has been chosen of the questions of a session.
    pub picks: Option<mybar_core::claude::Picks>,
    /// Memory is being freed (`Err`) or so much was, since its panel was opened.
    pub freed: Option<Result<u64, ()>>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    /// All that was found, and the part of it that `scope` lets through.
    pub hits: Vec<Hit>,
    pub results: Vec<Hit>,
    pub scope: Scope,
    /// Files have been asked for and not come yet.
    pub seeking: bool,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    /// How large they are, in units of the interface.
    pub shots: HashMap<isize, (f32, f32)>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    /// How many screens have a bar.
    pub bars: usize,
    /// All the screens, with their names. The main one comes first.
    pub displays: Vec<(os::util::Named, os::util::Monitor)>,
    pub desk: crate::desk::Desk,
    /// What Teams offers its user to be, as of the last time its menu opened.
    pub presences: Vec<mybar_core::presence::Presence>,
    /// What it says now, as far as its icon shows it.
    pub teams: Option<mybar_core::presence::Sign>,
    /// Messages of Teams nobody has looked at yet. It does not tell when they are read, so what counts is that it is in front.
    pub teams_new: Vec<os::notify::Note>,
    /// The conversation whose notification still stands there.
    pub teams_live: Option<String>,
    /// The poster of what Stremio plays, by its name.
    pub poster: Option<(String, Option<Arc<Pixels>>)>,
    pub claude_ready: bool,
    /// Its hooks are there and lead to this copy.
    pub claude_hooked: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = mybar_core::color::AMBER;
        let now = os::util::local_now();
        State {
            pal: Palette::new(mybar_core::color::Skin::Smoke, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            arts: HashMap::new(),
            spotify: Default::default(),
            queue: vec![],
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            chat: None,
            said: vec![],
            talks: vec![],
            chatting: None,
            stack: Stack::new(),
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            sessions: vec![],
            trails: HashMap::new(),
            flash: None,
            unfolded: None,
            copied: None,
            told: None,
            picks: None,
            freed: None,
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            hits: vec![],
            results: vec![],
            scope: Scope::All,
            seeking: false,
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            shots: Default::default(),
            monitor: 0,
            main: 0,
            bars: 1,
            displays: vec![],
            desk: Default::default(),
            presences: vec![],
            teams: None,
            teams_new: vec![],
            teams_live: None,
            poster: None,
            claude_ready: false,
            claude_hooked: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use mybar_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        mybar_core::date::clock(minutes, self.h24())
    }
    /// Remember what somebody wrote, once.
    pub fn hear(&mut self, n: &os::notify::Note) {
        let known = |s: &Said| s.mine.is_none() && s.id == (n.at as u64) << 32 | n.id as u64;
        if n.reply.is_some() && !self.said.iter().any(known) {
            let id = (n.at as u64) << 32 | n.id as u64;
            self.keep_said(Said { aumid: n.aumid.clone(), talk: n.talk().into(), who: n.title.clone(), text: n.body.clone(), mine: None, id });
            self.talks.retain(|t| !same_talk(t, n));
            self.talks.insert(0, n.clone());
            self.talks.truncate(12);
        }
    }
    /// Whether a program for messages has a part of the bar to itself: while it has a window or a message waits.
    /// Otherwise it is an icon among the others, never both.
    pub fn apart(&self, i: Island) -> bool {
        let Some(app) = chat_app(i) else { return false };
        let on = if i == Island::Teams { self.cfg.alerts.teams } else { self.cfg.alerts.whatsapp };
        let open = || self.owner.values().any(|o| o == app);
        on && self.cfg.bar.order.contains(&i) && (self.chatting == Some(i) || open() || self.talks_of(app).any(|n| self.waits_from(n) > 0))
    }
    /// The conversations of one program, the latest first.
    pub fn talks_of<'a>(&'a self, app: &'a str) -> impl Iterator<Item = &'a os::notify::Note> {
        self.talks.iter().filter(move |n| n.aumid == app)
    }
    /// Whether an answer can still be handed over. Teams takes one only while its own notification stands.
    pub fn answerable(&self, n: &os::notify::Note) -> bool {
        n.aumid != os::apps::TEAMS || self.teams_live.as_deref() == Some(n.talk())
    }
    /// Nothing of this program is kept any longer.
    pub fn forget_chats(&mut self, app: &str) {
        self.said.retain(|s| s.aumid != app);
        self.talks.retain(|n| n.aumid != app);
        self.stack.keep(|n| n.aumid != app || n.reply.is_none());
        if app == os::apps::TEAMS {
            self.teams_new.clear();
            self.teams_live = None;
        }
    }
    /// How many of their messages wait. The program takes a notification back once it has been read, here or on the phone.
    pub fn waits_from(&self, n: &os::notify::Note) -> usize {
        self.notes.iter().chain(&self.teams_new).filter(|m| m.reply.is_some() && same_talk(m, n)).count()
    }
    /// The last thing said between them.
    pub fn last_said(&self, n: &os::notify::Note) -> Option<&Said> {
        self.said.iter().rev().find(|s| s.aumid == n.aumid && s.talk == n.talk())
    }
    /// And what was answered. Gives the number it can be found by.
    pub fn say_mine(&mut self, n: &os::notify::Note, text: &str) -> u64 {
        let id = self.said.iter().filter(|s| s.mine.is_some()).map(|s| s.id).max().unwrap_or(0) + 1;
        self.keep_said(Said { aumid: n.aumid.clone(), talk: n.talk().into(), who: n.title.clone(), text: text.into(), mine: Some(Sent::Going), id });
        id
    }
    fn keep_said(&mut self, s: Said) {
        self.said.push(s);
        let over = self.said.len().saturating_sub(200);
        self.said.drain(..over);
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// Show what belongs to the scope, best first.
    pub fn sift(&mut self) {
        crate::search::sort(&mut self.hits);
        self.results = self.hits.iter().filter(|h| self.scope == Scope::All || h.scope == self.scope).cloned().collect();
        self.selected = self.selected.min(self.results.len().saturating_sub(1));
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        self.bars > 1 && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let mut tasks = self.tasks.clone();
        tasks.retain(|t| ![Island::Chats, Island::Teams].iter().any(|i| chat_app(*i) == Some(t.id.as_str()) && self.apart(*i)));
        if !self.own_only(monitor) {
            return tasks;
        }
        mybar_core::tasks::only(&tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// What plays, if it comes from Spotify.
    pub fn on_spotify(&self) -> Option<&os::media::Track> {
        self.track.as_ref().filter(|t| t.app.to_lowercase().contains("spotify"))
    }
    /// Take over the songs that follow. Pictures already there are not made again.
    pub fn follow(&mut self, list: Vec<os::spotify::Next>) {
        let old = std::mem::take(&mut self.queue);
        let picture = |p: &Arc<Pixels>| {
            let same = old.iter().find(|o| o.next.cover.as_ref().is_some_and(|c| Arc::ptr_eq(c, p))).and_then(|o| o.picture.clone());
            same.unwrap_or_else(|| Bitmap::new(p.w, p.h, p.bgra.clone()))
        };
        self.queue = list.into_iter().map(|next| Upcoming { picture: next.cover.as_ref().map(picture), next }).collect();
    }
    /// Another song plays: those up to it are over.
    pub fn moved_on(&mut self) {
        let Some((app, title, bare)) = self.on_spotify().map(|t| (t.app.clone(), t.title.clone(), t.cover.is_none())) else { return };
        if let Some(i) = self.queue.iter().position(|u| u.next.song.title == title) {
            let cover = self.queue[i].next.cover.clone().filter(|_| bare);
            self.queue.drain(..=i);
            if cover.is_some() {
                self.keep_art(&app, &title, cover.as_ref());
            }
        }
    }
    pub fn art(&self, app: &str, title: &str) -> Option<Rc<Bitmap>> {
        self.arts.get(app).filter(|a| a.title == title).map(|a| a.picture.clone())
    }
    /// The cover of what plays now, to lie below the words about it.
    pub fn ground(&self) -> Option<&Art> {
        let t = self.track.as_ref()?;
        self.arts.get(&t.app).filter(|a| a.title == t.title)
    }
    /// Keep the cover of a player. Without one it keeps what it had, as long as it plays the same.
    pub fn keep_art(&mut self, app: &str, title: &str, p: Option<&Arc<Pixels>>) {
        match p {
            Some(p) if self.arts.get(app).is_some_and(|a| Arc::ptr_eq(&a.source, p)) => self.arts.get_mut(app).unwrap().title = title.into(),
            Some(p) => {
                self.arts.insert(app.into(), Art { title: title.into(), source: p.clone(), picture: Bitmap::new(p.w, p.h, p.bgra.clone()), veil: mybar_core::color::veil(&p.rgba()) });
            }
            None if self.arts.get(app).is_some_and(|a| a.title != title) => {
                self.arts.remove(app);
            }
            None => {}
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The sessions of Claude Code that wait for the user, if they are to be told about.
    pub fn claude_waits(&self) -> impl Iterator<Item = &mybar_core::claude::Session> {
        self.sessions.iter().filter(|s| s.phase.waits() && self.cfg.alerts.claude != Agents::Off)
    }
    /// Whether one of them is at work.
    pub fn claude_works(&self) -> bool {
        self.sessions.iter().any(|s| s.phase == Phase::Working)
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        st.bars = 2;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.bars = 1;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
