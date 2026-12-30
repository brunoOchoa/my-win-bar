//! Where a window shrinks to, and where it grows from again. Before Windows plays that, it asks whoever listens to the shell
//! where the button of the window is. Explorer answers for its own taskbar; out of sight, it has no place to name, and
//! windows fly to the top of the screen.
//!
//! Windows waits a moment only and then takes a place of its own, so the answer comes from a thread that does nothing else.
//! That thread hears all the rest from the shell too, and passes it on.
use crate::util::{hwnd, id};
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Left, top, right and bottom in pixels of the desktop.
pub type Spot = [i32; 4];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aims {
    pub windows: HashMap<isize, Spot>,
    /// For those that have no button.
    pub rest: Option<Spot>,
}
impl Aims {
    pub fn of(&self, window: isize) -> Option<Spot> {
        self.windows.get(&window).copied().or(self.rest)
    }
}

static AIMS: Mutex<Option<Aims>> = Mutex::new(None);
static HOST: AtomicIsize = AtomicIsize::new(0);
static SHELL: AtomicU32 = AtomicU32::new(0);

pub fn set(a: Aims) {
    *AIMS.lock().unwrap_or_else(|e| e.into_inner()) = Some(a);
}

const GET_MIN_RECT: usize = 5;
/// What the question points to. The documentation shows a `RECT`, but four short numbers are what is read.
#[repr(C)]
struct Question {
    window: HWND,
    place: [i16; 4],
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m != SHELL.load(Relaxed) || m == 0 {
            return DefWindowProcW(h, m, w, l);
        }
        if w.0 != GET_MIN_RECT {
            let _ = PostMessageW(Some(hwnd(HOST.load(Relaxed))), m, w, l);
            return LRESULT(0);
        }
        // Only what Windows itself has sent points to something. A posted message could say anything.
        if l.0 == 0 || InSendMessageEx(None) == ISMEX_NOSEND {
            return LRESULT(0);
        }
        let q = &mut *(l.0 as *mut Question);
        let aims = AIMS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(at) = aims.as_ref().and_then(|a| a.of(id(q.window))) else { return LRESULT(0) };
        q.place = at.map(|v| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
        LRESULT(1)
    }
}

/// Listen to the shell for `host`, which gets everything but the questions.
pub fn listen(host: isize) {
    HOST.store(host, Relaxed);
    crate::util::thread("aim", move || unsafe {
        SHELL.store(RegisterWindowMessageW(w!("SHELLHOOK")), Relaxed);
        let open = || -> Result<HWND> {
            let hi = GetModuleHandleW(None)?;
            let class = w!("MyBarAim");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: class, ..Default::default() });
            CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None)
        };
        let ours = open().is_ok_and(|h| RegisterShellHookWindow(h).as_bool());
        if !ours {
            // Without the answers, but not deaf.
            let _ = RegisterShellHookWindow(hwnd(host));
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_without_a_button_goes_to_the_place_for_the_rest() {
        let mut a = Aims { windows: HashMap::from([(7, [1, 2, 3, 4])]), rest: None };
        assert_eq!((a.of(7), a.of(8)), (Some([1, 2, 3, 4]), None));
        a.rest = Some([5, 6, 7, 8]);
        assert_eq!((a.of(7), a.of(8)), (Some([1, 2, 3, 4]), Some([5, 6, 7, 8])));
    }
}
