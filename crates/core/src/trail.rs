//! What a session of Claude Code does, step by step, from the conversation it writes down.
use crate::usage::moment;
use serde_json::Value;

/// What kind of thing a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deed {
    Search,
    Read,
    Run,
    Build,
    Test,
    Commit,
    Push,
    Edit,
    Web,
    Helper,
    Tool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub deed: Deed,
    /// The files or programs, by their names alone.
    pub names: Vec<String>,
    /// What Claude itself calls the last of its commands, if anything.
    pub about: String,
    /// How many like it came in a row.
    pub n: usize,
    /// When it began and how long it took so far, in seconds.
    pub at: i64,
    pub end: Option<i64>,
    pub failed: bool,
    /// Tells it from the others.
    no: usize,
}
/// Worth a word in passing.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// With the short name of the commit, if it said so.
    Committed(String),
    Pushed,
    Tested,
    Failed(Deed),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Open,
    Now,
    Done,
}
/// A step that has not come to its end, and what its end will tell.
#[derive(Clone, Debug, PartialEq)]
struct Going {
    id: String,
    no: usize,
    job: Job,
    file: String,
    /// It has its turn. Several may be asked for at once and then go one after the other.
    begun: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trail {
    /// Since the user last said something.
    pub steps: Vec<Step>,
    pub began: i64,
    /// Its own list of what there is to do.
    pub plan: Vec<(Part, String)>,
    /// The last of them, and how many there have been.
    pub news: Option<News>,
    pub told: usize,
    going: Vec<Going>,
    known: Vec<String>,
    count: usize,
}

/// More are not kept.
const MOST: usize = 30;
/// A pause this short, in seconds, is not worth being called thinking.
const PAUSE: i64 = 3;
/// Commands that are over sooner than this, in seconds, are counted together.
const QUICK: i64 = 10;

impl Trail {
    /// The next lines of the conversation.
    pub fn read(&mut self, text: &str) {
        for l in text.lines().filter(|l| ["\"tool_use\"", "\"tool_result\"", "\"call-started\"", "\"user\""].iter().any(|k| l.contains(k))) {
            if let Ok(v) = serde_json::from_str::<Value>(l) {
                self.line(&v);
            }
        }
    }
    fn line(&mut self, v: &Value) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        let is = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
        let Some(at) = v.get("timestamp").and_then(moment) else { return };
        // What helpers do is theirs.
        if is("isSidechain") {
            return;
        }
        let content = v.pointer("/message/content");
        let parts = || content.and_then(Value::as_array).into_iter().flatten();
        let kind = |b: &Value, k: &str| b.get("type").and_then(Value::as_str) == Some(k);
        match s("type") {
            "call-started" => {
                self.start(s("toolUseId"), s("name"), v.get("input").unwrap_or(&Value::Null), at);
                self.begin(s("toolUseId"), at);
            }
            "assistant" => {
                for b in parts().filter(|b| kind(b, "tool_use")) {
                    let of = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or("");
                    self.start(of("id"), of("name"), b.get("input").unwrap_or(&Value::Null), at);
                }
            }
            "user" if parts().any(|b| kind(b, "tool_result")) => {
                for b in parts().filter(|b| kind(b, "tool_result")) {
                    self.finish(b, at);
                }
            }
            "user" if !is("isMeta") && !is("isCompactSummary") => {
                let first = parts().find_map(|b| b.get("text")?.as_str());
                let said = content.and_then(Value::as_str).or(first).unwrap_or("");
                if said.starts_with("[Request interrupted") {
                    self.stop(at);
                } else if !said.starts_with("<local-command") && !said.starts_with("<command-") {
                    let (count, told) = (self.count, self.told);
                    *self = Trail { began: at, count, told, ..Default::default() };
                }
            }
            _ => {}
        }
    }
    /// Nothing goes on any more.
    fn stop(&mut self, at: i64) {
        self.going.clear();
        for s in self.steps.iter_mut().filter(|s| s.end.is_none()) {
            s.end = Some(at);
        }
    }
    /// One that was asked for has its turn.
    fn begin(&mut self, id: &str, at: i64) {
        let Some(g) = self.going.iter_mut().find(|g| g.id == id && !g.begun) else { return };
        g.begun = true;
        let (no, file) = (g.no, g.file.clone());
        let alone = !self.going.iter().any(|o| o.no == no && o.begun && o.id != id);
        if let Some(s) = self.steps.iter_mut().find(|s| s.no == no) {
            if s.n == 1 && alone {
                s.at = at;
            }
            s.name(file);
        }
    }
    /// What it is about, in the words of its own list.
    pub fn task(&self) -> Option<&str> {
        self.plan.iter().find(|p| p.0 == Part::Now).map(|p| p.1.as_str()).filter(|w| !w.is_empty())
    }
    fn start(&mut self, id: &str, name: &str, input: &Value, at: i64) {
        // Both the call and its beginning are written down.
        if id.is_empty() || self.known.iter().any(|k| k == id) {
            return;
        }
        self.known.push(id.into());
        if self.known.len() > MOST * 4 {
            self.known.drain(..MOST);
        }
        if self.began == 0 {
            self.began = at;
        }
        if plans(&mut self.plan, name, input) {
            return;
        }
        let Some((job, file)) = job(name, input) else { return };
        let deed = job.deed;
        // Quick ones of a kind are one step.
        let joins = !matches!(deed, Deed::Build | Deed::Test | Deed::Commit | Deed::Push);
        // A command that took its time stands for itself.
        let quick = |s: &Step| deed != Deed::Run || s.end.is_some_and(|e| e - s.at < QUICK);
        match self.steps.last_mut().filter(|s| joins && s.deed == deed && quick(s)) {
            Some(s) => {
                s.n += 1;
                s.end = None;
            }
            None => {
                self.count += 1;
                self.steps.push(Step { deed, names: vec![], about: String::new(), n: 1, at, end: None, failed: false, no: self.count });
                if self.steps.len() > MOST {
                    self.steps.remove(0);
                }
            }
        }
        let s = self.steps.last_mut().expect("there is one now");
        s.name(file.clone());
        s.about = match deed {
            Deed::Run | Deed::Search | Deed::Helper => line(input.get("description").and_then(Value::as_str).unwrap_or("")),
            _ => String::new(),
        };
        self.going.push(Going { id: id.into(), no: s.no, job, file, begun: false });
    }
    fn finish(&mut self, b: &Value, at: i64) {
        let id = b.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
        let Some(i) = self.going.iter().position(|g| g.id == id) else { return };
        let g = self.going.remove(i);
        let failed = b.get("is_error").and_then(Value::as_bool) == Some(true);
        let more = self.going.iter().any(|o| o.no == g.no);
        if let Some(s) = self.steps.iter_mut().find(|s| s.no == g.no) {
            s.failed = failed;
            if !more {
                s.end = Some(at);
            }
        }
        // The next one has waited until now.
        if let Some(s) = self.current().filter(|(_, begun)| !begun).map(|c| c.0) {
            if let Some(s) = self.steps.iter_mut().find(|x| x.no == s && x.n == 1) {
                s.at = at;
            }
        }
        let c = b.get("content");
        let text = c.and_then(Value::as_str).or_else(|| c?.as_array()?.iter().find_map(|t| t.get("text")?.as_str())).unwrap_or("");
        if let Some(n) = g.job.outcome(failed, text) {
            (self.news, self.told) = (Some(n), self.told + 1);
        }
    }
    /// The step that goes on, and whether that is certain: otherwise it is the first of those asked for.
    fn current(&self) -> Option<(usize, bool)> {
        let begun = self.going.iter().rev().find(|g| g.begun);
        begun.or(self.going.first()).map(|g| (g.no, g.begun))
    }
    /// The step to show, or since when it has been thinking.
    pub fn now(&self, now: i64) -> Result<&Step, i64> {
        if let Some(s) = self.current().and_then(|(no, _)| self.steps.iter().find(|s| s.no == no)) {
            return Ok(s);
        }
        match self.steps.iter().max_by_key(|s| s.end) {
            Some(s) if s.end.is_some_and(|e| now - e < PAUSE) => Ok(s),
            s => Err(s.and_then(|s| s.end).unwrap_or(self.began)),
        }
    }
    /// Which of the things to do it is at, and how many there are.
    pub fn at(&self) -> Option<(usize, usize)> {
        let now = self.plan.iter().position(|p| p.0 == Part::Now).map(|i| i + 1);
        (!self.plan.is_empty()).then(|| (now.unwrap_or_else(|| self.plan.iter().filter(|p| p.0 == Part::Done).count().max(1)), self.plan.len()))
    }
}
impl Step {
    /// The latest is the one to name.
    fn name(&mut self, file: String) {
        if !file.is_empty() {
            self.names.retain(|n| *n != file);
            self.names.push(file);
        }
    }
    /// It has come to its end.
    pub fn over(&self) -> bool {
        self.end.is_some()
    }
    /// How long it has taken.
    pub fn took(&self, now: i64) -> i64 {
        (self.end.unwrap_or(now) - self.at).max(0)
    }
}

/// The first line of some words, not too long.
fn line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(120).collect()
}
/// Keeps the list of things to do up to date. `true` when that is all this tool is for.
fn plans(plan: &mut Vec<(Part, String)>, name: &str, input: &Value) -> bool {
    let list = match name {
        "TodoWrite" => input.get("todos"),
        "mcp__ccd_turn__update_plan" => input.get("items"),
        "mcp__ccd_turn__wrap_up" => {
            plan.iter_mut().for_each(|p| p.0 = Part::Done);
            return true;
        }
        _ => return false,
    };
    if let Some(v) = list.and_then(Value::as_array) {
        let part = |t: &Value| match t.get("status").and_then(Value::as_str) {
            Some("completed") => Part::Done,
            Some("in_progress") => Part::Now,
            _ => Part::Open,
        };
        // `activeForm` says it the way it is said while it goes on.
        let what = |t: &Value| line(["activeForm", "content"].iter().find_map(|k| t.get(k)?.as_str()).unwrap_or(""));
        *plan = v.iter().map(|t| (part(t), what(t))).collect();
    }
    if input.get("advance").and_then(Value::as_bool) == Some(true) {
        if let Some(i) = plan.iter().position(|p| p.0 == Part::Now) {
            plan[i].0 = Part::Done;
        }
        if let Some(p) = plan.iter_mut().find(|p| p.0 == Part::Open) {
            p.0 = Part::Now;
        }
    }
    let mut set = |v: &Value, to| {
        if let Some(p) = v.as_f64().and_then(|n| plan.get_mut((n as usize).checked_sub(1)?)) {
            p.0 = to;
        }
    };
    input.get("done").and_then(Value::as_array).into_iter().flatten().for_each(|v| set(v, Part::Done));
    if let Some(v) = input.get("start") {
        set(v, Part::Now);
    }
    true
}

/// What a tool is used for, and what can be told from how it ends.
#[derive(Clone, Debug, PartialEq)]
struct Job {
    deed: Deed,
    /// When all goes well, this went well; when not, it was this.
    good: bool,
    bad: bool,
}
impl Job {
    fn outcome(&self, failed: bool, text: &str) -> Option<News> {
        if !matches!(self.deed, Deed::Build | Deed::Test | Deed::Commit | Deed::Push) || text.starts_with("Command running in background") || text.starts_with("Command was moved to the background") {
            return None;
        }
        // Something that was not allowed, or took too long, has not failed.
        if failed {
            return (self.bad && text.starts_with("Exit code")).then_some(News::Failed(self.deed));
        }
        match self.deed {
            Deed::Commit => match commit(text) {
                Some(c) => Some(News::Committed(c)),
                None => self.good.then(|| News::Committed(String::new())),
            },
            Deed::Push => (self.good || text.lines().any(|l| l.contains(" -> ") && !l.contains("rejected"))).then_some(News::Pushed),
            Deed::Test => self.good.then_some(News::Tested),
            _ => None,
        }
    }
}
/// `[main 6a5bfe8] The words` or `[main (root-commit) 6a5bfe8] The words`.
fn commit(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (inside, _) = l.strip_prefix('[')?.split_once("] ")?;
        let (_, name) = inside.rsplit_once(' ')?;
        ((7..=40).contains(&name.len()) && name.chars().all(|c| c.is_ascii_hexdigit())).then(|| name.chars().take(7).collect())
    })
}
/// `None` for tools that only serve the session itself.
fn job(name: &str, input: &Value) -> Option<(Job, String)> {
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("");
    let file = |k: &str| s(k).rsplit(['/', '\\']).next().unwrap_or("").to_string();
    let of = |deed| Some((Job { deed, good: false, bad: false }, String::new()));
    match name {
        "Bash" | "PowerShell" | "mcp__terminal__run_in_terminal" => {
            let job = shell(s("command"));
            let name = if job.deed == Deed::Run { program(s("command")) } else { String::new() };
            Some((job, name))
        }
        "Read" => Some((Job { deed: Deed::Read, good: false, bad: false }, file("file_path"))),
        "Edit" | "Write" | "MultiEdit" => Some((Job { deed: Deed::Edit, good: false, bad: false }, file("file_path"))),
        "NotebookEdit" => Some((Job { deed: Deed::Edit, good: false, bad: false }, file("notebook_path"))),
        "Grep" | "Glob" | "LS" | "LSP" => of(Deed::Search),
        "WebSearch" | "WebFetch" => of(Deed::Web),
        "Agent" | "Task" => of(Deed::Helper),
        // The questions have a word of their own.
        "AskUserQuestion" | "ExitPlanMode" | "EnterPlanMode" | "ToolSearch" | "TaskOutput" | "TaskStop" | "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" => None,
        n if n.starts_with("mcp__ccd_") => None,
        n if n.contains("Browser") || n.contains("chrome") => of(Deed::Web),
        _ => of(Deed::Tool),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Join {
    /// Whatever became of the one before.
    Then,
    /// Only if it went well.
    And,
    Or,
    Pipe,
}
/// One command in a line of them: its words and what comes after it.
type Cmd = (Vec<String>, Join);

/// The commands in a script. Not all of a shell: enough to see what it is for, without taking the text in it for commands.
fn commands(script: &str) -> Vec<Cmd> {
    let (mut all, mut words, mut word, mut begun): (Vec<Cmd>, Vec<String>, String, bool) = (vec![], vec![], String::new(), false);
    let mut ends: Vec<String> = vec![];
    let c: Vec<char> = script.chars().collect();
    let mut i = 0;
    let at = |i: usize| c.get(i).copied().unwrap_or('\n');
    while i <= c.len() {
        let x = at(i);
        i += 1;
        let join = match x {
            '\'' | '"' => {
                begun = true;
                while i < c.len() && c[i] != x {
                    if x == '"' && c[i] == '\\' {
                        i += 1;
                    }
                    word.extend(c.get(i));
                    i += 1;
                }
                i += 1;
                continue;
            }
            // The rest of the line goes with it.
            '\\' if at(i) == '\n' && i < c.len() => {
                i += 1;
                continue;
            }
            '#' if !begun => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '<' if at(i) == '<' && at(i + 1) != '<' => {
                i += 1;
                while matches!(at(i), '-' | ' ' | '\'' | '"') {
                    i += 1;
                }
                let from = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
                ends.push(c[from..i].iter().collect());
                if matches!(at(i), '\'' | '"') {
                    i += 1;
                }
                continue;
            }
            '&' if at(i) == '&' => {
                i += 1;
                Join::And
            }
            // `2>&1`
            '&' if word.ends_with('>') || at(i) == '>' => {
                word.push(x);
                continue;
            }
            '|' if at(i) == '|' => {
                i += 1;
                Join::Or
            }
            '|' => Join::Pipe,
            ';' | '&' | '(' | ')' | '\n' => Join::Then,
            _ if x.is_whitespace() => {
                if std::mem::take(&mut begun) {
                    words.push(std::mem::take(&mut word));
                }
                continue;
            }
            _ => {
                begun = true;
                word.push(x);
                continue;
            }
        };
        if std::mem::take(&mut begun) {
            words.push(std::mem::take(&mut word));
        }
        if !words.is_empty() {
            all.push((std::mem::take(&mut words), join));
        }
        if x == '\n' {
            for end in ends.drain(..) {
                while i < c.len() {
                    let from = i;
                    while i < c.len() && c[i] != '\n' {
                        i += 1;
                    }
                    let line: String = c[from..i].iter().collect();
                    i += 1;
                    if line.trim() == end {
                        break;
                    }
                }
            }
        }
    }
    all
}
/// What one command is for; `None` when it only prepares the others.
fn purpose(words: &[String]) -> Option<Deed> {
    let (first, rest) = words.split_first()?;
    let low = first.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
    let name = [".exe", ".cmd", ".bat"].iter().find_map(|e| low.strip_suffix(e)).unwrap_or(&low);
    // `RUST_LOG=info cargo test`
    if first.split_once('=').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')) {
        return purpose(rest);
    }
    let mut args = rest.iter().map(String::as_str).filter(|a| !a.starts_with(['-', '+']));
    let mut arg = || args.next().unwrap_or("");
    match name {
        "do" | "then" | "else" | "if" | "while" | "until" | "time" | "sudo" | "env" | "nohup" | "!" | "{" | "npx" | "bunx" | "exec" => purpose(rest),
        "timeout" => purpose(rest.get(1..)?),
        "cd" | "echo" | "export" | "set" | "unset" | "sleep" | "true" | "for" | "done" | "fi" | "esac" | "case" | "}" | "printf" | "mkdir" | "pwd" | "pushd" | "popd" | "source" | "." | "exit"
        | "wait" | "[" | "[[" | "test" | "date" | "set-location" | "write-output" | "write-host" | "start-sleep" => None,
        "git" => {
            // `git -C folder commit`
            let skip = if matches!(rest.first().map(String::as_str), Some("-C" | "-c")) { 2 } else { 0 };
            match rest.iter().skip(skip).find(|a| !a.starts_with('-')).map(String::as_str) {
                Some("commit") => Some(Deed::Commit),
                Some("push") => Some(Deed::Push),
                Some("add") => None,
                Some("status" | "log" | "diff" | "show" | "blame" | "grep" | "ls-files" | "branch" | "remote" | "rev-parse") => Some(Deed::Search),
                _ => Some(Deed::Run),
            }
        }
        "uv" | "poetry" | "pipenv" if arg() == "run" => purpose(rest.get(1..)?),
        "cargo" | "go" | "dotnet" | "swift" | "zig" => Some(match arg() {
            "test" | "nextest" => Deed::Test,
            "build" | "check" | "clippy" | "publish" | "vet" => Deed::Build,
            _ => Deed::Run,
        }),
        "npm" | "pnpm" | "yarn" | "bun" => {
            let mut a = arg();
            if matches!(a, "run" | "exec") {
                a = arg();
            }
            Some(match a {
                a if a.starts_with("test") || matches!(a, "t" | "jest" | "vitest" | "playwright") => Deed::Test,
                a if a.starts_with("build") || matches!(a, "tsc" | "typecheck" | "lint" | "check") => Deed::Build,
                _ => Deed::Run,
            })
        }
        "python" | "python3" | "py" if rest.first().is_some_and(|a| a == "-m") => match rest.get(1).map(String::as_str) {
            Some("pytest" | "unittest") => Some(Deed::Test),
            _ => Some(Deed::Run),
        },
        "pytest" | "jest" | "vitest" | "playwright" | "ctest" | "phpunit" | "rspec" => Some(Deed::Test),
        "make" | "mvn" | "mvnw" | "gradle" | "gradlew" | "just" | "ninja" => Some(if rest.iter().any(|a| a.starts_with("test") || a == "check") { Deed::Test } else { Deed::Build }),
        "tsc" | "msbuild" | "cmake" | "webpack" | "vite" | "eslint" | "gcc" | "clang" | "cl" | "rustc" | "javac" => Some(Deed::Build),
        "grep" | "rg" | "find" | "fd" | "ls" | "dir" | "cat" | "head" | "tail" | "sed" | "awk" | "wc" | "tree" | "sort" | "uniq" | "cut" | "jq" | "stat" | "du" | "which" | "get-childitem"
        | "get-content" | "get-item" | "select-string" | "select-object" | "where-object" | "sort-object" | "test-path" | "gci" | "gc" => Some(Deed::Search),
        _ => Some(Deed::Run),
    }
}
/// The program a script runs, or the script that program is given. Nothing else of the command.
fn program(script: &str) -> String {
    let all = commands(script);
    let Some((words, _)) = all.iter().rev().find(|c| purpose(&c.0) == Some(Deed::Run)) else { return String::new() };
    let set = |w: &&String| w.contains('=') || matches!(w.as_str(), "do" | "then" | "else" | "if" | "while" | "until" | "time" | "sudo" | "env" | "nohup" | "!" | "{" | "npx" | "bunx" | "exec" | "&");
    let mut words = words.iter().skip_while(set);
    let base = |w: &String| w.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    let mut name = words.next().map(base).unwrap_or_default();
    if name == "timeout" {
        name = words.nth(1).map(base).unwrap_or_default();
    }
    let name = name.trim_end_matches(".exe").to_string();
    let runs = ["bash", "sh", "python", "python3", "py", "node", "deno", "ruby", "perl", "powershell", "pwsh"].contains(&name.as_str());
    let file = |w: &&String| [".sh", ".py", ".js", ".mjs", ".ts", ".rb", ".pl", ".ps1"].iter().any(|e| w.ends_with(e));
    let name = words.find(file).filter(|_| runs).map(base).unwrap_or(name);
    // Something that is only known when it runs has no name yet.
    let plain = name.len() <= 40 && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if plain {
        name
    } else {
        String::new()
    }
}
/// What a script is for as a whole: the thing that matters most in it.
fn shell(script: &str) -> Job {
    let all: Vec<_> = commands(script).into_iter().map(|(w, j)| (purpose(&w), j)).collect();
    let weight = |d: Deed| match d {
        Deed::Search => 0,
        Deed::Run => 1,
        Deed::Build => 2,
        Deed::Test => 3,
        Deed::Commit => 4,
        _ => 5,
    };
    let deed = all.iter().filter_map(|a| a.0).max_by_key(|d| weight(*d)).unwrap_or(Deed::Run);
    let last = all.iter().rposition(|a| a.0 == Some(deed)).unwrap_or(0);
    // The script ends the way its last command does. Only what leads there without a gap can be told from that.
    let end = all.len().saturating_sub(1);
    let same = all.iter().filter(|a| a.0 == Some(deed)).count() == 1;
    Job { deed, good: same && all.get(last..end).is_some_and(|a| a.iter().all(|a| a.1 == Join::And)), bad: last == end && all.iter().filter(|a| a.0.is_some()).count() == 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn time(s: i64) -> String {
        format!("2026-12-28T10:{:02}:{:02}.500Z", s / 60, s % 60)
    }
    fn call(id: &str, name: &str, input: Value, s: i64) -> String {
        json!({"type": "assistant", "timestamp": time(s), "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}).to_string()
    }
    fn end(id: &str, text: &str, bad: bool, s: i64) -> String {
        json!({"type": "user", "timestamp": time(s), "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": text, "is_error": bad}]}}).to_string()
    }
    fn says(text: &str, s: i64) -> String {
        json!({"type": "user", "timestamp": time(s), "message": {"content": text}}).to_string()
    }
    fn deed(script: &str) -> Deed {
        shell(script).deed
    }

    #[test]
    fn a_turn_from_its_first_word() {
        let mut t = Trail::default();
        t.read(&says("Do it", 0));
        let t0 = t.began;
        assert_eq!(t.now(t0 + 9), Err(t0));
        t.read(&[call("a", "Read", json!({"file_path": "D:\\x\\a.rs"}), 10), call("b", "Read", json!({"file_path": "/x/b.rs"}), 10)].join("\n"));
        t.read(&end("a", "", false, 11));
        let s = t.now(t0 + 15).unwrap();
        assert_eq!((s.deed, s.n, s.names.last().unwrap().as_str(), s.took(t0 + 15), t.steps.len()), (Deed::Read, 2, "b.rs", 5, 1));
        t.read(&end("b", "", false, 12));
        // A short pause is not worth a word.
        assert_eq!(t.now(t0 + 13).unwrap().took(t0 + 13), 2);
        assert_eq!(t.now(t0 + 20), Err(t0 + 12));
        t.read(&call("c", "Edit", json!({"file_path": "/x/b.rs"}), 21));
        assert_eq!(t.now(t0 + 21).unwrap().deed, Deed::Edit);
        t.read(&says("[Request interrupted by user]", 22));
        assert_eq!((t.steps.len(), t.steps[1].end), (2, Some(t0 + 22)));
        t.read(&says("Something else", 30));
        assert_eq!((t.steps.len(), t.began), (0, t0 + 30));
    }
    #[test]
    fn what_is_written_down_twice_is_one_step() {
        let mut t = Trail::default();
        let begun = json!({"type": "call-started", "timestamp": time(1), "toolUseId": "a", "name": "Bash", "input": {"command": "x"}}).to_string();
        t.read(&[begun, call("a", "Bash", json!({"command": "x"}), 2)].join("\n"));
        assert_eq!((t.steps.len(), t.steps[0].n), (1, 1));
        // And what helpers do is no step of this one.
        t.read(&call("b", "Bash", json!({}), 3).replacen('{', "{\"isSidechain\":true,", 1));
        t.read("not json \"user\"\n{\"type\":\"user\"}");
        assert_eq!(t.steps[0].n, 1);
    }
    #[test]
    fn several_at_once_go_one_after_the_other() {
        let began = |id: &str, name: &str, s| json!({"type": "call-started", "timestamp": time(s), "toolUseId": id, "name": name, "input": {}}).to_string();
        for told in [true, false] {
            let mut t = Trail::default();
            t.read(&says("Do it", 0));
            t.read(&[call("a", "Bash", json!({"command": "cargo build"}), 1), call("b", "Grep", json!({}), 1), call("c", "Read", json!({"file_path": "a.rs"}), 1)].join("\n"));
            if told {
                t.read(&began("a", "Bash", 1));
            }
            assert_eq!(t.now(t.began + 9).unwrap().deed, Deed::Build);
            t.read(&end("a", "", false, 30));
            if told {
                t.read(&began("b", "Grep", 31));
            }
            let s = t.now(t.began + 40).unwrap();
            assert_eq!((s.deed, s.took(t.began + 40)), (Deed::Search, if told { 9 } else { 10 }));
            t.read(&[end("b", "", false, 41), end("c", "", false, 42)].join("\n"));
            assert_eq!(t.now(t.began + 50), Err(t.began + 42));
        }
    }
    #[test]
    fn a_long_command_stands_for_itself() {
        let mut t = Trail::default();
        for (id, from, to) in [("a", 0, 2), ("b", 3, 8), ("c", 9, 60), ("d", 61, 62)] {
            t.read(&[call(id, "Bash", json!({"command": "x"}), from), end(id, "", false, to)].join("\n"));
        }
        assert_eq!(t.steps.iter().map(|s| s.n).collect::<Vec<_>>(), [3, 1]);
    }
    #[test]
    fn what_a_command_is_for() {
        assert_eq!(deed("cd x && RUST_LOG=1 cargo test --workspace"), Deed::Test);
        assert_eq!(deed("cargo fmt; cargo clippy 2>&1 | tail -3"), Deed::Build);
        assert_eq!(deed("cd /d/x; git -C . add -A && git -c a.b=c commit -m 'git push; now'"), Deed::Commit);
        assert_eq!(deed("git commit -m a && git push origin main"), Deed::Push);
        assert_eq!(deed("cat a.rs | grep -n 'cargo test'"), Deed::Search);
        assert_eq!(deed("python - <<'E'\ngit push\ncargo test\nE\nls"), Deed::Run);
        assert_eq!(deed("for i in 1 2; do npm run test:unit; done"), Deed::Test);
        assert_eq!(deed("\"C:/Program Files/Git/git.exe\" push"), Deed::Push);
        assert_eq!(deed("Get-ChildItem -Recurse | Select-String foo"), Deed::Search);
        assert_eq!(deed("# git push\nls"), Deed::Search);
        assert_eq!(deed("echo \"unfinished"), Deed::Run);
        assert_eq!(deed(""), Deed::Run);
    }
    #[test]
    fn what_a_command_is_called() {
        assert_eq!(program("cd x; timeout 580 gh run watch 1 > /dev/null; echo $?"), "gh");
        assert_eq!(program("A=1 python $S/look.py secret"), "look.py");
        assert_eq!(program("bash -c 'x y'"), "bash");
        assert_eq!(program("\"$E\" --headless"), "");
        assert_eq!(program("C:/x/smooth.exe --quit"), "smooth");
        assert_eq!(program("ls"), "");
        let mut t = Trail::default();
        t.read(&call("a", "Bash", json!({"command": "gh run watch", "description": "Wait for the tests\nand"}), 1));
        assert_eq!((t.steps[0].about.as_str(), t.steps[0].names.len()), ("Wait for the tests", 1));
    }
    #[test]
    fn only_what_is_certain_is_news() {
        let good = |s: &str, t: &str| shell(s).outcome(false, t);
        let bad = |s: &str| shell(s).outcome(true, "Exit code 1\nx");
        assert_eq!(good("cd x && cargo test && echo ok", ""), Some(News::Tested));
        // How it ended is lost here.
        assert_eq!(good("cargo test | tail -5", ""), None);
        assert_eq!(good("cargo test; ls", ""), None);
        assert_eq!(good("cargo test", "Command running in background with ID: 1"), None);
        assert_eq!(bad("cd x && cargo test"), Some(News::Failed(Deed::Test)));
        assert_eq!(bad("cargo build && cargo test"), None);
        assert_eq!(shell("cargo test").outcome(true, "The user doesn't want to proceed"), None);
        assert_eq!(good("git commit -m x | cat", "[main 6a5bfe8] Words"), Some(News::Committed("6a5bfe8".into())));
        assert_eq!(good("git commit -qm x; ls", "a"), None);
        assert_eq!(good("git push 2>&1 | tail -1", "   a..b  main -> main"), Some(News::Pushed));
        assert_eq!(bad("ls nowhere"), None);
    }
    #[test]
    fn the_list_of_things_to_do() {
        let mut t = Trail::default();
        assert_eq!(t.at(), None);
        let items = json!({"items": [{"status": "in_progress"}, {"status": "pending", "content": "Ask GitHub"}, {"status": "pending"}]});
        t.read(&call("a", "mcp__ccd_turn__update_plan", items, 1));
        assert_eq!((t.at(), t.steps.len()), (Some((1, 3)), 0));
        t.read(&call("b", "mcp__ccd_turn__update_plan", json!({"advance": true}), 2));
        assert_eq!(t.plan.iter().map(|p| p.0).collect::<Vec<_>>(), [Part::Done, Part::Now, Part::Open]);
        assert_eq!(t.task(), Some("Ask GitHub"));
        t.read(&call("c", "mcp__ccd_turn__update_plan", json!({"done": [2, 9], "start": 3}), 3));
        assert_eq!(t.at(), Some((3, 3)));
        t.read(&call("d", "mcp__ccd_turn__wrap_up", json!({}), 4));
        assert!(t.plan.iter().all(|p| p.0 == Part::Done) && t.task().is_none());
        t.read(&call("e", "TodoWrite", json!({"todos": [{"status": "completed"}, {"status": "in_progress"}]}), 5));
        assert_eq!(t.at(), Some((2, 2)));
    }
}
