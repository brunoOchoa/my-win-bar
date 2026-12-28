//! What Claude is doing, on the AI part of the bar and in the card of its session.

use crate::state::*;
use crate::ui::*;
use smooth_core::agents::Phase;
use smooth_core::claude::Session;
use smooth_core::color::{Color, Palette};
use smooth_core::date::countdown;
use smooth_core::i18n::{span, tr};
use smooth_core::trail::{Deed, News, Part, Step, Trail};
use smooth_core::{rect, Rect};
use smooth_platform::util::now;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Good,
    Bad,
    Wants,
}
/// One line about it: a sign, a few words and a time or the like.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub glyph: char,
    pub words: String,
    pub tail: String,
    pub tone: Tone,
    /// So many other sessions are at work.
    pub others: usize,
}
impl Line {
    fn new(glyph: char, words: &str, tail: String, tone: Tone) -> Line {
        Line { glyph, words: words.into(), tail, tone, others: 0 }
    }
    fn color(&self, c: &Palette) -> Color {
        match self.tone {
            Tone::Plain => c.text,
            Tone::Good => c.good,
            Tone::Bad => c.bad,
            Tone::Wants => c.warn,
        }
    }
}

fn glyph(d: Deed) -> char {
    match d {
        Deed::Search => g::SEARCH,
        Deed::Read => g::FILE,
        Deed::Edit => g::PENCIL,
        Deed::Web => g::GLOBE,
        Deed::Run => g::TERMINAL,
        Deed::Build => g::WRENCH,
        Deed::Test => g::TEST,
        Deed::Commit => g::BRANCH,
        Deed::Push => g::UPLOAD,
        Deed::Helper => g::PERSON,
        Deed::Tool => g::APPS,
    }
}
fn words(s: &Step, over: bool) -> String {
    // Its own words say more than the name of a program.
    if !s.about.is_empty() {
        return s.about.clone();
    }
    let t = match (s.deed, over) {
        (Deed::Search, false) => tr("Searching"),
        (Deed::Search, true) => tr("Searched"),
        (Deed::Read, false) => tr("Reading {}"),
        (Deed::Read, true) => tr("Read {}"),
        (Deed::Edit, false) => tr("Editing {}"),
        (Deed::Edit, true) => tr("Edited {}"),
        (Deed::Web, false) => tr("Searching the web"),
        (Deed::Web, true) => tr("Searched the web"),
        (Deed::Run, false) if s.names.is_empty() => tr("Running a command"),
        (Deed::Run, true) if s.names.is_empty() => tr("Ran a command"),
        (Deed::Run, false) => tr("Running {}"),
        (Deed::Run, true) => tr("Ran {}"),
        (Deed::Build, false) => tr("Building"),
        (Deed::Build, true) => tr("Built"),
        (Deed::Test, false) => tr("Testing"),
        (Deed::Test, true) => tr("Tested"),
        (Deed::Commit, false) => tr("Committing"),
        (Deed::Commit, true) => tr("Commit saved"),
        (Deed::Push, false) => tr("Pushing"),
        (Deed::Push, true) => tr("Pushed"),
        (Deed::Helper, false) => tr("Helpers at work"),
        (Deed::Helper, true) => tr("Helpers worked"),
        (Deed::Tool, false) => tr("Using a tool"),
        (Deed::Tool, true) => tr("Used a tool"),
    };
    match (s.names.last(), s.n) {
        (Some(n), _) if t.contains("{}") => {
            let more = s.names.len() - 1;
            t.replace("{}", n) + &if more > 0 { format!(" +{more}") } else { String::new() }
        }
        (_, n) if n > 1 && over => format!("{} ×{n}", t.replace("{}", "").trim()),
        _ => t.replace("{}", "").trim().into(),
    }
}
/// What a session at work is doing now: the thing on its list, if it keeps one, with the sign and the time of the step.
fn doing(s: &Session, t: Option<&Trail>, now: i64) -> Line {
    let l = step(s, t, now);
    match t.and_then(Trail::task) {
        Some(w) => Line { words: w.into(), ..l },
        None => l,
    }
}
fn step(s: &Session, t: Option<&Trail>, now: i64) -> Line {
    match t.map(|t| t.now(now)) {
        Some(Ok(step)) => Line::new(glyph(step.deed), &words(step, false), countdown(step.took(now)), Tone::Plain),
        Some(Err(since)) if since > 0 => Line::new(g::MORE, tr("Thinking"), countdown((now - since).max(0)), Tone::Plain),
        _ => Line::new(g::MORE, super::bar::doing(Phase::Working), countdown((now - s.since).max(0)), Tone::Plain),
    }
}
/// Something that has just come about, for a moment.
pub fn news(n: &News) -> Line {
    let (glyph, words, tail, tone) = match n {
        News::Committed(c) => (g::CHECK, tr("Commit saved"), c.clone(), Tone::Good),
        News::Pushed => (g::CHECK, tr("Pushed"), String::new(), Tone::Good),
        News::Tested => (g::CHECK, tr("Tests passed"), String::new(), Tone::Good),
        News::Failed(Deed::Test) => (g::CLOSE, tr("Tests failed"), String::new(), Tone::Bad),
        News::Failed(Deed::Commit) => (g::CLOSE, tr("The commit failed"), String::new(), Tone::Bad),
        News::Failed(Deed::Push) => (g::CLOSE, tr("The push failed"), String::new(), Tone::Bad),
        News::Failed(_) => (g::CLOSE, tr("The build failed"), String::new(), Tone::Bad),
    };
    Line::new(glyph, words, tail, tone)
}
pub fn finished(well: bool, took: i64) -> Line {
    if well {
        Line::new(g::CHECK, tr("Finished"), if took > 0 { tr("in {}").replace("{}", &span(took.max(60))) } else { String::new() }, Tone::Good)
    } else {
        Line::new(g::CLOSE, super::bar::doing(Phase::Failed), String::new(), Tone::Bad)
    }
}
/// What the bar has to say about Claude, if anything.
pub fn line(st: &State) -> Option<Line> {
    if !st.cfg.ai.steps {
        return None;
    }
    if let Some(s) = st.claude_waits().next() {
        let words = if s.phase == Phase::Approval { tr("Wants your permission") } else { tr("Has a question") };
        return Some(Line::new(g::IMPORTANT, words, String::new(), Tone::Wants));
    }
    if let Some((l, _)) = st.flash.as_ref().filter(|f| f.1 > std::time::Instant::now()) {
        return Some(l.clone());
    }
    let (now, all) = (now(), || st.sessions.iter().filter(|s| s.phase == Phase::Working));
    // The one that was asked last: the bar must not jump to and fro between two of them.
    let s = all().max_by_key(|s| st.trails.get(&s.id).map_or(s.since, |t| t.began))?;
    Some(Line { others: all().count() - 1, ..doing(s, st.trails.get(&s.id), now) })
}
/// The place for the words and the time. It does not change from step to step, so that the bar stands still.
pub const ROOM: f32 = 250.0;
pub fn draw(ui: &mut Ui, mut r: Rect, l: &Line) {
    let c = ui.c;
    let col = l.color(&c);
    if l.others > 0 {
        let more = format!("+{}", l.others);
        let w = ui.p.measure(&more, 11.0, 600) + 12.0;
        let chip = r.cut_right(w).center(w, 18.0);
        ui.p.fill(chip, 9.0, c.track);
        ui.center(&more, chip, 11.0, 600, c.text);
        r.cut_right(7.0);
    }
    if !l.tail.is_empty() {
        let w = ui.p.measure(&l.tail, 12.5, 400) + 1.0;
        ui.right(&l.tail, r.cut_right(w), 12.5, 400, c.dim);
        r.cut_right(8.0);
    }
    ui.text(&l.words, r, 13.0, 600, col);
}
pub fn icon(ui: &Ui, r: Rect, l: &Line) {
    ui.p.icon(l.glyph, r, 13.0, l.color(&ui.c));
}

/// How high a line of the list in a card is.
const ROW: f32 = 22.0;
const SHOWN: usize = 5;
/// The steps before the one that is shown anyway.
fn before(s: &Session, t: &Trail) -> impl Iterator<Item = Step> {
    // With a list of its own, that is what the card says, and the step comes first here.
    let now = if s.phase == Phase::Working && t.task().is_none() { t.now(now()).ok().cloned() } else { None };
    let going = t.now(self::now()).ok().cloned();
    t.steps.clone().into_iter().rev().filter(move |s| (s.over() || going.as_ref() == Some(s)) && Some(s) != now.as_ref()).take(SHOWN)
}
fn open<'a>(st: &'a State, s: &Session) -> Option<&'a Trail> {
    st.trails.get(&s.id).filter(|_| st.unfolded.as_ref() == Some(&s.id))
}
/// Whether there is a list to open.
pub fn has(st: &State, s: &Session) -> bool {
    st.cfg.ai.steps && s.ask.is_none() && st.trails.get(&s.id).is_some_and(|t| !t.steps.is_empty())
}
pub fn height(st: &State, s: &Session) -> f32 {
    let Some(t) = open(st, s).filter(|_| has(st, s)) else { return 0.0 };
    (before(s, t).count() + !t.plan.is_empty() as usize) as f32 * ROW
}
/// What the session does now, in place of the word for being at work.
pub fn at_work(ui: &mut Ui, mut r: Rect, s: &Session) -> bool {
    let st = ui.st;
    if !st.cfg.ai.steps || s.phase != Phase::Working || s.ask.is_some() {
        return false;
    }
    let l = doing(s, st.trails.get(&s.id), now());
    ui.p.icon(l.glyph, r.cut_left(14.0), 12.0, ui.c.accent);
    r.cut_left(7.0);
    let w = ui.p.measure(&l.tail, 11.5, 400) + 4.0;
    ui.right(&l.tail, r.cut_right(w), 11.5, 400, ui.c.dim);
    ui.text(&l.words, r, 12.0, 600, ui.c.text);
    true
}
/// The list, below that.
pub fn list(ui: &mut Ui, mut a: Rect, s: &Session) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = open(st, s) else { return };
    for step in before(s, t) {
        let mut r = a.cut_top(ROW);
        let (glyph, col) = if step.failed { (g::CLOSE, c.warn) } else { (glyph(step.deed), c.dim) };
        ui.p.icon(glyph, r.cut_left(14.0), 11.5, col);
        r.cut_left(7.0);
        let took = countdown(step.took(now()));
        let w = ui.p.measure(&took, 11.5, 400) + 4.0;
        ui.right(&took, r.cut_right(w), 11.5, 400, c.faint);
        // What did not work out has not been done.
        ui.text(&words(&step, step.over() && !step.failed), r, 12.0, 400, if step.over() { c.dim } else { c.text });
    }
    if let Some((n, all)) = t.at() {
        let mut r = a.cut_top(ROW);
        let said = tr("Step {} of {}").replacen("{}", &n.to_string(), 1).replacen("{}", &all.to_string(), 1);
        let w = ui.p.measure(&said, 11.5, 400) + 10.0;
        ui.text(&said, r.cut_left(w), 11.5, 400, c.faint);
        let one = (r.w + 4.0) / all as f32;
        for (i, p) in t.plan.iter().enumerate() {
            let col = match p.0 {
                Part::Done => c.accent,
                Part::Now => c.accent.alpha(0.5),
                Part::Open => c.track,
            };
            ui.p.fill(rect(r.x + one * i as f32, r.cy() - 2.0, (one - 4.0).max(1.0), 5.0), 2.5, col);
        }
    }
}
