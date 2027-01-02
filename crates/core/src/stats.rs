//! Which programs take the most: helpers are counted to the app they work for.
use std::collections::{HashMap, HashSet};

/// A process. Its number alone may soon belong to another one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Instance {
    pub pid: u32,
    /// When it was started; 0 if nobody knows.
    pub started: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetApp {
    pub exe: String,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    pub connections: u32,
}
/// The busiest first, then who has the most connections.
pub fn by_traffic(apps: &mut [NetApp]) {
    apps.sort_by(|a, b| (b.down + b.up).total_cmp(&(a.down + a.up)).then(b.connections.cmp(&a.connections)).then_with(|| a.exe.cmp(&b.exe)));
}

/// A program and all that works for it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Process {
    /// Its path, or only its name when Windows does not tell more.
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
    pub gpu: f32,
    /// Its own processes come before those of its helpers.
    pub all: Vec<Instance>,
    /// One of them has a window.
    pub window: bool,
    /// T3's server and what runs below it: counted in, but never ended, and how much memory stays with them.
    pub server: Vec<Instance>,
    pub kept: u64,
    /// It runs as administrator, or Windows does not say.
    pub elevated: bool,
    /// What it is made of, while its row is open.
    pub parts: Vec<crate::programs::Part>,
    /// It has ended, and only its row is still there because somebody points at the list.
    pub gone: bool,
}
impl Process {
    /// How much memory there is again without it.
    pub fn back(&self) -> u64 {
        self.memory.saturating_sub(self.kept)
    }
    pub fn count(&self) -> usize {
        self.all.len() + self.server.len()
    }
}
/// What programs can take a lot of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Memory,
    Cpu,
    Gpu,
}
impl By {
    /// Who comes first, by memory, load of the processor and of the graphics card.
    pub fn order(self, a: (u64, f32, f32), b: (u64, f32, f32)) -> std::cmp::Ordering {
        let first = match self {
            By::Memory => std::cmp::Ordering::Equal,
            By::Cpu => b.1.total_cmp(&a.1),
            By::Gpu => b.2.total_cmp(&a.2),
        };
        first.then(b.0.cmp(&a.0))
    }
}
#[derive(Debug, PartialEq)]
pub struct Sample {
    pub id: Instance,
    pub parent: u32,
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

/// One process in the list Windows makes of all of them.
#[derive(Debug, Default, PartialEq)]
pub struct Entry {
    pub id: Instance,
    pub parent: u32,
    pub name: String,
    /// What it has in memory for itself alone, as the Task Manager counts it.
    pub memory: u64,
    /// Processor time so far, in units of 100 ns.
    pub used: u64,
    pub threads: u32,
    pub handles: u32,
    /// Bytes read, written and moved otherwise so far.
    pub io: u64,
    /// The base priority: 4 for the lowest class, as the efficiency mode sets it.
    pub priority: u32,
    /// All its threads wait because they were suspended.
    pub suspended: bool,
}
/// The answer of `NtQuerySystemInformation` for the processes (64 bits). `base`: where it was in memory, for the names
/// are given as addresses in it.
pub fn entries(b: &[u8], base: usize) -> Vec<Entry> {
    fn number(b: &[u8], at: usize) -> Option<u64> {
        Some(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
    }
    let one = |e: &[u8]| {
        let at = (number(e, 64)? as usize).checked_sub(base);
        let text = at.and_then(|at| b.get(at..at + (number(e, 56)? & 0xFFFF) as usize)).unwrap_or(&[]);
        let name = String::from_utf16_lossy(&text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
        let id = Instance { pid: number(e, 80)? as u32, started: number(e, 32)? };
        let threads = (number(e, 0)? >> 32) as u32;
        // Its threads follow it, 80 bytes each: waiting (5) for the reason that they are suspended (5).
        let held = |i: usize| number(e, 256 + i * 80 + 64).is_some_and(|v| v >> 32 == 5 && number(e, 256 + i * 80 + 72).is_some_and(|r| r as u32 == 5));
        let suspended = threads > 0 && (0..threads as usize).all(held);
        let io = number(e, 232)? + number(e, 240)? + number(e, 248)?;
        let (priority, handles) = (number(e, 72)? as u32, number(e, 96)? as u32);
        let entry = Entry { id, parent: number(e, 88)? as u32, name, memory: number(e, 8)?, used: number(e, 40)? + number(e, 48)?, threads, handles, io, priority, suspended };
        Some((number(e, 0)? as u32 as usize, entry))
    };
    let (mut out, mut at) = (vec![], 0);
    while let Some((next, e)) = b.get(at..).and_then(one) {
        out.push(e);
        if next == 0 {
            break;
        }
        at += next;
    }
    out
}

fn name(exe: &str) -> &str {
    exe.rsplit(['\\', '/']).next().unwrap_or(exe)
}
/// What starts programs that have nothing to do with it. Our own bar does, too.
pub(crate) fn launcher(exe: &str) -> bool {
    const ALL: [&str; 14] = [
        "explorer.exe",
        "services.exe",
        "svchost.exe",
        "wininit.exe",
        "winlogon.exe",
        "userinit.exe",
        "smss.exe",
        "csrss.exe",
        "sihost.exe",
        "runtimebroker.exe",
        "dllhost.exe",
        "taskhostw.exe",
        "system",
        "smooth.exe",
    ];
    ALL.iter().any(|l| name(exe).eq_ignore_ascii_case(l))
}
/// The process that started this one, if it is one of its program.
pub(crate) fn parent<'a>(s: &'a Sample, all: &HashMap<u32, &'a Sample>) -> Option<&'a Sample> {
    // The number of one that is gone may belong to a newer process.
    let older = |p: &&&Sample| s.id.started != 0 && p.id.started != 0 && p.id.started <= s.id.started && !launcher(&p.exe);
    all.get(&s.parent).filter(older).copied()
}
fn dir(exe: &str) -> Option<&str> {
    exe.rsplit_once(['\\', '/']).map(|(d, _)| d)
}
fn same_dir(a: &str, b: &str) -> bool {
    matches!((dir(a), dir(b)), (Some(da), Some(db)) if da.eq_ignore_ascii_case(db))
}
/// Third-party launchers and terminals whose children in another directory are independent apps.
fn app_launcher(exe: &str) -> bool {
    const ALL: [&str; 17] = [
        "listary.exe",
        "powertoys.powerlauncher.exe",
        "flow.launcher.exe",
        "everything.exe",
        "fluentsearch.exe",
        "keypirinha.exe",
        "keypirinha-x64.exe",
        "ueli.exe",
        "wox.exe",
        "launchy.exe",
        "windowsterminal.exe",
        "wt.exe",
        "openconsole.exe",
        "wezterm-gui.exe",
        "alacritty.exe",
        "tabby.exe",
        "mintty.exe",
    ];
    ALL.iter().any(|l| name(exe).eq_ignore_ascii_case(l))
}
/// User shells that commonly launch unrelated apps. `cmd.exe` stays out so scripted helpers still fold into their app.
fn interactive_shell(exe: &str) -> bool {
    const ALL: [&str; 6] = ["pwsh.exe", "powershell.exe", "bash.exe", "zsh.exe", "fish.exe", "nu.exe"];
    ALL.iter().any(|l| name(exe).eq_ignore_ascii_case(l))
}
/// The process this one works for, or itself.
pub(crate) fn owner<'a>(s: &'a Sample, all: &HashMap<u32, &'a Sample>, windows: &HashSet<u32>) -> &'a Sample {
    // `real`: the last one on the way that does not only run others.
    let (mut now, mut real) = (s, s);
    // Whoever takes more steps than there are processes goes in circles.
    for _ in all {
        // A window of its own makes it an app, no matter who started it.
        if windows.contains(&now.id.pid) || launcher(&now.exe) {
            return now;
        }
        if !crate::programs::host(&now.exe) {
            real = now;
        }
        // Do not attribute across third-party launchers or interactive shells into another directory.
        let allowed = |p: &&Sample| {
            let across_boundary = app_launcher(&p.exe) || interactive_shell(&p.exe) || interactive_shell(&now.exe);
            !across_boundary || same_dir(&now.exe, &p.exe)
        };
        match parent(now, all).filter(allowed) {
            Some(p) => now = p,
            None => return real,
        }
    }
    s
}

/// The `n` programs that take the most. `gpu`: what some processes ask of the graphics card together.
pub fn top(samples: &[Sample], windows: &HashSet<u32>, n: usize, by: By, gpu: impl Fn(&[Instance]) -> f32) -> Vec<Process> {
    let family = crate::programs::Family::new(samples, windows);
    let mut apps: HashMap<String, Process> = HashMap::new();
    for s in samples.iter().filter(|s| !crate::programs::system(&s.exe)) {
        let own = family.owner(s);
        let app = apps.entry(own.exe.to_lowercase()).or_insert_with(|| Process { exe: own.exe.clone(), ..Default::default() });
        app.cpu += s.cpu;
        app.memory += s.memory;
        if family.served(s).is_some() {
            app.kept += s.memory;
            app.server.push(s.id);
            continue;
        }
        app.window |= windows.contains(&s.id.pid);
        let at = if own.id == s.id { 0 } else { app.all.len() };
        app.all.insert(at, s.id);
    }
    let mut out: Vec<_> = apps.into_values().collect();
    if by == By::Gpu {
        out.iter_mut().for_each(|p| p.gpu = gpu(&[&p.all[..], &p.server].concat()));
        out.retain(|p| p.gpu > 0.0);
    }
    out.sort_by(|a, b| by.order((a.memory, a.cpu, a.gpu), (b.memory, b.cpu, b.gpu)).then_with(|| a.exe.cmp(&b.exe)));
    out.truncate(n);
    out
}

/// Whether one of these lists may offer to end it: neither the bar nor the desktop, and of what belongs to Windows only
/// what somebody opened. `windows`: its folder; `own`: our own program.
pub fn may_end(p: &Process, windows: &str, own: &str) -> bool {
    let (exe, windows) = (p.exe.to_lowercase(), windows.to_lowercase());
    let desktop = ["explorer.exe", "applicationframehost.exe", "shellexperiencehost.exe", "startmenuexperiencehost.exe"].contains(&name(&exe));
    // One without a path cannot be opened, let alone ended.
    exe.contains('\\') && !desktop && !crate::programs::t3_server(&exe) && !name(&exe).eq_ignore_ascii_case(name(own)) && (p.window || !exe.starts_with(&windows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_uses_the_network_most_comes_first() {
        let app = |exe: &str, down: f64, connections| NetApp { exe: exe.into(), down, up: 0.0, connections };
        let mut all = [app("a", 0.0, 2), app("busy", 150.0, 1), app("b", 0.0, 5)];
        by_traffic(&mut all);
        assert_eq!(all.map(|a| a.exe), ["busy", "b", "a"]);
    }
    fn sample(pid: u32, parent: u32, exe: &str, cpu: f32, memory: u64) -> Sample {
        Sample { id: Instance { pid, started: pid as u64 }, parent, exe: exe.into(), cpu, memory }
    }
    /// Names, loads and memory of the programs, the hungriest first.
    fn list<const N: usize>(all: [Sample; N], windows: &[u32]) -> Vec<(String, f32, u64)> {
        let v = top(&all, &windows.iter().copied().collect(), 9, By::Cpu, |_| 0.0);
        assert_eq!(v.iter().map(|p| p.all.len()).sum::<usize>(), N, "each process counts once");
        v.into_iter().map(|p| (p.exe, p.cpu, p.memory)).collect()
    }
    fn is(exe: &str, cpu: f32, memory: u64) -> (String, f32, u64) {
        (exe.into(), cpu, memory)
    }

    #[test]
    fn helpers_and_their_helpers_count_to_the_app() {
        // In no order, as Windows lists them.
        let all = [sample(30, 20, "node.exe", 0.25, 30), sample(10, 1, r"C:\App\app.exe", 0.0, 10), sample(20, 10, "cmd.exe", 0.125, 20), sample(50, 1, "other.exe", 0.25, 90)];
        assert_eq!(list(all, &[10]), [is(r"C:\App\app.exe", 0.375, 60), is("other.exe", 0.25, 90)]);
        // The same helper for two apps, and two copies of one app.
        let all = [sample(10, 1, "a.exe", 0.0, 1), sample(20, 1, "b.exe", 0.0, 2), sample(30, 10, "h.exe", 0.5, 3), sample(40, 20, "h.exe", 0.25, 4), sample(50, 1, "A.EXE", 0.125, 5)];
        assert_eq!(list(all, &[]), [is("a.exe", 0.625, 9), is("b.exe", 0.25, 6)]);
    }
    #[test]
    fn what_a_launcher_starts_is_an_app_of_its_own() {
        for launcher in [r"C:\Windows\Explorer.EXE", "svchost.exe", r"C:\Programs\Smooth\smooth.exe"] {
            assert_eq!(list([sample(10, 1, launcher, 0.0, 10), sample(20, 10, "app.exe", 0.5, 20)], &[]), [is("app.exe", 0.5, 20), is(launcher, 0.0, 10)]);
        }
        // So is whatever has a window.
        let all = [sample(10, 1, "store.exe", 0.125, 10), sample(20, 10, "game.exe", 0.5, 20), sample(30, 20, "helper.exe", 0.25, 30)];
        assert_eq!(list(all, &[20]), [is("game.exe", 0.75, 50), is("store.exe", 0.125, 10)]);
    }
    #[test]
    fn third_party_launcher_keeps_own_helpers_but_not_launched_apps() {
        let all = [
            sample(10, 1, r"C:\Program Files\Listary\Listary.exe", 0.0, 240),
            sample(11, 10, r"C:\Program Files\Listary\Listary.Service.exe", 0.0, 20),
            sample(12, 11, r"C:\Program Files\Listary\ListaryHookHost64.exe", 0.0, 10),
            sample(20, 10, r"C:\Program Files\PowerShell\7\pwsh.exe", 0.0, 80),
            sample(30, 20, r"C:\Users\me\.opencode\opencode.exe", 0.0, 500),
            sample(40, 30, r"C:\Windows\System32\conhost.exe", 0.0, 15),
        ];
        assert_eq!(
            list(all, &[10]),
            [is(r"C:\Users\me\.opencode\opencode.exe", 0.0, 515), is(r"C:\Program Files\Listary\Listary.exe", 0.0, 270), is(r"C:\Program Files\PowerShell\7\pwsh.exe", 0.0, 80)]
        );
    }
    #[test]
    fn unlisted_launcher_spawning_shell_does_not_absorb_it() {
        let all = [sample(10, 1, r"C:\Tools\Launcher.exe", 0.0, 50), sample(20, 10, r"C:\Program Files\PowerShell\7\pwsh.exe", 0.0, 40), sample(30, 20, r"C:\Apps\tool.exe", 0.0, 100)];
        assert_eq!(list(all, &[10]), [is(r"C:\Apps\tool.exe", 0.0, 100), is(r"C:\Tools\Launcher.exe", 0.0, 50), is(r"C:\Program Files\PowerShell\7\pwsh.exe", 0.0, 40)]);
    }
    #[test]
    fn a_number_that_was_used_again_is_no_parent() {
        let all = [sample(20, 30, "child.exe", 0.5, 20), sample(30, 1, "newer.exe", 0.25, 30), sample(40, 99, "orphan.exe", 0.125, 1)];
        assert_eq!(list(all, &[]).len(), 3);
        let mut old = sample(10, 1, "unknown.exe", 0.0, 1);
        old.id.started = 0;
        assert_eq!(list([old, sample(20, 10, "child.exe", 0.5, 20)], &[]).len(), 2);
        // Neither do those that are the parents of each other go round for ever.
        let mut circle = [sample(10, 20, "a.exe", 0.5, 1), sample(20, 10, "b.exe", 0.25, 2), sample(30, 30, "c.exe", 0.125, 3)];
        circle.iter_mut().for_each(|s| s.id.started = 1);
        assert_eq!(list(circle, &[]).len(), 3);
    }
    #[test]
    fn the_list_is_in_the_order_that_was_asked_for() {
        let all = [sample(10, 1, "a.exe", 0.5, 1), sample(20, 10, "helper.exe", 0.0, 1), sample(30, 1, "b.exe", 0.25, 9), sample(40, 1, "c.exe", 0.0, 5)];
        let names = |by| {
            let gpu = |all: &[Instance]| if all.iter().any(|i| i.pid >= 40) { 0.5 } else { all.len() as f32 * 0.1 - 0.1 };
            top(&all, &[30].into(), 2, by, gpu).into_iter().map(|p| (p.exe, p.window)).collect::<Vec<_>>()
        };
        assert_eq!(names(By::Cpu), [("a.exe".into(), false), ("b.exe".into(), true)]);
        assert_eq!(names(By::Memory), [("b.exe".into(), true), ("c.exe".into(), false)]);
        assert_eq!(names(By::Gpu), [("c.exe".into(), false), ("a.exe".into(), false)], "only those that use it");
        let a = &top(&all, &HashSet::new(), 1, By::Cpu, |_| 0.0)[0];
        assert_eq!(a.all.iter().map(|i| i.pid).collect::<Vec<_>>(), [10, 20]);
    }
    #[test]
    fn nothing_windows_or_the_bar_need_can_be_ended() {
        let may = |exe: &str, window| may_end(&Process { exe: exe.into(), window, ..Default::default() }, r"C:\Windows", r"D:\Smooth\smooth.exe");
        assert!(may(r"C:\Programs\Editor.exe", false) && may(r"c:\windows\System32\mspaint.exe", true));
        for no in [r"C:\WINDOWS\System32\audiodg.exe", "MsMpEng.exe", "System"] {
            assert!(!may(no, false), "{no}");
        }
        for never in [r"C:\Windows\explorer.exe", r"C:\Windows\System32\ApplicationFrameHost.exe", r"C:\Old\Smooth.exe"] {
            assert!(!may(never, true), "{never}");
        }
    }
    #[test]
    fn the_list_of_windows_is_read() {
        const BASE: usize = 0x10_0000;
        let mut b = vec![0u8; 400 + 256 + 2 * 80];
        let put = |b: &mut [u8], at: usize, v: u64| b[at..at + 8].copy_from_slice(&v.to_le_bytes());
        for (at, next, pid, text) in [(0usize, 400u64, 4u64, ""), (400, 0, 77, "ąb.exe")] {
            let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let threads = if pid == 4 { 0 } else { 2 };
            for (k, v) in [(0, next | threads << 32), (8, pid * 1000), (32, 5), (40, 20), (48, 30), (56, 0xFF_0000 | text.len() as u64), (64, if pid == 4 { 0 } else { BASE + at + 100 } as u64)] {
                put(&mut b, at + k, v);
            }
            for (k, v) in [(72, 4), (80, pid), (88, 3), (96, pid + 1), (232, 1), (240, 2), (248, pid)] {
                put(&mut b, at + k, v);
            }
            for t in 0..threads as usize {
                put(&mut b, at + 256 + t * 80 + 64, 5 << 32);
                put(&mut b, at + 256 + t * 80 + 72, 5);
            }
            b[at + 100..at + 100 + text.len()].copy_from_slice(&text);
        }
        let entry = |pid, name: &str| Entry {
            id: Instance { pid, started: 5 },
            parent: 3,
            name: name.into(),
            memory: pid as u64 * 1000,
            used: 50,
            threads: if pid == 4 { 0 } else { 2 },
            handles: pid + 1,
            io: 3 + pid as u64,
            priority: 4,
            suspended: pid == 77,
        };
        assert_eq!(entries(&b, BASE), [entry(4, ""), entry(77, "ąb.exe")]);
        assert_eq!(entries(&b[..300], BASE), [entry(4, "")]);
        b[400 + 256 + 80 + 72] = 0;
        assert!(!entries(&b, BASE)[1].suspended, "one thread that runs is enough");
        assert_eq!(entries(&b, 7)[1].name, "", "an address from elsewhere is not followed");
        assert_eq!(entries(&[], 0), []);
    }
}
