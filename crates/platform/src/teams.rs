//! Messages of Teams. It hands them to nobody: it shows them in a window of its own, for five seconds, with a field for a
//! quick answer. So we read that window the way a screen reader does, and answer in that field. While we show the message
//! ourselves the window stays out of sight. Everything else in it, a call above all, is shown as ever.
use crate::Post;
use mybar_core::teams::{answer, read, Kind, Message, Piece, Toast};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Message(Message),
    /// Its notification has gone, and with it the only way to answer from here. By conversation.
    Gone(String),
    /// Whether an answer was taken, by its number.
    Answered(u64, bool),
}
#[derive(Clone, Debug)]
pub enum Cmd {
    /// Windows have come or gone; Teams may have started.
    Look,
    /// Keep its window out of sight, or no longer.
    Hide(bool),
    /// The answer, the conversation it is for, and its number.
    Answer(String, String, u64),
    /// Somebody is about to write to this conversation. A notification with something in its field may wait for it.
    Hold(String),
}

/// How long its page may take. A call must not wait for us any longer than this.
const PATIENCE: Duration = Duration::from_millis(600);
/// A message leaves after five seconds. What stays longer may be a call behind the page of a message, so it is shown whatever we have read.
const LONG: Duration = Duration::from_secs(8);
/// While it shows, it may turn into the next message.
const AGAIN: u32 = 450;
const WAKE: u32 = WM_APP + 1;
/// Whether anything may be out of sight. A second place asks: the program may be about to end.
static HIDES: AtomicBool = AtomicBool::new(false);

pub struct Teams {
    tx: Option<Sender<Cmd>>,
    thread: u32,
}
impl Teams {
    pub fn send(&self, c: Cmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
            unsafe {
                let _ = PostThreadMessageW(self.thread, WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
}
impl Drop for Teams {
    fn drop(&mut self) {
        HIDES.store(false, Relaxed);
        self.tx = None;
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        restore();
    }
}

/// The class of its windows. A test has one of its own.
fn kind() -> &'static str {
    #[cfg(test)]
    if let Ok(k) = std::env::var("MYBAR_TOAST_CLASS") {
        return k.leak();
    }
    "TeamsWebView"
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
/// The window for its notifications. There is one, used again and again, and larger ones of the same kind for the rest.
fn is_toast(h: HWND) -> bool {
    unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        let mut r = RECT::default();
        let small = |r: RECT| (200..=1100).contains(&(r.right - r.left)) && r.bottom - r.top <= 1100;
        style.contains(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP) && class(h) == kind() && GetWindowRect(h, &mut r).is_ok() && small(r)
    }
}
fn toasts() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        if is_toast(h) {
            unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) }
        }
        true.into()
    }
    let mut v = vec![];
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut v as isize));
    }
    v
}
/// Teams itself, if it runs.
fn process() -> Option<u32> {
    unsafe {
        let h = FindWindowW(&HSTRING::from(kind()), None).ok()?;
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        (pid != 0).then_some(pid)
    }
}
/// It is there, with all it has to say, but nothing of it is drawn and nothing of it can be clicked.
fn veil(h: HWND, on: bool) {
    unsafe {
        // Windows keeps the region, not we.
        SetWindowRgn(h, on.then(|| CreateRectRgn(0, 0, 0, 0)), true);
    }
}
/// Whatever happened to us, Teams can show its notifications again.
pub fn restore() {
    toasts().into_iter().for_each(|h| veil(h, false));
}

thread_local! {
    static NEWS: RefCell<Vec<(isize, bool)>> = const { RefCell::new(vec![]) };
    static HOOK: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
}
unsafe extern "system" fn hook(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && child == 0 {
        NEWS.with_borrow_mut(|v| v.push((h.0 as isize, e == EVENT_OBJECT_SHOW)));
        // We are called from within `GetMessageW`, which goes on waiting. Only a message of its own makes it return.
        unsafe {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

struct Page {
    pieces: Vec<Piece>,
    at: Vec<IUIAutomationElement>,
}
struct Eyes {
    uia: IUIAutomation,
    cache: IUIAutomationCacheRequest,
}
impl Eyes {
    fn new() -> Result<Eyes> {
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            // If Teams hangs, we do not.
            if let Ok(u) = uia.cast::<IUIAutomation2>() {
                let _ = u.SetConnectionTimeout(500);
                let _ = u.SetTransactionTimeout(500);
            }
            let cache = uia.CreateCacheRequest()?;
            cache.SetTreeFilter(&uia.RawViewCondition()?)?;
            cache.SetTreeScope(TreeScope_Subtree)?;
            for p in [UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId] {
                cache.AddProperty(p)?;
            }
            Ok(Eyes { uia, cache })
        }
    }
    /// All of the window in one go.
    fn page(&self, h: HWND) -> Result<Page> {
        fn walk(e: &IUIAutomationElement, depth: u16, p: &mut Page) -> Result<()> {
            unsafe {
                let kind = match e.CachedControlType()? {
                    x if x == UIA_TextControlTypeId => Kind::Text,
                    x if x == UIA_ImageControlTypeId => Kind::Image,
                    x if x == UIA_ButtonControlTypeId => Kind::Button,
                    x if x == UIA_EditControlTypeId => Kind::Edit,
                    _ => Kind::Other,
                };
                p.pieces.push(Piece { depth, kind, id: e.CachedAutomationId()?.to_string(), name: e.CachedName()?.to_string() });
                p.at.push(e.clone());
                if p.pieces.len() < 400 && depth < 60 {
                    // Nothing below it is no error, but looks like one.
                    if let Ok(v) = e.GetCachedChildren() {
                        for i in 0..v.Length()? {
                            walk(&v.GetElement(i)?, depth + 1, p)?;
                        }
                    }
                }
                Ok(())
            }
        }
        let mut p = Page { pieces: vec![], at: vec![] };
        walk(&unsafe { self.uia.ElementFromHandleBuildCache(h, &self.cache)? }, 0, &mut p)?;
        // Only the page itself, not what is around it.
        if let Some(from) = p.pieces.iter().position(|x| x.id == "RootWebArea") {
            let depth = p.pieces[from].depth;
            let n = p.pieces[from + 1..].iter().take_while(|x| x.depth > depth).count();
            p.pieces = p.pieces.split_off(from);
            p.at = p.at.split_off(from);
            p.pieces.truncate(n + 1);
            p.at.truncate(n + 1);
        }
        Ok(p)
    }
    fn message(&self, h: HWND) -> Toast {
        self.page(h).map_or(Toast::Empty, |p| read(&p.pieces))
    }
    /// Put words in the field for an answer to this conversation, and send them if so wanted. It looks twice: the window
    /// may have turned into a message from somebody else in between.
    fn write(&self, h: HWND, talk: &str, text: &str, send: bool) -> Result<bool> {
        let of = |p: &Page| match read(&p.pieces) {
            Toast::Message(m) if m.talk == talk => answer(&p.pieces),
            _ => None,
        };
        let before = crate::wins::foreground();
        let p = self.page(h)?;
        let Some((field, _)) = of(&p) else { return Ok(false) };
        let field: IUIAutomationValuePattern = unsafe { p.at[field].GetCurrentPatternAs(UIA_ValuePatternId)? };
        unsafe { field.SetValue(&BSTR::from(text))? };
        // Writing in it may take the keyboard along.
        if before != 0 && crate::wins::foreground() == h.0 as isize {
            crate::util::foreground(HWND(before as _));
        }
        if !send {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(120));
        let p = self.page(h)?;
        let sent = match of(&p) {
            Some((at, button)) => unsafe {
                let now: IUIAutomationValuePattern = p.at[at].GetCurrentPatternAs(UIA_ValuePatternId)?;
                if now.CurrentValue()?.to_string().trim() == text.trim() && p.at[button].CurrentIsEnabled()?.as_bool() {
                    // From here on it may have left, whatever we are told.
                    let _ = p.at[button].GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke();
                    true
                } else {
                    let _ = now.SetValue(&BSTR::new());
                    false
                }
            },
            None => false,
        };
        Ok(sent)
    }
}

struct Watch {
    post: Post<Event>,
    eyes: Eyes,
    process: Option<u32>,
    /// The one that shows, and what it says.
    now: Option<(HWND, Option<Message>)>,
    last: Option<Message>,
    /// Since when it says what it says, unless somebody is writing to it: then it waits for that.
    since: Option<Instant>,
    timer: usize,
}
impl Watch {
    fn find(&mut self) {
        let p = process();
        if p == self.process {
            return;
        }
        self.process = p;
        unsafe {
            if let Some(h) = HOOK.take() {
                let _ = UnhookWinEvent(h);
            }
            if let Some(p) = p {
                // Only this program is listened to, so nothing else ever wakes us.
                HOOK.set(Some(SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, None, Some(hook), p, 0, WINEVENT_OUTOFCONTEXT)));
            }
        }
        self.veil_all();
    }
    /// What waits out of sight can be veiled at leisure. What shows already is left as it is.
    fn veil_all(&self) {
        for h in toasts() {
            if !unsafe { IsWindowVisible(h) }.as_bool() {
                veil(h, HIDES.load(Relaxed));
                // A page begins to describe itself when it is asked for the first time. Better now than with a message in it.
                let _ = self.eyes.page(h);
            }
        }
    }
    fn hide(&mut self, on: bool) {
        if HIDES.swap(on, Relaxed) != on {
            if on {
                self.veil_all();
            } else {
                restore();
            }
        }
    }
    fn shown(&mut self, h: HWND) {
        if !is_toast(h) {
            return;
        }
        if HIDES.load(Relaxed) {
            // A new one has not been veiled yet.
            veil(h, true);
        }
        let since = Instant::now();
        let mut what = Toast::Empty;
        while since.elapsed() < PATIENCE && unsafe { IsWindowVisible(h) }.as_bool() {
            what = self.eyes.message(h);
            // It may still show the page from the last time.
            let old = matches!(&what, Toast::Message(m) if self.last.as_ref() == Some(m));
            if what != Toast::Empty && (!old || since.elapsed() > PATIENCE / 2) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        match what {
            Toast::Message(m) => {
                self.now = Some((h, None));
                self.tell(h, m);
            }
            _ => {
                veil(h, false);
                self.now = Some((h, None));
            }
        }
        self.timer = unsafe { SetTimer(None, self.timer, AGAIN, None) };
    }
    fn tell(&mut self, h: HWND, m: Message) {
        let was = self.now.replace((h, Some(m.clone()))).and_then(|n| n.1);
        if was.as_ref() == Some(&m) {
            return;
        }
        if let Some(w) = was.filter(|w| w.talk != m.talk) {
            (self.post)(Event::Gone(w.talk));
        }
        self.since = Some(Instant::now());
        if self.last.replace(m.clone()).as_ref() != Some(&m) {
            (self.post)(Event::Message(m));
        }
    }
    fn again(&mut self) {
        let Some((h, _)) = self.now else { return self.rest() };
        if !unsafe { IsWindowVisible(h) }.as_bool() {
            return self.gone(h);
        }
        match self.eyes.message(h) {
            Toast::Message(m) => {
                self.tell(h, m);
                if self.since.is_some_and(|t| t.elapsed() > LONG) {
                    veil(h, false);
                }
            }
            // It has turned into something that is not ours, like a call.
            Toast::Other => veil(h, false),
            Toast::Empty => {}
        }
    }
    fn rest(&mut self) {
        if self.timer != 0 {
            unsafe {
                let _ = KillTimer(None, self.timer);
            }
            self.timer = 0;
        }
    }
    fn gone(&mut self, h: HWND) {
        if self.now.as_ref().is_none_or(|n| n.0 != h) {
            return;
        }
        self.rest();
        if let Some((_, Some(m))) = self.now.take() {
            (self.post)(Event::Gone(m.talk));
        }
        // Ready for the next one.
        veil(h, HIDES.load(Relaxed));
    }
    fn run(&mut self, c: Cmd) {
        match c {
            Cmd::Look => self.find(),
            Cmd::Hide(on) => self.hide(on),
            Cmd::Answer(talk, text, id) => {
                let sent = self.now.as_ref().is_some_and(|n| self.eyes.write(n.0, &talk, &text, true).unwrap_or(false));
                (self.post)(Event::Answered(id, sent));
            }
            Cmd::Hold(talk) => {
                if self.now.as_ref().is_some_and(|n| self.eyes.write(n.0, &talk, " ", false).unwrap_or(false)) {
                    self.since = None;
                }
            }
        }
    }
}

/// Runs only while somebody wants it: reading a window makes its program describe it, which costs that program something.
pub fn start(post: Post<Event>) -> Teams {
    let (tx, rx): (_, Receiver<Cmd>) = channel();
    let (id, thread) = channel();
    crate::util::thread("teams", move || unsafe {
        let mut m = MSG::default();
        // Now it has a queue, so that whoever writes to it is heard.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = id.send(GetCurrentThreadId());
        let Ok(eyes) = Eyes::new() else { return };
        let mut w = Watch { post, eyes, process: None, now: None, last: None, since: None, timer: 0 };
        w.find();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER {
                w.again();
            }
            DispatchMessageW(&m);
            for (h, on) in NEWS.take() {
                let h = HWND(h as _);
                if on {
                    w.shown(h)
                } else {
                    w.gone(h)
                }
            }
            while let Ok(c) = rx.try_recv() {
                w.run(c);
            }
        }
        if let Some(h) = HOOK.take() {
            let _ = UnhookWinEvent(h);
        }
        restore();
    });
    Teams { tx: Some(tx), thread: thread.recv().unwrap_or(0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;

    /// Milliseconds of processor and bytes of memory of a program.
    fn used(pid: u32) -> (f64, usize) {
        unsafe {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (0.0, 0) };
            let (mut a, mut b, mut k, mut u) = Default::default();
            let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
            let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.0;
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let _ = GetProcessMemoryInfo(p, &raw mut m as *mut _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
            let _ = CloseHandle(p);
            (t(k) + t(u), m.PrivateUsage)
        }
    }
    /// Follows it for a while and says what kind of thing it sees, but not a word of it.
    #[test]
    #[ignore]
    fn what_it_sees() {
        let since = Instant::now();
        let t = start(Arc::new(move |e| {
            let at = since.elapsed().as_secs_f32();
            match e {
                Event::Message(m) => println!("{at:.2} message: {} letters from {} letters", m.text.chars().count(), m.who.chars().count()),
                Event::Gone(_) => println!("{at:.2} gone"),
                Event::Answered(_, b) => println!("{at:.2} answered {b}"),
            }
        }));
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let eyes = Eyes::new().unwrap();
        while since.elapsed() < Duration::from_secs(40) {
            for h in toasts() {
                if unsafe { IsWindowVisible(h) }.as_bool() {
                    let now = Instant::now();
                    let p = eyes.page(h).unwrap();
                    let what = match read(&p.pieces) {
                        Toast::Empty => "empty",
                        Toast::Other => "other",
                        Toast::Message(_) => "message",
                    };
                    println!("{:.2} {what}, {} pieces, {:.0?}", since.elapsed().as_secs_f32(), p.pieces.len(), now.elapsed());
                }
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        drop(t);
    }
    /// With a page that looks like a notification, in a browser window called `mybar-test aviso`.
    #[test]
    #[ignore]
    fn what_it_writes() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let eyes = Eyes::new().unwrap();
        let h = {
            unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
                let mut b = [0u16; 200];
                let n = unsafe { GetWindowTextW(h, &mut b) };
                let ours = String::from_utf16_lossy(&b[..n as usize]).starts_with("mybar-test");
                if ours {
                    unsafe { *(l.0 as *mut HWND) = h }
                }
                (!ours).into()
            }
            let mut h = HWND::default();
            let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut h as isize)) };
            h
        };
        let title = || {
            let mut b = [0u16; 200];
            let n = unsafe { GetWindowTextW(h, &mut b) };
            String::from_utf16_lossy(&b[..n as usize])
        };
        let before = crate::wins::foreground();
        for _ in 0..4 {
            println!("{:?}, {} pieces", eyes.message(h), eyes.page(h).unwrap().pieces.len());
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(!eyes.write(h, "19:9_9@unq.gbl.spaces", "no", true).unwrap(), "to somebody else");
        println!("hold {:?}, still in front: {}", eyes.write(h, "19:1a_2b@unq.gbl.spaces", " ", false), before == crate::wins::foreground());
        let t = Instant::now();
        println!("write {:?} in {:.0?}", eyes.write(h, "19:1a_2b@unq.gbl.spaces", "Olá, às nove 👍", true), t.elapsed());
        std::thread::sleep(Duration::from_millis(400));
        println!("{}; still in front: {}", title(), before == crate::wins::foreground());
    }
    /// What each way to hear of messages costs. Says nothing of what it reads.
    /// `cargo test -p mybar-platform --release -- --ignored --nocapture what_it_costs`
    #[test]
    #[ignore]
    fn what_it_costs() {
        let me = std::process::id();
        let secs = 60;
        let idle = |name: &str, was: (f64, usize)| {
            std::thread::sleep(Duration::from_secs(4));
            let a = used(me);
            std::thread::sleep(Duration::from_secs(secs));
            let b = used(me);
            println!("{name}: {:.1} ms of processor in {secs} s, {:+} KB", b.0 - a.0, (b.1 as i64 - was.1 as i64) / 1024);
        };
        idle("nothing", used(me));
        let was = used(me);
        let notes = crate::notify::start(Arc::new(|_| {}));
        idle("notifications of Windows", was);
        drop(notes);
        let was = used(me);
        let teams = start(Arc::new(|_| {}));
        idle("teams, waiting", was);
        drop(teams);
        let Some(h) = toasts().first().copied() else { return println!("no window of Teams") };
        let mut pid = 0;
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            GetWindowThreadProcessId(h, Some(&mut pid));
        }
        let eyes = Eyes::new().unwrap();
        let all = || {
            let mut ids = vec![0u32; 4096];
            let mut n = 0;
            unsafe { EnumProcesses(ids.as_mut_ptr(), 4 * 4096, &mut n).unwrap() };
            ids.truncate(n as usize / 4);
            ids.retain(|p| crate::util::process_path(*p).is_some_and(|x| ["ms-teams", "msedgewebview2"].contains(&crate::util::file_stem(&x).to_lowercase().as_str())));
            ids.iter().map(|p| used(*p)).fold((0.0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
        };
        for reads in [0, 100, 0, 100] {
            let (a, t, ours, mut n) = (all(), Instant::now(), used(me), 0);
            for _ in 0..reads {
                n = eyes.page(h).map_or(0, |p| p.pieces.len());
            }
            let took = t.elapsed();
            std::thread::sleep(Duration::from_secs(10).saturating_sub(took));
            let b = all();
            println!("{reads} reads of {n} pieces: {took:.0?}, ours {:.0} ms, Teams and web views {:.0} ms, {:+} KB", used(me).0 - ours.0, b.0 - a.0, (b.1 as i64 - a.1 as i64) / 1024);
        }
    }

    /// It once stayed out of sight for as long as nothing else woke us, and a call with it. The window here says nothing at all.
    #[test]
    fn what_is_no_message_comes_into_sight_by_itself() {
        use windows::Win32::Graphics::Gdi::{DeleteObject, GetWindowRgn, NULLREGION, RGN_ERROR};
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        // Before anything else here reads it: the other tests that look for windows are run by hand.
        unsafe { std::env::set_var("MYBAR_TOAST_CLASS", "mybar-test-toast") };
        let (tx, rx) = channel();
        std::thread::spawn(move || unsafe {
            let class = w!("mybar-test-toast");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: class, ..Default::default() });
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE;
            let h = CreateWindowExW(ex, class, w!("mybar-test"), WS_POPUP, -3000, -3000, 372, 272, None, None, None, None).unwrap();
            tx.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        let h = HWND(rx.recv().unwrap() as _);
        let veiled = || unsafe {
            let r = CreateRectRgn(0, 0, 0, 0);
            let kind = GetWindowRgn(h, r);
            let _ = DeleteObject(r.into());
            kind != RGN_ERROR && kind == NULLREGION
        };
        let within = |ms: u64, what: &dyn Fn() -> bool| {
            let since = Instant::now();
            while since.elapsed() < Duration::from_millis(ms) && !what() {
                std::thread::sleep(Duration::from_millis(20));
            }
            what()
        };
        let t = start(std::sync::Arc::new(|_| {}));
        t.send(Cmd::Hide(true));
        assert!(within(3000, &veiled), "it waits out of sight");
        for _ in 0..2 {
            // Nothing else happens now that could wake us.
            std::thread::sleep(Duration::from_millis(300));
            let _ = unsafe { ShowWindowAsync(h, SW_SHOWNOACTIVATE) };
            assert!(within(2500, &|| !veiled()), "it has to be seen");
            let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
            assert!(within(2500, &veiled), "ready for the next one");
        }
        drop(t);
        assert!(!veiled());
    }
}
