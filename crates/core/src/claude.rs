//! What the sessions of Claude Code tell through its hooks, and where these are written down.
//! Claude Code starts a command of ours at a few moments and hands it a piece of JSON.
use crate::agents::Phase;
use serde_json::{json, Map, Value};

/// Something a session has to say.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub session: String,
    /// `Working` when the user has answered, so nothing is to be told any more.
    pub phase: Phase,
    /// The folder it works in.
    pub project: String,
    /// The question, or how the last answer begins.
    pub text: String,
    /// What the user called it, if anything.
    pub name: String,
    /// The programs it runs in, the nearest first. One of them has the window.
    pub pids: Vec<u32>,
    /// What the Claude app calls it, if it runs there.
    pub host: String,
    /// The file the conversation is written to. Only its age is of interest.
    pub transcript: String,
}

/// A session that is open, from the notes Claude Code keeps of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    /// What the user called it, if anything.
    pub name: String,
    pub project: String,
    pub host: String,
    pub pid: u32,
    /// As in `News`.
    pub pids: Vec<u32>,
    pub phase: Phase,
    pub text: String,
    /// Since when, in seconds since 1970.
    pub since: i64,
}
/// The last folder of a path.
fn folder(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").into()
}
impl Session {
    pub fn read(json: &str) -> Option<Session> {
        let v: Value = serde_json::from_str(json).ok()?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        // Those of scripts and other programs are theirs to look after.
        if s("sessionId").is_empty() || s("entrypoint").starts_with("sdk") {
            return None;
        }
        let phase = match (s("status"), s("waitingFor")) {
            ("busy", _) => Phase::Working,
            ("waiting", "permission prompt" | "sandbox request") => Phase::Approval,
            ("waiting", _) => Phase::Question,
            _ => Phase::Idle,
        };
        let since = ["statusUpdatedAt", "updatedAt", "startedAt"].iter().find_map(|k| v.get(k)?.as_i64()).unwrap_or(0) / 1000;
        let pid = v.get("pid")?.as_u64()? as u32;
        Some(Session { id: s("sessionId").into(), name: s("name").into(), project: folder(s("cwd")), host: s("hostSessionId").into(), pid, pids: vec![pid], phase, text: String::new(), since })
    }
    /// What it said last, `at` that time, knows more than its own notes. `written`: when the conversation last went on.
    pub fn told(&mut self, n: &News, at: i64, written: i64) {
        let news = match self.phase {
            // Nothing is written while it waits: once something is, it has got its answer.
            Phase::Working => n.phase.waits() && at >= self.since && written <= at + 2,
            Phase::Idle => matches!(n.phase, Phase::Done | Phase::Failed),
            _ => n.phase.waits() && at + 15 >= self.since,
        };
        if news {
            self.text = n.text.clone();
            if !self.phase.waits() {
                (self.phase, self.since) = (n.phase, at);
            }
        }
    }
    /// What to show it as.
    pub fn title(&self) -> &str {
        match (self.name.as_str(), self.project.as_str()) {
            ("", "") => "Claude Code",
            ("", p) => p,
            (n, _) => n,
        }
    }
}
/// Whoever waits for the user first, then the latest.
pub fn order(all: &mut [Session]) {
    let rank = |p: Phase| match p {
        Phase::Question | Phase::Approval => 0,
        Phase::Failed => 1,
        Phase::Working => 2,
        Phase::Done | Phase::Idle => 3,
    };
    all.sort_by(|a, b| (rank(a.phase), -a.since, &a.id).cmp(&(rank(b.phase), -b.since, &b.id)));
}
/// The address that brings up this conversation in the Claude app.
pub fn link(host: &str) -> Option<String> {
    let good = host.starts_with("local_") && host.len() <= 70 && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    good.then(|| format!("claude://code/continue?session={host}"))
}

const FLAG: &str = "--claude-hook";
/// The moments, and which kinds of them.
const MOMENTS: [(&str, &str); 5] = [
    ("UserPromptSubmit", ""),
    ("PreToolUse", "AskUserQuestion|ExitPlanMode"),
    ("Notification", "permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input"),
    ("Stop", ""),
    ("StopFailure", ""),
];
/// Work that wakes the session again. A command may as well be a server that never ends.
const GOES_ON: [&str; 6] = ["subagent", "workflow", "teammate", "monitor", "cloud session", "MCP task"];

/// What a hook was told. `None` for everything nobody has to know.
pub fn read(json: &str) -> Option<News> {
    let v: Value = serde_json::from_str(json).ok()?;
    let s = |p: &str| v.pointer(p).and_then(Value::as_str).unwrap_or("");
    let (phase, text) = match s("/hook_event_name") {
        "UserPromptSubmit" => (Phase::Working, ""),
        "PreToolUse" => match s("/tool_name") {
            "AskUserQuestion" => (Phase::Question, s("/tool_input/questions/0/question")),
            "ExitPlanMode" => (Phase::Approval, ""),
            _ => return None,
        },
        "Notification" => match s("/notification_type") {
            "permission_prompt" => (Phase::Approval, ""),
            "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => (Phase::Question, s("/message")),
            _ => return None,
        },
        "Stop" => {
            let busy = |t: &Value| t.get("type").and_then(Value::as_str).is_some_and(|k| GOES_ON.contains(&k));
            if v.get("background_tasks").and_then(Value::as_array).is_some_and(|a| a.iter().any(busy)) {
                return None;
            }
            (Phase::Done, s("/last_assistant_message"))
        }
        "StopFailure" => (Phase::Failed, s("/last_assistant_message")),
        _ => return None,
    };
    let session = s("/session_id").to_string();
    (!session.is_empty()).then(|| News {
        session,
        phase,
        project: folder(s("/cwd")),
        text: line(text),
        name: String::new(),
        pids: vec![],
        host: String::new(),
        transcript: s("/transcript_path").into(),
    })
}
/// The first line that says something, without the marks of Markdown.
fn line(text: &str) -> String {
    let plain = |l: &str| l.trim_start_matches(['#', '>', '-', '*', ' ', '\t']).replace(['`', '*'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    let l = text.lines().map(plain).find(|l| l.chars().any(char::is_alphanumeric)).unwrap_or_default();
    if l.chars().count() > 160 {
        l.chars().take(159).collect::<String>() + "…"
    } else {
        l
    }
}

impl News {
    pub fn to_json(&self) -> String {
        let phase = match self.phase {
            Phase::Question => "question",
            Phase::Approval => "approval",
            Phase::Done => "done",
            Phase::Failed => "failed",
            Phase::Working | Phase::Idle => "working",
        };
        json!({"session": self.session, "phase": phase, "project": self.project, "text": self.text, "name": self.name, "pids": self.pids, "host": self.host, "transcript": self.transcript}).to_string()
    }
    pub fn from_json(json: &str) -> Option<News> {
        let v: Value = serde_json::from_str(json).ok()?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
        let phase = match v.get("phase")?.as_str()? {
            "question" => Phase::Question,
            "approval" => Phase::Approval,
            "done" => Phase::Done,
            "failed" => Phase::Failed,
            _ => Phase::Working,
        };
        let pids = v.get("pids").and_then(Value::as_array).into_iter().flatten().filter_map(|p| p.as_u64().map(|p| p as u32)).collect();
        Some(News { session: s("session")?, phase, project: s("project")?, text: s("text")?, name: s("name")?, pids, host: s("host")?, transcript: s("transcript")? })
    }
}

fn arguments(home: Option<&str>) -> Vec<&str> {
    [FLAG].into_iter().chain(home.into_iter().flat_map(|h| ["--home", h])).collect()
}
fn ours(hook: &Value) -> bool {
    hook.pointer("/args/0").and_then(Value::as_str) == Some(FLAG)
}
/// The settings of Claude Code with our hooks in them, next to all others. `home` is the data folder, if it is not the usual one.
/// `None` when what is there is not what it should be: then it is better left alone.
pub fn hooked(settings: Map<String, Value>, exe: &str, home: Option<&str>) -> Option<Map<String, Value>> {
    let mut m = unhooked(settings);
    let hooks = m.entry("hooks").or_insert_with(|| json!({})).as_object_mut()?;
    for (moment, kinds) in MOMENTS {
        let mut group = json!({"hooks": [{"type": "command", "command": exe, "args": arguments(home), "async": true, "timeout": 10}]});
        if !kinds.is_empty() {
            group["matcher"] = kinds.into();
        }
        hooks.entry(moment).or_insert_with(|| json!([])).as_array_mut()?.push(group);
    }
    Some(m)
}
/// The settings without them, and without anything that was only there for them.
pub fn unhooked(mut m: Map<String, Value>) -> Map<String, Value> {
    let Some(hooks) = m.get_mut("hooks").and_then(Value::as_object_mut) else { return m };
    let mut touched = false;
    hooks.retain(|_, groups| {
        let Some(groups) = groups.as_array_mut() else { return true };
        let mut here = false;
        groups.retain_mut(|g| {
            let Some(list) = g.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
            let before = list.len();
            list.retain(|h| !ours(h));
            here |= list.len() != before;
            list.len() == before || !list.is_empty()
        });
        touched |= here;
        !here || !groups.is_empty()
    });
    if touched && hooks.is_empty() {
        m.shift_remove("hooks");
    }
    m
}
/// The program our hooks start, if all of them are there and speak to the copy with that data folder.
pub fn hook(m: &Map<String, Value>, home: Option<&str>) -> Option<String> {
    let hooks = m.get("hooks")?.as_object()?;
    let find = |moment: &str| {
        let handlers = hooks.get(moment)?.as_array()?.iter().filter_map(|g| g.get("hooks")?.as_array()).flatten();
        let mine = |h: &&Value| ours(h) && h.get("args").is_some_and(|a| *a == json!(arguments(home)));
        handlers.into_iter().find(mine)?.get("command")?.as_str().map(String::from)
    };
    let mut all = MOMENTS.iter().map(|m| find(m.0));
    let first = all.next()??;
    all.all(|c| c.as_ref() == Some(&first)).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn told(v: Value) -> Option<(Phase, String)> {
        let mut v = v;
        v["session_id"] = "s".into();
        v["cwd"] = r"D:\Work\harbour\".into();
        let n = read(&v.to_string())?;
        assert_eq!((n.session.as_str(), n.project.as_str()), ("s", "harbour"));
        assert_eq!(News::from_json(&n.to_json()), Some(n.clone()));
        Some((n.phase, n.text))
    }
    #[test]
    fn moments_worth_a_word() {
        let q = json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [{"question": "Which  colour?"}]}});
        assert_eq!(told(q), Some((Phase::Question, "Which colour?".into())));
        assert_eq!(told(json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"})), None);
        assert_eq!(told(json!({"hook_event_name": "Notification", "notification_type": "permission_prompt", "message": "x"})), Some((Phase::Approval, "".into())));
        assert_eq!(told(json!({"hook_event_name": "Notification", "notification_type": "auth_success"})), None);
        assert_eq!(told(json!({"hook_event_name": "Stop", "last_assistant_message": "\n---\n## **Done**: `a.rs` is fixed\nMore"})), Some((Phase::Done, "Done: a.rs is fixed".into())));
        assert_eq!(told(json!({"hook_event_name": "StopFailure", "last_assistant_message": "API Error"})), Some((Phase::Failed, "API Error".into())));
        assert_eq!(told(json!({"hook_event_name": "UserPromptSubmit", "prompt": "secret"})), Some((Phase::Working, "".into())));
        for broken in ["", "{", "[]", "{}", r#"{"hook_event_name":"Stop"}"#] {
            assert_eq!(read(broken), None, "{broken}");
        }
    }
    #[test]
    fn it_is_not_done_while_helpers_work() {
        let with = |k: &str| told(json!({"hook_event_name": "Stop", "background_tasks": [{"type": k}]}));
        assert!(with("subagent").is_none() && with("monitor").is_none() && with("shell").is_some());
    }
    #[test]
    fn long_answers_are_cut() {
        assert_eq!(line(&"é".repeat(500)).chars().count(), 160);
        assert_eq!(line("***\n \n"), "");
    }
    #[test]
    fn hooks_of_others_stay_as_they_are() {
        let theirs = json!({"model": "x", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "bell"}]}], "SessionStart": []}, "z": 1});
        for before in [json!({}), json!({"model": "x"}), theirs] {
            let before = before.as_object().unwrap().clone();
            assert_eq!(hook(&before, None), None);
            let with = hooked(before.clone(), "C:/a.exe", None).unwrap();
            assert_eq!(hook(&with, None).as_deref(), Some("C:/a.exe"));
            assert_eq!(hook(&with, Some("D:/home")), None, "another copy");
            // Again, for another copy: it takes the place of the first.
            let again = hooked(with, "C:/b c.exe", Some("D:/home")).unwrap();
            assert_eq!(hook(&again, Some("D:/home")).as_deref(), Some("C:/b c.exe"));
            assert_eq!(again["hooks"]["StopFailure"].as_array().unwrap().len(), 1);
            assert_eq!(unhooked(again), before);
        }
        let odd = json!({"hooks": "?"}).as_object().unwrap().clone();
        assert_eq!(hooked(odd.clone(), "a", None), None);
        assert_eq!(unhooked(odd.clone()), odd);
    }
    #[test]
    fn open_sessions() {
        let s = |more: &str| Session::read(&format!(r#"{{"pid":7,"sessionId":"a","cwd":"D:\\\\Work\\\\harbour","statusUpdatedAt":90000{more}}}"#));
        let a = s(r#","name":"Pier","status":"busy","hostSessionId":"local_1""#).unwrap();
        assert_eq!((a.title(), a.phase, a.since, a.pid, a.host.as_str()), ("Pier", Phase::Working, 90, 7, "local_1"));
        assert_eq!(s("").unwrap().title(), "harbour");
        let waits = |f: &str| s(&format!(r#","status":"waiting","waitingFor":"{f}""#)).unwrap().phase;
        assert_eq!((waits("permission prompt"), waits("input needed"), waits("new")), (Phase::Approval, Phase::Question, Phase::Question));
        assert!(s(r#","entrypoint":"sdk-cli""#).is_none() && Session::read("{").is_none() && Session::read("{}").is_none());
    }
    #[test]
    fn what_it_said_counts_until_it_goes_on() {
        let news = |p| News { session: "a".into(), phase: p, project: "".into(), text: "why".into(), name: "".into(), pids: vec![], host: "".into(), transcript: "".into() };
        let after = |was, p, at, written| {
            let mut s = Session { id: "a".into(), name: "".into(), project: "".into(), host: "".into(), pid: 1, pids: vec![], phase: was, text: "".into(), since: 100 };
            s.told(&news(p), at, written);
            (s.phase, s.text)
        };
        let (why, no) = ("why".to_string(), String::new());
        assert_eq!(after(Phase::Working, Phase::Approval, 120, 119), (Phase::Approval, why.clone()));
        assert_eq!(after(Phase::Working, Phase::Approval, 120, 130), (Phase::Working, no.clone()), "allowed since");
        assert_eq!(after(Phase::Working, Phase::Approval, 90, 80), (Phase::Working, no.clone()), "from before");
        assert_eq!(after(Phase::Working, Phase::Done, 120, 120), (Phase::Working, no.clone()));
        assert_eq!(after(Phase::Idle, Phase::Done, 99, 99), (Phase::Done, why.clone()));
        assert_eq!(after(Phase::Idle, Phase::Question, 99, 99), (Phase::Idle, no));
        assert_eq!(after(Phase::Approval, Phase::Question, 98, 98), (Phase::Approval, why));
    }
    #[test]
    fn who_waits_comes_first() {
        let s = |id: &str, phase, since| Session { id: id.into(), name: "".into(), project: "".into(), host: "".into(), pid: 1, pids: vec![], phase, text: "".into(), since };
        let mut all = [s("a", Phase::Idle, 9), s("b", Phase::Working, 1), s("c", Phase::Working, 2), s("d", Phase::Question, 0)];
        order(&mut all);
        assert_eq!(all.map(|s| s.id).concat(), "dcba");
    }
    #[test]
    fn only_real_names_make_a_link() {
        assert_eq!(link("local_4a-b").as_deref(), Some("claude://code/continue?session=local_4a-b"));
        assert!(link("").is_none() && link("local_a&x=1").is_none() && link("cloud").is_none());
    }
}
