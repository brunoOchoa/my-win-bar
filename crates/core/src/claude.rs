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
    /// What it wants to do, when it can be allowed from here.
    pub ask: Option<Ask>,
    /// The model it uses, and how many tokens that can keep in mind. Not every moment tells.
    pub model: String,
    pub window: u64,
}
/// A tool that waits to be allowed. The hook that told of it waits for the answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub key: String,
    pub tool: String,
    /// All of it, so that nobody allows what cannot be seen.
    pub what: String,
    /// For how many seconds it waits for an answer from us.
    pub most: u64,
}
impl Ask {
    /// How many lines to make room for, where about 42 letters fit in one.
    pub fn lines(&self) -> usize {
        self.what.lines().map(|l| l.chars().count().div_ceil(42).max(1)).sum::<usize>().clamp(1, 4)
    }
}
/// What a tool is about to do, in its own words.
fn deed(input: &Value) -> String {
    let s = |k: &str| input.get(k).and_then(Value::as_str);
    let count = |k: &str| s(k).map_or(0, |t| t.lines().count());
    let text = match (s("command"), s("file_path"), s("url")) {
        (Some(c), ..) => c.to_string(),
        (_, Some(f), _) if s("new_string").is_some() => format!("{f}\n+{} −{}", count("new_string"), count("old_string")),
        (_, Some(f), _) if s("content").is_some() => format!("{f}\n+{}", count("content")),
        (None, None, Some(u)) if input.as_object().is_some_and(|o| o.len() == 1) => u.to_string(),
        _ => input.to_string(),
    };
    // Letters that cannot be seen, or that turn others around, are made visible.
    let hidden = |c: char| c.is_control() && c != '\n' || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    text.trim_end()
        .chars()
        .filter(|c| *c != '\r')
        .map(|c| {
            if c == '\t' {
                ' '
            } else if hidden(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}
/// The answer in the words of Claude Code.
pub fn answer(allow: bool) -> String {
    let decision = if allow { json!({"behavior": "allow"}) } else { json!({"behavior": "deny", "message": "The user said no."}) };
    json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}}).to_string()
}
/// How many tokens a conversation can have before Claude Code sums it up; that is what it counts its per cents from.
/// `window` is all the model could take, and `n` what there is by now.
pub fn room(model: &str, window: u64, n: u64, settings: &Value) -> u64 {
    if settings.get("autoCompactEnabled").and_then(Value::as_bool) == Some(false) {
        return window;
    }
    let size = |v: &Value| match v {
        Value::String(s) => {
            let s = s.trim().to_ascii_lowercase();
            let (digits, by) = s.strip_suffix('k').map(|d| (d, 1e3)).or_else(|| s.strip_suffix('m').map(|d| (d, 1e6))).unwrap_or((&s, 1.0));
            digits.parse::<f64>().ok().map(|d| (d * by) as u64)
        }
        v => v.as_u64(),
    };
    let told = [settings.pointer("/env/CLAUDE_CODE_AUTO_COMPACT_WINDOW"), settings.get("modelSettings").and_then(|m| m.get(model)?.get("autoCompactWindow")), settings.get("autoCompactWindow")];
    let told = told.into_iter().flatten().find_map(size).map(|s| s.max(100_000));
    // Left alone, those with a million do it at 400k, unless they are from before Opus 4.7.
    let old = ["-4-0", "-4-1", "-4-2", "-4-5", "-4-6", "-3-"].iter().any(|v| model.contains(v));
    let auto = if window >= 1_000_000 && !old { 400_000 } else { window };
    let most = told.unwrap_or(auto).min(window);
    // Some conversations are given more: one that has got that far is one of them.
    if n > most {
        window
    } else {
        most
    }
}
/// Whether the end of a conversation shows that what was asked `at` that time has been answered: it has begun, or has come to
/// an end without. The hook that asked does not learn of it.
pub fn settled(tail: &str, ask: &Ask, at: i64) -> bool {
    let lines = || tail.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    let is = |v: &Value| v.get("name").and_then(Value::as_str) == Some(&ask.tool) && v.get("input").is_some_and(|i| deed(i) == ask.what);
    let parts = |v: &Value| v.pointer("/message/content").and_then(Value::as_array).cloned().unwrap_or_default();
    let ids: Vec<Value> = lines().flat_map(|v| parts(&v)).filter(is).filter_map(|b| b.get("id").cloned()).collect();
    lines()
        .filter(|v| v.get("timestamp").and_then(crate::usage::moment).is_some_and(|t| t >= at - 1))
        .any(|v| v.get("type").and_then(Value::as_str) == Some("call-started") && is(&v) || parts(&v).iter().any(|b| b.get("tool_use_id").is_some_and(|i| ids.contains(i))))
}
/// The model's name the way conversations have it.
pub fn model(name: &str) -> &str {
    name.split('[').next().unwrap_or(name)
}
/// The model and the tokens of the last answer, from the end of a conversation.
pub fn context(tail: &str) -> Option<(String, u64)> {
    tail.lines().rev().filter(|l| l.contains("\"usage\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let (usage, name) = (v.pointer("/message/usage")?, v.pointer("/message/model")?.as_str()?);
        if v.get("type")?.as_str()? != "assistant" || v.get("isSidechain").and_then(Value::as_bool) == Some(true) || name.starts_with('<') {
            return None;
        }
        let n = |k: &str| usage.get(k).and_then(Value::as_u64).unwrap_or(0);
        Some((model(name).to_string(), n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens")))
    })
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
    pub ask: Option<Ask>,
    /// The tokens it has in mind and how many there can be; 0 if nobody has said.
    pub context: Option<(u64, u64)>,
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
        Some(Session {
            id: s("sessionId").into(),
            name: s("name").into(),
            project: folder(s("cwd")),
            host: s("hostSessionId").into(),
            pid,
            pids: vec![pid],
            phase,
            text: String::new(),
            since,
            ask: None,
            context: None,
        })
    }
    /// What it said last, `at` that time, knows more than its own notes. `written`: when the conversation last went on.
    pub fn told(&mut self, n: &News, at: i64, written: i64) {
        let news = match self.phase {
            // Nothing is written while it waits: once something is, it has got its answer.
            // But while it wants to be allowed something, others of its tools may go on; that has an end of its own.
            Phase::Working => n.ask.is_some() || n.phase.waits() && at >= self.since && written <= at + 2,
            Phase::Idle => matches!(n.phase, Phase::Done | Phase::Failed),
            _ => n.phase.waits() && at + 15 >= self.since,
        };
        if news {
            self.text = n.text.clone();
            self.ask = n.ask.clone();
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
/// The one moment it waits for us, while its own question is on the screen as well.
const ASKS: &str = "PermissionRequest";
/// For how long, in seconds.
const PATIENCE: u64 = 600;
/// The Claude app asks as well meanwhile. Whether a terminal does is not certain, so that is not kept waiting for long.
/// Nor is a helper of a session: when it is answered elsewhere, the conversation does not say so.
pub const SHORT: u64 = 45;
/// The moments, and which kinds of them.
const MOMENTS: [(&str, &str); 6] = [
    (ASKS, ""),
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
    let mut ask = None;
    let (phase, text) = match s("/hook_event_name") {
        ASKS => match s("/tool_name") {
            // These want more than a yes, and tell about themselves.
            "" | "AskUserQuestion" | "ExitPlanMode" => return None,
            tool => {
                let what = v.get("tool_input").map_or(String::new(), deed);
                ask = Some(Ask { key: String::new(), tool: tool.into(), what, most: if s("/agent_id").is_empty() { PATIENCE - 10 } else { SHORT } });
                (Phase::Approval, ask.as_ref().map_or("", |a| a.what.as_str()))
            }
        },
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
        ask: ask.clone(),
        model: model(s("/model")).into(),
        window: v.pointer("/context_window/context_window_size").and_then(Value::as_u64).unwrap_or(0),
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
        json!({"session": self.session, "phase": phase, "project": self.project, "text": self.text, "name": self.name, "pids": self.pids, "host": self.host, "transcript": self.transcript, "model": self.model, "window": self.window,
            "ask": self.ask.as_ref().map(|a| json!({"key": a.key, "tool": a.tool, "what": a.what, "most": a.most}))}).to_string()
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
        let ask = v.get("ask").and_then(|a| {
            let s = |k: &str| a.get(k)?.as_str().map(String::from);
            Some(Ask { key: s("key")?, tool: s("tool")?, what: s("what")?, most: a.get("most")?.as_u64()? })
        });
        let window = v.get("window").and_then(Value::as_u64).unwrap_or(0);
        Some(News { ask, window, model: s("model")?, session: s("session")?, phase, project: s("project")?, text: s("text")?, name: s("name")?, pids, host: s("host")?, transcript: s("transcript")? })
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
        let mut hook = json!({"type": "command", "command": exe, "args": arguments(home), "timeout": 10});
        if moment == ASKS {
            hook["timeout"] = PATIENCE.into();
        } else {
            hook["async"] = true.into();
        }
        let mut group = json!({"hooks": [hook]});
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
/// Whether hooks of ours lead to the copy with that data folder, even if some are missing by now.
pub fn known(m: &Map<String, Value>, home: Option<&str>) -> bool {
    let groups = m.get("hooks").and_then(Value::as_object).into_iter().flat_map(|h| h.values()).filter_map(Value::as_array).flatten();
    let mut all = groups.filter_map(|g| g.get("hooks")?.as_array()).flatten();
    all.any(|h| ours(h) && h.get("args").is_some_and(|a| *a == json!(arguments(home))))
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
    fn a_tool_that_asks_shows_all_it_does() {
        let ask = |tool: &str, input: Value| {
            read(
                &json!({"session_id": "s", "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input, "model": "m[1m]", "context_window": {"context_window_size": 9}}).to_string(),
            )
        };
        let n = ask("Bash", json!({"command": "npm test\n\u{202e}rm x", "description": "Tests"})).unwrap();
        assert_eq!((n.phase, n.model.as_str(), n.window), (Phase::Approval, "m", 9));
        assert_eq!(News::from_json(&n.to_json()), Some(n.clone()));
        assert_eq!(n.ask.unwrap().what, "npm test\n\u{fffd}rm x");
        let what = |tool, input| ask(tool, input).unwrap().ask.unwrap().what;
        assert_eq!(what("Edit", json!({"file_path": "a.rs", "old_string": "1", "new_string": "1\n2"})), "a.rs\n+2 −1");
        assert_eq!(what("Write", json!({"file_path": "a.rs", "content": "1\n2"})), "a.rs\n+2");
        assert_eq!(what("WebFetch", json!({"url": "https://a", "prompt": "b"})), r#"{"url":"https://a","prompt":"b"}"#);
        assert!(ask("AskUserQuestion", json!({})).is_none());
        let lines = |what: String| Ask { key: "".into(), tool: "".into(), what, most: 1 }.lines();
        assert_eq!((lines("".into()), lines("a\nb".into()), lines("a".repeat(43)), lines("a".repeat(999))), (1, 2, 2, 4));
    }
    #[test]
    fn context_counts_up_to_where_it_is_summed_up() {
        let room = |m, w, n, s: Value| room(m, w, n, &s);
        assert_eq!(room("claude-opus-5-6", 1_000_000, 189_000, json!({})), 400_000);
        assert_eq!(room("claude-opus-5-6", 1_000_000, 450_000, json!({})), 1_000_000);
        assert_eq!((room("claude-opus-4-6", 1_000_000, 1, json!({})), room("x", 200_000, 1, json!({}))), (1_000_000, 200_000));
        let own = json!({"modelSettings": {"a": {"autoCompactWindow": 700_000}}, "autoCompactWindow": 300_000});
        assert_eq!((room("a", 1_000_000, 1, own.clone()), room("b", 1_000_000, 1, own.clone()), room("b", 200_000, 1, own)), (700_000, 300_000, 200_000));
        assert_eq!(room("a", 1_000_000, 1, json!({"env": {"CLAUDE_CODE_AUTO_COMPACT_WINDOW": "500k"}})), 500_000);
        assert_eq!(room("a", 1_000_000, 1, json!({"autoCompactEnabled": false})), 1_000_000);
    }
    #[test]
    fn an_answer_given_elsewhere_shows() {
        let input = json!({"command": "ls"});
        let ask = Ask { key: "".into(), tool: "Bash".into(), what: "ls".into(), most: 1 };
        let begun = |t: &str, name: &str| json!({"type": "call-started", "timestamp": t, "name": name, "input": input}).to_string();
        let used = json!({"type": "assistant", "timestamp": "1970-01-01T00:01:39Z", "message": {"content": [{"type": "tool_use", "id": "x", "name": "Bash", "input": input}]}}).to_string();
        let result = |id: &str| json!({"type": "user", "timestamp": "1970-01-01T00:02:00.500Z", "message": {"content": [{"type": "tool_result", "tool_use_id": id}]}}).to_string();
        let over = |l: &[String]| settled(&l.join("\n"), &ask, 100);
        assert!(!over(&[begun("1970-01-01T00:01:00Z", "Bash"), used.clone()]) && !over(&[begun("1970-01-01T00:02:00Z", "Read"), result("y")]));
        assert!(over(&[begun("1970-01-01T00:02:00Z", "Bash")]) && over(&[used, result("x")]));
    }
    #[test]
    fn the_last_answer_tells_the_context() {
        let line = |side: bool, model: &str, n: u64| {
            json!({"type": "assistant", "isSidechain": side, "message": {"model": model, "usage": {"input_tokens": 1, "cache_read_input_tokens": n, "output_tokens": 50}}}).to_string()
        };
        let all = ["{\"usage\" cut".to_string(), line(false, "m", 5), line(false, "m[1m]", 10), line(true, "m", 20), line(false, "<synthetic>", 0), "{\"type\":\"user\"}".into()].join("\n");
        assert_eq!(context(&all), Some(("m".into(), 11)));
        assert_eq!(context(""), None);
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
            assert!(known(&with, None) && !known(&with, Some("D:/home")) && !known(&before, None));
            assert!(with["hooks"][ASKS][0]["hooks"][0].get("async").is_none(), "it has to wait for the answer");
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
        let news = |p| News {
            session: "a".into(),
            phase: p,
            project: "".into(),
            text: "why".into(),
            name: "".into(),
            pids: vec![],
            host: "".into(),
            transcript: "".into(),
            ask: None,
            model: "".into(),
            window: 0,
        };
        let after = |was, p, at, written| {
            let mut s = Session { id: "a".into(), name: "".into(), project: "".into(), host: "".into(), pid: 1, pids: vec![], phase: was, text: "".into(), since: 100, ask: None, context: None };
            s.told(&news(p), at, written);
            (s.phase, s.text)
        };
        let ask = Some(Ask { key: "k".into(), tool: "Bash".into(), what: "ls".into(), most: 1 });
        let mut s =
            Session { id: "a".into(), name: "".into(), project: "".into(), host: "".into(), pid: 1, pids: vec![], phase: Phase::Working, text: "".into(), since: 100, ask: None, context: None };
        s.told(&News { ask: ask.clone(), ..news(Phase::Approval) }, 120, 130);
        assert_eq!((s.phase, s.ask), (Phase::Approval, ask), "other tools may go on meanwhile");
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
        let s = |id: &str, phase, since| Session { id: id.into(), name: "".into(), project: "".into(), host: "".into(), pid: 1, pids: vec![], phase, text: "".into(), since, ask: None, context: None };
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
