//! A notification on a card of its own, in a corner of the screen.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::config::Corner;
use smooth_core::i18n::{pair, tr};
use smooth_core::{rect, Rect};

const W: f32 = 360.0;
/// Where the words begin, and how wide they may be.
const X: f32 = 66.0;
const WORDS: f32 = W - X - 18.0;
const TOP: f32 = 54.0;
/// Four lines.
const MOST: f32 = 68.0;

pub const PILL: f32 = 58.0;
const PILL_X: f32 = 67.0;
const PILL_W: (f32, f32) = (248.0, 460.0);

/// What it says, and where a click on it leads.
pub fn whole(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::File(p) if smooth_core::downloads::starts_something(p) => Act::Reveal(p.clone()),
        To::File(p) => Act::Url(p.clone()),
        To::Update => Act::Open(What::Update),
    };
    (pair(t.note.whole_sender(), format!("{}. {}", t.note.title, t.note.body)), act)
}
/// A right click on it leads to a menu about whoever sent it, if that is not us.
pub fn about(st: &State, n: &smooth_platform::notify::Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}
/// What else can be done about it: the words on the button, what they mean, and how wide it is.
pub fn extra(sh: &Shared, t: &Toast) -> Option<(String, &'static str, Act, f32)> {
    let (label, name, act) = match &t.to {
        To::Timer(_) => (format!("+5 {}", tr("min")), tr("Five more minutes"), Act::Snooze),
        To::Event(Some(link)) => (tr("Join").into(), tr("Join"), Act::Join(link.clone())),
        _ => return None,
    };
    let w = sh.measure(&label, 13.0, 600, None).0.ceil() + 24.0;
    Some((label, name, act, w))
}
/// Who it is from, or the file or the colour it is about.
pub fn face(ui: &mut Ui, t: &Toast, r: Rect) {
    let n = &t.note;
    if let To::File(p) = &t.to {
        return ui.picture(&IconRef::File(p.clone()), r.center(32.0, 32.0));
    }
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, ui.c.dim),
    }
}

fn lines(sh: &Shared, t: &Toast) -> (String, String, f32) {
    let n = &t.note;
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    let file = if matches!(t.to, To::File(_)) { 30.0 } else { 0.0 };
    (title.clone(), n.body.replace('\n', " · "), 48.0 + file + extra(sh, t).map_or(0.0, |x| x.3 + 6.0))
}
fn pill(ui: &mut Ui, t: &Toast) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let n = &t.note;
    let (label, act) = whole(t);
    let s = ui.spot(a, &label, a.h / 2.0, act);
    s.take = super::bar::offered(st);
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);
    let ring = rect(10.0, 0.0, 44.0, a.h).center(44.0, 44.0);
    ui.out.countdown = Some(((ring, ui.nest.fit(ring, ring.h / 2.0)), t.until));
    let b = ring.center(28.0, 28.0);
    match &t.to {
        To::File(p) => ui.picture(&IconRef::File(p.clone()), b),
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, b),
        _ => face(ui, t, b),
    }
    let (title, body, buttons) = lines(ui.p.shared(), t);
    let w = a.w - PILL_X - buttons;
    if body.is_empty() {
        ui.headline(&title, n.source.as_deref(), rect(PILL_X, 0.0, w, a.h), 13.5);
    } else {
        ui.headline(&title, n.source.as_deref(), rect(PILL_X, 10.0, w, 20.0), 13.5);
        ui.text(&body, rect(PILL_X, 30.0, w, 18.0), 12.5, 400, c.dim);
    }
    let mut x = a.w - 42.0;
    ui.icon_button(rect(x, 15.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let To::File(p) = &t.to {
        x -= 30.0;
        ui.icon_button(rect(x, 15.0, 28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
    }
    if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
        ui.button(rect(x - w - 6.0, 15.0, w, 28.0), None, &label, Kind::Normal, act).label = name.into();
    }
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    if let (Some(t), Corner::Top) = (&st.toast, st.cfg.alerts.card) {
        let (title, body, buttons) = lines(sh, t);
        let site = t.note.source.as_deref().map_or(0.0, |s| sh.measure(s, 11.5, 400, None).0 + 10.0);
        let words = (sh.measure(&title, 13.5, 600, None).0 + site).max(sh.measure(&body, 12.5, 400, None).0);
        return ((PILL_X + words.ceil() + 2.0 + buttons).clamp(PILL_W.0, PILL_W.1), PILL);
    }
    let body = st.toast.as_ref().map_or("", |t| &t.note.body);
    let h = if body.is_empty() { 0.0 } else { sh.measure(body, 12.5, 400, Some(WORDS)).1.min(MOST).ceil() + 1.0 };
    (W, TOP + h + 14.0)
}
pub fn draw(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.toast else { return };
    if st.cfg.alerts.card == Corner::Top {
        return pill(ui, t);
    }
    let n = &t.note;
    let (label, act) = whole(t);
    let s = ui.spot(a, &label, super::radius(st, &What::Note, (a.w, a.h)), act);
    s.take = super::bar::offered(st);
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);
    face(ui, t, rect(16.0, 16.0, 36.0, 36.0));
    ui.text(&n.app, rect(X, 13.0, WORDS - 58.0, 17.0), 11.5, 400, c.faint);
    ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(X, 31.0, WORDS, 20.0), 13.5);
    ui.p.text(&n.body, rect(X, TOP, WORDS, a.h - TOP - 14.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
        ui.button(rect(a.w - w - 14.0, a.h - 42.0, w, 28.0), None, &label, Kind::Normal, act).label = name.into();
    }
    ui.icon_button(rect(a.w - 38.0, 8.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let To::File(p) = &t.to {
        ui.icon_button(rect(a.w - 68.0, 8.0, 28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
    }
}
