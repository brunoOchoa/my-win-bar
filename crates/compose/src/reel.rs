//! Live windows as cards in a row, one in front and the others behind it. The window manager draws the
//! windows, and the springs run in its compositor: the program only says where each card is to go.
use crate::gfx::Gfx;
use crate::glass::shadow_pixels;
use crate::painter::{Bitmap, Painter};
use crate::thumbs::{shared, Tree};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_numerics::Matrix3x2;

/// Where a card rests, in pixels of our window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub source: isize,
    /// Its middle.
    pub at: (f32, f32),
    /// In front, before `scale`.
    pub size: (f32, f32),
    pub scale: f32,
    /// How much darker it is than the one in front.
    pub dim: f32,
    pub seen: f32,
}

/// What all cards of a reel have in common.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub radius: f32,
    /// Behind a window that has no picture yet.
    pub base: Color,
    pub rim: Color,
    /// How far the shadow reaches, and how dark it is.
    pub reach: f32,
    pub shadow: f32,
    /// The size of the icon on a card without a picture.
    pub icon: f32,
}

/// The size of a window as the window manager keeps it, also of a minimised one.
pub fn source_size(win: isize, source: isize) -> Option<(f32, f32)> {
    unsafe {
        let id = DwmRegisterThumbnail(HWND(win as _), HWND(source as _)).ok()?;
        let s = DwmQueryThumbnailSourceSize(id);
        let _ = DwmUnregisterThumbnail(id);
        s.ok().filter(|s| s.cx > 0 && s.cy > 0).map(|s| (s.cx as f32, s.cy as f32))
    }
}

/// A movement as pieces of third degree: when each begins, in seconds, and its coefficients.
fn pieces(a: &Animated, now: Instant) -> Vec<(f32, [f32; 4])> {
    const STEP: f32 = 1.0 / 40.0;
    let n = (a.spring.settle(0.0005) / STEP).ceil().clamp(1.0, 80.0) as usize;
    let at = |i: usize| a.at(now + Duration::from_secs_f32(i as f32 * STEP));
    (0..n)
        .map(|i| {
            let ((p, v), (q, w)) = (at(i), at(i + 1));
            let d = (q - p) / STEP;
            (i as f32 * STEP, [p, v, (3.0 * d - 2.0 * v - w) / STEP, (v + w - 2.0 * d) / (STEP * STEP)])
        })
        .collect()
}

struct Item {
    card: Card,
    visual: IDCompositionVisual2,
    x: Animated,
    y: Animated,
    scale: Animated,
    dim: Animated,
    seen: Animated,
    shift: IDCompositionTranslateTransform,
    zoom: IDCompositionScaleTransform,
    group: IDCompositionEffectGroup,
    shade: IDCompositionEffectGroup,
    thumb: isize,
}
impl Drop for Item {
    fn drop(&mut self) {
        if self.thumb != 0 {
            unsafe {
                let _ = DwmUnregisterThumbnail(self.thumb);
            }
        }
    }
}

pub struct Reel {
    // Before the tree their visuals hang in.
    items: Vec<Item>,
    tree: Tree,
    gfx: Rc<Gfx>,
    win: isize,
    look: Look,
    /// From the front to the back, and when the cards are to lie like that.
    order: Vec<isize>,
    order_at: Option<Instant>,
    /// On its way out until then.
    ends: Option<Instant>,
}

impl Reel {
    /// Nothing else may draw on top of the window meanwhile: there is room for one.
    pub fn new(gfx: &Rc<Gfx>, win: isize, look: Look) -> Result<Reel> {
        let tree = Tree::on(HWND(win as _), Some(&gfx.painter_device()))?;
        Ok(Reel { items: vec![], tree, gfx: gfx.clone(), win, look, order: vec![], order_at: None, ends: None })
    }
    pub fn leaving(&self) -> bool {
        self.ends.is_some()
    }
    /// Send every card to its place. `cards` begins with the one in front. The first ones fan out from the middle.
    pub fn show(&mut self, cards: &[Card], icon: impl Fn(isize) -> Option<Rc<Bitmap>>, turn: Option<Spring>, calm: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let first = self.items.is_empty();
        let middle = cards.first().map_or(0.0, |c| c.at.0);
        for c in cards {
            if !self.items.iter().any(|i| i.card.source == c.source) {
                let from = if first { Card { at: (middle + (c.at.0 - middle) * 0.45, c.at.1), scale: c.scale * 0.86, seen: 0.0, ..*c } } else { Card { seen: 0.0, ..*c } };
                let i = self.item(from, icon(c.source))?;
                self.items.push(i);
            }
        }
        for i in &mut self.items {
            // One that is not wanted any more goes where it stands.
            let to = cards.iter().find(|c| c.source == i.card.source).copied().unwrap_or(Card { seen: 0.0, scale: i.card.scale * 0.9, ..i.card });
            i.head(&self.tree, to, turn, calm, now)?;
        }
        let order: Vec<isize> = cards.iter().map(|c| c.source).collect();
        if order != self.order {
            self.order = order;
            match turn.filter(|_| !first) {
                // The one that comes to the front passes the other when they are halfway.
                Some(s) => self.order_at = self.order_at.or(Some(now + Duration::from_secs_f32(1.5 / s.omega))),
                None => self.arrange()?,
            }
        }
        unsafe { self.tree.dev.Commit() }
    }
    /// Lay them on top of each other in the order they are in.
    fn arrange(&mut self) -> Result<()> {
        self.order_at = None;
        let rank = |s: isize| self.order.iter().position(|o| *o == s).unwrap_or(usize::MAX);
        self.items.sort_by_key(|i| std::cmp::Reverse(rank(i.card.source)));
        unsafe {
            self.tree.host.RemoveAllVisuals()?;
            for i in &self.items {
                self.tree.host.AddVisual(&i.visual, false, None)?;
            }
        }
        Ok(())
    }
    /// The front one comes forward while everything fades.
    pub fn leave(&mut self, calm: Option<Spring>, time: Duration) {
        if self.leaving() {
            return;
        }
        let now = Instant::now();
        let front = self.order.first().copied();
        let middle = self.items.iter().find(|i| Some(i.card.source) == front).map_or(0.0, |i| i.card.at.0);
        for i in &mut self.items {
            let c = i.card;
            let to = if Some(c.source) == front { Card { scale: 1.05, seen: 0.0, ..c } } else { Card { at: (middle + (c.at.0 - middle) * 0.7, c.at.1), scale: c.scale * 0.92, seen: 0.0, ..c } };
            let _ = i.head(&self.tree, to, calm, calm, now);
        }
        let _ = unsafe { self.tree.dev.Commit() };
        self.ends = Some(now + time);
    }
    /// Returns when to look again. When it is time to go, `leaving` stays and there is no next time.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        if let Some(t) = self.ends {
            return (now < t).then_some(t);
        }
        if self.order_at.is_some_and(|t| now >= t) {
            let _ = self.arrange().and_then(|_| unsafe { self.tree.dev.Commit() });
        }
        self.order_at
    }

    fn item(&self, c: Card, icon: Option<Rc<Bitmap>>) -> Result<Item> {
        let (dev, l) = (&self.tree.dev, &self.look);
        let (w, h) = c.size;
        unsafe {
            let part = |parent: &IDCompositionVisual2| -> Result<IDCompositionVisual2> {
                let v = dev.CreateVisual()?;
                parent.AddVisual(&v, false, None)?;
                Ok(v)
            };
            let visual = dev.CreateVisual()?;
            let (shift, zoom) = (dev.CreateTranslateTransform()?, dev.CreateScaleTransform()?);
            visual.SetTransform(&dev.CreateTransformGroup(&[Some(zoom.cast()?), Some(shift.cast()?)])?)?;
            let group = dev.CreateEffectGroup()?;
            visual.SetEffect(&group)?;

            // As blurred as it is, a small picture will do.
            const COARSE: f32 = 5.0;
            let shadow = part(&visual)?;
            let small = |v: f32| ((v + 2.0 * l.reach) / COARSE).ceil().max(1.0);
            let (sw, sh) = (small(w), small(h));
            let px = shadow_pixels((sw as u32, sh as u32), l.reach / COARSE, l.radius / COARSE, l.shadow * 1.5, false);
            shadow.SetContent(&self.paint(sw, sh, |p| p.raw(sw as u32, sh as u32, &px))?)?;
            shadow.SetTransform2(&fit(sw, sh, (-w / 2.0 - l.reach, -h / 2.0 - l.reach + l.reach * 0.22, w + 2.0 * l.reach, h + 2.0 * l.reach)))?;

            let edge = part(&visual)?;
            edge.SetClip(&self.round((-w / 2.0 - 1.0, -h / 2.0 - 1.0, w + 2.0, h + 2.0), l.radius + 1.0)?)?;
            self.flat(&part(&edge)?, l.rim, (w + 2.0, h + 2.0))?;

            let body = part(&visual)?;
            body.SetClip(&self.round((-w / 2.0, -h / 2.0, w, h), l.radius)?)?;
            self.flat(&part(&body)?, l.base, (w, h))?;
            // Some windows let what is behind them through, so the icon is only for those without a picture.
            let thumb = self.window(&part(&body)?, c.source, (w, h)).unwrap_or(0);
            if let Some(b) = icon.filter(|_| thumb == 0) {
                let q = l.icon.ceil();
                let v = part(&body)?;
                v.SetContent(&self.paint(q, q, |p| p.image_fit(&b, rect(0.0, 0.0, q, q), 1.0))?)?;
                v.SetTransform2(&place(1.0, -q / 2.0, -q / 2.0))?;
            }
            let veil = part(&body)?;
            self.flat(&veil, Color::BLACK, (w, h))?;
            let shade = dev.CreateEffectGroup()?;
            veil.SetEffect(&shade)?;

            let start = |v: f32| Animated::new(v);
            let i = Item { card: c, visual, x: start(c.at.0), y: start(c.at.1), scale: start(c.scale), dim: start(c.dim), seen: start(c.seen), shift, zoom, group, shade, thumb };
            i.shift.SetOffsetX2(c.at.0)?;
            i.shift.SetOffsetY2(c.at.1)?;
            i.zoom.SetScaleX2(c.scale)?;
            i.zoom.SetScaleY2(c.scale)?;
            i.group.SetOpacity2(c.seen)?;
            i.shade.SetOpacity2(c.dim)?;
            // Behind the others until its turn comes.
            self.tree.host.AddVisual(&i.visual, true, None)?;
            Ok(i)
        }
    }
    /// The live picture of a window. Without one the card shows the icon.
    fn window(&self, into: &IDCompositionVisual2, source: isize, (w, h): (f32, f32)) -> Option<isize> {
        let (sw, sh) = source_size(self.win, source)?;
        let whole = RECT { left: 0, top: 0, right: sw as i32, bottom: sh as i32 };
        const ENABLE_3D: u32 = 0x400_0000;
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
            rcDestination: whole,
            rcSource: whole,
            opacity: 255,
            fVisible: true.into(),
            ..Default::default()
        };
        let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
        unsafe {
            shared()?(HWND(self.win as _), HWND(source as _), 2, &p, self.tree.dev.as_raw(), &mut v, &mut id).ok().ok()?;
            if v.is_null() {
                return None;
            }
            let hung = IUnknown::from_raw(v).cast::<IDCompositionVisual2>().and_then(|v| {
                into.SetTransform2(&fit(sw, sh, (-w / 2.0, -h / 2.0, w, h)))?;
                into.AddVisual(&v, false, None)
            });
            if hung.is_err() {
                let _ = DwmUnregisterThumbnail(id);
                return None;
            }
        }
        Some(id)
    }
    fn paint(&self, w: f32, h: f32, draw: impl FnOnce(&mut Painter)) -> Result<IDCompositionSurface> {
        unsafe {
            let s = self.tree.dev.CreateSurface(w as u32, h as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = s.BeginDraw(None, &mut at)?;
            dc.SetDpi(96.0, 96.0);
            let base = place(1.0, at.x as f32, at.y as f32);
            dc.SetTransform(&base);
            dc.Clear(None);
            draw(&mut Painter::new(&dc, &self.gfx, base, 1.0, (w, h)));
            s.EndDraw()?;
            Ok(s)
        }
    }
    /// One colour all over a place around the middle. A little too large: whoever holds it cuts it off.
    fn flat(&self, v: &IDCompositionVisual2, c: Color, (w, h): (f32, f32)) -> Result<()> {
        const N: f32 = 8.0;
        let s = self.paint(N, N, |p| p.fill(rect(-1.0, -1.0, N + 2.0, N + 2.0), 0.0, c))?;
        unsafe {
            v.SetContent(&s)?;
            v.SetTransform2(&fit(N, N, (-w, -h, w * 2.0, h * 2.0)))
        }
    }
    fn round(&self, (x, y, w, h): (f32, f32, f32, f32), q: f32) -> Result<IDCompositionRectangleClip> {
        unsafe {
            let c = self.tree.dev.CreateRectangleClip()?;
            c.SetLeft2(x)?;
            c.SetTop2(y)?;
            c.SetRight2(x + w)?;
            c.SetBottom2(y + h)?;
            c.SetTopLeftRadiusX2(q)?;
            c.SetTopLeftRadiusY2(q)?;
            c.SetTopRightRadiusX2(q)?;
            c.SetTopRightRadiusY2(q)?;
            c.SetBottomLeftRadiusX2(q)?;
            c.SetBottomLeftRadiusY2(q)?;
            c.SetBottomRightRadiusX2(q)?;
            c.SetBottomRightRadiusY2(q)?;
            Ok(c)
        }
    }
}

fn place(k: f32, x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y }
}
/// Stretch something of a size over a place.
fn fit(w: f32, h: f32, to: (f32, f32, f32, f32)) -> Matrix3x2 {
    Matrix3x2 { M11: to.2 / w, M12: 0.0, M21: 0.0, M22: to.3 / h, M31: to.0, M32: to.1 }
}

impl Item {
    /// Set out for another place, from where it is and as fast as it moves.
    fn head(&mut self, t: &Tree, to: Card, turn: Option<Spring>, calm: Option<Spring>, now: Instant) -> Result<()> {
        self.card = Card { size: self.card.size, ..to };
        unsafe {
            if let Some(a) = go(t, &mut self.x, to.at.0, turn, now)? {
                a.map_or_else(|v| self.shift.SetOffsetX2(v), |a| self.shift.SetOffsetX(&a))?;
            }
            if let Some(a) = go(t, &mut self.y, to.at.1, turn, now)? {
                a.map_or_else(|v| self.shift.SetOffsetY2(v), |a| self.shift.SetOffsetY(&a))?;
            }
            if let Some(a) = go(t, &mut self.scale, to.scale, turn, now)? {
                match a {
                    Ok(a) => {
                        self.zoom.SetScaleX(&a)?;
                        self.zoom.SetScaleY(&a)?;
                    }
                    Err(v) => {
                        self.zoom.SetScaleX2(v)?;
                        self.zoom.SetScaleY2(v)?;
                    }
                }
            }
            if let Some(a) = go(t, &mut self.dim, to.dim, calm, now)? {
                a.map_or_else(|v| self.shade.SetOpacity2(v), |a| self.shade.SetOpacity(&a))?;
            }
            if let Some(a) = go(t, &mut self.seen, to.seen, calm, now)? {
                a.map_or_else(|v| self.group.SetOpacity2(v), |a| self.group.SetOpacity(&a))?;
            }
        }
        Ok(())
    }
}

/// Nothing if the number is on its way there already; else the movement, or the number itself if it goes there at once.
type Way = Option<std::result::Result<IDCompositionAnimation, f32>>;
fn go(t: &Tree, a: &mut Animated, to: f32, on: Option<Spring>, now: Instant) -> Result<Way> {
    if a.target() == to {
        return Ok(None);
    }
    a.go(now, to, on);
    if a.settled(now) {
        return Ok(Some(Err(to)));
    }
    unsafe {
        let x = t.dev.CreateAnimation()?;
        let all = pieces(a, now);
        let end = all.last().map_or(0.0, |p| p.0) + all.get(1).map_or(0.025, |p| p.0);
        for (at, [c, l, q, k]) in all {
            x.AddCubic(at as f64, c, l, q, k)?;
        }
        x.End(end as f64, to)?;
        Ok(Some(Ok(x)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pieces_of_a_movement_meet_and_follow_the_spring() {
        let now = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(now, 400.0, Some(Spring::new(17.0, 0.8)));
        // Turned back halfway, as a second press of Tab does.
        let later = now + Duration::from_millis(90);
        a.go(later, -200.0, Some(Spring::new(17.0, 0.8)));
        let p = pieces(&a, later);
        let step = p[1].0 - p[0].0;
        let value = |c: [f32; 4], t: f32| c[0] + c[1] * t + c[2] * t * t + c[3] * t * t * t;
        for w in p.windows(2) {
            assert!((value(w[0].1, step) - w[1].1[0]).abs() < 0.2);
            let half = later + Duration::from_secs_f32(w[0].0 + step / 2.0);
            assert!((value(w[0].1, step / 2.0) - a.value(half)).abs() < 1.0);
        }
        assert!((value(p.last().unwrap().1, step) + 200.0).abs() < 1.0);
    }
}
