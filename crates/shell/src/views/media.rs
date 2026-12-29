//! What is playing: its cover, the keys, how loud it is, what follows, and whatever else has something to play.
use super::bar::{music_color, percent};
use super::{BUTTON, CARD, CONTROL, FIELD, GAP, INSET, PAD, SECTION, TITLE};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, Bitmap};
use smooth_core::color::{Color, Palette};
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player, Repeat, Track};
use smooth_platform::spotify::State as Link;
use std::rc::Rc;

/// The air between the words about the song and the light under the pointer.
const LIGHT: f32 = 8.0;
const W: f32 = 384.0;
/// How high the part with the cover and the name is.
const COVER: f32 = 96.0;
const LINE: f32 = 18.0;
const TIMES: f32 = 16.0;
const KEYS: f32 = 36.0;
const ROW: f32 = 50.0;
const SMALL: f32 = 34.0;
const MOST: usize = 4;
const SONG: f32 = 44.0;
const SONGS: usize = 4;
/// Above and below the songs in their card.
const AIR: f32 = 5.0;
const NOTHING: f32 = 96.0;

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::Front(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Front(st.apps[idx].id.clone()))
}
/// The app a player belongs to: players go by names of their own.
pub fn player_app(st: &State, source: &str) -> String {
    match player_target(st, source) {
        Some(Act::Front(id)) => id,
        _ => source.into(),
    }
}

/// What else has something to play. One for each app, as they are told apart by that.
fn others(st: &State) -> Vec<&Player> {
    let mut seen: Vec<&str> = st.track.iter().map(|t| t.app.as_str()).collect();
    let mut list = vec![];
    for p in st.players.iter().filter(|p| !p.title.is_empty()) {
        if !seen.contains(&p.app.as_str()) && list.len() < MOST {
            seen.push(&p.app);
            list.push(p);
        }
    }
    list
}
/// The volume of the program that plays, if it can be told which one that is.
fn volume<'a>(st: &'a State, t: &Track) -> Option<&'a smooth_platform::audio::Session> {
    let (source, id) = (t.app.to_lowercase(), player_app(st, &t.app).to_lowercase());
    st.sound.sessions.iter().find(|s| {
        let stem = std::path::Path::new(&s.exe).file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        stem.len() > 2 && (source.contains(&stem) || id.contains(&stem))
    })
}
fn spotify(t: &Track) -> bool {
    t.app.to_lowercase().contains("spotify")
}
/// The songs that follow and how many steps ahead they are.
fn ahead<'a>(st: &'a State, t: &'a Track) -> Vec<(&'a Upcoming, usize)> {
    if !spotify(t) || !st.cfg.feeds.queue || st.spotify != Link::On {
        return vec![];
    }
    let titles = st.queue.iter().map(|u| u.next.song.title.as_str());
    smooth_core::spotify::ahead(titles, &t.title, SONGS).into_iter().map(|(i, n)| (&st.queue[i], n)).collect()
}

/// Where everything is, from the upper left of what is below the title.
struct Places {
    card: Rect,
    line: Option<Rect>,
    keys: Rect,
    volume: Option<Rect>,
    more: Option<Rect>,
    /// The way to the settings, as long as the songs that follow are not known.
    link: Option<Rect>,
    /// The songs that follow: their name, their card, and one place for each.
    next: Rect,
    songs: Rect,
    list: Vec<Rect>,
    /// The name of the rest, and one place for each.
    head: Rect,
    rest: Vec<Rect>,
    end: f32,
}
/// `room`: how high all of it may get. The songs that follow make way first, as covers cannot scroll.
fn places(st: &State, t: &Track, w: f32, room: f32) -> Places {
    let mut a = rect(0.0, 0.0, w, 2000.0);
    let long = if t.duration > 0.0 { LINE + TIMES } else { 0.0 };
    let card = a.cut_top(INSET + COVER + GAP + long + KEYS + GAP);
    let mut b = card.inset(INSET, INSET);
    b.cut_top(COVER + GAP);
    let line = (long > 0.0).then(|| b.cut_top(long));
    let keys = rect(b.x, b.y, b.w, KEYS);
    let mut part = |on: bool, h: f32| {
        on.then(|| {
            a.cut_top(GAP);
            a.cut_top(h)
        })
    };
    let volume = part(volume(st, t).is_some(), CONTROL);
    let more = part(spotify(t), BUTTON);
    let link = part(spotify(t) && st.cfg.feeds.queue && st.spotify != Link::On, BUTTON);
    let n = others(st).len();
    let below = if n > 0 { SECTION + n as f32 * (ROW + GAP) } else { 0.0 };
    let fits = ((room - a.y - below - SECTION - AIR * 2.0) / SONG).max(0.0) as usize;
    let k = ahead(st, t).len().min(fits);
    let (next, songs) = if k > 0 { (a.cut_top(SECTION), a.cut_top(k as f32 * SONG + AIR * 2.0)) } else { (rect(a.x, a.y, a.w, 0.0), rect(a.x, a.y, a.w, 0.0)) };
    let list = (0..k).map(|i| rect(songs.x, songs.y + AIR + i as f32 * SONG, songs.w, SONG)).collect();
    let head = if n > 0 { a.cut_top(SECTION) } else { rect(a.x, a.y, a.w, 0.0) };
    let rest = (0..n)
        .map(|i| {
            if i > 0 {
                a.cut_top(GAP);
            }
            a.cut_top(ROW)
        })
        .collect();
    Places { card, line, keys, volume, more, link, next, songs, list, head, rest, end: a.y }
}
fn cover_of(card: Rect) -> Rect {
    rect(card.x + INSET, card.y + INSET, COVER, COVER)
}
/// The name is larger where the cover fills the card.
fn size_of(st: &State) -> f32 {
    if st.ground().is_some() {
        18.0
    } else {
        15.0
    }
}
fn name_line(st: &State) -> f32 {
    size_of(st) + if st.ground().is_some() { 6.0 } else { 5.0 }
}
/// What lies on a picture is white in every theme.
fn on_picture(st: &State, c: Palette) -> Palette {
    if st.ground().is_none() {
        return c;
    }
    let w = Color::WHITE;
    Palette { dark: true, text: w, dim: w.alpha(0.86), faint: w.alpha(0.76), track: w.alpha(0.28), ..c }
}
/// Where the words about the song are: next to the small cover, or at the foot of the large one.
fn words_of(ui: &Ui, t: &Track, card: Rect) -> Rect {
    if ui.st.ground().is_none() {
        let cover = cover_of(card);
        return rect(cover.right() + INSET, cover.y, card.right() - INSET * 2.0 - cover.right(), COVER);
    }
    let r = rect(card.x + INSET, card.y + INSET, card.w - INSET * 2.0, COVER);
    let h = song(ui, t, r.w).1;
    rect(r.x, r.bottom() - h, r.w, h)
}
/// How wide and how high the words about the song are, and whether its name takes two lines.
fn song(ui: &Ui, t: &Track, room: f32) -> (f32, f32, bool) {
    let name = ui.p.measure(&t.title, size_of(ui.st), 600);
    // Two lines for a long name, if there is no album to be told.
    let two = t.album.is_empty() && name > room;
    let w = name.max(ui.p.measure(&t.artist, 12.5, 400)).max(ui.p.measure(&t.album, 11.5, 400));
    let high = name_line(ui.st);
    let h = high * if two { 2.0 } else { 1.0 } + if t.artist.is_empty() { 0.0 } else { 18.0 } + if t.album.is_empty() { 0.0 } else { 18.0 };
    (w.min(room), h, two)
}
/// The cover, the name, and the two signs at the end of a row.
fn row(r: Rect) -> (Rect, Rect, Rect, Rect) {
    let mut a = r.inset(INSET - 2.0, 0.0);
    let art = a.cut_left(SMALL).center(SMALL, SMALL);
    a.cut_left(10.0);
    let open = a.cut_right(30.0).center(30.0, 30.0);
    let play = a.cut_right(30.0).center(30.0, 30.0);
    a.cut_right(GAP);
    (art, a, play, open)
}
/// The sign that says how loud it is, the line, and the number.
fn loud(r: Rect) -> (Rect, Rect, Rect) {
    let mut a = r.inset(INSET, 0.0);
    let sign = a.cut_left(18.0);
    a.cut_left(10.0);
    let number = a.cut_right(40.0);
    a.cut_right(6.0);
    (sign, rect(a.x, a.cy() - 9.0, a.w, 18.0), number)
}
fn tube(line: Rect) -> Rect {
    rect(line.x, line.cy() - LEVEL / 2.0, line.w, LEVEL)
}

fn room(ctx: Ctx) -> f32 {
    ctx.h - 24.0 - PAD * 2.0 - TITLE
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = st.track.as_ref().map_or(NOTHING, |t| places(st, t, W - PAD * 2.0, room(ctx)).end);
    (W, (PAD * 2.0 + TITLE + h).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(TITLE);
    let Some(t) = &st.track else {
        ui.text(tr("Music"), rect(top.x, top.y - 2.0, top.w, 24.0), 15.0, 600, c.text);
        return ui.empty(a, g::MUSIC, tr("Nothing is playing"), "");
    };
    let mut h = rect(top.x, top.y - 2.0, top.w, 24.0);
    let app = player_app(st, &t.app);
    let name = st.app_name(&app);
    if let Some(act) = player_target(st, &t.app) {
        ui.end_button(&mut h, g::WINDOW, &format!("{} {name}", tr("Open")), act.clone());
        let w = ui.p.measure(&name, 15.0, 600) + 28.0;
        ui.spot(rect(h.x - 6.0, h.y - 2.0, (w + 14.0).min(h.w + 6.0), 28.0), &format!("{} {name}", tr("Open")), 9.0, act);
    }
    ui.picture(&IconRef::App(app.clone()), h.cut_left(20.0).center(20.0, 20.0));
    h.cut_left(8.0);
    ui.text(&name, h, 15.0, 600, c.text);

    let p = places(st, t, a.w, room(ui.ctx));
    let mut art = |app: &str, title: &str, picture: Option<Rc<Bitmap>>, r: Rect| {
        let own = player_app(st, app);
        let draw = match (picture.or_else(|| st.art(app, title)), st.icon(&own)) {
            (Some(b), _) => Drawn::Art(b, true),
            (None, Some(b)) => Drawn::Art(b, false),
            _ => Drawn::Letter(st.app_name(&own)),
        };
        ui.out.sprites.push(Sprite { key: format!("art:{app}:{title}"), r: r.offset(a.x, a.y), draw, magnify: false });
    };
    if st.ground().is_none() {
        art(&t.app, &t.title, None, cover_of(p.card));
    }
    for ((u, _), r) in ahead(st, t).into_iter().zip(&p.list) {
        art(&t.app, &u.next.song.title, u.picture.clone(), row(*r).0);
    }
    for (o, r) in others(st).into_iter().zip(&p.rest) {
        art(&o.app, &o.title, None, row(*r).0);
    }
    ui.out.body = Some((a, p.end));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let p = places(st, t, ui.p.area().w, room(ui.ctx));
    let tint = music_color(st);
    // On its own picture a colour would be lost.
    let lit = if st.ground().is_some() { tint.mix(Color::WHITE, 0.4) } else { tint };
    let mut put = |key: String, r: Rect| ui.out.pieces.push(Piece::new(key, r));
    match st.ground() {
        Some(g) => put(format!("tint:{:p}:{}", Rc::as_ptr(&g.picture), t.title), p.card),
        None => put(format!("tint:{}", tint.hex()), p.card),
    }
    if !p.list.is_empty() {
        put("songs".into(), p.songs);
    }
    ui.out.pieces.iter_mut().for_each(|p| p.under = true);
    // The one that was small below becomes the ground.
    ui.out.pieces[0].out_of = Some(format!("art:{}:{}", t.app, t.title));
    let large = st.ground().is_some();
    let cover = if large { rect(p.card.x, p.card.y, p.card.w, INSET + COVER) } else { cover_of(p.card) };
    let words = words_of(ui, t, p.card);
    let mut put = |key: String, r: Rect| ui.out.pieces.push(Piece::new(key, r));
    put(format!("song:{}:{}:{}", t.app, t.title, t.artist), words);
    if let Some(r) = p.volume {
        put("volume".into(), r);
    }
    if let Some(r) = p.more {
        put("more".into(), r);
    }
    if let Some(r) = p.link {
        put("link".into(), r);
    }
    let songs = ahead(st, t);
    if !p.list.is_empty() {
        put("next".into(), p.next);
    }
    for ((u, _), r) in songs.iter().zip(&p.list) {
        put(format!("ahead:{}", u.next.song.title), *r);
    }
    let rest = others(st);
    if !rest.is_empty() {
        put("rest".into(), p.head);
    }
    for (o, r) in rest.iter().zip(&p.rest) {
        put(format!("player:{}", o.app), *r);
    }

    if let Some(act) = player_target(st, &t.app) {
        let s = ui.spot(cover, tr("Open"), FIELD, act.clone());
        s.detail = t.title.clone();
        s.pic = Some(format!("art:{}:{}", t.app, t.title));
        if large {
            s.glow = None;
        }
        // The light keeps the same air on both sides: to the text, and to the cover and the edge of the card.
        let (w, h, _) = song(ui, t, words.w);
        let light = rect(words.x - LIGHT, words.cy() - h / 2.0 - LIGHT, w + LIGHT * 2.0, h + LIGHT * 2.0);
        ui.spot(light, tr("Open"), FIELD, act).detail = t.title.clone();
    }
    ui.c = on_picture(st, c);
    let on = ui.c;
    if let Some(mut r) = p.line {
        let line = r.cut_top(LINE);
        let now = t.now();
        let v = (now / t.duration).clamp(0.0, 1.0) as f32;
        ui.out.pieces.push(Piece { level: Some((tube(line).offset(-line.x, -line.y), v)), tint: Some(lit), track: Some(on.track), ..Piece::new("seek".into(), line) });
        if t.can_seek {
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        ui.text(&countdown(now as i64), r, 11.5, 400, on.dim);
        ui.right(&countdown(t.duration as i64), r, 11.5, 400, on.dim);
    }
    // A film has nothing before and after it, but one wants to go back a little.
    let steps = t.can_seek && !t.can_prev && !t.can_next;
    transport_keys(ui, p.keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    let at = |x: f32| rect(p.keys.cx() + x - 16.0, p.keys.cy() - 16.0, 32.0, 32.0);
    if steps {
        ui.icon_button(at(-48.0), g::BACK10, tr("Back 10 seconds"), Act::Media(Cmd::Skip(-10.0)));
        ui.icon_button(at(48.0), g::FORWARD30, tr("Forward 30 seconds"), Act::Media(Cmd::Skip(30.0)));
    }
    let mut switch = |x: f32, glyph: char, label: &str, on: bool, cmd: Cmd| {
        let r = at(x);
        ui.p.icon(glyph, r, 14.0, if on { lit } else { ui.c.dim });
        if on {
            ui.p.circle(r.cx(), r.bottom() - 3.0, 1.6, lit);
        }
        ui.spot(r, label, 16.0, Act::Media(cmd)).role = Role::Toggle(on);
    };
    if let Some(on) = t.shuffle {
        switch(-96.0, g::SHUFFLE, tr("Shuffle"), on, Cmd::Shuffle);
    }
    if let Some(m) = t.repeat {
        switch(96.0, if m == Repeat::One { g::REPEAT_ONE } else { g::REPEAT }, tr("Repeat"), m != Repeat::Off, Cmd::Repeat);
    }
    ui.c = c;

    if let (Some(r), Some(s)) = (p.volume, volume(st, t)) {
        let (sign, line, _) = loud(r);
        let v = if s.muted { 0.0 } else { s.volume };
        ui.spot(sign.center(30.0, 30.0), if s.muted { tr("Unmute") } else { tr("Mute") }, 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        let x = ui.spot(line, tr("Volume"), 0.0, Act::Slide(Slide::App(s.exe.clone())));
        x.role = Role::Slider;
        x.glow = None;
        x.value = v;
        let i = ui.out.pieces.iter_mut().find(|p| p.key == "volume").unwrap();
        i.level = Some((tube(line).offset(-r.x, -r.y), v));
    }
    if let Some(r) = p.more {
        let [a, b] = r.columns(2, GAP)[..] else { return };
        ui.spot(a, tr("Liked songs"), BUTTON / 2.0, Act::Url("spotify:collection:tracks".into()));
        ui.spot(b, tr("More by this artist"), BUTTON / 2.0, Act::Url(format!("spotify:search:{}", smooth_core::search::encode(if t.artist.is_empty() { &t.title } else { &t.artist }))));
    }
    if let Some(r) = p.link {
        ui.spot(r, tr("Show what comes next"), BUTTON / 2.0, Act::Open(What::Settings(Page::Music)));
    }
    for ((u, n), r) in songs.iter().zip(&p.list) {
        ui.spot(r.inset(AIR, 0.0), &format!("{} – {}", u.next.song.title, u.next.song.artist), CARD - AIR, Act::Media(Cmd::Ahead(*n)));
    }
    for (o, r) in rest.iter().zip(&p.rest) {
        let (_, _, play, open) = row(*r);
        ui.spot(*r, &format!("{}: {}", st.app_name(&player_app(st, &o.app)), o.title), CARD, Act::Media(Cmd::Pick(o.key)));
        if o.can_play_pause {
            let b = if o.playing { Button::Pause } else { Button::Play };
            ui.spot(play, if o.playing { tr("Pause") } else { tr("Play") }, 15.0, Act::Media(Cmd::Preview(o.key, b)));
        }
        if let Some(act) = player_target(st, &o.app) {
            ui.spot(open, tr("Open"), 15.0, act);
        }
    }
}

pub fn piece(ui: &mut Ui, key: &str) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.track else { return };
    let kind = key.split(':').next().unwrap_or("");
    match kind {
        "tint" => {
            match st.ground() {
                Some(g) => {
                    ui.p.fill(a, CARD, Color::BLACK);
                    ui.p.image(&g.picture, a, CARD, 1.0 - g.veil);
                }
                None => ui.p.fill(a, CARD, music_color(st).alpha(0.17)),
            }
            ui.edge(a, CARD);
        }
        "song" => {
            let c = on_picture(st, c);
            let (_, h, two) = song(ui, t, a.w);
            let high = name_line(st);
            let mut r = a.center(a.w, h);
            let title = r.cut_top(if two { high * 2.0 } else { high });
            ui.p.text(&t.title, title, smooth_compose::TextStyle { size: size_of(st), weight: 600, align: Align::Left, color: c.text, wrap: two });
            if !t.artist.is_empty() {
                ui.text(&t.artist, r.cut_top(18.0), 12.5, 400, c.dim);
            }
            if !t.album.is_empty() {
                ui.text(&t.album, r, 11.5, 400, c.faint);
            }
        }
        "volume" => {
            let Some(s) = volume(st, t) else { return };
            ui.plate(a, CARD.min(a.h / 2.0), c.card);
            let (sign, _, number) = loud(a);
            ui.p.icon(if s.muted { g::MUTE } else { g::VOLUME[3] }, sign, 14.0, c.dim);
            ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, number, 11.5, 400, c.dim);
        }
        "more" => {
            for (r, glyph, label) in a.columns(2, GAP).into_iter().zip([(g::HEART, tr("Liked songs")), (g::PERSON, tr("More by this artist"))]).map(|(r, (i, l))| (r, i, l)) {
                ui.button(r, Some(glyph), label, Kind::Normal, Act::None);
            }
        }
        "link" => drop(ui.button(a, Some(g::LIST), tr("Show what comes next"), Kind::Normal, Act::None)),
        "songs" => ui.plate(a, CARD, c.card),
        "next" => ui.text(tr("Next up"), a, 12.5, 600, c.dim),
        "ahead" => {
            let title = key.strip_prefix("ahead:").unwrap_or("");
            let Some(u) = st.queue.iter().find(|u| u.next.song.title == title) else { return };
            let mut name = row(a).1;
            name.w = a.right() - INSET - name.x;
            ui.text(title, rect(name.x, name.cy() - 17.0, name.w, 18.0), 13.0, 600, c.text);
            ui.text(&u.next.song.artist, rect(name.x, name.cy() + 1.0, name.w, 16.0), 11.5, 400, c.dim);
        }
        "rest" => ui.text(tr("Other players"), a, 12.5, 600, c.dim),
        "player" => {
            let Some(o) = key.strip_prefix("player:").and_then(|k| others(st).into_iter().find(|o| o.app == k)) else { return };
            ui.plate(a, CARD, c.card);
            let (_, name, play, open) = row(a);
            let app = st.app_name(&player_app(st, &o.app));
            let about = if o.artist.is_empty() { app } else { format!("{} · {app}", o.artist) };
            ui.text(&o.title, rect(name.x, name.cy() - 18.0, name.w, 19.0), 13.0, 600, c.text);
            ui.text(&about, rect(name.x, name.cy() + 1.0, name.w, 16.0), 11.5, 400, c.dim);
            if o.can_play_pause {
                ui.p.icon(if o.playing { g::PAUSE } else { g::PLAY }, play, 13.0, c.text);
            }
            if player_target(st, &o.app).is_some() {
                ui.p.icon(g::WINDOW, open, 12.0, c.dim);
            }
        }
        _ => {}
    }
}

pub(super) fn transport_keys(ui: &mut Ui, keys: Rect, playing: bool, prev: Option<Cmd>, toggle: Option<Cmd>, next: Option<Cmd>) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(key: u64, app: &str, title: &str) -> Player {
        Player { key, app: app.into(), title: title.into(), artist: String::new(), cover: None, playing: false, can_play_pause: true, can_prev: true, can_next: true }
    }
    #[test]
    fn the_rest_is_one_for_each_other_app_that_has_something() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.players = vec![player(1, "A", "one"), player(2, "B", "two"), player(3, "B", "three"), player(4, "C", ""), player(5, "D", "four")];
        let keys = |st: &State| others(st).iter().map(|p| p.key).collect::<Vec<_>>();
        assert_eq!(keys(&st), [1, 2, 5]);
        st.track = Some(Track {
            app: "B".into(),
            title: "two".into(),
            artist: String::new(),
            album: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            shuffle: None,
            repeat: None,
        });
        assert_eq!(keys(&st), [1, 5]);
    }
    #[test]
    fn songs_that_have_come_are_no_longer_ahead() {
        use smooth_platform::spotify::Next;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let track = |app: &str, title: &str| Track {
            app: app.into(),
            title: title.into(),
            artist: String::new(),
            album: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            shuffle: None,
            repeat: None,
        };
        let song = |t: &str| Next { song: smooth_core::spotify::Song { title: t.into(), ..Default::default() }, cover: None };
        st.follow(["b", "c", "c", "d"].map(song).into());
        let left = |st: &State| ahead(st, st.track.as_ref().unwrap()).iter().map(|(u, n)| (u.next.song.title.clone(), *n)).collect::<Vec<_>>();
        st.track = Some(track("Spotify.exe", "a"));
        assert!(left(&st).is_empty(), "nobody has signed in");
        st.spotify = Link::On;
        assert_eq!(left(&st), [("b".into(), 1), ("c".into(), 2), ("d".into(), 4)]);
        st.track = Some(track("Spotify.exe", "c"));
        st.moved_on();
        assert_eq!(left(&st), [("d".into(), 2)]);
        st.track = Some(track("Other", "d"));
        st.moved_on();
        assert!(left(&st).is_empty() && st.queue.len() == 2, "another player says nothing about Spotify");
    }
}
