//! Rounded rectangles that melt into one another, and the drop a panel is born from.
//! Only numbers: no OS code and no dependencies.
pub mod lens;

/// A rounded rectangle. `melt` is how far, in pixels, it reaches out for the blobs before it; 0 keeps it apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub melt: f32,
}

impl Blob {
    pub const fn new(x: f32, y: f32, w: f32, h: f32, r: f32) -> Blob {
        Blob { x, y, w, h, r, melt: 0.0 }
    }
    pub const fn melting(self, melt: f32) -> Blob {
        Blob { melt, ..self }
    }
    /// As large as `by` times itself, around its middle.
    pub fn swollen(self, by: f32) -> Blob {
        let (w, h) = (self.w * by, self.h * by);
        Blob { x: self.x + (self.w - w) / 2.0, y: self.y + (self.h - h) / 2.0, w, h, r: self.r * by, melt: self.melt }
    }
    /// Distance to the edge, negative inside.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let r = self.r.min(self.w / 2.0).min(self.h / 2.0);
        let qx = (x - self.x - self.w / 2.0).abs() - self.w / 2.0 + r;
        let qy = (y - self.y - self.h / 2.0).abs() - self.h / 2.0 + r;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    }
}

/// The smaller of two distances, with the crease between them filled in.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    if k < 0.5 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}

/// A closed line. Draw it as quadratic curves: the points are the controls, the middles between them lie on the line.
pub type Contour = Vec<(f32, f32)>;

/// Room around the blobs for the bulge of a neck, at least.
const MARGIN: f32 = 22.0;
/// About as many samples as one outline may take, so that a big panel costs no more than a small one.
const SAMPLES: f32 = 14000.0;
const NONE: u32 = u32::MAX;

/// Which sides of a cell (top, right, bottom, left) the line enters and leaves by, for each set of corners inside.
const CELLS: [&[(usize, usize)]; 16] =
    [&[], &[(3, 0)], &[(0, 1)], &[(3, 1)], &[(1, 2)], &[(3, 0), (1, 2)], &[(0, 2)], &[(3, 2)], &[(2, 3)], &[(2, 0)], &[(0, 1), (2, 3)], &[(2, 1)], &[(1, 3)], &[(1, 0)], &[(0, 3)], &[]];

/// The outline of everything together: one contour per separate piece of liquid.
pub fn outline(blobs: &[Blob]) -> Vec<Contour> {
    let Some((first, rest)) = blobs.split_first() else { return Vec::new() };
    if blobs.iter().any(|b| ![b.x, b.y, b.w, b.h, b.r, b.melt].iter().all(|v| v.is_finite())) {
        return Vec::new();
    }
    let edge = |f: fn(f32, f32) -> f32, of: fn(&Blob) -> f32| blobs.iter().map(of).reduce(f).unwrap_or(0.0);
    let room = MARGIN.max(edge(f32::max, |b| b.melt) / 2.0);
    let (x0, y0) = (edge(f32::min, |b| b.x) - room, edge(f32::min, |b| b.y) - room);
    let (x1, y1) = (edge(f32::max, |b| b.x + b.w) + room, edge(f32::max, |b| b.y + b.h) + room);
    let step = ((x1 - x0) * (y1 - y0) / SAMPLES).sqrt().max(3.0);
    let (w, h) = (((x1 - x0) / step).ceil() as usize + 1, ((y1 - y0) / step).ceil() as usize + 1);

    let mut field = Vec::with_capacity(w * h);
    for j in 0..h {
        for i in 0..w {
            let (x, y) = (x0 + i as f32 * step, y0 + j as f32 * step);
            field.push(rest.iter().fold(first.distance(x, y), |d, b| melt(d, b.distance(x, y), b.melt)));
        }
    }

    // Every crossed grid edge knows the next one. Even numbers lie across, odd ones run down.
    let mut next = vec![NONE; w * h * 2];
    let mut starts = Vec::new();
    for j in 0..h - 1 {
        for i in 0..w - 1 {
            let c = j * w + i;
            let inside = |k: usize, bit: usize| if field[k] < 0.0 { bit } else { 0 };
            let sides = [c * 2, (c + 1) * 2 + 1, (c + w) * 2, c * 2 + 1];
            for &(a, b) in CELLS[inside(c, 1) | inside(c + 1, 2) | inside(c + w + 1, 4) | inside(c + w, 8)] {
                next[sides[a]] = sides[b] as u32;
                starts.push(sides[a]);
            }
        }
    }
    let point = |e: usize| {
        let c = e / 2;
        let (i, j) = ((c % w) as f32, (c / w) as f32);
        let to = if e & 1 == 1 { c + w } else { c + 1 };
        let t = field[c] / (field[c] - field[to]);
        let (i, j) = if e & 1 == 1 { (i, j + t) } else { (i + t, j) };
        (x0 + i * step, y0 + j * step)
    };
    let mut out = Vec::new();
    for s in starts {
        let (mut line, mut e) = (Contour::new(), s);
        while next[e] != NONE {
            line.push(point(e));
            e = std::mem::replace(&mut next[e], NONE) as usize;
        }
        if line.len() >= 4 {
            out.push(line);
        }
    }
    out
}

/// How far a spring has come, `t` seconds after setting out from 0 towards 1.
fn spring(t: f32, omega: f32, zeta: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let d = omega * (1.0 - zeta * zeta).sqrt();
    1.0 - (-zeta * omega * t).exp() * ((d * t).cos() + zeta * omega / d * (d * t).sin())
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A panel on its way out of the island it belongs to, or back into it.
#[derive(Clone, Copy, Debug)]
pub struct Birth {
    pub island: Blob,
    pub panel: Blob,
    pub back: bool,
    /// Pixels per unit of the interface: necks are thicker where everything is bigger.
    pub scale: f32,
    /// How much larger than usual the island is, as the pointer is on it. It goes back while the panel drips out.
    pub swell: f32,
}

/// One moment of a [`Birth`].
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub island: Blob,
    /// The panel as it is now. Give it to [`outline`] together with the island.
    pub panel: Blob,
    /// How much of what is in the panel can be seen.
    pub content: f32,
    /// How much of a shadow the panel has. On the island there is one already, and two would be too dark.
    pub shadow: f32,
}

impl Birth {
    /// Seconds until it is over.
    pub fn time(&self) -> f32 {
        if self.back {
            0.26
        } else {
            0.62
        }
    }
    /// The edges set out one after another. That stretches the drop, and the neck tears while it is long.
    pub fn at(&self, t: f32) -> Moment {
        let up = if self.back { 1.0 } else { 1.0 - smooth(0.0, 0.14, t) };
        let (o, b) = (self.island.swollen(mix(1.0, self.swell, up)), self.panel);
        if t >= self.time() {
            return if self.back { Moment { island: o, panel: o.melting(0.0), content: 0.0, shadow: 0.0 } } else { Moment { island: o, panel: b.melting(0.0), content: 1.0, shadow: 1.0 } };
        }
        let t = t.max(0.0);
        let u = smooth(0.0, self.time(), t);
        // Two that lie on each other would only swell, and jump back to their size in the end.
        let (side, near, far, round, melt, content) = if self.back {
            (1.0 - u, 1.0 - (u * 1.35).min(1.0), 1.0 - u.powf(1.25), 1.0 - u, 40.0 * self.scale * smooth(0.0, 0.35, u) * (1.0 - smooth(0.6, 1.0, u)), 1.0 - smooth(0.0, 0.3, u))
        } else {
            let late = spring(t - 0.07, 17.0, 0.86);
            (spring(t, 15.0, 0.82), late, spring(t, 16.5, 0.76), spring(t, 16.0, 0.9).min(1.0), 46.0 * self.scale * smooth(0.0, 0.1, t) * (1.0 - smooth(0.26, 0.52, t)), smooth(0.13, 0.34, t))
        };
        let shadow = if self.back { 1.0 - smooth(0.45, 1.0, u) } else { smooth(0.0, 0.24, t) };
        // The far edge leads whether the panel is above the island or below it.
        let (top, bottom) = if b.y < o.y { (far, near) } else { (near, far) };
        let (l, r) = (mix(o.x, b.x, side), mix(o.x + o.w, b.x + b.w, side));
        let (c, d) = (mix(o.y, b.y, top), mix(o.y + o.h, b.y + b.h, bottom));
        Moment { island: o, panel: Blob { x: l, y: c, w: (r - l).max(8.0), h: (d - c).max(8.0), r: mix(o.r, b.r, round), melt }, content, shadow }
    }

    /// The whole of it as pictures to be blended, for whoever can only turn one path into another of the same build.
    pub fn film(&self) -> Vec<Frame> {
        let steps = (self.time() * 60.0).ceil() as usize;
        let mut out: Vec<Frame> = Vec::with_capacity(steps + 2);
        for i in 0..=steps {
            let at = i as f32 / steps as f32;
            let m = self.at(at * self.time());
            add(&mut out, at, &[m.island, m.panel]);
        }
        out
    }
}
/// The next picture of a film.
fn add(out: &mut Vec<Frame>, at: f32, blobs: &[Blob; 2]) {
    let mut lines = outline(blobs);
    lines.sort_by(|a, b| area(b).total_cmp(&area(a)));
    let mut lines = lines.iter();
    let Some(main) = lines.next() else { return };
    let rest = lines.next();
    // Where it tears or joins, one picture gives way to the next at once instead of being bent into it.
    if let Some(last) = out.last().filter(|f| f.torn != rest.is_some()) {
        let again = Frame { at: at - BLINK, ..last.clone() };
        out.push(again);
    }
    let line = |c: &Contour| even(c).into_iter().map(|p| snap(p, blobs)).collect();
    let pieces: [Contour; 2] = [line(main), rest.map_or_else(|| vec![AWAY; POINTS], line)];
    // The one that was the smaller of two may be the bigger one now. Each has to stay itself.
    if let Some(last) = out.last().filter(|f| f.torn && rest.is_some()) {
        let far = |a: &Contour, b: &Contour| (middle(a).0 - middle(b).0).hypot(middle(a).1 - middle(b).1);
        let [a, b] = &last.pieces;
        if far(a, &pieces[1]) + far(b, &pieces[0]) < far(a, &pieces[0]) + far(b, &pieces[1]) {
            let [still, turned] = [Frame { at: at - BLINK * 2.0, ..last.clone() }, Frame { at: at - BLINK, torn: true, pieces: [b.clone(), a.clone()] }];
            out.extend([still, turned]);
        }
    }
    out.push(Frame { at, torn: rest.is_some(), pieces });
}
/// The point of the edge next to `p`, which is close to it: between its samples an outline cuts corners.
fn snap((x, y): (f32, f32), blobs: &[Blob; 2]) -> (f32, f32) {
    let at = |x: f32, y: f32| melt(blobs[0].distance(x, y), blobs[1].distance(x, y), blobs[1].melt);
    let (d, dx, dy) = (at(x, y), (at(x + 0.5, y) - at(x - 0.5, y)), (at(x, y + 0.5) - at(x, y - 0.5)));
    let k = (d / (dx * dx + dy * dy).max(0.25)).clamp(-1.0, 1.0);
    (x - dx * k, y - dy * k)
}

/// A small pill that drips out of the lower edge of something wide, stays round and comes to rest below it.
#[derive(Clone, Copy, Debug)]
pub struct Bud {
    /// Bigger than the pill on all sides but the lower one.
    pub stem: Blob,
    pub to: Blob,
    /// Seconds it waits for its neighbours to go first.
    pub wait: f32,
    pub scale: f32,
}
impl Bud {
    /// Seconds it takes without the wait.
    pub const TIME: f32 = 0.44;
    pub fn at(&self, t: f32) -> Blob {
        let (b, t) = (self.to, t - self.wait);
        if t >= Self::TIME {
            return b.melting(0.0);
        }
        // The lower edge goes first, and the drop is long and narrow until it lets go.
        let from = self.stem.y + self.stem.h - b.h - 5.0 * self.scale;
        let (low, high) = (spring(t, 19.0, 0.72), spring(t - 0.05, 20.0, 0.8));
        let (y, d) = (mix(from, b.y, high), mix(from + b.h, b.y + b.h, low));
        let thin = b.w * 0.24 * (1.0 - spring(t, 15.0, 0.8));
        let melt = 24.0 * self.scale * smooth(0.0, 0.06, t) * (1.0 - smooth(0.16, 0.34, t));
        let (w, h) = (b.w - thin, (d - y).max(8.0));
        Blob { x: b.x + thin / 2.0, y, w, h, r: b.r.min(h / 2.0).min(w / 2.0), melt }
    }
    /// As pictures to be blended, over `time` seconds. Only what is below the stem is worth showing.
    pub fn film(&self, time: f32) -> Vec<Frame> {
        let steps = (time * 60.0).ceil().max(1.0) as usize;
        let mut out = vec![];
        for i in 0..=steps {
            let at = i as f32 / steps as f32;
            add(&mut out, at, &[self.stem, self.at(at * time)]);
        }
        out
    }
}

/// What a part of the bar does above an icon when a window comes out of it. Backwards, the window has gone into it.
#[derive(Clone, Copy, Debug)]
pub struct Spurt {
    /// A piece of the bar, wide enough that its corners are out of sight.
    pub stem: Blob,
    pub x: f32,
    /// Away from the bar is up: it is at the lower edge of the screen.
    pub up: bool,
    pub scale: f32,
    pub how: Jet,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jet {
    /// It swells out of the edge, tears off, gets smaller and is gone: how large it is, and how far it leans to the side.
    Drop(f32, f32),
    /// The edge only rises and settles again.
    Wave,
}
impl Spurt {
    /// Seconds.
    pub const TIME: f32 = 0.52;
    /// How far it gets, and as much to both sides is enough for all of it.
    pub const REACH: f32 = 76.0;
    pub fn at(&self, t: f32) -> Blob {
        let k = self.scale;
        let place = |far: f32, x: f32, w: f32, h: f32, melt: f32| {
            let y = if self.up { self.stem.y - far * k } else { self.stem.y + self.stem.h + far * k };
            Blob { x: x - w * k / 2.0, y: y - h * k / 2.0, w: w * k, h: h * k, r: w.min(h) * k / 2.0, melt: melt * k }
        };
        match self.how {
            Jet::Wave => {
                let rise = ((t / Self::TIME).clamp(0.0, 1.0).powf(0.75) * std::f32::consts::PI).sin();
                place(mix(-22.0, -9.0, rise), self.x, 40.0, 40.0, 34.0 * rise)
            }
            Jet::Drop(size, lean) => {
                let go = spring(t, 11.0, 0.95);
                let r = mix(11.0, 5.0, smooth(0.24, Self::TIME, t)) * size;
                // Long while it is fast.
                let long = 10.0 * size * smooth(0.0, 0.08, t) * (1.0 - smooth(0.12, 0.3, t));
                let melt = 22.0 * smooth(0.0, 0.06, t) * (1.0 - smooth(0.14, 0.26, t));
                place(mix(-14.0, 40.0 + 12.0 * size, go), self.x + lean * k * mix(0.3, 1.0, go), r * 2.0 - long * 0.3, r * 2.0 + long, melt)
            }
        }
    }
    /// `skip`: which part of it, from the beginning, is left out.
    pub fn film(&self, back: bool, skip: f32) -> Vec<Frame> {
        let steps = (Self::TIME * 60.0).ceil() as usize;
        let mut out = vec![];
        for i in 0..=steps {
            let at = i as f32 / steps as f32;
            add(&mut out, at, &[self.stem, self.at(at * Self::TIME)]);
        }
        if back {
            out.reverse();
            out.iter_mut().for_each(|f| f.at = 1.0 - f.at);
        }
        out.retain(|f| f.at >= skip);
        let first = out.first().map_or(0.0, |f| f.at);
        out.iter_mut().for_each(|f| f.at = (f.at - first) / (1.0 - first));
        out
    }
}

/// The colour of what is chosen, on its way from one row to another: it draws together in the old one, falls as a drop
/// where the finger was, and runs out to both ends of the new one.
#[derive(Clone, Copy, Debug)]
pub struct Pour {
    pub from: Blob,
    pub to: Blob,
    /// Where it falls.
    pub x: f32,
    pub scale: f32,
}
impl Pour {
    /// Seconds.
    pub const TIME: f32 = 0.62;
    /// What is left in the old row, and what has come to the new one.
    pub fn at(&self, t: f32) -> [Blob; 2] {
        let (a, b) = (self.from, self.to);
        let small = a.h * 0.6;
        let x = self.x.clamp(b.x + small, (b.x + b.w - small).max(b.x + small));
        // It ends inside the new row, where nobody sees it.
        let sink = smooth(0.17, 0.32, t);
        let (draw, h) = (smooth(0.0, 0.2, t), mix(a.h, small, sink));
        let (l, r) = (mix(a.x, x - small * 0.7, draw), mix(a.x + a.w, x + small * 0.7, draw));
        let old = Blob { x: l, y: mix(a.y + a.h / 2.0, b.y + b.h / 2.0, sink) - h / 2.0, w: r - l, h, r: mix(a.r, h / 2.0, draw), melt: 0.0 };
        if t >= Self::TIME {
            return [old, b.melting(0.0)];
        }
        let (fall, run) = (smooth(0.08, 0.24, t), spring(t - 0.19, 17.0, 0.96).min(1.0));
        let h = mix(small, b.h, smooth(0.16, 0.3, t));
        let (l, r) = (mix(x - small / 2.0, b.x, run), mix(x + small / 2.0, b.x + b.w, run));
        let melt = 20.0 * self.scale * smooth(0.0, 0.08, t) * (1.0 - smooth(0.24, 0.34, t));
        [old, Blob { x: l, y: mix(a.y + a.h / 2.0, b.y + b.h / 2.0, fall) - h / 2.0, w: r - l, h, r: mix(small / 2.0, b.r, run).min(h / 2.0), melt }]
    }
    pub fn film(&self) -> Vec<Frame> {
        let steps = (Self::TIME * 60.0).ceil() as usize;
        let mut out = vec![];
        for i in 0..=steps {
            let at = i as f32 / steps as f32;
            add(&mut out, at, &self.at(at * Self::TIME));
        }
        out
    }
}

/// One picture of a [`Birth::film`]. Every one has two pieces of [`POINTS`] points.
#[derive(Clone, Debug)]
pub struct Frame {
    /// 0 at the beginning, 1 at the end.
    pub at: f32,
    pub torn: bool,
    /// The bigger one first. As long as there is only one, the other lies far outside, a single point.
    pub pieces: [Contour; 2],
}
impl Frame {
    /// The pieces with their edge further out by `far`.
    pub fn grown(&self, far: f32) -> [Contour; 2] {
        self.pieces.each_ref().map(|c| {
            let n = c.len();
            let twice: f32 = (0..n).map(|i| (c[i], c[(i + 1) % n])).map(|(a, b)| (a.0 - c[0].0) * (b.1 - c[0].1) - (b.0 - c[0].0) * (a.1 - c[0].1)).sum();
            let far = far * twice.signum();
            (0..n)
                .map(|i| {
                    let (a, b) = (c[(i + n - 1) % n], c[(i + 1) % n]);
                    let (x, y) = (b.0 - a.0, b.1 - a.1);
                    let l = x.hypot(y).max(1e-3);
                    (c[i].0 + y / l * far, c[i].1 - x / l * far)
                })
                .collect()
        })
    }
}
pub const POINTS: usize = 160;
/// Where the piece is that there is not.
pub const AWAY: (f32, f32) = (-4000.0, -4000.0);
const BLINK: f32 = 0.0001;

fn middle(c: &Contour) -> (f32, f32) {
    let n = c.len().max(1) as f32;
    c.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n))
}
fn area(c: &Contour) -> f32 {
    let Some(&last) = c.last() else { return 0.0 };
    // Seen from one of its own points, so that big coordinates do not eat the digits.
    let at = |p: (f32, f32)| (p.0 - last.0, p.1 - last.1);
    (c.windows(2).map(|w| (at(w[0]), at(w[1]))).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() / 2.0).abs()
}

/// The same line with [`POINTS`] points, starting above its middle. Most of them are where it turns: with equal distances the corners
/// would come out rounder than they are, and jump when the real thing takes over.
fn even(c: &Contour) -> Contour {
    let (left, right) = c.iter().fold((f32::MAX, f32::MIN), |b, p| (b.0.min(p.0), b.1.max(p.0)));
    let mid = (left + right) / 2.0;
    let n = c.len();
    // Of all the places where it crosses the middle, the highest.
    let cross = |i: usize| {
        let (a, b) = (c[i], c[(i + 1) % n]);
        ((a.0 <= mid) != (b.0 <= mid)).then_some(a.1 + (b.1 - a.1) * (mid - a.0) / (b.0 - a.0))
    };
    let Some((first, y)) = (0..n).filter_map(|i| Some((i, cross(i)?))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return vec![c[0]; POINTS] };
    let mut line = vec![(mid, y)];
    line.extend((1..=n).map(|i| c[(first + i) % n]));
    line.push((mid, y));
    // Equal steps first, short ones, to see how much it turns from each to the next.
    let fine = spread(&line, FINE, |a, b, _| (b.0 - a.0).hypot(b.1 - a.1));
    let turn = |i: usize| {
        let at = |k: usize| fine[(i + FINE + k - TURN) % FINE];
        let (a, b, c) = (at(0), at(TURN), at(TURN * 2));
        let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
        (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs()
    };
    let turns: Vec<f32> = (0..=FINE).map(|i| turn(i % FINE)).collect();
    let (long, all) = (fine.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f32>().max(1e-3), turns.iter().sum::<f32>().max(1e-3));
    let mut closed = fine;
    closed.push(closed[0]);
    spread(&closed, POINTS, |a, b, i| 0.35 * (b.0 - a.0).hypot(b.1 - a.1) / long + 0.65 * (turns[i] + turns[i + 1]) / 2.0 / all)
}
/// How finely a line is looked at, and over how many of those steps a turn is measured.
const FINE: usize = 640;
const TURN: usize = 4;

/// `n` points along a line, with the same `cost` between any two.
fn spread(line: &[(f32, f32)], n: usize, cost: impl Fn((f32, f32), (f32, f32), usize) -> f32) -> Contour {
    let costs: Vec<f32> = line.windows(2).enumerate().map(|(i, w)| cost(w[0], w[1], i)).collect();
    let step = costs.iter().sum::<f32>() / n as f32;
    let mut out = Contour::with_capacity(n);
    let (mut gone, mut i) = (0.0, 0);
    for k in 0..n {
        let to = k as f32 * step;
        while i + 1 < costs.len() && gone + costs[i] < to {
            gone += costs[i];
            i += 1;
        }
        let t = ((to - gone) / costs[i].max(1e-9)).clamp(0.0, 1.0);
        out.push((mix(line[i].0, line[i + 1].0, t), mix(line[i].1, line[i + 1].1, t)));
    }
    out
}

/// How a part of the bar sticks to the others while it is dragged: the reach grows when it is taken, wanes when it is let go,
/// and a tail of it stays behind when it is moved fast. Lengths are units of the interface, times are seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cling {
    melt: f32,
    held: bool,
    /// How long ago it was let go.
    gone: f32,
    /// Where the tail is.
    tail: f32,
    /// Nobody holds it: it lets go by itself after that long.
    wait: Option<f32>,
}
impl Cling {
    /// How far it reaches at most, for the neighbours that lie 8 apart to be drawn in well before they touch.
    pub const REACH: f32 = 30.0;
    const TAIL: f32 = 16.0;
    const LETTING_GO: f32 = 0.33;

    /// `x` is the middle of the part.
    pub fn new(x: f32) -> Cling {
        Cling { melt: 0.0, held: true, gone: 0.0, tail: x, wait: None }
    }
    /// A part that comes out of its neighbour, or goes back into it, by itself.
    pub fn alone(x: f32) -> Cling {
        Cling { melt: Self::REACH, wait: Some(0.24), ..Self::new(x) }
    }
    pub fn hold(&mut self, held: bool) {
        if self.held == held {
            return;
        }
        self.held = held;
        self.gone = 0.0;
    }
    /// `dt` later its middle is at `x`.
    pub fn step(&mut self, dt: f32, x: f32) {
        if let Some(w) = self.wait {
            self.wait = Some(w - dt).filter(|w| *w > 0.0);
            self.held = self.wait.is_some();
        }
        if self.held {
            self.melt = (self.melt + 240.0 * dt).min(Self::REACH);
        } else {
            self.melt *= (-13.4 * dt).exp();
            self.gone += dt;
        }
        let behind = ((self.tail - x) * (-16.0 * dt).exp()).clamp(-Self::TAIL, Self::TAIL);
        self.tail = x + if behind.abs() < 0.1 { 0.0 } else { behind };
    }
    /// `over`: how far it lies over another one. There is nothing to reach for then, and the two would only swell.
    pub fn melt(&self, over: f32) -> f32 {
        self.melt * (1.0 - 0.8 * smooth(0.0, 20.0, over))
    }
    /// How far the tail sticks out: to the left when negative.
    pub fn tail(&self, x: f32) -> f32 {
        (self.tail - x).clamp(-Self::TAIL, Self::TAIL)
    }
    /// Nothing changes any more as long as the part stays where it is.
    pub fn still(&self, x: f32) -> bool {
        self.held && self.wait.is_none() && self.melt >= Self::REACH && self.tail(x) == 0.0
    }
    pub fn over(&self) -> bool {
        !self.held && self.gone >= Self::LETTING_GO
    }
}

/// A drop at the end of the colour in a line, seen from its middle: round in front, and behind it the line rises into it.
/// `thin` is half as high as the line. What it leaves behind runs out to nothing, so the line keeps its own round end.
pub fn bead(radius: f32, thin: f32) -> Contour {
    let back = radius * 1.95;
    // Where the round part begins, and which way it goes there.
    let (sin, cos) = 0.75f32.sin_cos();
    let meets = (-radius * cos, -radius * sin);
    let pull = (meets.0 - sin * radius * 0.5, meets.1 + cos * radius * 0.5);
    let rise = |t: f32| {
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (mix(-back, -back * 0.72, pull.0, meets.0), mix(-thin, -thin, pull.1, meets.1))
    };
    let up: Vec<_> = (0..12).map(|i| rise(i as f32 / 12.0)).collect();
    let (from, n) = (std::f32::consts::PI + 0.75, 48);
    let span = std::f32::consts::TAU - 1.5;
    let round = (0..=n).map(|i| {
        let (s, c) = (from + span * i as f32 / n as f32).sin_cos();
        (radius * c, radius * s)
    });
    let down = up.iter().rev().map(|p| (p.0, -p.1));
    up.iter().copied().chain(round).chain(down).chain([(-radius * 0.5, 0.0)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_holds_lets_go_by_itself() {
        let mut c = Cling::alone(0.0);
        let mut t = 0.0;
        while !c.over() {
            assert!(!c.still(0.0), "it would never be looked at again");
            assert!(t > 0.2 || c.melt(0.0) == Cling::REACH);
            c.step(0.008, 0.0);
            t += 0.008;
            assert!(t < 1.0);
        }
        assert!(c.melt(0.0) < 0.5 && t > 0.5);
    }

    const ISLAND: Blob = Blob::new(900.0, 1020.0, 80.0, 42.0, 21.0);
    const PANEL: Blob = Blob::new(700.0, 400.0, 480.0, 590.0, 38.0);

    fn bounds(c: &Contour) -> (f32, f32, f32, f32) {
        c.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)))
    }
    fn close(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        [a.0 - b.0, a.1 - b.1, a.2 - b.2, a.3 - b.3].iter().all(|d| d.abs() < 0.6)
    }

    #[test]
    fn a_bead_is_as_high_as_it_should_be_and_sits_even_on_its_line() {
        let b = bead(11.0, 4.0);
        let far = |f: fn(f32, f32) -> f32, of: fn(&(f32, f32)) -> f32| b.iter().map(of).reduce(f).unwrap();
        assert!((far(f32::max, |p| p.0) - 11.0).abs() < 0.1);
        assert!((far(f32::max, |p| p.1) - 11.0).abs() < 0.1 && (far(f32::min, |p| p.1) + 11.0).abs() < 0.1);
        // It leaves the line without a step.
        assert_eq!(b[0].1, -4.0);
        assert!((b[1].1 + 4.0).abs() < 0.3);
        assert!(b.iter().all(|p| b.iter().any(|q| (p.0 - q.0).abs() < 0.01 && (p.1 + q.1).abs() < 0.01)));
    }
    #[test]
    fn one_blob_is_itself() {
        let all = outline(&[ISLAND]);
        assert_eq!(all.len(), 1);
        assert!(close(bounds(&all[0]), (900.0, 1020.0, 980.0, 1062.0)), "{:?}", bounds(&all[0]));
    }
    #[test]
    fn lines_are_closed_without_gaps() {
        for line in outline(&[ISLAND, PANEL.melting(46.0)]) {
            let last = line[line.len() - 1];
            line.iter().fold(last, |a, b| {
                assert!((a.0 - b.0).hypot(a.1 - b.1) < 12.0, "{a:?} {b:?}");
                *b
            });
        }
    }
    #[test]
    fn neighbours_melt_only_when_they_should() {
        let near = Blob::new(988.0, 1020.0, 80.0, 42.0, 21.0);
        assert_eq!(outline(&[ISLAND, near]).len(), 2);
        assert_eq!(outline(&[ISLAND, near.melting(40.0)]).len(), 1);
        assert_eq!(outline(&[ISLAND, Blob { x: 1200.0, ..near }.melting(40.0)]).len(), 2);
    }
    #[test]
    fn a_drop_stretches_and_then_tears_once() {
        for below in [false, true] {
            let panel = if below { Blob { y: 1100.0, ..PANEL } } else { PANEL };
            let b = Birth { island: ISLAND, panel, back: false, scale: 1.0, swell: 1.0 };
            let pieces: Vec<usize> = (0..=62).map(|i| outline(&[ISLAND, b.at(i as f32 / 100.0).panel]).len()).collect();
            assert_eq!((pieces[0], pieces[62]), (1, 2));
            assert_eq!(pieces.windows(2).filter(|w| w[0] != w[1]).count(), 1, "{pieces:?}");
        }
    }
    #[test]
    fn colour_pours_from_row_to_row() {
        let row = |i: f32| Blob::new(0.0, i * 44.0, 348.0, 36.0, 12.0);
        for (from, to, x) in [(0.0, 1.0, 170.0), (1.0, 0.0, 5.0), (0.0, 2.0, 340.0)] {
            let p = Pour { from: row(from), to: row(to), x, scale: 1.0 };
            let film = p.film();
            assert!(close(bounds(&film[0].pieces[0]), bounds(&outline(&[p.from])[0])));
            let last = film.last().unwrap();
            assert!(!last.torn && close(bounds(&last.pieces[0]), bounds(&outline(&[p.to])[0])), "{:?}", bounds(&last.pieces[0]));
            for w in film.windows(2) {
                assert!(w[1].at > w[0].at && w[1].at - w[0].at < 0.04, "a picture is missing at {}", w[0].at);
                // It never leaves the rows, and no piece turns into the other.
                let (l, _, r, _) = bounds(&w[1].pieces[0]);
                assert!(l > -4.0 && r < 352.0, "{l} {r}");
                if w[1].at - w[0].at > BLINK * 1.5 {
                    let (a, b) = (middle(&w[0].pieces[0]), middle(&w[1].pieces[0]));
                    assert!((a.0 - b.0).hypot(a.1 - b.1) < 60.0, "{a:?} {b:?} at {}", w[1].at);
                }
            }
        }
    }
    #[test]
    fn it_ends_where_it_should() {
        let b = Birth { island: ISLAND, panel: PANEL, back: false, scale: 1.0, swell: 1.0 };
        assert_eq!(b.at(b.time()).panel, PANEL);
        let near = b.at(b.time() - 0.001).panel;
        assert!((near.y - PANEL.y).abs() < 1.5 && (near.w - PANEL.w).abs() < 1.5, "{near:?}");
        let home = Birth { back: true, ..b };
        assert_eq!(home.at(0.0).panel, PANEL);
        assert_eq!(home.at(home.time()).panel, ISLAND);
    }
    /// The liquid gives way to real glass in the end, and nobody may see that.
    #[test]
    fn the_last_picture_is_the_panel_itself() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let big = |b: Blob| Blob { x: b.x * scale, y: b.y * scale, w: b.w * scale, h: b.h * scale, r: b.r * scale, melt: 0.0 };
            for wide in [230.0, 480.0, 900.0] {
                let (island, panel) = (big(ISLAND), big(Blob { w: wide, ..PANEL }));
                let film = Birth { island, panel, back: false, scale, swell: 1.0 }.film();
                for (line, real) in film.last().unwrap().pieces.iter().zip([panel, island]) {
                    for i in 0..POINTS {
                        let (a, p, b) = (line[i], line[(i + 1) % POINTS], line[(i + 2) % POINTS]);
                        // Where the drawn curve begins, and its middle.
                        for (x, y) in [((a.0 + p.0) / 2.0, (a.1 + p.1) / 2.0), ((a.0 + p.0 * 6.0 + b.0) / 8.0, (a.1 + p.1 * 6.0 + b.1) / 8.0)] {
                            assert!(real.distance(x, y).abs() < 0.2, "{scale} {wide}: {}", real.distance(x, y));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn grown_pictures_are_bigger_all_around() {
        let film = Birth { island: ISLAND, panel: PANEL, back: false, scale: 1.0, swell: 1.0 }.film();
        for (line, real) in film.last().unwrap().grown(0.5).iter().zip([PANEL, ISLAND]) {
            assert!(line.iter().all(|p| (real.distance(p.0, p.1) - 0.5).abs() < 0.2));
        }
        assert_eq!(film[0].grown(0.5)[1], film[0].pieces[1]);
    }
    #[test]
    fn a_bud_leaves_its_stem_once() {
        let stem = Blob::new(0.0, 0.0, 160.0, 48.0, 24.0);
        for scale in [1.0, 1.5, 2.0] {
            let big = |b: Blob| Blob { x: b.x * scale, y: b.y * scale, w: b.w * scale, h: b.h * scale, r: b.r * scale, melt: 0.0 };
            let b = Bud { stem: big(stem), to: big(Blob::new(40.0, 60.0, 80.0, 32.0, 16.0)), wait: 0.05, scale };
            let film = b.film(b.wait + Bud::TIME);
            assert!(!film[0].torn && film.last().unwrap().torn);
            assert_eq!(film.windows(2).filter(|w| w[0].torn != w[1].torn).count(), 1);
            let last = bounds(&film.last().unwrap().pieces[1]);
            assert!((last.1 - b.to.y).abs() < 1.0 && (last.2 - b.to.x - b.to.w).abs() < 1.0, "{last:?}");
            assert!((bounds(&film[0].pieces[0]).3 - b.stem.h).abs() < 1.0, "nothing hangs out before it begins");
        }
    }
    #[test]
    fn next_to_the_island_nothing_jumps() {
        for (back, swell) in [(false, 1.0), (false, 1.05), (true, 1.0)] {
            let b = Birth { island: ISLAND, panel: PANEL, back, scale: 1.0, swell };
            // The picture at rest and the one next to it.
            let (t, near) = if back { (b.time(), b.time() - 1.0 / 60.0) } else { (0.0, 1.0 / 60.0) };
            let size = |t: f32| {
                let m = b.at(t);
                bounds(&outline(&[m.island, m.panel])[0])
            };
            let (a, z) = (size(t), size(near));
            assert!((a.3 - z.3).abs() < 3.0 && (a.0 - z.0).abs() < 12.0, "{a:?} {z:?}");
            assert_eq!(b.at(0.0).island.y, ISLAND.swollen(swell).y);
        }
        let b = Birth { island: ISLAND, panel: PANEL, back: false, scale: 1.0, swell: 1.05 };
        assert_eq!(b.at(0.2).island, ISLAND);
    }
    #[test]
    fn a_dragged_part_sticks_and_comes_off() {
        let pill = |x: f32| Blob { x, y: 0.0, w: 100.0, h: 40.0, r: 20.0, melt: 0.0 };
        let pieces = |gap: f32, melt: f32| outline(&[pill(0.0), pill(100.0 + gap).melting(melt)]).len();
        assert_eq!((pieces(8.0, 0.0), pieces(8.0, Cling::REACH)), (2, 1), "neighbours stick");
        assert_eq!(pieces(24.0, Cling::REACH), 2, "further away it comes off");
    }
    #[test]
    fn clinging_comes_to_rest() {
        let mut c = Cling::new(50.0);
        c.step(0.016, 90.0);
        assert!(c.tail(90.0) < -10.0 && !c.still(90.0), "the tail is behind");
        for _ in 0..60 {
            c.step(0.016, 90.0);
        }
        assert!(c.still(90.0) && !c.over());
        c.hold(false);
        for _ in 0..21 {
            c.step(0.016, 90.0);
        }
        assert!(c.over() && c.melt(0.0) < 1.0);
    }
    #[test]
    fn the_shadow_comes_and_goes_without_a_jump() {
        for back in [false, true] {
            let b = Birth { island: ISLAND, panel: PANEL, back, scale: 1.0, swell: 1.0 };
            let v: Vec<f32> = (0..=100).map(|i| b.at(b.time() * i as f32 / 100.0).shadow).collect();
            assert_eq!((v[0], v[100]), if back { (1.0, 0.0) } else { (0.0, 1.0) });
            assert!(v.windows(2).all(|w| (w[0] - w[1]).abs() < 0.06 && (w[0] >= w[1]) >= back), "{v:?}");
        }
    }
    #[test]
    fn a_film_can_be_blended() {
        for (back, scale) in [(false, 1.0), (true, 1.0), (false, 2.0), (true, 2.0)] {
            let big = |b: Blob| Blob { x: b.x * scale, y: b.y * scale, w: b.w * scale, h: b.h * scale, r: b.r * scale, melt: 0.0 };
            let b = Birth { island: big(ISLAND), panel: big(PANEL), back, scale, swell: 1.0 };
            let film = b.film();
            assert_eq!((film[0].at, film[film.len() - 1].at), (0.0, 1.0));
            assert!(film.windows(2).all(|w| w[0].at < w[1].at));
            assert!(film.iter().all(|f| f.pieces.iter().all(|p| p.len() == POINTS)));
            assert_eq!((film[0].torn, film[film.len() - 1].torn), (back, !back));
            assert_eq!(film.windows(2).filter(|w| w[0].torn != w[1].torn).count(), 1);
            for w in film.windows(2) {
                if w[0].torn != w[1].torn {
                    assert!(w[1].at - w[0].at < 0.001);
                    continue;
                }
                // No point runs along the line while the shape changes.
                for (p, q) in w[0].pieces.iter().flatten().zip(w[1].pieces.iter().flatten()) {
                    assert!((p.0 - q.0).hypot(p.1 - q.1) < 130.0 * scale, "{} {p:?} {q:?}", w[1].at);
                }
            }
            let last = &film[film.len() - 1].pieces[0];
            let want = if back { big(ISLAND) } else { big(PANEL) };
            assert!(close(bounds(last), (want.x, want.y, want.x + want.w, want.y + want.h)) || scale > 1.0, "{:?}", bounds(last));
        }
    }
    #[test]
    fn nonsense_does_not_panic() {
        assert!(outline(&[]).is_empty());
        assert!(outline(&[Blob { x: f32::NAN, ..ISLAND }]).is_empty());
        outline(&[Blob::new(0.0, 0.0, 0.0, 0.0, 0.0)]);
        outline(&[Blob::new(0.0, 0.0, 9000.0, 4000.0, 38.0), Blob::new(5.0, 5.0, 1.0, 1.0, 90.0).melting(400.0)]);
    }

    #[test]
    fn a_spurt_leaves_the_bar_once_and_falls_back_the_same_way() {
        for (up, how) in [(true, Jet::Drop(1.0, 0.0)), (false, Jet::Drop(1.0, 0.0)), (true, Jet::Drop(0.6, 32.0)), (true, Jet::Wave)] {
            let s = Spurt { stem: Blob::new(0.0, 100.0, 152.0, 46.0, 6.0), x: 76.0, up, scale: 1.0, how };
            // Hidden in the bar at first, and free of it at the end, or back in it.
            let (a, b) = (s.at(0.0), s.at(Spurt::TIME));
            let inside = |b: Blob| b.y >= 100.0 && b.y + b.h <= 146.0;
            assert!(inside(a), "{a:?}");
            if how == Jet::Wave {
                assert!(inside(b) && !inside(s.at(Spurt::TIME / 2.0)), "{b:?}");
            } else {
                assert!(if up { b.y + b.h < 80.0 } else { b.y > 166.0 }, "{b:?}");
            }
            for i in 0..=20 {
                let b = s.at(Spurt::TIME * i as f32 / 20.0);
                assert!((100.0 - b.y).max(b.y + b.h - 146.0) < Spurt::REACH && b.x > 0.0 && b.x + b.w < 152.0, "{b:?}");
            }
            for (back, skip) in [(false, 0.0), (true, 0.0), (true, 0.5)] {
                let film = s.film(back, skip);
                if how != Jet::Wave && skip == 0.0 {
                    assert_eq!(film.windows(2).filter(|w| w[0].torn != w[1].torn).count(), 1);
                    assert_eq!(film[0].torn, back);
                }
                assert!(film.windows(2).all(|w| w[0].at < w[1].at) && film[0].at.abs() < 1e-3 && (film[film.len() - 1].at - 1.0).abs() < 1e-3);
            }
        }
    }
}
