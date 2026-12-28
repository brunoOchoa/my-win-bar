//! The panel with all that is open: a map of the screen, and ways to share it.
use super::{BUTTON, CONTROL, GAP, INSET, PAD, SECTION, TITLE};
use crate::desk::Room;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::tile::Tiling;
use smooth_core::{rect, Rect};

const W: f32 = 474.0;
/// The air around the map in its card, and how high the map gets at most: of an upright screen, and of others.
const AIR: f32 = 10.0;
const HIGH: (f32, f32) = (300.0, 236.0);
/// The line under the picture of a window that says what it is.
const LABEL: f32 = 22.0;
const CHIP: f32 = 34.0;
/// The window on the pointer.
pub const CARRIED: (f32, f32) = (168.0, 122.0);

pub fn name(t: Tiling, n: usize) -> &'static str {
    match t {
        Tiling::Whole => tr("Whole"),
        Tiling::Middle => tr("Middle"),
        Tiling::Spotlight => tr("Spotlight"),
        Tiling::Grid => tr("Grid"),
        Tiling::Centre => tr("Centre"),
        Tiling::Columns if n == 2 => tr("Halves"),
        Tiling::Columns => tr("Columns"),
        Tiling::Top => tr("Top"),
        Tiling::Stack => tr("Stack"),
    }
}
pub fn count(st: &State) -> String {
    plural(st.wins.len() as u64, "window", "windows")
}
fn map_size(r: &Room) -> (f32, f32) {
    let (w, h) = (W - PAD * 2.0 - AIR * 2.0, if r.upright() { HIGH.0 } else { HIGH.1 });
    let k = (w / r.area.w).min(h / r.area.h);
    (r.area.w * k, r.area.h * k)
}
/// How large the picture of a way is, and with it the tile it is on.
fn sketch(r: &Room) -> (f32, f32) {
    if r.upright() {
        (34.0, 58.0)
    } else {
        (74.0, 42.0)
    }
}
fn away(st: &State) -> impl Iterator<Item = &smooth_platform::wins::Win> {
    st.wins.iter().filter(|w| w.minimized)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let Some(r) = st.desk.here() else { return (W, 200.0) };
    let rooms = if st.desk.rooms.len() > 1 { CONTROL + GAP } else { 0.0 };
    let chips = if away(st).next().is_some() { SECTION + CHIP } else { 0.0 };
    (W, (PAD * 2.0 + TITLE + rooms + map_size(r).1 + AIR * 2.0 + SECTION + sketch(r).1 + 42.0 + chips).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    super::widgets::title(ui, &mut a, tr("Open windows"), &count(st));
    let Some(room) = d.here() else { return };
    if d.rooms.len() > 1 {
        rooms(ui, a.cut_top(CONTROL), room);
        a.cut_top(GAP);
    }
    let (w, h) = map_size(room);
    let card = a.cut_top(h + AIR * 2.0);
    ui.card(card);
    map(ui, card.center(w, h), room);

    let n = d.movable(room.id).len();
    let mut row = a.cut_top(SECTION);
    if !d.back.is_empty() {
        let w = ui.p.measure(tr("Undo"), 12.0, 600) + 44.0;
        let r = row.cut_right(w);
        ui.button(r.center(w, BUTTON), Some(g::UNDO), tr("Undo"), Kind::Normal, Act::TileBack);
    } else if n > 1 {
        let hint = if d.rooms.len() > 1 { tr("Drag onto another to swap, or onto a screen to move") } else { tr("Drag one onto another to swap them") };
        let w = ui.p.measure(hint, 11.5, 400) + 4.0;
        ui.right(hint, row.cut_right(w.min(row.w - 90.0)), 11.5, 400, c.dim);
    }
    ui.text(tr("Arrange"), row, 12.5, 600, c.dim);
    let (sw, sh) = sketch(room);
    let tiles = a.cut_top(sh + 42.0);
    let options = Tiling::options(n, room.upright());
    if options.is_empty() {
        ui.card(tiles);
        ui.center(tr("No window here to arrange"), tiles, 12.5, 400, c.dim);
    }
    let now = d.tiled.get(&room.id).map(|t| t.how);
    for (t, r) in options.iter().zip(tiles.columns(options.len().max(1), GAP)) {
        let on = now == Some(*t);
        // As in quick settings: on clear glass what is on is white.
        let (back, ink, win) = if ui.clear() { (c.text, c.solid, c.accent.mix(c.solid, 0.15)) } else { (c.accent, c.on_accent, c.on_accent) };
        if on {
            ui.p.fill(r, 20.0, back);
        } else {
            ui.plate(r, 20.0, c.card);
        }
        let all = rect(r.cx() - sw / 2.0, r.y + 11.0, sw, sh);
        for s in t.slots(n, room.upright()) {
            let q = rect(all.x + s.x * (sw + 2.0), all.y + s.y * (sh + 2.0), s.w * (sw + 2.0) - 2.0, s.h * (sh + 2.0) - 2.0);
            ui.p.fill(q, 2.5, if on { win } else { c.text.alpha(0.34) });
        }
        ui.center(name(*t, n), rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 11.5, if on { 600 } else { 400 }, if on { ink } else { c.dim });
        ui.spot(r, name(*t, n), 20.0, Act::Tile(room.id, *t)).role = Role::Radio(on);
    }
    if away(st).next().is_some() {
        ui.section(&mut a, tr("Minimised"));
        chips(ui, a.cut_top(CHIP));
    }
}

fn rooms(ui: &mut Ui, r: Rect, now: &Room) {
    let (st, c) = (ui.st, ui.c);
    let all = &st.desk.rooms;
    ui.p.fill(r, r.h / 2.0, c.well);
    for (room, cell) in all.iter().zip(r.inset(3.0, 3.0).columns(all.len(), 3.0)) {
        let on = room.id == now.id;
        if on {
            ui.p.fill(cell, cell.h / 2.0, c.raised);
        }
        if st.desk.into == Some(room.id) {
            ui.p.fill(cell, cell.h / 2.0, c.accent.alpha(0.25));
            ui.p.stroke(cell, cell.h / 2.0, 2.0, c.accent);
        }
        let n = st.desk.stands.iter().filter(|s| s.room == room.id).count().to_string();
        let (weight, col) = if on { (600, c.text) } else { (400, c.dim) };
        let (w, h) = if room.upright() { (8.0, 14.0) } else { (16.0, 10.0) };
        let words = ui.p.measure(&room.name, 12.5, weight);
        let mut q = cell.center((w + 7.0 + words + 6.0 + ui.p.measure(&n, 12.5, 400) + 2.0).min(cell.w - 10.0), cell.h);
        ui.p.stroke(q.cut_left(w).center(w, h), 2.5, 1.3, col);
        q.cut_left(7.0);
        ui.text(&room.name, q.cut_left(words + 1.0), 12.5, weight, col);
        q.cut_left(5.0);
        ui.text(&n, q, 12.5, 400, c.dim);
        let s = ui.spot(cell, &room.name, cell.h / 2.0, Act::Room(room.id));
        s.role = Role::Radio(on);
        s.detail = n;
    }
}

/// The part of two places that they share.
fn shared(a: Rect, b: Rect) -> Option<Rect> {
    let (l, t) = (a.x.max(b.x), a.y.max(b.y));
    let (r, u) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (r - l > 1.0 && u - t > 1.0).then(|| rect(l, t, r - l, u - t))
}
/// The windows of a screen on its map, the front one first.
fn cells(st: &State, room: &Room, at: Rect) -> Vec<(isize, Rect)> {
    let k = at.w / room.area.w;
    let of = |r: Rect| rect(at.x + (r.x - room.area.x) * k, at.y + (r.y - room.area.y) * k, r.w * k, r.h * k);
    let now = |s: &crate::desk::Stand| st.desk.slide.as_ref().and_then(|w| w.now(s.hwnd)).unwrap_or(s.at);
    st.desk.stands.iter().filter(|s| s.room == room.id).filter_map(|s| Some((s.hwnd, shared(of(now(s)), at)?.inset(1.5, 1.5)))).filter(|c| c.1.w > 6.0 && c.1.h > 6.0).collect()
}
fn map(ui: &mut Ui, at: Rect, room: &Room) {
    let (st, c) = (ui.st, ui.c);
    let all = cells(st, room, at);
    for (i, (h, r)) in all.iter().enumerate().rev() {
        let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { continue };
        let app = st.owner.get(h).cloned().unwrap_or_default();
        let q = (r.h.min(r.w) / 2.0).min(9.0);
        let carried = st.desk.swap.is_some_and(|s| s.0 == *h);
        let target = st.desk.swap.is_some_and(|s| s.1 == Some(*h));
        let moves = st.desk.stands.iter().any(|s| s.hwnd == *h && s.moves);
        ui.p.fill(*r, q, c.solid.alpha(if carried { 0.25 } else { 1.0 }));
        ui.p.stroke(*r, q, 1.0, c.text.alpha(0.14));
        // Live pictures lie above all we paint, so only what nothing lies on can have one.
        let free = all[..i].iter().all(|o| shared(o.1, *r).is_none());
        let label = r.h >= 54.0 && r.w >= 56.0;
        if carried {
            // It is on the pointer.
        } else if free && label {
            let mut line = rect(r.x + 7.0, r.bottom() - LABEL, r.w - 12.0, LABEL);
            ui.picture(&IconRef::App(app.clone()), line.cut_left(14.0).center(14.0, 14.0));
            line.cut_left(6.0);
            ui.text(&st.app_name(&app), line, 11.0, 600, if moves { c.text } else { c.dim });
            let view = rect(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - LABEL - 5.0);
            if st.desk.swap.is_none() && st.desk.slide.is_none() {
                ui.out.thumbs.push((*h, view));
            } else {
                // A live picture would lie above the window on the pointer, and it blinks when its size changes.
                let s = (view.h * 0.6).min(32.0);
                ui.picture(&IconRef::App(app.clone()), view.center(s, s));
            }
        } else {
            // In the corner where a title is: of windows that lie on each other that is what is seen first.
            let s = (r.h.min(r.w) * 0.6).min(16.0);
            let mut line = rect(r.x + 6.0, r.y + 5.0, r.w - 12.0, s);
            ui.picture(&IconRef::App(app.clone()), line.cut_left(s));
            line.cut_left(6.0);
            if line.w > 30.0 {
                ui.text(&st.app_name(&app), line, 11.0, 600, c.dim);
            }
        }
        if target {
            ui.p.stroke(r.inset(-1.0, -1.0), q + 1.0, 2.0, c.accent);
        }
        let s = ui.spot(*r, &w.title, q, Act::Window(*h));
        s.role = Role::Radio(*h == st.active);
        s.tip = Some(w.title.clone());
    }
    if all.is_empty() {
        ui.center(tr("Nothing is open here"), at, 12.5, 400, c.dim);
    }
}

fn chips(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all: Vec<_> = away(st).collect();
    for (i, w) in all.iter().enumerate() {
        let app = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
        let name = st.app_name(&app);
        let width = INSET * 2.0 - 4.0 + 18.0 + 7.0 + ui.p.measure(&name, 12.5, 600).min(110.0) + 1.0;
        let rest = all.len() - i - 1;
        // Room for how many more there are, if there are.
        if width + if rest > 0 { 40.0 } else { 0.0 } > a.w {
            ui.text(&format!("+{}", rest + 1), a, 12.5, 600, c.dim);
            break;
        }
        let r = a.cut_left(width);
        a.cut_left(GAP);
        ui.plate(r, r.h / 2.0, c.card);
        let mut q = r.inset(INSET - 2.0, 0.0);
        ui.picture(&IconRef::App(app), q.cut_left(18.0).center(18.0, 18.0));
        q.cut_left(7.0);
        ui.text(&name, q, 12.5, 600, c.text);
        let s = ui.spot(r, &w.title, r.h / 2.0, Act::Bring(w.hwnd));
        s.tip = Some(w.title.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::Stand;

    #[test]
    fn the_map_keeps_to_its_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let area = rect(-1080.0, -760.0, 1080.0, 1920.0);
        let room = Room { id: 3, name: "Left".into(), area, work: area, scale: 1.0 };
        let (w, h) = map_size(&room);
        assert!((w / h - 1080.0 / 1920.0).abs() < 0.001 && h <= HIGH.0);
        // Maximised it hangs over the edges; one on another screen is not here.
        st.desk.stands = vec![Stand { hwnd: 1, room: 3, at: area.inset(-8.0, -8.0), moves: true }, Stand { hwnd: 2, room: 1, at: rect(0.0, 0.0, 500.0, 500.0), moves: true }];
        let at = rect(10.0, 20.0, w, h);
        let v = cells(&st, &room, at);
        assert_eq!(v.len(), 1);
        assert!(v[0].1.x >= at.x && v[0].1.y >= at.y && v[0].1.right() <= at.right() && v[0].1.bottom() <= at.bottom());
    }
}
