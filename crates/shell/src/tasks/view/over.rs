//! What lies over the page: a menu, the question before many processes are ended, and a note at the bottom.
use super::*;

const ITEM: f32 = 34.0;
const GAP: f32 = 9.0;
const EDGE: f32 = 7.0;
const ROUND: f32 = 12.0;

struct Item {
    glyph: char,
    label: String,
    /// None when it can do nothing now.
    act: Option<Act>,
    bad: bool,
    /// A check in front: what it switches is on.
    on: Option<bool>,
}
fn item(glyph: char, label: &str, act: Act) -> Option<Item> {
    Some(Item { glyph, label: label.into(), act: Some(act), bad: false, on: None })
}

pub(super) fn draw(v: &mut V) {
    let m = v.m;
    if let Some(note) = &m.note {
        self::note(v, note);
    }
    if let Some(menu) = &m.menu {
        v.hits.clear();
        self::menu(v, menu);
    }
    if let Some(Ask::End(pick, name, all)) = &m.ask {
        v.hits.clear();
        ask(v, pick, name, all.len());
    }
    if m.tip && m.menu.is_none() && m.ask.is_none() {
        tip(v);
    }
}

/// What a button without words does, below it or beside the strip at the side.
fn tip(v: &V) {
    let Some(h) = v.hits.iter().rfind(|h| h.tip && v.hovered(&h.act)) else { return };
    let (w, high) = (v.wide(&h.label, 12.0, 400) + 20.0, 28.0);
    let r = if h.r.x < RAIL { rect(h.r.right() + 8.0, h.r.cy() - high / 2.0, w, high) } else { rect((h.r.cx() - w / 2.0).min(v.p.size.0 - w - 8.0), h.r.bottom() + 6.0, w, high) };
    sheet(v, r, 8.0);
    v.center(&h.label, r, 12.0, 400, v.c.text);
}

fn shadow(v: &V, r: Rect, radius: f32) {
    if v.c.edge.is_some() {
        return;
    }
    let k = if v.c.dark { 1.0 } else { 0.6 };
    for (grow, a) in [(10.0, 0.05), (6.0, 0.07), (3.0, 0.09), (1.0, 0.12)] {
        v.p.fill(r.inset(-grow, -grow).offset(0.0, grow * 0.5), radius + grow, Color::BLACK.alpha(a * k));
    }
}
/// What menus and questions are drawn on: not glass, since the page under them shows.
fn sheet(v: &V, r: Rect, radius: f32) {
    let c = v.c;
    shadow(v, r, radius);
    let fill = if c.edge.is_some() {
        c.solid
    } else if c.dark {
        c.solid.mix(Color::WHITE, 0.06).alpha(1.0)
    } else {
        Color::WHITE
    };
    v.p.fill(r, radius, fill);
    v.p.stroke(r, radius, 1.0, c.edge.unwrap_or(c.rim.0.alpha(if c.dark { 0.12 } else { 0.9 })));
    if c.edge.is_none() && !c.dark {
        v.p.stroke(r, radius, 1.0, Color::BLACK.alpha(0.08));
    }
}

fn items(m: &Model, of: &MenuOf) -> Vec<Option<Item>> {
    match of {
        MenuOf::More => vec![
            item(g::WINDOW, "Task Manager of Windows", Act::Windows),
            Some(Item { glyph: if m.paused { g::PLAY } else { g::PAUSE }, label: if m.paused { tr("Resume") } else { tr("Pause") }.into(), act: Some(Act::Pause), bad: false, on: None }),
        ],
        MenuOf::Startup(e) => {
            let Some(s) = m.startup.iter().find(|s| s.key() == *e) else { return vec![] };
            let toggle = if s.on { "Do not start it" } else { "Start it when I sign in" };
            vec![
                Some(Item { glyph: g::POWER, label: toggle.into(), act: (!s.locked).then(|| Act::Startup(e.clone())), bad: false, on: None }),
                item(g::SHIELD, "Task Manager as administrator", Act::Elevate).filter(|_| s.locked && !m.admin),
                None,
                item(g::FOLDER, "Show the file", Act::ShowFile(s.exe.clone())),
                item(g::COPY, tr("Copy the path"), Act::CopyPath(s.exe.clone())),
            ]
        }
        MenuOf::Row(pick) => {
            let found = match pick {
                Pick::App(key) => m.apps.iter().find(|a| &a.key == key).map(|a| (a.exe.as_str(), &a.procs[..])),
                Pick::Proc(id) => m.apps.iter().flat_map(|a| &a.procs).find(|p| p.id == *id).map(|p| (p.exe.as_str(), std::slice::from_ref(p))),
            };
            let Some((exe, procs)) = found else { return vec![] };
            let (n, may_end) = (procs.len(), procs.iter().any(|p| p.may_end));
            // Several processes are asked about; the window does that for what is picked.
            let end = match (may_end, n > 1) {
                (false, _) => None,
                (true, true) => Some(Act::End),
                (true, false) => Some(Act::EndNow(pick.clone())),
            };
            let raise = item(g::SHIELD, "Task Manager as administrator", Act::Elevate).filter(|_| !may_end && !m.admin && procs.iter().any(Proc::guarded));
            vec![
                Some(Item { glyph: g::CLOSE, label: tr("End task").into(), act: end, bad: true, on: None }),
                Some(Item { glyph: g::LEAF, label: "Efficiency mode".into(), act: may_end.then(|| Act::Efficiency(pick.clone())), bad: false, on: Some(crate::tasks::window::efficient(procs)) }),
                raise,
                None,
                item(g::FOLDER, "Show the file", Act::ShowFile(exe.into())),
                item(g::COPY, tr("Copy the path"), Act::CopyPath(exe.into())),
            ]
        }
    }
}

fn menu(v: &mut V, menu: &Menu) {
    let (m, c) = (v.m, v.c);
    let (w, h) = v.p.size;
    let mut all = items(m, &menu.of);
    all.dedup_by(|a, b| a.is_none() && b.is_none());
    let text_w = all.iter().flatten().map(|i| v.wide(&i.label, 13.0, 400)).fold(120.0, f32::max);
    let checks = all.iter().flatten().any(|i| i.on.is_some());
    let mw = (EDGE * 2.0 + 11.0 + 16.0 + 12.0 + text_w + if checks { 28.0 } else { 0.0 } + 11.0).min(w - 16.0);
    let mh = EDGE * 2.0 + all.iter().map(|i| if i.is_some() { ITEM } else { GAP }).sum::<f32>();
    // Where it was asked for is a place as it is seen; here places count from where one begins to read.
    let (ax, ay) = (if v.p.mirrored() { w - menu.at.0 } else { menu.at.0 }, menu.at.1);
    let x = if ax + mw > w - 8.0 { (ax - mw).max(8.0) } else { ax };
    let y = if ay + mh > h - 8.0 { (ay - mh).max(8.0) } else { ay };
    let r = rect(x, y, mw, mh);
    v.hit(rect(0.0, 0.0, w, h), Act::Dismiss, "Close the menu", Role::Button);
    sheet(v, r, ROUND);
    let mut a = r.inset(EDGE, EDGE);
    for i in all {
        let Some(i) = i else {
            let s = a.cut_top(GAP);
            v.p.fill(rect(s.x + 8.0, s.cy() - 0.5, s.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let row = a.cut_top(ITEM);
        let mut q = row.inset(11.0, 0.0);
        let col = match (&i.act, i.bad) {
            (None, _) => c.faint,
            (_, true) => c.bad,
            _ => c.text,
        };
        if let Some(act) = &i.act {
            v.glow(row, 8.0, act);
            v.focus(row, 8.0, act);
        }
        v.p.icon(
            i.glyph,
            q.cut_left(16.0),
            14.0,
            if i.act.is_none() {
                c.faint
            } else if i.bad {
                c.bad
            } else {
                c.dim
            },
        );
        q.cut_left(12.0);
        if let Some(on) = i.on {
            let check = q.cut_right(20.0);
            if on {
                v.p.icon(g::CHECK, check, 12.0, c.accent);
            }
        }
        v.text(&i.label, q, 13.0, 400, col);
        if let Some(act) = i.act {
            let role = i.on.map_or(Role::Button, Role::Toggle);
            v.hit(row, act, i.label, role).on = i.on == Some(true);
        }
    }
}

/// What ending `n` of the `all` processes of an app does.
pub(super) fn asks(n: usize, all: usize, windows: bool) -> String {
    let what = if n < all { "{} of its {all} processes end. The others cannot be ended from here." } else { "All {} of its processes end with it." };
    let then = if windows { "Without these parts, Windows may not work as it should until you restart." } else { "What is not saved in them is lost." };
    format!("{} {then}", what.replace("{}", &n.to_string()).replace("{all}", &all.to_string()))
}

fn ask(v: &mut V, pick: &Pick, name: &str, n: usize) {
    let c = v.c;
    let (w, h) = v.p.size;
    if c.edge.is_none() {
        v.p.fill(rect(0.0, 0.0, w, h), 0.0, Color::BLACK.alpha(if c.dark { 0.45 } else { 0.25 }));
    }
    let cw = 400.0f32.min(w - 48.0);
    let inner = cw - 48.0;
    let title = "End {}?".replace("{}", name);
    let app = v.m.apps.iter().find(|a| matches!(pick, Pick::App(key) if a.key == *key));
    let body = asks(n, app.map_or(n, |a| a.procs.len()), app.is_some_and(|a| a.group == Group::Windows));
    let th = v.p.height(&title, 17.0, 600, inner);
    let bh = v.p.height(&body, 13.0, 400, inner);
    let ch = 24.0 + th + 10.0 + bh + 24.0 + 32.0 + 24.0;
    let r = rect((w - cw) / 2.0, (h - ch) / 2.0, cw, ch);
    sheet(v, r, 16.0);
    let mut a = r.inset(24.0, 24.0);
    v.para(&title, a.cut_top(th), 17.0, 600, c.text);
    a.cut_top(10.0);
    v.para(&body, a.cut_top(bh), 13.0, 400, c.dim);
    let row = a.cut_bottom(32.0);
    let half = (row.w - 8.0) / 2.0;
    let end = rect(row.x, row.y, half, row.h);
    let cancel = rect(row.right() - half, row.y, half, row.h);
    let (end_act, cancel_act) = (Act::EndNow(pick.clone()), Act::Dismiss);
    let dark_ink = rgb(0x101014);
    let (back, ink) = match c.edge {
        Some(_) => (c.accent, c.on_accent),
        None if c.bad.contrast(Color::WHITE) >= c.bad.contrast(dark_ink) => (c.bad, Color::WHITE),
        None => (c.bad, dark_ink),
    };
    v.p.fill(end, 14.0, back);
    if v.hovered(&end_act) {
        v.p.fill(end, 14.0, Color::WHITE.alpha(0.1));
    }
    v.center("End all", end.inset(8.0, 0.0), 13.0, 600, ink);
    v.plate(cancel, 14.0, c.track);
    v.glow(cancel, 14.0, &cancel_act);
    v.center(tr("Cancel"), cancel.inset(8.0, 0.0), 13.0, 600, c.text);
    v.focus(end.inset(-3.0, -3.0), 17.0, &end_act);
    v.focus(cancel.inset(-3.0, -3.0), 17.0, &cancel_act);
    v.hit(end, end_act, "End all", Role::Button);
    v.hit(cancel, cancel_act, tr("Cancel"), Role::Button);
}

fn note(v: &mut V, says: &str) {
    let c = v.c;
    let (w, h) = v.p.size;
    let room = w - LEFT - PAD;
    let tw = v.wide(says, 12.5, 400);
    let button = v.m.offer.then(|| 12.0 + 14.0 + 6.0 + v.wide(RAISE, 12.5, 600) + 12.0);
    let nw = (14.0 + 16.0 + 8.0 + tw + 16.0 + button.unwrap_or(0.0)).min(room);
    let r = rect(LEFT + (room - nw) / 2.0, h - 12.0 - 34.0, nw, 34.0);
    sheet(v, r, 17.0);
    let mut q = r.inset(14.0, 0.0);
    if let Some(bw) = button {
        let b = rect(r.right() - bw - 4.0, r.y + 4.0, bw, r.h - 8.0);
        q.w = b.x - 8.0 - q.x;
        let act = Act::ElevateNote;
        v.p.fill(b, 13.0, c.accent);
        if v.hovered(&act) {
            v.p.fill(b, 13.0, c.on_accent.alpha(0.1));
        }
        let mut t = b.inset(12.0, 0.0);
        v.p.icon(g::SHIELD, t.cut_left(14.0), 12.0, c.on_accent);
        t.cut_left(6.0);
        v.text(RAISE, t, 12.5, 600, c.on_accent);
        v.focus(b.inset(-2.0, -2.0), 15.0, &act);
        v.hit(b, act, RAISE, Role::Button);
    }
    v.p.icon(g::INFO, q.cut_left(16.0), 14.0, c.warn);
    q.cut_left(8.0);
    v.text(says, q, 12.5, 400, c.text);
}
