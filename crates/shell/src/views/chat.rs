//! Messages that can be answered from here: the lower part of their card, and a panel with what was said.
use super::*;
use crate::ui::{g, Kind};
use mybar_core::config::Island;
use mybar_core::i18n::tr;
use mybar_core::presence::Sign;
use mybar_core::{rect, Rect};
use mybar_platform::notify::Note;

const W: f32 = 380.0;
/// The most that what was said may take. What is older is in the program itself.
const SAID: f32 = 300.0;
const SIZE: f32 = 13.0;
const AIR: (f32, f32) = (12.0, 7.0);
const BETWEEN: f32 = 6.0;
const NOTE: f32 = 18.0;

pub fn card_height(st: &State) -> f32 {
    CONTROL + if st.cfg.alerts.phrases.is_empty() { 0.0 } else { BUTTON + GAP }
}
/// The answers that need no typing, as many as there is room for.
fn phrases(ui: &mut Ui, r: Rect, act: impl Fn(String) -> Act) {
    let mut x = r.x;
    let st = ui.st;
    for t in &st.cfg.alerts.phrases {
        let w = (ui.p.measure(t, 12.0, 600) + 24.0).ceil().max(40.0);
        if x + w > r.right() {
            continue;
        }
        ui.button(rect(x, r.y, w, r.h), None, t, Kind::Normal, act(t.clone()));
        x += w + BETWEEN;
    }
}
pub fn card(ui: &mut Ui, mut r: Rect, id: u32) {
    let late = ui.st.stack.card(id).is_some_and(|n| !ui.st.answerable(n));
    if late && !ui.st.cfg.alerts.phrases.is_empty() {
        // The way to answer from here is gone, and a click must not promise one.
        ui.button(r.cut_top(BUTTON), None, tr("Open in Teams"), Kind::Normal, Act::CardOpen(id));
        r.cut_top(GAP);
    } else if !ui.st.cfg.alerts.phrases.is_empty() {
        phrases(ui, r.cut_top(BUTTON), |t| Act::CardReply(id, Some(t)));
        r.cut_top(GAP);
    }
    // It looks like the field it leads to. A card has no keyboard.
    let f = r.cut_top(CONTROL);
    ui.plate(f, CONTROL / 2.0, ui.c.well);
    ui.text(tr("Reply"), f.inset(INSET, 0.0), SIZE, 400, ui.c.faint);
    ui.spot(f, tr("Reply"), CONTROL / 2.0, Act::CardReply(id, None));
}

/// The newest message that waits, and how many there are of all.
pub fn waiting(st: &State, i: Island) -> Option<(&Note, usize)> {
    let app = chat_app(i)?;
    let n = st.talks_of(app).find(|n| st.waits_from(n) > 0)?;
    Some((n, st.talks_of(app).map(|n| st.waits_from(n)).sum()))
}
/// Two lines for the bar, and how many wait: the newest message, else the last thing that was said.
pub fn on_bar(st: &State, i: Island) -> (String, String, usize) {
    let name = || super::settings::island_name(i).to_string();
    let (new, all) = waiting(st, i).unzip();
    let all = all.unwrap_or(0);
    // Whoever does not want to be disturbed does not want it read out to the room either.
    if st.cfg.alerts.do_not_disturb {
        return (name(), String::new(), all);
    }
    // Teams says how its user is seen, which is worth more than what has been read already.
    let sign = st.teams.filter(|_| i == Island::Teams).and_then(|s| if let Sign::Is(p) = s { Some(super::menu::say(p)) } else { None });
    match new.or(st.talks_of(chat_app(i).unwrap_or_default()).next().filter(|_| sign.is_none())) {
        Some(n) => (n.title.clone(), last(st, n), all),
        None => (name(), sign.unwrap_or(tr("No new messages")).into(), all),
    }
}
/// The last thing said, in one line.
fn last(st: &State, n: &Note) -> String {
    let said = st.last_said(n);
    let text = said.map_or(n.body.as_str(), |s| &s.text).replace('\n', " ");
    if said.is_some_and(|s| s.mine.is_some()) {
        format!("{} {text}", tr("You:"))
    } else {
        text
    }
}
fn figure(n: usize) -> String {
    if n > 99 {
        "99+".into()
    } else {
        n.to_string()
    }
}
pub fn badge(sh: &Shared, n: usize) -> f32 {
    (sh.measure(&figure(n), 11.0, 600, None).0 + 11.0).ceil().max(18.0)
}
pub fn count(ui: &mut Ui, r: Rect, n: usize) {
    let r = r.center(r.w, 18.0);
    ui.p.fill(r, 9.0, ui.c.accent);
    ui.center(&figure(n), r, 11.0, 600, ui.c.on_accent);
}

const ROW: f32 = 56.0;
/// As many as are looked at. The rest is in the program itself.
const ROWS: usize = 6;
pub fn list_size(st: &State, i: Island) -> (f32, f32) {
    let n = st.talks_of(chat_app(i).unwrap_or_default()).count().min(ROWS);
    (W, 2.0 * PAD + TITLE + GAP + if n == 0 { 110.0 } else { n as f32 * (ROW + GAP) - GAP })
}
pub fn list(ui: &mut Ui, mut a: Rect, i: Island) {
    let app = chat_app(i).unwrap_or_default();
    let (st, c) = (ui.st, ui.c);
    let mut top = a.cut_top(TITLE);
    let w = ui.p.measure(tr("Open"), 12.0, 600) + 28.0;
    ui.button(top.cut_right(w).center(w, BUTTON), None, tr("Open"), Kind::Normal, Act::Front(app.into()));
    ui.text(super::settings::island_name(i), top, 15.0, 600, c.text);
    a.cut_top(GAP);
    if st.talks_of(app).next().is_none() {
        return ui.empty(a, g::BELL, tr("No new messages"), tr("Whoever writes from now on is listed here"));
    }
    for n in st.talks_of(app).take(ROWS) {
        let mut r = a.cut_top(ROW);
        a.cut_top(GAP);
        ui.card(r);
        let text = last(st, n);
        ui.spot(r, &format!("{}: {text}", n.title), CARD, Act::Talk(n.aumid.clone(), n.talk().into()));
        r = r.inset(INSET, 0.0);
        ui.sender(n, r.cut_left(34.0).center(34.0, 34.0));
        r.cut_left(10.0);
        ui.end_button(&mut r, g::CLOSE, tr("Take off the list"), Act::TalkDrop(n.aumid.clone(), n.talk().into()));
        r.cut_right(4.0);
        let (mut one, mut two) = (rect(r.x, r.y + 9.0, r.w, 20.0), rect(r.x, r.y + 29.0, r.w, 18.0));
        let when = super::home::ago(st, n.at);
        let w = ui.p.measure(&when, 11.5, 400).ceil() + 1.0;
        ui.right(&when, one.cut_right(w), 11.5, 400, c.faint);
        one.cut_right(8.0);
        let new = st.waits_from(n);
        if new > 0 {
            let b = two.cut_right(badge(ui.p.shared(), new));
            count(ui, b, new);
            two.cut_right(8.0);
        }
        ui.text(&n.title, one, SIZE, 600, c.text);
        ui.text(&text, two, 12.0, 400, if new > 0 { c.text } else { c.dim });
    }
}

/// What fits of what was said, the newest last, each with the size of its bubble.
fn said<'a>(st: &'a State, sh: &Shared) -> (Vec<(&'a Said, f32, f32)>, f32) {
    let Some(n) = &st.chat else { return (vec![], 0.0) };
    let room = (W - 2.0 * PAD - 2.0 * INSET) * 0.84 - 2.0 * AIR.0;
    let (mut v, mut h) = (vec![], 0.0);
    for s in st.said.iter().rev().filter(|s| s.aumid == n.aumid && s.talk == n.talk()) {
        let (w, t) = sh.measure(&s.text, SIZE, 400, Some(room));
        let (w, t) = (w.min(room).ceil() + 1.0 + 2.0 * AIR.0, t.min(SAID / 2.0).ceil() + 2.0 * AIR.1);
        let more = t + if v.is_empty() { 0.0 } else { BETWEEN };
        if h + more > SAID {
            break;
        }
        h += more;
        v.push((s, w, t));
    }
    v.reverse();
    (v, h)
}
/// A word on how the last answer went.
fn went(st: &State, v: &[(&Said, f32, f32)]) -> Option<(String, bool)> {
    match v.last()?.0.mine? {
        Sent::Going => Some((tr("Sending…").into(), true)),
        Sent::Passed => Some((tr("Handed to {}").replace("{}", &st.chat.as_ref()?.app), true)),
        Sent::Failed => Some((tr("This was not sent").into(), false)),
    }
}
pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let (v, h) = said(st, sh);
    let note = if went(st, &v).is_some() { NOTE } else { 0.0 };
    let quick = if st.cfg.alerts.phrases.is_empty() { 0.0 } else { BUTTON + GAP };
    (W, 2.0 * PAD + TITLE + GAP + h + note + 2.0 * INSET + GAP + quick + CONTROL)
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(n) = &st.chat else { return };
    let mut r = ui.p.area().inset(PAD, PAD);
    let mut top = r.cut_top(TITLE);
    let back = top.cut_left(BUTTON).center(BUTTON, BUTTON);
    ui.icon_button(back.offset(-6.0, 0.0), g::BACK, tr("Back"), Act::Open(What::Widget(chat_island(&n.aumid))));
    top.cut_left(2.0);
    ui.sender(n, top.cut_left(28.0).center(28.0, 28.0));
    top.cut_left(10.0);
    let w = ui.p.measure(tr("Open"), 12.0, 600) + 28.0;
    ui.button(top.cut_right(w).center(w, BUTTON), None, tr("Open"), Kind::Normal, Act::ChatOpen);
    top.cut_right(GAP);
    ui.text(&n.title, top, 15.0, 600, c.text);
    r.cut_top(GAP);

    let mut low = r.cut_bottom(CONTROL);
    let send = low.cut_right(CONTROL);
    low.cut_right(GAP);
    let text = st.draft(Field::Reply).trim();
    // Too late to send it from here: then it is copied, and Teams opens to paste it.
    let late = !st.answerable(n);
    ui.field(low, Field::Reply, if late { tr("Write here, paste it in Teams") } else { tr("Reply") }, None, SIZE);
    ui.button(send, Some(if late { g::COPY } else { g::UP }), "", if text.is_empty() { Kind::Normal } else { Kind::Primary }, Act::Submit(Field::Reply)).label =
        if late { tr("Copy and open Teams") } else { tr("Send") }.into();
    r.cut_bottom(GAP);
    if late && !st.cfg.alerts.phrases.is_empty() {
        ui.text(tr("Teams takes an answer from here for five seconds only"), r.cut_bottom(BUTTON), 11.5, 400, c.faint);
        r.cut_bottom(GAP);
    } else if !st.cfg.alerts.phrases.is_empty() {
        phrases(ui, r.cut_bottom(BUTTON), Act::ChatSend);
        r.cut_bottom(GAP);
    }

    ui.plate(r, CARD, c.well);
    let mut a = r.inset(INSET, INSET);
    let (v, _) = said(st, ui.p.shared());
    for (i, (s, w, h)) in v.iter().enumerate() {
        if i > 0 {
            a.cut_top(BETWEEN);
        }
        let row = a.cut_top(*h);
        let mine = s.mine.is_some();
        let b = rect(if mine { row.right() - w } else { row.x }, row.y, *w, *h);
        ui.p.fill(b, 15.0, if mine { c.accent } else { c.track });
        ui.para(&s.text, b.inset(AIR.0, AIR.1), SIZE, if mine { c.on_accent } else { c.text });
    }
    if let Some((t, good)) = went(st, &v) {
        let w = ui.p.measure(&t, 11.5, 400).ceil() + 1.0;
        ui.text(&t, rect(a.right() - w, a.y + 3.0, w, NOTE - 3.0), 11.5, 400, if good { c.faint } else { c.bad });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_waits_and_who_does_not() {
        let mut st = State::new(Default::default(), mybar_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let reply = Some(mybar_core::toast::Reply { field: "a".into(), args: "b".into(), open: String::new() });
        let note = |id: u32, who: &str| Note {
            id,
            app: "W".into(),
            aumid: mybar_platform::notify::WHATSAPP.into(),
            title: who.into(),
            body: format!("no {id}"),
            at: id as i64,
            face: None,
            link: None,
            reply: reply.clone(),
        };
        for n in [note(1, "Ola"), note(2, "Jan"), note(3, "Ola")] {
            st.hear(&n);
            // Windows lists everything again with every change.
            st.hear(&n);
            st.notes.push(n);
        }
        assert_eq!((st.said.len(), st.talks.iter().map(|t| t.id).collect::<Vec<_>>()), (3, vec![3, 2]));
        assert_eq!(waiting(&st, Island::Chats).map(|(n, all)| (n.id, all)), Some((3, 3)));
        // Read on the phone: the program takes its notifications back, but the talk stays.
        st.notes.retain(|n| n.title != "Ola");
        assert_eq!(waiting(&st, Island::Chats).map(|(n, all)| (n.id, all)), Some((2, 1)));
        st.say_mine(&note(2, "Jan"), "yes");
        assert_eq!(st.last_said(&note(9, "Jan")).map(|s| s.text.as_str()), Some("yes"));
        st.notes.clear();
        assert!(waiting(&st, Island::Chats).is_none() && st.talks.len() == 2);
        // Without a way to answer it is no talk.
        st.hear(&Note { reply: None, ..note(5, "Eve") });
        assert_eq!(st.talks.len(), 2);
    }
}
