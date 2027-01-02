//! What keys, the wheel and new readings do to the task manager. Nothing here asks Windows for anything, so all of it is
//! tested; what only the window can do comes back as an `Effect`.
use crate::tasks::*;
use smooth_core::edit::{Move, TextBox};
use smooth_core::stats::Instance;
use smooth_core::taskmgr::{Column, Line, Pick, Status};
use smooth_core::Rect;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Minimize,
    Maximize,
    Close,
    Run,
    End(Vec<Proc>),
    /// Whether it is to be on.
    Efficiency(Vec<Proc>, bool),
    ShowFile(String),
    Copy(String),
    Refresh,
    Windows,
    Startup(Startup),
    Elevate,
}
impl Effect {
    /// Whether it may fail only because the rights of an administrator are missing.
    pub fn barred(&self) -> bool {
        match self {
            Effect::End(all) | Effect::Efficiency(all, _) => all.iter().any(Proc::guarded),
            Effect::Startup(s) => s.locked,
            _ => false,
        }
    }
}

/// What the one with the rights of an administrator takes over from the one that started it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resume {
    /// The process to wait for, or 0.
    pub after: u32,
    pub tab: Tab,
    /// The process that was picked, and whether it stood for its whole app. With its start, because Windows may give its
    /// number to another one while it asks.
    pub pick: Option<(Instance, bool)>,
}
impl Resume {
    pub fn of(m: &Model, after: u32) -> Resume {
        let pick = m.pick.as_ref().and_then(|p| match p {
            Pick::App(key) => m.apps.iter().find(|a| a.key == *key)?.procs.first().map(|p| (p.id, true)),
            Pick::Proc(id) => Some((*id, false)),
        });
        Resume { after, tab: m.tab, pick }
    }
    pub fn text(&self) -> String {
        let tab = match self.tab {
            Tab::Processes => "processes",
            Tab::Performance => "performance",
            Tab::Startup => "startup",
        };
        let pick = self.pick.map_or(String::new(), |(id, app)| format!(" {}={}:{}", if app { "app" } else { "process" }, id.pid, id.started));
        format!("after={} tab={tab}{pick}", self.after)
    }
    pub fn parse<'a>(args: impl Iterator<Item = &'a str>) -> Resume {
        let mut r = Resume::default();
        for (k, v) in args.filter_map(|a| a.split_once('=')) {
            match (k, v) {
                ("after", n) => r.after = n.parse().unwrap_or(0),
                ("tab", "performance") => r.tab = Tab::Performance,
                ("tab", "startup") => r.tab = Tab::Startup,
                ("app" | "process", id) => {
                    let id = id.split_once(':').and_then(|(pid, started)| Some(Instance { pid: pid.parse().ok()?, started: started.parse().ok()? }));
                    r.pick = id.map(|id| (id, k == "app"));
                }
                _ => {}
            }
        }
        r
    }
    /// Picks what was picked, if it still runs, and returns it.
    pub fn pick(&self, m: &mut Model) -> Option<Pick> {
        let (id, whole) = self.pick?;
        let a = m.apps.iter().find(|a| a.procs.iter().any(|p| p.id == id))?;
        let p = if whole || a.procs.len() == 1 {
            Pick::App(a.key.clone())
        } else {
            m.order.open.insert(a.key.clone());
            Pick::Proc(id)
        };
        m.pick = Some(p.clone());
        Some(p)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Control {
    pub search: TextBox,
    pub to: f32,
    pub drag: Option<f32>,
}

pub fn most(page: &Page) -> f32 {
    page.body.map_or(0.0, |(r, all)| (all - r.h).max(0.0))
}

pub fn thumb(body: Rect, all: f32, scroll: f32) -> Option<Rect> {
    if all <= body.h + 0.5 || body.h <= 0.0 {
        return None;
    }
    let h = (body.h * body.h / all).clamp(24.0_f32.min(body.h), body.h);
    let y = body.y + (body.h - h) * (scroll / (all - body.h)).clamp(0.0, 1.0);
    Some(Rect { x: body.right() - 10.0, y, w: 8.0, h })
}

/// The processes of what is picked, as they are now.
fn procs(m: &Model, p: &Pick) -> Vec<Proc> {
    match p {
        Pick::App(k) => m.apps.iter().find(|a| a.key == *k).map(|a| a.procs.clone()).unwrap_or_default(),
        Pick::Proc(id) => m.apps.iter().flat_map(|a| &a.procs).find(|x| x.id == *id).cloned().into_iter().collect(),
    }
}
/// Whether the menu says that it is in the efficiency mode; then a click ends that.
pub fn efficient(procs: &[Proc]) -> bool {
    procs.iter().any(|p| p.status == Status::Efficient)
}

impl Control {
    fn keep(&mut self, page: &Page) {
        self.to = self.to.clamp(0.0, most(page));
    }
    /// A turn of the wheel by that many points of the page. A touchpad sends small steps that are already smooth.
    pub fn wheel(&mut self, m: &mut Model, page: &Page, by: f32, fine: bool) {
        self.to += by;
        self.keep(page);
        if fine {
            m.scroll = self.to;
        }
    }
    /// One step towards where the list is going. Says whether it is still on its way.
    pub fn glide(&mut self, m: &mut Model, page: &Page, seconds: f32) -> bool {
        self.keep(page);
        let gap = self.to - m.scroll;
        if gap.abs() < 0.5 {
            m.scroll = self.to;
            return false;
        }
        m.scroll += gap * (1.0 - (-seconds / 0.07).exp());
        true
    }
    /// The pointer went down there. Says whether the scroll bar took it.
    pub fn press_bar(&mut self, m: &mut Model, page: &Page, x: f32, y: f32) -> bool {
        let Some((body, all)) = page.body else { return false };
        let Some(t) = thumb(body, all, m.scroll) else { return false };
        if x < t.x - 4.0 || x > body.right() || y < body.y || y > body.bottom() {
            return false;
        }
        if y >= t.y && y < t.bottom() {
            self.drag = Some(y - t.y);
        } else {
            self.to += if y < t.y { -body.h } else { body.h };
            self.keep(page);
        }
        true
    }
    pub fn drag_bar(&mut self, m: &mut Model, page: &Page, y: f32) -> bool {
        let (Some(grab), Some((body, all))) = (self.drag, page.body) else { return false };
        let Some(t) = thumb(body, all, m.scroll) else { return false };
        let room = (body.h - t.h).max(1.0);
        self.to = ((y - grab - body.y) / room).clamp(0.0, 1.0) * most(page);
        m.scroll = self.to;
        true
    }

    /// A click, a key or a screen reader asked for this. `at` is where, for a menu.
    pub fn apply(&mut self, m: &mut Model, act: &Act, at: (f32, f32)) -> Option<Effect> {
        let pick = m.pick.clone();
        match act {
            Act::Minimize => return Some(Effect::Minimize),
            Act::Maximize => return Some(Effect::Maximize),
            Act::Close => return Some(Effect::Close),
            Act::Tab(t) => {
                if m.tab != *t {
                    m.tab = *t;
                    m.scroll = 0.0;
                    self.to = 0.0;
                }
                m.menu = None;
            }
            Act::Meter(x) => m.meter = *x,
            Act::Sort(c) => {
                if m.order.by == *c {
                    m.order.up ^= true;
                } else {
                    m.order.by = *c;
                    // Names from A, numbers from the largest.
                    m.order.up = matches!(c, Column::Name | Column::Status | Column::Pid);
                }
            }
            Act::Fold(g) => flip(&mut m.order.folded, *g),
            Act::Open(key) => flip(&mut m.order.open, key.clone()),
            Act::Pick(p) => {
                m.pick = Some(p.clone());
                m.menu = None;
            }
            Act::Search => {
                let n = self.search.len();
                self.search.place(n, false);
                m.caret = Some((n, n));
            }
            Act::ClearSearch => {
                self.search.set("");
                m.order.search.clear();
                m.caret = Some((0, 0));
                self.to = 0.0;
            }
            Act::Run => return Some(Effect::Run),
            Act::End => {
                let p = pick?;
                m.menu = None;
                let all = procs(m, &p);
                if let Pick::App(key) = &p {
                    let may: Vec<Proc> = all.iter().filter(|p| p.may_end).cloned().collect();
                    if let Some(a) = m.apps.iter().find(|a| a.key == *key).filter(|_| all.len() > 1 && !may.is_empty()) {
                        m.ask = Some(Ask::End(p.clone(), a.name.clone(), may));
                        return None;
                    }
                }
                return (!all.is_empty()).then_some(Effect::End(all));
            }
            Act::EndNow(p) => {
                let all = match m.ask.take() {
                    Some(Ask::End(_, _, asked)) => asked,
                    None => procs(m, p),
                };
                m.menu = None;
                return (!all.is_empty()).then_some(Effect::End(all));
            }
            Act::Efficiency(p) => {
                m.menu = None;
                let all = procs(m, p);
                let on = !efficient(&all);
                return (!all.is_empty()).then_some(Effect::Efficiency(all, on));
            }
            Act::ShowFile(f) => {
                m.menu = None;
                return Some(Effect::ShowFile(f.clone()));
            }
            Act::CopyPath(f) => {
                m.menu = None;
                return Some(Effect::Copy(f.clone()));
            }
            Act::Refresh => return Some(Effect::Refresh),
            Act::Pause => m.paused ^= true,
            Act::More => {
                m.menu = if m.menu.as_ref().is_some_and(|x| x.of == MenuOf::More) { None } else { Some(Menu { at, of: MenuOf::More }) };
            }
            Act::Windows => {
                m.menu = None;
                return Some(Effect::Windows);
            }
            Act::Elevate | Act::ElevateNote => {
                m.menu = None;
                return Some(Effect::Elevate);
            }
            Act::Startup(e) => {
                m.menu = None;
                return m.startup.iter().find(|s| s.key() == *e).cloned().map(Effect::Startup);
            }
            Act::Dismiss => {
                m.menu = None;
                m.ask = None;
            }
        }
        None
    }
    pub fn menu(&mut self, m: &mut Model, of: MenuOf, at: (f32, f32)) {
        if let MenuOf::Row(p) = &of {
            m.pick = Some(p.clone());
        }
        m.menu = Some(Menu { at, of });
    }

    pub fn key(&mut self, m: &mut Model, page: &Page, vk: u16, k: Mods) -> Option<Effect> {
        let v = VIRTUAL_KEY(vk);
        let typing = m.caret.is_some();
        if m.ask.is_some() {
            return match v {
                VK_ESCAPE => self.apply(m, &Act::Dismiss, (0.0, 0.0)),
                VK_TAB => {
                    self.tab(m, page, k.shift);
                    None
                }
                VK_RETURN | VK_SPACE => self.press(m, page),
                _ => None,
            };
        }
        if m.menu.is_some() {
            return match v {
                VK_ESCAPE | VK_APPS => self.apply(m, &Act::Dismiss, (0.0, 0.0)),
                VK_TAB | VK_DOWN => {
                    self.tab(m, page, k.shift && v == VK_TAB);
                    None
                }
                VK_UP => {
                    self.tab(m, page, true);
                    None
                }
                VK_RETURN | VK_SPACE => self.press(m, page),
                _ => None,
            };
        }
        match v {
            VK_ESCAPE if !self.search.is_empty() => return self.apply(m, &Act::ClearSearch, (0.0, 0.0)),
            VK_ESCAPE if typing => m.caret = None,
            VK_ESCAPE => m.focus = None,
            VK_F if k.ctrl => {
                self.search.select_all();
                m.caret = Some((self.search.caret, self.search.anchor));
                m.focus = Some(Act::Search);
            }
            VK_TAB if k.ctrl => {
                let all = [Tab::Processes, Tab::Performance, Tab::Startup];
                let i = all.iter().position(|t| *t == m.tab).unwrap_or(0);
                let next = all[(i + if k.shift { all.len() - 1 } else { 1 }) % all.len()];
                return self.apply(m, &Act::Tab(next), (0.0, 0.0));
            }
            VK_TAB => self.tab(m, page, k.shift),
            VK_F5 => return Some(Effect::Refresh),
            VK_F10 if k.shift => self.row_menu(m, page),
            VK_APPS => self.row_menu(m, page),
            VK_C if k.ctrl && typing && self.search.selection().0 != self.search.selection().1 => return Some(Effect::Copy(self.search.selected())),
            VK_C if k.ctrl => return path(m, m.pick.as_ref()?).map(Effect::Copy),
            VK_A if k.ctrl && typing => self.search.select_all(),
            VK_RETURN | VK_SPACE if !typing || m.focus.as_ref().is_some_and(|f| *f != Act::Search) => {
                if m.focus.is_some() {
                    return self.press(m, page);
                }
                if v == VK_RETURN {
                    if let Some(Pick::App(key)) = m.pick.clone() {
                        if m.apps.iter().any(|a| a.key == key && a.procs.len() > 1) {
                            flip(&mut m.order.open, key);
                        }
                    }
                }
            }
            VK_DELETE if typing => self.search.delete(Move::Right),
            VK_BACK if typing => self.search.delete(if k.ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => return self.apply(m, &Act::End, (0.0, 0.0)),
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END if typing => {
                let go = match (v, k.ctrl) {
                    (VK_LEFT, false) => Move::Left,
                    (VK_LEFT, true) => Move::WordLeft,
                    (VK_RIGHT, false) => Move::Right,
                    (VK_RIGHT, true) => Move::WordRight,
                    (VK_HOME, _) => Move::Start,
                    _ => Move::End,
                };
                let go = match (m.rtl, go) {
                    (true, Move::Left) => Move::Right,
                    (true, Move::Right) => Move::Left,
                    (true, Move::WordLeft) => Move::WordRight,
                    (true, Move::WordRight) => Move::WordLeft,
                    (_, g) => g,
                };
                self.search.go(go, k.shift);
            }
            VK_UP | VK_DOWN => self.step(m, page, if v == VK_UP { -1 } else { 1 }),
            VK_HOME => self.step(m, page, isize::MIN),
            VK_END => self.step(m, page, isize::MAX),
            VK_PRIOR | VK_NEXT => {
                let h = page.body.map_or(0.0, |b| b.0.h);
                self.to += if v == VK_PRIOR { -h } else { h };
                self.keep(page);
            }
            VK_LEFT | VK_RIGHT => self.fold(m, page, (v == VK_RIGHT) != m.rtl),
            _ => return None,
        }
        if typing && m.caret.is_some() {
            self.typed(m);
        }
        None
    }
    pub fn char(&mut self, m: &mut Model, c: char) {
        if c.is_control() || m.menu.is_some() || m.ask.is_some() || m.tab != Tab::Processes {
            return;
        }
        if m.caret.is_none() {
            let n = self.search.len();
            self.search.place(n, false);
            m.focus = None;
        }
        self.search.insert(&c.to_string());
        self.typed(m);
    }
    pub fn set_search(&mut self, m: &mut Model, text: &str) {
        self.search.set(text);
        self.typed(m);
    }
    fn typed(&mut self, m: &mut Model) {
        m.caret = Some((self.search.caret, self.search.anchor));
        if m.order.search != self.search.text {
            m.order.search = self.search.text.clone();
            self.to = 0.0;
            m.scroll = 0.0;
        }
    }
    fn press(&mut self, m: &mut Model, page: &Page) -> Option<Effect> {
        let act = m.focus.clone()?;
        let at = page.hits.iter().find(|h| h.act == act).map_or((0.0, 0.0), |h| (h.r.x, h.r.bottom()));
        let e = self.apply(m, &act, at);
        // What was pressed may be gone now, as in a menu.
        if !stops(page).contains(&act) || m.menu.is_none() && matches!(act, Act::EndNow(_) | Act::Dismiss) {
            m.focus = None;
        }
        e
    }
    fn tab(&mut self, m: &mut Model, page: &Page, back: bool) {
        let all = stops(page);
        if all.is_empty() {
            return;
        }
        let at = m.focus.as_ref().and_then(|f| all.iter().position(|a| a == f || matches!((a, f), (Act::Pick(_), Act::Pick(_)))));
        let i = match (at, back) {
            (None, false) => 0,
            (None, true) => all.len() - 1,
            (Some(i), false) => (i + 1) % all.len(),
            (Some(i), true) => (i + all.len() - 1) % all.len(),
        };
        let next = all[i].clone();
        if let Act::Pick(p) = &next {
            m.pick = Some(p.clone());
        }
        m.caret = (next == Act::Search).then_some((self.search.caret, self.search.anchor));
        m.focus = Some(next);
    }
    fn row_menu(&mut self, m: &mut Model, page: &Page) {
        let Some(p) = m.pick.clone() else { return };
        let at = page.hits.iter().find(|h| h.act == Act::Pick(p.clone())).map(|h| (h.r.x + 24.0, h.r.bottom())).or(page.body.map(|b| (b.0.x + 24.0, b.0.y))).unwrap_or_default();
        self.menu(m, MenuOf::Row(p), at);
    }
    fn step(&mut self, m: &mut Model, page: &Page, by: isize) {
        let rows: Vec<usize> = (0..m.lines.len()).filter(|i| pick_of(m, *i).is_some()).collect();
        if rows.is_empty() {
            return;
        }
        let at = m.pick.as_ref().and_then(|p| rows.iter().position(|i| pick_of(m, *i).as_ref() == Some(p)));
        let to = match (at, by) {
            (_, isize::MIN) => 0,
            (_, isize::MAX) => rows.len() - 1,
            (None, b) if b < 0 => rows.len() - 1,
            (None, _) => 0,
            (Some(i), b) => i.saturating_add_signed(b).min(rows.len() - 1),
        };
        m.pick = pick_of(m, rows[to]);
        if m.focus.as_ref().is_some_and(|f| matches!(f, Act::Pick(_))) {
            m.focus = m.pick.clone().map(Act::Pick);
        }
        self.reveal(m, page, rows[to]);
    }
    fn fold(&mut self, m: &mut Model, page: &Page, open: bool) {
        let Some(at) = m.pick.as_ref().and_then(|p| line_of(m, p)) else { return };
        match m.lines[at] {
            Line::App(a) => {
                let key = m.apps[a].key.clone();
                let is_open = m.order.open.contains(&key);
                if m.apps[a].procs.len() > 1 {
                    if open != is_open {
                        flip(&mut m.order.open, key);
                    } else if open {
                        self.step(m, page, 1);
                    }
                }
            }
            Line::Proc(a, _) if !open => {
                let p = Pick::App(m.apps[a].key.clone());
                if let Some(i) = line_of(m, &p) {
                    self.reveal(m, page, i);
                }
                m.pick = Some(p);
            }
            _ => {}
        }
    }
    /// Scroll so that line `i` can be seen. Rows that are out of sight have no hit, so their place is worked out from those
    /// that have one.
    pub fn reveal(&mut self, m: &Model, page: &Page, i: usize) {
        let Some((body, _)) = page.body else { return };
        let rows: Vec<(usize, Rect)> = page.hits.iter().filter_map(|h| if let Act::Pick(p) = &h.act { line_of(m, p).map(|l| (l, h.r)) } else { None }).collect();
        let r = match rows.iter().find(|(l, _)| *l == i) {
            Some((_, r)) => *r,
            None => {
                let Some(&(l, r)) = rows.iter().min_by_key(|(l, _)| l.abs_diff(i)) else { return };
                let tall = rows.windows(2).find(|w| w[1].0 == w[0].0 + 1).map_or(r.h, |w| w[1].1.y - w[0].1.y).max(1.0);
                Rect { y: r.y + (i as f32 - l as f32) * tall, ..r }
            }
        };
        // Places are on the page as it is seen; `to` may already be ahead of what is seen.
        let ahead = self.to - m.scroll;
        let y = r.y - ahead;
        if y < body.y {
            self.to += y - body.y;
        } else if y + r.h > body.bottom() {
            self.to += y + r.h - body.bottom();
        }
        self.keep(page);
    }
}

fn flip<T: std::hash::Hash + Eq>(set: &mut std::collections::HashSet<T>, v: T) {
    if !set.remove(&v) {
        set.insert(v);
    }
}

/// What Tab goes through: everything that can be pressed and has a name, but the rows only once. What has no name, such as
/// the shade behind a menu, is no control.
fn stops(page: &Page) -> Vec<Act> {
    let mut row = false;
    let mut out = Vec::new();
    for h in page.hits.iter().filter(|h| !h.label.is_empty()) {
        match &h.act {
            Act::Pick(_) if row => continue,
            Act::Pick(_) => row = true,
            Act::Open(_) | Act::Fold(_) => continue,
            _ => {}
        }
        if !out.contains(&h.act) {
            out.push(h.act.clone());
        }
    }
    out
}

pub fn pick_of(m: &Model, line: usize) -> Option<Pick> {
    match *m.lines.get(line)? {
        Line::App(a) => Some(Pick::App(m.apps.get(a)?.key.clone())),
        Line::Proc(a, p) => Some(Pick::Proc(m.apps.get(a)?.procs.get(p)?.id)),
        Line::Group(..) => None,
    }
}
pub fn line_of(m: &Model, p: &Pick) -> Option<usize> {
    (0..m.lines.len()).find(|i| pick_of(m, *i).as_ref() == Some(p))
}
pub fn path(m: &Model, p: &Pick) -> Option<String> {
    let exe = match p {
        Pick::App(key) => m.apps.iter().find(|a| a.key == *key).map(|a| a.exe.clone()),
        Pick::Proc(id) => m.apps.iter().flat_map(|a| &a.procs).find(|x| x.id == *id).map(|x| x.exe.clone()),
    }?;
    Some(exe).filter(|e| e.contains('\\'))
}
/// The pick is still there after a new reading, or the next best thing: the app of a process that ended.
pub fn keep_pick(m: &mut Model, old: &[smooth_core::taskmgr::App]) {
    let Some(p) = m.pick.clone() else { return };
    if line_of(m, &p).is_some() || matches!(&p, Pick::App(k) if m.apps.iter().any(|a| a.key == *k)) {
        return;
    }
    m.pick = match p {
        Pick::Proc(id) => old.iter().find(|a| a.procs.iter().any(|x| x.id == id)).map(|a| a.key.clone()).filter(|k| m.apps.iter().any(|a| a.key == *k)).map(Pick::App),
        Pick::App(_) => None,
    };
}

pub fn record(h: &mut History, s: &smooth_platform::stats::Stats) {
    const KEEP: usize = 60;
    let push = |q: &mut std::collections::VecDeque<f32>, v: f32| {
        q.push_back(v);
        while q.len() > KEEP {
            q.pop_front();
        }
    };
    push(&mut h.cpu, s.cpu);
    push(&mut h.memory, if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 });
    push(&mut h.down, s.down as f32);
    push(&mut h.up, s.up as f32);
    h.disks.retain(|c, _| s.disks.iter().any(|d| d.letter == *c));
    for d in &s.disks {
        push(h.disks.entry(d.letter).or_default(), d.busy);
    }
    h.gpus.resize_with(s.gpus.len(), Default::default);
    for (q, g) in h.gpus.iter_mut().zip(&s.gpus) {
        push(q, g.load);
    }
}

/// Where the window was, in pixels of the desktop, and at which scaling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
    pub maximized: bool,
}
impl Place {
    pub fn text(&self) -> String {
        format!("{} {} {} {} {} {}\n", self.x, self.y, self.w, self.h, self.dpi, self.maximized as u8)
    }
    pub fn parse(t: &str) -> Option<Place> {
        let n: Vec<i32> = t.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let &[x, y, w, h, dpi, max] = n.as_slice() else { return None };
        (w > 0 && h > 0 && dpi >= 48).then_some(Place { x, y, w, h, dpi: dpi as u32, maximized: max == 1 })
    }
}
/// A screen: its working area in pixels, and its scaling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub work: (i32, i32, i32, i32),
    pub dpi: u32,
    pub primary: bool,
}
/// Where the window opens: where it was if that screen is still there and the caption can be reached, otherwise in the
/// middle of the main screen. Returns the place and the scaling of the screen it is on.
pub fn restore(saved: Option<Place>, screens: &[Screen]) -> Place {
    let main = screens.iter().find(|s| s.primary).or(screens.first()).copied().unwrap_or(Screen { work: (0, 0, 1280, 720), dpi: 96, primary: true });
    let fit = |s: Screen, w: i32, h: i32, x: i32, y: i32| {
        let (wx, wy, ww, wh) = s.work;
        let least = |v: f32, by: u32| (v * by as f32 / 96.0).round() as i32;
        let (w, h) = (w.clamp(least(view::LEAST.0, s.dpi).min(ww), ww), h.clamp(least(view::LEAST.1, s.dpi).min(wh), wh));
        (x.clamp(wx, wx + ww - w), y.clamp(wy, wy + wh - h), w, h)
    };
    let back = saved.and_then(|p| {
        let strip = |s: Screen| {
            let (wx, wy, ww, wh) = s.work;
            let across = (p.x + p.w - 140).min(wx + ww) - p.x.max(wx);
            let down = (p.y + 32).min(wy + wh) - p.y.max(wy);
            across.max(0) as i64 * down.max(0) as i64
        };
        let s = *screens.iter().filter(|s| strip(**s) >= 60 * 16).max_by_key(|s| strip(**s))?;
        let k = s.dpi as f32 / p.dpi as f32;
        let (w, h) = ((p.w as f32 * k).round() as i32, (p.h as f32 * k).round() as i32);
        let (x, y, w, h) = fit(s, w, h, p.x, p.y);
        Some(Place { x, y, w, h, dpi: s.dpi, maximized: p.maximized })
    });
    back.unwrap_or_else(|| {
        let s = main;
        let (wx, wy, ww, wh) = s.work;
        let size = |v: f32| (v * s.dpi as f32 / 96.0).round() as i32;
        let margin = size(24.0);
        let (w, h) = (size(view::SIZE.0).min(ww - 2 * margin), size(view::SIZE.1).min(wh - 2 * margin));
        let (x, y, w, h) = fit(s, w, h, wx + (ww - w) / 2, wy + (wh - h) / 2);
        Place { x, y, w, h, dpi: s.dpi, maximized: false }
    })
}

/// What the edge of the window is at a point of the page, for Windows: it moves and sizes the window there itself, and
/// shows its snap layouts over the maximise button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Client,
    Caption,
    Maximize,
    Top,
    TopLeft,
    TopRight,
}
/// `frame` is how thick the edge for sizing is, in points of the page.
pub fn edge(page: &Page, w: f32, x: f32, y: f32, frame: f32, maximized: bool) -> Edge {
    if !maximized && y < frame {
        return if x < frame * 2.0 {
            Edge::TopLeft
        } else if x >= w - frame * 2.0 {
            Edge::TopRight
        } else {
            Edge::Top
        };
    }
    if page.maximize.contains(x, y) {
        return Edge::Maximize;
    }
    if page.caption.contains(x, y) && !page.hits.iter().any(|h| h.r.contains(x, y)) {
        return Edge::Caption;
    }
    Edge::Client
}

/// Whether a window of that size is covered by those in front of it. All are in pixels of the desktop: left, top, right,
/// bottom.
pub fn covered(me: (i32, i32, i32, i32), above: &[(i32, i32, i32, i32)]) -> bool {
    let cut = |r: (i32, i32, i32, i32)| (r.0.max(me.0), r.1.max(me.1), r.2.min(me.2), r.3.min(me.3));
    let over: Vec<_> = above.iter().map(|r| cut(*r)).filter(|r| r.0 < r.2 && r.1 < r.3).collect();
    if me.0 >= me.2 || me.1 >= me.3 {
        return true;
    }
    if over.is_empty() {
        return false;
    }
    let mut xs: Vec<i32> = over.iter().flat_map(|r| [r.0, r.2]).chain([me.0, me.2]).collect();
    let mut ys: Vec<i32> = over.iter().flat_map(|r| [r.1, r.3]).chain([me.1, me.3]).collect();
    xs.sort_unstable();
    xs.dedup();
    ys.sort_unstable();
    ys.dedup();
    xs.windows(2).all(|x| ys.windows(2).all(|y| over.iter().any(|r| r.0 <= x[0] && x[1] <= r.2 && r.1 <= y[0] && y[1] <= r.3)))
}

#[cfg(test)]
mod tests;
