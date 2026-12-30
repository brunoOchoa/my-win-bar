//! What a notification of Teams says. Teams shows them in a window of its own, so all there is of it is what it tells a
//! screen reader. None of this is documented: whatever is not understood counts as something that is not ours to touch.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Image,
    Button,
    Edit,
    Other,
}
/// One thing in the window, in the order in which they are read.
#[derive(Clone, Debug)]
pub struct Piece {
    pub depth: u16,
    pub kind: Kind,
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The conversation. Unlike a name, there is only one of it.
    pub talk: String,
    pub who: String,
    pub text: String,
    /// Every notification has another one, even if it says the same.
    pub mark: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Toast {
    /// Its page is not there yet.
    Empty,
    /// A call, a meeting, a trial, or something new.
    Other,
    Message(Message),
}

const TITLE: &str = "cn-normal-notification-toast-title-";
const WORDS: &str = "cn-normal-notification-main-text-";

/// The words below one of them.
fn words(v: &[Piece], at: usize) -> String {
    let inside = v[at + 1..].iter().take_while(|p| p.depth > v[at].depth);
    let said: Vec<_> = inside.filter(|p| matches!(p.kind, Kind::Text | Kind::Image)).map(|p| p.name.trim()).filter(|t| !t.is_empty()).collect();
    said.join(" ")
}
pub fn read(v: &[Piece]) -> Toast {
    let mut talks = v.iter().enumerate().filter_map(|(i, p)| Some((i, p.id.strip_prefix(WORDS)?)));
    match (talks.next(), talks.next()) {
        (Some((i, talk)), None) if talk.starts_with("19:") && talk.contains('@') => {
            let who = v.iter().position(|p| p.id.strip_prefix(TITLE) == Some(talk)).map(|i| words(v, i)).unwrap_or_default();
            let mark = v.iter().find(|p| p.id.starts_with("card-title-")).map_or(String::new(), |p| p.id.clone());
            let text = words(v, i);
            if who.is_empty() || text.is_empty() {
                return Toast::Empty;
            }
            Toast::Message(Message { talk: talk.into(), who, text, mark })
        }
        (None, _) if !v.iter().any(|p| p.kind == Kind::Button) => Toast::Empty,
        _ => Toast::Other,
    }
}
/// The field for an answer and the button that sends it. Only if there is no doubt which they are.
pub fn answer(v: &[Piece]) -> Option<(usize, usize)> {
    let mut fields = v.iter().enumerate().filter(|p| p.1.kind == Kind::Edit).map(|p| p.0);
    let (field, None) = (fields.next()?, fields.next()) else { return None };
    let mut buttons = v[field..].iter().enumerate().filter(|p| p.1.kind == Kind::Button).map(|p| field + p.0);
    let (button, None) = (buttons.next()?, buttons.next()) else { return None };
    Some((field, button))
}
/// Where its conversation is.
pub fn link(talk: &str) -> String {
    format!("msteams:/l/chat/{}/0", crate::search::encode(talk))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TALK: &str = "19:1a_2b@unq.gbl.spaces";
    fn p(depth: u16, kind: Kind, id: &str, name: &str) -> Piece {
        Piece { depth, kind, id: id.into(), name: name.into() }
    }
    fn toast(talk: &str, text: &str, field: bool) -> Vec<Piece> {
        let mut v = vec![
            p(0, Kind::Other, "RootWebArea", "Microsoft Teams"),
            p(1, Kind::Text, "card-title-fui-r1a", &format!("{text} Ola")),
            p(1, Kind::Button, "menur1b", "More options"),
            p(1, Kind::Button, "", "Dismiss notification"),
            p(1, Kind::Other, &format!("{TITLE}{talk}"), ""),
            p(2, Kind::Text, "", "Ola"),
            p(1, Kind::Other, &format!("{WORDS}{talk}"), ""),
            p(2, Kind::Text, "", text),
            p(2, Kind::Image, "", "🙂"),
        ];
        if field {
            v.extend([p(1, Kind::Edit, "", "Send a quick reply"), p(1, Kind::Button, "", "Reply")]);
        }
        v.push(p(0, Kind::Other, "", ""));
        v
    }

    #[test]
    fn a_message_and_whom_it_is_from() {
        let Toast::Message(m) = read(&toast(TALK, "At nine?", true)) else { panic!() };
        assert_eq!((m.talk.as_str(), m.who.as_str(), m.text.as_str(), m.mark.as_str()), (TALK, "Ola", "At nine? 🙂", "card-title-fui-r1a"));
        assert_eq!(answer(&toast(TALK, "At nine?", true)), Some((9, 10)));
        // The small ones have no field.
        assert!(matches!(read(&toast(TALK, "At nine?", false)), Toast::Message(_)));
        assert_eq!(answer(&toast(TALK, "At nine?", false)), None);
    }
    #[test]
    fn what_is_no_message_is_left_alone() {
        assert_eq!(read(&toast("testNotification", "This is it", false)), Toast::Other);
        assert_eq!(read(&[p(0, Kind::Text, "", "Ola is calling"), p(0, Kind::Button, "", "Accept")]), Toast::Other);
        assert_eq!(read(&[]), Toast::Empty);
        assert_eq!(read(&[p(0, Kind::Other, "RootWebArea", "")]), Toast::Empty);
        // Two at once: which of them would be answered?
        let mut two = toast(TALK, "a", true);
        two.extend(toast("19:3c_4d@unq.gbl.spaces", "b", true));
        assert_eq!((read(&two), answer(&two)), (Toast::Other, None));
    }
    #[test]
    fn the_way_to_a_conversation() {
        assert_eq!(link(TALK), "msteams:/l/chat/19%3A1a_2b%40unq.gbl.spaces/0");
    }
}
