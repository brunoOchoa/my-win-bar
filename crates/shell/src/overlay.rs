//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Poke, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use mybar_compose::goo::{Cling, Jet, Pool};
use mybar_compose::parts::{Frame, Lens};
use mybar_compose::play::{Away, Carrier, Held, Touch};
use mybar_compose::reel::{Card, Look};
use mybar_compose::{Backdrop, Behind, Below, Bitmap, Gfx, Glass, GlassStyle, Layer, Reel, Shape, Thumbs};
use mybar_core::color::Color;
use mybar_core::config::{Edge, Island, WindowPlay};
use mybar_core::tasks::Trip;
use mybar_core::{rect, Rect};
use mybar_motion::Motion;
use mybar_platform::aim::Spot as Aim;
use mybar_platform::taskbar::Strip;
use mybar_platform::util::Monitor;
use mybar_platform::wins::Landing;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    pub size: (f32, f32),
    /// How far it has got out of the way, from 0 to 1: then it hangs below the pointer, and what that is on can be seen.
    pub low: f32,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if st.cfg.bar.floating_panels {
        None
    } else {
        panel_owner(w)
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Media | What::Chat | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// The neighbour an island comes out of: the icons, if they are next to it, since that is where apps live.
fn beside(row: &[Island], i: Island, there: impl Fn(Island) -> bool) -> Option<Island> {
    let k = row.iter().position(|n| *n == i)?;
    let near = [k.checked_sub(1).and_then(|k| row.get(k)), row.get(k + 1)].into_iter().flatten().copied().filter(|n| there(*n));
    near.clone().find(|n| *n == Island::Apps).or_else(|| near.clone().next())
}
/// The round end of an island. A drop of that shape cannot be told from it.
fn tip_of(s: Shape, right: bool) -> Shape {
    let (r, d) = (s.rect, s.rect.h.min(s.rect.w));
    Shape { rect: rect(if right { r.right() - d } else { r.x }, r.y, d, r.h), radius: s.radius }
}

/// A window of our own that can be put anywhere.
pub fn moves(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_))
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
    /// A card of the stack that is pulled aside, and how far.
    pub pulled: Option<(u32, f32)>,
    /// How far from the middle the settings have been put.
    pub moved: (f32, f32),
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    /// A card of the stack, counted from the newest.
    Note(u8),
    Bar(Island),
}

struct Sticky {
    pool: Pool,
    /// In the order the pool knows them. The dragged one is `held`.
    islands: Vec<Island>,
    held: usize,
    cling: Cling,
    at: Instant,
    /// Not dragged: a part comes out of its neighbour or goes back into it.
    alone: bool,
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    /// The windows behind the glass, when it is clear enough to see them.
    behind: Option<Behind>,
    /// Windows below the glass that others hide, and since when.
    hidden: Vec<(isize, Instant)>,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    /// The windows of Alt+Tab. It draws where `thumbs` would, so there is only one of them at a time.
    reel: Option<Reel>,
    /// The window with the pictures of those that travel, and where it is. The glass has to show it.
    pub over: Option<(isize, Rect)>,
    strip: Option<Strip>,
    strip_at: Option<Instant>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    /// The island it dripped out of.
    born: Option<Island>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The messages that have just come, the newest first.
    cards: Vec<(u32, Surface)>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// What is over by itself, like drag previews after a drop, and when to remove it.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// The islands run into each other while one of them is dragged.
    sticky: Option<Sticky>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(mybar_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            behind: None,
            hidden: vec![],
            thumbs_at: None,
            thumbs_for: vec![],
            reel: None,
            over: None,
            strip: None,
            strip_at: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            born: None,
            sheet: None,
            menu: None,
            tip: None,
            cards: vec![],
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            sticky: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        st.pal.shade
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None if st.pal.blur > 0.0 => {
                if self.behind.is_none() {
                    self.behind = Behind::new(&self.gfx, self.show, (self.m.w as f32, self.m.h as f32));
                }
                self.behind.as_ref().map_or(Backdrop::Live, |b| Backdrop::Clear(b.surface.clone()))
            }
            None => Backdrop::Live,
        };
        let done = self.behind.take_if(|_| !matches!(backdrop, Backdrop::Clear(_)));
        self.sticky = None;
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self
            .bar
            .iter_mut()
            .map(|b| &mut b.1)
            .chain(self.cards.iter_mut().map(|c| &mut c.1))
            .chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten())
        {
            s.redo(&cx, &self.style)?;
        }
        self.target = None;
        // Only now nothing looks through it any more.
        drop(done);
        self.look_behind();
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.strip_at = None;
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Top, height);
        self.strip_at = Some(Instant::now());
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        let top = st.cfg.bar.edge == Edge::Top;
        if mybar_platform::taskbar::work_area(self.m.id).is_some_and(|w| mybar_platform::taskbar::strip_uncovered(w, &self.m, top, height)) {
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_at = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        let was: Vec<Island> = old.iter().map(|b| b.0).collect();
        let now: Vec<Island> = places.iter().map(|p| p.0).collect();
        // Who comes out of whom, or goes back.
        let mut bud = None;
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &self.style, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.swell(1.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        let time = motion.drip(false);
                        let from = beside(&now, *i, |n| was.contains(&n) && self.side.shows(n)).filter(|_| !time.is_zero() && bud.is_none());
                        // As it is on the screen now, whether it has been told to move already or not.
                        let shape = from.and_then(|n| self.bar.iter().chain(&old).find(|b| b.0 == n)).map(|b| b.1.glass.shape(Instant::now()));
                        match (from, shape) {
                            (Some(n), Some(shape)) => {
                                let right = now.iter().position(|k| k == i) > now.iter().position(|k| *k == n);
                                s.glass.bud(tip_of(shape, right), motion.panel(), time)?;
                                bud = Some((n, *i));
                            }
                            _ => s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?,
                        }
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            let time = motion.drip(true);
            let into = beside(&was, i, |n| now.contains(&n) && self.side.shows(n)).filter(|_| self.side.shows(i) && !time.is_zero() && bud.is_none());
            match into.and_then(|n| self.bar.iter().find(|b| b.0 == n)) {
                Some((n, to)) => {
                    let right = was.iter().position(|k| *k == i) > was.iter().position(|k| k == n);
                    s.glass.withdraw(tip_of(to.glass.target(), right), motion.retreat(), time.mul_f32(1.3))?;
                    bud = Some((*n, i));
                }
                None => s.glass.pop_out(motion.popover())?,
            }
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if let Some((from, i)) = bud.filter(|_| self.sticky.as_ref().is_none_or(|s| s.alone)) {
            self.bud(st, from, i);
        }
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Switcher => views::switcher::place(cx.ctx, s),
                w if moves(w) => layout::beside_middle(cx.ctx, s, shown.moved).0,
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                w if st.cfg.bar.floating_panels && panel_owner(w).is_some() => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        // A panel over the bar drips out of the island it was called from.
        let sides = self.side;
        let bar = &self.bar;
        let owner = |p: &Panel| places.iter().find(|(i, r)| sides.shows(*i) && r.contains(p.from.cx(), p.from.cy())).map(|p| p.0).filter(|_| !matches!(p.what, What::Windows(_)));
        let glass = |i: Option<Island>| bar.iter().find(|b| Some(b.0) == i && sides.shows(b.0)).map(|b| &b.1.glass);
        let was = std::mem::replace(&mut self.born, panel.as_ref().filter(|p| grown.is_none() && !in_the_middle(&p.what)).and_then(owner));
        let slots = [
            (&mut self.pop, floating(&panel, false), edge, true),
            (&mut self.sheet, floating(&panel, true), (0.5, 0.5), false),
            (&mut self.menu, menu, (0.0, 0.0), false),
            (&mut self.tip, tip, edge, false),
        ];
        for (slot, want, anchor, drips) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    s.update(&cx, &self.style, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    let time = motion.popover();
                    let from = glass(self.born).filter(|_| drips && !motion.drip(false).is_zero());
                    let dripped = from.is_some_and(|g| s.glass.drip(g, &self.bars, self.scale, motion.drip(false)).is_ok());
                    if let (true, Some(g)) = (dripped, from) {
                        g.swell(1.0, motion.follow())?;
                    }
                    if !dripped {
                        s.glass.dry();
                        s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    let into = glass(was).filter(|_| drips && !motion.drip(true).is_zero());
                    if into.is_none_or(|g| s.glass.drain(g, &self.bars, self.scale, motion.drip(true)).is_err()) {
                        s.glass.dry();
                        s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    }
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        if panel.is_some() || shown.held.is_some() {
            self.make_room(0, 0.0, motion);
        }
        let pill = places.iter().find(|p| p.0 == Island::Pill).map(|p| p.1).filter(|_| self.side.shows(Island::Pill) && panel.is_none());
        self.pile(st, motion, pill, panel.is_some(), shown.pulled, dirty)?;
        self.spin(st, motion, panel.as_ref().is_some_and(|p| p.what == What::Switcher));
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        self.stick(st, motion, shown.held.map(|h| h.0).filter(|_| shown.panel.is_none()), panel.is_some());
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        self.look_behind();
        Ok(())
    }
    /// Find out what lies under the glass. Only that is followed: a film elsewhere on the screen is nothing to us.
    pub fn look_behind(&mut self) {
        const ROUND: f32 = 12.0;
        const HIDDEN: Duration = Duration::from_millis(600);
        let Some(b) = &mut self.behind else { return };
        if self.side == Side::Gone {
            return b.set(&[]);
        }
        let surfaces = self.bar.iter().map(|b| &b.1).chain(self.cards.iter().map(|c| &c.1)).chain(self.leaving.iter().map(|l| &l.0));
        let glass: Vec<Rect> = surfaces.chain([&self.pop, &self.sheet, &self.cargo].into_iter().flatten()).map(|s| px(s.rect, self.scale).inset(-24.0, -24.0)).collect();
        let (x, y) = (self.m.x as f32, self.m.y as f32);
        let screen = rect(x, y, self.m.w as f32, self.m.h as f32);
        let list = mybar_platform::wins::below(self.show, screen).into_iter().chain(self.over.map(|(h, at)| (h, at, 1.0)));
        let list: Vec<_> = list.map(|(h, r, alpha)| (h, r.offset(-x, -y), alpha)).collect();
        // Every picture costs the compositor work in each frame, so what others hide is left out. But for a moment it stays: the one
        // that hides it may still be fading in. Round corners hide nothing.
        let heap: Vec<_> = list.iter().rev().map(|w| (w.1.inset(ROUND, ROUND), w.2 >= 1.0 && mybar_platform::wins::solid(w.0))).collect();
        let mut seen = mybar_core::layout::seen_through(&glass, &heap);
        seen.reverse();
        let meets = |r: &Rect| glass.iter().any(|g| r.x < g.right() && r.right() > g.x && r.y < g.bottom() && r.bottom() > g.y);
        let (now, before) = (Instant::now(), std::mem::take(&mut self.hidden));
        let mut keep = |i: usize| {
            let (h, r, _) = list[i];
            if seen[i] || !meets(&r) {
                return seen[i];
            }
            let since = before.iter().find(|b| b.0 == h).map_or(now, |b| b.1);
            self.hidden.push((h, since));
            now - since < HIDDEN
        };
        let list: Vec<_> = (0..list.len()).filter(|i| keep(*i)).map(|i| list[i]).collect();
        let list: Vec<Below> = list.into_iter().map(|(hwnd, r, alpha)| Below { hwnd, at: (r.x as i32, r.y as i32), size: (r.w as i32, r.h as i32), alpha }).collect();
        b.set(&list);
    }

    /// The messages that have just come, on top of each other or spread out from the pill.
    fn pile(&mut self, st: &State, motion: Motion, pill: Option<Rect>, covered: bool, pulled: Option<(u32, f32)>, dirty: u32) -> Result<()> {
        use mybar_core::stack;
        let up = st.cfg.bar.edge == Edge::Bottom;
        let pill = pill.filter(|_| st.stack.monitor == self.m.id);
        let places = pill.map_or(vec![], |p| stack::places(&st.stack.cards.iter().map(|c| crate::views::card_height(st, c.0)).collect::<Vec<_>>(), st.stack.open, p, up, (self.ctx.w, layout::MARGIN)));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let source = self.bar.iter().find(|b| b.0 == Island::Pill && self.side.shows(b.0)).map(|b| &b.1.glass);
        let (none_before, mut old) = (self.cards.is_empty(), std::mem::take(&mut self.cards));
        let mut above: Option<ContainerVisual> = None;
        for (i, r) in places.iter().enumerate() {
            let id = st.stack.cards[i].0;
            let what = What::Note(id, i == 0 || st.stack.open);
            let dx = pulled.filter(|p| p.0 == id).map(|p| p.1);
            let at = r.offset(dx.unwrap_or(0.0), 0.0);
            let s = match old.iter().position(|c| c.0 == id) {
                Some(k) => {
                    let mut s = old.remove(k).1;
                    // The further from the pill, the later it is there.
                    let spring = motion.follow().map(|s| mybar_motion::Spring::new(s.omega * (1.0 - 0.09 * i as f32), s.zeta));
                    let spring = if dx.is_some() { None } else { spring };
                    let moved = s.rect != at;
                    s.update(&cx, &self.style, &what, at, dirty, spring)?;
                    if moved {
                        let (lean, seen) = stack::pulled(dx.unwrap_or(0.0));
                        s.glass.lean(lean, seen, spring)?;
                    }
                    s
                }
                None => {
                    let s = Surface::new(&cx, &self.style, (self.m.w as f32, self.m.h as f32), &what, at, (0.5, if up { 1.0 } else { 0.0 }))?;
                    match &above {
                        Some(a) => self.panels.Children()?.InsertBelow(&s.glass.root, a)?,
                        None => self.panels.Children()?.InsertAtTop(&s.glass.root)?,
                    }
                    // The first one drips out of the pill.
                    let from = source.filter(|_| i == 0 && none_before && !motion.drip(false).is_zero());
                    if from.is_none_or(|g| s.glass.drip(g, &self.bars, self.scale, motion.drip(false)).is_err()) {
                        s.glass.dry();
                        let p = pill.unwrap_or(at);
                        s.glass.pop_in((p.cx() * self.scale, p.cy() * self.scale), motion.popover())?;
                    }
                    s
                }
            };
            above = Some(s.glass.root.clone());
            self.cards.push((id, s));
        }
        let last = self.cards.is_empty() && !covered;
        for (k, (id, mut s)) in old.into_iter().enumerate() {
            let thrown = pulled.filter(|p| p.0 == id && !st.stack.cards.iter().any(|c| c.0 == id)).map(|p| p.1);
            if let Some(dx) = thrown {
                let r = s.rect.offset(dx.signum() * 260.0, 0.0);
                let what = s.what.clone();
                s.update(&cx, &self.style, &what, r, 0, motion.retreat())?;
            }
            let into = source.filter(|_| last && k == 0 && thrown.is_none() && !motion.drip(true).is_zero());
            if into.is_none_or(|g| s.glass.drain(g, &self.bars, self.scale, motion.drip(true)).is_err()) {
                s.glass.dry();
                s.glass.pop_out(motion.popover())?;
            }
            self.leaving.push((s, None));
        }
        Ok(())
    }

    /// The windows of Alt+Tab, or their way out.
    fn spin(&mut self, st: &State, motion: Motion, on: bool) {
        if !on {
            if let Some(r) = &mut self.reel {
                r.leave(motion.retreat(), motion.popover().mul_f32(1.3));
            }
            return;
        }
        let k = self.scale;
        if self.reel.as_ref().is_none_or(Reel::leaving) {
            self.reel = None;
            self.thumbs.recover();
            let look = Look { radius: 18.0 * k, base: st.pal.solid, rim: Color::WHITE.alpha(0.16), reach: (38.0 * k).round(), shadow: Self::shadow(st), icon: 72.0 * k };
            // Without it the pill still says which window is next.
            self.reel = Reel::new(&self.gfx, self.show, look).ok();
        }
        let Some(r) = &mut self.reel else { return };
        let cards: Vec<Card> =
            views::switcher::cards(st, self.ctx).into_iter().map(|c| Card { at: ((c.at.0 * k).round(), (c.at.1 * k).round()), size: ((c.size.0 * k).round(), (c.size.1 * k).round()), ..c }).collect();
        let icon = |h: isize| st.owner.get(&h).and_then(|id| st.icon(id));
        if r.show(&cards, icon, motion.turn(), motion.retreat()).is_err() {
            self.reel = None;
        }
    }

    /// The glass of an island, also of one that is on its way out.
    fn glass_of<'a>(bar: &'a [(Island, Surface)], leaving: &'a [(Surface, Option<Carrier>)], i: Island) -> Option<&'a Glass> {
        let gone = || leaving.iter().rev().map(|l| &l.0).find(|s| s.what == What::Island(i));
        bar.iter().find(|b| b.0 == i).map(|b| &b.1).or_else(gone).map(|s| &s.glass)
    }
    /// One island comes out of another, or goes back into it: until they are apart they are one liquid.
    fn bud(&mut self, st: &State, from: Island, i: Island) {
        self.sticky = None;
        let glasses: Vec<&Glass> = [from, i].iter().filter_map(|k| Self::glass_of(&self.bar, &self.leaving, *k)).collect();
        let &[_, me] = &glasses[..] else { return };
        let x = me.shape(Instant::now()).rect.cx() / self.scale;
        // Without it there is just no neck between them.
        if let Ok(pool) = Pool::new(&self.gfx, &glasses, (1, false), &views::palette(st, &What::Island(i)), &self.bars, &self.panels) {
            self.sticky = Some(Sticky { pool, islands: vec![from, i], held: 1, cling: Cling::alone(x), at: Instant::now(), alone: true });
        }
    }

    /// While an island is dragged, it and its neighbours are liquid.
    fn stick(&mut self, st: &State, motion: Motion, held: Option<Island>, over: bool) {
        let islands: Vec<Island> = self.bar.iter().map(|b| b.0).filter(|i| self.side.shows(*i)).collect();
        if self.sticky.as_ref().is_some_and(|s| s.alone) {
            if over || held.is_some() {
                self.sticky = None;
            }
        } else if let Some(s) = &mut self.sticky {
            let same = s.islands.len() == islands.len() && s.islands.iter().all(|i| islands.contains(i));
            if over || !same || held.is_some_and(|h| h != s.islands[s.held]) {
                self.sticky = None;
            } else {
                s.cling.hold(held.is_some());
            }
        }
        if let (None, Some(h)) = (&self.sticky, held.filter(|_| !motion.drip(false).is_zero())) {
            let Some(k) = islands.iter().position(|i| *i == h) else { return };
            let glasses: Vec<&Glass> = self.bar.iter().filter(|b| islands.contains(&b.0)).map(|b| &b.1.glass).collect();
            let x = glasses[k].target().rect.cx() / self.scale;
            // Without it the islands are just dragged.
            if let Ok(pool) = Pool::new(&self.gfx, &glasses, (k, true), &views::palette(st, &What::Island(h)), &self.bars, &self.panels) {
                self.sticky = Some(Sticky { pool, islands, held: k, cling: Cling::new(x), at: Instant::now(), alone: false });
            }
        }
        self.pour(Instant::now());
    }
    /// The next frame of the liquid, and when there is another one. Only while something moves.
    fn pour(&mut self, now: Instant) -> Option<Instant> {
        const FRAME: Duration = Duration::from_millis(8);
        let s = self.sticky.as_mut()?;
        let glasses: Vec<&Glass> = s.islands.iter().filter_map(|i| Self::glass_of(&self.bar, &self.leaving, *i)).collect();
        if glasses.len() != s.islands.len() {
            // It has arrived where it went, and nothing is left of it.
            self.sticky = None;
            return None;
        }
        let mut shapes: Vec<Shape> = glasses.iter().map(|g| g.shape(now)).collect();
        let dt = now.saturating_duration_since(s.at).as_secs_f32().min(0.05);
        s.at = now;
        let r = &mut shapes[s.held].rect;
        let x = r.cx() / self.scale;
        s.cling.step(dt, x);
        let tail = s.cling.tail(x) * self.scale;
        *r = rect(r.x + tail.min(0.0), r.y, r.w + tail.abs(), r.h);
        let me = shapes[s.held].rect;
        let over = shapes.iter().enumerate().filter(|o| o.0 != s.held).map(|(_, o)| me.right().min(o.rect.right()) - me.x.max(o.rect.x)).fold(0.0, f32::max);
        if s.cling.over() || s.pool.pour(&shapes, s.held, s.cling.melt(over / self.scale) * self.scale).is_err() {
            self.sticky = None;
            return None;
        }
        let rests = s.cling.still(x) && glasses.iter().all(|g| g.settled(now));
        (!rests).then_some(now + FRAME)
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = c.size;
        let r = rect(x - c.grip.0, y - c.grip.1 + (c.grip.1 + 16.0) * c.low, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, &self.style, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.reel = None;
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.cfg.bar.edge == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.reel = None;
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        if !list.is_empty() {
            self.reel = None;
        }
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain(self.cards.iter().map(|c| &c.1)).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h) * k) as i32));
        }
        for s in self.sheet.iter().filter(|s| s.what == What::Switcher) {
            v.extend(s.page.out.spots.iter().map(|p| px(p.r.offset(s.rect.x, s.rect.y), k)).map(|r| (r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (18.0 * k) as i32)));
        }
        if v != self.region {
            let bounds = mybar_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match st.cfg.bar.edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten().chain(self.cards.iter_mut().map(|c| &mut c.1)) {
            s.swapped = false;
        }
        out
    }
    /// The places of the cards on the stack.
    pub fn notes(&self) -> impl Iterator<Item = Slot> {
        (0..self.cards.len() as u8).map(Slot::Note)
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Note(i) => self.cards.get(i as usize).map(|c| &c.1),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Note(i) => self.cards.get_mut(i as usize).map(|c| &mut c.1),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Sheet, Slot::Pop];
        slots.extend(self.notes());
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            // The windows of Alt+Tab are outside the glass that names them.
            let card = || Some((x - f.rect.x, y - f.rect.y)).filter(|p| f.what == What::Switcher && f.page.hit(p.0, p.1).is_some());
            let (lx, ly) = f.local(x, y).or_else(below).or_else(card)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    /// Where the open map names the screens there are.
    pub fn names_of_screens(&self) -> Option<Rect> {
        let f = self.pop.as_ref()?;
        f.page.out.spots.iter().find(|s| matches!(s.act, Act::Room(_))).map(|s| s.r.offset(f.rect.x, f.rect.y))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }
    /// Where each app is, and the place for those that are not on this bar.
    fn buttons(&self) -> (HashMap<String, Rect>, Option<Rect>) {
        let (mut apps, mut rest) = (HashMap::new(), None);
        for (i, s) in &self.bar {
            let r = s.rect;
            if let Some(id) = crate::state::chat_app(*i) {
                apps.insert(id.to_string(), rect(r.x, r.y, r.h, r.h));
            }
            if *i != Island::Apps {
                continue;
            }
            rest = Some(r.center(r.h, r.h));
            if s.what != What::Island(Island::Apps) {
                continue;
            }
            for p in &s.page.out.spots {
                let at = p.r.offset(r.x, r.y);
                match &p.act {
                    Act::App(id) => _ = apps.insert(id.clone(), at),
                    // The button for the apps there is no room for.
                    Act::Toggle(What::Widget(Island::Apps)) => rest = Some(at),
                    _ => {}
                }
            }
        }
        (apps, rest.or_else(|| self.bar.first().map(|b| b.1.rect.center(b.1.rect.h, b.1.rect.h))))
    }
    /// The same in pixels of the desktop, for Windows.
    pub fn aims(&self) -> (HashMap<String, Aim>, Option<Aim>) {
        let place = |r: Rect| {
            let at = |v: f32, from: i32| from + (v * self.scale).round() as i32;
            [at(r.x, self.m.x), at(r.y, self.m.y), at(r.right(), self.m.x), at(r.bottom(), self.m.y)]
        };
        let (apps, rest) = self.buttons();
        (apps.into_iter().map(|(id, r)| (id, place(r))).collect(), rest.map(place))
    }
    pub fn button(&self, id: &str) -> Option<Rect> {
        let (apps, rest) = self.buttons();
        apps.get(id).copied().or(rest)
    }
    /// Play what a window of this app did, the way that was chosen. `was`: where the icon has been, as it may be gone with its window.
    pub fn spurt(&mut self, st: &State, motion: Motion, id: &str, was: Option<Rect>, trip: Trip) -> Result<()> {
        let (whole, out) = (motion.drip(false).mul_f32(0.84), matches!(trip, Trip::Opened | Trip::Unfolded));
        if whole.is_zero() || self.side != Side::Here || self.kept_off {
            return Ok(());
        }
        let jets: &[Jet] = match st.cfg.look.windows {
            WindowPlay::Off => return Ok(()),
            WindowPlay::Hop => {
                let poke = if out { Poke::Hop(crate::surface::LEAP) } else { Poke::Dip };
                return self.with(st, motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, poke)).unwrap_or(Ok(()));
            }
            WindowPlay::Drop => &[Jet::Drop(1.0, 0.0)],
            WindowPlay::Wave => &[Jet::Wave],
            WindowPlay::Splash => &[Jet::Drop(0.8, 0.0), Jet::Drop(0.55, -30.0), Jet::Drop(0.55, 30.0)],
        };
        let Some(at) = self.buttons().0.get(id).copied().or(was).or_else(|| self.button(id)) else { return Ok(()) };
        // The edge of the part it is on, not of the icon. That part may have become shorter.
        let away = |r: &Rect| (r.x - at.cx()).max(at.cx() - r.right()).max(0.0);
        let Some(part) = self.bar.iter().map(|b| b.1.rect).min_by(|a, b| away(a).total_cmp(&away(b))) else { return Ok(()) };
        let round = (part.h / 2.0).min(part.w / 2.0);
        let x = at.cx().clamp(part.x + round, part.right() - round);
        let up = st.cfg.bar.edge != Edge::Top;
        let edge = if up { part.y } else { part.bottom() };
        let k = self.scale;
        // A window that shrinks into the bar is itself what falls: only the end is left to play, when it arrives.
        let skip = if trip == Trip::Folded && jets != [Jet::Wave] { 0.5 } else { 0.0 };
        let time = whole.mul_f32(1.0 - skip);
        let fill = st.pal.tint[1].1;
        let colours = [fill.alpha(fill.a.max(0.45)), st.pal.accent.alpha(0.55)];
        let v = mybar_compose::goo::spurt(&self.gfx, ((x * k).round(), (edge * k).round(), up), jets, colours, (!out, skip), k, time)?;
        self.panels.Children()?.InsertAtBottom(&v)?;
        self.fading_drags.push((v, Instant::now() + time));
        Ok(())
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island grows under the pointer, and its neighbours make room.
    pub fn swell(&mut self, st: &State, i: Island, on: bool, motion: Motion) {
        // The one a panel hangs on stays where the liquid was. The apps grow one by one.
        let on = on && !motion.reduced && self.born != Some(i) && i != Island::Apps;
        let Some(k) = self.bar.iter().position(|b| b.0 == i && (!on || matches!(b.1.what, What::Island(_)))) else { return };
        let (by, more) = if on { layout::swell(self.bar[k].1.rect.w) } else { (1.0, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let s = &mut self.bar[k].1;
        let _ = s.page.refine(&cx, &s.what, on);
        let _ = s.glass.swell(by, motion.follow());
        self.make_room(k, if self.born.is_none() { more } else { 0.0 }, motion);
    }
    fn make_room(&self, k: usize, more: f32, motion: Motion) {
        let me = self.bar.get(k).map_or(0.0, |b| b.1.rect.x);
        let mut order: Vec<_> = self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).collect();
        order.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
        let at = order.iter().position(|s| s.rect.x == me).unwrap_or(0);
        for (n, s) in order.iter().enumerate() {
            let dx = layout::room(more, n.abs_diff(at)) * if n < at { -1.0 } else { 1.0 };
            let _ = s.glass.nudge((dx * self.scale).round(), motion.follow());
        }
    }
    /// Put the open window of our own somewhere else. `moved`: how far from the middle. Gives back how far it may go.
    pub fn slide(&mut self, moved: (f32, f32)) -> Option<(f32, f32)> {
        let s = self.sheet.as_mut().filter(|s| moves(&s.what))?;
        let (r, moved) = layout::beside_middle(self.ctx, (s.rect.w, s.rect.h), moved);
        let mut shape = s.glass.target();
        shape.rect = px(r, self.scale);
        s.rect = r;
        s.glass.move_to(shape, None).ok()?;
        self.look_behind();
        Some(moved)
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = mybar_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self
            .bar
            .iter_mut()
            .map(|b| &mut b.1)
            .chain(self.cards.iter_mut().map(|c| &mut c.1))
            .chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten())
        {
            soon(s.tick(now));
        }
        soon(self.pour(now));
        if let Some(r) = &mut self.reel {
            let t = r.tick(now);
            if t.is_none() && r.leaving() {
                self.reel = None;
            }
            soon(t);
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.reel = None;
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_island_comes_out_of_the_icons_if_it_can() {
        use Island::*;
        let row = [Pill, Chats, Apps, Status];
        assert_eq!(beside(&row, Chats, |_| true), Some(Apps));
        assert_eq!(beside(&row, Chats, |n| n != Apps), Some(Pill));
        assert_eq!(beside(&row, Status, |_| true), Some(Apps));
        assert_eq!((beside(&row, Chats, |_| false), beside(&row, Memory, |_| true)), (None, None));
    }
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = mybar_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Media, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
