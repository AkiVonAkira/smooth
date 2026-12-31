//! What the task manager shows: every process, put together to apps, sorted and searched. Its window is a program of its
//! own (`smooth --tasks`), so nothing of this runs while it is closed.
use crate::stats::Instance;
use std::collections::HashSet;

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    UserRun,
    MachineRun,
    MachineRun32,
    UserFolder,
    CommonFolder,
}
