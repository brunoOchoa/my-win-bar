//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// `(creation_time, kernel + user)` per PID for `top()`.
    per_process: HashMap<u32, (u64, u64)>,
    process_total: u64,
    top_at: Option<Instant>,
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self, disks: bool, disk_activity: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if disks { self::disks() } else { vec![] };
        if disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        Stats { cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: list, down, up }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.process_total = 0;
        self.top_at = None;
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let mut by_exe: HashMap<String, (f32, u64)> = HashMap::new();
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let mut buf = [0u16; 1024];
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let mut len = buf.len() as u32;
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let (created, used) = (ft(a), ft(k) + ft(u));
                    let cpu = process_cpu(self.per_process.get(&pid).copied(), created, used, dt);
                    seen.insert(pid, (created, used));
                    if !exe.is_empty() {
                        let entry = by_exe.entry(exe).or_insert((0.0, 0));
                        entry.0 += cpu;
                        entry.1 += c.PrivateUsage as u64;
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        let mut out: Vec<Process> = by_exe.into_iter().map(|(exe, (cpu, memory))| Process { exe, cpu, memory }).collect();
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn available() -> u64 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    m.ullAvailPhys
}
/// A program that is running, as far as freeing memory goes.
#[derive(Clone, Debug, Default)]
struct Runs {
    pid: u32,
    parent: u32,
    exe: String,
    /// When it was started and how long it has computed, in units of 100 ns.
    times: (u64, u64),
    memory: u64,
}
fn running() -> Vec<Runs> {
    let mut all = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return all };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let mut r = Runs { pid: e.th32ProcessID, parent: e.th32ParentProcessID, exe: crate::util::text(&e.szExeFile).to_lowercase(), ..Default::default() };
            if let Some(p) = (r.pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, r.pid).ok()).flatten() {
                let mut c = PROCESS_MEMORY_COUNTERS::default();
                let _ = GetProcessMemoryInfo(p, &mut c, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
                let (mut a, mut b, mut k, mut u) = Default::default();
                let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                let _ = CloseHandle(p);
                (r.times, r.memory) = ((ft(a), ft(k) + ft(u)), c.WorkingSetSize as u64);
            }
            all.push(r);
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    all
}
/// The programs with a window on the screen, and we ourselves.
fn in_use() -> Vec<u32> {
    unsafe extern "system" fn each(h: HWND, to: LPARAM) -> BOOL {
        unsafe {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && cloaked == 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                (*(to.0 as *mut Vec<u32>)).push(pid);
            }
        }
        true.into()
    }
    let mut v = vec![std::process::id()];
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    }
    v
}
/// Those that can do without their memory for now: big, asleep between the two looks, and no part of a program that is in use.
fn sleepers(before: &[Runs], after: &[Runs], used: &[u32]) -> Vec<u32> {
    const BIG: u64 = 100 << 20;
    /// 20 ms of computing.
    const ASLEEP: u64 = 200_000;
    let find = |pid: u32| after.iter().find(|r| r.pid == pid);
    let names: Vec<&str> = used.iter().filter_map(|p| find(*p)).map(|r| r.exe.as_str()).collect();
    // A page is drawn by a process without a window, started by the one that has it.
    let part = |r: &Runs| {
        let mut at = Some(r);
        for _ in 0..8 {
            let Some(a) = at else { return false };
            if used.contains(&a.pid) || names.contains(&a.exe.as_str()) {
                return true;
            }
            // The number of a parent that is gone may have been given to a younger program.
            at = find(a.parent).filter(|p| p.pid != a.pid && p.times.0 <= a.times.0);
        }
        false
    };
    let asleep = |r: &Runs| before.iter().any(|b| b.pid == r.pid && b.times.0 == r.times.0 && r.times.1.saturating_sub(b.times.1) < ASLEEP);
    after.iter().filter(|r| r.pid > 4 && r.memory >= BIG && asleep(r) && !part(r)).map(|r| r.pid).collect()
}
/// Have big programs that do nothing hand back the memory they hold, and say how much more there is after. To take it from all of them
/// looks better, but then everything stutters when it is used again, because it has to come back from the disk.
pub fn free_up() -> u64 {
    let was = running();
    std::thread::sleep(Duration::from_secs(3));
    let before = available();
    for pid in sleepers(&was, &running(), &in_use()) {
        unsafe {
            if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, pid) {
                let _ = EmptyWorkingSet(p);
                let _ = CloseHandle(p);
            }
        }
    }
    // What was changed counts as free only once Windows has put it away.
    std::thread::sleep(Duration::from_millis(1500));
    available().saturating_sub(before)
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// By hand: it touches every program of the user.
    #[test]
    #[ignore]
    fn memory_can_be_freed() {
        println!("{} MB before, {} MB more", available() >> 20, free_up() >> 20);
    }
    /// By hand, to see whom it would take memory from; it takes none.
    #[test]
    #[ignore]
    fn who_sleeps() {
        let was = running();
        std::thread::sleep(Duration::from_secs(3));
        let now = running();
        let (all, some) = (now.iter().filter(|r| r.memory > 0).count(), sleepers(&was, &now, &in_use()));
        println!("{} of {all}", some.len());
        for r in now.iter().filter(|r| some.contains(&r.pid)) {
            println!("{} {} {} MB", r.pid, r.exe, r.memory >> 20);
        }
    }
    #[test]
    fn only_big_programs_that_sleep_give_memory_back() {
        let run = |pid, parent, exe: &str, mb: u64, cpu| Runs { pid, parent, exe: exe.into(), times: (pid as u64, cpu), memory: mb << 20 };
        let was = [
            run(10, 1, "chat.exe", 300, 0),
            run(11, 10, "page.exe", 500, 0),
            run(12, 1, "chat.exe", 400, 0),
            run(20, 1, "game.exe", 900, 0),
            run(30, 1, "tool.exe", 20, 0),
            run(40, 1, "music.exe", 200, 0),
        ];
        let mut now = was.to_vec();
        now[5].times.1 = 5_000_000;
        // Whatever belongs to the window on the screen is left alone, and so are the small and the busy ones.
        assert_eq!(sleepers(&was, &now, &[10]), [20]);
        assert_eq!(sleepers(&was, &now, &[]), [10, 11, 12, 20]);
        // One that was not there before is just starting.
        now.push(run(50, 1, "new.exe", 800, 0));
        assert_eq!(sleepers(&was, &now, &[10, 20]), [0u32; 0]);
    }
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, (10, 20));
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
