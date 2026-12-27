//! Glass as a liquid: while a panel drips out of its island, one outline runs around both.
//!
//! The outline is worked out once, as a film of paths of the same build. The compositor blends one into
//! the next, so this moves without the program, like everything else.
use crate::gfx::Gfx;
use crate::glass::{span, Bare, Chrome, Shape};
use smooth_goo::{Birth, Blob, Contour, AWAY};
use smooth_shapes::{rect, Rect};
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

/// Two closed figures of cubic curves. The points are the controls of quadratic ones, see [`Contour`].
fn path(gfx: &Gfx, pieces: &[Contour; 2]) -> Result<CompositionPath> {
    let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let third = |a: (f32, f32), p: (f32, f32)| v(a.0 + (p.0 - a.0) * 2.0 / 3.0, a.1 + (p.1 - a.1) * 2.0 / 3.0);
    unsafe {
        let g = gfx.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.SetFillMode(D2D1_FILL_MODE_WINDING);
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
    pub fn new(gfx: &Rc<Gfx>, chromes: [&Rc<Chrome>; 2], island: Shape, panel: Shape, back: bool, scale: f32, time: Duration) -> Result<Goo> {
        let c = &gfx.compositor;
        let birth = Birth { island: blob(island), panel: blob(panel), back, scale };
        let film = birth.film();
        let first = film.first().ok_or(E_NOTIMPL)?;
        let geo = c.CreatePathGeometryWithPath(&path(gfx, &first.pieces)?)?;
        let run = c.CreatePathKeyFrameAnimation()?;
        let even = c.CreateLinearEasingFunction()?;
        for f in &film {
            run.InsertKeyFrameWithEasingFunction(f.at, &path(gfx, &f.pieces)?, &even)?;
        }
        run.SetDuration(span(time))?;

        let look = chromes[0];
        let whole = look.rim.Size()?;
        let visual = c.CreateContainerVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(whole)?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        // Only as much as it ever covers: blur costs by the pixel.
        let b = bounds(film.iter().flat_map(|f| f.pieces.iter().flatten()).filter(|p| **p != AWAY));
        for v in [&look.backdrop, &look.tint] {
            let s = c.CreateSpriteVisual()?;
            s.SetBrush(&v.Brush()?)?;
            // A picture of the wallpaper is as big as the screen and has to stay where it is.
            if v == &look.backdrop && look.backdrop.Size()? == whole {
                s.SetSize(whole)?;
            } else {
                s.SetOffset(Vector3 { X: b.x, Y: b.y, Z: 0.0 })?;
                s.SetSize(Vector2 { X: b.w, Y: b.h })?;
            }
            body.Children()?.InsertAtTop(&s)?;
        }
        let rim = c.CreateShapeVisual()?;
        rim.SetSize(whole)?;
        let line = c.CreateSpriteShapeWithGeometry(&geo)?;
        line.SetStrokeThickness(1.0)?;
        line.SetStrokeBrush(&look.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.StrokeBrush()?)?;
        rim.Shapes()?.Append(&line)?;
        visual.Children()?.InsertAtTop(&body)?;
        visual.Children()?.InsertAtTop(&rim)?;

        geo.StartAnimation(h!("Path"), &run)?;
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
        Shape { rect: rect(b.x, b.y, b.w, b.h), radius: b.r }
    }
}
impl Drop for Goo {
    fn drop(&mut self) {
        if let Ok(p) = self.visual.Parent() {
            let _ = p.Children().and_then(|k| k.Remove(&self.visual));
        }
    }
}

fn bounds<'a>(points: impl Iterator<Item = &'a (f32, f32)>) -> Rect {
    let (l, t, r, b) = points.fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
    rect(l.floor(), t.floor(), (r - l).ceil() + 1.0, (b - t).ceil() + 1.0)
}
