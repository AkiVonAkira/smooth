//! Where the memory goes, and the programs that take the most of something: with real names, their parts in place, and what can be
//! done with them. What is counted to whom is in `smooth_core::programs`.
use super::bar::*;
use super::limits_pooled::{dotted, lit, piece, DOT};
use super::widgets::share;
use crate::programs::{closes, Do};
use crate::state::*;
use crate::surface::Cx;
use crate::ui::*;
use smooth_compose::hold::Filling;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, Painter};
use smooth_core::color::Color;
use smooth_core::i18n::{hours, pair, tr};
use smooth_core::programs::{fit, known, load, memory, Aside, Kind, Label, Part};
use smooth_core::{rect, Rect};
use smooth_platform::stats::{may_end, By, Process};

pub use crate::programs::name;

/// How many programs are listed, and how many lines an open row has.
const TOP: usize = 6;
const PARTS: usize = 6;
const HEAD: f32 = 34.0;
const ROW: f32 = 38.0;
const LINE: f32 = 25.0;
const FOOT: f32 = 8.0;
const GAP: f32 = 12.0;
/// The card with the bar.
pub const CARD: f32 = 160.0;

fn listed(st: &State) -> &[Process] {
    &st.top[..st.top.len().min(TOP)]
}
/// The lines below the list, with the programs they are about.
pub fn below(st: &State) -> impl Iterator<Item = (&Process, &Aside)> {
    st.programs.aside.iter().filter_map(|a| Some((st.top.iter().find(|p| p.exe.eq_ignore_ascii_case(a.exe()))?, a)))
}
/// All programs that can be seen.
pub fn shown(st: &State) -> impl Iterator<Item = &Process> {
    listed(st).iter().chain(below(st).map(|b| b.0))
}
/// A program in both lists opens in the upper one.
fn open(st: &State, p: &Process, below: bool) -> bool {
    st.programs.opened(&p.exe) && !p.parts.is_empty() && !(below && listed(st).iter().any(|l| l.exe == p.exe))
}
fn row_height(st: &State, p: &Process, below: bool) -> f32 {
    let lines = p.parts.len().min(PARTS) + (p.parts.len() > PARTS) as usize;
    ROW + if open(st, p, below) { lines as f32 * LINE + FOOT } else { 0.0 }
}
/// How many rows of each list there is room for.
fn fits(st: &State, room: f32) -> (usize, usize) {
    let rows: Vec<f32> = listed(st).iter().map(|p| row_height(st, p, false)).collect();
    let under: Vec<f32> = below(st).map(|(p, _)| row_height(st, p, true)).collect();
    fit(&rows, &under, GAP + HEAD, room - HEAD)
}
/// How high the list is, with no more than `room`.
pub fn height(st: &State, room: f32) -> f32 {
    let (rows, under) = fits(st, room);
    // Until the list has come there is room for one, so that the panel does not jump.
    let mut h = HEAD + listed(st).iter().take(rows).map(|p| row_height(st, p, false)).sum::<f32>();
    h += TOP.saturating_sub(st.top.len()) as f32 * ROW;
    if under > 0 {
        h += GAP + HEAD + below(st).map(|(p, _)| row_height(st, p, true)).sum::<f32>();
    }
    h.min(room)
}

/// What a part of the bar is painted with.
#[derive(Clone, Copy)]
enum Ink {
    Plain(Color),
    /// It can be given back, so it is as light as what comes back in the panel of the limits.
    Dots(Color),
    Rest,
}
/// A part of the whole: its name, how much of the bar it takes, and what it says.
type Share<'a> = (&'a str, f32, String, Ink);

fn stripe(ui: &mut Ui, r: Rect, all: &[Share]) {
    ui.p.fill(r, super::limits_pooled::ROUND, ui.c.track);
    let mut x = 0.0;
    for (_, share, _, ink) in all {
        let to = (x + share * r.w).min(r.w);
        match ink {
            Ink::Plain(c) => piece(ui, r, x, to, *c),
            Ink::Dots(c) => dotted(ui, r, x, to, *c),
            Ink::Rest => {}
        }
        x = to;
    }
    if let Some(edge) = ui.c.edge {
        ui.p.stroke(r, super::limits_pooled::ROUND, 1.0, edge);
    }
}
fn legend(ui: &mut Ui, r: Rect, all: &[Share]) {
    const SIGN: f32 = 8.0;
    const APART: f32 = 18.0;
    let c = ui.c;
    // Two columns of the same width, unless the words of the first need more and the second has it.
    let wants = |column: usize| {
        let one = |s: &Share| SIGN + 7.0 + ui.p.measure(s.0, 12.0, 400) + 8.0 + ui.p.measure(&s.2, 12.0, 600) + 2.0;
        all.iter().skip(column).step_by(2).map(one).fold(0.0, f32::max)
    };
    let half = (r.w - APART) / 2.0;
    let first = wants(0).min(r.w - APART - wants(1)).max(half);
    for (i, (name, _, says, ink)) in all.iter().enumerate() {
        let (x, w) = if i % 2 == 0 { (r.x, first) } else { (r.x + first + APART, r.w - APART - first) };
        let mut q = rect(x, r.y + (i / 2) as f32 * 22.0, w, 22.0);
        let sign = q.cut_left(SIGN).center(SIGN, SIGN);
        match ink {
            Ink::Plain(col) => ui.p.fill(sign, 2.0, *col),
            Ink::Dots(col) => {
                let n = (SIGN / DOT) as usize;
                let dots = (0..n * n).map(|i| (i % n, i / n)).filter(|(x, y)| lit(*x, *y, 0.55)).map(|(x, y)| (x as f32 * DOT, y as f32 * DOT));
                ui.p.contours(&dots.map(|(x, y)| vec![(x, y), (x + DOT, y), (x + DOT, y + DOT), (x, y + DOT)]).collect::<Vec<_>>(), sign, *col);
            }
            Ink::Rest => {
                ui.p.fill(sign, 2.0, c.track);
                if let Some(edge) = c.edge {
                    ui.p.stroke(sign, 2.0, 1.0, edge);
                }
            }
        }
        q.cut_left(7.0);
        let wide = ui.p.measure(says, 12.0, 600) + 2.0;
        ui.right(says, q.cut_right(wide), 12.0, 600, c.text);
        ui.text(name, q, 12.0, 400, c.dim);
    }
}
/// The card at the top. `head` draws its first line, and what it draws is told by the bar below.
fn card(ui: &mut Ui, a: &mut Rect, all: &[Share], head: impl FnOnce(&mut Ui, Rect)) {
    let r = a.cut_top(CARD);
    a.cut_top(GAP);
    ui.card(r);
    let mut q = r.inset(14.0, 12.0);
    head(ui, q.cut_top(56.0));
    q.cut_top(12.0);
    stripe(ui, q.cut_top(16.0), all);
    q.cut_top(8.0);
    legend(ui, q, all);
}
pub fn memory_card(ui: &mut Ui, a: &mut Rect) {
    let (s, c) = (&ui.st.stats, ui.c);
    let v = part(s.mem_used, s.mem_total);
    let parts = memory(s.mem_total, s.mem_total.saturating_sub(s.mem_used), s.cache, s.programs.0);
    let named = [
        (tr("Programs"), Ink::Plain(c.accent)),
        // The system has the same name everywhere.
        ("Windows", Ink::Plain(c.accent.alpha(0.45))),
        (tr("File cache"), Ink::Dots(c.accent.alpha(0.75))),
        (tr("Free"), Ink::Rest),
    ];
    let all: Vec<Share> = named.into_iter().zip(parts).map(|((name, ink), n)| (name, part(n, s.mem_total), bytes(n), ink)).collect();
    card(ui, a, &all, |ui, mut q| {
        let ring = q.cut_left(56.0);
        ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
        q.cut_left(13.0);
        let (says, what) = (percent(v), tr("in use"));
        let wide = ui.p.measure(&says, 26.0, 600).max(ui.p.measure(what, 12.5, 400)) + 4.0;
        let t = q.cut_left(wide.min(q.w));
        ui.number("held", &says, rect(t.x, t.cy() - 25.0, t.w, 32.0), Ui::style(26.0, 600, c.text, Align::Left));
        ui.text(what, rect(t.x, t.cy() + 7.0, t.w, 18.0), 12.5, 400, c.dim);
        q.cut_left(4.0);
        give_back(ui, q);
    });
}
/// The load now and in the last minute, and who it comes from.
pub fn cpu_card(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let known = st.programs.load;
    let parts = load(st.stats.cpu, known.unwrap_or(0.0));
    let named = [(tr("Programs"), Ink::Plain(c.accent)), ("Windows", Ink::Plain(c.accent.alpha(0.45))), (tr("Free"), Ink::Rest)];
    let one = |(i, ((name, ink), n)): (usize, ((&'static str, Ink), u32))| {
        // Whose the load is takes a second look.
        let says = if known.is_none() && i < 2 { String::new() } else { smooth_core::i18n::percent(n) };
        (name, n as f32 / 100.0, says, ink)
    };
    let all: Vec<Share> = named.into_iter().zip(parts).enumerate().map(one).collect();
    card(ui, a, &all, |ui, mut q| {
        ui.number("load", &percent(st.stats.cpu), q.cut_left(86.0), Ui::style(26.0, 600, c.text, Align::Left));
        curve(ui, q, &st.cpu, 60, 2.0);
    });
}
/// The button for the file cache, as soon as that is worth it.
fn give_back(ui: &mut Ui, room: Rect) {
    const GB: u64 = 1 << 30;
    let cache = ui.st.stats.cache;
    if cache <= 2 * GB {
        return;
    }
    let (c, much) = (ui.c, bytes(cache / GB * GB));
    let whole = tr("Give back {}").replace("{}", &much);
    let wide = |t: &str| ui.p.measure(t, 12.0, 600).ceil() + 1.0 + 12.0 + 6.0 + 18.0;
    // In a language that needs more room the bubble says the rest.
    let says = if wide(&whole) <= room.w { &whole } else { &much };
    let w = wide(says).min(room.w);
    let r = rect(room.right() - w, room.cy() - 15.0, w, 30.0);
    ui.plate(r, 12.0, c.track);
    let mut q = r.inset(9.0, 0.0);
    ui.p.icon(g::SHIELD, q.cut_left(12.0), 12.0, c.accent);
    q.cut_left(6.0);
    ui.text(says, q, 12.0, 600, c.text);
    ui.spot(r, &whole, 12.0, Act::Programs(Do::GiveBack)).tip = Some(tr("Windows lets go of files it keeps in memory").into());
}

fn amount(by: By, memory: u64, cpu: f32, gpu: f32) -> String {
    match by {
        By::Memory => bytes(memory),
        By::Cpu => share(cpu),
        By::Gpu => share(gpu),
    }
}
pub fn list(ui: &mut Ui, mut a: Rect, by: By) {
    let (st, c) = (ui.st, ui.c);
    let (rows, under) = fits(st, a.h);
    let head = match by {
        By::Memory => tr("Takes the most memory"),
        By::Cpu => tr("Works the hardest"),
        By::Gpu => tr("Uses it the most"),
    };
    ui.text(head, a.cut_top(HEAD).inset(0.0, 3.0), 12.5, 600, c.dim);
    for p in listed(st).iter().take(rows) {
        row(ui, a.cut_top(row_height(st, p, false)), p, by, None);
    }
    if under == 0 {
        return;
    }
    a.cut_top(GAP);
    let mut h = a.cut_top(HEAD).inset(0.0, 3.0);
    if by == By::Memory {
        let sum = below(st).filter(|(p, _)| !p.gone).map(|(p, _)| p.back()).sum();
        let all = format!("{} · {}", tr("Close all"), bytes(sum));
        let wide = ui.p.measure(&all, 12.5, 600) + 2.0;
        let r = h.cut_right(wide);
        ui.right(&all, r, 12.5, 600, c.accent);
        ui.spot(r.center(r.w + 12.0, r.h - 2.0), &all, 8.0, Act::Programs(Do::CloseIdle));
        ui.text(tr("Not used for a while"), h, 12.5, 600, c.dim);
    } else {
        ui.text(tr("Busy in the background"), h, 12.5, 600, c.dim);
    }
    for (p, why) in below(st).take(under) {
        row(ui, a.cut_top(row_height(st, p, true)), p, by, Some(why));
    }
}
fn picture(ui: &Ui, p: &Process, r: Rect) {
    if p.gone {
        if let Some(b) = ui.st.app_icon(&p.exe) {
            return ui.p.image_fit(&b, r, 0.35);
        }
    }
    match known(&p.exe) {
        // Nobody may read where the virus scanner is, so there is no picture either.
        Some(n) if !p.exe.contains('\\') && n.contains("Defender") => ui.p.icon(g::SHIELD, r, 20.0, ui.c.accent),
        _ => ui.picture(&IconRef::App(p.exe.clone()), r),
    }
}
/// One program, and below it what it is made of. `why`: it is one of the lines below the list.
fn row(ui: &mut Ui, whole: Rect, p: &Process, by: By, why: Option<&Aside>) {
    let (st, c, below) = (ui.st, ui.c, why.is_some());
    let mut rest = whole;
    let mut r = rest.cut_top(ROW);
    let all = rect(r.x - 8.0, r.y, r.w + 16.0, r.h);
    let over = st.programs.over.as_ref().is_some_and(|o| o.1 == below && o.0.eq_ignore_ascii_case(&p.exe));
    if rest.h > 0.0 {
        ui.plate(rect(all.x, all.y, all.w, whole.h), 11.0, c.card);
    } else if over {
        ui.plate(all, 11.0, c.card);
    }
    let name = name(st, &p.exe);
    let ink = if p.gone { c.faint } else { c.text };
    let says = match why {
        // On average, for that is why it is here.
        Some(Aside::Busy(_, average)) => share(*average),
        _ => amount(by, p.memory, p.cpu, p.gpu),
    };
    let more = match why {
        Some(Aside::Idle(_, secs)) => hours(*secs),
        _ if !p.server.is_empty() && !p.all.is_empty() && known(&p.exe).is_some() => tr("app and server").into(),
        _ if p.count() > 1 => p.count().to_string(),
        _ => String::new(),
    };
    let s = ui.spot(rect(all.x, all.y, all.w, whole.h), &name, 11.0, Act::Programs(Do::Row(p.exe.clone(), below)));
    s.detail = if more.is_empty() { says.clone() } else { format!("{more}, {says}") };
    s.alt = super::menu::program(p).filter(|_| !p.gone).unwrap_or(Act::None);
    picture(ui, p, r.cut_left(26.0).center(24.0, 24.0));
    r.cut_left(10.0);
    if closes(p) {
        // Always there for the keyboard and for screen readers, and to be seen once somebody is on the row.
        let x = rect(r.right() - 25.0, r.cy() - 14.0, 28.0, 28.0);
        if over && !p.gone {
            ui.p.fill(x, ui.shape(x, 8.0), c.bad);
            ui.p.icon(g::CLOSE, x, 12.0, if c.edge.is_some() { c.solid.alpha(1.0) } else { Color::WHITE });
        }
        // Of one that has ended there is nothing to close, but the places below it keep their numbers.
        let act = if p.gone { Do::Row(p.exe.clone(), below) } else { Do::Close(p.clone(), Some(below)) };
        ui.spot(x, &tr("Close {}").replace("{}", &name), 8.0, Act::Programs(act));
    }
    let v = r.cut_right(74.0);
    if !over || p.gone || !closes(p) {
        ui.right(&says, v, 12.5, 600, ink);
    }
    let extra = if more.is_empty() { 0.0 } else { ui.p.measure(&more, 11.5, 400) + 2.0 };
    let wide = (ui.p.measure(&name, 13.0, 400) + 2.0).min((r.w - extra - 8.0).max(0.0));
    ui.text(&name, r.cut_left(wide), 13.0, 400, ink);
    r.cut_left(8.0);
    ui.text(&more, r, 11.5, 400, c.faint);
    if rest.h > 0.0 {
        rest.cut_left(36.0);
        parts(ui, rest, p, by);
    }
}
fn parts(ui: &mut Ui, mut a: Rect, p: &Process, by: By) {
    let c = ui.c;
    for x in p.parts.iter().take(PARTS) {
        let mut r = a.cut_top(LINE);
        let ink = if x.gone || p.gone { c.faint } else { c.dim };
        ui.right(&amount(by, x.memory, x.cpu, x.gpu), r.cut_right(74.0), 12.5, 400, ink);
        let name = label(ui.st, x);
        let n = if x.count > 1 { x.count.to_string() } else { String::new() };
        let wide = (ui.p.measure(&name, 12.5, 400) + 2.0).min(r.w - 24.0);
        ui.text(&name, r.cut_left(wide), 12.5, 400, ink);
        r.cut_left(8.0);
        ui.text(&n, r, 11.5, 400, c.faint);
    }
    if let Some(n) = p.parts.len().checked_sub(PARTS).filter(|n| *n > 0) {
        ui.text(&tr("{} more").replace("{}", &n.to_string()), a.cut_top(LINE), 12.5, 400, c.faint);
    }
}
fn label(st: &State, p: &Part) -> String {
    let does = |k: Kind| match k {
        Kind::Main => tr("Main"),
        Kind::Tabs => tr("Tabs"),
        Kind::Windows => tr("Windows"),
        Kind::Graphics => tr("Graphics"),
        Kind::Helpers => tr("Helpers"),
    };
    match &p.label {
        Label::Own(k) => does(*k).into(),
        Label::Other(exe, Kind::Main) => name(st, exe),
        Label::Other(exe, k) => pair(name(st, exe), does(*k)),
        Label::App => tr("The app").into(),
        Label::Server => tr("Server").into(),
        Label::Tunnel => tr("Tunnel").into(),
        Label::Agent(n) => (*n).into(),
    }
}

/// A line of the menu; `None` is one between them.
struct Line {
    glyph: char,
    label: String,
    /// What it brings, at the other end.
    back: String,
    act: Act,
    /// It can be on or off.
    on: Option<bool>,
}
fn lines(st: &State, p: &Process) -> Vec<Option<Line>> {
    let line = |glyph, label: &str, act| Line { glyph, label: label.into(), back: String::new(), act: Act::Programs(act), on: None };
    let mut v = vec![];
    if closes(p) {
        v.push(Some(Line { back: tr("{} back").replace("{}", &bytes(p.back())), ..line(g::CLOSE, tr("Close"), Do::Close(p.clone(), None)) }));
        v.push(Some(line(g::RESTART, tr("Restart"), Do::Restart(p.clone()))));
    }
    if st.programs.by != By::Gpu && may_end(p) && !p.elevated {
        let on = st.programs.slowed.on(p);
        v.push(Some(Line { on: Some(on), ..line(if on { g::CHECK } else { g::LEAF }, tr("Slow down"), Do::Slow(p.clone())) }));
    }
    v.push(Some(Line { act: Act::Reveal(p.exe.clone()), ..line(g::FOLDER, tr("Show in folder"), Do::GiveBack) }));
    if may_end(p) {
        v.extend([None, Some(line(g::STOP, tr("Hold to end task"), Do::End(p.clone())))]);
    }
    v
}
const ITEM: f32 = 34.0;
const RULE: f32 = 9.0;
pub fn menu_size(st: &State, sh: &Shared, p: &Process) -> (f32, f32) {
    let all = lines(st, p);
    let wide = all.iter().flatten().map(|l| {
        let back = if l.back.is_empty() { 0.0 } else { sh.measure(&l.back, 12.0, 400, None).0 + 24.0 };
        sh.measure(&l.label, 13.0, 600, None).0 + back
    });
    (wide.fold(120.0, f32::max).ceil() + 54.0 + 14.0, all.iter().map(|l| if l.is_some() { ITEM } else { RULE }).sum::<f32>() + 14.0)
}
pub fn menu(ui: &mut Ui, p: &Process) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for l in lines(ui.st, p) {
        let r = a.cut_top(if l.is_some() { ITEM } else { RULE });
        let Some(l) = l else {
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let ends = matches!(l.act, Act::Programs(Do::End(_)));
        let s = ui.spot(r, &l.label, 11.0, l.act);
        s.detail = l.back.clone();
        if let Some(on) = l.on {
            s.role = Role::Toggle(on);
        }
        if ends {
            let radius = ui.shape(r, 11.0);
            ui.p.fill(r, radius, c.bad.alpha(0.2));
            match ui.st.programs.filled {
                Some(v) => {
                    ui.p.clip(r);
                    fill(ui.p, r, radius, r.w * v, c.bad.alpha(FILLED));
                    ui.p.unclip();
                }
                None => ui.out.hold = Some((r, radius)),
            }
        }
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(
            l.glyph,
            q.cut_left(16.0),
            14.0,
            if ends {
                c.text
            } else if l.on == Some(true) {
                c.accent
            } else {
                c.dim
            },
        );
        q.cut_left(12.0);
        if !l.back.is_empty() {
            let wide = ui.p.measure(&l.back, 12.0, 400) + 2.0;
            ui.right(&l.back, q.cut_right(wide), 12.0, 400, c.good);
        }
        ui.text(&l.label, q, 13.0, if ends { 600 } else { 400 }, c.text);
    }
}
/// How much of the front is dots.
const FRONT: f32 = 64.0;
const FILLED: f32 = 0.75;
/// Fills a place up to `to`: whole, and at the front in dots that get fewer.
fn fill(p: &mut Painter, r: Rect, radius: f32, to: f32, col: Color) {
    let whole = ((to - FRONT) / DOT).floor() * DOT;
    if whole > 0.0 {
        p.clip(rect(r.x, r.y, whole, r.h));
        p.fill(r, radius, col);
        p.unclip();
    }
    let (from, n) = (whole.max(0.0), (FRONT / DOT) as usize);
    let across = |x: f32| if p.mirrored() { r.w - x } else { x };
    let mut dots = vec![];
    for (x, y) in (0..n).flat_map(|x| (0..(r.h / DOT) as usize).map(move |y| (x, y))) {
        let (left, top) = (whole + x as f32 * DOT, y as f32 * DOT);
        if left >= from && left + DOT <= r.w && lit(x, y, 1.0 - (x as f32 + 0.5) / n as f32) {
            dots.push(vec![(across(left), top), (across(left + DOT), top), (across(left + DOT), top + DOT), (across(left), top + DOT)]);
        }
    }
    p.contours(&dots, r, col);
}
/// The same as something that moves while it is held.
pub fn filling(cx: &Cx, r: Rect, radius: f32) -> windows::core::Result<Filling> {
    let k = cx.scale;
    let col = cx.st.pal.bad.alpha(FILLED);
    Filling::new(cx.gfx, crate::surface::px(r, k), radius * k, k, FRONT, cx.st.rtl, |p| {
        let a = p.area();
        fill(p, a, 0.0, a.w, col)
    })
}

#[cfg(test)]
mod tests;
