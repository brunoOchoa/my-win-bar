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
    /// More of it, in several lines, for where there is room.
    pub full: String,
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
    /// What it wants to know now that it is done. The Claude app shows that in a box of its own, and only there it can be answered.
    pub next: Option<Question>,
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
    /// When it wants an answer rather than a yes.
    pub questions: Vec<Question>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub text: String,
    /// What can be chosen, and what that means.
    pub options: Vec<(String, String)>,
    /// More than one may be chosen.
    pub many: bool,
}
/// The questions of a tool, unless one of them is not as it should be: then none can be answered from here.
fn questions(input: &Value) -> Option<Vec<Question>> {
    let read = |q: &Value| {
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        let options: Vec<_> = q.get("options")?.as_array()?.iter().map(|o| (s(o, "label"), s(o, "description"))).collect();
        let good = !s(q, "question").is_empty() && !options.is_empty() && options.iter().all(|o| !o.0.is_empty());
        good.then(|| Question { text: s(q, "question"), options, many: q.get("multiSelect").and_then(Value::as_bool) == Some(true) })
    };
    input.get("questions")?.as_array().filter(|q| !q.is_empty())?.iter().map(read).collect()
}
/// What has been chosen so far. One question is shown after the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Picks {
    pub key: String,
    pub at: usize,
    pub chosen: Vec<Vec<usize>>,
}
impl Picks {
    pub fn new(a: &Ask) -> Picks {
        Picks { key: a.key.clone(), at: 0, chosen: vec![vec![]; a.questions.len()] }
    }
    /// Whether that was the last thing to know.
    pub fn choose(&mut self, a: &Ask, option: usize) -> bool {
        let (Some(q), Some(mine)) = (a.questions.get(self.at), self.chosen.get_mut(self.at)) else { return false };
        if option >= q.options.len() {
            return false;
        }
        if !q.many {
            *mine = vec![option];
            return self.go_on();
        }
        match mine.iter().position(|o| *o == option) {
            Some(i) => drop(mine.remove(i)),
            None => mine.push(option),
        }
        mine.sort();
        false
    }
    /// On to the next question, if this one has an answer. `true`: there is none left.
    pub fn go_on(&mut self) -> bool {
        if self.chosen.get(self.at).is_none_or(|c| c.is_empty()) {
            return false;
        }
        if self.at + 1 == self.chosen.len() {
            return self.chosen.iter().all(|c| !c.is_empty());
        }
        self.at += 1;
        false
    }
    pub fn back(&mut self) {
        self.at = self.at.saturating_sub(1);
    }
    /// Question and answer, the way Claude Code wants them.
    pub fn answers(&self, a: &Ask) -> Value {
        let said = |(q, c): (&Question, &Vec<usize>)| {
            let labels: Vec<_> = c.iter().filter_map(|i| q.options.get(*i)).map(|o| o.0.as_str()).collect();
            (q.text.clone(), Value::from(labels.join(", ")))
        };
        Value::Object(a.questions.iter().zip(&self.chosen).map(said).collect())
    }
}
/// The answers in the words of Claude Code. `told` is what the hook was given.
pub fn answered(told: &str, answers: &Value) -> Option<String> {
    let mut v: Value = serde_json::from_str(told).ok()?;
    let mut input = v.get_mut("tool_input")?.take();
    input.as_object_mut()?.insert("answers".into(), answers.as_object()?.clone().into());
    Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow", "updatedInput": input}}}).to_string())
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
    // Questions may be written down with less around them than the hook was told.
    let same = |i: &Value| if ask.questions.is_empty() { deed(i) == ask.what } else { questions(i).is_some_and(|q| q == ask.questions) };
    let is = |v: &Value| v.get("name").and_then(Value::as_str) == Some(&ask.tool) && v.get("input").is_some_and(same);
    let parts = |v: &Value| v.pointer("/message/content").and_then(Value::as_array).cloned().unwrap_or_default();
    let ids: Vec<Value> = lines().flat_map(|v| parts(&v)).filter(is).filter_map(|b| b.get("id").cloned()).collect();
    lines()
        .filter(|v| v.get("timestamp").and_then(crate::usage::moment).is_some_and(|t| t >= at - 1))
        .any(|v| v.get("type").and_then(Value::as_str) == Some("call-started") && is(&v) || parts(&v).iter().any(|b| b.get("tool_use_id").is_some_and(|i| ids.contains(i))))
}
/// The question a session has left at the end of its turn, from the end of the conversation: it calls a tool that shows it.
pub fn left(tail: &str) -> Option<Question> {
    const TOOL: &str = "mcp__ccd_turn__wrap_up";
    for l in tail.lines().rev().filter(|l| l.contains(TOOL) || l.contains("\"user\"")) {
        let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
        let is = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
        if is("isSidechain") || is("isMeta") {
            continue;
        }
        let parts = || v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten();
        let of = |b: &Value, k: &str| b.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        match v.get("type").and_then(Value::as_str) {
            // Before that is another turn.
            Some("user") if !parts().any(|b| of(b, "type") == "tool_result") => return None,
            Some("assistant") => {
                let Some(input) = parts().find(|b| of(b, "name") == TOOL).and_then(|b| b.get("input")) else { continue };
                let text = of(input, "ask");
                let all = |k: &str| input.get(k).and_then(Value::as_array).into_iter().flatten();
                // What the app itself can do has a name of its own there: `create_pr`.
                let label = |a: &Value| {
                    let w = Some(of(a, "label")).filter(|l| !l.is_empty()).unwrap_or_else(|| of(a, "action").replace('_', " "));
                    let mut c = w.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                };
                let answers = all("actions").map(|a| (label(a), of(a, "line")));
                let options = answers.chain(all("steps").map(|s| (of(s, "text"), String::new()))).filter(|o| !o.0.is_empty()).take(5).collect();
                return (!text.is_empty()).then_some(Question { text, options, many: false });
            }
            _ => {}
        }
    }
    None
}
/// The model's name the way conversations have it.
pub fn model(name: &str) -> &str {
    name.split('[').next().unwrap_or(name)
}
/// What people call a model: "Opus 5.6" for `claude-opus-5-6`.
pub fn model_name(id: &str) -> String {
    let (mut words, mut version) = (vec![], vec![]);
    for part in model(id).trim_start_matches("claude-").split('-').filter(|p| !p.is_empty()) {
        if part.chars().all(|c| c.is_ascii_digit()) {
            // The longer ones are dates.
            if part.len() <= 2 {
                version.push(part);
            }
        } else {
            let mut c = part.chars();
            words.push(c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default());
        }
    }
    words.push(version.join("."));
    words.join(" ").trim().to_string()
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
    /// As in `News`.
    pub next: Option<Question>,
    /// The tokens it has in mind and how many there can be; 0 if nobody has said.
    pub context: Option<(u64, u64)>,
    /// The model of its last answer.
    pub model: String,
    /// It has done nothing since it was opened.
    pub visited: bool,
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
        let when = |k: &str| v.get(k).and_then(Value::as_i64);
        // Its state is written down for the first time in the moment after the start.
        let visited = when("startedAt").zip(when("statusUpdatedAt")).is_some_and(|(a, b)| b - a < 3000);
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
            next: None,
            context: None,
            model: String::new(),
            visited,
        })
    }
    /// What it said last, `at` that time, knows more than its own notes. `written`: when the conversation last went on.
    pub fn told(&mut self, n: &News, at: i64, written: i64) {
        let news = match self.phase {
            // Nothing is written while it waits: once something is, it has got its answer.
            // But while it wants to be allowed something, others of its tools may go on; that has an end of its own.
            Phase::Working => n.ask.is_some() || n.phase.waits() && at >= self.since && written <= at + 2,
            Phase::Idle => matches!(n.phase, Phase::Done | Phase::Failed) || n.next.is_some(),
            _ => n.phase.waits() && at + 15 >= self.since,
        };
        if news {
            self.text = n.text.clone();
            self.ask = n.ask.clone();
            self.next = n.next.clone();
            if !self.phase.waits() {
                (self.phase, self.since) = (n.phase, at);
            }
        }
    }
    /// Whether to show it. The Claude app keeps a program running for every conversation somebody has looked at, so there one that rests
    /// is not one that is open. `gone`: when the user took it off the list, until it does something new.
    pub fn counts(&self, now: i64, gone: Option<i64>) -> bool {
        /// How long an answer is news.
        const NEWS: i64 = 3600;
        // What it wants to know at the end can wait, and the user may never answer it.
        if self.phase.waits() && self.next.is_none() {
            return true;
        }
        let rests = self.phase != Phase::Working;
        gone.is_none_or(|t| self.since > t) && (self.host.is_empty() || !rests || now - self.since < NEWS && !(self.phase == Phase::Idle && self.visited))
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
            "" | "ExitPlanMode" => return None,
            tool @ "AskUserQuestion" => {
                let input = v.get("tool_input")?;
                let most = if s("/agent_id").is_empty() { PATIENCE - 10 } else { SHORT };
                ask = Some(Ask { key: String::new(), tool: tool.into(), what: String::new(), most, questions: questions(input)? });
                (Phase::Question, s("/tool_input/questions/0/question"))
            }
            tool => {
                let what = v.get("tool_input").map_or(String::new(), deed);
                ask = Some(Ask { key: String::new(), tool: tool.into(), what, most: if s("/agent_id").is_empty() { PATIENCE - 10 } else { SHORT }, questions: vec![] });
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
    let options = || {
        let all = v.pointer("/tool_input/questions/0/options").and_then(Value::as_array).into_iter().flatten();
        all.filter_map(|o| o.get("label")?.as_str()).map(|l| format!("\n• {l}")).collect::<String>()
    };
    let full = if s("/tool_name") == "AskUserQuestion" { several(text) + &options() } else { several(text) };
    let session = s("/session_id").to_string();
    (!session.is_empty()).then(|| News {
        session,
        phase,
        project: folder(s("/cwd")),
        text: line(text),
        full,
        name: String::new(),
        pids: vec![],
        host: String::new(),
        transcript: s("/transcript_path").into(),
        ask: ask.clone(),
        next: None,
        model: model(s("/model")).into(),
        window: v.pointer("/context_window/context_window_size").and_then(Value::as_u64).unwrap_or(0),
    })
}
/// The beginning of a text, line by line, without the marks of Markdown.
fn several(text: &str) -> String {
    let clean = |l: &str| {
        let t = l.trim();
        let point = t.starts_with("- ") || t.starts_with("* ");
        let t = t.trim_start_matches(['#', '>', '-', '*', ' ']).replace(['`', '*'], "");
        format!("{}{}", if point { "• " } else { "" }, t.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    // Lines that only draw something, like rules and the frames of tables, say nothing.
    let all = text.lines().map(clean).filter(|l| l.chars().any(char::is_alphanumeric)).take(12).collect::<Vec<_>>().join("\n");
    if all.chars().count() > 600 {
        all.chars().take(599).collect::<String>() + "…"
    } else {
        all
    }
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
    /// It is done, but has left a question.
    pub fn leave(&mut self, q: Question) {
        let options = q.options.iter().map(|(l, d)| if d.is_empty() { format!("\n• {l}") } else { format!("\n• {l}: {d}") }).collect::<String>();
        (self.phase, self.text, self.full) = (Phase::Question, line(&q.text), q.text.clone() + &options);
        self.next = Some(q);
    }
    pub fn to_json(&self) -> String {
        let phase = match self.phase {
            Phase::Question => "question",
            Phase::Approval => "approval",
            Phase::Done => "done",
            Phase::Failed => "failed",
            Phase::Working | Phase::Idle => "working",
        };
        let one = |q: &Question| json!({"question": q.text, "multiSelect": q.many, "options": q.options.iter().map(|o| json!({"label": o.0, "description": o.1})).collect::<Vec<_>>()});
        json!({"session": self.session, "phase": phase, "project": self.project, "text": self.text, "full": self.full, "name": self.name, "pids": self.pids, "host": self.host, "transcript": self.transcript, "model": self.model, "window": self.window, "next": self.next.as_ref().map(one),
            "ask": self.ask.as_ref().map(|a| {
                let q: Vec<_> = a.questions.iter().map(one).collect();
                json!({"key": a.key, "tool": a.tool, "what": a.what, "most": a.most, "questions": q})
            })}).to_string()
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
            Some(Ask { key: s("key")?, tool: s("tool")?, what: s("what")?, most: a.get("most")?.as_u64()?, questions: questions(a).unwrap_or_default() })
        });
        let window = v.get("window").and_then(Value::as_u64).unwrap_or(0);
        let next = v.get("next").and_then(|q| {
            let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let options = q.get("options")?.as_array()?.iter().map(|o| (s(o, "label"), s(o, "description"))).collect();
            Some(Question { text: q.get("question")?.as_str()?.into(), options, many: false })
        });
        Some(News {
            ask,
            next,
            window,
            model: s("model")?,
            session: s("session")?,
            phase,
            project: s("project")?,
            text: s("text")?,
            full: s("full").unwrap_or_default(),
            name: s("name")?,
            pids,
            host: s("host")?,
            transcript: s("transcript")?,
        })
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
        let lines = |what: String| Ask { key: "".into(), tool: "".into(), what, most: 1, questions: vec![] }.lines();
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
        let ask = Ask { key: "".into(), tool: "Bash".into(), what: "ls".into(), most: 1, questions: vec![] };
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
            full: String::new(),
            name: "".into(),
            pids: vec![],
            host: "".into(),
            transcript: "".into(),
            ask: None,
            next: None,
            model: "".into(),
            window: 0,
        };
        let after = |was, p, at, written| {
            let mut s = Session {
                visited: false,
                model: String::new(),
                id: "a".into(),
                name: "".into(),
                project: "".into(),
                host: "".into(),
                pid: 1,
                pids: vec![],
                phase: was,
                text: "".into(),
                since: 100,
                ask: None,
                next: None,
                context: None,
            };
            s.told(&news(p), at, written);
            (s.phase, s.text)
        };
        let ask = Some(Ask { key: "k".into(), tool: "Bash".into(), what: "ls".into(), most: 1, questions: vec![] });
        let mut s = Session {
            visited: false,
            model: String::new(),
            id: "a".into(),
            name: "".into(),
            project: "".into(),
            host: "".into(),
            pid: 1,
            pids: vec![],
            phase: Phase::Working,
            text: "".into(),
            since: 100,
            ask: None,
            next: None,
            context: None,
        };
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
        let s = |id: &str, phase, since| Session {
            visited: false,
            model: String::new(),
            id: id.into(),
            name: "".into(),
            project: "".into(),
            host: "".into(),
            pid: 1,
            pids: vec![],
            phase,
            text: "".into(),
            since,
            ask: None,
            next: None,
            context: None,
        };
        let mut all = [s("a", Phase::Idle, 9), s("b", Phase::Working, 1), s("c", Phase::Working, 2), s("d", Phase::Question, 0)];
        order(&mut all);
        assert_eq!(all.map(|s| s.id).concat(), "dcba");
    }
    #[test]
    fn only_real_names_make_a_link() {
        assert_eq!(link("local_4a-b").as_deref(), Some("claude://code/continue?session=local_4a-b"));
        assert!(link("").is_none() && link("local_a&x=1").is_none() && link("cloud").is_none());
    }

    #[test]
    fn models_have_a_name() {
        for (id, name) in [("claude-opus-5-6", "Opus 5.6"), ("claude-sonnet-4-5-20250929", "Sonnet 4.5"), ("claude-3-5-haiku-20241022", "Haiku 3.5"), ("claude-opus-5-6[1m]", "Opus 5.6"), ("", "")] {
            assert_eq!(model_name(id), name);
        }
    }
    #[test]
    fn a_question_comes_with_its_options() {
        let input = json!({"questions": [{"question": "Which **blue**?", "options": [{"label": "Harbour"}, {"label": "Sky"}]}]});
        let v = json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": input, "session_id": "s", "cwd": "/a"});
        assert_eq!(read(&v.to_string()).unwrap().full, "Which blue?\n• Harbour\n• Sky");
        let v = json!({"hook_event_name": "Stop", "last_assistant_message": "# Done\n\n---\n- one\n- `two`", "session_id": "s", "cwd": "/a"});
        assert_eq!(read(&v.to_string()).unwrap().full, "Done\n• one\n• two");
    }

    #[test]
    fn a_conversation_that_was_only_looked_at_is_not_on_the_list() {
        let s = |host: &str, status: &str, at: i64| {
            Session::read(&format!(r#"{{"pid":7,"sessionId":"a","hostSessionId":"{host}","status":"{status}","startedAt":1000000,"statusUpdatedAt":{at}}}"#)).unwrap()
        };
        let app = "local_a";
        assert!(!s(app, "idle", 1000100).counts(1010, None));
        // In a terminal it has a window of its own.
        assert!(s("", "idle", 1000100).counts(90000, None));
        // It answered, which is news for a while.
        assert!(s(app, "idle", 1100000).counts(1200, None) && !s(app, "idle", 1100000).counts(9000, None));
        assert!(s(app, "busy", 1000100).counts(90000, None));
        // Taken off the list, until something happens or it needs somebody.
        assert!(!s(app, "idle", 1100000).counts(1200, Some(1150)) && !s("", "busy", 1100000).counts(1200, Some(1150)));
        assert!(s(app, "idle", 1160000).counts(1200, Some(1150)) && s(app, "waiting", 1100000).counts(1200, Some(1150)));
    }
    #[test]
    fn questions_are_answered_one_after_the_other() {
        let input = json!({"questions": [
            {"question": "Which blue?", "header": "Blue", "options": [{"label": "Harbour", "description": "Dark"}, {"label": "Sky"}]},
            {"question": "Where?", "options": [{"label": "Railing"}, {"label": "Door"}, {"label": "Roof"}], "multiSelect": true}]});
        let told = json!({"hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion", "tool_input": input, "session_id": "s", "cwd": "/a"}).to_string();
        let n = read(&told).unwrap();
        assert_eq!((n.phase, n.text.as_str()), (Phase::Question, "Which blue?"));
        assert_eq!(News::from_json(&n.to_json()), Some(n.clone()));
        let a = n.ask.unwrap();
        let mut p = Picks::new(&a);
        assert!(!p.go_on() && p.at == 0);
        assert!(!p.choose(&a, 9) && !p.choose(&a, 1) && p.at == 1);
        assert!(!p.go_on());
        p.back();
        assert!(!p.choose(&a, 0) && p.at == 1);
        for o in [2, 0, 1, 1] {
            assert!(!p.choose(&a, o));
        }
        assert!(p.go_on());
        let out: Value = serde_json::from_str(&answered(&told, &p.answers(&a)).unwrap()).unwrap();
        let sent = &out["hookSpecificOutput"]["decision"]["updatedInput"];
        assert_eq!(sent["answers"], json!({"Which blue?": "Harbour", "Where?": "Railing, Roof"}));
        assert_eq!(sent["questions"], input["questions"]);
        // Answered elsewhere: the conversation has it with fewer words.
        let line = |v: Value| v.to_string() + "\n";
        let asked = line(json!({"type": "assistant", "timestamp": "2026-01-01T00:00:00Z", "message": {"content": [{"type": "tool_use", "id": "t", "name": "AskUserQuestion", "input": input}]}}));
        let done = line(json!({"type": "user", "timestamp": "2026-01-01T00:01:00Z", "message": {"content": [{"type": "tool_result", "tool_use_id": "t"}]}}));
        let at = crate::usage::moment(&json!("2026-01-01T00:00:00Z")).unwrap();
        assert!(!settled(&asked, &a, at) && settled(&(asked + &done), &a, at));
    }

    #[test]
    fn a_question_at_the_end_of_a_turn() {
        let said = |t: &str| json!({"type": "user", "message": {"content": t}}).to_string();
        let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "a", "content": "ok"}]}}).to_string();
        let wrap = |input: Value| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "mcp__ccd_turn__wrap_up", "input": input}]}}).to_string();
        let end = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Done."}]}}).to_string();
        let asks = wrap(json!({"recap": "r", "ask": "What next?", "actions": [{"label": "Fix it", "line": "All of it"}, {"action": "create_pr"}]}));
        let q = left(&[&said("go"), &asks, &result, &end].map(String::as_str).join("\n")).unwrap();
        assert_eq!((q.text.as_str(), &q.options), ("What next?", &vec![("Fix it".into(), "All of it".into()), ("Create pr".into(), String::new())]));
        let steps = wrap(json!({"ask": "Go on?", "steps": [{"text": "Paint", "number": 2}]}));
        assert_eq!(left(&steps).unwrap().options, [("Paint".to_string(), String::new())]);
        // Answered, nothing asked, nothing there.
        assert_eq!(left(&[asks.as_str(), &result, &said("fix it"), &end].join("\n")), None);
        assert_eq!(left(&wrap(json!({"recap": "r"}))), None);
        assert_eq!(left(&end), None);

        let mut n = read(&json!({"hook_event_name": "Stop", "session_id": "s", "last_assistant_message": "Done."}).to_string()).unwrap();
        n.leave(q);
        assert_eq!((n.phase, n.text.as_str(), n.full.as_str()), (Phase::Question, "What next?", "What next?\n• Fix it: All of it\n• Create pr"));
        assert_eq!(News::from_json(&n.to_json()), Some(n.clone()));
        let mut s = Session::read(&json!({"sessionId": "s", "pid": 1, "status": "idle", "hostSessionId": "local_1", "statusUpdatedAt": 1000}).to_string()).unwrap();
        s.told(&n, 100, 100);
        assert_eq!((s.phase, s.since, s.next.is_some()), (Phase::Question, 100, true));
        // It can be taken off the list, and goes by itself after an hour.
        assert_eq!((s.counts(200, None), s.counts(200, Some(150)), s.counts(100 + 3601, None)), (true, false, false));
    }
}
