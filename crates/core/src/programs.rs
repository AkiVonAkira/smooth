//! What the panels of memory, processor and graphics card say about programs: whose a process is, what a program is made of,
//! where the memory goes, and what nobody has used for a while.
use crate::stats::{By, Instance, Process, Sample};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// The program without its folder.
pub fn file(exe: &str) -> &str {
    exe.rsplit(['\\', '/']).next().unwrap_or(exe)
}
fn one_of(exe: &str, all: &[&str]) -> bool {
    all.iter().any(|a| file(exe).eq_ignore_ascii_case(a))
}
/// Runs programs for others and is none that anybody thinks of.
pub fn host(exe: &str) -> bool {
    one_of(exe, &["conhost.exe", "openconsole.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "wscript.exe", "cscript.exe"])
}
/// Has work in it that nobody sees from outside.
pub fn terminal(exe: &str) -> bool {
    const ALL: [&str; 12] =
        ["windowsterminal.exe", "wezterm-gui.exe", "alacritty.exe", "mintty.exe", "putty.exe", "kitty.exe", "rio.exe", "tabby.exe", "hyper.exe", "warp.exe", "conemu64.exe", "conemu.exe"];
    host(exe) || one_of(exe, &ALL)
}
/// Windows itself in the list of processes. A program may have such a name, but then it has a path.
pub fn system(exe: &str) -> bool {
    ["System", "Registry", "Memory Compression", "MemCompression", "Secure System", "System Idle Process"].contains(&exe)
}
/// What to call a program that Windows does not tell the path of, or that has another name than people know it by.
pub fn known(exe: &str) -> Option<&'static str> {
    match file(exe).to_lowercase().as_str() {
        "msmpeng.exe" => Some("Microsoft Defender"),
        "dwm.exe" => Some("Desktop Window Manager"),
        "searchindexer.exe" => Some("Windows Search"),
        "vmmemwsl" => Some("Windows Subsystem for Linux"),
        "t3.exe" => Some(T3),
        _ if t3_app(exe) => Some(T3),
        _ => None,
    }
}

const T3: &str = "T3 Code";
/// The window of T3 Code, whichever edition.
pub fn t3_app(exe: &str) -> bool {
    file(exe).get(..T3.len()).is_some_and(|n| n.eq_ignore_ascii_case(T3))
}
/// Its server, which does the work and has to go on when the window is closed.
pub fn t3_server(exe: &str) -> bool {
    one_of(exe, &["t3.exe"])
}

/// All processes at one moment, and who belongs to whom.
pub struct Family<'a> {
    all: HashMap<u32, &'a Sample>,
    windows: &'a HashSet<u32>,
    t3: Option<&'a Sample>,
}
impl<'a> Family<'a> {
    pub fn new(samples: &'a [Sample], windows: &'a HashSet<u32>) -> Self {
        let mut f = Family { all: samples.iter().map(|s| (s.id.pid, s)).collect(), windows, t3: None };
        let app = samples.iter().filter(|s| t3_app(&s.exe)).min_by_key(|s| (!windows.contains(&s.id.pid), s.id.started, s.id.pid));
        f.t3 = app.map(|s| crate::stats::owner(s, &f.all, windows));
        f
    }
    /// The program whose row this one counts to.
    pub fn owner(&self, s: &'a Sample) -> &'a Sample {
        match self.t3.filter(|_| self.served(s).is_some()) {
            Some(app) => app,
            None => crate::stats::owner(s, &self.all, self.windows),
        }
    }
    /// The way from this one up to T3's server, without that. `None`: it does not run below one.
    pub fn served(&self, s: &'a Sample) -> Option<Vec<&'a Sample>> {
        let (mut now, mut way) = (s, vec![]);
        for _ in &self.all {
            if t3_server(&now.exe) {
                return Some(way);
            }
            if self.windows.contains(&now.id.pid) {
                return None;
            }
            way.push(now);
            now = crate::stats::parent(now, &self.all)?;
        }
        None
    }
}

/// What a process does for its program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Main,
    Tabs,
    /// The same in a program that is no browser.
    Windows,
    Graphics,
    Helpers,
}
/// One word of a command line tells it. Nothing else of that leaves this function: there may be keys in it.
pub fn kind(command: &[u16], exe: &str) -> Kind {
    const BROWSERS: [&str; 18] = [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "zen.exe",
        "brave.exe",
        "vivaldi.exe",
        "opera.exe",
        "arc.exe",
        "librewolf.exe",
        "waterfox.exe",
        "floorp.exe",
        "thorium.exe",
        "chromium.exe",
        "helium.exe",
        "browser.exe",
        "duckduckgo.exe",
        "mullvadbrowser.exe",
        "palemoon.exe",
    ];
    let after = |mark: &str| {
        let mark: Vec<u16> = mark.encode_utf16().collect();
        command.windows(mark.len()).position(|w| w == mark).map(|at| &command[at + mark.len()..])
    };
    let is = |word: &[u16], what: &str| word.iter().copied().eq(what.encode_utf16());
    let letter = |c: &u16| (b'a' as u16..=b'z' as u16).contains(c) || *c == b'-' as u16;
    if let Some(rest) = after("--type=") {
        let word = &rest[..rest.iter().position(|c| !letter(c)).unwrap_or(rest.len())];
        return match () {
            _ if is(word, "renderer") && one_of(exe, &BROWSERS) => Kind::Tabs,
            _ if is(word, "renderer") => Kind::Windows,
            _ if is(word, "gpu-process") => Kind::Graphics,
            _ => Kind::Helpers,
        };
    }
    if after("-contentproc").is_some() {
        let space = |c: &u16| *c <= b' ' as u16;
        let last = command.split(space).rfind(|w| !w.is_empty()).unwrap_or(&[]);
        return match () {
            _ if is(last, "tab") => Kind::Tabs,
            _ if is(last, "gpu") => Kind::Graphics,
            _ => Kind::Helpers,
        };
    }
    Kind::Main
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Label {
    Own(Kind),
    /// Another program that works for it.
    Other(String, Kind),
    /// Of T3 Code: its window, its server, the way in from outside, and who works for it.
    App,
    Server,
    Tunnel,
    Agent(&'static str),
}
/// A line of a row that is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub label: Label,
    pub count: usize,
    pub memory: u64,
    pub cpu: f32,
    pub gpu: f32,
}
/// Which part of T3 Code a process is, from the way up to its server.
fn of_server(way: &[&Sample]) -> Label {
    let first = |names: &[(&str, &'static str)]| way.iter().rev().find_map(|s| names.iter().find(|n| one_of(&s.exe, &[n.0])).map(|n| n.1));
    if way.iter().any(|s| one_of(&s.exe, &["cloudflared.exe"])) {
        return Label::Tunnel;
    }
    // Some agents are started by a node of their own.
    let agent = first(&[("claude.exe", "Claude"), ("codex.exe", "Codex"), ("opencode.exe", "OpenCode")]).or_else(|| first(&[("node.exe", "Node")]));
    agent.map_or(Label::Server, Label::Agent)
}
/// What the program with this path is made of, the biggest first.
pub fn parts(samples: &[Sample], windows: &HashSet<u32>, exe: &str, by: By, mut kind: impl FnMut(&Sample) -> Kind, gpu: impl Fn(&[Instance]) -> f32) -> Vec<Part> {
    let family = Family::new(samples, windows);
    let mine: Vec<_> = samples.iter().filter(|s| !system(&s.exe) && family.owner(s).exe.eq_ignore_ascii_case(exe)).map(|s| (s, family.served(s))).collect();
    let serves = t3_app(exe) && mine.iter().any(|m| m.1.is_some());
    let mut all: Vec<(Part, Vec<Instance>)> = vec![];
    for (s, way) in mine {
        let label = match way {
            Some(way) => of_server(&way),
            None if serves => Label::App,
            None if s.exe.eq_ignore_ascii_case(exe) => Label::Own(kind(s)),
            None => Label::Other(s.exe.clone(), kind(s)),
        };
        let same = |l: &Label| match (l, &label) {
            (Label::Other(a, x), Label::Other(b, y)) => a.eq_ignore_ascii_case(b) && x == y,
            (a, b) => a == b,
        };
        let i = all.iter().position(|p| same(&p.0.label)).unwrap_or_else(|| {
            all.push((Part { label: label.clone(), count: 0, memory: 0, cpu: 0.0, gpu: 0.0 }, vec![]));
            all.len() - 1
        });
        let (p, ids) = &mut all[i];
        (p.count, p.memory, p.cpu) = (p.count + 1, p.memory + s.memory, p.cpu + s.cpu);
        ids.push(s.id);
    }
    let mut out: Vec<Part> = all.into_iter().map(|(p, ids)| Part { gpu: if by == By::Gpu { gpu(&ids) } else { 0.0 }, ..p }).collect();
    out.sort_by(|a, b| by.order((a.memory, a.cpu, a.gpu), (b.memory, b.cpu, b.gpu)));
    out
}

/// Where the memory goes: programs, Windows, what files have been read into, and what is free. Together always `total`.
pub fn memory(total: u64, free: u64, cache: u64, programs: u64) -> [u64; 4] {
    let free = free.min(total);
    let used = total - free;
    let programs = programs.min(used);
    let cache = cache.min(used - programs);
    [programs, used - programs - cache, cache, free]
}
/// The same for the processor, in percent: programs, Windows, free. Together always 100, and the first two are the load.
pub fn load(all: f32, programs: f32) -> [u32; 3] {
    let percent = |v: f32| (v * 100.0).round().clamp(0.0, 100.0) as u32;
    let used = percent(all);
    let programs = percent(programs).min(used);
    [programs, used - programs, 100 - used]
}

/// Leaves everything where it is: what was there keeps its order, what is new comes last.
pub fn in_places<T, K: PartialEq>(old: &[T], mut new: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let place = |k: K| old.iter().position(|o| key(o) == k).unwrap_or(usize::MAX);
    new.sort_by_key(|n| place(key(n)));
    new
}
/// The same for rows and for what is in them.
pub fn keep(old: &[Process], new: Vec<Process>) -> Vec<Process> {
    let mut new = in_places(old, new, |p| p.exe.to_lowercase());
    for p in &mut new {
        if let Some(o) = old.iter().find(|o| o.exe.eq_ignore_ascii_case(&p.exe)) {
            p.parts = in_places(&o.parts, std::mem::take(&mut p.parts), |x| x.label.clone());
        }
    }
    new
}
/// How many rows fit, and how many of those below them. The ones below go first, all at once.
pub fn fit(rows: &[f32], below: &[f32], head: f32, room: f32) -> (usize, usize) {
    let all: f32 = rows.iter().sum();
    if !below.is_empty() && all + head + below.iter().sum::<f32>() <= room {
        return (rows.len(), below.len());
    }
    let mut left = room;
    let fits = rows.iter().take_while(|h| {
        left -= **h;
        left >= -0.01
    });
    (fits.count(), 0)
}

/// When each window was last in front, in seconds since the bar began.
#[derive(Default)]
pub struct Used {
    at: HashMap<isize, i64>,
    front: isize,
}
impl Used {
    /// The windows there are. One seen for the first time counts from now.
    pub fn windows(&mut self, all: impl Iterator<Item = isize>, now: i64) {
        let was = std::mem::take(&mut self.at);
        self.at = all.map(|w| (w, was.get(&w).copied().unwrap_or(now))).collect();
    }
    /// Another window came to the front, so the one before was used until now.
    pub fn front(&mut self, window: isize, now: i64) {
        for w in [std::mem::replace(&mut self.front, window), window] {
            if let Some(at) = self.at.get_mut(&w) {
                *at = now;
            }
        }
    }
    /// How long nobody has used any of these. `None`: one is in front, or there are none.
    pub fn unused(&self, windows: &[isize], now: i64) -> Option<i64> {
        if windows.contains(&self.front) {
            return None;
        }
        windows.iter().filter_map(|w| self.at.get(w)).max().map(|at| now - at)
    }
}

/// How much each program has worked since somebody looks, as a part of the whole processor.
#[derive(Default)]
pub struct Work {
    began: Option<f64>,
    last: f64,
    done: HashMap<String, f64>,
}
impl Work {
    /// The first look only starts the clock: what a program did before is not known.
    pub fn look<'a>(&mut self, all: impl Iterator<Item = (&'a str, f32)>, now: f64) {
        if self.began.is_none() {
            (self.began, self.last) = (Some(now), now);
            return;
        }
        let time = (now - self.last).max(0.0);
        self.last = now;
        for (exe, cpu) in all {
            *self.done.entry(exe.to_lowercase()).or_default() += cpu as f64 * time;
        }
    }
    /// `None` until that says something.
    pub fn average(&self, exe: &str) -> Option<f32> {
        const LEAST: f64 = 5.0;
        let time = self.last - self.began?;
        (time >= LEAST).then(|| (self.done.get(&exe.to_lowercase()).copied().unwrap_or(0.0) / time) as f32)
    }
}

/// A program and what else has to be known before it is named below the list.
pub struct Look<'a> {
    pub p: &'a Process,
    /// Whether ending it may be offered at all.
    pub may: bool,
    pub front: bool,
    pub plays: bool,
    /// Seconds since somebody used it.
    pub unused: Option<i64>,
    pub average: Option<f32>,
}
impl Look<'_> {
    fn in_sight(&self) -> bool {
        !self.may || self.front || self.plays || self.p.elevated
    }
}
/// One of the lines below the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Aside {
    /// Not used for so many seconds.
    Idle(String, i64),
    /// Has worked so much on average.
    Busy(String, f32),
}
impl Aside {
    pub fn exe(&self) -> &str {
        match self {
            Aside::Idle(e, _) | Aside::Busy(e, _) => e,
        }
    }
}
const ASIDE: usize = 3;
/// What nobody has used for an hour, the biggest first.
pub fn idle<'a>(all: impl Iterator<Item = Look<'a>>) -> Vec<Aside> {
    const HOUR: i64 = 3600;
    let mut v: Vec<_> = all
        .filter(|l| !l.in_sight() && l.p.window && !terminal(&l.p.exe) && l.p.cpu <= 0.01 && l.p.back() >= 50 << 20)
        .filter_map(|l| Some((l.p.back(), Aside::Idle(l.p.exe.clone(), l.unused.filter(|u| *u >= HOUR)?))))
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.0));
    v.into_iter().take(ASIDE).map(|a| a.1).collect()
}
/// What works although nobody looks at it, the hardest first.
pub fn busy<'a>(all: impl Iterator<Item = Look<'a>>) -> Vec<Aside> {
    let mut v: Vec<_> = all.filter(|l| !l.in_sight()).filter_map(|l| Some((l.average.filter(|a| *a >= 0.03)?, l.p.exe.clone()))).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(ASIDE).map(|(a, exe)| Aside::Busy(exe, a)).collect()
}

/// How long something is held until it counts.
pub const HOLD: Duration = Duration::from_millis(800);
/// Something that only happens after it was held long enough.
pub struct Hold<T>(Option<(T, Instant)>);
impl<T> Default for Hold<T> {
    fn default() -> Self {
        Hold(None)
    }
}
impl<T> Hold<T> {
    pub fn begin(&mut self, what: T, now: Instant) {
        self.0 = Some((what, now));
    }
    /// Let go. `false` if nothing was held.
    pub fn stop(&mut self) -> bool {
        self.0.take().is_some()
    }
    /// What it was held for, once.
    pub fn done(&mut self, now: Instant) -> Option<T> {
        self.0.take_if(|h| now.saturating_duration_since(h.1) >= HOLD).map(|h| h.0)
    }
}

/// Which processes were told to take their time, and how important each was before.
#[derive(Default)]
pub struct Slowed(HashMap<Instance, u32>);
impl Slowed {
    /// The one Windows gives those that only work when nobody else wants to.
    pub const IDLE: u32 = 0x40;
    pub fn on(&self, p: &Process) -> bool {
        p.all.iter().any(|i| self.0.contains_key(i))
    }
    /// `slow` does it and says how important that one was, or nothing if it could not. Returns whether it worked for any.
    pub fn slow(&mut self, all: &[Instance], mut slow: impl FnMut(Instance) -> Option<u32>) -> bool {
        // One that a slow process has started was slow from the beginning.
        let usual = all.iter().find_map(|i| self.0.get(i)).copied();
        for i in all {
            if self.0.contains_key(i) {
                continue;
            }
            if let Some(was) = slow(*i) {
                self.0.insert(*i, usual.filter(|_| was == Self::IDLE).unwrap_or(was));
            }
        }
        all.iter().any(|i| self.0.contains_key(i))
    }
    pub fn back(&mut self, all: &[Instance], mut back: impl FnMut(Instance, u32)) {
        for i in all {
            if let Some(was) = self.0.remove(i) {
                back(*i, was);
            }
        }
    }
    /// The bar ends, and nobody could put them back any more.
    pub fn all(&self) -> Vec<Instance> {
        self.0.keys().copied().collect()
    }
}

#[cfg(test)]
mod tests;
