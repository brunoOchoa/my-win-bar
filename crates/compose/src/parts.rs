//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, scale, span, ui_color};
use crate::painter::TextStyle;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// The drop a line is held by. It swells out of the end of the colour and sinks back into it.
pub struct Bead {
    /// As wide as the line, so that nothing of it is seen beyond.
    pub visual: ContainerVisual,
    ball: ShapeVisual,
    shapes: [CompositionSpriteShape; 2],
    wide: f32,
    /// How small it is while nobody sees it.
    flat: f32,
    at: Cell<Option<f32>>,
    out: Cell<bool>,
}
impl Bead {
    /// `line` in pixels, and how wide the drop on it is. On a line that is higher than that it is only a bright spot.
    pub fn new(gfx: &Gfx, line: Rect, wide: f32, cols: [Color; 2]) -> Result<Bead> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let ball = c.CreateShapeVisual()?;
        let side = wide * 3.0;
        ball.SetSize(v2(side, side))?;
        ball.SetCenterPoint(v3(side / 2.0, side / 2.0))?;
        ball.SetOpacity(0.0)?;
        let inside = line.h > wide;
        let body = if inside {
            let dot = c.CreateEllipseGeometry()?;
            dot.SetRadius(v2(wide / 2.0, wide / 2.0))?;
            c.CreateSpriteShapeWithGeometry(&dot)?
        } else {
            c.CreateSpriteShapeWithGeometry(&c.CreatePathGeometryWithPath(&crate::goo::path(gfx, &[smooth_goo::bead(wide / 2.0, line.h / 2.0)])?)?)?
        };
        let eye = c.CreateEllipseGeometry()?;
        eye.SetRadius(v2(wide * 0.18, wide * 0.18))?;
        let eye = c.CreateSpriteShapeWithGeometry(&eye)?;
        for s in [&body, &eye] {
            s.SetOffset(v2(side / 2.0, side / 2.0))?;
            ball.Shapes()?.Append(s)?;
        }
        visual.Children()?.InsertAtTop(&ball)?;
        // What it draws after itself ends with the line. Its own edge is soft and needs a little more than that.
        visual.SetClip(&c.CreateInsetClipWithInsets(-1.0, 0.0, -wide, 0.0)?)?;
        let b = Bead { visual, ball, shapes: [body, eye], wide, flat: if inside { 0.1 } else { line.h / wide }, at: Cell::new(None), out: Cell::new(false) };
        b.color(gfx, cols)?;
        Ok(b)
    }
    pub fn color(&self, gfx: &Gfx, cols: [Color; 2]) -> Result<()> {
        self.shapes.iter().zip(cols).try_for_each(|(s, col)| s.SetFillBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?))
    }
    /// Along the line, to where `ball` is.
    pub fn go(&self, line: Rect, ball: Rect, on: Option<Spring>) -> Result<()> {
        let side = self.wide * 3.0;
        self.visual.SetOffset(v3(line.x, line.cy() - side / 2.0))?;
        self.visual.SetSize(v2(line.w, side))?;
        let x = ball.cx() - line.x - side / 2.0;
        if self.at.replace(Some(x)) != Some(x) {
            glide(&self.ball, x, 0.0, on)?;
        }
        Ok(())
    }
    /// Swell out of the line, or sink back into it.
    pub fn show(&self, out: bool, on: Option<Spring>, time: Duration) -> Result<()> {
        if self.out.replace(out) == out {
            return Ok(());
        }
        let flat = self.flat;
        let (from, to) = if out { (Some(flat), 1.0) } else { (None, flat) };
        scale(&self.ball, from, to, on, Duration::ZERO)?;
        // Going back it is seen until it is no higher than the line.
        fade(&self.ball, None, out as u8 as f32, time / 3, if out { Duration::ZERO } else { time })
    }
}

/// A place that fills with colour when it is switched on: that wells up in one point of it, and runs back there.
pub struct Well {
    pub visual: ContainerVisual,
    geo: CompositionRoundedRectangleGeometry,
    base: SpriteVisual,
    drop: ShapeVisual,
    round: CompositionEllipseGeometry,
    shape: CompositionSpriteShape,
    is: Cell<Option<(bool, f32)>>,
}
impl Well {
    pub fn new(gfx: &Gfx) -> Result<Well> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        visual.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (base, drop) = (c.CreateSpriteVisual()?, c.CreateShapeVisual()?);
        let round = c.CreateEllipseGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&round)?;
        drop.Shapes()?.Append(&shape)?;
        visual.Children()?.InsertAtTop(&base)?;
        visual.Children()?.InsertAtTop(&drop)?;
        Ok(Well { visual, geo, base, drop, round, shape, is: Cell::new(None) })
    }
    pub fn color(&self, gfx: &Gfx, base: Color, col: Color) -> Result<()> {
        self.base.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(base))?)?;
        self.shape.SetFillBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)
    }
    /// How large it is, and where in it the colour comes from.
    pub fn place(&self, size: (f32, f32), radius: f32, from: (f32, f32)) -> Result<()> {
        let s = v2(size.0, size.1);
        self.visual.SetSize(s)?;
        self.base.SetSize(s)?;
        self.drop.SetSize(s)?;
        self.geo.SetSize(s)?;
        self.geo.SetCornerRadius(v2(radius, radius))?;
        self.shape.SetOffset(v2(from.0, from.1))
    }
    pub fn fill(&self, on: bool, size: (f32, f32), from: (f32, f32), spring: Option<Spring>) -> Result<()> {
        // As far as the furthest corner.
        let far = from.0.max(size.0 - from.0).hypot(from.1.max(size.1 - from.1)) + 1.0;
        let was = self.is.replace(Some((on, far)));
        if was == Some((on, far)) {
            return Ok(());
        }
        let to = if on { far } else { 0.0 };
        let spring = spring.filter(|_| was.is_some());
        // Coming back it starts at the edge, not beyond.
        [h!("Radius.X"), h!("Radius.Y")].into_iter().try_for_each(|n| go(&self.round, n, None, to, spring, Duration::ZERO))
    }
}

/// What slides from place to place in a row and is drawn long on its way, as one end of it is ahead of the other.
pub struct Thumb {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    at: Cell<Option<Rect>>,
}
impl Thumb {
    pub fn new(gfx: &Gfx) -> Result<Thumb> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        let props = c.CreatePropertySet()?;
        for n in [h!("a"), h!("b"), h!("w")] {
            props.InsertScalar(n, 0.0)?;
        }
        let geo = c.CreateRoundedRectangleGeometry()?;
        for (n, e) in [(h!("Offset.X"), h!("Min(p.a, p.b)")), (h!("Size.X"), h!("Abs(p.a - p.b) + p.w"))] {
            let e = c.CreateExpressionAnimationWithExpression(e)?;
            e.SetReferenceParameter(h!("p"), &props)?;
            geo.StartAnimation(n, &e)?;
        }
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        visual.Shapes()?.Append(&shape)?;
        Ok(Thumb { visual, props, geo, shape, at: Cell::new(None) })
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        self.shape.SetFillBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)
    }
    /// `area`: how large the row is. Both ends take the springs, the first of which is the faster one.
    pub fn go(&self, area: (f32, f32), r: Rect, radius: f32, on: [Option<Spring>; 2]) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        self.visual.SetSize(v2(area.0, area.1))?;
        put(&self.geo, h!("Offset.Y"), r.y)?;
        put(&self.geo, h!("Size.Y"), r.h)?;
        self.geo.SetCornerRadius(v2(radius, radius))?;
        put(&self.props, h!("w"), r.w)?;
        // Another size is another row.
        let same = was.is_some_and(|w| (w.w, w.h, w.y) == (r.w, r.h, r.y));
        for (n, s) in [h!("a"), h!("b")].into_iter().zip(on) {
            go(&self.props, n, None, r.x, s.filter(|_| same), Duration::ZERO)?;
        }
        Ok(())
    }
}
/// Something in a list that is no picture gets fainter as a whole where the pictures around it fade. `mid`: where its middle is.
pub fn soft_whole(gfx: &Gfx, v: &impl Interface, scroller: &Visual, mid: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let top = format!("Clamp(({mid} + s.Offset.Y) / Max(Clamp(-s.Offset.Y, 0, {soft}), 0.01), 0, 1)");
    let bottom = format!("Clamp(({view} - {mid} - s.Offset.Y) / Max(Clamp({total} - {view} + s.Offset.Y, 0, {soft}), 0.01), 0, 1)");
    let e = gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("{top} * {bottom}")))?;
    e.SetReferenceParameter(h!("s"), scroller)?;
    v.cast::<Visual>()?.StartAnimation(h!("Opacity"), &e)
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32) -> Result<()> {
        let c = v.Compositor()?;
        let near = "Max(0, 1 - Abs(this.Target.Offset.X + this.Target.Size.X / 2 - l.x) / r)";
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}
