//! All that is open, screen by screen, and sharing the screens among it.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use crate::win;
use smooth_compose::{Actor, Stage};
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::tile::{place, Tiling};
use smooth_core::{rect, Rect};
use smooth_platform::util::Monitor;
use smooth_platform::wins;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Between two windows, in units of the interface: as much as between two of our panels.
const APART: f32 = 8.0;
/// How often things can be taken back.
const BACK: usize = 10;
/// Programs take a moment to change their size. After these many milliseconds each is looked at again.
const LOOKS: [u64; 3] = [160, 260, 500];

/// Automatic checks arrange only windows with this in their title, never those of somebody at work.
const CHECKED: &str = "smooth-test";

/// One of the screens.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: isize,
    pub name: String,
    pub area: Rect,
    pub work: Rect,
    pub scale: f32,
}
impl Room {
    pub fn upright(&self) -> bool {
        self.area.h > self.area.w
    }
    fn share(&self, all: &[isize], how: Tiling) -> Vec<(isize, Rect)> {
        let gap = (APART * self.scale).round();
        all.iter().copied().zip(how.slots(all.len(), self.upright()).into_iter().map(|s| place(s, self.work, gap))).collect()
    }
}
/// A window as the map shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    pub hwnd: isize,
    pub room: isize,
    pub at: Rect,
    /// Whether it can be arranged.
    pub moves: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tiled {
    pub how: Tiling,
    /// In the order of the places, and where each came to stand.
    pub wins: Vec<(isize, Rect)>,
}
/// Windows on their way to where they were sent.
#[derive(Default)]
pub struct Moving {
    pub to: Vec<(isize, Rect, Rect)>,
    pub looks: usize,
}
/// The pictures of windows that travel over the real ones, which are there already.
pub struct Play {
    stage: Stage,
    win: isize,
    /// Where it is on the desktop.
    area: Rect,
    /// Where each really was, and where it is to be.
    ways: Vec<(isize, Option<Rect>, Rect)>,
    /// No later than this.
    ends: Instant,
    /// The programs have drawn themselves anew.
    renewed: bool,
    fading: bool,
}
impl Drop for Play {
    fn drop(&mut self) {
        win::destroy(self.win);
    }
}
/// How long a program gets to draw itself in its new size. Until then its picture shows only what it had before.
const REDRAWN: Duration = Duration::from_millis(150);
/// How long the pictures take to uncover the windows.
const UNCOVER: Duration = Duration::from_millis(90);

#[derive(Default)]
pub struct Desk {
    /// Windows are changing their size: live pictures of them would be cut off.
    pub changing: bool,
    pub rooms: Vec<Room>,
    /// The one the panel shows.
    pub room: isize,
    /// Front to back. Up to date while the panel is open.
    pub stands: Vec<Stand>,
    pub tiled: HashMap<isize, Tiled>,
    pub back: Vec<Vec<wins::Was>>,
    pub moving: Option<Moving>,
    /// The window on the pointer, and the one it would change places with.
    pub swap: Option<(isize, Option<isize>)>,
    /// The screen it would go to.
    pub into: Option<isize>,
}
impl Desk {
    pub fn here(&self) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == self.room).or(self.rooms.first())
    }
    /// The windows of a screen that can be arranged: in the order they have, or else the last used one first.
    pub fn movable(&self, room: isize) -> Vec<isize> {
        let now: Vec<isize> = self.stands.iter().filter(|s| s.room == room && s.moves).map(|s| s.hwnd).collect();
        match self.tiled.get(&room) {
            Some(t) if t.wins.len() == now.len() && t.wins.iter().all(|w| now.contains(&w.0)) => t.wins.iter().map(|w| w.0).collect(),
            _ => now,
        }
    }
    /// Forget arrangements that are none any more: a window came, went or was moved by hand.
    fn check(&mut self) {
        let stands = &self.stands;
        self.tiled.retain(|room, t| {
            let here: Vec<&Stand> = stands.iter().filter(|s| s.room == *room && s.moves).collect();
            here.len() == t.wins.len() && t.wins.iter().all(|(h, r)| here.iter().any(|s| s.hwnd == *h && near(s.at, *r)))
        });
    }
}
fn near(a: Rect, b: Rect) -> bool {
    [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|d| d.abs() <= 3.0)
}

/// What the screens are called: by where they are from the main one. Two on the same side get a number.
pub fn names(of: &[Monitor]) -> Vec<String> {
    let Some(p) = of.iter().find(|m| m.primary) else { return of.iter().map(|m| m.name.clone()).collect() };
    let side = |m: &Monitor| {
        if m.primary {
            "Main"
        } else if m.x + m.w <= p.x {
            "Left"
        } else if m.x >= p.x + p.w {
            "Right"
        } else if m.y < p.y {
            "Above"
        } else {
            "Below"
        }
    };
    let sides: Vec<&str> = of.iter().map(side).collect();
    let nth = |i: usize| sides[..i].iter().filter(|s| **s == sides[i]).count();
    (0..of.len()).map(|i| if sides.iter().filter(|s| **s == sides[i]).count() > 1 { format!("{} {}", tr(sides[i]), nth(i) + 1) } else { tr(sides[i]).into() }).collect()
}

impl App {
    /// See where all windows are.
    pub fn survey(&mut self) {
        let screens: Vec<Monitor> = self.st.displays.iter().map(|d| d.1.clone()).collect();
        let area = |m: &Monitor| smooth_core::rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32);
        let checks = self.run.hands_off;
        let d = &mut self.st.desk;
        d.rooms = names(&screens).into_iter().zip(&screens).map(|(name, m)| Room { id: m.id, name, area: area(m), work: wins::work_area(m.id).unwrap_or(area(m)), scale: m.scale }).collect();
        // Those on their way count as being there.
        let ways = self.play.as_ref().map_or(&[][..], |p| &p.ways);
        let goes = |h: isize| ways.iter().find(|w| w.0 == h).map(|w| w.2);
        let going = |h: isize| goes(h).or_else(|| d.moving.as_ref().and_then(|m| m.to.iter().find(|w| w.0 == h)).map(|w| w.1));
        d.stands = self
            .st
            .wins
            .iter()
            .filter(|w| !w.minimized)
            .filter_map(|w| {
                let at = going(w.hwnd).or_else(|| wins::seen(w.hwnd))?;
                let room = d.rooms.iter().find(|r| r.area.contains(at.cx(), at.cy())).map_or(w.monitor, |r| r.id);
                Some(Stand { hwnd: w.hwnd, room, at, moves: wins::can_tile(w.hwnd, w.pid) && (!checks || w.title.contains(CHECKED)) })
            })
            .collect();
        if d.moving.is_none() {
            d.check();
        }
        self.dirty |= topic::VIEW;
    }
    /// The same if somebody sees it.
    pub fn survey_shown(&mut self) {
        // Pictures of windows that are just changing their size would be cut off.
        if self.panel() == Some(&What::Widget(Island::Windows)) && self.play.as_ref().is_none_or(|p| p.renewed) {
            self.survey();
        }
    }

    /// Send windows somewhere: each with the place it gets. `far`: one that keeps its size on another screen.
    fn send(&mut self, to: Vec<(isize, Rect)>, far: Option<(isize, wins::Landing)>) -> bool {
        let was: Vec<_> = to.iter().map(|w| w.0).chain(far.map(|f| f.0)).filter_map(wins::remember).collect();
        let mut fine = true;
        let mut going = vec![];
        let mut sent = false;
        let mut ways = vec![];
        if let Some((h, l)) = far {
            sent = wins::obeys(h);
            fine = sent;
            if sent {
                ways.push((h, wins::End::Land(l), l.seen));
            }
        }
        for (h, at) in to {
            let work = self.st.desk.rooms.iter().find(|r| r.area.contains(at.cx(), at.cy())).map_or(at, |r| r.work);
            if wins::obeys(h) {
                ways.push((h, wins::End::Put(at), at));
                going.push((h, at, work));
            } else {
                fine = false;
            }
        }
        self.travel(ways);
        if sent || !going.is_empty() {
            self.can_go_back(was);
            self.st.desk.moving = Some(Moving { to: going, looks: 0 });
            self.later(Tick::Desk, LOOKS[0]);
        }
        if !fine {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
        self.dirty |= topic::VIEW;
        self.survey_shown();
        fine
    }
    /// Off they go, on the screen and on the map.
    fn travel(&mut self, ways: Vec<(isize, wins::End, Rect)>) {
        let time = self.motion.arrange();
        // One that is still on its way sets out from where it is seen.
        let now = |h: isize| self.play.as_ref().and_then(|p| Some(p.stage.now(h)?.offset(p.area.x, p.area.y))).or_else(|| wins::seen(h));
        let map: Vec<_> = ways.iter().filter_map(|w| Some((w.0, now(w.0)?, w.2))).collect();
        let play = if time.is_zero() { None } else { self.play(&map, time) };
        // An earlier one ends here, below the new one.
        self.play = play;
        self.show_play();
        match &mut self.play {
            Some(p) => {
                let _ = p.stage.go(time);
                self.st.desk.changing = true;
                ways.iter().for_each(|w| w.1.reach(w.0));
                self.later(Tick::Play, REDRAWN.min(time).as_millis() as u64);
            }
            // There is nothing to be seen on its way.
            None => {
                ways.iter().for_each(|w| w.1.reach(w.0));
                self.survey_shown()
            }
        }
    }
    /// Cover the screens these windows leave and reach with pictures of all that is there.
    fn play(&self, ways: &[(isize, Rect, Rect)], time: Duration) -> Option<Play> {
        let meets = |a: &Rect, b: &Rect| a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
        let areas = || self.st.desk.rooms.iter().filter(|r| ways.iter().any(|w| meets(&r.area, &w.1) || meets(&r.area, &w.2)));
        let edge = |f: fn(&Rect) -> f32, pick: fn(f32, f32) -> f32| areas().map(|r| f(&r.area)).reduce(pick);
        let (x, y) = (edge(|r| r.x, f32::min)?, edge(|r| r.y, f32::min)?);
        let all = rect(x, y, edge(Rect::right, f32::max)? - x, edge(Rect::bottom, f32::max)? - y);
        let ours: Vec<isize> = self.screens.iter().flat_map(|s| [s.show, s.input]).collect();
        let win = win::stage(x as i32, y as i32, all.w as i32, all.h as i32, &ours).ok()?;
        let local = |r: Rect| rect(r.x - x, r.y - y, r.w, r.h);
        let actors: Vec<Actor> = wins::below(win, all)
            .into_iter()
            .map(|(h, at, alpha)| {
                let (from, to) = ways.iter().find(|w| w.0 == h).map_or((at, at), |w| (w.1, w.2));
                let scale = self.st.desk.rooms.iter().find(|r| r.area.contains(to.cx(), to.cy())).map_or(1.0, |r| r.scale);
                let framed = wins::framed(h);
                Actor { source: h, from: local(from), to: local(to), alpha, beyond: wins::beyond(h), radius: if framed { 8.0 * scale } else { 0.0 }, reach: if framed { 38.0 * scale } else { 0.0 } }
            })
            .collect();
        let Some(stage) = Stage::new(&self.gfx, win, &actors).filter(|s| ways.iter().any(|w| s.shows(w.0))) else {
            win::destroy(win);
            return None;
        };
        let play =
            Play { stage, win, area: all, ways: ways.iter().map(|w| (w.0, wins::seen(w.0), w.2)).collect(), ends: Instant::now() + time + Duration::from_millis(350), renewed: false, fading: false };
        win::unveil(win);
        play.stage.wait();
        Some(play)
    }
    /// Glass shows what is behind it, and that is the pictures now.
    fn show_play(&mut self) {
        let over = self.play.as_ref().map(|p| (p.win, p.area));
        for s in &mut self.screens {
            s.over = over;
            s.look_behind();
        }
    }
    /// The pictures are where they should be. Are the windows there too?
    pub fn played(&mut self) {
        let Some(p) = &mut self.play else { return };
        if p.fading {
            self.play = None;
            self.show_play();
            return self.survey_shown();
        }
        // By now the programs have drawn themselves in their new size, or nearly all of them.
        p.stage.renew(UNCOVER);
        let first = !std::mem::replace(&mut p.renewed, true);
        let late = p.ways.iter().any(|(h, was, to)| wins::seen(*h) == *was && *was != Some(*to));
        let left = p.stage.left();
        if Instant::now() < p.ends && (late || !left.is_zero()) {
            let ms = left.as_millis().max(25) as u64;
            self.later(Tick::Play, ms);
        } else {
            p.fading = true;
            p.stage.fade(UNCOVER);
            self.later(Tick::Play, UNCOVER.as_millis() as u64 + 20);
        }
        if first {
            self.st.desk.changing = false;
            self.survey_shown();
        }
    }
    pub fn can_go_back(&mut self, was: Vec<wins::Was>) {
        let back = &mut self.st.desk.back;
        back.push(was);
        back.drain(..back.len().saturating_sub(BACK));
    }
    /// Have they arrived?
    pub fn arrive(&mut self) {
        let Some(mut m) = self.st.desk.moving.take() else { return };
        for (h, at, work) in &m.to {
            wins::settle(*h, *at, *work);
        }
        // Some do not become as small as they should: then their picture has to go where they are.
        if let Some(p) = self.play.as_mut().filter(|p| !p.fading) {
            for (h, was, _) in &p.ways {
                if let Some(q) = wins::seen(*h).filter(|q| Some(*q) != *was) {
                    p.stage.aim(*h, rect(q.x - p.area.x, q.y - p.area.y, q.w, q.h));
                }
            }
        }
        m.looks += 1;
        if let Some(ms) = LOOKS.get(m.looks) {
            self.st.desk.moving = Some(m);
            self.later(Tick::Desk, *ms);
            return;
        }
        // Some do not become as small as they should. Where they are now is where they belong.
        for t in self.st.desk.tiled.values_mut() {
            for w in &mut t.wins {
                w.1 = wins::seen(w.0).unwrap_or(w.1);
            }
        }
        self.windows();
        self.survey_shown();
    }

    /// Share these screens among their windows.
    fn arrange(&mut self, how: Vec<(isize, Tiling)>) {
        let mut to = vec![];
        for (room, how) in how {
            let all = self.st.desk.movable(room);
            let Some(r) = self.st.desk.rooms.iter().find(|r| r.id == room) else { continue };
            let new = r.share(&all, how);
            to.extend(new.iter().copied());
            self.st.desk.tiled.insert(room, Tiled { how, wins: new });
        }
        if !to.is_empty() {
            self.send(to, None);
        }
    }
    pub fn tile(&mut self, room: isize, how: Tiling) {
        self.windows();
        self.survey();
        self.arrange(vec![(room, how)]);
    }
    /// The screen somebody works on: in the best way, then in the next one.
    pub fn tile_next(&mut self) {
        self.windows();
        self.survey();
        let d = &self.st.desk;
        let open = self.panel() == Some(&What::Widget(Island::Windows));
        let front = wins::foreground();
        let room = if open { d.here().map(|r| r.id) } else { d.stands.iter().find(|s| s.hwnd == front).or(d.stands.first()).map(|s| s.room) };
        let Some(r) = d.rooms.iter().find(|r| Some(r.id) == room) else { return };
        if let Some(how) = Tiling::next(d.tiled.get(&r.id).map(|t| t.how), d.movable(r.id).len(), r.upright()) {
            self.arrange(vec![(r.id, how)]);
        }
    }
    pub fn tile_all(&mut self) {
        self.windows();
        self.survey();
        let d = &self.st.desk;
        let best = |r: &Room| Some((r.id, d.tiled.get(&r.id).map(|t| t.how).or(Tiling::options(d.movable(r.id).len(), r.upright()).first().copied())?));
        let all = d.rooms.iter().filter_map(best).collect();
        self.arrange(all);
    }
    /// All as it was before the last time.
    pub fn tile_back(&mut self) {
        let Some(was) = self.st.desk.back.pop() else { return };
        self.cancel(Tick::Desk);
        self.st.desk.moving = None;
        self.st.desk.tiled.clear();
        // The one in front last, so that nothing else ends above it.
        self.travel(was.iter().rev().map(|w| (w.hwnd, wins::End::Back(*w), w.seen)).collect());
        self.survey_shown();
        let time = self.motion.arrange().as_millis() as u64;
        self.after(Tick::Windows, time + 200);
        self.after(Tick::Desk, time + 500);
    }
    /// Two windows change places.
    pub fn swap(&mut self, a: isize, b: isize) {
        let d = &self.st.desk;
        let find = |h: isize| d.stands.iter().find(|s| s.hwnd == h).cloned();
        let (Some(x), Some(y)) = (find(a), find(b)) else { return };
        if !x.moves || !y.moves {
            return self.say(tr("This window stays where it is"), "");
        }
        for t in self.st.desk.tiled.values_mut() {
            for w in &mut t.wins {
                w.0 = if w.0 == a {
                    b
                } else if w.0 == b {
                    a
                } else {
                    w.0
                };
            }
        }
        self.send(vec![(a, y.at), (b, x.at)], None);
    }
    /// A window goes to another screen. Where the windows share the screen it gets its part, and what it leaves is shared anew.
    pub fn hand_over(&mut self, h: isize, room: isize) {
        let d = &self.st.desk;
        let Some(s) = d.stands.iter().find(|s| s.hwnd == h && s.room != room).cloned() else { return };
        let Some(there) = d.rooms.iter().find(|r| r.id == room).cloned() else { return };
        if !s.moves {
            return self.say(tr("This window stays where it is"), "");
        }
        let mut to = vec![];
        let mut far = None;
        for id in [s.room, room] {
            let Some(r) = self.st.desk.rooms.iter().find(|r| r.id == id).cloned() else { continue };
            let Some(t) = self.st.desk.tiled.remove(&id) else { continue };
            let mut all: Vec<isize> = t.wins.iter().map(|w| w.0).filter(|w| *w != h).collect();
            if id == room {
                all.push(h);
            }
            let Some(how) = t.how.keep(all.len(), r.upright()) else { continue };
            let wins = r.share(&all, how);
            to.extend(wins.iter().copied());
            self.st.desk.tiled.insert(id, Tiled { how, wins });
        }
        if !to.iter().any(|w| w.0 == h) {
            far = wins::landing(h, there.work.cx() as i32, there.work.cy() as i32).map(|l| (h, l));
        }
        let top = wins::on_top(h);
        if self.send(to, far) && !top {
            // Else it might arrive behind what is there.
            wins::raise(h);
        }
        self.st.desk.room = room;
        self.after(Tick::Windows, self.motion.arrange().as_millis() as u64 + 200);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::rect;

    #[test]
    fn screens_are_called_by_their_side() {
        let m = |x, y, w, h, primary| Monitor { id: x as isize, name: String::new(), x, y, w, h, scale: 1.0, primary };
        let mut all = vec![m(0, 0, 2560, 1440, true), m(5, -1440, 2560, 1440, false), m(-1080, -760, 1080, 1920, false)];
        assert_eq!(names(&all), ["Main", "Above", "Left"]);
        all.push(m(-3000, 0, 1920, 1080, false));
        assert_eq!(names(&all), ["Main", "Above", "Left 1", "Left 2"]);
    }
    #[test]
    fn an_arrangement_lasts_until_something_moves() {
        let r = |x| rect(x, 0.0, 100.0, 100.0);
        let s = |hwnd, x| Stand { hwnd, room: 1, at: r(x), moves: true };
        // The front one is not the one in the first place.
        let mut d = Desk { stands: vec![s(2, 100.0), s(1, 0.0)], ..Default::default() };
        d.tiled.insert(1, Tiled { how: Tiling::Columns, wins: vec![(1, r(0.0)), (2, r(100.0))] });
        d.check();
        assert_eq!(d.movable(1), [1, 2], "they keep their order");
        d.stands[0].at.x += 40.0;
        d.check();
        assert!(d.tiled.is_empty());
        assert_eq!(d.movable(1), [2, 1], "the last used one first");
    }
}
