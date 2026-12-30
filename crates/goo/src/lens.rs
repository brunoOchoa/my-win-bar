//! Glass that bends what is behind it: strongly along its edge, where it is round, and a little everywhere, as poured glass does.
//!
//! What lies behind is a live picture that only the compositor sees. It is shown in strips, each of them a little out of its place:
//! first in rows, and what comes of that in columns. The blur comes after that and hides where they meet. So few pieces are enough:
//! the compositor has one thread for all screens, and with small tiles, a thousand of them, it dropped every second frame. They are
//! moved and never enlarged: for every other size of the picture the compositor draws it once more.

/// The bend of a rounded box, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    /// How wide the bent edge is, and from how much further in the very edge shows what is behind.
    pub band: f32,
    pub far: f32,
    wave: f32,
    step: f32,
    scale: f32,
}
/// A row or a column of the picture. The glass changes its size while it is in the hands of the compositor, so each belongs to the
/// beginning, the middle or the end of a side (0, 1, 2), and counts from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub part: usize,
    pub at: f32,
    pub size: f32,
    /// What it shows lies so much further on: along the side that is cut, and across it.
    pub along: f32,
    pub across: f32,
}

impl Lens {
    pub fn new(w: f32, h: f32, radius: f32, scale: f32) -> Lens {
        // Something as low as the bar has no room for all of it.
        let much = (w.min(h) / scale / 110.0).clamp(0.05, 1.0);
        Lens { w, h, radius: radius.min(w / 2.0).min(h / 2.0), band: 28.0 * scale * much.sqrt(), far: 54.0 * scale * much, wave: 6.0 * scale * much, step: 20.0 * scale, scale }
    }
    /// The same edge around another size.
    pub fn resized(self, w: f32, h: f32) -> Lens {
        Lens { w, h, ..self }
    }
    /// The size of a corner: all that is round or bent there.
    pub fn corner(&self) -> f32 {
        self.radius.max(self.band).ceil().min((self.w / 2.0).floor()).min((self.h / 2.0).floor()).max(1.0)
    }
    /// Whether it is as low as the bar, which is always on the screen: rows are enough then, and there are no waves to be seen.
    pub fn low(&self) -> bool {
        self.wave < 3.0 * self.scale
    }
    /// No strip looks further than this.
    pub fn reach(&self) -> f32 {
        self.far + self.wave * 1.6
    }
    /// How much of the edge there is `deep` inside: all of it at the very edge, nothing where it ends.
    pub fn edge(&self, deep: f32) -> f32 {
        let t = (1.0 - deep / self.band).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    /// How far a point is inside, and which way is out.
    pub fn away(&self, x: f32, y: f32) -> (f32, (f32, f32)) {
        let (px, py, r) = (x - self.w / 2.0, y - self.h / 2.0, self.radius);
        let (qx, qy) = (px.abs() - self.w / 2.0 + r, py.abs() - self.h / 2.0 + r);
        let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
        let (nx, ny) = if qx > 0.0 && qy > 0.0 {
            (qx, qy)
        } else {
            // Where two sides are as close, both pull, or the picture would tear.
            let k = ((qx - qy) / (14.0 * self.scale)).clamp(-1.0, 1.0) * 0.5 + 0.5;
            (k, 1.0 - k)
        };
        let l = nx.hypot(ny).max(1e-4);
        (-d, (nx / l * px.signum(), ny / l * py.signum()))
    }
    /// How far on lies what is to be seen `v` along a side of `n`: along it, and across it.
    pub fn pull(&self, v: f32, n: f32) -> (f32, f32) {
        let bend = |deep: f32| {
            let t = (1.0 - deep / self.band).clamp(0.0, 1.0);
            self.far * (1.0 - (1.0 - t * t).max(0.0).sqrt())
        };
        let u = v / self.scale;
        (bend(v) - bend(n - v), self.wave * ((u / 37.0 + 1.0).sin() + 0.6 * (u / 23.0 + n / self.scale / 90.0).sin()))
    }
    /// The columns, and with `rows` the rows, of glass that gets as large as `room` there, and `out` more at both ends: the blur wants
    /// to know what lies beyond the edge.
    pub fn strips(&self, rows: bool, room: f32, out: f32) -> Vec<Strip> {
        let (c, n) = (self.corner(), if rows { self.h } else { self.w });
        let mut all = vec![];
        for (part, cuts) in self.cuts(n, room, out).iter().enumerate() {
            for x in cuts.windows(2) {
                let size = x[1] - x[0];
                let mid = x[0] + size / 2.0;
                // The middle may be longer than the glass is now.
                let v = [mid, c + mid.min((n - c * 2.0).max(0.0)), n - c + mid][part];
                let (along, across) = self.pull(v, n);
                all.push(Strip { part, at: x[0], size, along, across });
            }
        }
        all
    }
    /// Where one side is cut, for its beginning, its middle and its end: closely where it bends most.
    fn cuts(&self, n: f32, room: f32, out: f32) -> [Vec<f32>; 3] {
        let c = self.corner();
        let at: &[f32] = if self.band < 22.0 * self.scale { &[0.0, 0.14, 0.4] } else { &[0.0, 0.08, 0.2, 0.36, 0.56, 0.78] };
        let mut first = vec![-out];
        first.extend(at.iter().map(|k| (k * self.band).round()).filter(|v| *v < c - 1.0));
        if c - self.band > self.step * 0.4 {
            first.push(self.band.round());
        }
        first.push(c);
        first.dedup();
        let last = first.iter().rev().map(|v| c - v).collect();
        let long = (room.max(n) - c * 2.0).max(0.0);
        // Waves as low as those of the bar are not worth the pieces.
        let k = if self.low() { 1.0 } else { (long / self.step).round().max(1.0) };
        let mid = if long < 1.0 { vec![] } else { (0..=k as usize).map(|i| (long * i as f32 / k).round()).collect() };
        [first, mid, last]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all() -> Vec<Lens> {
        [(400.0, 250.0, 30.0, 1.0), (430.0, 46.0, 23.0, 1.0), (46.0, 46.0, 23.0, 1.0), (900.0, 640.0, 45.0, 1.5), (57.0, 69.0, 34.0, 1.5), (30.0, 12.0, 6.0, 1.0)]
            .map(|(w, h, r, s)| Lens::new(w, h, r, s))
            .to_vec()
    }
    #[test]
    fn the_edge_shows_what_lies_further_in_and_the_middle_hardly_moves() {
        for l in all() {
            for n in [l.w, l.h] {
                let (first, last) = (l.pull(0.5, n).0, l.pull(n - 0.5, n).0);
                assert!(first > l.far * 0.5 && last < -l.far * 0.5, "{l:?} {first} {last}");
                if n > l.band * 2.0 {
                    assert_eq!(l.pull(n / 2.0, n).0, 0.0);
                }
                for i in 0..=50 {
                    let (along, across) = l.pull(n * i as f32 / 50.0, n);
                    assert!(across.abs() <= l.wave * 1.6 + 0.01 && along.abs() <= l.reach());
                    // What is seen lies under the glass.
                    let seen = n * i as f32 / 50.0 + along;
                    assert!(seen > -1.0 && seen < n + 1.0, "{l:?} {seen}");
                }
            }
        }
    }
    #[test]
    fn the_strips_leave_no_hole() {
        for l in all() {
            for (rows, n) in [(false, l.w), (true, l.h)] {
                let (out, c) = (20.0, l.corner());
                let strips = l.strips(rows, n + 10.0, out);
                assert!(strips.iter().all(|t| t.size > 0.0), "{l:?}");
                let on = |v: f32| strips.iter().any(|t| [0.0, c, n - c][t.part] + t.at <= v && v <= [0.0, c, n - c][t.part] + t.at + t.size);
                for i in 0..=200 {
                    let v = -out + (n + out * 2.0) * i as f32 / 200.0;
                    assert!(on(v), "{l:?} {v}");
                }
            }
        }
    }
    /// The compositor has to look at every one of them in each frame.
    #[test]
    fn it_is_made_of_few_strips() {
        let count = |w: f32, h: f32, q: f32| [false, true].map(|r| Lens::new(w, h, q, 1.0).strips(r, if r { h } else { w } * 1.05, 24.0).len()).iter().sum::<usize>();
        assert!(count(430.0, 46.0, 23.0) <= 20, "{}", count(430.0, 46.0, 23.0));
        assert!(count(520.0, 660.0, 30.0) <= 90, "{}", count(520.0, 660.0, 30.0));
        assert!(count(1000.0, 900.0, 30.0) <= 130, "{}", count(1000.0, 900.0, 30.0));
    }
}
