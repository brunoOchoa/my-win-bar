//! What lies behind our window, as a brush of our own. The system blurs its backdrop so much that nothing can be made out; from
//! live pictures of the desktop and the windows on it, put together the way they lie there, the glass can be as clear as it likes.
use crate::gfx::Gfx;
use crate::thumbs::shared;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// A window below ours: where it is in pixels of our window, and how much of it is to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Below {
    pub hwnd: isize,
    pub at: (i32, i32),
    pub size: (i32, i32),
    pub alpha: f32,
}

struct Pic {
    of: Below,
    id: isize,
    hold: ContainerVisual,
}

pub struct Behind {
    gfx: Rc<Gfx>,
    win: HWND,
    all: ContainerVisual,
    pub surface: CompositionVisualSurface,
    /// From the desktop up.
    shown: Vec<Pic>,
    /// The last list, including windows there is no picture of.
    wanted: Vec<Below>,
}

impl Behind {
    /// `None` where the system does not have what this needs.
    pub fn new(gfx: &Rc<Gfx>, win: isize, (w, h): (f32, f32)) -> Option<Behind> {
        (gfx.composition.is_some() && shared().is_some()).then_some(())?;
        let make = || -> Result<Behind> {
            let c = &gfx.compositor;
            let all = c.CreateContainerVisual()?;
            all.SetSize(Vector2 { X: w, Y: h })?;
            let surface = c.CreateVisualSurface()?;
            surface.SetSourceVisual(&all)?;
            surface.SetSourceSize(Vector2 { X: w, Y: h })?;
            Ok(Behind { gfx: gfx.clone(), win: HWND(win as _), all, surface, shown: vec![], wanted: vec![] })
        };
        make().ok()
    }
    /// Show exactly these, the lowest first.
    pub fn set(&mut self, list: &[Below]) {
        if self.wanted == list {
            return;
        }
        let mut old = std::mem::take(&mut self.shown);
        let same_order = {
            let (a, b): (Vec<_>, Vec<_>) = (self.wanted.iter().map(|b| b.hwnd).collect(), list.iter().map(|b| b.hwnd).collect());
            a == b
        };
        for b in list {
            let pic = match old.iter().position(|p| p.of.hwnd == b.hwnd && p.of.size == b.size) {
                Some(i) => Some(old.remove(i)),
                None => self.add(*b),
            };
            let Some(mut p) = pic else { continue };
            let _ = p.put(*b);
            self.shown.push(p);
        }
        for p in old {
            self.remove(p);
        }
        if !same_order || self.shown.iter().any(|p| p.hold.Parent().is_err()) {
            if let Ok(kids) = self.all.Children() {
                let _ = kids.RemoveAll();
                for p in &self.shown {
                    let _ = kids.InsertAtTop(&p.hold);
                }
            }
        }
        self.wanted.clear();
        self.wanted.extend_from_slice(list);
    }
    fn remove(&self, p: Pic) {
        let _ = self.all.Children().and_then(|k| k.Remove(&p.hold));
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
        }
    }
    fn add(&self, b: Below) -> Option<Pic> {
        const ENABLE_3D: u32 = 0x400_0000;
        let whole = RECT { left: 0, top: 0, right: b.size.0, bottom: b.size.1 };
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
            let make = shared()?;
            let device = self.gfx.composition.as_ref()?;
            if make(self.win, HWND(b.hwnd as _), 2, &p, device.as_raw(), &mut v, &mut id).is_err() || v.is_null() {
                return None;
            }
            let v = IUnknown::from_raw(v);
            let hold = || -> Result<ContainerVisual> {
                let hold = self.gfx.compositor.CreateContainerVisual()?;
                hold.Children()?.InsertAtTop(&v.cast::<Visual>()?)?;
                Ok(hold)
            };
            match hold() {
                Ok(hold) => Some(Pic { of: b, id, hold }),
                Err(_) => {
                    let _ = DwmUnregisterThumbnail(id);
                    None
                }
            }
        }
    }
}
impl Pic {
    fn put(&mut self, b: Below) -> Result<()> {
        self.of = b;
        self.hold.SetOffset(Vector3 { X: b.at.0 as f32, Y: b.at.1 as f32, Z: 0.0 })?;
        self.hold.SetOpacity(b.alpha)
    }
}
impl Drop for Behind {
    fn drop(&mut self) {
        for p in std::mem::take(&mut self.shown) {
            self.remove(p);
        }
    }
}
