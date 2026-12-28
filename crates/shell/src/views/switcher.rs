//! Alt+Tab: the windows themselves go round in front of the desktop. What is drawn here is only the pill below
//! them, which says what is in front; the pictures belong to `smooth_compose::reel`.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::reel::Card;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const NAME: f32 = 42.0;
const DOTS: f32 = 16.0;
const FILTER: f32 = 34.0;
/// With more windows than that a number says where one is.
const MOST: usize = 12;
/// How many can be seen on each side of the one in front. One more waits behind them, out of sight.
const SIDE: isize = 2;

/// The most a window in front takes up.
fn stage(ctx: Ctx) -> (f32, f32) {
    let w = (ctx.w * 0.4).min(ctx.h * 0.52 * 1.6).min(1100.0);
    (w, w / 1.6)
}
fn middle(ctx: Ctx) -> (f32, f32) {
    (ctx.w / 2.0, (ctx.h * 0.45).round())
}

/// How far the `i`th of `n` is from the chosen one on the shorter way round.
fn steps(i: usize, chosen: usize, n: usize) -> isize {
    let d = (i as isize - chosen as isize).rem_euclid(n.max(1) as isize);
    if d * 2 > n as isize {
        d - n as isize
    } else {
        d
    }
}

/// Where the windows go, in units of the interface, from the front to the back.
pub fn cards(st: &State, ctx: Ctx) -> Vec<Card> {
    let (n, (w, h), (x, y)) = (st.switch.len(), stage(ctx), middle(ctx));
    let mut all: Vec<(isize, isize)> = st.switch.iter().enumerate().map(|(i, hwnd)| (steps(i, st.selected, n), *hwnd)).filter(|c| c.0.abs() <= SIDE + 1).collect();
    all.sort_by_key(|c| (c.0.abs(), c.0 < 0));
    let place = |(d, source): (isize, isize)| {
        let (off, scale, dim, seen) = match d.abs() {
            0 => (0.0, 1.0, 0.0, 1.0),
            1 => (0.62, 0.74, 0.3, 1.0),
            2 => (0.87, 0.57, 0.5, 1.0),
            _ => (0.98, 0.45, 0.6, 0.0),
        };
        let size = st.shots.get(&source).map_or((w, h), |s| {
            let k = (w / s.0).min(h / s.1).min(1.0);
            ((s.0 * k).max(80.0), (s.1 * k).max(50.0))
        });
        Card { source, at: (x + off * w * d.signum() as f32, y), size, scale, dim, seen }
    };
    all.into_iter().map(place).collect()
}

/// The pill goes below the windows.
pub fn place(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), (middle(ctx).1 + stage(ctx).1 / 2.0 + 28.0).round(), s.0, s.1)
}

/// The app in front, and what its title says besides.
fn words(st: &State) -> Option<(isize, String, String, String)> {
    let h = *st.switch.get(st.selected)?;
    let id = st.owner.get(&h).cloned().unwrap_or_default();
    let title = st.wins.iter().find(|w| w.hwnd == h).map_or("", |w| w.title.as_str());
    let app = if id.is_empty() { title.to_string() } else { st.app_name(&id) };
    let rest = title.strip_suffix(app.as_str()).unwrap_or(title).trim_end_matches([' ', '-', '–', '—', '|']).to_string();
    Some((h, id, app.clone(), if rest == app { String::new() } else { rest }))
}
fn widths(sh: &Shared, app: &str, rest: &str) -> (f32, f32) {
    let w = |t: &str, weight, most: f32| if t.is_empty() { 0.0 } else { (sh.measure(t, 13.5, weight, None).0 + 2.0).ceil().min(most) };
    (w(app, 600, 260.0), w(rest, 400, 280.0))
}
fn dots(n: usize) -> f32 {
    if n < 2 {
        0.0
    } else {
        DOTS
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { FILTER };
    let Some((_, _, app, rest)) = words(st) else { return (240.0, NAME + filter) };
    let (a, b) = widths(sh, &app, &rest);
    let w = PAD * 2.0 + 30.0 + a + if b > 0.0 { 10.0 + b } else { 0.0 };
    (w.max(if filter > 0.0 { 260.0 } else { 190.0 }).min(ctx.w - 24.0), NAME + dots(st.switch.len()) + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let here = place(ui.ctx, (a.w, a.h));
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(FILTER).inset(PAD, 0.0);
        f.y += 4.0;
        ui.p.icon(g::SEARCH, f.cut_left(26.0), 13.0, c.dim);
        ui.edit(f, Field::Filter, "", 13.5);
    }
    let Some((hwnd, id, app, rest)) = words(st) else {
        return ui.center(tr("No windows"), a, 13.5, 600, c.dim);
    };
    let row = a.cut_top(NAME);
    let (w, more) = widths(ui.p.shared(), &app, &rest);
    let all = 30.0 + w + if more > 0.0 { 10.0 + more } else { 0.0 };
    let mut r = rect((row.cx() - all / 2.0).max(PAD), row.y + 3.0, all.min(row.w - 2.0 * PAD), row.h - 3.0);
    // The icon and the words belong to their window: they come and go with it.
    let picture = match st.icon(&id) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(app.clone()),
    };
    ui.out.sprites.push(Sprite { key: format!("i{hwnd}"), r: r.cut_left(20.0).center(20.0, 20.0), draw: picture, magnify: false });
    r.cut_left(10.0);
    ui.out.sprites.push(Sprite { key: format!("w{hwnd}"), r, draw: Drawn::Words(app, w, rest), magnify: false });

    let n = st.switch.len();
    if n > MOST {
        ui.center(&format!("{} / {n}", st.selected + 1), a, 11.0, 600, c.faint);
    } else if n > 1 {
        let (small, long, gap) = (6.0, 20.0, 6.0);
        let mut x = a.cx() - ((n - 1) as f32 * (small + gap) + long) / 2.0;
        for i in 0..n {
            let on = i == st.selected;
            let w = if on { long } else { small };
            ui.out.sprites.push(Sprite { key: format!("d{i}"), r: rect(x, a.y - 1.0, w, small), draw: Drawn::Dot(if on { c.accent } else { c.faint }), magnify: false });
            x += w + gap;
        }
    }

    // The windows can be clicked. They lie outside this glass, those at the back first.
    for card in cards(st, ui.ctx).iter().rev().filter(|c| c.seen > 0.0) {
        let (w, h) = (card.size.0 * card.scale, card.size.1 * card.scale);
        let r = rect(card.at.0 - w / 2.0 - here.x, card.at.1 - h / 2.0 - here.y, w, h);
        let title = st.wins.iter().find(|w| w.hwnd == card.source).map_or("", |w| w.title.as_str());
        let s = ui.spot(r, title, 0.0, Act::Window(card.source));
        s.role = Role::Radio(card.source == hwnd);
        s.glow = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(n: isize) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for hwnd in 1..=n {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: hwnd % 2 == 0, monitor: 0 });
            st.switch.push(hwnd);
        }
        st
    }
    const SCREENS: [(f32, f32); 5] = [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0), (3440.0, 1440.0)];

    #[test]
    fn the_shorter_way_round() {
        let all = |chosen, n| (0..n).map(|i| steps(i, chosen, n)).collect::<Vec<_>>();
        assert_eq!(all(0, 1), [0]);
        assert_eq!(all(0, 2), [0, 1]);
        assert_eq!(all(1, 4), [-1, 0, 1, 2]);
        assert_eq!(all(0, 5), [0, 1, 2, -2, -1]);
        assert_eq!(all(6, 7), [1, 2, 3, -3, -2, -1, 0]);
    }
    #[test]
    fn the_chosen_one_is_in_front_and_all_that_is_seen_is_on_the_screen() {
        for (w, h) in SCREENS {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..15 {
                let mut st = state(n);
                st.shots.insert(1, (5000.0, 900.0));
                st.shots.insert(2, (300.0, 1400.0));
                for i in 0..n as usize {
                    st.selected = i;
                    let v = cards(&st, ctx);
                    assert_eq!(v[0].source, st.switch[i]);
                    assert!(v.len() <= 7 && v.windows(2).all(|c| c[0].scale >= c[1].scale));
                    for c in v.iter().filter(|c| c.seen > 0.0) {
                        let half = c.size.0 * c.scale / 2.0;
                        assert!(c.at.0 - half >= 0.0 && c.at.0 + half <= w, "{n} windows on {w}x{h}: {c:?}");
                    }
                    assert!(place(ctx, (300.0, NAME + DOTS + FILTER)).bottom() < h);
                }
            }
        }
    }
    #[test]
    fn a_small_window_is_not_blown_up() {
        let mut st = state(1);
        st.shots.insert(1, (320.0, 400.0));
        assert_eq!(cards(&st, Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 })[0].size, (320.0, 400.0));
    }
}
