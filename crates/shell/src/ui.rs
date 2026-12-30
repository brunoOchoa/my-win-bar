//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use mybar_compose::{Align, Bitmap, Painter, TextStyle};
use mybar_core::color::{Color, Palette};
use mybar_core::presence::{Presence, Sign};
use mybar_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const LIST: char = '\u{E90B}';
    pub const MUSIC: char = '\u{E8D6}';
    pub const SHUFFLE: char = '\u{E8B1}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const REPEAT_ONE: char = '\u{E8ED}';
    pub const BACK10: char = '\u{ED3C}';
    pub const FORWARD30: char = '\u{ED3D}';
    pub const HEART: char = '\u{EB51}';
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const UNDO: char = '\u{E7A7}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CHAT: char = '\u{E8BD}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const PENCIL: char = '\u{E70F}';
    pub const TERMINAL: char = '\u{E756}';
    pub const WRENCH: char = '\u{E90F}';
    pub const TEST: char = '\u{E9D9}';
    pub const BRANCH: char = '\u{E8AB}';
    pub const UPLOAD: char = '\u{E898}';
    pub const UP: char = '\u{E74A}';
    pub const IMPORTANT: char = '\u{E783}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// With what Teams says about its user in the corner.
    Signed(Rc<Bitmap>, Sign),
    /// The cover of what plays, or the picture of the app that plays it.
    Art(Rc<Bitmap>, bool),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The mark of Start.
    Mark,
    /// Points down, or up when what it opens is open.
    Arrow(bool),
    /// The name of an app, how wide it is, and what else there is to say.
    Words(String, f32, String),
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Signed(a, x), Drawn::Signed(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Art(a, x), Drawn::Art(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark, Drawn::Mark) => true,
            (Drawn::Arrow(a), Drawn::Arrow(b)) => a == b,
            (Drawn::Words(a, w, b), Drawn::Words(x, v, y)) => a == x && w == v && b == y,
            _ => false,
        }
    }
}

/// Pills to choose from that drip out of the field above them.
#[derive(Clone, PartialEq)]
pub struct Drops {
    pub from: Rect,
    pub to: Vec<Rect>,
    pub names: Vec<&'static str>,
    pub on: usize,
}
impl Drops {
    pub fn names(&self, p: &Painter, c: &Palette, at: (f32, f32)) {
        for (i, (n, r)) in self.names.iter().zip(&self.to).enumerate() {
            let on = i == self.on;
            p.text(n, r.offset(-at.0, -at.1), Ui::style(12.5, 600, if on { c.on_accent } else { c.dim }, Align::Center));
        }
    }
}

/// Something in a list that has a life of its own: it comes, goes and moves while the rest stands still. `views::piece` paints it.
#[derive(Clone, PartialEq)]
pub struct Piece {
    pub key: String,
    pub r: Rect,
    /// A line in it, seen from its corner, and how full that is.
    pub level: Option<(Rect, f32)>,
    /// The colour of that, if it is not the usual one.
    pub tint: Option<Color>,
    /// And that of the rest of the line.
    pub track: Option<Color>,
    /// It lies below everything else and only fades, as a ground does.
    pub under: bool,
    /// The sprite it grows out of, if that was there until now.
    pub out_of: Option<String>,
    /// It is a switch that fills with colour.
    pub fill: Option<Fill>,
    /// What slides to another place in it: that, how round it is, and its colour.
    pub thumb: Option<(Rect, f32, Color)>,
    /// Words next to each other on top of that, and which of them are chosen.
    pub words: Vec<(String, bool)>,
    /// On top of what is painted, not below it.
    pub over: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub on: bool,
    pub radius: f32,
    /// What it looks like empty, and what runs into it.
    pub cols: [Color; 2],
    /// Where that comes from, seen from the corner.
    pub from: (f32, f32),
}
impl Piece {
    pub fn new(key: String, r: Rect) -> Piece {
        Piece { key, r, level: None, tint: None, track: None, under: false, out_of: None, fill: None, thumb: None, words: vec![], over: false }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub pieces: Vec<Piece>,
    /// What is chosen in a list; its colour pours from one to the next.
    pub flow: Option<(Rect, f32)>,
    pub drops: Option<Drops>,
    pub wave: Option<(Rect, Color)>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    /// Clear glass is told by thin lines: what lies on it has one too.
    pub fn clear(&self) -> bool {
        self.c.blur > 0.0
    }
    pub fn card(&mut self, r: Rect) {
        self.plate(r, crate::views::CARD, self.c.card);
    }
    /// The line around something that lies on clear glass.
    pub fn edge(&self, r: Rect, radius: f32) {
        if self.clear() {
            self.p.stroke(r, radius, 1.0, Color::WHITE.alpha(0.1));
        }
    }
    /// Something flat that lies on the glass.
    pub fn plate(&mut self, r: Rect, radius: f32, col: Color) {
        self.p.fill(r, radius, col);
        self.edge(r, radius);
    }
    /// A line with as much in it as `v` says.
    pub fn tube(&mut self, r: Rect, v: f32, col: Color, track: Color) {
        // On whole pixels, or a thin line is a blur.
        let k = self.p.scale;
        let y = (r.y * k).round() / k;
        let r = rect(r.x, y, r.w, (r.h * k).round().max(1.0) / k);
        let q = r.h / 2.0;
        self.p.fill(r, q, track);
        if v > 0.0 {
            self.p.fill(rect(r.x, r.y, (r.w * v.min(1.0)).max(r.h), r.h), q, col);
        }
    }
    pub fn level(&self, b: Rect, v: f32, tint: Option<Color>, track: Option<Color>) {
        let k = self.p.scale;
        for (r, col) in level_parts(b, v, k).into_iter().zip(level_colors(&self.c, tint, track)).take(2) {
            self.p.fill(rect(r.x / k, r.y / k, r.w / k, r.h / k), r.h / k / 2.0, col);
        }
    }
    /// The name of a part, as far from what is above it as from what is below.
    pub fn section(&self, a: &mut Rect, s: &str) {
        self.text(s, a.cut_top(crate::views::SECTION), 12.5, 600, self.c.dim);
    }
    /// A sign at the end of a row. The sign ends where the row does, the round place around it goes a little further.
    pub fn end_button(&mut self, row: &mut Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        let r = rect(row.right() - 22.5, row.cy() - 15.0, 30.0, 30.0);
        row.cut_right(30.0);
        self.icon_button(r, glyph, label, act)
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = r.h / 2.0;
        let size = if r.h <= crate::views::BUTTON { 12.0 } else { 13.0 };
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, size, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, size, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), size, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on, label);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&mut self, r: Rect, pad: f32, on: bool, label: &str) {
        let c = self.c;
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        let knob = |x: f32| rect(x, 12.0, 0.0, 0.0).inset(-8.5, -8.5);
        let col = match on {
            _ if self.clear() => Color::WHITE,
            true => c.on_accent,
            false => c.dim,
        };
        // The colour comes from where the knob was, and goes back there.
        let fill = Fill { on, radius: 12.0, cols: [c.track, c.accent], from: (12.0, 12.0) };
        self.row(Piece { fill: Some(fill), thumb: Some((knob(if on { 30.0 } else { 12.0 }), 8.5, col)), ..Piece::new(format!("switch:{label}"), t) });
    }
    /// A piece on top of what is painted, by a name nothing else has.
    fn row(&mut self, mut p: Piece) {
        while self.out.pieces.iter().any(|o| o.key == p.key) {
            p.key.push('+');
        }
        p.over = true;
        self.out.pieces.push(p);
    }
    fn cells(r: Rect, n: usize) -> impl Iterator<Item = Rect> {
        r.inset(3.0, 3.0).columns(n, 3.0).into_iter()
    }
    /// The words of a row to choose from.
    pub fn words(&self, r: Rect, words: &[(String, bool)]) {
        for ((label, on), cell) in words.iter().zip(Self::cells(r, words.len().max(1))) {
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
        }
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.out.pieces.push(Piece { level: Some((rect(0.0, 0.0, r.w, r.h), v)), under: glyph.is_some(), over: glyph.is_none(), ..Piece::new(format!("slider:{label}"), r) });
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        let (c, home) = (self.c, rect(0.0, 0.0, r.w, r.h));
        let on = items.iter().position(|i| i.1).and_then(|i| Self::cells(home, items.len()).nth(i));
        let words: Vec<_> = items.iter().map(|i| (i.0.clone(), i.1)).collect();
        let key = words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join("|");
        let fill = Fill { on: false, radius: r.h / 2.0, cols: [c.well, c.well], from: (0.0, 0.0) };
        self.row(Piece { fill: Some(fill), thumb: on.map(|t| (t, t.h / 2.0, c.raised)), words, ..Piece::new(format!("row:{key}"), r) });
        for ((label, on, act), cell) in items.iter().zip(Self::cells(r, items.len())) {
            let s = self.spot(cell, label, cell.h / 2.0, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        let q = (r.h / 2.0).min(24.0);
        self.p.fill(r, q, if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, q, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f == Field::WifiPassword;
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| {
            let prefix: String = shown.chars().take(at).collect();
            self.p.measure(&prefix, size, 400)
        };
        let caret = x(if on { t.display_caret() } else { t.caret });
        let preedit = on.then(|| t.preedit_range()).flatten().map(|(l, r)| (x(l), x(r)));
        let marked = if preedit.is_some() {
            None
        } else {
            let m = t.selection();
            (m.0 != m.1).then(|| (x(m.0), x(m.1)))
        };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = preedit {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &mybar_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// The round sign Teams has for this.
pub fn presence_sign(p: &Painter, c: &Palette, r: Rect, s: Presence) {
    const AWAY: Color = mybar_core::color::rgb(0xf2b338);
    let dot = |col| p.circle(r.cx(), r.cy(), r.h / 2.0, col);
    match s {
        Presence::Available => dot(c.good),
        Presence::Busy => dot(c.bad),
        Presence::DoNotDisturb => {
            dot(c.bad);
            p.fill(r.center(r.w * 0.56, r.h * 0.17), r.h * 0.085, Color::WHITE);
        }
        Presence::BeRightBack | Presence::Away => dot(AWAY),
        Presence::Offline | Presence::Reset => p.stroke(r, r.h / 2.0, 1.6, c.dim),
    }
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Signed(b, s) => {
            p.image_fit(b, r, 1.0);
            let d = (r.h * 0.4).round();
            let q = rect(r.right() - d, r.bottom() - d, d, d);
            p.circle(q.cx(), q.cy(), d / 2.0 + 1.5, c.solid);
            match s {
                Sign::Is(s) => presence_sign(p, c, q, *s),
                Sign::News => {
                    p.circle(q.cx(), q.cy(), d / 2.0, c.bad);
                    p.icon(g::BELL, q, d * 0.68, Color::WHITE);
                }
            }
        }
        Drawn::Art(b, cover) => {
            // The small ones follow the round corner of their card.
            let round = if r.h < 60.0 { r.h * 0.29 } else { r.h * 0.125 };
            if *cover {
                p.image(b, r, round, 1.0);
            } else {
                p.fill(r, round, c.track);
                p.image_fit(b, r.center(r.w * 0.5, r.h * 0.5), 1.0);
            }
        }
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        // The compositor turns it.
        Drawn::Arrow(_) => p.icon(g::DOWN, r, 15.0, c.dim),
        Drawn::Words(name, w, more) => {
            p.text(name, rect(r.x, r.y, w.min(r.w), r.h), Ui::style(13.5, 600, c.text, Align::Left));
            if r.w > w + 24.0 {
                p.text(more, rect(r.x + w + 10.0, r.y, r.w - w - 10.0, r.h), Ui::style(13.5, 400, c.dim, Align::Left));
            }
        }
        // Four drops around a point.
        Drawn::Mark => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let s = r.h * 0.285;
                let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                p.fill(q, s * 0.38, if dx * dy > 0.0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if mybar_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, mybar_core::i18n::tr(u))
}
/// How high the line of a level is.
pub const LEVEL: f32 = 8.0;
/// How wide the drop on it is.
const BEAD: f32 = 22.0;
/// And the bright spot in a line that is high enough to hold one.
const SPOT: f32 = 12.0;
/// A thick line has its icon at the beginning, and nothing else has room there.
pub fn thick(b: Rect) -> bool {
    b.h > BEAD
}
/// What pieces have below what is painted, for a picture of them.
pub fn grounds(ui: &mut Ui, pieces: &[Piece]) {
    for i in pieces {
        if let Some(f) = i.fill {
            ui.p.fill(i.r, f.radius, f.cols[0]);
            if f.on {
                ui.p.fill(i.r, f.radius, f.cols[1]);
            }
        }
        if let Some((b, v)) = i.level {
            ui.level(b.offset(i.r.x, i.r.y), v, i.tint, i.track);
        }
        if let Some((r, q, col)) = i.thumb {
            ui.p.fill(r.offset(i.r.x, i.r.y), q, col);
        }
        ui.words(i.r, &i.words);
    }
}
/// A level in pixels: the line, how far its colour goes, and the drop at its end. All of them lie on whole pixels,
/// with the drop in the middle of the line, or their edges would be a blur.
pub fn level_parts(b: Rect, v: f32, k: f32) -> [Rect; 3] {
    let (x, y) = ((b.x * k).round(), (b.y * k).round());
    let (w, h) = ((b.w * k).round(), (b.h * k).round().max(1.0));
    let bead = (if thick(b) { SPOT } else { BEAD } * k).round();
    let bead = if (bead - h) % 2.0 == 0.0 { bead } else { bead + 1.0 };
    if thick(b) {
        // Never less than a circle, and the spot is in the middle of its round end.
        let full = h + ((w - h) * v.clamp(0.0, 1.0)).round();
        return [rect(x, y, w, h), rect(x, y, full, h), rect(x + full - (h + bead) / 2.0, y + (h - bead) / 2.0, bead, bead)];
    }
    let full = (w * v.clamp(0.0, 1.0)).round();
    let at = (x + full - (bead / 2.0).floor()).clamp(x, x + w - bead);
    // As little as there is still has round ends.
    [rect(x, y, w, h), rect(x, y, if full > 0.0 { full.max(h) } else { 0.0 }, h), rect(at, y - (bead - h) / 2.0, bead, bead)]
}
/// The colours of a level: the line, what is in it, and the middle of the drop.
pub fn level_colors(c: &Palette, tint: Option<Color>, track: Option<Color>) -> [Color; 3] {
    let col = tint.unwrap_or(c.accent);
    [track.unwrap_or(c.track), col, if c.blur > 0.0 { Color::WHITE } else { col.mix(c.text, 0.35) }]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_level_lies_on_whole_pixels_with_its_drop_in_the_middle() {
        for k in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
            for v in [0.0, 0.013, 0.35, 1.0] {
                let [line, fill, bead] = level_parts(rect(0.0, 5.0, 320.0, LEVEL), v, k);
                for n in [line, fill, bead].iter().flat_map(|r| [r.x, r.y, r.w, r.h]) {
                    assert_eq!(n, n.round(), "{k} {v}");
                }
                assert_eq!(bead.cy(), line.cy(), "{k}");
                assert!(bead.x >= line.x && bead.right() <= line.right());
                assert!(fill.right() >= bead.x.min(line.x + line.h) && fill.right() <= line.right());
                assert_eq!(fill.w == 0.0, v == 0.0);
                let [line, fill, bead] = level_parts(rect(0.0, 0.0, 348.0, 38.0), v, k);
                assert_eq!((bead.cy(), bead.cx()), (line.cy(), fill.right() - line.h / 2.0), "{k} {v}");
                assert!([line, fill, bead].iter().all(|r| [r.x, r.y, r.w, r.h].iter().all(|n| *n == n.round())), "{k} {v}");
            }
        }
    }
}
