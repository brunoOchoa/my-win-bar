//! Messages that have just come lie on top of each other next to the pill, until a click spreads them out.
use crate::{rect, Rect};

pub const CARD: (f32, f32) = (320.0, 62.0);
/// Older ones are only in the list of all messages.
pub const MOST: usize = 5;
/// How many can be told apart while they lie on each other.
pub const SEEN: usize = 3;
const PEEK: f32 = 9.0;
const GAP: f32 = 8.0;

/// Where cards of these heights are, the newest first. It is the nearest to the pill; the others go away from the edge.
pub fn places(high: &[f32], open: bool, pill: Rect, up: bool, (w, margin): (f32, f32)) -> Vec<Rect> {
    let (n, cw) = (high.len(), CARD.0.min(w - 2.0 * margin));
    let mid = pill.cx().clamp(margin + cw / 2.0, (w - margin - cw / 2.0).max(margin + cw / 2.0));
    (0..if open { n } else { n.min(SEEN) })
        .map(|i| {
            // Those behind the first are as high as it is, and look out from under it.
            let (far, w, h) = if open { (high[..i].iter().map(|h| h + GAP).sum(), cw, high[i]) } else { (PEEK * i as f32, cw * (1.0 - 0.06 * i as f32), high[0]) };
            rect((mid - w / 2.0).round(), if up { pill.y - 10.0 - h - far } else { pill.bottom() + 10.0 + far }, w.round(), h)
        })
        .collect()
}

/// How a card leans and fades when it is pulled aside: degrees and opacity.
pub fn pulled(dx: f32) -> (f32, f32) {
    ((dx * 0.012).clamp(-6.0, 6.0), 1.0 - (dx.abs() / 380.0).min(0.7))
}
/// Whether it goes when it is let go there.
pub fn thrown(dx: f32) -> bool {
    dx.abs() > 90.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_stay_on_the_screen_and_off_the_pill() {
        for (w, x) in [(1920.0, 860.0), (1920.0, 4.0), (1920.0, 1800.0), (300.0, 100.0)] {
            for up in [true, false] {
                let pill = rect(x, if up { 1030.0 } else { 10.0 }, 100.0, 40.0);
                for open in [true, false] {
                    let v = places(&[150.0, CARD.1, CARD.1, 100.0, CARD.1], open, pill, up, (w, 10.0));
                    assert_eq!(v.len(), if open { MOST } else { SEEN });
                    for c in &v {
                        assert!(c.x >= 9.0 && c.right() <= w - 9.0, "{c:?}");
                        assert!(if up { c.y > 0.0 && c.bottom() <= pill.y - 10.0 } else { c.y >= pill.bottom() + 10.0 });
                    }
                    for (a, b) in v.iter().zip(&v[1..]) {
                        let gap = if up { a.y - b.bottom() } else { b.y - a.bottom() };
                        assert!(if open { gap == GAP } else { gap < 0.0 });
                    }
                }
            }
        }
    }
    #[test]
    fn only_a_long_pull_dismisses() {
        assert!(!thrown(60.0) && !thrown(-60.0) && thrown(-120.0) && thrown(120.0));
        assert_eq!(pulled(0.0), (0.0, 1.0));
        assert!(pulled(-200.0).0 < 0.0 && pulled(5000.0).1 > 0.2);
    }
}
