//! The lists of programs in the panels of memory, processor and graphics card: what somebody does with a row, and what is known
//! about the programs besides the numbers. The pictures are in `views/programs.rs`.
use crate::app::{App, Tick};
use crate::jobs::{self, Link, Msg};
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::Place;
use crate::ui::Spot;
use crate::views::topic;
use smooth_core::i18n::tr;
use smooth_core::programs::{self, Aside, Hold, Look, Slowed, Used, Work, HOLD};
use smooth_core::stats::Instance;
use smooth_core::tasks::media_owner;
use smooth_platform::stats::{self, By, Process};
use smooth_platform::{again, programs as os, util, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What can be done with a program from its row or its menu.
#[derive(Clone)]
pub enum Do {
    /// Show what it is made of, or put that away. `true`: from the lines below the list.
    Row(String, bool),
    /// From the x of its row, and whether that is below the list, or from its menu.
    Close(Process, Option<bool>),
    /// All that nobody has used for a while.
    CloseIdle,
    Restart(Process),
    /// Let it take its time, or no longer.
    Slow(Process),
    /// Only after it was held, see `App::held_long`.
    End(Process),
    GiveBack,
}
pub enum Ended {
    No,
    Yes,
    /// `false`: not each of them.
    StartedAgain(bool),
}
/// News from threads.
pub enum Told {
    /// What came of the program that is to start again, the app it belongs to and what it is called.
    Closed(Ended, String, String),
    /// The memory may look different now.
    Changed,
}

pub struct Programs {
    /// The path of the program whose row is open, and of the one that is pointed at or has the keyboard. `true`: below the list.
    pub open: Option<String>,
    pub over: Option<(String, bool)>,
    pub from: Option<(i32, i32)>,
    /// The lines below the list.
    pub aside: Vec<Aside>,
    /// What all of them take of the processor, once that is known.
    pub load: Option<f32>,
    /// What the panel lists them by.
    pub by: By,
    pub slowed: Slowed,
    /// For pictures: how far "Hold to end task" has filled up.
    pub filled: Option<f32>,
    used: Used,
    began: Instant,
    /// How many lists there were since the panel opened, and what each has worked since.
    looks: u32,
    work: Work,
    held: Hold<Process>,
}
impl Default for Programs {
    fn default() -> Self {
        Programs {
            open: None,
            over: None,
            from: None,
            aside: vec![],
            load: None,
            by: By::Memory,
            slowed: Slowed::default(),
            filled: None,
            used: Used::default(),
            began: Instant::now(),
            looks: 0,
            work: Work::default(),
            held: Hold::default(),
        }
    }
}
impl Programs {
    fn now(&self) -> i64 {
        self.began.elapsed().as_secs() as i64
    }
    /// Another window has come to the front.
    pub fn front(&mut self, window: isize) {
        self.used.front(wins::root_owner(window), self.now());
    }
    pub fn windows(&mut self, all: &[wins::Win]) {
        self.used.windows(all.iter().map(|w| w.hwnd), self.now());
    }
    /// The panel is gone, or another one opens.
    pub fn closed(&mut self) {
        (self.open, self.over, self.looks, self.work) = (None, None, 0, Work::default());
        self.aside.clear();
    }
    pub fn opened(&self, exe: &str) -> bool {
        self.open.as_ref().is_some_and(|o| o.eq_ignore_ascii_case(exe))
    }
    /// The bar ends, and nobody else knows how important each was.
    pub fn leave(&mut self) {
        let all = self.slowed.all();
        self.slowed.back(&all, os::back);
    }
    /// There was no list yet.
    pub fn fresh(&self) -> bool {
        self.looks == 0
    }
    /// How much each works is known from the second list on.
    pub fn unsure(&self) -> bool {
        self.by != By::Memory && self.looks < 2
    }
}

/// Whether its windows can be closed from here. One that runs as administrator does not listen to us.
pub fn closes(p: &Process) -> bool {
    p.window && !p.elevated
}
/// Its windows and whose each is, as it is at this moment. The list or a menu may be old.
fn windows_now(st: &State, p: &Process) -> Vec<(isize, Instance)> {
    programs::still_theirs(&p.all, st.wins.iter().map(|w| (w.hwnd, w.pid)), wins::process, os::started)
}
fn windows_of<'a>(st: &'a State, p: &'a Process) -> impl Iterator<Item = &'a wins::Win> {
    st.wins.iter().filter(|w| p.all.iter().any(|i| i.pid == w.pid))
}
/// The app a program is shown as: that of its window, or the one with the same file.
fn app(st: &State, p: &Process) -> String {
    windows_of(st, p).find_map(|w| st.owner.get(&w.hwnd)).cloned().unwrap_or_else(|| st.app_of(p.exe.clone()))
}
fn looks<'a>(st: &'a State) -> impl Iterator<Item = Look<'a>> {
    let all = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let playing: Vec<&str> = st.players.iter().filter(|p| p.playing).filter_map(|p| media_owner(&p.app, all.clone())).collect();
    let now = st.programs.now();
    st.top.iter().map(move |p| {
        let windows: Vec<isize> = windows_of(st, p).map(|w| w.hwnd).collect();
        let unused = st.programs.used.unused(&windows, now);
        Look {
            p,
            may: stats::may_end(p),
            front: !windows.is_empty() && unused.is_none(),
            plays: windows.iter().any(|w| st.owner.get(w).is_some_and(|o| playing.contains(&o.as_str()))),
            unused,
            average: st.programs.work.average(&p.exe),
        }
    })
}
/// A new list has come.
pub fn listed(st: &mut State, now: Vec<Process>, by: By) {
    let points = st.programs.over.is_some();
    // What somebody aims at stays where it is.
    let aims = !st.programs.unsure() && st.programs.looks > 0 && (st.programs.over.is_some() || st.programs.open.is_some());
    st.programs.by = by;
    st.programs.looks += 1;
    if !st.programs.unsure() {
        st.programs.load = Some(st.stats.programs.1);
    }
    let at = st.programs.began.elapsed().as_secs_f64();
    st.programs.work.look(now.iter().map(|p| (p.exe.as_str(), p.cpu)), at);
    st.top = if aims { programs::keep(&st.top, now, points) } else { now };
    if by == By::Gpu {
        // One that asks nothing of the card now is not in the list either.
        for p in st.top.iter_mut().filter(|p| p.gone && !os::ended(&p.all, Duration::ZERO)) {
            (p.gone, p.gpu) = (false, 0.0);
        }
    }
    if !st.top.iter().any(|p| st.programs.opened(&p.exe)) {
        st.programs.open = None;
    }
    // What a slow program has started since then is slow, too.
    for p in st.top.iter().filter(|p| !p.gone) {
        if st.programs.slowed.on(p) {
            st.programs.slowed.slow(&p.all, os::slow);
        }
    }
    let aside = match by {
        // The first list does not know yet who is at work.
        By::Memory if st.programs.looks > 1 => programs::idle(looks(st)),
        By::Cpu => programs::busy(looks(st)),
        _ => vec![],
    };
    st.programs.aside = if aims { programs::keep_aside(&st.programs.aside, aside, points) } else { aside };
}
fn left(st: &mut State) {
    programs::let_go(&mut st.top);
    if !st.top.iter().any(|p| st.programs.opened(&p.exe)) {
        st.programs.open = None;
    }
}
/// Ask what the programs in sight are called, if nobody knows.
pub fn describe(st: &mut State, link: &Link) {
    let unknown: Vec<String> = crate::views::programs::shown(st).filter(|p| p.exe.contains('\\') && !st.names.contains_key(&p.exe) && st.app(&app(st, p)).is_none()).map(|p| p.exe.clone()).collect();
    for exe in unknown {
        st.names.insert(exe.clone(), util::file_stem(&exe));
        jobs::describe(link, exe);
    }
}
/// What people call it.
pub fn name(st: &State, exe: &str) -> String {
    match programs::known(exe) {
        Some(n) => tr(n).into(),
        None => st.app_name(&st.app_of(exe.into())),
    }
}
/// A finger does not see the x before it touches it, so for a finger the whole row is the row.
pub fn tapped(act: Act, finger: bool) -> Act {
    match act {
        // The one in the menu says what it does.
        Act::Programs(Do::Close(p, Some(below))) if finger => Act::Programs(Do::Row(p.exe, below)),
        act => act,
    }
}
/// What a spot fills up for.
fn holds(spot: &Spot) -> Option<&Process> {
    match &spot.act {
        Act::Programs(Do::End(p)) => Some(p),
        _ => None,
    }
}

impl App {
    /// The row under the pointer or with the keyboard shows an x.
    pub fn over_program(&mut self) {
        let at = self.pointer();
        // It still is where it clicked, and somebody who only looks wants to see the list move.
        let points = smooth_core::tasks::pointer_moved(&mut self.st.programs.from, at);
        let places = [self.hover.filter(|_| points).and_then(|(w, s, p)| Some((w, s, p?))), self.focus];
        let over = places.into_iter().flatten().find_map(|(w, slot, p)| {
            let n = self.screens.iter().position(|s| s.input == w)?;
            match &self.screens[n].spot(slot, p)?.0.act {
                Act::Programs(Do::Row(exe, below)) => Some((exe.clone(), *below)),
                Act::Programs(Do::Close(p, Some(below))) => Some((p.exe.clone(), *below)),
                _ => None,
            }
        });
        if over != self.st.programs.over {
            self.st.programs.over = over;
            if self.st.programs.over.is_none() {
                left(&mut self.st);
            }
            self.dirty |= topic::MEMORY;
        }
    }
    fn close_program(&mut self, p: &Process) {
        windows_now(&self.st, p).into_iter().for_each(|w| wins::close(w.0));
        self.after(Tick::Windows, 200);
        self.after(Tick::Stats, 400);
    }
    pub fn program(&mut self, what: Do) {
        match what {
            Do::Row(exe, _) if self.st.top.iter().any(|p| p.gone && p.exe == exe) => {}
            Do::Row(exe, _) => {
                self.st.programs.open = Some(exe).filter(|e| !self.st.programs.opened(e));
                self.dirty |= topic::MEMORY;
                // Its parts come with the next list. How much each works needs a moment to be told.
                self.later(Tick::Stats, if self.st.programs.by == By::Memory { 0 } else { 250 });
            }
            Do::Close(p, _) => self.close_program(&p),
            Do::CloseIdle => {
                let idle: Vec<Process> = crate::views::programs::below(&self.st).filter(|(p, _)| !p.gone).map(|(p, _)| p.clone()).collect();
                idle.iter().for_each(|p| self.close_program(p));
            }
            Do::Restart(p) => {
                let mut main: Vec<Instance> = windows_now(&self.st, &p).into_iter().map(|w| w.1).collect();
                main.sort_by_key(|i| (i.started, i.pid));
                main.dedup();
                let (id, name) = (app(&self.st, &p), name(&self.st, &p.exe));
                if main.is_empty() {
                    return;
                }
                if !again::allowed(&main) {
                    return self.say(tr("Windows did not allow it"), &name);
                }
                let Some(ways) = again::read(&main) else { return self.say(tr("Windows did not allow it"), &name) };
                self.close_program(&p);
                let link = self.link.clone();
                util::thread("restart", move || {
                    let ended = os::ended(&main, Duration::from_secs(15)).then(|| {
                        // Each of them, for two profiles of a browser may be two programs.
                        let started: Vec<bool> = ways.into_iter().filter_map(again::Way::start).collect();
                        if started.contains(&true) {
                            Ended::StartedAgain(!started.contains(&false))
                        } else {
                            Ended::Yes
                        }
                    });
                    link.send(Msg::Program(Told::Closed(ended.unwrap_or(Ended::No), id, name)));
                });
            }
            Do::Slow(p) => {
                let slowed = &mut self.st.programs.slowed;
                if slowed.on(&p) {
                    slowed.back(&p.all, os::back);
                } else if !stats::may_end(&p) || !slowed.slow(&p.all, os::slow) {
                    self.say(tr("Windows did not allow it"), &name(&self.st, &p.exe));
                }
            }
            Do::End(_) => {}
            Do::GiveBack if self.run.hands_off => {}
            Do::GiveBack => {
                let link = self.link.clone();
                util::thread("give back", move || {
                    os::give_back();
                    link.send(Msg::Program(Told::Changed));
                });
            }
        }
    }
    pub fn program_told(&mut self, told: Told) {
        match told {
            Told::Closed(Ended::Yes, id, _) => self.act(Act::Launch(id), self.keyboard()),
            Told::Closed(Ended::StartedAgain(each), id, name) => {
                self.expect();
                self.close(false);
                self.starts(&id);
                if !each {
                    self.say(tr("Windows did not allow it"), &name);
                }
            }
            Told::Closed(Ended::No, _, name) => self.say(&tr("{} is still open").replace("{}", &name), tr("It may be asking whether to save something")),
            Told::Changed if self.waiting(Tick::Stats) => self.later(Tick::Stats, 0),
            Told::Changed => {}
        }
    }

    // Holding a line of a menu until it does something.

    fn begin_hold(&mut self, n: usize, slot: Slot, p: Process) {
        self.st.programs.held.begin(p, Instant::now());
        // A little later than it counts, or the look would come too early.
        self.later(Tick::Held, HOLD.as_millis() as u64 + 10);
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.fill(cx, true));
    }
    fn stop_hold(&mut self) {
        if !self.st.programs.held.stop() {
            return;
        }
        self.cancel(Tick::Held);
        for n in 0..self.screens.len() {
            let _ = self.screens[n].with(&self.st, self.motion, Slot::Menu, |cx, s| s.page.fill(cx, false));
        }
    }
    /// Something is pressed or let go, by the mouse or a finger.
    pub fn hold(&mut self, n: usize, slot: Slot, place: Place, on: bool) {
        match self.screens[n].spot(slot, place).and_then(|(s, _)| holds(s).cloned()).filter(|_| on) {
            Some(p) => self.begin_hold(n, slot, p),
            None => self.stop_hold(),
        }
    }
    /// Whether the pointer that holds is still where it was pressed.
    pub fn holds_still(&mut self, n: usize) {
        if let crate::input::Grab::Press { slot: Slot::Menu, place, .. } = &self.grab {
            let (x, y) = self.screens[n].desktop_point(self.last.0, self.last.1);
            if self.screens[n].hit(&self.st, x, y) != Some((Slot::Menu, Some(*place))) {
                self.stop_hold();
            }
        }
    }
    /// Enter or Space on a line that wants to be held. `again`: the key repeats, so it still is.
    pub fn holds_key(&mut self, k: u16, again: bool) -> bool {
        if ![VK_RETURN.0, VK_SPACE.0].contains(&k) {
            self.stop_hold();
            return false;
        }
        let Some((w, slot, place)) = self.focus else { return false };
        let Some(n) = self.screens.iter().position(|s| s.input == w) else { return false };
        let Some(p) = self.screens[n].spot(slot, place).and_then(|(s, _)| holds(s).cloned()) else { return false };
        if !again {
            self.begin_hold(n, slot, p);
        }
        self.key_used = true;
        true
    }
    pub fn let_key_go(&mut self) {
        if matches!(self.grab, crate::input::Grab::None) && self.finger.is_none() {
            self.stop_hold();
        }
    }
    pub fn held_long(&mut self) {
        let Some(p) = self.st.programs.held.done(Instant::now()) else { return };
        if self.shown.menu.as_ref().map(|m| &m.what) != Some(&What::Menu(Menu::Program(p.clone()))) {
            return;
        }
        if !matches!(self.grab, crate::input::Grab::None) {
            crate::win::capture(None);
            self.let_go();
        }
        self.spend_finger();
        self.close_menu();
        if !stats::end(&p) {
            self.say(tr("Windows did not allow it"), &name(&self.st, &p.exe));
        }
        self.later(Tick::Stats, 200);
    }
}
