//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Drops, Out, Piece, Spot, Sprite, Ui};
use crate::views;
use mybar_compose::glass::{fade, go, scale, zoom};
use mybar_compose::goo::{Buds, Flow};
use mybar_compose::parts::{glide, soft_edges, soft_whole, Bead, Caret, Frame, Lens, Marquee, Thumb, Wave, Well};
use mybar_compose::play;
use mybar_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use mybar_core::color::Color;
use mybar_core::config::Edge;
use mybar_core::{rect, Rect};
use mybar_motion::{Motion, Spring};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

const TILE: f32 = 480.0;
/// Where strip `i` begins and how high it is. It ends on a whole pixel, or two strips would share one,
/// and what is translucent would show a line there.
fn strip(i: i32, total: f32, k: f32) -> (f32, f32) {
    let tile = tile(k);
    let y = i as f32 * tile;
    // A hair less than whole pixels, as layers round up.
    (y, (tile - 0.01 / k).min(total - y).max(1.0))
}
/// How far a list goes on below its place. Less than one is only what rounding leaves: such a list does not scroll, and
/// what is last in it must not fade.
fn beyond(total: f32, room: f32) -> f32 {
    Some(total - room).filter(|d| *d >= 1.0).unwrap_or(0.0)
}
fn tile(k: f32) -> f32 {
    (TILE * k).round() / k
}
/// How much an icon grows right under the pointer.
const GROWTH: f32 = 1.4;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<i32, Layer>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    area: Rect,
    total: f32,
    scroll: f32,
    out: Out,
    /// Below the strips: what pours from one row to another.
    under: ContainerVisual,
    flow: Option<Flow>,
    pieces: HashMap<String, Lively>,
    gone: Vec<(ContainerVisual, Instant)>,
    /// Where it was last touched, on the list.
    touched: Option<(f32, f32)>,
    /// How high its place has been. What leaves may still be seen below it.
    tall: f32,
    fitted: bool,
    /// Where the covers on the page have been until now.
    covers: Vec<(String, Rect)>,
}
/// A [`crate::ui::Piece`] on screen.
struct Lively {
    holder: ContainerVisual,
    layer: Layer,
    line: Line,
    well: Option<Well>,
    thumb: Option<Thumb>,
    over: bool,
    r: Rect,
}
/// What moves by itself below the painted part of a page.
struct Ground {
    holder: ContainerVisual,
    line: Line,
    well: Option<Well>,
    thumb: Option<Thumb>,
    /// For words on top of all that.
    words: Option<Layer>,
}
/// The level of a piece: its line, what is in that, and the drop it is held by while the pointer is on it.
struct Line {
    level: Option<[Frame; 2]>,
    bead: Option<Bead>,
    colors: [Color; 3],
    over: bool,
    /// So little is in it that the drop would lie on the icon.
    low: bool,
}
impl Line {
    fn new() -> Line {
        Line { level: None, bead: None, colors: [Color::BLACK; 3], over: false, low: false }
    }
    /// `painted`: the piece has it in its own picture, and only the drop is ours. `comes`: it fills up as it arrives.
    fn set(&mut self, cx: &Cx, host: &ContainerVisual, p: &Piece, painted: bool, comes: bool) -> Result<()> {
        let (k, m) = (cx.scale, cx.motion);
        let Some((b, v)) = p.level else {
            if let Some(d) = self.bead.take() {
                host.Children()?.Remove(&d.visual)?;
            }
            return self.bare(host);
        };
        let r = px(p.r, k);
        let to = crate::ui::level_parts(b, v, k);
        let cols = crate::ui::level_colors(&cx.st.pal.panel(), p.tint, p.track);
        let thick = crate::ui::thick(b);
        let drop = if thick { [cols[2]; 2] } else { [cols[1], cols[2]] };
        if self.bead.is_none() {
            let d = Bead::new(cx.gfx, to[0], to[2].w, drop)?;
            host.Children()?.InsertAtTop(&d.visual)?;
            self.bead = Some(d);
        }
        let bead = self.bead.as_ref().unwrap();
        if !painted && self.level.is_none() {
            let part = |i: usize| Frame::new(cx.gfx, (r.w, r.h), 0.0, cols[i]);
            let all = [part(0)?, part(1)?];
            for (f, r) in all.iter().zip(crate::ui::level_parts(b, 0.0, k)) {
                host.Children()?.InsertBelow(&f.visual, &bead.visual)?;
                if comes {
                    f.go(r, r.h / 2.0, None, Duration::ZERO)?;
                }
            }
            self.level = Some(all);
        }
        if self.colors != cols {
            self.colors = cols;
            bead.color(cx.gfx, drop)?;
            for (f, col) in self.level.iter().flatten().zip(cols) {
                f.color(cx.gfx, col)?;
            }
        }
        // A hand on it is followed at once; a jump flows.
        let far = self.level.as_ref().and_then(|a| a[1].at()).map_or(0.0, |a| (a.w - to[1].w).abs());
        let on = if comes { m.retreat() } else { m.retreat().filter(|_| far > 0.05 * b.w * k) };
        for (f, r) in self.level.iter().flatten().zip(to) {
            f.go(r, r.h / 2.0, on, Duration::ZERO)?;
        }
        bead.go(to[0], to[2], on)?;
        self.low = thick && to[2].x < to[0].x + to[0].h;
        if painted {
            self.bare(host)?;
        }
        self.show(cx, self.over)
    }
    fn bare(&mut self, host: &ContainerVisual) -> Result<()> {
        self.level.take().iter().flatten().try_for_each(|f| host.Children()?.Remove(&f.visual))
    }
    fn show(&mut self, cx: &Cx, over: bool) -> Result<()> {
        self.over = over;
        let (out, m) = (over && !self.low, cx.motion);
        self.bead.as_ref().map_or(Ok(()), |d| d.show(out, if out { m.follow() } else { m.feedback() }, m.content_in()))
    }
}
/// Whether the place `at` is that of the line in a piece, if it has one.
fn on_line(p: &Piece, at: Option<Rect>) -> Option<bool> {
    let (b, _) = p.level?;
    Some(at.is_some_and(|r| r.contains(p.r.x + b.cx(), p.r.y + b.cy())))
}
/// What is chosen in a row slides there. `well` is what it lies on.
fn slide(cx: &Cx, host: &ContainerVisual, thumb: &mut Option<Thumb>, well: &Option<Well>, p: &Piece) -> Result<()> {
    let k = cx.scale;
    let Some((r, q, col)) = p.thumb else {
        return thumb.take().map_or(Ok(()), |t| host.Children()?.Remove(&t.visual));
    };
    if thumb.is_none() {
        let t = Thumb::new(cx.gfx)?;
        match well {
            Some(w) => host.Children()?.InsertAbove(&t.visual, &w.visual)?,
            None => host.Children()?.InsertAtBottom(&t.visual)?,
        }
        *thumb = Some(t);
    }
    let t = thumb.as_ref().unwrap();
    t.color(cx.gfx, col)?;
    let at = rect(r.x * k, r.y * k, r.w * k, r.h * k);
    t.go((p.r.w * k, p.r.h * k), at, q * k, [cx.motion.feedback(), cx.motion.panel()])
}
/// Colour runs into a switch, or out of it.
fn pour_into(cx: &Cx, host: &ContainerVisual, well: &mut Option<Well>, p: &Piece) -> Result<()> {
    let k = cx.scale;
    let Some(f) = p.fill else {
        return well.take().map_or(Ok(()), |w| host.Children()?.Remove(&w.visual));
    };
    if well.is_none() {
        let w = Well::new(cx.gfx)?;
        host.Children()?.InsertAtBottom(&w.visual)?;
        *well = Some(w);
    }
    let w = well.as_ref().unwrap();
    let r = px(p.r, k);
    let from = (f.from.0 * k, f.from.1 * k);
    w.color(cx.gfx, f.cols[0], f.cols[1])?;
    w.place((r.w, r.h), f.radius * k, from)?;
    w.fill(f.on, (r.w, r.h), from, if f.on { cx.motion.panel() } else { cx.motion.feedback() })
}

/// Marks the chosen one of a list: a line around it, or, on clear glass, the accent under it.
fn chosen(cx: &Cx, area: (f32, f32), kids: &VisualCollection) -> Result<Frame> {
    let pal = &cx.st.pal;
    if pal.blur > 0.0 {
        let f = Frame::new(cx.gfx, area, 0.0, pal.chosen())?;
        kids.InsertAtBottom(&f.visual)?;
        return Ok(f);
    }
    let f = Frame::new(cx.gfx, area, (2.0 * cx.scale).round(), pal.accent)?;
    kids.InsertAtTop(&f.visual)?;
    Ok(f)
}
impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        // At its sides nothing is cut off: what is round there has a soft edge.
        clip.SetClip(&c.CreateInsetClipWithInsets(-4.0 * k, 0.0, -4.0 * k, 0.0)?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.st.pal.glow)?;
        let under = c.CreateContainerVisual()?;
        scroller.Children()?.InsertAtBottom(&under)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(mybar_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body {
            clip,
            scroller,
            strips: BTreeMap::new(),
            hover,
            ring: None,
            focus: None,
            caret: None,
            thumb,
            area,
            total,
            scroll: 0.0,
            out: Out::default(),
            under,
            flow: None,
            pieces: HashMap::new(),
            gone: vec![],
            touched: None,
            tall: area.h,
            fitted: false,
            covers: vec![],
        })
    }
    /// The same list, now longer or shorter: everything in it stays what it is.
    fn fit(&mut self, cx: &Cx, area: Rect, total: f32) -> Result<()> {
        let k = cx.scale;
        (self.area, self.total) = (area, total);
        self.tall = if self.limit() > 0.0 { area.h } else { self.tall.max(area.h) };
        let a = px(area, k);
        self.clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        self.clip.SetSize(Vector2 { X: a.w, Y: (self.tall * k).round() })?;
        for f in [Some(&self.hover), self.ring.as_ref(), self.focus.as_ref()].into_iter().flatten() {
            f.visual.SetSize(Vector2 { X: a.w, Y: total * k })?;
        }
        let to = self.scroll.clamp(0.0, self.limit());
        if to != self.scroll {
            self.scroll = to;
            glide(&self.scroller, 0.0, -(to * k).round(), cx.motion.follow())?;
        }
        for (i, l) in &self.strips {
            self.soften(cx, l, (strip(*i, total, k).0 * k).round())?;
        }
        self.fitted = true;
        self.mark(k, None)
    }
    /// What scrolls fades at the edges of its place.
    fn soften(&self, cx: &Cx, l: &Layer, y: f32) -> Result<()> {
        let k = cx.scale;
        if self.limit() > 0.0 {
            soft_edges(cx.gfx, l, &self.scroller.cast()?, y, self.area.h * k, self.total * k, 26.0 * k)
        } else {
            l.visual.SetBrush(l.brush())
        }
    }
    /// The colour of what is chosen runs to the next, from where that was touched.
    fn pour(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let Some((r, q)) = self.out.flow else {
            if let Some(f) = self.flow.take() {
                self.under.Children()?.Remove(&f.visual)?;
            }
            return Ok(());
        };
        let to = px(r, k);
        if self.flow.is_none() {
            let f = Flow::new(cx.gfx, to, q * k, cx.st.pal.panel().accent.alpha(0.24))?;
            self.under.Children()?.InsertAtTop(&f.visual)?;
            self.flow = Some(f);
        }
        let f = self.flow.as_ref().unwrap();
        f.resize(self.area.w * k, self.total * k)?;
        if f.at() != to {
            let x = self.touched.take().filter(|t| r.contains(t.0, t.1)).map_or(r.cx(), |t| t.0);
            f.go(cx.gfx, to, x * k, k, cx.motion.drip(false))?;
        }
        Ok(())
    }
    /// What lives by itself comes, moves and goes.
    fn pieces(&mut self, cx: &Cx, w: &What, first: bool) -> Result<()> {
        let (k, m) = (cx.scale, cx.motion);
        let scrolls = self.limit() > 0.0;
        let fitted = std::mem::take(&mut self.fitted);
        let mut old = std::mem::take(&mut self.pieces);
        let mut came = 0;
        for p in self.out.pieces.clone() {
            let r = px(p.r, k);
            let was = old.remove(&p.key);
            let fresh = was.is_none();
            let mut l = match was {
                Some(l) => l,
                None => {
                    let (holder, layer) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                    holder.Children()?.InsertAtTop(&layer.visual)?;
                    if p.under {
                        self.under.Children()?.InsertAtTop(&holder)?;
                    } else {
                        self.scroller.Children()?.InsertBelow(&holder, &self.hover.visual)?;
                    }
                    Lively { holder, layer, line: Line::new(), well: None, thumb: None, over: p.over, r }
                }
            };
            l.holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
            l.layer.paint(p.r.w, p.r.h, k, |q| {
                let mut ui = Ui::new(q, cx.st, cx.ctx);
                views::piece(&mut ui, w, &p.key);
                if let Some((b, v)) = p.level.filter(|_| scrolls) {
                    ui.level(b, v, p.tint, p.track);
                }
                ui.words(rect(0.0, 0.0, p.r.w, p.r.h), &p.words);
            })?;
            let moved = l.r != r;
            if p.over && p.level.is_none() {
                if scrolls && (fitted || fresh || moved) {
                    soft_whole(cx.gfx, &l.holder, &self.scroller.cast()?, r.cy(), self.area.h * k, self.total * k, 26.0 * k)?;
                } else if fitted && !scrolls {
                    fade(&l.holder, None, 1.0, Duration::ZERO, Duration::ZERO)?;
                }
            } else if fitted || (fresh || moved) && scrolls {
                self.soften(cx, &l.layer, r.y)?;
            }
            // What is part of a painted row is there when that is.
            let comes = fresh && !first && !m.reduced && !p.over;
            // What scrolls fades at the edges, and only pictures can do that.
            l.line.set(cx, &l.holder, &p, scrolls, comes)?;
            pour_into(cx, &l.holder, &mut l.well, &p)?;
            slide(cx, &l.holder, &mut l.thumb, &l.well, &p)?;
            if fresh {
                glide(&l.holder, r.x, r.y, None)?;
                let small = p.out_of.as_ref().and_then(|key| self.covers.iter().find(|c| c.0 == *key)).map(|c| px(c.1.offset(-self.area.x, self.scroll - self.area.y), k));
                if let Some(small) = small.filter(|_| comes) {
                    // It grows from where it was small, as wide as its shape asks for.
                    let s = small.h / r.h;
                    go(&l.holder, h!("Offset.X"), Some(small.cx() - r.w * s / 2.0), r.x, m.follow(), Duration::ZERO)?;
                    go(&l.holder, h!("Offset.Y"), Some(small.y), r.y, m.follow(), Duration::ZERO)?;
                    scale(&l.holder, Some(s), 1.0, m.follow(), Duration::ZERO)?;
                    fade(&l.holder, Some(0.0), 1.0, m.content_in(), Duration::ZERO)?;
                } else if comes && p.under {
                    fade(&l.holder, Some(0.0), 1.0, m.content_in() * 2, Duration::ZERO)?;
                } else if comes {
                    // One after another they slip out from under what is above.
                    let after = m.content_in().mul_f32(0.3 * (1.0 + came as f32).min(6.0));
                    came += 1;
                    if p.fill.is_some() {
                        // A button swells where it is.
                        l.holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: r.h / 2.0, Z: 0.0 })?;
                        scale(&l.holder, Some(0.7), 1.0, m.follow(), after)?;
                    } else {
                        go(&l.holder, h!("Offset.Y"), Some(r.y - 24.0 * k), r.y, m.panel(), after)?;
                    }
                    fade(&l.holder, Some(0.0), 1.0, m.content_in() * 2, after)?;
                }
            } else if moved {
                // As fast as the glass, or its edge would run over what is last.
                glide(&l.holder, r.x, r.y, m.follow().filter(|_| !p.over))?;
            }
            l.r = r;
            l.over = p.over;
            self.pieces.insert(p.key, l);
        }
        let out = m.popover();
        for (key, l) in old {
            if l.over {
                self.scroller.Children()?.Remove(&l.holder)?;
                continue;
            }
            // A ground stays until the next one covers it.
            let ground = key.starts_with("tint");
            let (after, out) = if ground { (m.content_in() * 2, m.content_in()) } else { (Duration::ZERO, out) };
            if l.well.is_some() {
                l.holder.SetCenterPoint(Vector3 { X: l.r.w / 2.0, Y: l.r.h / 2.0, Z: 0.0 })?;
                scale(&l.holder, None, 0.8, m.retreat(), Duration::ZERO)?;
            } else if !ground {
                go(&l.holder, h!("Offset.Y"), None, l.r.y - 14.0 * k, m.retreat(), Duration::ZERO)?;
            }
            fade(&l.holder, None, 0.0, out, after)?;
            self.gone.push((l.holder, Instant::now() + after + out));
        }
        Ok(())
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let tile = tile(k);
        let last = ((self.total / tile).ceil() as i32 - 1).max(0);
        let from = (((self.scroll - tile * 0.5) / tile).floor() as i32).clamp(0, last);
        let to = (((self.scroll + self.area.h + tile * 0.5) / tile).floor() as i32).clamp(0, last);
        let kids = self.scroller.Children()?;
        let first = self.strips.is_empty();
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let (y, h) = strip(i, self.total, k);
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, cx.gfx.layer()?);
            }
            let l = &self.strips[&i];
            let out = &mut self.out;
            l.paint(self.area.w, h, k, |p| {
                p.inner(rect(0.0, -y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.ctx);
                    views::body(&mut ui, w);
                    *out = ui.out;
                })
            })?;
            if fresh {
                let top = (y * k).round();
                l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                self.soften(cx, l, top)?;
                kids.InsertAbove(&l.visual, &self.under)?;
            }
        }
        if again {
            self.pour(cx)?;
            self.pieces(cx, w, first)?;
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = chosen(cx, (self.area.w * k, self.total * k), &kids)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    /// The drop comes out of the line the pointer is on, and goes back into all others.
    fn reach(&mut self, cx: &Cx, at: Option<Rect>) -> Result<()> {
        for p in &self.out.pieces {
            let (Some(on), Some(l)) = (on_line(p, at), self.pieces.get_mut(&p.key)) else { continue };
            l.line.show(cx, on)?;
        }
        Ok(())
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        beyond(self.total, self.area.h)
    }
    /// Put the mark on the right edge where the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        let y = (self.area.h - h) * self.scroll / self.limit().max(1.0);
        self.thumb.SetSize(Vector2 { X: (3.0 * k).round(), Y: h * k })?;
        glide(&self.thumb, ((self.area.w - 4.0) * k).round(), y * k, spring)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        // Show for a moment where we are.
        self.mark(cx.scale, spring)?;
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(mybar_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
}

struct Dripping {
    what: Drops,
    buds: Buds,
    mark: Frame,
    names: Layer,
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    /// Below what is painted.
    low: ContainerVisual,
    /// And on top of it.
    high: ContainerVisual,
    grounds: HashMap<String, Ground>,
    /// Painted with twice the detail, so that it stays sharp while it is larger.
    fine: bool,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    sprites: HashMap<String, Live>,
    drops: Option<Dripping>,
    /// It takes the place of one just like it, so nothing makes an entrance.
    still: bool,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    pub out: Out,
}

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        let low = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&low)?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        let high = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&high)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            above,
            chrome,
            low,
            high,
            grounds: HashMap::new(),
            fine: false,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            marquee: None,
            sprites: HashMap::new(),
            drops: None,
            still: false,
            gone: vec![],
            turned: false,
            held: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = cx.motion.content_out();
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            for v in [&self.root, &self.above] {
                if views::hangs(w) {
                    glass.hang(v, p.w, p.h)?;
                } else if *w == What::Island(mybar_core::config::Island::Apps) {
                    glass.lead(v, p.w, p.h)?;
                } else {
                    glass.pin(v, p.w, p.h)?;
                }
            }
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let mut out = Out::default();
        self.draw(cx, w, (at.w, at.h), &mut out)?;
        let covers = self.out.sprites.iter().filter(|s| matches!(s.draw, Drawn::Art(..))).map(|s| (s.key.clone(), s.r)).collect();
        self.out = out;
        self.parts(cx)?;
        self.sprites(cx)?;
        self.settle(cx)?;
        self.drops(cx)?;
        match self.out.body {
            Some((area, total)) => {
                let other = self.body.as_ref().is_none_or(|b| b.area != area || b.total != total);
                if let Some(b) = self.body.as_mut().filter(|b| !swap && views::lives(w) && b.area.w == area.w) {
                    if other {
                        b.fit(cx, area, total)?;
                    }
                } else if swap || other {
                    let was = self.body.take();
                    let mut b = Body::new(cx, &self.root, area, total)?;
                    if swap {
                        b.scroll = 0.0;
                        fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                    } else if let Some(old) = was {
                        self.drop_part(&old.clip);
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                    }
                    // It must be in its place before it is seen for the first time.
                    b.mark(k, None)?;
                    self.body = Some(b);
                }
                let b = self.body.as_mut().unwrap();
                b.covers = covers;
                b.paint(cx, w, true)?;
            }
            None => {
                if let Some(b) = self.body.take() {
                    if swap {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn draw(&self, cx: &Cx, what: &What, (w, h): (f32, f32), out: &mut Out) -> Result<()> {
        let k = cx.scale;
        self.chrome.paint(w, h, if self.fine { k * 2.0 } else { k }, |p| {
            let mut ui = Ui::new(p, cx.st, cx.ctx);
            views::draw(&mut ui, what);
            *out = ui.out;
        })?;
        if self.fine {
            self.chrome.stretch()?;
            self.chrome.visual.SetSize(Vector2 { X: w * k, Y: h * k })?;
        }
        Ok(())
    }
    /// More detail for as long as it is larger than usual.
    pub fn refine(&mut self, cx: &Cx, w: &What, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.fine, on) == on {
            return Ok(());
        }
        self.draw(cx, w, (self.size.w / cx.scale, self.size.h / cx.scale), &mut Out::default())
    }

    fn parts(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = chosen(cx, area, &kids)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.drop_part(&w.2.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.drop_part(&w.2.visual);
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.drop_part(&m.2.visual);
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// What moves below the painted part: colour in switches and in thick lines.
    fn settle(&mut self, cx: &Cx) -> Result<()> {
        let mut old = std::mem::take(&mut self.grounds);
        for p in &self.out.pieces {
            let mut g = match old.remove(&p.key) {
                Some(g) => g,
                None => {
                    let holder = cx.gfx.compositor.CreateContainerVisual()?;
                    let host = if p.over { &self.high } else { &self.low };
                    host.Children()?.InsertAtTop(&holder)?;
                    Ground { holder, line: Line::new(), well: None, thumb: None, words: None }
                }
            };
            let r = px(p.r, cx.scale);
            g.holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
            glide(&g.holder, r.x, r.y, None)?;
            g.line.set(cx, &g.holder, p, false, false)?;
            pour_into(cx, &g.holder, &mut g.well, p)?;
            slide(cx, &g.holder, &mut g.thumb, &g.well, p)?;
            if !p.words.is_empty() {
                if g.words.is_none() {
                    let l = cx.gfx.layer()?;
                    g.holder.Children()?.InsertAtTop(&l.visual)?;
                    g.words = Some(l);
                }
                let all = rect(0.0, 0.0, p.r.w, p.r.h);
                g.words.as_ref().unwrap().paint(all.w, all.h, cx.scale, |q| Ui::new(q, cx.st, cx.ctx).words(all, &p.words))?;
            }
            self.grounds.insert(p.key.clone(), g);
        }
        old.values().try_for_each(|g| g.holder.Parent()?.Children()?.Remove(&g.holder))
    }

    /// Pills run out of the field the first time, and only the chosen one changes from then on.
    fn drops(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal) = (cx.scale, &cx.st.pal);
        if self.drops.as_ref().is_some_and(|o| self.out.drops.as_ref().is_none_or(|d| d.to != o.what.to || d.from != o.what.from)) {
            let old = self.drops.take().unwrap();
            for v in [old.buds.visual.cast::<Visual>()?, old.mark.visual.cast()?, old.names.visual.cast()?] {
                self.drop_part(&v);
            }
            self.still = true;
        }
        let Some(d) = self.out.drops.clone().filter(|d| !d.to.is_empty()) else { return Ok(()) };
        let row = rect(d.to[0].x, d.to[0].y, d.to[d.to.len() - 1].right() - d.to[0].x, d.to[0].h);
        let fresh = self.drops.is_none();
        if fresh {
            let time = if self.still { Duration::ZERO } else { cx.motion.drip(false).mul_f32(0.9) };
            let to: Vec<Rect> = d.to.iter().map(|r| px(*r, k)).collect();
            let buds = Buds::new(cx.gfx, (self.size.w, self.size.h), px(d.from, k), &to, pal.raised, k, time)?;
            let mark = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, pal.accent)?;
            let names = cx.gfx.layer()?;
            let at = px(row, k);
            names.visual.SetOffset(Vector3 { X: at.x, Y: at.y, Z: 0.0 })?;
            let kids = self.root.Children()?;
            kids.InsertAtTop(&buds.visual)?;
            kids.InsertAtTop(&mark.visual)?;
            kids.InsertAtTop(&names.visual)?;
            if !time.is_zero() {
                fade(&names.visual, Some(0.0), 1.0, time.mul_f32(0.4), time.mul_f32(0.3))?;
            }
            mark.go(px(d.to[d.on], k), d.to[d.on].h / 2.0 * k, None, Duration::ZERO)?;
            if !time.is_zero() {
                fade(&mark.visual, Some(0.0), 1.0, time.mul_f32(0.35), time.mul_f32(0.45))?;
            }
            self.drops = Some(Dripping { what: d.clone(), buds, mark, names });
        }
        let o = self.drops.as_mut().unwrap();
        if fresh || o.what != d || o.names.stale() {
            o.mark.go(px(d.to[d.on], k), d.to[d.on].h / 2.0 * k, cx.motion.panel(), Duration::ZERO)?;
            o.names.paint(row.w, row.h, k, |p| d.names(p, pal, (row.x, row.y)))?;
            o.what = d;
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, &cx.st.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let ground = if matches!(s.draw, Drawn::Mark | Drawn::Arrow(_) | Drawn::Art(..)) { r.h / 2.0 } else { self.ground(cx, r.h) };
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: ground, Z: 0.0 })?;
                    }
                    if let Drawn::Arrow(up) = s.draw {
                        let to = if up { 180.0 } else { 0.0 };
                        go(&l.visual, h!("RotationAngleInDegrees"), None, to, cx.motion.panel().filter(|_| !fresh), Duration::ZERO)?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, GROWTH)?;
                        }
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if matches!(s.draw, Drawn::Art(..)) && !fresh && live.sprite.r.w != s.r.w {
                        // From one place to the other it grows or shrinks as it glides.
                        l.visual.SetCenterPoint(Vector3::default())?;
                        scale(&l.visual, Some(live.sprite.r.w / s.r.w), 1.0, cx.motion.follow(), Duration::ZERO)?;
                    }
                    if fresh && !first {
                        // A cover waits until the glass has got to where it lies.
                        let after = if matches!(s.draw, Drawn::Art(..)) { cx.motion.content_in().mul_f32(0.6) } else { Duration::ZERO };
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), after)?;
                        // Words would only be a blur.
                        let from = match s.draw {
                            Drawn::Words(..) => 0.94,
                            Drawn::Art(..) => 0.86,
                            _ => 0.35,
                        };
                        scale(&l.visual, Some(from), 1.0, cx.motion.bounce(), after)?;
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, s) in old {
            let v: Visual = match (&s.pic, &s.dot) {
                (Some((holder, l)), _) => {
                    // One cover fades into the next.
                    if !matches!(s.sprite.draw, Drawn::Art(..)) {
                        zoom(&l.visual, None, 0.4, out)?;
                    }
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, x: f32, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), (s.r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.edge == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = if cx.st.cfg.bar.edge == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.edge == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw == Drawn::Mark).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        if let (Some((x, y)), Some(b), Place::Body(_)) = (at, &mut self.body, p) {
            b.touched = Some((x - b.area.x, y - b.area.y + b.scroll));
        }
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.r, s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.st.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match (p, &self.body) {
            (Place::Body(_), Some(b)) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(Place::Body);
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        let chrome = (0..self.out.spots.len()).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, s.glow?))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| {
            spring.filter(|_| {
                f.at().is_some_and(|a| (a.w - r.w).abs() < 1.0 && (a.cx() - r.cx()).abs().min((a.cy() - r.cy()).abs()) < 1.0 && (a.cx() - r.cx()).hypot(a.cy() - r.cy()) < r.w.max(r.h) * 1.6)
            })
        };
        let line = p.and_then(|p| self.spot(p)).filter(|s| s.role == crate::ui::Role::Slider).map(|s| s.r);
        let inner = matches!(p, Some(Place::Body(_)));
        if let Some(b) = &mut self.body {
            b.reach(cx, line.filter(|_| inner))?;
        }
        for p in &self.out.pieces {
            if let (Some(on), Some(g)) = (on_line(p, line.filter(|_| !inner)), self.grounds.get_mut(&p.key)) {
                g.line.show(cx, on)?;
            }
        }
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, cx.st.pal.glow)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.high)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &self.body {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !done[1]) {
            b.hover.hide(time)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring?.0, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The pointer may be anywhere on the page.
    pub fn scroll(&mut self, cx: &Cx, w: &What, by: f32) -> Result<bool> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.body.as_mut().filter(|b| b.limit() > 0.0) {
            Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| true),
            None => Ok(false),
        }
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        let mut next = self.gone.iter().map(|g| g.2).min();
        if let Some(b) = &mut self.body {
            let kids = b.scroller.Children().ok();
            b.gone.retain(|(v, t)| {
                if now >= *t {
                    let _ = v.Parent().and_then(|p| p.Children()).or(kids.clone().ok_or(Error::empty())).map(|k| k.Remove(v));
                }
                now < *t
            });
            next = next.into_iter().chain(b.gone.iter().map(|g| g.1)).min();
        }
        next
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        glass.style(style, views::radius(what, r.h) * cx.scale, &views::palette(cx.st, what))?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what), swapped: false, page: Page::new(cx, &glass)?, glass, old: vec![], rect: r };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(cx, &s.glass, what, r, false)?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(&self.what, r.h) * cx.scale }
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, style: &GlassStyle, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        if change == views::Change::InPlace && other && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        // An island that turns into a panel, or back, is other glass.
        if other && matches!(self.what, What::Island(_)) != matches!(what, What::Island(_)) {
            self.glass.style(style, views::radius(what, r.h) * cx.scale, &views::palette(cx.st, what))?;
        }
        self.what = what.clone();
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list cross-fades.
            self.key = key;
            self.swapped = true;
            self.page.paint(cx, &self.glass, what, r, true)?;
        } else if change == views::Change::Page {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &self.glass)?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                let f = chosen(cx, (px(r, cx.scale).w, px(r, cx.scale).h), &next.root.Children()?)?;
                f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                next.size = px(r, cx.scale);
                self.glass.pin(&next.root, next.size.w, next.size.h)?;
                self.glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring = Some(f);
            }
            next.paint(cx, &self.glass, what, r, false)?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            if !into.is_zero() {
                let (ax, ay) = self.glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.95), 1.0, into * 3)?;
                }
            }
            let was = std::mem::replace(&mut self.page, next);
            was.leave(out)?;
            self.old.push((was, Instant::now() + out));
        } else if sized || other || dirty & views::topics(what) != 0 {
            self.page.paint(cx, &self.glass, what, r, false)?;
        }
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), spring)
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, views::radius(&self.what, self.rect.h) * cx.scale, &views::palette(cx.st, &self.what))?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        next.still = true;
        next.paint(cx, &self.glass, &self.what, self.rect, false)?;
        if let (Some(b), Some(old)) = (&mut next.body, &self.page.body) {
            b.resume(cx, &self.what, old.scroll)?;
        }
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_rounding_leaves_does_not_scroll() {
        assert_eq!((beyond(112.0, 111.99998), beyond(112.0, 111.4), beyond(100.0, 112.0)), (0.0, 0.0, 0.0));
        assert_eq!(beyond(168.0, 112.0), 56.0);
    }
    #[test]
    fn strips_meet_without_sharing_a_pixel() {
        for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for size in [0.88, 1.0, 1.14, 1.3] {
                let k: f32 = screen * size;
                for i in 0..20 {
                    let (y, h) = strip(i, 1e5, k);
                    let next = strip(i + 1, 1e5, k).0;
                    assert_eq!((y * k).round() + (h * k).ceil(), (next * k).round(), "strip {i} at {k}");
                    assert!(((y * k) - (y * k).round()).abs() < 0.01);
                }
            }
        }
    }
}
