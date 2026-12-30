//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use mybar_compose::painter::Shared;
use mybar_core::agents::Phase;
use mybar_core::claude::{News, Session};
use mybar_core::color::{rgb, Color, Palette};
use mybar_core::config::{Count, Island, Seat};
use mybar_core::date::{Date, DAY};
use mybar_core::i18n::{capital, plural, span, tr, weekday, weekday_short};
use mybar_core::usage::{seats, Plan, Window};
use mybar_core::{rect, Rect};
use mybar_platform::media::{Button, Cmd, Player};
use mybar_platform::wins::Win;

use super::{BUTTON, GAP, INSET, PAD, SECTION, TITLE};
const TOP: usize = 6;
/// A line with a small picture, and how much of it is air above and below that.
const ITEM: f32 = 36.0;
const LOOSE: f32 = 6.0;
/// The large number at the top.
const BIG: f32 = 80.0;
const WALL: f32 = 80.0;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, PAD * 2.0 + 64.0 + 24.0 + GAP + 92.0 + GAP + 5.0 * 27.0 - 5.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Windows => super::desk::size(st, ctx),
            Island::Memory | Island::Cpu => (340.0, PAD * 2.0 + TITLE + BIG + SECTION + TOP as f32 * ITEM - 10.0 + if *i == Island::Memory { AIR + BUTTON } else { 0.0 }),
            Island::Network => (340.0, PAD * 2.0 + TITLE + 138.0 + GAP + 62.0),
            Island::Disk => (330.0, PAD * 2.0 + TITLE + st.stats.disks.len().max(1) as f32 * (64.0 + GAP) + BUTTON),
            Island::Ai => (404.0, (PAD * 2.0 + TITLE + if plans(st).next().is_none() && st.sessions.is_empty() { 210.0 } else { plans_height(st) + sessions_height(st) - GAP }).min(max).min(620.0)),
            Island::Chats | Island::Teams => super::chat::list_size(st, *i),
            Island::Github => (400.0, PAD * 2.0 + TITLE + 56.0 + GAP + 104.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + TITLE + 60.0 + 118.0 + GAP + 6.0 * ITEM - LOOSE),
            Island::Wallpaper => (440.0, (PAD * 2.0 + TITLE + 4.0 * (WALL + GAP) + BUTTON).min(max)),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

/// What came of freeing memory. A little comes and goes all the time.
pub fn freed(n: u64) -> String {
    if n < 50 << 20 {
        tr("Nothing to free").into()
    } else {
        tr("{} freed").replace("{}", &bytes(n))
    }
}
pub(super) fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let h = a.cut_top(TITLE);
    let mut h = rect(h.x, h.y - 2.0, h.w, 24.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            let r = a.cut_bottom(BUTTON);
            top(ui, a, true);
            match st.freed {
                Some(Err(())) => ui.center(tr("Freeing memory…"), r, 12.0, 600, c.dim),
                f => {
                    let said = f.and_then(|f| f.ok()).map(freed);
                    ui.button(r, None, said.as_deref().unwrap_or(tr("Free up memory")), if said.is_some() { Kind::Normal } else { Kind::Primary }, Act::FreeMemory);
                }
            }
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            let mut r = a.cut_top(BIG);
            ui.card(r);
            r = r.inset(INSET, INSET);
            ui.text(&percent(st.stats.cpu), r.cut_left(86.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, st.stats.cpu), true);
            top(ui, a, false);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(GAP);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(INSET, INSET), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - INSET, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, GAP).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + INSET + 4.0, r.y + 20.0, 4.0, col);
                ui.text(l, rect(r.x + INSET + 14.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + INSET, r.y + 29.0, r.w - INSET * 2.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            for d in &st.stats.disks {
                let r = a.cut_top(64.0);
                a.cut_top(GAP);
                ui.card(r);
                let mut q = r.inset(INSET, 10.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, r.bottom() - INSET - 7.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.tube(b, v.max(0.001), load_color(&c, v), c.track);
                ui.spot(r, &name, super::CARD, Act::Url(format!("{}:\\", d.letter)));
            }
            ui.button(a.cut_top(BUTTON), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => match &st.told {
            Some(n) => told(ui, a, n),
            None => limits(ui, a),
        },
        Island::Windows => super::desk::draw(ui, a),
        Island::Chats | Island::Teams => super::chat::list(ui, a, i),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            let foot = a.cut_bottom(BUTTON);
            a.cut_bottom(GAP);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * (WALL + GAP) - GAP));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(BIG);
    ui.card(r);
    let mut q = r.inset(INSET, 0.0);
    let ring = q.cut_left(52.0);
    ui.p.ring(ring.cx(), ring.cy(), 23.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(INSET);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") };
    mybar_core::i18n::percent(if mybar_core::i18n::decimal_comma() { s.replace('.', ",") } else { s })
}
fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.section(&mut a, if memory { tr("Takes the most memory") } else { tr("Works the hardest") });
    // Part of the air above the first one is its own.
    a.y -= 4.0;
    a.h += 4.0 + LOOSE;
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(ITEM);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if memory { bytes(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, mybar_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    let row = a.cut_top(24.0).columns(3, GAP);
    for (r, (l, v)) in
        row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), mybar_core::i18n::percent(w.humidity.round()))])
    {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(GAP);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, mybar_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { mybar_core::i18n::percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(GAP);
    a.h += 5.0;
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, mybar_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: mybar_core::feeds::Sky) -> &'static str {
    use mybar_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {}", window_name(w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    // Below the last bar there is nothing to keep clear of.
    let end = if lines == 0 && !p.windows.is_empty() { 12.0 } else { 8.0 };
    INSET * 2.0 + HEAD + p.windows.len() as f32 * LIMIT - end + lines as f32 * LINE + GAP
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 22.5, a.y - 5.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y - 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    if plans(st).next().is_none() && st.sessions.is_empty() {
        let foot = a.cut_bottom(BUTTON);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st) + sessions_height(st) - GAP));
}
/// The heading, with air above and below its button.
/// The gap of the card before it is part of the air above.
const SESSIONS: f32 = AIR - GAP + BUTTON + AIR;
const AIR: f32 = 12.0;
/// One of them, with the gap below it.
const SESSION: f32 = ABOVE + 38.0 + BELOW + GAP;
/// Letters do not fill their line: with this they are as far from the top and the bottom of the card as from its sides.
const ABOVE: f32 = INSET - 6.0;
const BELOW: f32 = INSET - 4.0;
/// How wide the inside of a card is.
const INSIDE: f32 = 404.0 - (PAD + INSET) * 2.0;
fn sessions_height(st: &State) -> f32 {
    if st.sessions.is_empty() {
        0.0
    } else {
        SESSIONS + st.sessions.iter().map(|s| session_height(st, s)).sum::<f32>()
    }
}
const CONTEXT: f32 = 20.0;
fn session_height(st: &State, s: &Session) -> f32 {
    SESSION + super::steps::height(st, s) + if s.context.is_some() { CONTEXT } else { 0.0 } + next_height(s) + s.ask.as_ref().map_or(0.0, |a| GAP + super::ask_height(st, a, INSIDE) + INSET - BELOW)
}
/// How high one of the answers is that can be given in the Claude app.
const ANSWER: f32 = 19.0;
fn next_height(s: &Session) -> f32 {
    s.next.as_ref().filter(|q| !q.options.is_empty()).map_or(0.0, |q| 4.0 + ANSWER * q.options.len() as f32)
}
/// 313k, 1.2M.
fn tokens(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=999_499 => format!("{}k", (n + 500) / 1000),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}
/// The colour of Claude, for what leads there.
const CLAY: Color = rgb(0xd97757);
fn phase_color(c: &Palette, p: Phase) -> Color {
    match p {
        Phase::Question | Phase::Approval => c.warn,
        Phase::Failed => c.bad,
        Phase::Done => c.good,
        Phase::Working => c.accent,
        Phase::Idle => c.faint,
    }
}
/// How full the head of a session is: a bar, and the same in figures.
fn context(ui: &mut Ui, mut l: Rect, (n, most): (u64, u64)) {
    let c = ui.c;
    let v = if most > 0 { n as f32 / most as f32 } else { 0.0 };
    let said = if most > 0 { format!("{} · {}", percent(v), tokens(n)) } else { tokens(n) };
    let w = ui.p.measure(tr("Context"), 11.5, 400) + 10.0;
    ui.text(tr("Context"), l.cut_left(w), 11.5, 400, c.faint);
    ui.right(&said, l.cut_right(ui.p.measure("88% · 888k", 11.5, 400) + 10.0), 11.5, 400, if v > 0.8 { load_color(&c, v) } else { c.dim });
    if most > 0 {
        let b = rect(l.x, l.cy() - 2.0, l.w, 5.0);
        ui.tube(b, v.max(0.001), load_color(&c, v), load_track(&c, v));
    }
}

const TOLD: f32 = 344.0;
const TOLD_HEAD: f32 = 30.0;
const TOLD_TEXT: f32 = 12.5;
/// Below its head. A line of text brings some air of its own.
fn told_air(n: &News) -> f32 {
    if n.ask.as_ref().is_some_and(|a| a.questions.is_empty()) {
        AIR
    } else {
        GAP
    }
}
/// What there is to read, when it is not about a permission: that has its own frame.
fn told_text(n: &News) -> &str {
    match (&n.ask, n.full.is_empty()) {
        (Some(_), _) => "",
        (None, true) => &n.text,
        (None, false) => &n.full,
    }
}
fn told_text_height(sh: &Shared, n: &News) -> f32 {
    match told_text(n) {
        "" => 0.0,
        t => sh.measure(t, TOLD_TEXT, 400, Some(TOLD - PAD * 2.0)).1.ceil().min(176.0) + GAP,
    }
}
fn told_session<'a>(st: &'a State, n: &News) -> Option<&'a Session> {
    st.sessions.iter().find(|s| s.id == n.session)
}
pub fn told_size(st: &State, sh: &Shared) -> (f32, f32) {
    let Some(n) = &st.told else { return (TOLD, 200.0) };
    let ask = n.ask.as_ref().map_or(0.0, |a| super::ask_height(st, a, TOLD - PAD * 2.0) + GAP);
    let full = if told_session(st, n).is_some_and(|s| s.context.is_some()) { CONTEXT + GAP } else { 0.0 };
    (TOLD, PAD * 2.0 + TOLD_HEAD + told_air(n) + told_text_height(sh, n) + ask + full + BUTTON)
}
/// The news of one session, large enough to act on.
fn told(ui: &mut Ui, mut a: Rect, n: &News) {
    let (st, c) = (ui.st, ui.c);
    let s = told_session(st, n);
    let mut h = a.cut_top(TOLD_HEAD);
    a.cut_top(told_air(n));
    claude_icon(ui, h.cut_left(30.0).center(30.0, 30.0));
    h.cut_left(10.0);
    let model = mybar_core::claude::model_name(s.map(|s| s.model.as_str()).filter(|m| !m.is_empty()).unwrap_or(&n.model));
    if !model.is_empty() {
        let w = ui.p.measure(&model, 11.5, 600) + 20.0;
        let chip = h.cut_right(w).center(w, 24.0);
        ui.p.fill(chip, 12.0, c.track);
        ui.center(&model, chip, 11.5, 600, c.text);
        h.cut_right(10.0);
    }
    let title = [n.name.as_str(), s.map_or("", |s| s.name.as_str()), n.project.as_str(), "Claude Code"].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    ui.text(title, rect(h.x, h.y - 3.0, h.w, 19.0), 13.5, 600, c.text);
    ui.p.circle(h.x + 3.5, h.y + 24.0, 3.5, phase_color(&c, n.phase));
    let below = match &n.ask {
        Some(w) if w.questions.is_empty() => format!("{} · {}", doing(n.phase), w.tool),
        _ if title == n.project || n.project.is_empty() => doing(n.phase).to_string(),
        _ => format!("{} · {}", doing(n.phase), n.project),
    };
    ui.text(&below, rect(h.x + 12.0, h.y + 15.0, h.w - 12.0, 18.0), 12.0, 400, c.dim);

    let mut foot = a.cut_bottom(BUTTON);
    a.cut_bottom(GAP);
    if let Some(v) = s.and_then(|s| s.context) {
        let l = a.cut_bottom(CONTEXT);
        context(ui, l, v);
        a.cut_bottom(GAP);
    }
    if let Some(w) = &n.ask {
        super::ask(ui, a, w, Act::ClaudeGo(n.session.clone()));
    } else {
        ui.para(told_text(n), a, TOLD_TEXT, c.text);
    }
    let all = foot.cut_left(ui.p.measure(tr("All sessions"), 12.0, 600) + 26.0);
    foot.cut_left(GAP);
    ui.button(all, None, tr("All sessions"), Kind::Normal, Act::Open(What::Widget(Island::Ai)));
    let b = foot.cut_right(claude_width(ui, tr("Open in Claude")).min(foot.w));
    to_claude(ui, b, tr("Open in Claude"), Act::ClaudeGo(n.session.clone()));
}
/// The Claude app lends its icon, if it is here.
fn claude_icon(ui: &mut Ui, r: Rect) {
    match ui.st.apps.iter().find(|a| a.name == "Claude") {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), r),
        None => letter(ui.p, &ui.c, "Claude", r),
    }
}
fn claude_width(ui: &Ui, label: &str) -> f32 {
    ui.p.measure(label, 12.0, 600) + 17.0 + 25.0
}
/// A button in the colour of Claude, no wider than it has to be.
fn to_claude(ui: &mut Ui, r: Rect, label: &str, act: Act) {
    let ink = rgb(0x1c0d08);
    ui.p.fill(r, r.h / 2.0, CLAY);
    let mut row = r.inset(12.0, 0.0);
    ui.p.icon(g::WINDOW, row.cut_left(12.0), 11.0, ink);
    row.cut_left(5.0);
    ui.text(label, row, 12.0, 600, ink);
    ui.spot(r, label, r.h / 2.0, act);
}

/// The open sessions of Claude Code; a click goes there.
fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sessions.is_empty() {
        return;
    }
    let mut h = a.cut_top(SESSIONS);
    h.cut_top(AIR - GAP);
    h.cut_bottom(AIR);
    if let Some(app) = st.apps.iter().find(|a| a.name == "Claude") {
        let b = h.cut_right(claude_width(ui, tr("Open Claude")));
        to_claude(ui, b, tr("Open Claude"), Act::App(app.id.clone()));
    }
    ui.text(tr("Sessions"), h, 12.5, 600, c.dim);
    for s in &st.sessions {
        let high = session_height(st, s);
        let mut r = a.cut_top(high);
        // The last one has no room for the gap below it.
        r.h = high - GAP;
        ui.card(r);
        let what = if s.phase == Phase::Idle { tr("Idle") } else { doing(s.phase) };
        let col = phase_color(&c, s.phase);
        let more = if let Some(w) = s.ask.as_ref().filter(|w| w.questions.is_empty()) {
            &w.tool
        } else if s.ask.is_some() || s.text.is_empty() && !s.name.is_empty() {
            &s.project
        } else {
            &s.text
        };
        let below = if more.is_empty() { what.to_string() } else { format!("{what} · {more}") };
        let act = if super::steps::has(st, s) { Act::ClaudeSteps(s.id.clone()) } else { Act::ClaudeGo(s.id.clone()) };
        ui.spot(r, &format!("{}: {below}", s.title()), 18.0, act);
        ui.p.circle(r.x + 19.0, r.y + ABOVE + 10.0, 4.5, col);
        let top = r.h - s.ask.as_ref().map_or(0.0, |w| GAP + super::ask_height(st, w, INSIDE) + INSET - BELOW);
        // Everything ends before the button, so that nothing runs into it.
        // One that waits stays until it has its answer. For the others there is a way off the list, above or beside the button.
        let steps = super::steps::height(st, s);
        let (drops, pair) = (!s.phase.waits() || s.next.is_some(), BUTTON * 2.0 + GAP / 2.0);
        // With its steps open, the buttons stay where they were.
        let side = top - steps - next_height(s);
        let above = drops && side >= pair + ABOVE * 2.0;
        let go = rect(r.right() - INSET - BUTTON, r.y + if above { (side + pair) / 2.0 - BUTTON } else { (side - BUTTON) / 2.0 }, BUTTON, BUTTON);
        let off = if above { go.offset(0.0, -BUTTON - GAP / 2.0) } else { go.offset(-BUTTON - GAP / 2.0, 0.0) };
        let mut q = rect(r.x + INSET + 20.0, r.y + ABOVE, if drops { off.x } else { go.x } - INSET - r.x - INSET - 20.0, top - ABOVE - BELOW);
        let mut t = q.cut_top(20.0);
        // Not only the row leads there: a sign that says so.
        ui.p.fill(go, BUTTON / 2.0, CLAY.alpha(if c.dark { 0.24 } else { 0.18 }));
        ui.p.icon(g::WINDOW, go, 11.0, c.text);
        ui.spot(go, tr("Open in Claude"), BUTTON / 2.0, Act::ClaudeGo(s.id.clone()));
        if drops {
            ui.p.icon(g::CLOSE, off, 10.0, c.dim);
            ui.spot(off, tr("Take off the list"), BUTTON / 2.0, Act::ClaudeDrop(s.id.clone()));
        }
        let ago = super::home::ago(st, s.since);
        let ago = if s.model.is_empty() { ago } else { format!("{} · {ago}", mybar_core::claude::model_name(&s.model)) };
        let w = ui.p.measure(&ago, 11.5, 400) + 4.0;
        ui.right(&ago, t.cut_right(w), 11.5, 400, c.faint);
        t.cut_right(8.0);
        ui.text(s.title(), t, 13.0, 600, c.text);
        let l = q.cut_top(18.0);
        if !super::steps::at_work(ui, l, s) {
            ui.text(&below, l, 12.0, 400, if s.phase.waits() { c.text } else { c.dim });
        }
        if steps > 0.0 {
            super::steps::list(ui, q.cut_top(steps), s);
        }
        if let Some(n) = s.next.as_ref().filter(|n| !n.options.is_empty()) {
            let mut l = q.cut_top(next_height(s));
            l.cut_top(4.0);
            // Below the buttons there is room again.
            l.w = r.right() - INSET - l.x;
            for (label, more) in &n.options {
                let mut l = l.cut_top(ANSWER);
                ui.text(label, l.cut_left((ui.p.measure(label, 12.0, 600) + 8.0).min(l.w)), 12.0, 600, c.text);
                ui.text(more, l, 11.5, 400, c.dim);
            }
        }
        if let Some(v) = s.context {
            let mut l = q.cut_top(CONTEXT);
            l.cut_top(2.0);
            context(ui, l, v);
        }
        if let Some(w) = &s.ask {
            let h = super::ask_height(st, w, INSIDE);
            super::ask(ui, rect(r.x + INSET, r.bottom() - INSET - h, r.w - INSET * 2.0, h), w, Act::ClaudeGo(s.id.clone()));
        }
    }
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(INSET, INSET);
    let mut h = q.cut_top(HEAD);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = tr("Last seen {} ago").replace("{}", &span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.tube(bar, shown, load_color(&c, v), load_track(&c, v));
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    let mut q = rect(q.x, q.y - 4.0, q.w, q.h + 4.0);
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(BUTTON), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, GAP);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + INSET, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + INSET, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(GAP);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let h = a.cut_top(TITLE);
    let mut h = rect(h.x, h.y - 2.0, h.w, 24.0);
    if st.screen_day < 0 {
        ui.end_button(&mut h, g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        // The other one stays where it is.
        h.cut_right(30.0);
    }
    ui.end_button(&mut h, g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => mybar_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(GAP);
    a.h += LOOSE;
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 16.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x, r.y, r.w, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 8.0, r.bottom() - 19.0, r.w + 16.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(ITEM), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(ITEM);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| mybar_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::media::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let h = plan_height(p, utc(st));
            let r = a.cut_top(h);
            plan(ui, rect(r.x, r.y, r.w, h - GAP), p);
        }
        sessions(ui, a);
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(WALL + GAP).columns(3, GAP)) {
            let r = rect(r.x, r.y, r.w, WALL);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = mybar_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), mybar_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), title: String::new(), artist: String::new(), cover: None, playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }
}
