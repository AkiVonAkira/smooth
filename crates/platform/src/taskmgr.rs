//! What the task manager asks of Windows: every process with what it takes, what can be done to it, and what starts with
//! Windows.
use crate::counters::Counters;
use crate::programs::{open, throttled};
use crate::stats::{cpu_times, end_one, Ask, Sampler, Stats};
use crate::util::{process_path, reg_bytes, reg_set_bytes, text};
use smooth_core::i18n::tr;
use smooth_core::programs::{file, known, Was};
use smooth_core::stats::{Entry, Instance};
use smooth_core::taskmgr::{approval, approved, apps, App, Load, Place, Proc, Startup, Status, Window};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;

/// What never changes about a process.
struct Known {
    exe: String,
    name: String,
    elevated: bool,
    may_end: bool,
}

/// Reads all processes again and again. Keeps what never changes about each, so that a reading costs little. Stays on the
/// thread that made it.
#[derive(Default)]
pub struct Reader {
    sampler: Sampler,
    lister: crate::wins::Lister,
    known: HashMap<Instance, Known>,
    /// The description of each program, by its path in lower case.
    names: HashMap<String, String>,
    /// Processor time and bytes moved so far, by process, and when and at which time of all processors that was.
    was: HashMap<Instance, (u64, u64)>,
    at: Option<(Instant, u64)>,
    root: String,
    clock: Option<(Counters, (u64, u64))>,
}
/// The path of a process that may not be opened, as those of Windows are for whoever is no administrator.
fn guarded_path(pid: u32) -> Option<String> {
    windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(what: i32, out: *mut NameOf, len: u32, needed: *mut u32) -> NTSTATUS);
    const NAME_OF_PROCESS: i32 = 88;
    #[repr(C)]
    struct NameOf {
        pid: usize,
        len: u16,
        room: u16,
        text: *mut u16,
    }
    let mut b = vec![0u16; 1024];
    let mut q = NameOf { pid: pid as usize, len: 0, room: (b.len() * 2) as u16, text: b.as_mut_ptr() };
    let r = unsafe { NtQuerySystemInformation(NAME_OF_PROCESS, &mut q, size_of::<NameOf>() as u32, &mut 0) };
    let path = String::from_utf16_lossy(b.get(..q.len as usize / 2)?);
    (r == STATUS_SUCCESS && path.contains('\\')).then(|| with_letter(&path))
}
/// `\Device\HarddiskVolume3\Windows\…` as `C:\Windows\…`.
fn with_letter(path: &str) -> String {
    use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
    let on = |letter: char| {
        let mut b = [0u16; 512];
        let n = unsafe { QueryDosDeviceW(&HSTRING::from(format!("{letter}:")), Some(&mut b)) };
        let rest = path.strip_prefix(&text(&b)).filter(|r| n > 0 && r.starts_with('\\'))?;
        Some(format!("{letter}:{rest}"))
    };
    crate::stats::letters().into_iter().find_map(|(letter, _)| on(letter)).unwrap_or_else(|| path.to_string())
}

/// What was read from files and can be given away at once, in bytes. Windows' own task manager calls it "Cached".
/// Windows tells it only together with the part of the cache that is in use.
fn standby(in_use: u64) -> Option<u64> {
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut i = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
    unsafe { GetPerformanceInfo(&mut i, i.cb) }.ok()?;
    Some((i.SystemCache as u64 * i.PageSize as u64).saturating_sub(in_use))
}

/// Longer than that between two readings, and what was counted meanwhile is no longer the present.
const GAP: Duration = Duration::from_secs(5);
impl Reader {
    /// The machine, and every app with its processes. The graphics card is always asked: it tells what each process takes.
    pub fn read(&mut self, ask: &Ask) -> (Stats, Vec<App>) {
        let mut stats = self.sampler.sample(&Ask { gpu: true, ..ask.clone() });
        if let Some((free, cache)) = crate::programs::memory() {
            (stats.mem_used, stats.cache) = (stats.mem_total.saturating_sub(free), standby(cache).unwrap_or(cache));
        }
        // The busiest comes first otherwise, and the graphs would change places.
        stats.gpus.sort_by_key(|g| g.id);
        let procs = self.procs();
        let windows = self.windows();
        if self.root.is_empty() {
            self.root = crate::util::explorer().trim_end_matches("\\explorer.exe").to_string();
        }
        let apps = apps(procs, &windows, &self.root, |pids| self.sampler.gpu(pids));
        (stats, apps)
    }
    /// Nobody looks: lets go of what is held open. The next reading is a first one again.
    pub fn rest(&mut self) {
        self.sampler.rest();
        (self.clock, self.at) = (None, None);
        self.was.clear();
    }
    /// The next reading has nothing to compare with yet.
    pub fn fresh(&self) -> bool {
        self.at.is_none_or(|at| at.0.elapsed() > GAP)
    }
    /// Only the processes, as they are now.
    pub fn procs(&mut self) -> Vec<Proc> {
        let now = Instant::now();
        let (_, total) = cpu_times();
        let entries = self.sampler.processes();
        // A first reading, or one after a pause, has nothing to compare with: everything is 0 then, never a spike.
        let since = self.at.filter(|at| now.saturating_duration_since(at.0) <= GAP).map(|at| (now.saturating_duration_since(at.0).as_secs_f64(), total.saturating_sub(at.1)));
        self.at = Some((now, total));
        if since.is_none() {
            self.clock = None;
        }
        let was = std::mem::take(&mut self.was);
        let mut known = std::mem::take(&mut self.known);
        let mut out = Vec::with_capacity(entries.len());
        for e in entries.into_iter().filter(|e| e.id.pid != 0) {
            let k = known.remove(&e.id).unwrap_or_else(|| self.learn(&e));
            let (cpu, io) = match (since, was.get(&e.id)) {
                (Some((secs, time)), Some(&(used, moved))) if secs > 0.0 && time > 0 => ((e.used.saturating_sub(used) as f64 / time as f64).min(1.0) as f32, e.io.saturating_sub(moved) as f64 / secs),
                _ => (0.0, 0.0),
            };
            self.was.insert(e.id, (e.used, e.io));
            let status = match () {
                _ if e.suspended => Status::Suspended,
                _ if e.priority == 4 && efficient(&e.id) => Status::Efficient,
                _ => Status::Running,
            };
            let load = Load { cpu, memory: e.memory, io, gpu: self.sampler.gpu(&[e.id.pid]) };
            out.push(Proc { id: e.id, parent: e.parent, exe: k.exe.clone(), name: k.name.clone(), load, status, threads: e.threads, handles: e.handles, elevated: k.elevated, may_end: k.may_end });
            self.known.insert(e.id, k);
        }
        out
    }
    fn learn(&mut self, e: &Entry) -> Known {
        let exe = process_path(e.id.pid).filter(|p| !p.is_empty()).or_else(|| guarded_path(e.id.pid)).unwrap_or_else(|| e.name.clone());
        let name = match known(&exe) {
            Some(n) => n.to_string(),
            None if exe.contains('\\') => self.names.entry(exe.to_lowercase()).or_insert_with(|| crate::wins::describe(&exe)).clone(),
            None => file(&exe).trim_end_matches(".exe").to_string(),
        };
        Known { exe, name, elevated: crate::wins::elevated(e.id.pid), may_end: may_end(&e.id) }
    }
    /// The windows the taskbar would show, those of other virtual desktops too.
    fn windows(&mut self) -> Vec<Window> {
        let all = self.lister.list(true).into_iter().filter(|w| w.1.is_none() && w.0.pid != 0);
        let mut out: Vec<Window> = all.map(|(w, _)| Window { pid: w.pid, hung: crate::wins::hung(w.hwnd), title: w.title }).collect();
        // One without a title makes an app of its program, too.
        for h in crate::wins::all().into_iter().map(crate::util::id).filter(|h| crate::wins::stays(*h)) {
            let pid = crate::wins::pid(crate::util::hwnd(h));
            if pid != 0 && !out.iter().any(|w| w.pid == pid) {
                out.push(Window { pid, hung: crate::wins::hung(h), title: crate::wins::title(h) });
            }
        }
        out
    }
    /// The clock of the processor now, in GHz, as the Task Manager shows it.
    pub fn clock(&mut self) -> f32 {
        const PROCESSOR: GUID = GUID::from_u128(0xb4fc721a_0378_476f_89ba_a5a79f810b36);
        // Processor Frequency, % Processor Performance and its base.
        const IDS: [u32; 3] = [17, 24, 25];
        if self.clock.is_none() {
            self.clock = Counters::open(PROCESSOR, "_Total").map(|c| (c, (0, 0)));
        }
        let Some((counters, was)) = &mut self.clock else { return 0.0 };
        let mut now = (0, 0, 0);
        counters.read(IDS, |_, [mhz, done, time]| now = (mhz, done, time));
        let before = std::mem::replace(was, (now.1, now.2));
        // The base has only 32 bits, and starts over.
        let time = (now.2 as u32).wrapping_sub(before.1 as u32);
        let share = if before.0 > 0 && time > 0 { now.1.saturating_sub(before.0) as f64 / time as f64 / 100.0 } else { 1.0 };
        (now.0 as f64 * share / 1000.0) as f32
    }
}

/// Lets nothing be ended that Windows stops without, nor the desktop's own shell, nor this program, nor what we may not.
fn may_end(i: &Instance) -> bool {
    if i.pid <= 4 || i.pid == std::process::id() || crate::wins::is_shell(i.pid) {
        return false;
    }
    let Some(p) = open(i, PROCESS_TERMINATE) else { return false };
    if process_path(i.pid).is_none_or(|p| signs_in(&p)) {
        return false;
    }
    let mut critical = BOOL(1);
    unsafe { IsProcessCritical(p.0, &mut critical) }.is_ok() && !critical.as_bool()
}
/// Windows does not call these two critical, but without one it restarts, and without the other it signs the user out.
fn signs_in(path: &str) -> bool {
    path.is_empty() || ["lsass.exe", "winlogon.exe"].iter().any(|n| file(path).eq_ignore_ascii_case(n))
}
/// An administrator may end what belongs to the accounts of Windows, but only after saying so. Without the rights of one
/// this changes nothing.
pub fn use_all_rights() {
    use windows::Win32::Security::*;
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t).is_err() {
            return;
        }
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        if LookupPrivilegeValueW(None, SE_DEBUG_NAME, &mut p.Privileges[0].Luid).is_ok() {
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let _ = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
        }
        let _ = CloseHandle(t);
    }
}
/// In the efficiency mode: the lowest priority, and Windows told to save power on it.
fn efficient(i: &Instance) -> bool {
    let p = open(i, PROCESS_QUERY_INFORMATION);
    p.and_then(|p| throttled(p.0)).is_some_and(|(mask, state)| mask & state & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0)
}

/// What went wrong, said so that the window can show it.
pub type Done = std::result::Result<(), String>;
fn say(text: &'static str) -> Done {
    Err(tr(text).to_string())
}

/// Ends one process, if it is still the very one.
pub fn end(p: &Proc) -> Done {
    if !p.may_end {
        return say("Windows needs this process, or it is not ours to end");
    }
    if !end_one(&p.id) {
        return say("Windows did not let it end");
    }
    Ok(())
}
/// Ends the processes of an app, but those that may not be ended.
pub fn end_all(procs: &[Proc]) -> Done {
    let all: Vec<&Proc> = procs.iter().filter(|p| p.may_end).collect();
    if all.is_empty() {
        return say("Windows needs this app, or it is not ours to end");
    }
    let left = all.into_iter().filter(|p| !end_one(&p.id)).count();
    if left > 0 {
        return say("Some of its processes did not end");
    }
    Ok(())
}
/// Switches the efficiency mode of these processes on or off. The desktop, this program and what Windows stops without are
/// left as they are: slowed down, they would hold up everything else.
pub fn efficiency(procs: &[Proc], on: bool) -> Done {
    let procs: Vec<&Proc> = procs.iter().filter(|p| p.may_end).collect();
    if procs.is_empty() {
        return say("Windows needs this app, or it is not ours to slow down");
    }
    let mut failed = 0;
    for p in &procs {
        let done = if on {
            crate::programs::slow(p.id).is_some()
        } else {
            crate::programs::back(p.id, Was { priority: NORMAL_PRIORITY_CLASS.0, eco: None });
            open(&p.id, PROCESS_QUERY_INFORMATION).is_some_and(|h| unsafe { GetPriorityClass(h.0) } == NORMAL_PRIORITY_CLASS.0)
        };
        failed += !done as usize;
    }
    match failed {
        0 => Ok(()),
        n if n == procs.len() => say("Windows did not allow it"),
        _ => say("Windows did not allow it for some of its processes"),
    }
}
/// Shows the file in its folder.
pub fn show_file(exe: &str) -> Done {
    if !std::path::Path::new(exe).is_file() {
        return say("Windows does not say where this file is");
    }
    crate::util::reveal(exe);
    Ok(())
}
/// Opens the box of Windows that starts something by its name.
pub fn run_box() -> Done {
    if !crate::util::open("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}") {
        return say("Windows did not open it");
    }
    Ok(())
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
fn keys(place: Place) -> (HKEY, String) {
    let (root, part) = match place {
        Place::UserRun => (HKEY_CURRENT_USER, "Run"),
        Place::MachineRun => (HKEY_LOCAL_MACHINE, "Run"),
        Place::MachineRun32 => (HKEY_LOCAL_MACHINE, "Run32"),
        Place::UserFolder => (HKEY_CURRENT_USER, "StartupFolder"),
        Place::CommonFolder => (HKEY_LOCAL_MACHINE, "StartupFolder"),
    };
    (root, format!(r"{APPROVED}\{part}"))
}
/// Everything that starts when the user signs in, the switched off ones too.
pub fn startup() -> Vec<Startup> {
    let admin = crate::wins::elevated(std::process::id());
    let mut all = vec![];
    for (place, root, key) in [(Place::UserRun, HKEY_CURRENT_USER, RUN), (Place::MachineRun, HKEY_LOCAL_MACHINE, RUN), (Place::MachineRun32, HKEY_LOCAL_MACHINE, RUN32)] {
        let locked = root == HKEY_LOCAL_MACHINE && !admin;
        all.extend(from_run(root, key, &keys(place).1, place, locked));
    }
    use windows::Win32::UI::Shell::{FOLDERID_CommonStartup, FOLDERID_Startup};
    for (place, id) in [(Place::UserFolder, &FOLDERID_Startup), (Place::CommonFolder, &FOLDERID_CommonStartup)] {
        let Some(dir) = crate::apps::known_dir(id) else { continue };
        let (root, approved_at) = keys(place);
        let files = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_file()));
        for f in files.map(|f| f.path()).filter(|p| !p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("desktop.ini"))) {
            let entry = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let command = f.to_string_lossy().into_owned();
            let target = crate::apps::shortcut(&command).program;
            let exe = if target.is_empty() { command.clone() } else { target };
            let name = crate::wins::says(&exe, "FileDescription").unwrap_or_else(|| crate::util::file_stem(&command));
            let on = approved(reg_bytes(root, &approved_at, &entry).as_deref());
            all.push(Startup { place, entry, name, command, exe, on, locked: place == Place::CommonFolder && !admin });
        }
    }
    all
}
fn from_run(root: HKEY, key: &str, approved_at: &str, place: Place, locked: bool) -> Vec<Startup> {
    values(root, key)
        .into_iter()
        .map(|(entry, command)| {
            let exe = smooth_core::removal::split(&command, |p| std::path::Path::new(p).is_file()).0;
            let name = crate::wins::says(&exe, "FileDescription").unwrap_or_else(|| entry.clone());
            let on = approved(reg_bytes(root, approved_at, &entry).as_deref());
            Startup { place, entry, name, command, exe, on, locked }
        })
        .collect()
}
/// The texts in a key by their names, with what they say of the environment filled in.
fn values(root: HKEY, key: &str) -> Vec<(String, String)> {
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(key), None, KEY_READ, &mut k).is_err() {
            return out;
        }
        let (mut name, mut data) = (vec![0u16; 16_384], vec![0u8; 65_536]);
        for i in 0.. {
            let (mut n, mut size, mut kind) = (name.len() as u32, data.len() as u32, 0u32);
            let r = RegEnumValueW(k, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, Some(&mut kind), Some(data.as_mut_ptr()), Some(&mut size));
            if r == ERROR_NO_MORE_ITEMS {
                break;
            }
            if r.is_err() || !(kind == REG_SZ.0 || kind == REG_EXPAND_SZ.0) {
                continue;
            }
            let value = crate::util::utf16(&data[..size as usize]);
            let mut b = vec![0u16; 32_768];
            let value = if ExpandEnvironmentStringsW(&HSTRING::from(&value), Some(&mut b)) > 0 { text(&b) } else { value };
            out.push((String::from_utf16_lossy(&name[..n as usize]), value));
        }
        let _ = RegCloseKey(k);
    }
    out
}
/// Switches an entry on or off, as Task Manager does. Nothing is ever deleted.
pub fn switch(s: &Startup, on: bool) -> Done {
    let (root, key) = keys(s.place);
    approve(root, &key, &s.entry, on)
}
fn approve(root: HKEY, key: &str, entry: &str, on: bool) -> Done {
    let now = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    let now = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
    match reg_set_bytes(root, key, entry, &approval(on, now)) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => say("Changing this takes an administrator"),
        Err(_) => say("Windows did not save it"),
    }
}

/// What the processor is called, and how many logical processors there are.
pub fn processor() -> (String, usize) {
    let name = crate::util::reg_text(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default();
    let logical = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) } as usize;
    (name.trim().to_string(), logical.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    fn busy_child() -> Child {
        let script = "$f = Join-Path $env:TEMP ('smooth-io-' + $PID); $b = New-Object byte[] 1048576; $t = [DateTime]::Now; \
                      while (([DateTime]::Now - $t).TotalSeconds -lt 12) { for ($i = 0; $i -lt 20000; $i++) {}; [IO.File]::WriteAllBytes($f, $b) }; Remove-Item $f";
        let ps = crate::util::system(r"WindowsPowerShell\v1.0\powershell.exe");
        Command::new(ps).args(["-NoProfile", "-NonInteractive", "-Command", script]).stdin(Stdio::null()).stdout(Stdio::null()).spawn().unwrap()
    }
    fn find(all: &[Proc], pid: u32) -> Option<&Proc> {
        all.iter().find(|p| p.id.pid == pid)
    }

    #[test]
    fn every_process_is_read_once_and_new_ones_start_at_nothing() {
        let mut r = Reader::default();
        let first = r.procs();
        assert!(first.len() > 20 && first.iter().all(|p| p.load.cpu == 0.0 && p.load.io == 0.0), "nothing to compare with yet");
        let me = find(&first, std::process::id()).unwrap();
        assert!(me.exe.ends_with(".exe") && me.threads > 0 && me.handles > 0 && me.load.memory > 100_000 && !me.may_end, "{me:?}");
        let mut c = busy_child();
        std::thread::sleep(Duration::from_millis(400));
        let second = r.procs();
        let mut ids: Vec<_> = second.iter().map(|p| p.id).collect();
        ids.sort_by_key(|i| (i.pid, i.started));
        ids.dedup();
        assert_eq!(ids.len(), second.len());
        let child = find(&second, c.id()).unwrap();
        assert_eq!((child.load.cpu, child.load.io), (0.0, 0.0), "new, so no spike");
        assert!(child.may_end && second.iter().map(|p| p.load.cpu).sum::<f32>() < 1.05);
        let apps = apps(second, &[], r"C:\Windows", |_| 0.0);
        assert_eq!(apps.iter().map(|a| a.procs.len()).sum::<usize>(), ids.len());
        c.kill().unwrap();
        c.wait().unwrap();
    }
    #[test]
    fn what_keeps_the_user_signed_in_is_never_ended() {
        assert!(signs_in(r"C:\Windows\System32\lsass.exe") && signs_in(r"C:\WINDOWS\system32\WinLogon.exe") && signs_in(""));
        assert!(!signs_in(r"C:\Windows\System32\wbem\WmiPrvSE.exe"));
    }
    #[test]
    fn a_child_is_ended_and_slowed_down() {
        let mut c = busy_child();
        let id = Instance { pid: c.id(), started: crate::programs::started(c.id()).unwrap() };
        let p = Proc { id, may_end: may_end(&id), ..Default::default() };
        assert!(p.may_end);
        efficiency(std::slice::from_ref(&p), true).unwrap();
        let mut r = Reader::default();
        assert_eq!(find(&r.procs(), c.id()).unwrap().status, Status::Efficient);
        efficiency(std::slice::from_ref(&p), false).unwrap();
        assert_eq!(find(&r.procs(), c.id()).unwrap().status, Status::Running);
        let _ = end(&Proc { id: Instance { started: id.started + 1, ..id }, ..p.clone() });
        assert!(c.try_wait().unwrap().is_none(), "another with the same number is not ended");
        end(&p).unwrap();
        assert!(!c.wait().unwrap().success());
        let me = Instance { pid: std::process::id(), started: crate::programs::started(std::process::id()).unwrap() };
        assert!(!may_end(&me) && end(&Proc { id: me, ..Default::default() }).is_err());
    }
    #[test]
    fn a_startup_entry_is_switched_without_being_deleted() {
        const AT: &str = r"Software\SmoothTest";
        let (run, approved_at) = (format!(r"{AT}\Run"), format!(r"{AT}\StartupApproved\Run"));
        crate::util::reg_set_text(HKEY_CURRENT_USER, &run, "Made up", r"%SystemRoot%\System32\notepad.exe /a").unwrap();
        let list = || from_run(HKEY_CURRENT_USER, &run, &approved_at, Place::UserRun, false);
        let one = list().pop().unwrap();
        assert_eq!((one.entry.as_str(), one.on), ("Made up", true));
        assert!(one.command.to_lowercase().ends_with(r"\system32\notepad.exe /a") && !one.command.contains('%'), "{}", one.command);
        assert!(one.exe.to_lowercase().ends_with(r"\system32\notepad.exe"), "{}", one.exe);
        approve(HKEY_CURRENT_USER, &approved_at, "Made up", false).unwrap();
        assert!(!list()[0].on);
        assert_eq!(reg_bytes(HKEY_CURRENT_USER, &approved_at, "Made up").unwrap()[0], 3);
        approve(HKEY_CURRENT_USER, &approved_at, "Made up", true).unwrap();
        assert!(list()[0].on && list().len() == 1);
        crate::util::reg_delete_tree(HKEY_CURRENT_USER, AT);
        assert!(list().is_empty());
    }
    #[test]
    fn the_processor_is_named_and_counted() {
        let (name, logical) = processor();
        let mut r = Reader::default();
        r.clock();
        std::thread::sleep(Duration::from_millis(500));
        let clock = r.clock();
        println!("{name}, {logical} logical, {clock:.2} GHz");
        assert!(!name.is_empty() && logical >= 1 && (0.2..10.0).contains(&clock), "{name} {logical} {clock}");
    }
    #[test]
    fn a_path_is_known_without_opening_the_process() {
        let me = std::process::id();
        let (asked, opened) = (guarded_path(me).unwrap(), process_path(me).unwrap());
        assert!(asked.eq_ignore_ascii_case(&opened), "{asked} and {opened}");
        // Nobody may open those of Windows without rights, but where they are is no secret.
        let all = Reader::default().procs();
        let of = |name: &str| all.iter().find(|p| p.exe.to_lowercase().ends_with(name)).map(|p| p.exe.to_lowercase());
        assert!(of("\\system32\\services.exe").is_some_and(|p| p[1..].starts_with(":\\windows\\")), "{:?}", of("services.exe"));
    }
    #[test]
    #[ignore = "measures this computer"]
    fn what_a_reading_costs() {
        let mut r = Reader::default();
        for _ in 0..6 {
            let t = Instant::now();
            let (_, apps) = r.read(&Ask::default());
            let n: usize = apps.iter().map(|a| a.procs.len()).sum();
            let all = t.elapsed();
            let t = Instant::now();
            r.sampler.sample(&Ask { gpu: true, ..Default::default() });
            let (stats, t) = (t.elapsed(), Instant::now());
            let procs = r.procs();
            let (list, t) = (t.elapsed(), Instant::now());
            let windows = r.windows();
            let (shown, t) = (t.elapsed(), Instant::now());
            super::apps(procs, &windows, r"C:\Windows", |pids| r.sampler.gpu(pids));
            println!("{all:?} for {n} processes in {} apps: machine {stats:?}, processes {list:?}, windows {shown:?}, apps {:?}", apps.len(), t.elapsed());
            let mut busy: Vec<_> = apps.iter().flat_map(|a| a.procs.iter()).filter(|p| p.load.gpu > 0.0).map(|p| (p.id.pid, (p.load.gpu * 1000.0).round() / 10.0)).collect();
            busy.sort_by(|a, b| b.1.total_cmp(&a.1));
            println!("graphics card by process: {:?}", &busy[..busy.len().min(4)]);
            std::thread::sleep(Duration::from_millis(1000));
        }
    }
    /// Our numbers for a busy child beside those of the performance counters, which Windows counts in another way.
    #[test]
    #[ignore = "measures this computer"]
    fn the_numbers_are_those_windows_has() {
        let mut c = busy_child();
        let pid = c.id();
        let mut r = Reader::default();
        r.procs();
        std::thread::sleep(Duration::from_secs(2));
        let script = format!(
            "$p = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object IDProcess -eq {pid}; \
             $c = Get-Counter -SampleInterval 1 -MaxSamples 6 ('\\Process(' + $p.Name + ')\\% Processor Time'), ('\\Process(' + $p.Name + ')\\Working Set - Private'), ('\\Process(' + $p.Name + ')\\IO Data Bytes/sec'), ('\\Process(' + $p.Name + ')\\IO Other Bytes/sec'); \
             foreach ($s in $c) {{ ($s.CounterSamples | ForEach-Object {{ [math]::Round($_.CookedValue, 1) }}) -join ' ' }}"
        );
        let ps = crate::util::system(r"WindowsPowerShell\v1.0\powershell.exe");
        let theirs = std::thread::spawn(move || Command::new(ps).args(["-NoProfile", "-NonInteractive", "-Command", &script]).output().unwrap());
        let logical = processor().1 as f32;
        for _ in 0..8 {
            std::thread::sleep(Duration::from_secs(1));
            let p = r.procs().into_iter().find(|p| p.id.pid == pid).unwrap();
            println!("ours: cpu {:.1} % of all = {:.1} % of one, private {:.1} MB, io {:.1} MB/s", p.load.cpu * 100.0, p.load.cpu * 100.0 * logical, p.load.memory as f64 / 1e6, p.load.io / 1e6);
        }
        let out = theirs.join().unwrap();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let v: Vec<f64> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
            if let [cpu, private, data, other] = v[..] {
                println!("Windows: cpu {:.1} % of all = {cpu:.1} % of one, private {:.1} MB, io {:.1} MB/s", cpu / logical as f64, private / 1e6, (data + other) / 1e6);
            }
        }
        eprintln!("{}", String::from_utf8_lossy(&out.stderr));
        c.kill().unwrap();
        c.wait().unwrap();
    }
}
