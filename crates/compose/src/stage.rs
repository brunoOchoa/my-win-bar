//! Windows on their way to another place. A program that gets a new size draws itself anew, and a large one cannot do that for
//! every frame. So the windows go at once, below a window of ours that shows live pictures of all there is, and only these
//! pictures travel. The compositor moves them: neither we nor the programs draw anything for it.
use crate::gfx::Gfx;
use crate::glass::shadow_pixels;
use crate::painter::Painter;
use crate::thumbs::{shared, Tree};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_numerics::Matrix3x2;

/// A window as it is to be seen, in pixels of the stage.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub source: isize,
    pub from: Rect,
    pub to: Rect,
    pub alpha: f32,
    /// How far its picture begins outside of what is seen of it: a maximised window reaches a little beyond the screen.
    pub beyond: (f32, f32),
    /// Rounded corners, and a shadow as wide as `reach`.
    pub radius: f32,
    pub reach: f32,
}

struct Item {
    who: Actor,
    /// The size its picture was made in.
    size: (f32, f32),
    shift: IDCompositionTranslateTransform,
    zoom: IDCompositionScaleTransform,
    clip: IDCompositionRectangleClip,
    shadow: Option<(IDCompositionTranslateTransform, IDCompositionScaleTransform)>,
    thumb: isize,
    /// The same window as it is by now, on top of that: it comes when the program has drawn itself anew.
    fresh: Option<(isize, IDCompositionEffectGroup)>,
    renewed: bool,
    since: Instant,
    time: Duration,
}
impl Drop for Item {
    fn drop(&mut self) {
        for id in [Some(self.thumb), self.fresh.as_ref().map(|f| f.0)].into_iter().flatten() {
            let _ = unsafe { DwmUnregisterThumbnail(id) };
        }
    }
}
impl Item {
    fn now(&self) -> Rect {
        path(self.who.from, self.who.to, self.since.elapsed().as_secs_f32() / self.time.as_secs_f32())
    }
}

pub struct Stage {
    // Before the tree their visuals hang in.
    items: Vec<Item>,
    tree: Tree,
    gfx: Rc<Gfx>,
    win: isize,
    group: IDCompositionEffectGroup,
    ends: Instant,
}

/// Shadows are made small: they are only a blur.
const COARSE: f32 = 5.0;
/// The curve of the way, from 0 to 1, and how steep it is there: off at once, and a soft landing.
fn curve(t: f32) -> (f32, f32) {
    let left = 1.0 - t.clamp(0.0, 1.0);
    (1.0 - left.powi(4), 4.0 * left.powi(3))
}
fn path(a: Rect, b: Rect, t: f32) -> Rect {
    let k = curve(t).0;
    let mid = |a: f32, b: f32| a + (b - a) * k;
    rect(mid(a.x, b.x), mid(a.y, b.y), mid(a.w, b.w), mid(a.h, b.h))
}
/// The curve as pieces of third degree: when each begins, in seconds, and its coefficients.
fn pieces(time: f32) -> Vec<(f32, [f32; 4])> {
    const N: usize = 10;
    let step = time / N as f32;
    let at = |i: usize| {
        let (p, v) = curve(i as f32 / N as f32);
        (p, v / time)
    };
    (0..N)
        .map(|i| {
            let ((p, v), (q, w)) = (at(i), at(i + 1));
            let d = (q - p) / step;
            (i as f32 * step, [p, v, (3.0 * d - 2.0 * v - w) / step, (v + w - 2.0 * d) / (step * step)])
        })
        .collect()
}

impl Stage {
    /// Show all of these where they start, the lowest first. `None` where the system does not have what this needs.
    pub fn new(gfx: &Rc<Gfx>, win: isize, actors: &[Actor]) -> Option<Stage> {
        shared()?;
        let make = || -> Result<Stage> {
            let tree = Tree::on(HWND(win as _), Some(&gfx.painter_device()))?;
            let group = unsafe { tree.dev.CreateEffectGroup()? };
            unsafe { tree.host.SetEffect(&group)? };
            let mut s = Stage { items: vec![], tree, gfx: gfx.clone(), win, group, ends: Instant::now() };
            for a in actors {
                if let Some(i) = s.item(*a)? {
                    s.items.push(i);
                }
            }
            unsafe { s.tree.dev.Commit()? };
            Ok(s)
        };
        make().ok()
    }
    /// Until what was asked for is on the screen.
    pub fn wait(&self) {
        unsafe {
            let _ = self.tree.dev.WaitForCommitCompletion();
            let _ = DwmFlush();
        }
    }
    pub fn shows(&self, source: isize) -> bool {
        self.items.iter().any(|i| i.who.source == source)
    }
    /// Where the picture of this one is.
    pub fn now(&self, source: isize) -> Option<Rect> {
        self.items.iter().find(|i| i.who.source == source).map(Item::now)
    }
    pub fn go(&mut self, time: Duration) -> Result<()> {
        let now = Instant::now();
        self.ends = now + time;
        for i in 0..self.items.len() {
            self.items[i].since = now;
            self.items[i].time = time;
            self.head(i)?;
        }
        unsafe { self.tree.dev.Commit() }
    }
    /// This one has become another size than it was asked to. Its picture goes on to where it is.
    pub fn aim(&mut self, source: isize, to: Rect) {
        let Some(i) = self.items.iter().position(|i| i.who.source == source) else { return };
        let it = &mut self.items[i];
        let near = |a: Rect, b: Rect| [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|d| d.abs() <= 1.0);
        if near(it.who.to, to) || near(it.who.from, to) {
            return;
        }
        let now = Instant::now();
        it.who.from = it.now();
        it.who.to = to;
        it.time = self.ends.saturating_duration_since(now).max(Duration::from_millis(140));
        it.since = now;
        self.ends = self.ends.max(now + it.time);
        let _ = self.head(i).and_then(|_| unsafe { self.tree.dev.Commit() });
    }
    /// From now on show the windows as they are. Up to here it was only the part that had something on it from the beginning:
    /// the rest is empty until the program has drawn itself anew.
    pub fn renew(&mut self, time: Duration) {
        let go = |g: &IDCompositionEffectGroup| -> Result<()> {
            unsafe {
                let x = self.tree.dev.CreateAnimation()?;
                x.AddCubic(0.0, 0.0, 1.0 / time.as_secs_f32(), 0.0, 0.0)?;
                x.End(time.as_secs_f64(), 1.0)?;
                g.SetOpacity(&x)
            }
        };
        for i in self.items.iter_mut().filter(|i| !i.renewed) {
            i.renewed = true;
            if let Some((_, g)) = &i.fresh {
                let _ = go(g);
            }
        }
        let _ = unsafe { self.tree.dev.Commit() };
    }
    /// How long until all have arrived.
    pub fn left(&self) -> Duration {
        self.ends.saturating_duration_since(Instant::now())
    }
    /// Uncover the windows. Shadows are not quite the same there.
    pub fn fade(&self, time: Duration) {
        let go = || -> Result<()> {
            unsafe {
                let x = self.tree.dev.CreateAnimation()?;
                x.AddCubic(0.0, 1.0, -1.0 / time.as_secs_f32(), 0.0, 0.0)?;
                x.End(time.as_secs_f64(), 0.0)?;
                self.group.SetOpacity(&x)?;
                self.tree.dev.Commit()
            }
        };
        let _ = go();
    }

    /// Send all parts of one on their way.
    fn head(&self, i: usize) -> Result<()> {
        let i = &self.items[i];
        let (a, b) = (i.who.from, i.who.to);
        if a == b {
            return Ok(());
        }
        let curve = pieces(i.time.as_secs_f32());
        let way = |from: f32, to: f32| -> Result<IDCompositionAnimation> {
            unsafe {
                let x = self.tree.dev.CreateAnimation()?;
                let by = to - from;
                for (at, [c, l, q, k]) in &curve {
                    x.AddCubic(*at as f64, from + by * c, by * l, by * q, by * k)?;
                }
                x.End(i.time.as_secs_f64(), to)?;
                Ok(x)
            }
        };
        unsafe {
            i.shift.SetOffsetX(&way(a.x, b.x)?)?;
            i.shift.SetOffsetY(&way(a.y, b.y)?)?;
            i.zoom.SetScaleX(&way(a.w / i.size.0, b.w / i.size.0)?)?;
            i.zoom.SetScaleY(&way(a.h / i.size.1, b.h / i.size.1)?)?;
            i.clip.SetRight(&way(a.w, b.w)?)?;
            i.clip.SetBottom(&way(a.h, b.h)?)?;
            if let Some((shift, zoom)) = &i.shadow {
                let (r, (w, h)) = (i.who.reach, self.shadow_size(&i.who));
                shift.SetOffsetX(&way(a.x - r, b.x - r)?)?;
                shift.SetOffsetY(&way(a.y - r * 0.78, b.y - r * 0.78)?)?;
                zoom.SetScaleX(&way((a.w + 2.0 * r) / w, (b.w + 2.0 * r) / w)?)?;
                zoom.SetScaleY(&way((a.h + 2.0 * r) / h, (b.h + 2.0 * r) / h)?)?;
            }
        }
        Ok(())
    }
    fn shadow_size(&self, a: &Actor) -> (f32, f32) {
        // One size for all: it is stretched anyway.
        let n = ((a.reach * 2.0 + 400.0) / COARSE).ceil();
        (n, n)
    }
    fn item(&self, a: Actor) -> Result<Option<Item>> {
        let dev = &self.tree.dev;
        let (size, r) = ((a.to.w.max(1.0), a.to.h.max(1.0)), a.from);
        unsafe {
            let (hold, mover) = (dev.CreateVisual()?, dev.CreateVisual()?);
            if a.alpha < 1.0 {
                let g = dev.CreateEffectGroup()?;
                g.SetOpacity2(a.alpha)?;
                hold.SetEffect(&g)?;
            }
            let mut shadow = None;
            if a.reach > 0.0 {
                let (w, h) = self.shadow_size(&a);
                let (v, shift, zoom) = (dev.CreateVisual()?, dev.CreateTranslateTransform()?, dev.CreateScaleTransform()?);
                v.SetContent(&self.shadow(w, h, &a)?)?;
                v.SetTransform(&dev.CreateTransformGroup(&[Some(zoom.cast()?), Some(shift.cast()?)])?)?;
                shift.SetOffsetX2(r.x - a.reach)?;
                shift.SetOffsetY2(r.y - a.reach * 0.78)?;
                zoom.SetScaleX2((r.w + 2.0 * a.reach) / w)?;
                zoom.SetScaleY2((r.h + 2.0 * a.reach) / h)?;
                hold.AddVisual(&v, false, None)?;
                shadow = Some((shift, zoom));
            }
            let shift = dev.CreateTranslateTransform()?;
            shift.SetOffsetX2(r.x)?;
            shift.SetOffsetY2(r.y)?;
            mover.SetTransform(&shift)?;
            // The corners stay round because the clip is not stretched.
            let clip = dev.CreateRectangleClip()?;
            clip.SetRight2(r.w)?;
            clip.SetBottom2(r.h)?;
            for set in [
                IDCompositionRectangleClip::SetTopLeftRadiusX2,
                IDCompositionRectangleClip::SetTopLeftRadiusY2,
                IDCompositionRectangleClip::SetTopRightRadiusX2,
                IDCompositionRectangleClip::SetTopRightRadiusY2,
                IDCompositionRectangleClip::SetBottomLeftRadiusX2,
                IDCompositionRectangleClip::SetBottomLeftRadiusY2,
                IDCompositionRectangleClip::SetBottomRightRadiusX2,
                IDCompositionRectangleClip::SetBottomRightRadiusY2,
            ] {
                set(&clip, a.radius)?;
            }
            mover.SetClip(&clip)?;
            let (picture, zoom) = (dev.CreateVisual()?, dev.CreateScaleTransform()?);
            zoom.SetScaleX2(r.w / size.0)?;
            zoom.SetScaleY2(r.h / size.1)?;
            picture.SetTransform(&zoom)?;
            mover.AddVisual(&picture, false, None)?;
            hold.AddVisual(&mover, false, None)?;
            let part = rect(a.beyond.0, a.beyond.1, r.w.min(size.0), r.h.min(size.1));
            let Some(thumb) = self.live(&picture, a.source, size, Some(part)) else { return Ok(None) };
            let mut fresh = None;
            if (r.w, r.h) != size {
                let (v, g) = (dev.CreateVisual()?, dev.CreateEffectGroup()?);
                g.SetOpacity2(0.0)?;
                v.SetEffect(&g)?;
                picture.AddVisual(&v, false, None)?;
                fresh = self.live(&v, a.source, size, None).map(|id| (id, g));
            }
            // On top of those before it, however that reads.
            self.tree.host.AddVisual(&hold, false, None)?;
            Ok(Some(Item { who: a, size, shift, zoom, clip, shadow, thumb, fresh, renewed: false, since: Instant::now(), time: Duration::from_millis(1) }))
        }
    }
    /// The live picture of a window: `part` of it fills `size`; without one all of it does, whatever size it has
    /// meanwhile.
    fn live(&self, into: &IDCompositionVisual2, source: isize, (w, h): (f32, f32), part: Option<Rect>) -> Option<isize> {
        const ENABLE_3D: u32 = 0x400_0000;
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | ENABLE_3D | if part.is_some() { DWM_TNP_RECTSOURCE } else { 0 },
            rcDestination: RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 },
            rcSource: part.map_or(RECT::default(), |p| RECT { left: p.x as i32, top: p.y as i32, right: p.right() as i32, bottom: p.bottom() as i32 }),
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
            if IUnknown::from_raw(v).cast::<IDCompositionVisual2>().and_then(|v| into.AddVisual(&v, false, None)).is_err() {
                let _ = DwmUnregisterThumbnail(id);
                return None;
            }
        }
        Some(id)
    }
    fn shadow(&self, w: f32, h: f32, a: &Actor) -> Result<IDCompositionSurface> {
        let px = shadow_pixels((w as u32, h as u32), a.reach / COARSE, a.radius / COARSE, 1.0, false);
        unsafe {
            let s = self.tree.dev.CreateSurface(w as u32, h as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = s.BeginDraw(None, &mut at)?;
            dc.SetDpi(96.0, 96.0);
            let base = Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: at.x as f32, M32: at.y as f32 };
            dc.SetTransform(&base);
            dc.Clear(None);
            Painter::new(&dc, &self.gfx, base, 1.0, (w, h)).raw(w as u32, h as u32, &px);
            s.EndDraw()?;
            Ok(s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pieces_follow_the_curve_and_end_at_the_place() {
        let all = pieces(0.34);
        let value = |c: [f32; 4], t: f32| c[0] + c[1] * t + c[2] * t * t + c[3] * t * t * t;
        let step = 0.034;
        for (at, c) in &all {
            for part in [0.0, 0.5, 1.0] {
                let t = at + step * part;
                assert!((value(*c, step * part) - curve(t / 0.34).0).abs() < 0.001, "{t}");
            }
        }
        assert!((value(all[9].1, step) - 1.0).abs() < 0.001);
        assert_eq!(path(rect(0.0, 0.0, 9.0, 9.0), rect(5.0, 6.0, 7.0, 8.0), 1.0), rect(5.0, 6.0, 7.0, 8.0));
    }
    #[test]
    fn neighbours_stay_together_on_their_way() {
        for t in [0.0, 0.3, 0.7, 1.0] {
            let a = path(rect(0.0, 0.0, 100.0, 80.0), rect(0.0, 0.0, 300.0, 80.0), t);
            let b = path(rect(100.0, 0.0, 300.0, 80.0), rect(300.0, 0.0, 100.0, 80.0), t);
            assert!((a.right() - b.x).abs() < 0.01);
        }
    }
}
