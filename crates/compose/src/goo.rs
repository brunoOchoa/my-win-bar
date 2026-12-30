//! Glass as a liquid: while a panel drips out of its island, one outline runs around both.
//!
//! The outline is worked out once, as a film of paths of the same build. The compositor blends one into
//! the next, so this moves without the program, like everything else.
use crate::gfx::Gfx;
use crate::glass::{cast, dark, span, ui_color, Bare, Chrome, Glass, Shape};
use mybar_goo::{outline, Birth, Blob, Bud, Contour, Pour, Spurt, AWAY};
pub use mybar_goo::{Cling, Jet};
use mybar_shapes::color::{Color, Palette};
use mybar_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// How a Direct2D geometry is handed to the compositor.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Source(ID2D1Geometry);
impl IGeometrySource2D_Impl for Source_Impl {}
impl IGeometrySource2DInterop_Impl for Source_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// Closed figures of cubic curves. The points are the controls of quadratic ones, see [`Contour`].
pub(crate) fn path(gfx: &Gfx, pieces: &[Contour]) -> Result<CompositionPath> {
    figures(gfx, pieces, D2D1_FILL_MODE_WINDING)
}
fn figures(gfx: &Gfx, pieces: &[Contour], fill: D2D1_FILL_MODE) -> Result<CompositionPath> {
    let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let third = |a: (f32, f32), p: (f32, f32)| v(a.0 + (p.0 - a.0) * 2.0 / 3.0, a.1 + (p.1 - a.1) * 2.0 / 3.0);
    unsafe {
        let g = gfx.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.SetFillMode(fill);
        for line in pieces {
            let Some(&last) = line.last() else { continue };
            let mut from = mid(last, line[0]);
            s.BeginFigure(v(from.0, from.1), D2D1_FIGURE_BEGIN_FILLED);
            for (i, &p) in line.iter().enumerate() {
                let to = mid(p, line[(i + 1) % line.len()]);
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: third(from, p), point2: third(to, p), point3: v(to.0, to.1) });
                from = to;
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        s.Close()?;
        let source: IGeometrySource2D = Source(g.cast()?).into();
        CompositionPath::Create(&source)
    }
}

fn blob(s: Shape) -> Blob {
    Blob::new(s.rect.x, s.rect.y, s.rect.w, s.rect.h, s.radius)
}

/// The line runs along the inside of the edge.
fn inner(s: Shape) -> Shape {
    Shape { rect: s.rect.inset(0.5, 0.5), radius: s.radius - 0.5 }
}
fn outer(b: Blob) -> Rect {
    rect(b.x, b.y, b.w, b.h).inset(-0.5, -0.5)
}

/// The colours of a rim, from its upper left to its lower right.
fn stops(of: &Chrome) -> Result<Vec<(f32, windows::UI::Color)>> {
    colours(&of.rim.Shapes()?.GetAt(1)?.cast::<CompositionSpriteShape>()?.StrokeBrush()?.cast()?)
}
/// One tint for a panel and its island, `b` around both, in which each has the colours it has at rest: nothing changes when the glass
/// takes the place of the liquid. They pass into each other in the gap.
fn tint(c: &Compositor, chromes: [&Chrome; 2], [panel, island]: [Rect; 2], b: Rect) -> Result<CompositionLinearGradientBrush> {
    let brush = c.CreateLinearGradientBrush()?;
    brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    let mut parts = vec![(chromes[0], panel)];
    if island.y >= panel.bottom() {
        parts.push((chromes[1], island));
    } else if island.bottom() <= panel.y {
        parts.insert(0, (chromes[1], island));
    }
    for (of, r) in parts {
        for (at, col) in colours(&of.tint.Brush()?.cast()?)? {
            let at = ((r.y + r.h * at - b.y) / b.h.max(1.0)).clamp(0.0, 1.0);
            brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, col)?)?;
        }
    }
    Ok(brush)
}
fn colours(b: &CompositionLinearGradientBrush) -> Result<Vec<(f32, windows::UI::Color)>> {
    let s = b.ColorStops()?;
    (0..s.Size()?).map(|i| s.GetAt(i).and_then(|s| Ok((s.Offset()?, s.Color()?)))).collect()
}
fn sample(v: &[(f32, windows::UI::Color)], at: f32) -> windows::UI::Color {
    let Some(i) = v.iter().position(|s| s.0 >= at) else { return v.last().map_or_else(Default::default, |s| s.1) };
    let (a, b) = (v[i.saturating_sub(1)], v[i]);
    let t = ((at - a.0) / (b.0 - a.0).max(1e-4)).clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    windows::UI::Color { A: mix(a.1.A, b.1.A), R: mix(a.1.R, b.1.R), G: mix(a.1.G, b.1.G), B: mix(a.1.B, b.1.B) }
}

pub(crate) struct Goo {
    pub visual: ContainerVisual,
    pub until: Instant,
    geo: CompositionPathGeometry,
    birth: Birth,
    start: Instant,
    time: Duration,
    /// The glass that the liquid stands for: the panel and its island.
    _bare: [Bare; 2],
}

impl Goo {
    pub fn new(gfx: &Rc<Gfx>, chromes: [&Rc<Chrome>; 2], (island, swell): (Shape, f32), panel: Shape, back: bool, scale: f32, time: Duration) -> Result<Goo> {
        let c = &gfx.compositor;
        let birth = Birth { island: blob(inner(island)), panel: blob(inner(panel)), back, scale, swell };
        let film = birth.film();
        let first = film.first().ok_or(E_NOTIMPL)?;
        // The line runs along the inside of the edge, and what is under it has to be there as well.
        let geo = c.CreatePathGeometryWithPath(&path(gfx, &first.grown(0.5))?)?;
        let run = c.CreatePathKeyFrameAnimation()?;
        let even = c.CreateLinearEasingFunction()?;
        for f in &film {
            run.InsertKeyFrameWithEasingFunction(f.at, &path(gfx, &f.grown(0.5))?, &even)?;
        }
        run.SetDuration(span(time))?;
        // The first or the last picture in which they are apart.
        let mut torn = film.iter().filter(|f| f.torn);
        let edge = if back { torn.next_back() } else { torn.next() };

        let look = chromes[0];
        let whole = look.rim.Size()?;
        let visual = c.CreateContainerVisual()?;
        // The shadows run along below, or they would all be there at once in the end.
        let low = shadow(&visual, chromes[1], island.rect)?;
        let shade = shadow(&visual, look, panel.rect)?;
        let (offset, size, dark, down) = (c.CreateVector3KeyFrameAnimation()?, c.CreateVector2KeyFrameAnimation()?, c.CreateScalarKeyFrameAnimation()?, c.CreateVector3KeyFrameAnimation()?);
        let steps = (birth.time() * 60.0).ceil() as usize;
        for i in 0..=steps {
            let at = i as f32 / steps as f32;
            let m = birth.at(at * birth.time());
            let (o, s) = cast(outer(m.panel), look.reach.get());
            down.InsertKeyFrameWithEasingFunction(at, cast(outer(m.island), chromes[1].reach.get()).0, &even)?;
            offset.InsertKeyFrameWithEasingFunction(at, o, &even)?;
            size.InsertKeyFrameWithEasingFunction(at, s, &even)?;
            dark.InsertKeyFrameWithEasingFunction(at, m.shadow, &even)?;
        }
        offset.SetDuration(span(time))?;
        size.SetDuration(span(time))?;
        dark.SetDuration(span(time))?;
        down.SetDuration(span(time))?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(whole)?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        // Only as much as it ever covers: blur costs by the pixel.
        let b = bounds(film.iter().flat_map(|f| f.pieces.iter().flatten()).filter(|p| **p != AWAY));
        for v in [&look.backdrop, &look.tint] {
            let s = c.CreateSpriteVisual()?;
            let clear = look.clear.borrow().clone().filter(|_| v == &look.backdrop);
            let m = clear.as_ref().map_or(0.0, |l| l.margin());
            let b = b.inset(-m, -m);
            match clear {
                Some(l) => s.SetBrush(&l.brush(c, (b.x, b.y))?.1)?,
                None if v == &look.tint => s.SetBrush(&tint(c, [look, chromes[1]], [panel.rect, island.rect], b)?)?,
                None => s.SetBrush(&v.Brush()?)?,
            }
            // A picture of the wallpaper is as big as the screen and has to stay where it is.
            if v == &look.backdrop && look.backdrop.Size()? == whole {
                s.SetSize(whole)?;
            } else {
                s.SetOffset(Vector3 { X: b.x, Y: b.y, Z: 0.0 })?;
                s.SetSize(Vector2 { X: b.w, Y: b.h })?;
            }
            body.Children()?.InsertAtTop(&s)?;
            if v == &look.backdrop {
                // What bends is there while a piece is on its own, and at the end exactly as the glass that takes its place.
                for (k, (of, r)) in chromes.iter().zip([panel.rect, island.rect]).enumerate() {
                    let keys = match (k, back) {
                        (0, false) => vec![(0.0, 0.0), (0.6, 0.0), (1.0, 1.0)],
                        (0, true) => vec![(0.0, 1.0), (0.3, 0.0)],
                        _ => vec![(0.0, 1.0), (0.15, 0.0), (0.7, 0.0), (1.0, 1.0)],
                    };
                    let a = c.CreateScalarKeyFrameAnimation()?;
                    for (at, v) in keys {
                        a.InsertKeyFrameWithEasingFunction(at, v, &even)?;
                    }
                    a.SetDuration(span(time))?;
                    if let Some(l) = lens(of, r)? {
                        l.StartAnimation(h!("Opacity"), &a)?;
                        body.Children()?.InsertAtTop(&l)?;
                    }
                }
            }
        }
        let rim = c.CreateShapeVisual()?;
        rim.SetSize(whole)?;
        // Each piece has a rim of its own. Where it tears, they look as the one around both did, and then turn into
        // the ones that the glass has at rest.
        let mut lines = vec![];
        for (k, of) in chromes.iter().enumerate() {
            let one = c.CreatePathGeometryWithPath(&path(gfx, &first.pieces[k..=k])?)?;
            let run = c.CreatePathKeyFrameAnimation()?;
            for f in &film {
                run.InsertKeyFrameWithEasingFunction(f.at, &path(gfx, &f.pieces[k..=k])?, &even)?;
            }
            run.SetDuration(span(time))?;
            let line = c.CreateSpriteShapeWithGeometry(&one)?;
            line.SetStrokeThickness(1.0)?;
            let brush = c.CreateLinearGradientBrush()?;
            brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            brush.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
            let own = stops(of)?;
            let turn = edge.map(|f| (f, bounds(f.pieces.iter().flatten()), bounds(f.pieces[k].iter())));
            for &(s, col) in &own {
                let stop = c.CreateColorGradientStopWithOffsetAndColor(s, col)?;
                brush.ColorStops()?.Append(&stop)?;
                let Some((f, all, me)) = turn else { continue };
                let p = ((me.x + me.w * s - all.x) / all.w.max(1.0) + (me.y + me.h * s - all.y) / all.h.max(1.0)) / 2.0;
                let shared = sample(&stops(look)?, p);
                let a = c.CreateColorKeyFrameAnimation()?;
                // As one, the first of them runs around everything with the colours it always has.
                let joined = if k == 0 { col } else { shared };
                let keys = if back {
                    [(0.0, col), (f.at, shared), ((f.at + 0.001).min(1.0), joined), (1.0, joined)]
                } else {
                    [(0.0, joined), ((f.at - 0.001).max(0.0), joined), (f.at, shared), ((f.at + 0.2).min(1.0), col)]
                };
                for (at, col) in keys {
                    a.InsertKeyFrameWithEasingFunction(at, col, &even)?;
                }
                a.SetDuration(span(time))?;
                stop.StartAnimation(h!("Color"), &a)?;
            }
            line.SetStrokeBrush(&brush)?;
            rim.Shapes()?.Append(&around(c, of, &one.cast()?)?)?;
            rim.Shapes()?.Append(&line)?;
            lines.push((one, run));
        }
        // The light inside the edge belongs to pieces with an edge of their own. Where they are one it is gone.
        let apart = edge.map_or(if back { 0.2 } else { 0.8 }, |f| f.at);
        let mut lights = vec![];
        for (k, of) in chromes.iter().enumerate() {
            let s = c.CreateSpriteVisual()?;
            s.SetBrush(&of.gloss.Brush()?)?;
            body.Children()?.InsertAtTop(&s)?;
            let (offset, size, seen) = (c.CreateVector3KeyFrameAnimation()?, c.CreateVector2KeyFrameAnimation()?, c.CreateScalarKeyFrameAnimation()?);
            for i in 0..=steps {
                let at = i as f32 / steps as f32;
                let m = birth.at(at * birth.time());
                let r = outer(if k == 0 { m.panel } else { m.island });
                offset.InsertKeyFrameWithEasingFunction(at, Vector3 { X: r.x, Y: r.y, Z: 0.0 }, &even)?;
                size.InsertKeyFrameWithEasingFunction(at, Vector2 { X: r.w, Y: r.h }, &even)?;
                let own = if back { 1.0 - at / apart.max(0.01) } else { (at - apart) / (1.0 - apart).max(0.01) };
                // The island had its light before and has it again after.
                let was = if k == 0 { 0.0 } else { 1.0 - if back { 1.0 - at } else { at } / 0.12 };
                seen.InsertKeyFrameWithEasingFunction(at, own.max(was).clamp(0.0, 1.0), &even)?;
            }
            offset.SetDuration(span(time))?;
            size.SetDuration(span(time))?;
            seen.SetDuration(span(time))?;
            lights.push((s, offset, size, seen));
        }
        visual.Children()?.InsertAtTop(&body)?;
        visual.Children()?.InsertAtTop(&rim)?;

        geo.StartAnimation(h!("Path"), &run)?;
        for (one, run) in &lines {
            one.StartAnimation(h!("Path"), run)?;
        }
        for (s, offset, size, seen) in &lights {
            s.StartAnimation(h!("Offset"), offset)?;
            s.StartAnimation(h!("Size"), size)?;
            s.StartAnimation(h!("Opacity"), seen)?;
        }
        low.StartAnimation(h!("Offset"), &down)?;
        shade.StartAnimation(h!("Offset"), &offset)?;
        shade.StartAnimation(h!("Size"), &size)?;
        shade.StartAnimation(h!("Opacity"), &dark)?;
        let start = Instant::now();
        Ok(Goo { visual, until: start + time, geo, birth, start, time, _bare: chromes.map(Bare::new) })
    }
    /// For what is in the panel: it is seen only where the liquid is.
    pub fn clip(&self) -> Result<CompositionGeometricClip> {
        self.visual.Compositor()?.CreateGeometricClipWithGeometry(&self.geo)
    }
    /// The panel as it is right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / self.time.as_secs_f32().max(0.001);
        let b = self.birth.at(t * self.birth.time()).panel;
        Shape { rect: outer(b), radius: b.r + 0.5 }
    }
}
impl Drop for Goo {
    fn drop(&mut self) {
        if let Ok(p) = self.visual.Parent() {
            let _ = p.Children().and_then(|k| k.Remove(&self.visual));
        }
    }
}

/// The shadow of a glass at `r`, on top of what is in `host` so far.
fn place(v: &ContainerVisual, r: Rect) -> Result<()> {
    v.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
    v.SetSize(Vector2 { X: r.w, Y: r.h })
}
/// What a glass at `r` shows of what is behind, bent, on its own.
fn lens(of: &Chrome, r: Rect) -> Result<Option<ContainerVisual>> {
    if of.bent.borrow().is_none() {
        return Ok(None);
    }
    let c = of.backdrop.Compositor()?;
    let both = c.CreateContainerVisual()?;
    for v in [&of.backdrop, &of.edge] {
        let s = c.CreateSpriteVisual()?;
        s.SetBrush(&v.Brush()?)?;
        s.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        both.Children()?.InsertAtTop(&s)?;
    }
    place(&both, r)?;
    Ok(Some(both))
}
/// The dark hairline around a glass, along another line.
fn around(c: &Compositor, of: &Chrome, along: &CompositionGeometry) -> Result<CompositionSpriteShape> {
    let s = dark(c, along)?;
    s.SetStrokeBrush(&of.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.StrokeBrush()?)?;
    Ok(s)
}
fn shadow(host: &ContainerVisual, of: &Chrome, r: Rect) -> Result<SpriteVisual> {
    let v = host.Compositor()?.CreateSpriteVisual()?;
    v.SetBrush(&of.shadow.Brush()?)?;
    let (o, s) = cast(r, of.reach.get());
    v.SetOffset(o)?;
    v.SetSize(s)?;
    host.Children()?.InsertAtTop(&v)?;
    Ok(v)
}

/// Pills that drip out of the lower edge of a field, one after another. They stay as its colour below what is written on them.
pub struct Buds {
    pub visual: ShapeVisual,
}
impl Buds {
    /// In pixels of a page of the size `area`. Without time they are just there.
    pub fn new(gfx: &Gfx, area: (f32, f32), field: Rect, to: &[Rect], col: Color, scale: f32, time: Duration) -> Result<Buds> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(Vector2 { X: area.0, Y: area.1 })?;
        // The field itself is painted already.
        let clip = c.CreateInsetClip()?;
        clip.SetTopInset(field.bottom())?;
        visual.SetClip(&clip)?;
        let fill = c.CreateColorBrushWithColor(ui_color(col))?;
        let wait = |i: usize| i as f32 * 0.035;
        let all = wait(to.len().saturating_sub(1)) + Bud::TIME;
        let even = c.CreateLinearEasingFunction()?;
        for (i, r) in to.iter().enumerate() {
            let side = 40.0 * scale;
            let stem = Blob::new(r.x - side, field.y, r.w + side * 2.0, field.h, field.h / 2.0);
            let pill = Blob::new(r.x, r.y, r.w, r.h, r.h / 2.0);
            let geo = if time.is_zero() {
                c.CreatePathGeometryWithPath(&path(gfx, &outline(&[pill]))?)?
            } else {
                let film = Bud { stem, to: pill, wait: wait(i), scale }.film(all);
                let geo = c.CreatePathGeometryWithPath(&path(gfx, &film.first().ok_or(E_NOTIMPL)?.pieces)?)?;
                let run = c.CreatePathKeyFrameAnimation()?;
                for f in &film {
                    run.InsertKeyFrameWithEasingFunction(f.at, &path(gfx, &f.pieces)?, &even)?;
                }
                run.SetDuration(span(time))?;
                geo.StartAnimation(h!("Path"), &run)?;
                geo
            };
            let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
            shape.SetFillBrush(&fill)?;
            visual.Shapes()?.Append(&shape)?;
        }
        Ok(Buds { visual })
    }
}

/// What leaves the edge `edge` of the bar at `x`, or falls into it, in pixels of the screen. It is in nobody's way and is over after
/// `time`. Next to the bar it is `glass` like the bar, and takes the colour `drop` as it gets away. Whoever asked for it takes it off then.
pub fn spurt(gfx: &Gfx, (x, edge, up): (f32, f32, bool), jets: &[Jet], [glass, drop]: [Color; 2], (back, skip): (bool, f32), scale: f32, time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let far = (Spurt::REACH * scale).round();
    let visual = c.CreateShapeVisual()?;
    // Its size cuts off what is on the bar, where the bar itself is seen, and the line along the edge.
    visual.SetSize(Vector2 { X: far * 2.0, Y: far })?;
    visual.SetOffset(Vector3 { X: x - far, Y: if up { edge - far } else { edge }, Z: 0.0 })?;
    let deep = 46.0 * scale;
    let stem = Blob::new(0.0, if up { far + 1.0 } else { -deep - 1.0 }, far * 2.0, deep, 6.0);
    let brush = c.CreateLinearGradientBrush()?;
    brush.SetMappingMode(CompositionMappingMode::Absolute)?;
    // A wave is low, so it has to take its colour sooner.
    let turn = if jets.contains(&Jet::Wave) { 9.0 } else { 20.0 } * scale;
    let (from, to) = if up { (far, far - turn) } else { (0.0, turn) };
    brush.SetStartPoint(Vector2 { X: 0.0, Y: from })?;
    brush.SetEndPoint(Vector2 { X: 0.0, Y: to })?;
    for (at, col) in [(0.0, glass), (1.0, drop)] {
        brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
    }
    let even = c.CreateLinearEasingFunction()?;
    for how in jets {
        let film = Spurt { stem, x: far, up, scale, how: *how }.film(back, skip);
        let geo = c.CreatePathGeometryWithPath(&path(gfx, &film.first().ok_or(E_NOTIMPL)?.pieces)?)?;
        let run = c.CreatePathKeyFrameAnimation()?;
        for f in &film {
            run.InsertKeyFrameWithEasingFunction(f.at, &path(gfx, &f.pieces)?, &even)?;
        }
        run.SetDuration(span(time))?;
        geo.StartAnimation(h!("Path"), &run)?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        shape.SetFillBrush(&brush)?;
        visual.Shapes()?.Append(&shape)?;
    }
    let fade = c.CreateScalarKeyFrameAnimation()?;
    for (at, v) in if back { [(0.0, 0.0), (0.3, 1.0), (1.0, 1.0)] } else { [(0.0, 1.0), (0.6, 1.0), (1.0, 0.0)] } {
        fade.InsertKeyFrameWithEasingFunction(at, v, &even)?;
    }
    fade.SetDuration(span(time))?;
    visual.StartAnimation(h!("Opacity"), &fade)?;
    visual.cast()
}

/// The colour under the chosen row of a list. It pours from one to the next.
pub struct Flow {
    pub visual: ShapeVisual,
    shape: CompositionSpriteShape,
    radius: f32,
    at: Cell<Rect>,
}
impl Flow {
    pub fn new(gfx: &Gfx, at: Rect, radius: f32, col: Color) -> Result<Flow> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        let shape = c.CreateSpriteShape()?;
        shape.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        visual.Shapes()?.Append(&shape)?;
        let f = Flow { visual, shape, radius, at: Cell::new(at) };
        f.rest(gfx)?;
        Ok(f)
    }
    pub fn at(&self) -> Rect {
        self.at.get()
    }
    pub fn resize(&self, w: f32, h: f32) -> Result<()> {
        self.visual.SetSize(Vector2 { X: w, Y: h })
    }
    fn blob(&self, r: Rect) -> Blob {
        Blob::new(r.x, r.y, r.w, r.h, self.radius)
    }
    fn rest(&self, gfx: &Gfx) -> Result<()> {
        self.shape.SetGeometry(&gfx.compositor.CreatePathGeometryWithPath(&path(gfx, &outline(&[self.blob(self.at.get())]))?)?)
    }
    /// `x`: where it falls. Without time it is just there.
    pub fn go(&self, gfx: &Gfx, to: Rect, x: f32, scale: f32, time: Duration) -> Result<()> {
        let from = self.at.replace(to);
        if time.is_zero() || from == to {
            return self.rest(gfx);
        }
        let c = &gfx.compositor;
        let film = Pour { from: self.blob(from), to: self.blob(to), x, scale }.film();
        let geo = c.CreatePathGeometryWithPath(&path(gfx, &film.first().ok_or(E_NOTIMPL)?.pieces)?)?;
        let (run, even) = (c.CreatePathKeyFrameAnimation()?, c.CreateLinearEasingFunction()?);
        for f in &film {
            run.InsertKeyFrameWithEasingFunction(f.at, &path(gfx, &f.pieces)?, &even)?;
        }
        run.SetDuration(span(time))?;
        geo.StartAnimation(h!("Path"), &run)?;
        self.shape.SetGeometry(&geo)
    }
}

/// Several pieces of glass with one outline around them, while one of them is moved by hand. Their
/// bodies, the rim and the shadows are here; what is on them stays theirs. Follows the hand, so the program pours it anew for every frame.
pub struct Pool {
    gfx: Rc<Gfx>,
    below: ContainerVisual,
    rim: ShapeVisual,
    geo: CompositionPathGeometry,
    fill: [SpriteVisual; 2],
    shadows: Vec<(SpriteVisual, f32)>,
    lights: Vec<SpriteVisual>,
    /// What each of them bends.
    lenses: Vec<Option<ContainerVisual>>,
    /// Behind it is a picture of the wallpaper, which stays as big as the screen, see `Goo::new`.
    still: bool,
    /// Behind it is a live picture that has to be told where it is painted.
    picture: Option<CompositionSurfaceBrush>,
    /// All of the screen but the glass that is held: what is under it does not show through.
    around: CompositionPathGeometry,
    roots: Vec<ContainerVisual>,
    last: Vec<Blob>,
    _bare: Vec<Bare>,
}
impl Pool {
    /// The one that is `held` lies above the others, and `covers` what is on them, unless it has nothing to show yet. `under` lies below the glasses, `over` above them.
    pub fn new(gfx: &Rc<Gfx>, glasses: &[&Glass], (held, covers): (usize, bool), p: &Palette, under: &ContainerVisual, over: &ContainerVisual) -> Result<Pool> {
        let c = &gfx.compositor;
        let look = &glasses.first().ok_or(E_NOTIMPL)?.chrome;
        let whole = look.rim.Size()?;
        let geo = c.CreatePathGeometry()?;
        let below = c.CreateContainerVisual()?;
        let shadows = glasses.iter().map(|g| Ok((shadow(&below, &g.chrome, g.target().rect)?, g.chrome.reach.get()))).collect::<Result<_>>()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(whole)?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let fill = [c.CreateSpriteVisual()?, c.CreateSpriteVisual()?];
        let (mut picture, mut lenses) = (None, vec![]);
        for (v, of) in fill.iter().zip([&look.backdrop, &look.tint]) {
            let clear = look.clear.borrow().clone().filter(|_| of == &look.backdrop);
            match clear {
                Some(l) => {
                    let (seen, brush) = l.brush(c, (0.0, 0.0))?;
                    v.SetBrush(&brush)?;
                    picture = Some(seen);
                }
                None => v.SetBrush(&of.Brush()?)?,
            }
            v.SetSize(whole)?;
            body.Children()?.InsertAtTop(v)?;
            if v == &fill[0] {
                for g in glasses {
                    let l = lens(&g.chrome, g.target().rect)?;
                    if let Some(l) = &l {
                        body.Children()?.InsertAtTop(l)?;
                    }
                    lenses.push(l);
                }
            }
        }
        let mut lights = vec![];
        for g in glasses {
            let s = c.CreateSpriteVisual()?;
            s.SetBrush(&g.chrome.gloss.Brush()?)?;
            body.Children()?.InsertAtTop(&s)?;
            lights.push(s);
        }
        let still = look.backdrop.Size()? == whole;
        below.Children()?.InsertAtTop(&body)?;
        let rim = c.CreateShapeVisual()?;
        rim.SetSize(whole)?;
        let line = c.CreateSpriteShapeWithGeometry(&geo)?;
        line.SetStrokeThickness(1.0)?;
        // From the top down: across all of them, only the first would catch the light.
        let brush = c.CreateLinearGradientBrush()?;
        brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, col) in p.rim {
            brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col.alpha(col.a * 0.8)))?)?;
        }
        line.SetStrokeBrush(&brush)?;
        rim.Shapes()?.Append(&around(c, look, &geo.cast()?)?)?;
        rim.Shapes()?.Append(&line)?;
        under.Children()?.InsertAtBottom(&below)?;
        over.Children()?.InsertAtBottom(&rim)?;
        let bare = glasses.iter().map(|g| Bare::new(&g.chrome)).collect();
        let around = c.CreatePathGeometry()?;
        let roots: Vec<_> = glasses.iter().enumerate().filter(|g| covers && g.0 != held).map(|g| g.1.root.clone()).collect();
        for r in &roots {
            r.SetClip(&c.CreateGeometricClipWithGeometry(&around)?)?;
        }
        Ok(Pool { gfx: gfx.clone(), below, rim, geo, fill, shadows, lights, lenses, still, picture, around, roots, last: vec![], _bare: bare })
    }
    /// Where the glasses are now, in the order they were given. The one that is `held` reaches out for the others by `melt` pixels.
    pub fn pour(&mut self, shapes: &[Shape], held: usize, melt: f32) -> Result<()> {
        let mut blobs: Vec<Blob> = shapes.iter().enumerate().filter(|s| s.0 != held).map(|s| blob(inner(*s.1))).collect();
        blobs.extend(shapes.get(held).map(|s| blob(inner(*s)).melting(melt)));
        if blobs == self.last {
            return Ok(());
        }
        if let Some(&hand) = blobs.last() {
            // Each corner twice makes straight lines, see `Contour`.
            let whole = self.rim.Size()?;
            let all = [(0.0, 0.0), (whole.X, 0.0), (whole.X, whole.Y), (0.0, whole.Y)].iter().flat_map(|p| [*p; 2]).collect();
            let mut lines = outline(&[hand.melting(0.0)]);
            lines.push(all);
            self.around.SetPath(&figures(&self.gfx, &lines, D2D1_FILL_MODE_ALTERNATE)?)?;
        }
        let lines = outline(&blobs);
        self.geo.SetPath(&path(&self.gfx, &lines)?)?;
        let b = bounds(lines.iter().flatten());
        for v in &self.fill {
            if v == &self.fill[1] || !self.still {
                v.SetOffset(Vector3 { X: b.x, Y: b.y, Z: 0.0 })?;
                v.SetSize(Vector2 { X: b.w, Y: b.h })?;
            }
        }
        if let Some(p) = &self.picture {
            p.SetOffset(windows_numerics::Vector2 { X: -b.x, Y: -b.y })?;
        }
        for ((v, reach), s) in self.shadows.iter().zip(shapes) {
            let (o, size) = cast(s.rect, *reach);
            v.SetOffset(o)?;
            v.SetSize(size)?;
        }
        for (v, s) in self.lights.iter().zip(shapes) {
            v.SetOffset(Vector3 { X: s.rect.x, Y: s.rect.y, Z: 0.0 })?;
            v.SetSize(Vector2 { X: s.rect.w, Y: s.rect.h })?;
        }
        for (v, s) in self.lenses.iter().zip(shapes) {
            if let Some(v) = v {
                place(v, s.rect)?;
            }
        }
        self.last = blobs;
        Ok(())
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        for r in &self.roots {
            let _ = r.SetClip(None);
        }
        for v in [self.below.cast::<Visual>(), self.rim.cast()].into_iter().flatten() {
            if let Ok(p) = v.Parent() {
                let _ = p.Children().and_then(|k| k.Remove(&v));
            }
        }
    }
}

fn bounds<'a>(points: impl Iterator<Item = &'a (f32, f32)>) -> Rect {
    let (l, t, r, b) = points.fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
    rect(l.floor(), t.floor(), (r - l).ceil() + 1.0, (b - t).ceil() + 1.0)
}
