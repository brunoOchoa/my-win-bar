//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Theme;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
use super::{BUTTON, CONTROL, FIELD, GAP, INSET, PAD, SECTION, TITLE};
/// The four wide places, the eight small ones, and the sliders.
const WIDE: f32 = 62.0;
const SMALL: f32 = 66.0;
const THICK: f32 = 38.0;
const TRAY: f32 = 42.0;
const APP: f32 = 56.0;
const TRAY_COLS: usize = 8;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            let n = tray(st).len().div_ceil(TRAY_COLS) as f32;
            PAD * 2.0 + 2.0 * (WIDE + GAP) + sliders * (THICK + GAP) + 2.0 * (SMALL + GAP) + if n > 0.0 { SECTION - GAP + n * TRAY + GAP } else { 0.0 } + BUTTON
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + TITLE + list(tray(st).len().max(1))).min(500.0),
        Quick::Sound => (PAD * 2.0 + TITLE + sound_height(st)).min(760.0),
        Quick::Power => PAD * 2.0 + TITLE + if st.battery.is_some() { 64.0 } else { 0.0 } + if st.mode.is_some() { SECTION + CONTROL } else { 0.0 } + SECTION + list(st.plans.len()) + GAP + BUTTON,
    };
    (W, h.min(ctx.h - 24.0))
}

/// So many rows with their gaps.
fn list(n: usize) -> f32 {
    n as f32 * (CONTROL + GAP) - GAP
}
fn sound_height(st: &State) -> f32 {
    SECTION + list(st.sound.devices.len()) + SECTION + session_height(st)
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, list(n)));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, sound_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let h = a.cut_top(TITLE);
    let mut h = rect(h.x, h.y - 2.0, h.w, 24.0);
    ui.icon_button(rect(h.x - 7.5, h.cy() - 15.0, 30.0, 30.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(24.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(42.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    // On clear glass these are pieces of glass of their own, and what is on is white.
    let clear = ui.clear();
    let round = if clear { r.h / 2.0 } else { super::CARD };
    ui.edge(r, round);
    // The colour comes from where the icon is.
    let from = (11.0 + 18.0, r.h / 2.0);
    ui.out.pieces.push(Piece { fill: Some(Fill { on, radius: round, cols: [c.card, c.accent.alpha(0.2)], from }), ..Piece::new(format!("wide:{title}"), r) });
    let s = ui.spot(r, &format!("{title}: {sub}"), round, act);
    s.role = Role::Toggle(on);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.fill(
        i,
        18.0,
        if on && clear {
            c.text
        } else if on {
            c.accent
        } else {
            c.track
        },
    );
    ui.p.icon(
        glyph,
        i,
        16.0,
        if on && clear {
            c.solid
        } else if on {
            c.on_accent
        } else {
            c.text
        },
    );
    a.cut_left(10.0);
    if let Some(m) = more {
        // A circle, as the one the icon is in: anything larger would run over the round end.
        let b = a.cut_right(30.0).center(30.0, 30.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(b, &format!("{title}: {}", tr("more")), 15.0, m);
        a.cut_right(2.0);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

/// Where the icon of a small place is, seen from its corner.
const SIGN: f32 = 21.0;
fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>) {
    let c = ui.c;
    let lit = on == Some(true);
    let ink = if ui.clear() { c.solid } else { c.on_accent };
    if !lit {
        ui.edge(r, 20.0);
    }
    ui.p.icon(glyph, rect(r.x, r.y + SIGN - 12.0, r.w, 24.0), 17.0, if lit { ink } else { c.text });
    ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { ink } else { c.dim });
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let row = a.cut_top(WIDE).columns(2, GAP);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    wide(ui, row[1], g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(GAP);
    let row = a.cut_top(WIDE).columns(2, GAP);
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    wide(
        ui,
        row[0],
        if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        tr("Sound"),
        out.map_or(tr("No output"), |d| &d.name),
        !st.sound.muted && out.is_some(),
        Act::Mute,
        Some(Act::Open(What::Quick(Quick::Sound))),
    );
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    wide(ui, row[1], if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, Act::Open(What::Quick(Quick::Power)), Some(Act::Open(What::Quick(Quick::Power))));
    a.cut_top(GAP);
    if let Some(s) = brightness(st, ui.ctx) {
        ui.slider(a.cut_top(THICK), s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(GAP);
    }
    let mut volume = a.cut_top(THICK);
    let button = volume.cut_right(THICK);
    volume.cut_right(GAP);
    ui.slider(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(GAP);

    let label = tr("Volume mixer");
    ui.plate(button, THICK / 2.0, c.card);
    let toggle = ui.spot(button, label, THICK / 2.0, Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);
    toggle.tip = Some(label.into());
    ui.out.sprites.push(Sprite { key: "mixer".into(), r: button.center(30.0, 30.0), draw: Drawn::Arrow(st.mixer), magnify: false });

    // Use the tile area so the volume control and the tray stay under the pointer.
    let tiles = a.cut_top(2.0 * SMALL + GAP);
    ui.out.body = Some((tiles, if st.mixer { SECTION - GAP + session_height(st) } else { tiles.h }));
    a.cut_top(GAP);
    let icons = tray(st);
    if !icons.is_empty() {
        let mut heading = a.cut_top(SECTION - GAP);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 12.0, 600) + 44.0;
        ui.button(heading.cut_right(width).center(width, BUTTON), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(TRAY).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
        a.cut_top(GAP);
    }
    let mut foot = a.cut_top(BUTTON);
    ui.end_button(&mut foot, g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.end_button(&mut foot, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.end_button(&mut foot, g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(st: &State) -> [(char, &'static str, Option<bool>, Act); 8] {
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let (name, next) = match st.cfg.look.theme {
        Theme::Liquid => (tr("Liquid"), Theme::Dark),
        Theme::Black => (tr("Black"), Theme::Light),
        Theme::Dark => (tr("Smoked"), Theme::Black),
        Theme::Light => (tr("Light"), Theme::Liquid),
    };
    [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        // From one theme to the next.
        (g::BRUSH, name, Some(st.pal.dark), Act::Set(Rc::new(move |c| c.look.theme = next))),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ]
}
/// Eight small places. Each is a piece of its own, as they make way for the volumes.
fn tiles(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    let back = if ui.clear() { c.text } else { c.accent };
    let mut it = shortcuts(ui.st).into_iter().enumerate();
    for _ in 0..2 {
        for r in a.cut_top(SMALL).columns(4, GAP) {
            let Some((i, (_, label, on, act))) = it.next() else { return };
            let fill = Fill { on: on == Some(true), radius: 20.0, cols: [c.card, back], from: (r.w / 2.0, SIGN) };
            ui.out.pieces.push(Piece { fill: Some(fill), ..Piece::new(format!("tile:{i}"), r) });
            let s = ui.spot(r, label, 20.0, act);
            if let Some(v) = on {
                s.role = Role::Toggle(v);
            }
        }
        a.cut_top(GAP);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(BUTTON);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(GAP);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(GAP);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, BUTTON), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(BUTTON);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(GAP);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        ui.card(r);
        r = r.inset(INSET, 0.0);
        let ring = r.cut_left(36.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.section(&mut a, tr("Mode"));
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(CONTROL), &items);
    }
    ui.section(&mut a, tr("Plan"));
    for p in &st.plans {
        choice(ui, a.cut_top(CONTROL), &p.name, p.active, Act::Plan(p.id));
        a.cut_top(GAP);
    }
    ui.button(a.cut_top(BUTTON), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.plate(r, FIELD, if on { c.accent.alpha(0.24) } else { c.card });
    let mut a = r.inset(INSET, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(13.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, FIELD, act).role = Role::Radio(on);
}

/// One of the outputs. The colour of the chosen one lies below, the sign on it: both move by themselves.
fn output(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    ui.plate(r, FIELD, ui.c.card);
    let mut a = r.inset(INSET, 0.0);
    if on {
        ui.out.flow = Some((r, FIELD));
        ui.out.pieces.push(Piece::new(CHOSEN.into(), a.cut_right(16.0).center(16.0, 16.0)));
    }
    ui.text(label, a, 13.0, 500, ui.c.text);
    ui.spot(r, label, FIELD, act).role = Role::Radio(on);
}
const CHOSEN: &str = "chosen";
const SILENCE: &str = "silence";
const MIXER: &str = "mixer";

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(CONTROL);
                a.cut_top(GAP);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.plate(r, FIELD, c.card);
                // As far from the end as from above and below.
                ui.toggle(r, 6.0, FIELD, on, &label, toggle_pin(key));
                let mut row = r.inset(INSET, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(46.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, FIELD, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(INSET, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 5.0);
                    ui.button(f.cut_right(90.0).center(90.0, BUTTON), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(GAP);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(INSET, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.section(&mut a, tr("Play through"));
            for (i, d) in st.sound.devices.iter().enumerate() {
                if i > 0 {
                    a.cut_top(GAP);
                }
                output(ui, a.cut_top(CONTROL), &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            ui.section(&mut a, tr("Apps"));
            sessions(ui, a);
        }
        Quick::Main if st.mixer => {
            ui.out.pieces.push(Piece::new(MIXER.into(), a.cut_top(SECTION - GAP)));
            sessions(ui, a);
        }
        Quick::Main => tiles(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * APP
}

fn app(st: &State, s: &smooth_platform::audio::Session) -> String {
    if s.exe.is_empty() {
        tr("System sounds").to_string()
    } else {
        st.app_name(&s.exe)
    }
}
/// The parts of a row: the picture, what is written, and the line, all seen from its corner.
fn row(w: f32) -> (Rect, Rect, Rect) {
    let mut r = rect(0.0, 2.0, w, APP - 4.0);
    let i = r.cut_left(32.0).center(30.0, 30.0);
    r.cut_left(12.0);
    (i, r.cut_top(24.0), r.cut_top(18.0))
}
fn sessions(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    if st.sound.sessions.is_empty() {
        ui.out.pieces.push(Piece::new(SILENCE.into(), a.cut_top(CONTROL)));
    }
    for s in &st.sound.sessions {
        let r = a.cut_top(APP);
        let (i, _, line) = row(r.w);
        let name = app(st, s);
        ui.spot(i.offset(r.x, r.y), &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        let v = if s.muted { 0.0 } else { s.volume };
        let x = ui.spot(line.offset(r.x, r.y), &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        x.role = Role::Slider;
        x.glow = None;
        x.value = v;
        ui.out.pieces.push(Piece { level: Some((tube(line), v)), ..Piece::new(format!("app:{}", s.exe), r) });
    }
}
fn tube(line: Rect) -> Rect {
    rect(line.x, line.cy() - LEVEL / 2.0, line.w, LEVEL)
}
pub fn piece(ui: &mut Ui, key: &str) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    match key {
        CHOSEN => ui.p.icon(g::CHECK, a, 13.0, c.accent),
        SILENCE => ui.text(tr("Nothing is playing"), a, 13.0, 400, c.faint),
        MIXER => ui.text(tr("Volume mixer"), a, 12.5, 600, c.dim),
        _ => {
            if let Some(i) = key.strip_prefix("tile:").and_then(|i| i.parse::<usize>().ok()) {
                let (glyph, label, on, _) = &shortcuts(st)[i];
                return small(ui, a, *glyph, label, *on);
            }
            let Some(s) = key.strip_prefix("app:").and_then(|e| st.sound.sessions.iter().find(|s| s.exe == e)) else { return };
            let (i, mut top, _) = row(a.w);
            if s.exe.is_empty() {
                ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
            } else {
                ui.picture(&IconRef::App(s.exe.clone()), i);
            }
            ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
            ui.text(&app(st, s), top, 12.5, 600, c.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
