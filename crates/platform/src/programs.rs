//! What the lists of programs need from Windows besides the list itself: where the memory went, what a process does for its program,
//! and how to slow one down. Asked only while such a panel is open.
use smooth_core::programs::{Kind, Slowed};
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

struct Open(HANDLE);
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// The very process that was in the list, not another one that has its number now.
fn open(i: &Instance, access: PROCESS_ACCESS_RIGHTS) -> Option<Open> {
    unsafe {
        let p = Open(OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, false, i.pid).ok()?);
        let (mut from, mut to, mut kernel, mut user) = Default::default();
        GetProcessTimes(p.0, &mut from, &mut to, &mut kernel, &mut user).ok()?;
        ((from.dwHighDateTime as u64) << 32 | from.dwLowDateTime as u64 == i.started).then_some(p)
    }
}
/// Who a process runs for, as Windows writes it into memory.
fn user(p: HANDLE) -> Option<[u64; 16]> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?;
        let t = Open(t);
        let mut b = [0u64; 16];
        GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut 0).ok()?;
        Some(b)
    }
}
fn ours(p: HANDLE) -> bool {
    let sid = |b: &[u64; 16]| unsafe { (*(b.as_ptr() as *const TOKEN_USER)).User.Sid };
    // The number is part of the answer, so both have to stay where they are.
    match (user(p), user(unsafe { GetCurrentProcess() })) {
        (Some(a), Some(b)) => unsafe { EqualSid(sid(&a), sid(&b)) }.is_ok(),
        _ => false,
    }
}
/// What a process of the user does for its program. The command line it is read from is wiped before this returns.
pub fn kind(i: &Instance, exe: &str) -> Kind {
    windows_core::link!("ntdll.dll" "system" fn NtQueryInformationProcess(process: HANDLE, what: i32, out: *mut u64, len: u32, needed: *mut u32) -> NTSTATUS);
    const COMMAND_LINE: i32 = 60;
    let Some(p) = open(i, PROCESS_ACCESS_RIGHTS(0)).filter(|p| ours(p.0)) else { return Kind::Main };
    // No command line is longer than 32767 letters.
    let (mut b, mut n) = (vec![0u64; 8200], 0);
    let r = unsafe { NtQueryInformationProcess(p.0, COMMAND_LINE, b.as_mut_ptr(), (b.len() * 8) as u32, &mut n) };
    let mut kind = Kind::Main;
    if r == STATUS_SUCCESS {
        // Its length in bytes, and where in the answer it is.
        let (len, from) = ((b[0] & 0xFFFF) as usize / 2, (b[1] as usize).wrapping_sub(b.as_ptr() as usize) / 2);
        let all = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u16, b.len() * 4) };
        kind = from.checked_add(len).and_then(|to| all.get(from..to)).map_or(kind, |line| smooth_core::programs::kind(line, exe));
    }
    b.fill(0);
    std::hint::black_box(&b);
    kind
}

/// Lets a process take its time, as the efficiency mode of the Task Manager does. Returns how important it was before.
pub fn slow(i: Instance) -> Option<u32> {
    let p = open(&i, PROCESS_SET_INFORMATION)?;
    unsafe {
        let was = GetPriorityClass(p.0);
        if was == 0 || SetPriorityClass(p.0, IDLE_PRIORITY_CLASS).is_err() {
            return None;
        }
        throttle(p.0, true);
        Some(was)
    }
}
/// The way it was.
pub fn back(i: Instance, was: u32) {
    if let Some(p) = open(&i, PROCESS_SET_INFORMATION) {
        throttle(p.0, false);
        let _ = unsafe { SetPriorityClass(p.0, PROCESS_CREATION_FLAGS(was)) };
    }
}
fn throttle(p: HANDLE, on: bool) {
    // Without the mask Windows decides again.
    let bits = if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 };
    let how = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: bits, StateMask: bits };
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
        use std::os::windows::io::AsRawHandle;
        let (mut from, mut b, mut c, mut d) = Default::default();
        unsafe { GetProcessTimes(HANDLE(child.as_raw_handle()), &mut from, &mut b, &mut c, &mut d) }.unwrap();
        Instance { pid: child.id(), started: (from.dwHighDateTime as u64) << 32 | from.dwLowDateTime as u64 }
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
        assert_eq!((slow(i), now()), (Some(before), Slowed::IDLE));
        back(i, before);
        assert_eq!(now(), before);
        assert!(!ended(&[i], Duration::from_millis(20)));
        c.kill().unwrap();
        assert!(ended(&[i], Duration::from_secs(5)));
        c.wait().unwrap();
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
