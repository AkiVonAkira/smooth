//! The task manager: `smooth --tasks`, a program and a window of its own, so that it can neither hold up the bar nor fall
//! with it. `view` paints a `Model` and says what can be clicked, `window` owns the window and carries it out.
#![allow(dead_code, reason = "the lanes of the task manager are not joined yet")]
use smooth_compose::Bitmap;
use smooth_core::color::Palette;
use smooth_core::taskmgr::{App, Column, Entry, Group, Line, Order, Pick, Proc, Startup};
use smooth_core::Rect;
use smooth_platform::stats::Stats;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

pub mod view;
pub mod window;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Processes,
    Performance,
    Startup,
}
/// Which graph of the performance page is large.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Meter {
    #[default]
    Cpu,
    Memory,
    /// By its letter.
    Disk(char),
    Network,
    /// By its place in `Stats::gpus`.
    Gpu(usize),
}
/// The last minute of everything that has a graph, oldest first. Shares are 0–1, traffic is in bytes per second.
#[derive(Clone, Debug, Default)]
pub struct History {
    pub cpu: VecDeque<f32>,
    pub memory: VecDeque<f32>,
    pub down: VecDeque<f32>,
    pub up: VecDeque<f32>,
    pub disks: HashMap<char, VecDeque<f32>>,
    pub gpus: Vec<VecDeque<f32>>,
}
/// What the processor is called, how many logical ones there are, and its clock in GHz now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Processor {
    pub name: String,
    pub logical: usize,
    pub clock: f32,
}
/// All that the view needs. It asks Windows for nothing itself.
#[derive(Default)]
pub struct Model {
    pub tab: Tab,
    pub meter: Meter,
    pub apps: Vec<App>,
    /// What `apps` and `order` make together.
    pub lines: Vec<Line>,
    pub order: Order,
    pub pick: Option<Pick>,
    pub stats: Stats,
    pub processor: Processor,
    pub history: History,
    pub startup: Vec<Startup>,
    /// By path, in lower case.
    pub icons: HashMap<String, Rc<Bitmap>>,
    pub scroll: f32,
    /// Where the caret is in the search field while it has the keyboard, and the other end of what is marked.
    pub caret: Option<(usize, usize)>,
    pub hover: Option<Act>,
    pub pressed: Option<Act>,
    /// Shown only after a key was used to get there.
    pub focus: Option<Act>,
    pub menu: Option<Menu>,
    /// A question that has to be answered first.
    pub ask: Option<Ask>,
    /// One line at the bottom about what did not work.
    pub note: Option<String>,
    /// The note is about something an administrator could do, so it has the button for that.
    pub offer: bool,
    /// We have the rights of an administrator.
    pub admin: bool,
    /// The pointer rested long enough on something that has only a picture.
    pub tip: bool,
    pub maximized: bool,
    pub active: bool,
    /// The graphs and the list stand still.
    pub paused: bool,
    /// Blurred glass is behind the window, so the ground is its tint. Never in a contrast theme.
    pub glass: bool,
    pub pal: Option<Palette>,
    pub rtl: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// Where it was asked for.
    pub at: (f32, f32),
    pub of: MenuOf,
}
#[derive(Clone, Debug, PartialEq)]
pub enum MenuOf {
    Row(Pick),
    Startup(Entry),
    More,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// End it with all that belongs to it: what it is called, and the processes there were when it was asked. What starts
    /// after that was not meant.
    End(Pick, String, Vec<Proc>),
}
/// What a click or a key does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Minimize,
    Maximize,
    Close,
    Tab(Tab),
    Meter(Meter),
    Sort(Column),
    Fold(Group),
    /// Shows the processes of an app, or hides them.
    Open(String),
    Pick(Pick),
    Search,
    ClearSearch,
    /// Asks Windows for its own box to start something.
    Run,
    /// Ends what is picked; an app with several processes is asked about first.
    End,
    EndNow(Pick),
    Efficiency(Pick),
    ShowFile(String),
    CopyPath(String),
    Refresh,
    Pause,
    More,
    /// The Task Manager of Windows.
    Windows,
    /// Starts this one again with the rights of an administrator. Windows asks first.
    Elevate,
    /// The same from the button in a note, which is there together with the one at the top.
    ElevateNote,
    /// Switches an entry on or off.
    Startup(Entry),
    /// Closes the menu or the question.
    Dismiss,
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub r: Rect,
    pub act: Act,
    /// For a right click.
    pub alt: Option<MenuOf>,
    /// For screen readers, and for the bubble where there is no text.
    pub label: String,
    pub role: crate::ui::Role,
    pub on: bool,
    /// It has only a picture, so a bubble says what it does.
    pub tip: bool,
}
/// What the view tells the window. Places are on the page as it is seen, in units of 96 to the inch.
#[derive(Default)]
pub struct Page {
    /// The last one that contains a point is hit. Whatever is under a menu or a question is left out.
    pub hits: Vec<Hit>,
    /// Where the window can be dragged, apart from the hits.
    pub caption: Rect,
    pub maximize: Rect,
    /// The part that scrolls, and how high all of it is.
    pub body: Option<(Rect, f32)>,
    /// The text of the search field, and its size.
    pub search: Option<(Rect, f32)>,
}
