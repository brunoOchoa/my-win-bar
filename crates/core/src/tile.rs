//! Ways to share a screen among its open windows.
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tiling {
    /// One window over everything, or a good deal of it.
    Whole,
    Middle,
    /// A large one, and the others beside it.
    Spotlight,
    Grid,
    /// A large one in the middle, the others on both sides.
    Centre,
    Columns,
    /// The same for screens that stand upright: a large one with the others under it, and all below each other.
    Top,
    Stack,
}

/// A place on the way from `a` to `b`, `t` from 0 to 1: off at once, and a soft landing.
pub fn between(a: Rect, b: Rect, t: f32) -> Rect {
    let k = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4);
    let mid = |a: f32, b: f32| a + (b - a) * k;
    // By its edges, so that windows side by side stay side by side.
    let (x, y) = (mid(a.x, b.x), mid(a.y, b.y));
    rect(x, y, mid(a.right(), b.right()) - x, mid(a.bottom(), b.bottom()) - y)
}

/// Beside a large one no more than this many lie below each other.
const PILE: usize = 4;

impl Tiling {
    /// Those worth choosing from for `n` windows, the best first.
    pub fn options(n: usize, upright: bool) -> &'static [Tiling] {
        use Tiling::*;
        match (n, upright) {
            (0, _) => &[],
            (1, _) => &[Whole, Middle],
            (2, false) => &[Columns, Spotlight],
            (3, false) => &[Spotlight, Centre, Columns],
            (4, false) => &[Spotlight, Grid, Centre, Columns],
            (5..=7, false) => &[Spotlight, Grid, Centre],
            (_, false) => &[Spotlight, Grid],
            (2, true) => &[Stack, Top],
            (3 | 4, true) => &[Top, Stack, Grid],
            (_, true) => &[Top, Grid],
        }
    }
    /// The same way with another number of windows, or else the best one for them.
    pub fn keep(self, n: usize, upright: bool) -> Option<Tiling> {
        let all = Self::options(n, upright);
        all.iter().find(|t| **t == self).or(all.first()).copied()
    }
    /// The one after this among them, the first when this is none of them.
    pub fn next(now: Option<Tiling>, n: usize, upright: bool) -> Option<Tiling> {
        let all = Tiling::options(n, upright);
        let at = now.and_then(|t| all.iter().position(|a| *a == t)).map_or(0, |i| i + 1);
        all.get(at % all.len().max(1)).copied()
    }

    /// Where each of `n` windows goes, as parts of the screen from 0 to 1. The first place is the best one.
    pub fn slots(self, n: usize, upright: bool) -> Vec<Rect> {
        if n == 0 {
            return vec![];
        }
        let all = rect(0.0, 0.0, 1.0, 1.0);
        match self {
            Tiling::Middle if n == 1 => vec![rect(0.17, 0.07, 0.66, 0.86)],
            Tiling::Whole | Tiling::Middle => vec![all; n],
            Tiling::Columns => split(all, n, true),
            Tiling::Stack => split(all, n, false),
            Tiling::Grid => {
                // Rather more columns on a wide screen, rather more rows on an upright one.
                let long = (n as f32).sqrt().ceil() as usize;
                let rows = if upright { long } else { n.div_ceil(long) };
                let cols = n.div_ceil(rows);
                split(all, rows, false).into_iter().enumerate().flat_map(|(i, r)| split(r, cols.min(n.saturating_sub(i * cols)), true)).collect()
            }
            _ if n == 1 => vec![all],
            Tiling::Spotlight => {
                let side = n - 1;
                let big = if side > PILE { 0.5 } else { 0.62 };
                let mut v = vec![rect(0.0, 0.0, big, 1.0)];
                v.extend(piles(rect(big, 0.0, 1.0 - big, 1.0), side, true));
                v
            }
            Tiling::Top => {
                let mut v = vec![rect(0.0, 0.0, 1.0, 0.55)];
                v.extend(piles(rect(0.0, 0.55, 1.0, 0.45), n - 1, false));
                v
            }
            Tiling::Centre => {
                let left = (n - 1) / 2;
                let mut v = vec![rect(if left > 0 { 0.25 } else { 0.0 }, 0.0, if left > 0 { 0.5 } else { 0.75 }, 1.0)];
                v.extend(split(rect(0.0, 0.0, 0.25, 1.0), left, false));
                v.extend(split(rect(0.75, 0.0, 0.25, 1.0), n - 1 - left, false));
                v
            }
        }
    }
}

/// Cut into `n` equal parts, beside each other or below each other.
fn split(r: Rect, n: usize, beside: bool) -> Vec<Rect> {
    let k = 1.0 / n.max(1) as f32;
    (0..n).map(|i| if beside { rect(r.x + r.w * k * i as f32, r.y, r.w * k, r.h) } else { rect(r.x, r.y + r.h * k * i as f32, r.w, r.h * k) }).collect()
}
/// The places beside a large one: one pile, or more when it would get too high. `tall`: it stands upright.
fn piles(r: Rect, n: usize, tall: bool) -> Vec<Rect> {
    let most = if tall { PILE } else { 2 };
    let k = n.div_ceil(most).max(1);
    let mut left = n;
    split(r, k, tall)
        .into_iter()
        .enumerate()
        .flat_map(|(i, p)| {
            let here = left.div_ceil(k - i);
            left -= here;
            split(p, here, !tall)
        })
        .collect()
}

/// A part of the screen in pixels of the desktop, with `gap` between the windows and around them.
pub fn place(slot: Rect, work: Rect, gap: f32) -> Rect {
    let x = |v: f32| (work.x + gap + v * (work.w - gap)).round();
    let y = |v: f32| (work.y + gap + v * (work.h - gap)).round();
    let (l, t) = (x(slot.x), y(slot.y));
    rect(l, t, x(slot.right()) - gap - l, y(slot.bottom()) - gap - t)
}

/// A window that would not become as small as its place: it stays on the screen all the same.
pub fn within(r: Rect, work: Rect) -> Rect {
    let fit = |at: f32, size: f32, from: f32, room: f32| at.min(from + room - size).max(from);
    rect(fit(r.x, r.w, work.x, work.w), fit(r.y, r.h, work.y, work.h), r.w, r.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbours_stay_together_on_their_way() {
        let (a, b) = (rect(0.0, 0.0, 100.0, 80.0), rect(0.0, 0.0, 300.0, 80.0));
        let (c, d) = (rect(100.0, 0.0, 300.0, 80.0), rect(300.0, 0.0, 100.0, 80.0));
        for t in [0.0, 0.3, 0.7, 1.0] {
            assert!((between(a, b, t).right() - between(c, d, t).x).abs() < 0.01);
        }
        assert_eq!((between(a, b, 0.0), between(a, b, 1.0)), (a, b));
    }
    const WORK: Rect = Rect { x: -1080.0, y: -760.0, w: 1080.0, h: 1860.0 };

    fn all() -> impl Iterator<Item = (Tiling, usize, bool)> {
        (1..=12).flat_map(|n| [false, true].into_iter().flat_map(move |u| Tiling::options(n, u).iter().map(move |t| (*t, n, u))))
    }
    #[test]
    fn every_window_has_a_place_of_its_own() {
        for (t, n, u) in all() {
            let v: Vec<Rect> = t.slots(n, u).into_iter().map(|s| place(s, WORK, 8.0)).collect();
            assert_eq!(v.len(), n, "{t:?} {n} {u}");
            for (i, a) in v.iter().enumerate() {
                assert!(a.w > 60.0 && a.h > 60.0, "{t:?} {n} {u} {a:?}");
                assert!(a.x >= WORK.x + 8.0 && a.y >= WORK.y + 8.0 && a.right() <= WORK.right() - 8.0 && a.bottom() <= WORK.bottom() - 8.0, "{t:?} {n} {a:?}");
                for b in &v[i + 1..] {
                    // At least the gap between two of them, give or take the rounding.
                    let apart = (b.x - a.right()).max(a.x - b.right()).max(b.y - a.bottom()).max(a.y - b.bottom());
                    assert!(apart >= 7.0, "{t:?} {n} {u} {a:?} {b:?}");
                }
            }
        }
    }
    #[test]
    fn nothing_is_left_empty() {
        for (t, n, u) in all().filter(|a| a.0 != Tiling::Middle) {
            let sum: f32 = t.slots(n, u).iter().map(|r| r.w * r.h).sum();
            assert!((sum - 1.0).abs() < 0.001, "{t:?} {n} {u} {sum}");
        }
    }
    #[test]
    fn the_first_place_is_the_largest() {
        for (t, n, u) in all().filter(|a| matches!(a.0, Tiling::Spotlight | Tiling::Centre | Tiling::Top)) {
            let v = t.slots(n, u);
            assert!(v.iter().all(|r| r.w * r.h <= v[0].w * v[0].h + 0.001), "{t:?} {n} {v:?}");
        }
    }
    #[test]
    fn the_shortcut_goes_round() {
        let mut now = None;
        let seen: Vec<_> = (0..5)
            .map(|_| {
                now = Tiling::next(now, 4, false);
                now.unwrap()
            })
            .collect();
        assert_eq!(seen, [Tiling::Spotlight, Tiling::Grid, Tiling::Centre, Tiling::Columns, Tiling::Spotlight]);
        // Another number of windows, for which there is no such way.
        assert_eq!(Tiling::next(Some(Tiling::Stack), 2, false), Some(Tiling::Columns));
        assert_eq!(Tiling::next(None, 0, false), None);
    }
    #[test]
    fn too_large_ones_stay_on_the_screen() {
        let work = rect(0.0, 0.0, 1000.0, 800.0);
        assert_eq!(within(rect(700.0, 500.0, 400.0, 200.0), work), rect(600.0, 500.0, 400.0, 200.0));
        assert_eq!(within(rect(700.0, 10.0, 1400.0, 900.0), work), rect(0.0, 0.0, 1400.0, 900.0));
    }
}
