//! What the task manager shows: every process, put together to apps, sorted and searched. Its window is a program of its
//! own (`smooth --tasks`), so nothing of this runs while it is closed.
use crate::stats::Instance;
use std::collections::{HashMap, HashSet};

/// How a process is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Running,
    /// All its threads are suspended.
    Suspended,
    /// Slowed down, as the efficiency mode does.
    Efficient,
    /// Its window does not answer.
    Hung,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    /// Has a window.
    Apps,
    #[default]
    Background,
    /// Belongs to Windows itself.
    Windows,
}
/// What a process, or all of an app together, takes at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    /// Part of the whole processor, 0–1.
    pub cpu: f32,
    /// The private working set, as the Task Manager counts it.
    pub memory: u64,
    /// Bytes per second that it read and wrote, files and everything else.
    pub io: f64,
    /// Part of the busiest engine, 0–1.
    pub gpu: f32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub id: Instance,
    pub parent: u32,
    /// Its path, or only its name when Windows does not tell more.
    pub exe: String,
    /// The title of its window, or else what the file says it is.
    pub name: String,
    pub load: Load,
    pub status: Status,
    pub threads: u32,
    pub handles: u32,
    /// It runs as administrator, or Windows does not say.
    pub elevated: bool,
    /// Whether ending it is allowed: not what Windows stops without, nor the desktop's own shell.
    pub may_end: bool,
}
impl Proc {
    /// Whether the rights of an administrator could be what is missing to end it. What Windows stops without cannot be
    /// told apart before we have them.
    pub fn guarded(&self) -> bool {
        self.elevated && !self.may_end && self.id.pid > 4
    }
}
/// An app with all processes that work for it. The first of `procs` is its main one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    /// Stays the same between readings: selection, open rows and the order hang on it.
    pub key: String,
    pub name: String,
    pub exe: String,
    pub group: Group,
    pub load: Load,
    pub status: Status,
    pub procs: Vec<Proc>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Column {
    Name,
    Status,
    Cpu,
    #[default]
    Memory,
    Io,
    Gpu,
    Pid,
}
/// How the list is to be: kept by the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    pub by: Column,
    /// The smallest first, or from A to Z.
    pub up: bool,
    /// Name, number or path.
    pub search: String,
    /// Keys of the apps whose processes are shown, and groups that are folded.
    pub open: HashSet<String>,
    pub folded: HashSet<Group>,
}
/// A line of the list, from top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// How many apps are in it.
    Group(Group, usize),
    /// Index in the apps.
    App(usize),
    /// Index of the app, and of the process in it.
    Proc(usize, usize),
}
/// What is picked in the list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    App(String),
    Proc(Instance),
}

/// Where an entry of the start stands, and its name there: that is what tells it from all others.
pub type Entry = (Place, String);
/// Something that starts when the user signs in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Startup {
    /// Where it stands, and its name there.
    pub place: Place,
    pub entry: String,
    pub name: String,
    pub command: String,
    pub exe: String,
    pub on: bool,
    /// Changing it takes an administrator.
    pub locked: bool,
}
impl Startup {
    pub fn key(&self) -> Entry {
        (self.place, self.entry.clone())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    UserRun,
    MachineRun,
    MachineRun32,
    UserFolder,
    CommonFolder,
}

/// A window that the taskbar would show: what makes an app of its process.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub pid: u32,
    pub title: String,
    /// It has not answered for a while.
    pub hung: bool,
}

/// Puts each process with the app it works for, as the panels do. Every process is in exactly one app. T3's server, with the
/// agents that run below it, is one of its own here: whoever ends the window of T3 Code does not mean those. `system_root`: the
/// folder of Windows, as `C:\Windows`. `gpu`: what some processes take of the graphics card together.
pub fn apps(procs: Vec<Proc>, windows: &[Window], system_root: &str, gpu: impl Fn(&[u32]) -> f32) -> Vec<App> {
    use crate::programs::Family;
    use crate::stats::Sample;
    let shown: HashSet<u32> = windows.iter().map(|w| w.pid).collect();
    let samples: Vec<Sample> = procs.iter().map(|p| Sample { id: p.id, parent: p.parent, exe: p.exe.clone(), cpu: p.load.cpu, memory: p.load.memory }).collect();
    let family = Family::new(&samples, &shown);
    let index: HashMap<Instance, usize> = procs.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
    let owners: Vec<(String, Instance, String)> = samples
        .iter()
        .map(|s| {
            let own = family.server(s).unwrap_or_else(|| family.owner(s));
            let name = index.get(&own.id).map_or_else(|| own.exe.clone(), |&i| procs[i].name.clone());
            (own.exe.to_lowercase(), own.id, name)
        })
        .collect();
    let root = format!("{}\\", system_root.trim_end_matches('\\').to_lowercase());
    let mut by_key: HashMap<String, App> = HashMap::new();
    for (mut p, (key, owner, name)) in procs.into_iter().zip(owners) {
        if let Some(w) = windows.iter().find(|w| w.pid == p.id.pid && !w.title.is_empty()) {
            p.name = w.title.clone();
        }
        if windows.iter().any(|w| w.pid == p.id.pid && w.hung) {
            p.status = Status::Hung;
        }
        let app = by_key.entry(key.clone()).or_insert_with(|| App { key, name, ..Default::default() });
        if p.id == owner && app.exe.is_empty() {
            app.exe = p.exe.clone();
        }
        app.procs.push(p);
    }
    let mut out: Vec<App> = by_key.into_values().collect();
    for a in &mut out {
        // The main one: of the program itself, with a window if one has it, and the oldest.
        let main = |p: &Proc| (!p.exe.eq_ignore_ascii_case(&a.key), !shown.contains(&p.id.pid), p.id.started, p.id.pid);
        a.procs.sort_by_key(|p| main(p));
        if a.exe.is_empty() {
            a.exe = a.procs[0].exe.clone();
        }
        let exe = a.exe.to_lowercase();
        a.group = if a.procs.iter().any(|p| shown.contains(&p.id.pid)) {
            Group::Apps
        } else if crate::programs::system(&a.exe) || exe.starts_with(&root) && !crate::programs::host(&a.exe) {
            Group::Windows
        } else {
            Group::Background
        };
        let pids: Vec<u32> = a.procs.iter().map(|p| p.id.pid).collect();
        a.load = Load { gpu: gpu(&pids).min(1.0), ..sum(&a.procs) };
        a.status = status(&a.procs);
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}
/// What some processes take together, but the graphics card, which only the processes together can tell.
fn sum(procs: &[Proc]) -> Load {
    procs.iter().fold(Load::default(), |s, p| Load { cpu: s.cpu + p.load.cpu, memory: s.memory + p.load.memory, io: s.io + p.load.io, gpu: s.gpu.max(p.load.gpu) })
}

/// The lines of the list, in the order that is asked for.
pub fn lines(apps: &[App], order: &Order) -> Vec<Line> {
    lines_held(apps, order, &[])
}
/// The same, but what was shown in `was` keeps its place, and what is new comes at the end of its group: for while the
/// pointer is over the list, so that nothing moves away under it.
pub fn lines_held(apps: &[App], order: &Order, was: &[Pick]) -> Vec<Line> {
    let place: HashMap<&Pick, usize> = was.iter().enumerate().map(|(i, p)| (p, i)).collect();
    let at = |p: Pick| place.get(&p).copied().unwrap_or(usize::MAX);
    let search = order.search.trim().to_lowercase();
    let hit = |name: &str, exe: &str, pid: Option<u32>| name.to_lowercase().contains(&search) || exe.to_lowercase().contains(&search) || pid.is_some_and(|pid| pid.to_string().starts_with(&search));
    let mut out = vec![];
    for group in [Group::Apps, Group::Background, Group::Windows] {
        let mut shown: Vec<(usize, Vec<usize>)> = vec![];
        for (i, a) in apps.iter().enumerate().filter(|a| a.1.group == group) {
            let all = || (0..a.procs.len()).collect::<Vec<_>>();
            let open = a.procs.len() > 1 && order.open.contains(&a.key);
            if search.is_empty() {
                shown.push((i, if open { all() } else { vec![] }));
                continue;
            }
            let own = hit(&a.name, &a.exe, None);
            let found: Vec<usize> = (0..a.procs.len()).filter(|&j| hit(&a.procs[j].name, &a.procs[j].exe, Some(a.procs[j].id.pid))).collect();
            // A process that is found opens its app; what only the app's own name or path finds does not.
            let opens = a.procs.len() > 1 && found.iter().any(|&j| j > 0 || !own);
            match () {
                _ if open => shown.push((i, all())),
                _ if opens && own => shown.push((i, all())),
                _ if opens => shown.push((i, found)),
                _ if own || !found.is_empty() => shown.push((i, vec![])),
                _ => {}
            }
        }
        if shown.is_empty() {
            continue;
        }
        out.push(Line::Group(group, shown.len()));
        if order.folded.contains(&group) {
            continue;
        }
        shown.sort_by(|x, y| {
            let (a, b) = (&apps[x.0], &apps[y.0]);
            at(Pick::App(a.key.clone())).cmp(&at(Pick::App(b.key.clone()))).then_with(|| compare(order, a.into(), b.into()))
        });
        for (i, mut procs) in shown {
            out.push(Line::App(i));
            let a = &apps[i];
            procs.sort_by(|&x, &y| {
                let (p, q) = (&a.procs[x], &a.procs[y]);
                at(Pick::Proc(p.id)).cmp(&at(Pick::Proc(q.id))).then_with(|| compare(order, p.into(), q.into()))
            });
            out.extend(procs.into_iter().map(|j| Line::Proc(i, j)));
        }
    }
    out
}
struct Row<'a> {
    name: &'a str,
    status: Status,
    load: Load,
    id: Instance,
    key: &'a str,
}
impl<'a> From<&'a App> for Row<'a> {
    fn from(a: &'a App) -> Self {
        Row { name: &a.name, status: a.status, load: a.load, id: a.procs.first().map_or_else(Instance::default, |p| p.id), key: &a.key }
    }
}
impl<'a> From<&'a Proc> for Row<'a> {
    fn from(p: &'a Proc) -> Self {
        Row { name: &p.name, status: p.status, load: p.load, id: p.id, key: "" }
    }
}
fn compare(order: &Order, a: Row, b: Row) -> std::cmp::Ordering {
    let rank = |s: Status| s as u8;
    let by = match order.by {
        Column::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        Column::Status => rank(a.status).cmp(&rank(b.status)),
        Column::Cpu => a.load.cpu.total_cmp(&b.load.cpu),
        Column::Memory => a.load.memory.cmp(&b.load.memory),
        Column::Io => a.load.io.total_cmp(&b.load.io),
        Column::Gpu => a.load.gpu.total_cmp(&b.load.gpu),
        Column::Pid => a.id.pid.cmp(&b.id.pid),
    };
    let by = if order.up { by } else { by.reverse() };
    // The same two always come in the same order, whichever way.
    by.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then_with(|| a.key.cmp(b.key)).then_with(|| (a.id.pid, a.id.started).cmp(&(b.id.pid, b.id.started)))
}
/// What each line stands for, to hold the order with; `None` for a group.
pub fn picks(apps: &[App], lines: &[Line]) -> Vec<Option<Pick>> {
    lines
        .iter()
        .map(|l| match *l {
            Line::Group(..) => None,
            Line::App(i) => apps.get(i).map(|a| Pick::App(a.key.clone())),
            Line::Proc(i, j) => apps.get(i).and_then(|a| a.procs.get(j)).map(|p| Pick::Proc(p.id)),
        })
        .collect()
}
/// How an app is doing, from its processes: suspended when all are, otherwise what the worst of them is.
pub fn status(procs: &[Proc]) -> Status {
    let any = |s| procs.iter().any(|p| p.status == s);
    match () {
        _ if !procs.is_empty() && procs.iter().all(|p| p.status == Status::Suspended) => Status::Suspended,
        _ if any(Status::Hung) => Status::Hung,
        _ if any(Status::Efficient) => Status::Efficient,
        _ => Status::Running,
    }
}

/// Whether Task Manager keeps an entry in `Explorer\StartupApproved` switched on. Without a value it is on. It writes 2 for
/// on and 3 for off; others have been seen with 6 and 7, so the lowest bit is what counts.
pub fn approved(value: Option<&[u8]>) -> bool {
    value.and_then(|v| v.first()).is_none_or(|b| b & 1 == 0)
}
/// The value that switches it on or off. `now`: the time as Windows counts it, kept for when it was switched off.
pub fn approval(on: bool, now: u64) -> [u8; 12] {
    let mut v = [0u8; 12];
    v[0] = if on { 2 } else { 3 };
    if !on {
        v[4..].copy_from_slice(&now.to_le_bytes());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, parent: u32, exe: &str, cpu: f32, memory: u64) -> Proc {
        let name = crate::programs::file(exe).trim_end_matches(".exe").to_string();
        Proc { id: Instance { pid, started: pid as u64 }, parent, exe: exe.into(), name, load: Load { cpu, memory, io: memory as f64, gpu: 0.0 }, ..Default::default() }
    }
    fn window(pid: u32, title: &str) -> Window {
        Window { pid, title: title.into(), hung: false }
    }
    fn demo() -> Vec<App> {
        let procs = vec![
            proc(4, 0, "System", 0.01, 1),
            proc(500, 4, r"C:\Windows\System32\csrss.exe", 0.0, 2),
            proc(600, 1, r"C:\Windows\System32\svchost.exe", 0.02, 30),
            proc(601, 1, r"C:\Windows\System32\svchost.exe", 0.0, 10),
            proc(700, 600, r"C:\Apps\Editor\editor.exe", 0.25, 400),
            proc(701, 700, r"C:\Apps\Editor\editor.exe", 0.125, 300),
            proc(702, 701, r"C:\Apps\Editor\helper.exe", 0.0, 50),
            proc(800, 600, r"C:\Apps\Sync\sync.exe", 0.5, 20),
            proc(900, 1, r"C:\Apps\Game\game.exe", 0.0, 900),
        ];
        apps(procs, &[window(700, "notes.txt - Editor"), window(900, "Game")], r"C:\Windows", |pids| pids.len() as f32 * 0.1)
    }
    fn app<'a>(all: &'a [App], key: &str) -> &'a App {
        all.iter().find(|a| a.key.ends_with(key)).unwrap()
    }

    #[test]
    fn every_process_is_with_exactly_one_app() {
        let all = demo();
        let mut pids: Vec<u32> = all.iter().flat_map(|a| a.procs.iter().map(|p| p.id.pid)).collect();
        pids.sort();
        assert_eq!(pids, [4, 500, 600, 601, 700, 701, 702, 800, 900]);
        let editor = app(&all, "editor.exe");
        assert_eq!(editor.procs.iter().map(|p| p.id.pid).collect::<Vec<_>>(), [700, 701, 702], "the one with the window first");
        assert_eq!((editor.group, editor.name.as_str(), editor.procs[0].name.as_str()), (Group::Apps, "editor", "notes.txt - Editor"));
        assert_eq!(editor.load, Load { cpu: 0.375, memory: 750, io: 750.0, gpu: 0.3 });
        assert_eq!(app(&all, "svchost.exe").procs.len(), 2);
        let group = |k| app(&all, k).group;
        assert_eq!([group("system"), group("csrss.exe"), group("svchost.exe"), group("sync.exe"), group("game.exe")], [Group::Windows, Group::Windows, Group::Windows, Group::Background, Group::Apps]);
    }
    #[test]
    fn the_window_of_t3_can_be_ended_without_its_server_and_agents() {
        let t3 = r"C:\Apps\T3 Code\T3 Code.exe";
        let procs = vec![
            proc(10, 1, t3, 0.0, 5),
            proc(11, 10, t3, 0.0, 4),
            proc(12, 10, r"C:\Apps\T3 Code\t3.exe", 0.0, 3),
            proc(13, 12, r"C:\Apps\agent.exe", 0.0, 2),
            proc(14, 13, r"C:\Windows\System32\cmd.exe", 0.0, 1),
        ];
        let all = apps(procs, &[window(10, "T3 Code")], r"C:\Windows", |_| 0.0);
        let pids = |key: &str| app(&all, key).procs.iter().map(|p| p.id.pid).collect::<Vec<_>>();
        assert_eq!((all.len(), pids("t3 code.exe"), pids("t3.exe")), (2, vec![10, 11], vec![12, 13, 14]));
    }
    #[test]
    fn an_app_is_as_its_processes_are() {
        let with = |all: &[Status]| status(&all.iter().map(|s| Proc { status: *s, ..Default::default() }).collect::<Vec<_>>());
        assert_eq!(with(&[Status::Suspended, Status::Suspended]), Status::Suspended);
        assert_eq!(with(&[Status::Suspended, Status::Running]), Status::Running);
        assert_eq!(with(&[Status::Efficient, Status::Hung]), Status::Hung);
        assert_eq!(with(&[Status::Running, Status::Efficient]), Status::Efficient);
        assert_eq!(with(&[]), Status::Running);
        let all = apps(vec![proc(10, 1, "a.exe", 0.0, 1)], &[Window { pid: 10, title: String::new(), hung: true }], r"C:\Windows", |_| 0.0);
        assert_eq!((all[0].status, all[0].group, all[0].procs[0].name.as_str()), (Status::Hung, Group::Apps, "a"), "an empty title is no name");
    }
    fn names(all: &[App], lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| match *l {
                Line::Group(g, n) => format!("{g:?} {n}"),
                Line::App(i) => all[i].name.clone(),
                Line::Proc(i, j) => all[i].procs[j].id.pid.to_string(),
            })
            .collect()
    }
    #[test]
    fn the_list_is_sorted_both_ways_within_its_groups() {
        let all = demo();
        let order = |by, up| Order { by, up, ..Default::default() };
        assert_eq!(names(&all, &lines(&all, &order(Column::Memory, false))), ["Apps 2", "game", "editor", "Background 1", "sync", "Windows 3", "svchost", "csrss", "System"]);
        assert_eq!(names(&all, &lines(&all, &order(Column::Cpu, true)))[1..3], ["game", "editor"]);
        assert_eq!(names(&all, &lines(&all, &order(Column::Name, true)))[6..], ["csrss", "svchost", "System"]);
        assert_eq!(names(&all, &lines(&all, &order(Column::Pid, false)))[6..], ["svchost", "csrss", "System"]);
        let same = apps(vec![proc(10, 1, "b.exe", 0.0, 5), proc(20, 1, "a.exe", 0.0, 5), proc(30, 1, "c.exe", 0.0, 5)], &[], r"C:\Windows", |_| 0.0);
        for up in [true, false] {
            assert_eq!(names(&same, &lines(&same, &order(Column::Status, up))), ["Background 3", "a", "b", "c"]);
        }
    }
    #[test]
    fn groups_fold_and_apps_open() {
        let all = demo();
        let mut order = Order { by: Column::Memory, open: ["c:\\apps\\editor\\editor.exe".into(), "c:\\apps\\game\\game.exe".into()].into(), ..Default::default() };
        order.folded.insert(Group::Windows);
        assert_eq!(names(&all, &lines(&all, &order)), ["Apps 2", "game", "editor", "700", "701", "702", "Background 1", "sync", "Windows 3"], "one process opens to nothing");
        order.up = true;
        assert_eq!(names(&all, &lines(&all, &order))[1..6], ["editor", "702", "701", "700", "game"]);
    }
    #[test]
    fn a_search_finds_names_numbers_and_paths() {
        let all = demo();
        let find = |s: &str| names(&all, &lines(&all, &Order { search: s.into(), by: Column::Pid, up: true, ..Default::default() }));
        assert_eq!(find("GAME"), ["Apps 1", "game"]);
        assert_eq!(find("notes"), ["Apps 1", "editor", "700"], "a process that is found opens its app");
        assert_eq!(find("helper"), ["Apps 1", "editor", "702"]);
        assert_eq!(find("80"), ["Background 1", "sync"]);
        assert_eq!(find(r"apps\editor"), ["Apps 1", "editor", "700", "701", "702"], "its own path finds the app with all of it");
        assert_eq!(find(r"system32"), ["Windows 2", "csrss", "svchost", "600", "601"]);
        assert_eq!(find("  "), names(&all, &lines(&all, &Order { by: Column::Pid, up: true, ..Default::default() })));
        assert_eq!(find("nothing like it"), Vec::<String>::new());
    }
    #[test]
    fn what_is_shown_stays_where_it_is_while_numbers_change() {
        let mut all = demo();
        let order = Order { by: Column::Cpu, open: ["c:\\apps\\editor\\editor.exe".into()].into(), ..Default::default() };
        let was = lines(&all, &order);
        let held: Vec<Pick> = picks(&all, &was).into_iter().flatten().collect();
        assert_eq!(names(&all, &was)[..5], ["Apps 2", "editor", "700", "701", "702"]);
        let busy = |all: &mut Vec<App>, key: &str, cpu| all.iter_mut().find(|a| a.key.ends_with(key)).unwrap().load.cpu = cpu;
        busy(&mut all, "game.exe", 0.9);
        all.iter_mut().find(|a| a.key.ends_with("editor.exe")).unwrap().procs[2].load.cpu = 0.9;
        let mut more = apps(vec![proc(990, 1, r"C:\Apps\New\new.exe", 0.95, 1)], &[window(990, "New")], r"C:\Windows", |_| 0.0);
        all.append(&mut more);
        assert_eq!(names(&all, &lines_held(&all, &order, &held))[..7], ["Apps 3", "editor", "700", "701", "702", "game", "new"]);
        assert_eq!(names(&all, &lines(&all, &order))[..3], ["Apps 3", "new", "game"]);
    }
    #[test]
    fn startup_entries_are_switched_as_task_manager_does() {
        assert!(approved(None) && approved(Some(&[])) && approved(Some(&[2, 0, 0, 0])) && approved(Some(&[6])));
        assert!(!approved(Some(&[3, 0, 0, 0, 1])) && !approved(Some(&[7])));
        assert_eq!(approval(true, 99), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let off = approval(false, 0x0102_0304_0506_0708);
        assert_eq!(off, [3, 0, 0, 0, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert!(!approved(Some(&off)) && approved(Some(&approval(true, 5))));
    }
}
