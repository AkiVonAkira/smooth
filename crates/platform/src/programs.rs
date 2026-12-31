//! What the lists of programs need from Windows besides the list itself: where the memory went, what a process does for its program,
//! and how to slow one down. Asked only while such a panel is open.
use smooth_core::programs::{Kind, Slowed, Was};
use smooth_core::stats::Instance;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Threading::*;

/// How much memory is free, and how much holds files that were read, in bytes. The panel and the Task Manager count alike.
pub fn memory() -> Option<(u64, u64)> {
    windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(what: i32, out: *mut u32, len: u32, needed: *mut u32) -> NTSTATUS);
    const PERFORMANCE: i32 = 2;
    // `AvailablePages` and `ResidentSystemCachePage`, at 44 and 164 bytes.
    const FREE: usize = 11;
    const CACHE: usize = 41;
    const PAGE: u64 = 4096;
    let (mut b, mut n) = ([0u32; 256], 0);
    let r = unsafe { NtQuerySystemInformation(PERFORMANCE, b.as_mut_ptr(), size_of_val(&b) as u32, &mut n) };
    (r == STATUS_SUCCESS && n as usize >= (CACHE + 1) * 4).then(|| (b[FREE] as u64 * PAGE, b[CACHE] as u64 * PAGE))
}

pub(crate) struct Open(pub HANDLE);
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// The very process that was in the list, not another one that has its number now.
pub(crate) fn open(i: &Instance, access: PROCESS_ACCESS_RIGHTS) -> Option<Open> {
    unsafe {
        let p = Open(OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, false, i.pid).ok()?);
        (since(p.0)? == i.started).then_some(p)
    }
}
fn since(p: HANDLE) -> Option<u64> {
    let (mut from, mut to, mut kernel, mut user) = Default::default();
    unsafe { GetProcessTimes(p, &mut from, &mut to, &mut kernel, &mut user) }.ok()?;
    Some((from.dwHighDateTime as u64) << 32 | from.dwLowDateTime as u64)
}
/// When the process with this number was started, as the lists tell it.
pub fn started(pid: u32) -> Option<u64> {
    let p = Open(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    since(p.0)
}
/// Who a process runs for, or how much it may do. The answer points into itself, so it must never move.
struct Token(Box<[u64; 16]>);
impl Token {
    fn of(p: HANDLE, what: TOKEN_INFORMATION_CLASS) -> Option<Token> {
        let mut t = HANDLE::default();
        unsafe { OpenProcessToken(p, TOKEN_QUERY, &mut t) }.ok()?;
        let (t, mut b) = (Open(t), Box::new([0u64; 16]));
        unsafe { GetTokenInformation(t.0, what, Some(b.as_mut_ptr() as _), size_of_val(&*b) as u32, &mut 0) }.ok()?;
        Some(Token(b))
    }
    /// Both kinds of answer begin with one.
    fn sid(&self) -> PSID {
        unsafe { (*(self.0.as_ptr() as *const SID_AND_ATTRIBUTES)).Sid }
    }
}
pub(crate) fn ours(p: HANDLE) -> bool {
    match (Token::of(p, TokenUser), Token::of(unsafe { GetCurrentProcess() }, TokenUser)) {
        (Some(a), Some(b)) => unsafe { EqualSid(a.sid(), b.sid()) }.is_ok(),
        _ => false,
    }
}
/// How much a process may do: more for an administrator, less for what is shut in.
pub(crate) fn level(p: HANDLE) -> Option<u32> {
    let t = Token::of(p, TokenIntegrityLevel)?;
    unsafe {
        let last = (*GetSidSubAuthorityCount(t.sid())).checked_sub(1)?;
        Some(*GetSidSubAuthority(t.sid(), last as u32))
    }
}
/// Hands the command line of a process to `use_it`, and wipes it before this returns.
pub(crate) fn command<R>(p: &Open, use_it: impl FnOnce(&[u16]) -> R) -> Option<R> {
    windows_core::link!("ntdll.dll" "system" fn NtQueryInformationProcess(process: HANDLE, what: i32, out: *mut u64, len: u32, needed: *mut u32) -> NTSTATUS);
    const COMMAND_LINE: i32 = 60;
    // No command line is longer than 32767 letters.
    let (mut b, mut n) = (vec![0u64; 8200], 0);
    let r = unsafe { NtQueryInformationProcess(p.0, COMMAND_LINE, b.as_mut_ptr(), (b.len() * 8) as u32, &mut n) };
    let mut out = None;
    if r == STATUS_SUCCESS {
        // Its length in bytes, and where in the answer it is.
        let (len, from) = ((b[0] & 0xFFFF) as usize / 2, (b[1] as usize).wrapping_sub(b.as_ptr() as usize) / 2);
        let all = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u16, b.len() * 4) };
        out = from.checked_add(len).and_then(|to| all.get(from..to)).map(use_it);
    }
    b.fill(0);
    std::hint::black_box(&b);
    out
}
pub fn kind(i: &Instance, exe: &str) -> Kind {
    let p = open(i, PROCESS_ACCESS_RIGHTS(0)).filter(|p| ours(p.0));
    p.and_then(|p| command(&p, |line| smooth_core::programs::kind(line, exe))).unwrap_or(Kind::Main)
}

/// Lets a process take its time, as the efficiency mode of the Task Manager does. Returns how it was before.
pub fn slow(i: Instance) -> Option<Was> {
    let p = open(&i, PROCESS_SET_INFORMATION)?;
    unsafe {
        let was = Was { priority: GetPriorityClass(p.0), eco: throttled(p.0) };
        if was.priority == 0 || SetPriorityClass(p.0, IDLE_PRIORITY_CLASS).is_err() {
            return None;
        }
        const SPEED: u32 = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        throttle(p.0, was.eco.map_or((SPEED, SPEED), |(mask, state)| (mask | SPEED, state | SPEED)));
        Some(was)
    }
}
pub fn back(i: Instance, was: Was) {
    if let Some(p) = open(&i, PROCESS_SET_INFORMATION) {
        // Without a mask Windows decides, as it does for those that never said anything.
        throttle(p.0, was.eco.unwrap_or_default());
        let _ = unsafe { SetPriorityClass(p.0, PROCESS_CREATION_FLAGS(was.priority)) };
    }
}
pub(crate) fn throttled(p: HANDLE) -> Option<(u32, u32)> {
    let mut how = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
    unsafe { GetProcessInformation(p, ProcessPowerThrottling, &mut how as *mut _ as _, size_of_val(&how) as u32) }.ok()?;
    Some((how.ControlMask, how.StateMask))
}
fn throttle(p: HANDLE, (mask, state): (u32, u32)) {
    let how = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: mask, StateMask: state };
    // Before Windows 11 there is only the priority.
    let _ = unsafe { SetProcessInformation(p, ProcessPowerThrottling, &how as *const _ as _, size_of_val(&how) as u32) };
}
const _: () = assert!(Slowed::IDLE == IDLE_PRIORITY_CLASS.0);

/// Whether all of them have ended by then.
pub fn ended(all: &[Instance], within: Duration) -> bool {
    let until = Instant::now() + within;
    all.iter().all(|i| {
        let Some(p) = open(i, PROCESS_SYNCHRONIZE) else { return true };
        let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
        unsafe { WaitForSingleObject(p.0, left) == WAIT_OBJECT_0 }
    })
}

/// The option that starts this program only to do what `empty_cache` does.
pub const GIVE_BACK: &str = "--give-back";
/// Ask Windows to let go of the files it keeps in memory. That takes an administrator, so Windows asks first, and a copy of
/// this program does it. Comes back when that is done or was refused.
pub fn give_back() {
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let Ok(own) = std::env::current_exe() else { return };
    let (own, option) = (HSTRING::from(own.as_os_str()), HSTRING::from(GIVE_BACK));
    unsafe {
        // Without a window of ours the question would wait minimized.
        let owner = GetForegroundWindow();
        let mut how = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
            hwnd: if crate::wins::pid(owner) == GetCurrentProcessId() { owner } else { HWND::default() },
            lpVerb: w!("runas"),
            lpFile: PCWSTR(own.as_ptr()),
            lpParameters: PCWSTR(option.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        if ShellExecuteExW(&mut how).is_ok() && !how.hProcess.is_invalid() {
            let p = Open(how.hProcess);
            WaitForSingleObject(p.0, 20_000);
        }
    }
}
/// Does it. Needs an administrator.
pub fn empty_cache() -> Result<()> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t)?;
        let t = Open(t);
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        LookupPrivilegeValueW(None, SE_INCREASE_QUOTA_NAME, &mut p.Privileges[0].Luid)?;
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        AdjustTokenPrivileges(t.0, false, Some(&p), 0, None, None)?;
        // Both ends at the most there can be mean: empty it now, and set no limit.
        windows::Win32::System::Memory::SetSystemFileCacheSize(usize::MAX, usize::MAX, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn started(child: &std::process::Child) -> Instance {
        Instance { pid: child.id(), started: super::started(child.id()).unwrap() }
    }
    fn child(args: &[&str]) -> std::process::Child {
        std::process::Command::new(crate::util::system("ping.exe")).args(["-n", "30", "127.0.0.1"]).args(args).stdout(std::process::Stdio::null()).spawn().unwrap()
    }
    #[test]
    fn free_memory_is_what_windows_says_elsewhere() {
        use windows::Win32::System::SystemInformation::*;
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe { GlobalMemoryStatusEx(&mut m) }.unwrap();
        let (free, cache) = memory().unwrap();
        assert!(free.abs_diff(m.ullAvailPhys) < 1 << 30, "{free} and {}", m.ullAvailPhys);
        assert!(cache > 0 && cache + free <= m.ullTotalPhys, "{cache}");
    }
    #[test]
    fn slowed_down_and_back_again() {
        let mut c = child(&[]);
        let i = started(&c);
        let now = || unsafe { GetPriorityClass(open(&i, PROCESS_ACCESS_RIGHTS(0)).unwrap().0) };
        let before = now();
        assert_eq!(slow(Instance { started: i.started + 1, ..i }), None, "another one with the same number");
        let eco = || throttled(open(&i, PROCESS_SET_INFORMATION).unwrap().0);
        // It has said itself that it wants to be fast. Where Windows knows no such thing, the priority is all there is.
        throttle(open(&i, PROCESS_SET_INFORMATION).unwrap().0, (PROCESS_POWER_THROTTLING_EXECUTION_SPEED, 0));
        let said = eco();
        assert_eq!((slow(i), now()), (Some(Was { priority: before, eco: said }), Slowed::IDLE));
        assert_eq!(eco(), said.map(|s| (s.0, PROCESS_POWER_THROTTLING_EXECUTION_SPEED)));
        back(i, Was { priority: before, eco: said });
        assert_eq!((now(), eco()), (before, said));
        assert!(!ended(&[i], Duration::from_millis(20)));
        c.kill().unwrap();
        assert!(ended(&[i], Duration::from_secs(5)));
        c.wait().unwrap();
    }
    #[test]
    fn who_a_process_runs_for_stays_readable_where_it_is_moved() {
        let own = unsafe { GetCurrentProcess() };
        let all: Vec<Token> = (0..8).filter_map(|_| Token::of(own, TokenUser)).collect();
        for t in all.iter().rev() {
            let (from, at) = (t.0.as_ptr() as usize, t.sid().0 as usize);
            assert!((from..from + 128).contains(&at), "the number is in the answer that was kept");
        }
        assert!(ours(own) && level(own).is_some_and(|l| l > 0));
    }
    #[test]
    fn a_process_of_the_user_says_what_it_is() {
        let own = std::process::Command::new(crate::util::system("cmd.exe")).args(["/c", "ping -n 30 127.0.0.1 >nul", "--type=renderer"]).spawn();
        let mut c = own.unwrap();
        assert_eq!((kind(&started(&c), "chrome.exe"), kind(&started(&c), "app.exe")), (Kind::Tabs, Kind::Windows));
        c.kill().unwrap();
        c.wait().unwrap();
    }
}
