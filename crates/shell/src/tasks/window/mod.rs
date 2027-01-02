//! The window of the task manager: a program of its own, with a caption it paints itself as the apps of Windows 11 do.
//! Readings come from a thread of their own once a second while the window can be seen; while it cannot, nothing is read
//! or painted.
mod control;
pub use self::control::efficient;

use self::control::{Control, Edge, Effect, Mods, Place, Resume, Screen};
use super::{view, Act, Meter, Model, Page, Tab};
use smooth_compose::{Bitmap, Gfx, Layer};
use smooth_core::config::{Config, Glass};
use smooth_core::i18n::tr;
use smooth_core::taskmgr::{self as core, App, Pick};
use smooth_core::Rect;
use smooth_platform::image::Pixels;
use smooth_platform::stats::{Ask, Stats};
use smooth_platform::taskmgr::{self as data, Done, Reader};
use smooth_platform::{clipboard, util};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{SHDefExtractIconW, SetCurrentProcessExplicitAppUserModelID};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{ContainerVisual, SpriteVisual};
use windows_numerics::Vector2;

/// A reading or an answer is waiting in the channel.
const WAKE: u32 = WM_APP + 1;
const GLIDE: usize = 1;
const TIP: usize = 2;
/// How long the pointer rests before a bubble shows, in milliseconds.
const REST: u32 = 500;
const PLACE: &str = "tasks-window.txt";

enum Ev {
    Size,
    Moved,
    Dpi,
    Pointer(i32, i32),
    Leave,
    Down(i32, i32),
    Up(bool, i32, i32),
    Double(i32, i32),
    Wheel(i32, bool),
    Key(u16, Mods),
    Char(char),
    Active(bool),
    Look,
    Close,
    MaxHover(bool),
    MaxPress(bool),
    Front,
    Wake,
    Frame,
    Tip,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    /// What was painted last, for Windows to ask where the caption is while it waits for the answer.
    static PAGE: RefCell<Rc<Page>> = RefCell::default();
    static HIGH: Cell<u16> = const { Cell::new(0) };
}
fn push(e: Ev) {
    EVENTS.with_borrow_mut(|q| {
        if matches!(e, Ev::Pointer(..)) && matches!(q.back(), Some(Ev::Pointer(..))) {
            q.pop_back();
        }
        q.push_back(e);
    });
}

enum Back {
    Reading(Stats, Vec<App>, f32),
    Processor(String, usize),
    Startup(Vec<smooth_core::taskmgr::Startup>),
    /// How it went, and whether the rights of an administrator could have been what was missing.
    Done(Done, bool),
    /// Whether one with the rights of an administrator started.
    Raised(bool),
    Icon(String, Option<Pixels>),
}
enum Want {
    Read,
    /// Nothing is read while it cannot be seen.
    Pause(bool),
    /// The graphics card whose page is open, by name.
    Card(Option<String>),
    Startup,
}

/// Each data folder has its own task manager, as it has its own Smooth.
fn home() -> u64 {
    util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
fn front_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("SmoothTasksFront")) }
}
fn close_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("SmoothTasksClose")) }
}
fn dpi(h: HWND) -> u32 {
    unsafe { GetDpiForWindow(h).max(96) }
}
/// How thick the edge is that sizes the window, in pixels.
fn frame(dpi: u32) -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) }
}

fn class() -> HSTRING {
    HSTRING::from(format!("SmoothTasks-{:016x}", home()))
}
/// Closes the one that is open, and comes back when it has ended: Windows keeps the file of whatever is running.
pub fn close() {
    unsafe {
        let Ok(h) = FindWindowW(&class(), None) else { return };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = PostMessageW(Some(h), close_message(), WPARAM(0), LPARAM(0));
        if !crate::guard::ended(pid, Duration::from_secs(3)) {
            smooth_platform::wins::end(pid);
        }
    }
}

/// Runs until the window is closed. A second one only brings the first to the front, unless the first started it to take
/// its place.
pub fn run<'a>(args: impl Iterator<Item = &'a str>) -> Result<()> {
    let class = class();
    let resume = Resume::parse(args);
    // Before the wait: the first may belong to another user, when somebody else's password was given.
    data::use_all_rights();
    if resume.after != 0 {
        crate::guard::ended(resume.after, Duration::from_secs(10));
    }
    unsafe {
        let one = CreateMutexW(None, false, &HSTRING::from(format!("Local\\{class}")));
        let there = match &one {
            Ok(_) => GetLastError() == ERROR_ALREADY_EXISTS,
            // It runs as administrator and this one does not.
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => true,
            Err(e) => return Err(e.clone()),
        };
        if there {
            // The first may still be making its window.
            for _ in 0..100 {
                if let Ok(h) = FindWindowW(&class, None) {
                    to_front(h);
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            return Ok(());
        }
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("Smooth.TaskManager"));
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let mut w = Window::open(&class, resume)?;
        w.main_loop();
    }
    Ok(())
}
/// From the second start, which may give the first the right to come to the front because the user just started it.
fn to_front(h: HWND) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
        let _ = PostMessageW(Some(h), front_message(), WPARAM(0), LPARAM(0));
    }
}

fn screens() -> Vec<Screen> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Screen>);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(m, &mut i).as_bool() {
                let (mut x, mut y) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
                let r = i.rcWork;
                out.push(Screen { work: (r.left, r.top, r.right - r.left, r.bottom - r.top), dpi: x.max(96), primary: i.dwFlags & MONITORINFOF_PRIMARY != 0 });
            }
            TRUE
        }
    }
    let mut out: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

struct Window {
    h: HWND,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    backdrop: Option<SpriteVisual>,
    layer: Layer,
    m: Model,
    c: Control,
    page: Rc<Page>,
    /// The numbers that screen readers know the hits by, in their order, and the last one given.
    ids: Vec<usize>,
    named: HashMap<(String, String, usize), usize>,
    last_id: usize,
    want: Sender<Want>,
    icons: Sender<String>,
    back: Sender<Back>,
    from: Receiver<Back>,
    asked: HashSet<String>,
    /// The place to come back to: where it was before it was maximised.
    normal: RECT,
    pointer: Option<(f32, f32)>,
    shown: bool,
    dirty: bool,
    gliding: Option<Instant>,
    config_at: Option<SystemTime>,
    noted: Option<Instant>,
    quit: bool,
    /// Whose sensors are read.
    card: Option<String>,
    resume: Option<Resume>,
    /// What to scroll to as soon as the list has been painted.
    reveal: Option<Pick>,
    /// Windows is asking whether we may have the rights.
    raising: bool,
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        match m {
            WM_NCCALCSIZE if w.0 != 0 => {
                // The caption is ours; Windows keeps the edges on the other three sides, which size the window and
                // throw its shadow.
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let top = p.rgrc[0].top;
                let r = DefWindowProcW(h, m, w, l);
                // Maximised, the window reaches over the screen by the width of its edge.
                p.rgrc[0].top = top + if IsZoomed(h).as_bool() { frame(dpi(h)) } else { 0 };
                r
            }
            WM_NCHITTEST => {
                let r = DefWindowProcW(h, m, w, l);
                if r.0 != HTCLIENT as isize {
                    return r;
                }
                let mut pt = POINT { x, y };
                let _ = ScreenToClient(h, &mut pt);
                let mut c = RECT::default();
                let _ = GetClientRect(h, &mut c);
                let s = dpi(h) as f32 / 96.0;
                let page = PAGE.with_borrow(Rc::clone);
                let e = control::edge(&page, c.right as f32 / s, pt.x as f32 / s, pt.y as f32 / s, frame(dpi(h)) as f32 / s, IsZoomed(h).as_bool());
                LRESULT(match e {
                    Edge::Client => HTCLIENT,
                    Edge::Caption => HTCAPTION,
                    Edge::Maximize => HTMAXBUTTON,
                    Edge::Top => HTTOP,
                    Edge::TopLeft => HTTOPLEFT,
                    Edge::TopRight => HTTOPRIGHT,
                } as isize)
            }
            // Over the maximise button Windows sends what belongs to the caption, and shows its snap layouts.
            WM_NCMOUSEMOVE => {
                push(Ev::MaxHover(w.0 == HTMAXBUTTON as usize));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                DefWindowProcW(h, m, w, l)
            }
            WM_NCMOUSELEAVE => {
                push(Ev::MaxHover(false));
                DefWindowProcW(h, m, w, l)
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w.0 == HTMAXBUTTON as usize => {
                push(Ev::MaxPress(true));
                LRESULT(0)
            }
            WM_NCLBUTTONUP if w.0 == HTMAXBUTTON as usize => {
                push(Ev::MaxPress(false));
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let i = &mut *(l.0 as *mut MINMAXINFO);
                let (d, f) = (dpi(h), frame(dpi(h)));
                let s = d as f32 / 96.0;
                i.ptMinTrackSize = POINT { x: (view::LEAST.0 * s).round() as i32 + 2 * f, y: (view::LEAST.1 * s).round() as i32 + f };
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(h, &mut ps);
                let _ = EndPaint(h, &ps);
                LRESULT(0)
            }
            WM_SIZE => {
                push(Ev::Size);
                LRESULT(0)
            }
            WM_MOVE => {
                push(Ev::Moved);
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                push(Ev::Dpi);
                LRESULT(0)
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = ScreenToClient(h, &mut pt);
                let s = dpi(h) as f32 / 96.0;
                let text = PAGE.with_borrow(|p| p.search.is_some_and(|(r, _)| r.contains(pt.x as f32 / s, pt.y as f32 / s)));
                if let Ok(c) = LoadCursorW(None, if text { IDC_IBEAM } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                LRESULT(1)
            }
            WM_MOUSEMOVE => {
                push(Ev::Pointer(x, y));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                push(Ev::Leave);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                SetCapture(h);
                push(Ev::Down(x, y));
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                push(Ev::Up(false, x, y));
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                push(Ev::Double(x, y));
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                push(Ev::Up(true, x, y));
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = (w.0 >> 16) as i16 as i32;
                let w = crate::win::Wheel::new(delta);
                push(Ev::Wheel(w.delta, w.fine));
                LRESULT(0)
            }
            // F10 alone opens the menu of Windows; with Shift it is the menu of the row.
            WM_KEYDOWN | WM_SYSKEYDOWN if m == WM_KEYDOWN || w.0 as u16 == VK_F10.0 => {
                let held = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
                push(Ev::Key(w.0 as u16, Mods { ctrl: held(VK_CONTROL), shift: held(VK_SHIFT), alt: held(VK_MENU) }));
                LRESULT(0)
            }
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) {
                    HIGH.set(u);
                } else {
                    let pair = [HIGH.take(), u];
                    let s = if (0xDC00..0xE000).contains(&u) { &pair[..] } else { &pair[1..] };
                    if let Some(Ok(c)) = char::decode_utf16(s.iter().copied()).next() {
                        push(Ev::Char(c));
                    }
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                push(Ev::Active(w.0 & 0xffff != WA_INACTIVE as usize));
                DefWindowProcW(h, m, w, l)
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
                push(Ev::Look);
                DefWindowProcW(h, m, w, l)
            }
            WM_GETOBJECT => crate::uia::answer(h, w, l).unwrap_or_else(|| DefWindowProcW(h, m, w, l)),
            WM_TIMER => {
                push(if w.0 == TIP { Ev::Tip } else { Ev::Frame });
                LRESULT(0)
            }
            WM_CLOSE => {
                push(Ev::Close);
                LRESULT(0)
            }
            WM_DESTROY => {
                crate::uia::forget(util::id(h));
                PostQuitMessage(0);
                LRESULT(0)
            }
            WAKE => {
                push(Ev::Wake);
                LRESULT(0)
            }
            _ if m == close_message() && m != 0 => {
                push(Ev::Close);
                LRESULT(0)
            }
            _ if m == front_message() && m != 0 => {
                push(Ev::Front);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

impl Window {
    fn open(class: &HSTRING, resume: Resume) -> Result<Window> {
        unsafe {
            let hi = GetModuleHandleW(None)?;
            let me = std::env::current_exe().map(|p| HSTRING::from(p.as_os_str())).unwrap_or_default();
            let (mut big, mut small) = (HICON::default(), HICON::default());
            let main = screens().into_iter().find(|s| s.primary).map_or(96, |s| s.dpi);
            let px = |m| GetSystemMetricsForDpi(m, main) as u32;
            let _ = SHDefExtractIconW(&me, 0, 0, Some(&mut big), Some(&mut small), px(SM_CXICON) | px(SM_CXSMICON) << 16);
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(proc),
                hInstance: hi.into(),
                hIcon: big,
                hIconSm: small,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            if RegisterClassExW(&wc) == 0 {
                return Err(Error::from_thread());
            }
            let saved = std::fs::read_to_string(util::data_dir().join(PLACE)).ok().and_then(|t| Place::parse(&t));
            let p = control::restore(saved, &screens());
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, PCWSTR(class.as_ptr()), &HSTRING::from(tr("Task Manager")), WS_OVERLAPPEDWINDOW, p.x, p.y, p.w, p.h, None, None, Some(hi.into()), None)?;
            // A second start that runs without our rights may still call.
            for m in [front_message(), close_message()] {
                let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
            }
            let gfx = Gfx::new()?;
            let target = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
            let root = gfx.compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            // Glass shows what is behind the window, blurred, when Windows has transparency switched on.
            let backdrop = (|| -> Result<SpriteVisual> {
                let v = gfx.compositor.CreateSpriteVisual()?;
                v.SetBrush(&gfx.compositor.CreateHostBackdropBrush()?)?;
                v.SetIsVisible(false)?;
                root.Children()?.InsertAtBottom(&v)?;
                Ok(v)
            })()
            .ok()
            .filter(|_| util::win11());
            let layer = gfx.layer()?;
            root.Children()?.InsertAtTop(&layer.visual)?;
            let (want, wants) = channel();
            let (icons, icon_wants) = channel::<String>();
            let (back, from) = channel();
            let win = util::id(h);
            let b = back.clone();
            util::thread("tasks-reader", move || read(win, wants, b));
            let b = back.clone();
            util::thread("tasks-icons", move || {
                for path in icon_wants {
                    let px = crate::icons::load(&path, None);
                    if b.send(Back::Icon(path, px)).is_err() {
                        break;
                    }
                    wake(win);
                }
            });
            let mut w = Window {
                h,
                gfx,
                _target: target,
                _root: root,
                backdrop,
                layer,
                m: Model { active: true, tab: resume.tab, admin: smooth_platform::wins::elevated(std::process::id()), ..Default::default() },
                c: Control::default(),
                page: Rc::default(),
                ids: vec![],
                named: HashMap::new(),
                last_id: 0,
                want,
                icons,
                back,
                from,
                asked: HashSet::new(),
                normal: RECT { left: p.x, top: p.y, right: p.x + p.w, bottom: p.y + p.h },
                pointer: None,
                shown: false,
                dirty: true,
                gliding: None,
                config_at: None,
                noted: None,
                quit: false,
                card: None,
                resume: Some(resume),
                reveal: None,
                raising: false,
            };
            if resume.tab == Tab::Startup {
                let _ = w.want.send(Want::Startup);
            }
            crate::icons::SIZE.store((32.0 * dpi(h) as f32 / 96.0).round() as i32, std::sync::atomic::Ordering::Relaxed);
            w.look();
            // Tells Windows that the caption is gone before anything is shown.
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = ShowWindow(h, if p.maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
            util::foreground(h);
            Ok(w)
        }
    }

    fn main_loop(&mut self) {
        while !self.quit {
            unsafe {
                let mut msg = MSG::default();
                // The compositor sends what was changed from inside `GetMessageW`, see `App::main_loop`.
                if EVENTS.with_borrow(|q| q.is_empty()) {
                    if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        break;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
                self.event(e);
            }
            while let Some(e) = crate::win::next() {
                if let crate::win::Ev::Ask(_, id, a) = e {
                    self.uia(id, a);
                }
            }
            if self.dirty && self.shown {
                self.dirty = false;
                if let Err(_e) = self.paint() {
                    if self.gfx.recover() {
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn scale(&self) -> f32 {
        dpi(self.h) as f32 / 96.0
    }
    fn at(&self, x: i32, y: i32) -> (f32, f32) {
        let s = self.scale();
        (x as f32 / s, y as f32 / s)
    }
    /// The last hit that contains the point.
    fn hit(&self, (x, y): (f32, f32)) -> Option<&super::Hit> {
        self.page.hits.iter().rfind(|h| h.r.contains(x, y))
    }
    fn in_list(&self) -> bool {
        self.pointer.is_some_and(|(x, y)| self.page.body.is_some_and(|(b, _)| b.contains(x, y)))
    }

    fn event(&mut self, e: Ev) {
        // The button in a note is there until it was pressed.
        let on_note = self.m.offer && (matches!(e, Ev::Key(..)) || matches!(e, Ev::Down(x, y) if self.hit(self.at(x, y)).is_some_and(|h| h.act == Act::ElevateNote)));
        if matches!(e, Ev::Down(..) | Ev::Key(..) | Ev::Char(_)) && !on_note && self.m.note.take().is_some() {
            self.m.offer = false;
            self.dirty = true;
        }
        if self.m.tip && !matches!(e, Ev::Pointer(..) | Ev::Wake | Ev::Frame) {
            self.m.tip = false;
            self.dirty = true;
        }
        let hovered = self.m.hover.clone();
        let before = self.m.order.clone();
        let tab = self.m.tab;
        match e {
            Ev::Size => unsafe {
                let seen = !IsIconic(self.h).as_bool();
                if seen != self.shown {
                    self.shown = seen;
                    let _ = self.want.send(Want::Pause(!seen || self.m.paused));
                    if seen {
                        self.fresh_look();
                    }
                }
                self.m.maximized = IsZoomed(self.h).as_bool();
                self.keep_normal();
                self.dirty = true;
            },
            Ev::Moved => self.keep_normal(),
            Ev::Dpi => {
                crate::icons::SIZE.store((32.0 * self.scale()).round() as i32, std::sync::atomic::Ordering::Relaxed);
                self.m.icons.clear();
                self.asked.clear();
                self.icons_wanted();
                self.dirty = true;
            }
            Ev::Pointer(x, y) => {
                let at = self.at(x, y);
                self.pointer = Some(at);
                if self.c.drag.is_some() {
                    self.dirty |= self.c.drag_bar(&mut self.m, &self.page, at.1);
                    return;
                }
                let hover = self.hit(at).map(|h| h.act.clone());
                if hover != self.m.hover {
                    self.m.hover = hover;
                    self.dirty = true;
                }
            }
            Ev::Leave => {
                self.pointer = None;
                if self.m.hover.take().is_some() {
                    self.dirty = true;
                }
            }
            Ev::MaxHover(on) => {
                let hover = on.then_some(Act::Maximize);
                if hover != self.m.hover {
                    self.m.hover = hover;
                    self.dirty = true;
                }
            }
            Ev::MaxPress(down) => {
                if down {
                    self.m.pressed = Some(Act::Maximize);
                } else if self.m.pressed.take() == Some(Act::Maximize) {
                    self.effect(Effect::Maximize);
                }
                self.dirty = true;
            }
            Ev::Down(x, y) => {
                let at = self.at(x, y);
                self.m.focus = None;
                if self.c.press_bar(&mut self.m, &self.page, at.0, at.1) {
                    self.glide();
                } else {
                    let act = self.hit(at).map(|h| h.act.clone());
                    if act.is_none() && (self.m.menu.is_some() || self.m.ask.is_some()) {
                        self.act(Act::Dismiss, at);
                    }
                    if act != Some(Act::Search) {
                        self.m.caret = None;
                    }
                    self.m.pressed = act;
                }
                self.dirty = true;
            }
            Ev::Up(right, x, y) => {
                let at = self.at(x, y);
                if right {
                    if let Some(of) = self.hit(at).and_then(|h| h.alt.clone()) {
                        self.c.menu(&mut self.m, of, at);
                    } else if self.m.menu.is_some() {
                        self.act(Act::Dismiss, at);
                    }
                } else if self.c.drag.take().is_none() {
                    let act = self.hit(at).map(|h| h.act.clone());
                    if let Some(a) = self.m.pressed.take().filter(|p| Some(p) == act.as_ref()) {
                        self.act(a, (at.0, at.1));
                    }
                }
                self.dirty = true;
            }
            Ev::Double(x, y) => {
                if let Some(Act::Pick(Pick::App(key))) = self.hit(self.at(x, y)).map(|h| h.act.clone()) {
                    self.act(Act::Open(key), (0.0, 0.0));
                }
            }
            Ev::Wheel(delta, fine) => {
                let h = self.page.body.map_or(0.0, |b| b.0.h);
                let by = crate::win::Wheel { delta, fine }.distance(crate::win::wheel_lines(), h);
                self.c.wheel(&mut self.m, &self.page, by, fine);
                self.glide();
                self.dirty = true;
            }
            Ev::Key(vk, mods) => {
                if let Some(e) = self.c.key(&mut self.m, &self.page, vk, mods) {
                    self.effect(e);
                }
                self.glide();
                self.dirty = true;
            }
            Ev::Char(ch) => {
                self.c.char(&mut self.m, ch);
                self.dirty = true;
            }
            Ev::Active(on) => {
                self.m.active = on;
                self.dirty = true;
            }
            Ev::Look => self.look(),
            Ev::Close => self.close(),
            Ev::Front => unsafe {
                if IsIconic(self.h).as_bool() {
                    let _ = ShowWindow(self.h, SW_RESTORE);
                }
                util::foreground(self.h);
            },
            Ev::Wake => {
                while let Ok(b) = self.from.try_recv() {
                    self.back(b);
                }
            }
            Ev::Frame => self.glide(),
            Ev::Tip => {
                unsafe {
                    let _ = KillTimer(Some(self.h), TIP);
                }
                self.m.tip = self.m.hover.is_some() && self.m.pressed.is_none();
                self.dirty = true;
            }
        }
        if self.m.hover != hovered {
            self.m.tip = false;
            if self.m.hover.as_ref().is_some_and(|a| self.page.hits.iter().any(|h| h.tip && h.act == *a)) {
                unsafe { SetTimer(Some(self.h), TIP, REST, None) };
            } else {
                let _ = unsafe { KillTimer(Some(self.h), TIP) };
            }
        }
        if self.m.order != before {
            // Only folding and opening keep what is there in its place; a new order or search is wanted as it is.
            let held = self.m.order.by == before.by && self.m.order.up == before.up && self.m.order.search == before.search;
            self.relist(held);
        }
        let card = match self.m.meter {
            Meter::Gpu(i) if self.m.tab == Tab::Performance => self.m.stats.gpus.get(i).map(|g| g.name.clone()),
            _ => None,
        };
        if card != self.card {
            self.card = card.clone();
            let _ = self.want.send(Want::Card(card));
        }
        if self.m.tab != tab && self.m.tab == Tab::Startup {
            let _ = self.want.send(Want::Startup);
        }
    }

    /// One step of the list gliding to where it is going, and a timer for the next only while it moves.
    fn glide(&mut self) {
        let now = Instant::now();
        let since = self.gliding.map_or(1.0 / 60.0, |t| now.duration_since(t).as_secs_f32().min(0.05));
        let moving = self.c.glide(&mut self.m, &self.page, since);
        self.dirty = true;
        unsafe {
            if moving && self.gliding.is_none() {
                SetTimer(Some(self.h), GLIDE, 8, None);
            } else if !moving && self.gliding.is_some() {
                let _ = KillTimer(Some(self.h), GLIDE);
            }
        }
        self.gliding = moving.then_some(now);
    }

    fn relist(&mut self, held: bool) {
        let was: Vec<Pick> = if held { core::picks(&self.m.apps, &self.m.lines).into_iter().flatten().collect() } else { Vec::new() };
        self.m.lines = core::lines_held(&self.m.apps, &self.m.order, &was);
        self.dirty = true;
    }

    fn act(&mut self, a: Act, at: (f32, f32)) {
        if let Some(e) = self.c.apply(&mut self.m, &a, at) {
            self.effect(e);
        }
        if a == Act::Pause {
            let _ = self.want.send(Want::Pause(self.m.paused));
        }
        self.dirty = true;
    }

    /// Runs on a thread of its own and says how it went.
    fn work(&self, barred: bool, f: impl FnOnce() -> Done + Send + 'static) {
        let (back, win) = (self.back.clone(), util::id(self.h));
        util::thread("tasks-act", move || {
            if back.send(Back::Done(f(), barred)).is_ok() {
                wake(win);
            }
        });
    }
    /// Starts this one again with the rights of an administrator. This one stays until Windows was told yes.
    fn elevate(&mut self) {
        let Some(me) = std::env::current_exe().ok().filter(|_| !self.raising && !self.m.admin) else { return };
        self.raising = true;
        self.say(None, false);
        let args = format!("--tasks {}", Resume::of(&self.m, std::process::id()).text());
        let (back, win) = (self.back.clone(), util::id(self.h));
        util::thread("tasks-raise", move || {
            if back.send(Back::Raised(util::run(&me.to_string_lossy(), &args, true))).is_ok() {
                wake(win);
            }
        });
    }
    fn say(&mut self, note: Option<String>, offer: bool) {
        self.noted = note.is_some().then(Instant::now);
        self.m.offer = offer && note.is_some() && !self.m.admin;
        self.m.note = note;
        self.dirty = true;
    }
    fn effect(&mut self, e: Effect) {
        let barred = e.barred();
        unsafe {
            match e {
                Effect::Minimize => {
                    let _ = ShowWindow(self.h, SW_MINIMIZE);
                }
                Effect::Maximize => {
                    let _ = ShowWindow(self.h, if IsZoomed(self.h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                }
                Effect::Close => {
                    let _ = PostMessageW(Some(self.h), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                Effect::Elevate => self.elevate(),
                Effect::Run => self.work(false, data::run_box),
                Effect::End(all) => self.work(barred, move || match &all[..] {
                    [one] => data::end(one),
                    all => data::end_all(all),
                }),
                Effect::Efficiency(all, on) => self.work(barred, move || data::efficiency(&all, on)),
                Effect::ShowFile(f) => self.work(false, move || data::show_file(&f)),
                Effect::Copy(t) => {
                    if !clipboard::write(util::id(self.h), &clipboard::Clip::Text(t)) {
                        self.say(Some("Could not copy".into()), false);
                    }
                }
                Effect::Refresh => {
                    let _ = self.want.send(Want::Read);
                    if self.m.tab == Tab::Startup {
                        let _ = self.want.send(Want::Startup);
                    }
                }
                // Not through `acts::launch`: here the one of Windows is wanted, whatever stands in for it.
                Effect::Windows => self.work(false, || if util::open(&util::task_manager()) { Ok(()) } else { Err("The Task Manager of Windows did not start".into()) }),
                Effect::Startup(s) => self.work(barred, move || data::switch(&s, !s.on)),
            }
        }
    }

    fn back(&mut self, b: Back) {
        match b {
            Back::Reading(stats, apps, clock) => {
                if self.m.paused {
                    return;
                }
                let held = self.in_list() || self.m.menu.is_some();
                let was: Vec<Pick> = if held { core::picks(&self.m.apps, &self.m.lines).into_iter().flatten().collect() } else { Vec::new() };
                let old = std::mem::replace(&mut self.m.apps, apps);
                if let Some(p) = self.resume.take().and_then(|r| r.pick(&mut self.m)) {
                    self.reveal = Some(p);
                }
                control::record(&mut self.m.history, &stats);
                self.m.stats = stats;
                self.m.processor.clock = clock;
                self.m.lines = core::lines_held(&self.m.apps, &self.m.order, &was);
                control::keep_pick(&mut self.m, &old);
                self.icons_wanted();
                self.fresh_look();
                // A note goes by itself with the readings, which come anyway.
                let long = Duration::from_secs(if self.m.offer { 12 } else { 6 });
                if self.noted.is_some_and(|t| t.elapsed() > long) {
                    self.say(None, false);
                }
                self.dirty = true;
            }
            Back::Processor(name, logical) => {
                self.m.processor.name = name;
                self.m.processor.logical = logical;
            }
            Back::Startup(all) => {
                self.m.startup = all;
                self.dirty = true;
            }
            Back::Raised(true) => self.close(),
            Back::Raised(false) => {
                self.raising = false;
                self.say(Some("It still runs without the rights of an administrator".into()), false);
            }
            Back::Done(r, barred) => {
                self.say(r.err(), barred);
                let _ = self.want.send(Want::Read);
                if self.m.tab == Tab::Startup {
                    let _ = self.want.send(Want::Startup);
                }
                self.dirty = true;
            }
            Back::Icon(path, px) => {
                if let Some(px) = px.filter(|p| p.bgra.len() == (p.w * p.h * 4) as usize) {
                    self.m.icons.insert(path, Bitmap::new(px.w, px.h, px.bgra));
                    self.dirty = true;
                }
            }
        }
    }
    fn icons_wanted(&mut self) {
        for a in &self.m.apps {
            let key = a.exe.to_lowercase();
            if key.contains('\\') && self.asked.insert(key.clone()) {
                let _ = self.icons.send(key);
            }
        }
    }

    fn uia(&mut self, id: usize, a: crate::uia::Ask) {
        let Some(h) = self.ids.iter().position(|i| *i == id).and_then(|i| self.page.hits.get(i)).cloned() else { return };
        match a {
            crate::uia::Ask::Press => self.act(h.act, (h.r.x, h.r.bottom())),
            crate::uia::Ask::Focus => {
                self.m.caret = (h.act == Act::Search).then_some((self.c.search.caret, self.c.search.anchor));
                self.m.focus = Some(h.act);
            }
            crate::uia::Ask::Text(t) => {
                let before = self.m.order.clone();
                self.c.set_search(&mut self.m, &t);
                if self.m.order != before {
                    self.relist(false);
                }
            }
            crate::uia::Ask::Value(_) => {}
        }
        self.dirty = true;
    }

    fn keep_normal(&mut self) {
        unsafe {
            if !IsIconic(self.h).as_bool() && !IsZoomed(self.h).as_bool() {
                let _ = GetWindowRect(self.h, &mut self.normal);
            }
        }
    }
    fn close(&mut self) {
        // Asked twice, the second time would write down the place of a window that is gone.
        if std::mem::replace(&mut self.quit, true) {
            return;
        }
        let r = self.normal;
        let p = Place { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, dpi: dpi(self.h), maximized: unsafe { IsZoomed(self.h).as_bool() } };
        let _ = smooth_core::store::write_atomic(&util::data_dir().join(PLACE), p.text().as_bytes());
        unsafe {
            let _ = DestroyWindow(self.h);
        }
    }

    /// Only when the settings file was written since it was read.
    fn fresh_look(&mut self) {
        let at = std::fs::metadata(util::data_dir().join(crate::app::CONFIG)).and_then(|m| m.modified()).ok();
        if at != self.config_at {
            self.look();
        }
    }
    fn look(&mut self) {
        let path = util::data_dir().join(crate::app::CONFIG);
        self.config_at = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let cfg = Config::load(&path);
        let sys = util::system_look();
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        self.m.rtl = smooth_core::i18n::rtl();
        let contrast = util::contrast();
        let (dark, accent) = crate::state::tone(&cfg, &sys, smooth_core::color::rgb(crate::state::ACCENT));
        let pal = crate::state::palette(&cfg.look, dark, accent, contrast);
        self.gfx.shared.set_family(&cfg.look.font);
        let glass = self.backdrop.is_some() && sys.transparency && contrast.is_none() && cfg.look.glass == Glass::Live;
        unsafe {
            let on = BOOL::from(glass);
            let _ = DwmSetWindowAttribute(self.h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let dark = BOOL::from(pal.dark);
            let _ = DwmSetWindowAttribute(self.h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(self.h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        }
        if let Some(b) = &self.backdrop {
            let _ = b.SetIsVisible(glass);
        }
        self.m.glass = glass;
        let light = !pal.dark;
        if crate::icons::LIGHT.swap(light, std::sync::atomic::Ordering::Relaxed) != light {
            self.m.icons.clear();
            self.asked.clear();
            self.icons_wanted();
        }
        self.m.pal = Some(pal);
        self.dirty = true;
    }

    fn paint(&mut self) -> Result<()> {
        let mut r = RECT::default();
        unsafe { GetClientRect(self.h, &mut r)? };
        if r.right <= 0 || r.bottom <= 0 {
            return Ok(());
        }
        let s = self.scale();
        let (w, h) = (r.right as f32 / s, r.bottom as f32 / s);
        if let Some(b) = &self.backdrop {
            b.SetSize(Vector2 { X: r.right as f32, Y: r.bottom as f32 })?;
        }
        let mut page = Page::default();
        let m = &self.m;
        self.layer.paint(w, h, s, |p| page = view::draw(p, m))?;
        self.page = Rc::new(page);
        PAGE.set(self.page.clone());
        self.publish(s);
        if let Some(line) = self.reveal.take().and_then(|p| control::line_of(&self.m, &p)) {
            let page = self.page.clone();
            self.c.reveal(&self.m, &page, line);
            self.glide();
        }
        Ok(())
    }
    /// A hit keeps its number while it is there; one that is gone never gives it to another.
    fn number(&mut self) {
        let was = std::mem::take(&mut self.named);
        self.ids.clear();
        for h in &self.page.hits {
            let mut key = (format!("{:?}", h.act), h.label.clone(), 0);
            while self.named.contains_key(&key) {
                key.2 += 1;
            }
            let id = was.get(&key).copied().unwrap_or_else(|| {
                self.last_id += 1;
                self.last_id
            });
            self.ids.push(id);
            self.named.insert(key, id);
        }
    }
    fn publish(&mut self, s: f32) {
        self.number();
        let mut origin = POINT::default();
        unsafe {
            let _ = ClientToScreen(self.h, &mut origin);
        }
        let focus = self.m.focus.as_ref().and_then(|f| self.page.hits.iter().position(|h| h.act == *f)).map_or(0, |i| self.ids[i]);
        let body = self.page.body.map(|b| b.0);
        let places = self
            .page
            .hits
            .iter()
            .zip(&self.ids)
            .map(|(h, id)| crate::uia::Plain {
                id: *id,
                name: h.label.clone(),
                role: h.role,
                r: h.r.scale(s),
                text: (h.act == Act::Search).then(|| self.c.search.text.clone()),
                hidden: matches!(h.act, Act::Pick(_)) && body.is_some_and(|b: Rect| h.r.bottom() <= b.y || h.r.y >= b.bottom()),
            })
            .collect();
        crate::uia::publish_plain(util::id(self.h), (origin.x, origin.y), tr("Task Manager"), places, focus);
    }
}

fn wake(win: isize) {
    unsafe {
        let _ = PostMessageW(Some(util::hwnd(win)), WAKE, WPARAM(0), LPARAM(0));
    }
}

/// The thread that reads. It waits for nothing but the window while the window cannot be seen.
fn read(win: isize, wants: Receiver<Want>, back: Sender<Back>) {
    let send = |b: Back| {
        let ok = back.send(b).is_ok();
        if ok {
            wake(win);
        }
        ok
    };
    let (name, logical) = data::processor();
    send(Back::Processor(name, logical));
    let mut ask = Ask { disks: true, disk_activity: true, gpu: true, ..Default::default() };
    let mut told = false;
    let mut reader = Reader::default();
    let mut paused = true;
    let mut next = Instant::now();
    loop {
        let w = if paused {
            wants.recv().ok()
        } else {
            match wants.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(w) => Some(w),
                Err(RecvTimeoutError::Timeout) => Some(Want::Read),
                Err(RecvTimeoutError::Disconnected) => None,
            }
        };
        match w {
            None => return,
            Some(Want::Pause(p)) => {
                if paused && !p {
                    next = Instant::now();
                }
                paused = p;
                if p {
                    reader.rest();
                }
            }
            Some(Want::Card(name)) => {
                (ask.celsius, ask.sensors, ask.card) = (name.is_some(), name.is_some(), name.unwrap_or_default());
                next = Instant::now();
            }
            Some(Want::Startup) => {
                if !send(Back::Startup(data::startup())) {
                    return;
                }
            }
            Some(Want::Read) => {
                next = Instant::now() + Duration::from_secs(1);
                if hidden(win) {
                    reader.rest();
                    continue;
                }
                // A first reading knows no rates yet, so the second follows at once. After a pause the old numbers stay until then.
                let fresh = reader.fresh();
                if fresh {
                    next = Instant::now() + Duration::from_millis(300);
                }
                let (stats, apps) = reader.read(&ask);
                let clock = reader.clock();
                if (!fresh || !told) && !send(Back::Reading(stats, apps, clock)) {
                    return;
                }
                told = true;
            }
        }
    }
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4).is_ok() && v != 0 }
}
fn bounds(h: HWND) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).ok()? };
    Some((r.left, r.top, r.right, r.bottom))
}
/// Minimised, on another desktop, or under other windows. Those that let the pointer through or float as tools, such as the
/// bar of Smooth, count as seen through.
fn hidden(win: isize) -> bool {
    let h = util::hwnd(win);
    unsafe {
        if IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() || cloaked(h) {
            return true;
        }
        let Some(me) = bounds(h) else { return false };
        let mut above = Vec::new();
        let mut at = GetWindow(h, GW_HWNDPREV);
        while let Ok(o) = at {
            let ex = WINDOW_EX_STYLE(GetWindowLongW(o, GWL_EXSTYLE) as u32);
            let through = ex.contains(WS_EX_TRANSPARENT) || ex.contains(WS_EX_LAYERED) || ex.contains(WS_EX_TOOLWINDOW);
            if IsWindowVisible(o).as_bool() && !IsIconic(o).as_bool() && !through && !cloaked(o) {
                above.extend(bounds(o));
            }
            at = GetWindow(o, GW_HWNDPREV);
        }
        control::covered(me, &above)
    }
}
