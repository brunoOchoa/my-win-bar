//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod chat;
pub mod clips;
pub mod desk;
pub mod home;
pub mod media;
pub mod menu;
pub mod quick;
pub mod settings;
pub mod start;
pub mod steps;
pub mod switcher;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use mybar_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use mybar_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Media => tr("Music").into(),
        What::Chat => st.chat.as_ref().map_or(String::new(), |n| n.title.clone()),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => mybar_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Note(..) => tr("Notifications").into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use mybar_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Status) => CLOCK | NET | SOUND | POWER | WEATHER | PRIVACY,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Windows) => APPS,
        What::Widget(I::Windows) => APPS | ICONS | VIEW,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Chats | I::Teams) | What::Widget(I::Chats | I::Teams) => NOTES | ICONS | VIEW | CLOCK | APPS,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Media => MEDIA | PLAYERS | SOUND | ICONS | APPS | VIEW,
        What::Chat => VIEW | EDIT | ICONS,
        What::Home => TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Note(..) => NOTES | ICONS,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use mybar_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        // The words change, the time next to them only counts.
        What::Island(I::Ai) => (format!("ai{:?}", steps::cells(st, 2).0.into_iter().map(|l| (l.top, l.below, l.line.tone)).collect::<Vec<_>>()), String::new()),
        What::Island(i @ (I::Chats | I::Teams)) => (format!("{i:?}{:?}{:?}", chat::on_bar(st, *i), st.teams), String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        What::Widget(I::Ai) => (format!("ai{:?}", st.told.as_ref().map(|n| &n.session)), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Widget(mybar_core::config::Island::Ai) if st.told.is_some() => widgets::told_size(st, sh),
        What::Home => home::size(st, ctx),
        What::Media => media::size(st, ctx),
        What::Chat => chat::size(st, sh),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, sh, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
        What::Note(id, _) => (mybar_core::stack::CARD.0, card_height(st, *id)),
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<mybar_core::color::Color> {
    t.starts_with('#').then(|| mybar_core::color::Color::parse(t)).flatten()
}

/// The colours of a surface: glass one reads on is denser than the bar.
pub fn palette(st: &State, w: &What) -> mybar_core::color::Palette {
    match w {
        What::Island(_) => st.pal,
        _ => st.pal.panel(),
    }
}

/// Corner radius of the glass.
pub fn radius(w: &What, h: f32) -> f32 {
    match w {
        What::Island(_) => (h / 2.0).min(26.0),
        What::Menu(_) => 22.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Note(..) => 26.0,
        What::Switcher => 24.0,
        What::Windows(_) => 30.0,
        // The corners of a card, further out by the air around it.
        _ => 38.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Media => media::draw(ui),
        What::Chat => chat::draw(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Note(id, front) => note(ui, *id, *front),
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// What the card of a session asks to be allowed.
fn asks(st: &State, id: u32) -> Option<&mybar_core::claude::Ask> {
    st.stack.sessions.get(&id)?.ask.as_ref()
}
pub fn card_height(st: &State, id: u32) -> f32 {
    let (w, h) = mybar_core::stack::CARD;
    let answer = st.stack.card(id).is_some_and(|n| n.reply.is_some());
    h + asks(st, id).map_or(0.0, |a| ask_height(st, a, w - INSET * 2.0) + INSET - ASK_UP) + if answer { chat::card_height(st) + INSET - ASK_UP } else { 0.0 }
}
/// The measures of all panels: around what is in one, its title, and the name of a part of it.
pub const PAD: f32 = 18.0;
pub const TITLE: f32 = 32.0;
pub const SECTION: f32 = 36.0;
/// Between two things, around what is in a card, a button, a field or a row of choices, the corner of a field and of a card.
pub const GAP: f32 = 8.0;
pub const INSET: f32 = 14.0;
pub const BUTTON: f32 = 26.0;
pub const CONTROL: f32 = 36.0;
pub const FIELD: f32 = 12.0;
pub const CARD: f32 = 22.0;
/// How far the question of a card moves up into the air below its head.
const ASK_UP: f32 = 6.0;
const ASK_LINE: f32 = 16.5;
/// About how many lines a text of that size takes. Rather one too many than one too few.
fn lines(text: &str, size: f32, width: f32) -> usize {
    let em = |c: char| match c {
        'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | ' ' => 0.28,
        'f' | 'r' | 't' | '(' | ')' | '-' | '/' | '"' => 0.4,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.92,
        c if c.is_uppercase() => 0.7,
        c if c as u32 >= 0x1100 => 1.05,
        _ => 0.57,
    };
    let long = |s: &str| s.chars().map(em).sum::<f32>() * size;
    text.lines()
        .map(|l| {
            let (mut n, mut x) = (1, 0.0);
            for word in l.split_inclusive(' ') {
                let w = long(word);
                if x > 0.0 && x + long(word.trim_end()) > width {
                    (n, x) = (n + 1, 0.0);
                }
                // A word longer than a line, or a language without spaces.
                n += (w / width) as usize;
                x += w % width;
            }
            n
        })
        .sum()
}
/// The question that is up, what is chosen of it, and its number.
fn question<'a>(st: &'a State, a: &'a mybar_core::claude::Ask) -> Option<(&'a mybar_core::claude::Question, &'a [usize], usize)> {
    let picks = st.picks.as_ref().filter(|p| p.key == a.key);
    let at = picks.map_or(0, |p| p.at);
    Some((a.questions.get(at)?, picks.and_then(|p| p.chosen.get(at)).map_or(&[], |c| c.as_slice()), at))
}
const OPTION: f32 = 36.0;
const QUESTION_LINE: f32 = 17.5;
/// Its text, a line about it, and the buttons below.
fn question_parts(q: &mybar_core::claude::Question, all: usize, at: usize, width: f32) -> (f32, f32, f32) {
    let lines = lines(&q.text, 13.0, width).clamp(1, 6);
    (lines as f32 * QUESTION_LINE, if all > 1 || q.many { 18.0 } else { 0.0 }, if q.many || at > 0 { GAP + BUTTON } else { 0.0 })
}
/// A question with its options. One click is an answer, unless more than one may be chosen.
fn choose(ui: &mut Ui, mut r: mybar_core::Rect, a: &mybar_core::claude::Ask) {
    use crate::ui::{g, Kind};
    use mybar_core::i18n::tr;
    let (st, c) = (ui.st, ui.c);
    let Some((q, chosen, at)) = question(st, a) else { return };
    let (text, about, foot) = question_parts(q, a.questions.len(), at, r.w);
    if about > 0.0 {
        let count = if a.questions.len() > 1 { format!("{} / {}", at + 1, a.questions.len()) } else { String::new() };
        let hint = if q.many { tr("Choose one or more") } else { "" };
        let said = [count.as_str(), hint].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        ui.text(&said, r.cut_top(about), 11.5, 400, c.faint);
    }
    ui.para(&q.text, r.cut_top(text), 13.0, c.text);
    for (i, (label, about)) in q.options.iter().enumerate() {
        r.cut_top(GAP);
        let mut o = r.cut_top(OPTION);
        let on = chosen.contains(&i);
        ui.plate(o, FIELD, if on { c.accent.alpha(0.3) } else { c.track });
        let said = if about.is_empty() { label.clone() } else { format!("{label}: {about}") };
        ui.spot(o, &said, FIELD, Act::ClaudePick(a.key.clone(), i));
        o = o.inset(FIELD, 0.0);
        if q.many || on {
            let mark = o.cut_right(18.0).center(18.0, 18.0);
            o.cut_right(GAP);
            ui.p.fill(mark, 6.0, if on { c.accent } else { c.well });
            if on {
                ui.p.icon(g::CHECK, mark, 11.0, c.on_accent);
            }
        }
        if about.is_empty() {
            ui.text(label, o, 12.5, 600, c.text);
        } else {
            ui.text(label, mybar_core::rect(o.x, o.y + 3.0, o.w, 16.0), 12.5, 600, c.text);
            ui.text(about, mybar_core::rect(o.x, o.y + 18.0, o.w, 14.0), 11.0, 400, c.dim);
        }
    }
    if foot > 0.0 {
        r.cut_top(GAP);
        let row = r.cut_top(BUTTON);
        let b = row.columns(2, GAP);
        if at > 0 {
            ui.button(b[0], None, tr("Back"), Kind::Normal, Act::ClaudeStep(a.key.clone(), false));
        }
        if q.many {
            let last = at + 1 == a.questions.len();
            let kind = if chosen.is_empty() { Kind::Normal } else { Kind::Primary };
            ui.button(if at > 0 { b[1] } else { row }, None, if last { tr("Send") } else { tr("Next") }, kind, Act::ClaudeStep(a.key.clone(), true));
        }
    }
}
/// Without any air around it: that is for whoever shows it.
pub fn ask_height(st: &State, a: &mybar_core::claude::Ask, width: f32) -> f32 {
    if let Some((q, _, at)) = question(st, a) {
        let (text, about, foot) = question_parts(q, a.questions.len(), at, width);
        return text + about + q.options.len() as f32 * (GAP + OPTION) + foot;
    }
    a.lines() as f32 * ASK_LINE + 12.0 + GAP + BUTTON
}
/// What a session wants to do, and yes or no. Where not all of it can be seen there is no yes: `open` shows it.
pub fn ask(ui: &mut Ui, mut r: mybar_core::Rect, a: &mybar_core::claude::Ask, open: Act) {
    use crate::ui::Kind;
    use mybar_core::i18n::tr;
    if !a.questions.is_empty() {
        return choose(ui, r, a);
    }
    let row = r.cut_bottom(BUTTON);
    r.cut_bottom(GAP);
    ui.plate(r, FIELD, ui.c.well);
    let q = r.inset(FIELD, 6.0);
    let all = ui.p.height(&a.what, 12.0, 400, q.w) <= q.h + 1.0;
    ui.para(&a.what, q, 12.0, ui.c.text);
    let b = row.columns(2, GAP);
    ui.button(b[0], None, tr("Deny"), Kind::Normal, Act::ClaudeAnswer(a.key.clone(), false));
    if all {
        ui.button(b[1], None, tr("Allow"), Kind::Primary, Act::ClaudeAnswer(a.key.clone(), true));
    } else {
        ui.button(b[1], None, tr("Open"), Kind::Normal, open);
    }
}
/// A card on the stack.
fn note(ui: &mut Ui, id: u32, front: bool) {
    use crate::ui::g;
    use mybar_core::{i18n::tr, rect};
    let (st, c) = (ui.st, ui.c);
    let Some(n) = st.stack.card(id) else { return };
    let a = ui.p.area();
    let many = st.stack.cards.len() > 1 && !st.stack.open;
    let label = format!("{}: {}. {}", n.app, n.title, n.body);
    ui.spot(a, &label, 26.0, if many { Act::CardsSpread } else { Act::CardOpen(id) });
    if !front {
        return;
    }
    let mut r = rect(a.x, a.y, a.w, mybar_core::stack::CARD.1).inset(14.0, 0.0);
    ui.sender(n, r.cut_left(34.0).center(34.0, 34.0));
    r.cut_left(12.0);
    let close = r.cut_right(28.0).center(28.0, 28.0);
    r.cut_right(6.0);
    let wants = asks(st, id);
    let body = wants.map_or_else(
        || n.body.replace('\n', " · "),
        |w| match w.questions.len() {
            0 => format!("{} · {}", bar::doing(mybar_core::agents::Phase::Approval), w.tool),
            _ => bar::doing(mybar_core::agents::Phase::Question).to_string(),
        },
    );
    ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
    ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::CardDismiss(id));
    if let Some(w) = wants {
        let top = mybar_core::stack::CARD.1 - ASK_UP;
        ask(ui, rect(a.x + INSET, a.y + top, a.w - INSET * 2.0, a.h - top - INSET), w, Act::CardOpen(id));
    }
    if n.reply.is_some() {
        let top = mybar_core::stack::CARD.1 - ASK_UP;
        chat::card(ui, rect(a.x + INSET, a.y + top, a.w - INSET * 2.0, a.h - top - INSET), id);
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
/// One of the pieces a list has declared, alone on its own ground.
pub fn piece(ui: &mut Ui, w: &What, key: &str) {
    match w {
        What::Quick(_) => quick::piece(ui, key),
        What::Media => media::piece(ui, key),
        _ => {}
    }
}
/// Its list changes while one looks at it, and does so piece by piece.
pub fn lives(w: &What) -> bool {
    matches!(w, What::Quick(Quick::Sound | Quick::Main) | What::Media | What::Settings(_))
}
/// What is in it hangs on its upper edge, as it gets higher and lower while it is open.
pub fn hangs(w: &What) -> bool {
    matches!(w, What::Quick(Quick::Sound) | What::Media)
}
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Media => media::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_takes_as_many_lines_as_it_needs() {
        assert_eq!(lines("Which blue?", 13.0, 300.0), 1);
        assert_eq!(lines("Which blue should the railing have, now that the pier is being painted?", 13.0, 308.0), 2);
        assert_eq!(lines("one\ntwo", 13.0, 300.0), 2);
        assert_eq!(lines(&"x".repeat(100), 10.0, 200.0), 3);
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = mybar_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = mybar_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
