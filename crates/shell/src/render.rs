//! Draws any view into a file, without touching the screen: `myBar --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use mybar_compose::{Bitmap, Gfx, Painter};
use mybar_core::agents::{Agent, Phase};
use mybar_core::color::{rgb, Color, Palette, Skin};
use mybar_core::config::{Agents, Config, Island, Theme};
use mybar_core::date::Date;
use mybar_core::edit::TextBox;
use mybar_core::feeds::{Sky, Town, Weather};
use mybar_core::i18n::tr;
use mybar_core::ics::Event;
use mybar_core::release::{Note, Release, Version};
use mybar_core::removal::{Entry, Remove};
use mybar_core::stash::{Picture, Sort, StashKind};
use mybar_core::store::{OwnEvent, Todo};
use mybar_core::tasks::Task;
use mybar_core::usage::{Plan, Window};
use mybar_core::{rect, Rect};
use mybar_platform as os;
use mybar_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light|black] [en|pl|ru|…] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        mybar_core::i18n::set_language(args.iter().find(|a| mybar_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(mybar_core::i18n::tag());
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let skin = if has("light") {
            Skin::Light
        } else if has("black") {
            Skin::Black
        } else if has("liquid") {
            Skin::Liquid
        } else {
            Skin::Smoke
        };
        let mut st = demo(skin, val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        let cover = |st: &mut State| {
            if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                let tint = mybar_core::color::accent(&p.rgba());
                st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
            }
        };
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "black" && mybar_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(skin, None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| mybar_core::toast::Face { path: f.into(), round: true });
                cover(&mut st);
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        cover(&mut st);
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "bar-steps" | "bar-news" | "bar-two" => {
            st.sessions.remove(0);
            if name == "bar-two" {
                for s in &mut st.sessions[1..] {
                    (s.phase, s.since) = (Phase::Working, os::util::now() - 75);
                }
            }
            if name == "bar-news" {
                let n = mybar_core::trail::News::Committed("6a5bfe8".into());
                let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                st.flash = Some(crate::views::steps::Flash { session: "b".into(), title: "harbour".into(), line: crate::views::steps::news(&n), until });
            }
            return Some(vec![]);
        }
        "steps" => {
            st.unfolded = Some("b".into());
            st.apps.push(os::apps::App { id: "Claude".into(), name: "Claude".into(), ..Default::default() });
            st.accounts.truncate(1);
            What::Widget(Island::Ai)
        }
        "bar-waits" => {
            st.cfg.alerts.claude = Agents::All;
            return Some(vec![]);
        }
        // It has come to its end and left a question.
        "told-next" | "sessions-next" | "bar-next" => {
            st.cfg.alerts.claude = Agents::All;
            st.apps.push(os::apps::App { id: "Claude".into(), name: "Claude".into(), ..Default::default() });
            st.accounts.truncate(1);
            let option = |l: &str, d: &str| (l.to_string(), d.to_string());
            let options = vec![
                option("Save it", "Commits the new railing and sends it"),
                option("Paint more", "Goes on with the benches, nothing is sent"),
                option("Another blue", "Shows three lighter ones first"),
            ];
            let mut n = mybar_core::claude::read(r#"{"hook_event_name":"Stop","session_id":"a","cwd":"/harbour"}"#)?;
            n.leave(mybar_core::claude::Question { text: "How does the pier look?".into(), options, many: false });
            n.name = "Colours of the pier".into();
            let s = &mut st.sessions[0];
            (s.phase, s.text, s.ask, s.next) = (n.phase, n.text.clone(), None, n.next.clone());
            if name == "bar-next" {
                st.sessions.truncate(1);
                return Some(vec![]);
            }
            st.told = (name == "told-next").then_some(n);
            What::Widget(Island::Ai)
        }
        "sessions" | "sessions-ask" => {
            if name == "sessions-ask" {
                let options = ["Harbour blue", "Something lighter"].map(|o| (o.to_string(), "As on the old photos".to_string())).to_vec();
                let q = mybar_core::claude::Question { text: "Which blue should the railing have, now that the pier is being painted?".into(), options, many: false };
                st.sessions[0].ask = Some(mybar_core::claude::Ask { key: "1".into(), tool: "AskUserQuestion".into(), what: String::new(), most: 1, questions: vec![q] });
                st.accounts.truncate(1);
            }
            st.apps.push(os::apps::App { id: "Claude".into(), name: "Claude".into(), ..Default::default() });
            What::Widget(Island::Ai)
        }
        "part-teams" | "part-teams-none" | "teams" | "chat-late" | "teams-card" | "teams-card-late" => {
            use mybar_core::presence::{Presence, Sign};
            let app = os::apps::TEAMS;
            let note = |id, who: &str, text: &str, ago: i64| os::notify::Note {
                id: TEAMS_NOTES + id,
                app: "Microsoft Teams".into(),
                aumid: app.into(),
                title: who.into(),
                body: text.into(),
                at: os::util::now() - ago,
                face: None,
                link: None,
                reply: Some(mybar_core::toast::Reply { field: String::new(), args: format!("19:{who}@unq.gbl.spaces"), open: String::new() }),
            };
            st.teams = Some(Sign::Is(Presence::Available));
            st.cfg.alerts.phrases = ["Ok!", "I will call you", "I will answer later"].map(String::from).to_vec();
            let (a, b) = (note(1, "Tomek", "Is the plan of the pier ready?", 900), note(2, "Marina Alves", "Can you join us at nine?", 60));
            if name != "part-teams-none" {
                st.hear(&a);
                st.hear(&b);
                st.teams_new = vec![a, b.clone()];
            }
            if !name.ends_with("late") {
                st.teams_live = Some(b.talk().into());
            }
            match name {
                "teams" => What::Widget(Island::Teams),
                "chat-late" => {
                    st.chat = Some(b);
                    What::Chat
                }
                n if n.starts_with("teams-card") => What::Note(st.stack.put(b, Instant::now() + Duration::from_secs(60)), true),
                _ => What::Island(Island::Teams),
            }
        }
        "chats" | "chats-none" => {
            if name == "chats" {
                talks(st);
            }
            What::Widget(Island::Chats)
        }
        "chat" | "chat-card" => {
            let mut n = st.notes[0].clone();
            n.reply = Some(mybar_core::toast::Reply { field: "a".into(), args: "b".into(), open: String::new() });
            (n.id, n.title, n.body) = (7, "Marina".into(), "Can you send me the quote today?".into());
            st.cfg.alerts.phrases = ["Ok!", "I will call you", "I will answer later"].map(String::from).to_vec();
            if name == "chat-card" {
                What::Note(st.stack.put(n, Instant::now() + Duration::from_secs(60)), true)
            } else {
                st.hear(&os::notify::Note { id: 6, body: "Hi! Is everything all right over there?".into(), ..n.clone() });
                st.hear(&n);
                st.say_mine(&n, "I can, you will have it by five");
                st.said.last_mut().unwrap().mine = Some(Sent::Passed);
                st.chat = Some(n);
                st.field = Some(Field::Reply);
                st.drafts.insert(Field::Reply, mybar_core::edit::TextBox::new("Shall I include the installation?"));
                What::Chat
            }
        }
        "freed" => {
            st.freed = Some(Ok(1_900_000_000));
            What::Widget(Island::Memory)
        }
        "ask" | "ask-long" | "ask-panel" => {
            let what = if name == "ask-long" { "cargo test --workspace --all-features ".repeat(9) } else { "npm run build -- --out pier\ngit push origin harbour-lights".into() };
            let ask = Some(mybar_core::claude::Ask { key: "1".into(), tool: "Bash".into(), what, most: 1, questions: vec![] });
            let s = &mut st.sessions[0];
            (s.ask, s.phase) = (ask.clone(), Phase::Approval);
            if name == "ask-panel" {
                What::Widget(Island::Ai)
            } else {
                let mut note = st.notes[0].clone();
                (note.id, note.title, note.aumid) = (0, "Colours of the pier".into(), String::new());
                let news = mybar_core::claude::News {
                    session: "a".into(),
                    phase: Phase::Approval,
                    project: String::new(),
                    text: String::new(),
                    full: String::new(),
                    name: String::new(),
                    pids: vec![],
                    host: String::new(),
                    transcript: String::new(),
                    ask,
                    next: None,
                    model: String::new(),
                    window: 0,
                };
                let id = st.stack.put(note, Instant::now() + Duration::from_secs(60));
                st.stack.sessions.insert(id, news);
                What::Note(id, true)
            }
        }
        "told" | "told-ask" | "told-pick" | "told-many" => {
            let ask = (name == "told-ask").then(|| mybar_core::claude::Ask {
                key: "1".into(),
                tool: "Bash".into(),
                what: "npm run build -- --out pier\ngit push origin harbour-lights".into(),
                most: 1,
                questions: vec![],
            });
            let option = |l: &str, d: &str| (l.to_string(), d.to_string());
            let options = vec![option("Harbour blue", "As on the old photos"), option("Something lighter", "Easier to see at dusk"), option("Leave it as it is", "")];
            let question = |many| mybar_core::claude::Question { text: "Which blue should the railing have, now that the pier is being painted?".into(), options: options.clone(), many };
            let ask = match name {
                "told-pick" => Some(vec![question(false)]),
                "told-many" => Some(vec![question(false), question(true)]),
                _ => None,
            }
            .map(|questions| mybar_core::claude::Ask { key: "1".into(), tool: "AskUserQuestion".into(), what: String::new(), most: 1, questions })
            .or(ask);
            if name == "told-many" {
                st.picks = Some(mybar_core::claude::Picks { key: "1".into(), at: 1, chosen: vec![vec![0], vec![0, 1]] });
            }
            let phase = if name == "told-ask" { Phase::Approval } else { Phase::Question };
            let full = "Which blue should the railing have?\n• Harbour blue, as on the old photos\n• Something lighter\n• Leave it as it is".into();
            st.told = Some(mybar_core::claude::News {
                session: "a".into(),
                phase,
                project: "harbour".into(),
                text: String::new(),
                full,
                name: "Colours of the pier".into(),
                pids: vec![],
                host: String::new(),
                transcript: String::new(),
                ask,
                next: None,
                model: String::new(),
                window: 0,
            });
            What::Widget(Island::Ai)
        }
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.hits = crate::search::results(st, "no");
            st.sift();
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "media" | "media-film" | "media-none" | "media-spotify" | "media-queue" => {
            let more = |key, app: &str, title: &str, artist: &str| os::media::Player {
                key,
                app: app.into(),
                title: title.into(),
                artist: artist.into(),
                cover: None,
                playing: key == 2,
                can_play_pause: true,
                can_prev: true,
                can_next: true,
            };
            st.players = vec![more(1, "MSEdge", "Northern Lights", "The Quiet Hours"), more(2, "Notes", "A walk along the pier", "Harbour Radio"), more(3, "Weather", "Tides, explained", "")];
            let t = st.track.as_mut()?;
            match name {
                "media-film" => {
                    (t.title, t.artist, t.album, t.duration, t.position) = ("The Lighthouse Keeper and the Long Winter".into(), String::new(), String::new(), 8497.0, 1754.0);
                    (t.can_next, t.can_prev, t.shuffle, t.repeat) = (false, false, None, None);
                    st.players.truncate(1);
                }
                "media-spotify" => t.app = "Spotify.exe".into(),
                "media-queue" => {
                    t.app = "Spotify.exe".into();
                    st.spotify = os::spotify::State::On;
                    let cover = st.cover.as_ref().map(|c| c.0.clone());
                    let song = |title: &str, artist: &str| os::spotify::Next { song: mybar_core::spotify::Song { title: title.into(), artist: artist.into(), cover: None }, cover: cover.clone() };
                    st.follow(vec![
                        song("Low Tide", "The Quiet Hours"),
                        song("Paper Boats and Other Things We Sent Away", "Harbour Radio, Ada"),
                        song("Lanterns", "The Quiet Hours"),
                        song("Salt", "Mira"),
                    ]);
                    st.players.truncate(2);
                }
                "media-none" => st.track = None,
                _ => {}
            }
            let (app, title) = st.track.as_ref().map(|t| (t.app.clone(), t.title.clone())).unwrap_or_default();
            if let Some(p) = st.cover.as_ref().map(|c| c.0.clone()) {
                st.keep_art(&app, &title, Some(&p));
                st.keep_art("Notes", "A walk along the pier", Some(&p));
            }
            st.sound.sessions.push(os::audio::Session { exe: r"C:\Apps\msedge.exe".into(), volume: 0.7, muted: false, playing: true });
            st.sound.sessions.push(os::audio::Session { exe: r"C:\Apps\Spotify.exe".into(), volume: 0.7, muted: false, playing: true });
            What::Media
        }
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player {
                key: 1,
                app: id.into(),
                title: String::new(),
                artist: String::new(),
                cover: None,
                playing: name == "media-preview",
                can_play_pause: true,
                can_prev: true,
                can_next: true,
            });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "desk" | "desk-messy" | "desk-upright" | "desk-swap" => {
            use crate::desk::{Room, Stand, Tiled};
            let area = [rect(0.0, 0.0, 2560.0, 1440.0), rect(5.0, -1440.0, 2560.0, 1440.0), rect(-1080.0, -760.0, 1080.0, 1920.0)];
            st.desk.rooms =
                [tr("Main"), tr("Above"), tr("Left")].into_iter().zip(area).enumerate().map(|(i, (n, a))| Room { id: i as isize + 1, name: n.into(), area: a, work: a, scale: 1.0 }).collect();
            let room = if name == "desk-upright" { 2 } else { 0 };
            st.desk.room = room as isize + 1;
            let all: Vec<isize> = st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).take(4).collect();
            let how = mybar_core::tile::Tiling::options(all.len(), room == 2)[0];
            let mut at: Vec<_> = how.slots(all.len(), room == 2).into_iter().map(|s| mybar_core::tile::place(s, area[room], 8.0)).collect();
            if name == "desk-messy" {
                at = [(1280.0, 60.0, 1180.0, 830.0), (330.0, 320.0, 1330.0, 950.0), (920.0, 430.0, 1130.0, 860.0), (100.0, 70.0, 1280.0, 890.0)].map(|r| rect(r.0, r.1, r.2, r.3)).to_vec();
            } else {
                st.desk.tiled.insert(st.desk.room, Tiled { how, wins: vec![] });
                st.desk.back.push(vec![]);
            }
            st.desk.stands = all.iter().zip(at).map(|(h, at)| Stand { hwnd: *h, room: st.desk.room, at, moves: true }).collect();
            if name == "desk-swap" {
                st.desk.swap = Some((all[0], Some(all[2])));
                st.desk.into = Some(2);
            }
            What::Widget(Island::Windows)
        }
        "menu-windows" => What::Menu(Menu::Windows),
        "quick" => What::Quick(Quick::Main),
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "part-chats" | "part-chats-none" | "part-chats-read" => {
            if name != "part-chats-none" {
                talks(st);
            }
            if name == "part-chats-read" {
                st.notes.clear();
            }
            What::Island(Island::Chats)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-teams" => {
            st.presences = mybar_core::presence::Presence::ALL.into();
            What::Menu(Menu::App(mybar_platform::apps::TEAMS.into()))
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.hits = crate::search::results(&st, value);
                st.selected = 0;
                st.sift();
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert(
            "palette".into(),
            serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim[0].1), "top": hex(p.tint[0].1), "bottom": hex(p.tint[2].1) }),
        );
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("myBar updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, what: &What, r: Rect) {
    let (pal, radius) = (views::palette(st, what), views::radius(what, r.h));
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.009 } else { 0.005 }));
    }
    p.fill_gradient(r, radius, &pal.tint, false);
    let (w, h) = (r.w as u32, r.h as u32);
    let light = Bitmap::new(w, h, mybar_compose::glass::gloss_pixels((w, h), radius.min(r.h / 2.0), 1.0, pal.gloss));
    p.image(&light, r, 0.0, 1.0);
    p.stroke_gradient(r, radius, 1.0, &pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        p.clip(rect(0.0, 0.0, 0.0, 0.0));
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        let (ring, clear) = (ui.out.ring, ui.clear());
        let (high, low): (Vec<_>, Vec<_>) = ui.out.pieces.into_iter().partition(|p| p.over);
        p.unclip();
        if let Some((r, q)) = ring.filter(|_| clear) {
            p.fill(r, q, st.pal.chosen());
        }
        crate::ui::grounds(&mut Ui::new(p, st, ctx), &low);
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        crate::ui::grounds(&mut Ui::new(p, st, ctx), &high);
        if let Some((r, q)) = out.ring.filter(|_| !clear) {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        if let Some(d) = &out.drops {
            d.to.iter().for_each(|r| p.fill(*r, r.h / 2.0, st.pal.raised));
            p.fill(d.to[d.on], d.to[d.on].h / 2.0, st.pal.accent);
            d.names(p, &st.pal, (0.0, 0.0));
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let piece = |p: &mut Painter, i: &Piece| {
                    crate::ui::grounds(&mut Ui::new(p, st, ctx), std::slice::from_ref(i));
                    p.inner(i.r, |p| views::piece(&mut Ui::new(p, st, ctx), w, &i.key));
                };
                // What lies below the list has to be known before the list is painted.
                p.clip(rect(0.0, 0.0, 0.0, 0.0));
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let (ring, grounds) = (ui.out.ring, ui.out.pieces);
                p.unclip();
                if let Some((r, q)) = ring.filter(|_| clear) {
                    p.fill(r, q, st.pal.chosen());
                }
                grounds.iter().filter(|i| i.under).for_each(|i| piece(p, i));
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.flow {
                    p.fill(r, q, st.pal.accent.alpha(0.24));
                }
                o.pieces.iter().filter(|i| !i.under).for_each(|i| piece(p, i));
                if let Some((r, q)) = o.ring.filter(|_| !clear) {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, &what, r);
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, x, r);
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// Some people who have written.
fn talks(st: &mut State) {
    let one = st.notes[0].clone();
    let reply = Some(mybar_core::toast::Reply { field: "a".into(), args: "b".into(), open: String::new() });
    let mut said = |id, who: &str, text: &str, ago: i64, waits: bool| {
        let n = os::notify::Note { id, title: who.into(), body: text.into(), at: os::util::now() - ago, reply: reply.clone(), ..one.clone() };
        st.hear(&n);
        if waits {
            st.notes.push(n);
        } else {
            st.say_mine(&n, "See you there");
        }
    };
    said(21, "Tomek", "The boat leaves at nine", 7300, false);
    said(22, "Harbour walk", "Ola: I have the tickets for everybody, see you at the gate", 1500, true);
    said(23, "Marina", "Good morning!", 130, true);
    said(24, "Marina", "Can you send me the quote today?", 100, true);
}
/// A made-up day, so that every view has something to show.
fn demo(skin: Skin, wall: Option<&str>, accent: Option<Color>) -> State {
    let dark = skin != Skin::Light;
    let mut cfg = Config::default();
    cfg.look.theme = match skin {
        Skin::Liquid => Theme::Liquid,
        Skin::Smoke => Theme::Dark,
        Skin::Black => Theme::Black,
        Skin::Light => Theme::Light,
    };
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Windows, Island::Ai, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = mybar_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(skin, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = mybar_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        album: "Harbour Songs".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        shuffle: Some(true),
        repeat: Some(os::media::Repeat::All),
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 1.0, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
        reply: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    let session = |id: &str, name: &str, phase, text: &str, ago| mybar_core::claude::Session {
        visited: false,
        id: id.into(),
        name: name.into(),
        project: "harbour".into(),
        host: String::new(),
        pid: 1,
        pids: vec![],
        phase,
        text: text.into(),
        since: utc - ago,
        ask: None,
        next: None,
        context: Some((ago as u64 * 97 + 31_000, if ago > 5000 { 0 } else { 1_000_000 })),
        model: if ago > 1000 { "claude-sonnet-5-6" } else { "claude-opus-5-6" }.into(),
    };
    st.sessions = vec![
        session("a", "Colours of the pier", Phase::Question, "Which blue should the railing have?", 40),
        session("b", "", Phase::Working, "", 200),
        session("c", "Release notes", Phase::Done, "The notes are ready and checked.", 4000),
        session("d", "Opening hours", Phase::Idle, "", 9000),
    ];
    st.trails = [("b".to_string(), trail(utc))].into();
    st.found = crate::jobs::Found { t3: Some(2), claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
/// A turn that has been going on for a while.
fn trail(utc: i64) -> mybar_core::trail::Trail {
    let mut t = mybar_core::trail::Trail::default();
    let line = |id: usize, name: &str, input: &str, ago: i64| {
        let at = utc - ago;
        let mut l = format!(r#"{{"type":"assistant","timestamp":{at},"message":{{"content":[{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}]}}}}"#);
        l.push('\n');
        l
    };
    let end = |id: usize, ago: i64| format!("{{\"type\":\"user\",\"timestamp\":{},\"message\":{{\"content\":[{{\"type\":\"tool_result\",\"tool_use_id\":\"{id}\",\"content\":\"\"}}]}}}}\n", utc - ago);
    let steps = [
        ("TodoWrite", r#"{"todos":[{"status":"completed"},{"status":"completed"},{"status":"in_progress","content":"Paint the railing of the pier"},{"status":"pending"}]}"#, 400, 400),
        ("Grep", "{}", 380, 368),
        ("WebSearch", "{}", 360, 351),
        ("Read", r#"{"file_path":"/pier/railing.rs"}"#, 340, 333),
        ("Bash", r#"{"command":"cargo test"}"#, 330, 279),
        ("Edit", r#"{"file_path":"/pier/lights.rs"}"#, 120, 118),
        ("Edit", r#"{"file_path":"/pier/railing.rs"}"#, 117, 101),
        ("Bash", r#"{"command":"cargo build"}"#, 98, 0),
    ];
    for (i, (name, input, from, to)) in steps.into_iter().enumerate() {
        t.read(&line(i, name, input, from));
        if to > 0 {
            t.read(&end(i, to));
        }
    }
    t
}
