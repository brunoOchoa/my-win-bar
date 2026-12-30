//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::bend::{bend, edge_pixels, Bent};
use crate::effect::Effect;
use crate::gfx::Gfx;
use crate::goo::Goo;
use mybar_goo::lens::Lens;
use mybar_motion::{Animated, Spring};
use mybar_shapes::color::{Color, Palette};
use mybar_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource};
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// What is behind the window, as clear as the colours want it; for those that want the system's blur, the same as `Live`.
    Clear(CompositionVisualSurface),
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow_reach: f32,
    gfx: Rc<Gfx>,
    strength: f32,
    /// One for each roundness, painted when it is first needed.
    shadows: RefCell<Vec<(u32, CompositionNineGridBrush)>>,
    glosses: RefCell<Vec<(u32, u32, CompositionNineGridBrush)>>,
    edges: Edges,
    scale: f32,
}
/// Masks of bent edges, by corner and band.
type Edges = Rc<RefCell<Vec<((u32, u32, u32), CompositionNineGridBrush)>>>;
impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        Ok(GlassStyle { backdrop, shadow_reach: (40.0 * scale).round(), gfx: gfx.clone(), strength, shadows: Default::default(), glosses: Default::default(), edges: Default::default(), scale })
    }
    /// The shadow of glass with such corners. A rounder one would show dark tips of a shadow made for a sharper one.
    fn shadow(&self, corner: f32) -> Result<CompositionNineGridBrush> {
        let (gfx, reach, corner) = (&self.gfx, self.shadow_reach, corner.round());
        if let Some(s) = self.shadows.borrow().iter().find(|s| s.0 == corner as u32) {
            return Ok(s.1.clone());
        }
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels((n, n), reach, corner, self.strength, true);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        self.shadows.borrow_mut().push((corner as u32, nine.clone()));
        Ok(nine)
    }
    /// The light along the inside of the edge.
    fn gloss(&self, corner: f32, much: f32) -> Result<CompositionNineGridBrush> {
        let (gfx, corner, key) = (&self.gfx, corner.round().max(4.0), (much * 100.0) as u32);
        if let Some(s) = self.glosses.borrow().iter().find(|s| (s.0, s.1) == (corner as u32, key)) {
            return Ok(s.2.clone());
        }
        let n = (corner * 2.0) as u32 + 2;
        let px = gloss_pixels((n, n), corner, self.scale, much);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(corner)?;
        nine.SetSource(layer.brush())?;
        self.glosses.borrow_mut().push((corner as u32, key, nine.clone()));
        Ok(nine)
    }
}

/// Where the edge is bent, for any size of glass with such a corner.
fn edge(gfx: &Rc<Gfx>, made: &Edges, l: &Lens) -> Result<CompositionNineGridBrush> {
    let corner = l.corner();
    let key = (corner as u32, l.radius.round() as u32, l.band.round() as u32);
    if let Some(e) = made.borrow().iter().find(|e| e.0 == key) {
        return Ok(e.1.clone());
    }
    let n = corner * 2.0 + 2.0;
    let px = edge_pixels(&l.resized(n, n));
    let layer = gfx.layer()?;
    layer.paint(n, n, 1.0, |p| p.raw(n as u32, n as u32, &px))?;
    layer.stretch()?;
    let nine = gfx.compositor.CreateNineGridBrush()?;
    nine.SetInsets(corner)?;
    nine.SetSource(layer.brush())?;
    made.borrow_mut().push((key, nine.clone()));
    Ok(nine)
}

/// How far `(x, y)` is outside a rounded box in the middle of a picture, `margin` from its edges, and which way is out.
fn away((x, y): (u32, u32), (w, h): (u32, u32), margin: f32, corner: f32) -> (f32, (f32, f32)) {
    let half = (w as f32 / 2.0, h as f32 / 2.0);
    let (px, py) = (x as f32 + 0.5 - half.0, y as f32 + 0.5 - half.1);
    let (qx, qy) = (px.abs() - half.0 + margin + corner, py.abs() - half.1 + margin + corner);
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
    let (nx, ny) = if qx > 0.0 && qy > 0.0 {
        let l = qx.hypot(qy);
        (qx / l, qy / l)
    } else if qx > qy {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    (d, (nx * px.signum(), ny * py.signum()))
}
/// Thick glass gathers light where it bends: a hair of it along the top and the bottom, which is gone towards the sides, and a breath below.
pub fn gloss_pixels((w, h): (u32, u32), corner: f32, scale: f32, much: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (d, (_, ny)) = away((x, y), (w, h), 0.0, corner);
            let deep = (-d).max(0.0);
            // It has to be over where the picture begins to be stretched.
            let end = (1.0 - deep / corner).clamp(0.0, 1.0) * (1.0 - d).clamp(0.0, 1.0);
            // Below there is less of it.
            let lit = ny.abs().powi(3) * if ny < 0.0 { 1.0 } else { 0.7 };
            let e = deep / scale;
            let a = (0.34 * lit * (-e / 1.1).exp() + 0.1 * (0.3 + 0.7 * lit) * (-e / 4.5).exp()) * end * much;
            let v = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            out.extend_from_slice(&[v; 4]);
        }
    }
    out
}
/// A shadow without an edge of its own, a little below what throws it. `hollow`: none under the glass itself, or that would be dark
/// whenever it lets something through.
pub(crate) fn shadow_pixels((w, h): (u32, u32), reach: f32, corner: f32, strength: f32, hollow: bool) -> Vec<u8> {
    let half = (w as f32 / 2.0, h as f32 / 2.0);
    let far = |px: f32, py: f32| {
        let (qx, qy) = (px.abs() - half.0 + reach + corner, py.abs() - half.1 + reach + corner);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5 - half.0, y as f32 + 0.5 - half.1);
            let low = if hollow { reach * 0.16 } else { 0.0 };
            let (d, below) = (far(px, py), far(px, py - low));
            // It ends within the picture on all sides.
            let end = (1.0 - d.max(0.0) / reach).clamp(0.0, 1.0);
            let t = (1.0 - (below / reach).clamp(0.0, 1.0)) * end.sqrt();
            let a = (0.25 * t.powi(3) + 0.07 * (1.0 - (d / (reach * 0.12)).clamp(0.0, 1.0)).powi(2)) * strength;
            let a = if hollow { a * (d + 1.5).clamp(0.0, 1.0) } else { a }.clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

/// Everything of a glass but its content. It is out of sight while liquid takes its place.
pub(crate) struct Chrome {
    pub backdrop: SpriteVisual,
    /// Over it, along the edge: the same, bent and hardly blurred.
    pub edge: SpriteVisual,
    pub tint: SpriteVisual,
    pub gloss: SpriteVisual,
    pub shadow: SpriteVisual,
    pub rim: ShapeVisual,
    /// What makes the brush of `backdrop`, when that depends on where it is.
    pub clear: RefCell<Option<Clear>>,
    /// What `backdrop` and `edge` show, when the glass bends it.
    pub bent: RefCell<Option<Bent>>,
    /// How far the shadow reaches.
    pub reach: Cell<f32>,
    hidden: Cell<u32>,
}
/// Looks through at what is behind. The brush has to know where it is painted.
#[derive(Clone)]
pub(crate) struct Clear {
    surface: CompositionVisualSurface,
    sigma: f32,
    pal: Palette,
    scale: f32,
    edges: Edges,
}
impl Clear {
    /// So much has to be painted around the glass, or the blur along its edge would know nothing of what lies beyond.
    pub fn margin(&self) -> f32 {
        (self.sigma * 3.0).ceil()
    }
    /// For something with its corner at `at`. The first one is the picture, for moving it.
    pub fn brush(&self, c: &Compositor, at: (f32, f32)) -> Result<(CompositionSurfaceBrush, CompositionEffectBrush)> {
        let b = self.picture(c, at)?;
        let e = through(c, &b.cast()?, &self.pal, self.sigma)?;
        Ok((b, e))
    }
    fn picture(&self, c: &Compositor, at: (f32, f32)) -> Result<CompositionSurfaceBrush> {
        let b = c.CreateSurfaceBrushWithSurface(&self.surface)?;
        b.SetStretch(CompositionStretch::None)?;
        b.SetHorizontalAlignmentRatio(0.0)?;
        b.SetVerticalAlignmentRatio(0.0)?;
        b.SetOffset(Vector2 { X: -at.0, Y: -at.1 })?;
        Ok(b)
    }
}
/// Where the picture of a shadow goes for glass at `r`.
pub(crate) fn cast(r: Rect, reach: f32) -> (Vector3, Vector2) {
    (Vector3 { X: r.x - reach, Y: r.y - reach, Z: 0.0 }, Vector2 { X: r.w + reach * 2.0, Y: r.h + reach * 2.0 })
}
/// Keeps a chrome out of sight for as long as it lives.
pub(crate) struct Bare(Rc<Chrome>);
impl Bare {
    pub fn new(c: &Rc<Chrome>) -> Bare {
        c.hidden.set(c.hidden.get() + 1);
        c.apply();
        Bare(c.clone())
    }
}
impl Drop for Bare {
    fn drop(&mut self) {
        self.0.hidden.set(self.0.hidden.get() - 1);
        self.0.apply();
    }
}
impl Chrome {
    fn apply(&self) {
        let on = self.hidden.get() == 0;
        for v in [&self.backdrop, &self.edge, &self.tint, &self.gloss, &self.shadow] {
            let _ = v.SetIsVisible(on);
        }
        let _ = self.rim.SetIsVisible(on);
    }
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    pub(crate) chrome: Rc<Chrome>,
    /// While it is liquid.
    goo: RefCell<Option<Goo>>,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    /// How large it can get before clear glass needs another picture.
    covered: Cell<(f32, f32)>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    swollen: Cell<f32>,
    nudged: Cell<f32>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, edge, tint, gloss) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &edge, &tint, &gloss] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
        rim.Shapes()?.Append(&dark(c, &line.cast()?)?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            chrome: Rc::new(Chrome { backdrop, edge, tint, gloss, shadow, rim, clear: RefCell::new(None), bent: RefCell::new(None), reach: Cell::new(0.0), hidden: Cell::new(0) }),
            goo: RefCell::new(None),
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            covered: Cell::new((0.0, 0.0)),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            swollen: Cell::new(1.0),
            nudged: Cell::new(0.0),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.chrome.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.chrome.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Clear glass of up to that size. The compositor keeps a blurred picture at the size it was first seen in, and pulls its last lines
    /// over whatever the glass grows by. So it is made large enough from the start; what is too much lies outside the glass.
    /// `rests` is where it is going.
    fn cover(&self, w: f32, h: f32, rests: Shape) -> Result<()> {
        let clear = self.chrome.clear.borrow().clone();
        let Some(l) = clear else { return Ok(()) };
        // A spring goes a little too far.
        // An even number more, so that the picture lies on whole pixels.
        let more = |n: f32| n + (n * 0.025).ceil() * 2.0;
        let (w, h) = (more(w), more(h));
        self.covered.set((w, h));
        if l.pal.bends && rests.rect.w >= 4.0 && rests.rect.h >= 4.0 && self.bent(&l, rests, (w, h)).is_ok() {
            return Ok(());
        }
        self.chrome.bent.replace(None);
        self.chrome.edge.SetBrush(None)?;
        let m = l.margin();
        let (picture, brush) = l.brush(&self.gfx.compositor, (0.0, 0.0))?;
        picture.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector2({w} * g.ax - g.px + {m}, {h} * g.ay - g.py + {m})")))?)?;
        let v = &self.chrome.backdrop;
        v.StopAnimation(h!("Size"))?;
        v.SetSize(Vector2 { X: w + m * 2.0, Y: h + m * 2.0 })?;
        v.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax - {m}, g.py - {h} * g.ay - {m}, 0)")))?)?;
        v.SetBrush(&brush)
    }
    fn bent(&self, l: &Clear, rests: Shape, room: (f32, f32)) -> Result<()> {
        let c = &self.gfx.compositor;
        let lens = Lens::new(rests.rect.w, rests.rect.h, rests.radius, l.scale);
        let made = bend(&self.gfx, &l.surface.SourceVisual()?, |e| self.expr(&HSTRING::from(e)), &lens, room, l.sigma)?;
        let look = |of: &CompositionSurfaceBrush, mask: Option<CompositionNineGridBrush>| -> Result<CompositionEffectBrush> {
            let a = || CompositionEffectSourceParameter::Create(h!("behind"))?.cast::<IGraphicsEffectSource>();
            let mut fx = seen(&a, &l.pal)?;
            if mask.is_some() {
                fx = Effect::within(fx.cast()?, CompositionEffectSourceParameter::Create(h!("edge"))?.cast()?);
            }
            let b = c.CreateEffectFactory(&fx)?.CreateBrush()?;
            b.SetSourceParameter(h!("behind"), of)?;
            if let Some(m) = mask {
                b.SetSourceParameter(h!("edge"), &m)?;
            }
            Ok(b)
        };
        let (inside, along) = (look(&made.inside, None)?, look(&made.edge, Some(edge(&self.gfx, &l.edges, &lens)?))?);
        let v = &self.chrome.backdrop;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        v.SetBrush(&inside)?;
        self.chrome.edge.SetBrush(&along)?;
        self.chrome.bent.replace(Some(made));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    /// `radius` is that of its corners once it rests, in pixels.
    pub fn style(&self, s: &GlassStyle, radius: f32, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        // Over other glass, a sharp picture of the desktop would hide what is there.
        let clear = match &s.backdrop {
            Backdrop::Clear(surface) if p.blur > 0.0 && self.frost.borrow().is_none() => {
                Some(Clear { surface: surface.clone(), sigma: p.blur * s.scale, pal: *p, scale: s.scale, edges: s.edges.clone() })
            }
            _ => None,
        };
        self.chrome.clear.replace(clear.clone());
        self.chrome.bent.replace(None);
        self.chrome.edge.SetBrush(None)?;
        match &s.backdrop {
            Backdrop::Clear(_) if clear.is_some() => {
                let now = self.target();
                self.cover(now.rect.w, now.rect.h, now)?;
            }
            Backdrop::Live | Backdrop::Clear(_) => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    self.chrome.backdrop.SetBrush(&through(c, &behind.cast()?, p, 0.0)?)?;
                } else {
                    self.chrome.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) if p.slope < 1.0 => self.chrome.backdrop.SetBrush(&through(c, b, p, 0.0)?)?,
            Backdrop::Wallpaper(b) => self.chrome.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.chrome.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live | Backdrop::Clear(_));
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.scale * 20.0))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.chrome.backdrop.StopAnimation(h!("Offset"))?;
            self.chrome.backdrop.StopAnimation(h!("Size"))?;
            self.chrome.backdrop.SetOffset(Vector3::default())?;
            self.chrome.backdrop.SetSize(self.chrome.rim.Size()?)?;
        } else if clear.is_none() {
            self.chrome.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.chrome.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, col) in p.tint {
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
        }
        self.chrome.tint.SetBrush(&tint)?;
        self.chrome.gloss.SetBrush(&s.gloss(radius, p.gloss)?)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
        for (at, col) in p.rim {
            rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
        }
        self.chrome.rim.Shapes()?.GetAt(1)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;
        let around = Color::BLACK.alpha(if p.bends { AROUND } else { 0.0 });
        self.chrome.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(around))?)?;

        self.chrome.shadow.SetBrush(&s.shadow(radius)?)?;
        self.chrome.reach.set(s.shadow_reach);
        let r = s.shadow_reach;
        self.chrome.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r}, 0)")))?)?;
        self.chrome.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.chrome.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    /// Tie content to the upper edge instead: it rises and sinks with it, and what is new below is uncovered.
    pub fn hang(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - g.h * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    /// Tie it to the left edge: what stands in a row stays where it is when the row gets longer or shorter at its end.
    pub fn lead(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        // Liquid runs to where it was sent. If that is no longer the place, the glass goes on by itself.
        if self.goo.borrow().is_some() && self.values.borrow().iter().zip(target).any(|(a, t)| a.target() != t) {
            self.dry();
        }
        let (w, h) = self.covered.get();
        // The bent corners of something large would lie over each other in something small.
        let tight = self.chrome.bent.borrow().as_ref().is_some_and(|b| b.corner * 2.0 > s.rect.w.min(s.rect.h).max(4.0) + 2.0);
        if s.rect.w > w || s.rect.h > h || tight {
            let was = self.shape(now).rect;
            self.cover(s.rect.w.max(was.w), s.rect.h.max(was.h), s)?;
        }
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        self.swollen.set(1.0);
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)?;
        self.dry();
        Ok(())
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        self.stretch(on)
    }
    /// Grow around its middle; 1 to go back.
    pub fn swell(&self, by: f32, on: Option<Spring>) -> Result<()> {
        if self.swollen.replace(by) == by {
            return Ok(());
        }
        self.stretch(on)
    }
    fn stretch(&self, on: Option<Spring>) -> Result<()> {
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, self.swollen.get() * if self.pressed.get() { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Make room for a neighbour, by so many pixels.
    pub fn nudge(&self, dx: f32, on: Option<Spring>) -> Result<()> {
        if self.nudged.replace(dx) == dx {
            return Ok(());
        }
        go(&self.root, h!("Offset.X"), None, dx, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Drip out of another glass. `under` is the layer in which the liquid flows, below what is in that glass.
    pub fn drip(&self, from: &Glass, under: &ContainerVisual, scale: f32, time: Duration) -> Result<()> {
        self.show()?;
        let goo = Goo::new(&self.gfx, [&self.chrome, &from.chrome], (from.target(), from.swollen.get()), self.target(), false, scale, time)?;
        under.Children()?.InsertAtBottom(&goo.visual)?;
        let clip = goo.clip()?;
        self.goo.replace(Some(goo));
        self.root.SetClip(&clip)?;
        for v in [&self.content, &self.above] {
            fade(v, Some(0.0), 1.0, time.mul_f32(0.34), time.mul_f32(0.21))?;
        }
        Ok(())
    }
    /// Be drawn back into it, from wherever the liquid is.
    pub fn drain(&self, into: &Glass, under: &ContainerVisual, scale: f32, time: Duration) -> Result<()> {
        let now = self.goo.borrow().as_ref().map_or_else(|| self.target(), |g| g.shape(Instant::now()));
        let goo = Goo::new(&self.gfx, [&self.chrome, &into.chrome], (into.target(), into.swollen.get()), now, true, scale, time)?;
        under.Children()?.InsertAtBottom(&goo.visual)?;
        let clip = goo.clip()?;
        self.goo.replace(Some(goo));
        self.root.SetClip(&clip)?;
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        for v in [&self.content, &self.above] {
            fade(v, None, 0.0, time.mul_f32(0.35), Duration::ZERO)?;
        }
        Ok(())
    }
    /// Come out of a neighbour: from `seed`, which lies within it, to where it belongs. What is on it follows a little later.
    pub fn bud(&self, seed: Shape, on: Option<Spring>, time: Duration) -> Result<()> {
        let to = self.target();
        self.show()?;
        self.move_to(seed, None)?;
        self.move_to(to, on)?;
        for v in [&self.content, &self.above] {
            fade(v, Some(0.0), 1.0, time.mul_f32(0.4), time.mul_f32(0.2))?;
        }
        Ok(())
    }
    /// Go back into it. There it is gone without a trace.
    pub fn withdraw(&self, seed: Shape, on: Option<Spring>, time: Duration) -> Result<()> {
        self.move_to(seed, on)?;
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        for v in [&self.content, &self.above] {
            fade(v, None, 0.0, time.mul_f32(0.35), Duration::ZERO)?;
        }
        Ok(())
    }
    /// Be glass again, at once.
    pub fn dry(&self) {
        if self.goo.take().is_some() {
            let _ = self.root.SetClip(None);
            for v in [&self.content, &self.above] {
                let _ = put(v, h!("Opacity"), 1.0);
            }
        }
    }
    /// Lean to a side and fade, as something that is pulled away does.
    pub fn lean(&self, degrees: f32, seen: f32, on: Option<Spring>) -> Result<()> {
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        go(&self.root, h!("RotationAngleInDegrees"), None, degrees, on, Duration::ZERO)?;
        go(&self.root, h!("Opacity"), None, seen, on, Duration::ZERO)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`, a `drip` or a `drain`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        let wet = self.goo.borrow().as_ref().map(|g| g.until);
        if self.fade_until.get().is_none() {
            if let Some(t) = wet {
                if now < t {
                    return Ok(Some(t));
                }
                self.dry();
            }
        }
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// What is behind the glass, in the colours it has through it.
fn through(c: &Compositor, behind: &CompositionBrush, p: &Palette, sigma: f32) -> Result<CompositionEffectBrush> {
    let src = || -> Result<IGraphicsEffectSource> {
        let a = CompositionEffectSourceParameter::Create(h!("behind"))?.cast()?;
        if sigma > 0.0 {
            Effect::blur(a, sigma).cast()
        } else {
            Ok(a)
        }
    };
    let brush = c.CreateEffectFactory(&seen(&src, p)?)?.CreateBrush()?;
    brush.SetSourceParameter(h!("behind"), behind)?;
    Ok(brush)
}
fn seen(src: &dyn Fn() -> Result<IGraphicsEffectSource>, p: &Palette) -> Result<IGraphicsEffect> {
    // Raw blur washes colours out; put some life back.
    if p.fade > 0.0 {
        return Ok(Effect::saturation(Effect::shaded(src, p.slope, p.fade)?.cast()?, p.life));
    }
    let fx = Effect::saturation(src()?, p.life);
    Ok(if p.slope < 1.0 { Effect::level(fx.cast()?, p.slope, p.lift) } else { fx })
}
/// How dark the hairline around bending glass is, on both sides of the bright one.
const AROUND: f32 = 0.2;
pub(crate) fn dark(c: &Compositor, along: &CompositionGeometry) -> Result<CompositionSpriteShape> {
    let s = c.CreateSpriteShapeWithGeometry(along)?;
    s.SetStrokeThickness(3.0)?;
    Ok(s)
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
