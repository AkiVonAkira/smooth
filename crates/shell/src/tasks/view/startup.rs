//! What starts when the user signs in, and a switch for each.
use super::*;
use smooth_core::taskmgr::Place;

pub(super) const ROW: f32 = 52.0;
const HEADER: f32 = 30.0;
const FROM: f32 = 220.0;
/// The switch, as Smooth draws it everywhere.
const SWITCH: (f32, f32) = (42.0, 24.0);
/// From the end of a row to where the column "From" ends: the switch, a lock and their gaps.
const TAIL: f32 = 12.0 + SWITCH.0 + 12.0 + 24.0 + 12.0;

pub(super) fn place(p: Place) -> &'static str {
    match p {
        Place::UserRun => tr("Registry, for you"),
        Place::MachineRun => tr("Registry, for everyone"),
        Place::MachineRun32 => tr("Registry, for everyone (32-bit)"),
        Place::UserFolder => tr("Startup folder, for you"),
        Place::CommonFolder => tr("Startup folder, for everyone"),
    }
}

pub(super) fn draw(v: &mut V, area: Rect) {
    let (m, c) = (v.m, v.c);
    let mut a = area;
    let on = m.startup.iter().filter(|s| s.on).count();
    let says = if m.startup.is_empty() {
        tr("Nothing starts when you sign in").to_string()
    } else {
        tr("{} of {} start when you sign in").replacen("{}", &on.to_string(), 1).replacen("{}", &m.startup.len().to_string(), 1)
    };
    v.text(&says, a.cut_top(36.0), 13.0, 400, c.dim);
    a.cut_top(10.0);
    let from = a.w >= 520.0;
    let mut head = a.cut_top(HEADER);
    v.right(tr("Starts"), head.cut_right(TAIL).inset(12.0, 0.0), 12.0, 400, c.dim);
    if from {
        let f = head.cut_right(FROM);
        v.p.fill(rect(f.x, f.cy() - 7.0, 1.0, 14.0), 0.0, c.line);
        v.text(tr("From"), f.inset(12.0, 0.0), 12.0, 400, c.dim);
        v.p.fill(rect(f.right(), f.cy() - 7.0, 1.0, 14.0), 0.0, c.line);
    }
    v.text(tr("Name"), rect(head.x + 52.0, head.y, head.w - 52.0, head.h), 12.0, 400, c.dim);
    v.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
    a.cut_top(4.0);
    let body = a;
    let total = m.startup.len() as f32 * ROW + 8.0;
    v.page.body = Some((body, total));
    v.p.clip(body);
    for (i, s) in m.startup.iter().enumerate() {
        let r = rect(body.x, body.y - m.scroll + i as f32 * ROW, body.w, ROW);
        if r.bottom() <= body.y || r.y >= body.bottom() {
            continue;
        }
        entry(v, i, s, r, from, body);
    }
    v.p.unclip();
}

fn entry(v: &mut V, i: usize, s: &Startup, r: Rect, from: bool, body: Rect) {
    let c = v.c;
    let line = r.inset(0.0, 2.0);
    let act = Act::Startup(i);
    v.glow(line, 10.0, &act);
    let mut q = line.inset(12.0, 0.0);
    let icon = q.cut_left(28.0).center(28.0, 28.0);
    match v.m.icons.get(&s.exe.to_lowercase()) {
        Some(b) => v.p.image_fit(b, icon, 1.0),
        None => crate::ui::letter(v.p, &c, &s.name, icon),
    }
    q.cut_left(12.0);
    let switch = q.cut_right(SWITCH.0 + 12.0);
    let t = rect(switch.right() - SWITCH.0, switch.cy() - SWITCH.1 / 2.0, SWITCH.0, SWITCH.1);
    let fade = if s.locked { 0.45 } else { 1.0 };
    if s.on {
        v.p.fill(t, 12.0, c.accent.alpha(fade));
    } else {
        v.plate(t, 12.0, c.track);
    }
    let knob = if s.on { t.right() - 12.0 } else { t.x + 12.0 };
    v.p.circle(knob, t.cy(), 8.5, if s.on { c.on_accent } else { c.dim.alpha(c.dim.a * fade) });
    let why = tr("Only an administrator can change it");
    let lock = q.cut_right(24.0);
    if s.locked {
        v.p.icon(g::LOCK, lock, 12.0, c.faint);
    }
    q.cut_right(12.0);
    let mut second = if s.command.is_empty() { s.exe.as_str() } else { s.command.as_str() };
    if from {
        let f = q.cut_right(FROM);
        let ft = f.inset(12.0, 0.0);
        if s.locked {
            v.text(place(s.place), rect(ft.x, ft.cy() - 19.0, ft.w, 20.0), 12.5, 400, c.dim);
            v.text(why, rect(ft.x, ft.cy() + 1.0, ft.w, 18.0), 11.5, 400, c.faint);
        } else {
            v.text(place(s.place), ft, 12.5, 400, c.dim);
        }
        q.cut_right(12.0);
    } else if s.locked {
        second = why;
    }
    v.text(&s.name, rect(q.x, q.cy() - 19.0, q.w, 20.0), 13.0, 600, c.text);
    v.text(second, rect(q.x, q.cy() + 1.0, q.w, 18.0), 11.5, 400, c.faint);
    v.focus(line, 10.0, &act);
    if let Some(seen) = within(line, body) {
        let mut label = format!("{}, {}", s.name, place(s.place));
        if s.locked {
            label = format!("{label}, {why}");
        }
        let h = v.hit(seen, act, label, Role::Toggle(s.on));
        h.alt = Some(MenuOf::Startup(i));
        h.on = s.on;
    }
}
