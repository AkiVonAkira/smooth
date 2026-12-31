//! The processes: apps and what works for them, in groups, with what each takes.
use super::*;
use crate::views::bar::{load_color, part, percent};
use smooth_compose::reading::starts_rtl;
use smooth_core::taskmgr::{Load, Status};

const HEADER: f32 = 30.0;
pub(super) const ROW: f32 = 32.0;
pub(super) const GROUP: f32 = 40.0;
/// Room for the scroll bar beside the list.
const BAR: f32 = 10.0;
/// Between the side of a cell and its text.
const CELL: f32 = 12.0;
/// Where icons and the names of groups begin, and the processes of an app.
const ICON: f32 = 32.0;
const INDENT: f32 = 24.0;
const NAME_LEAST: f32 = 200.0;
/// The columns besides the name, and how wide they are.
const WIDTHS: [(Column, f32); 6] = [(Column::Status, 72.0), (Column::Cpu, 72.0), (Column::Memory, 104.0), (Column::Io, 96.0), (Column::Gpu, 72.0), (Column::Pid, 72.0)];
/// Which go first when the window gets narrow: the least important.
const DROPS: [Column; 4] = [Column::Pid, Column::Io, Column::Status, Column::Gpu];

/// The columns that fit into a list `w` wide: what they are, where they begin and how wide they are. The name takes the rest.
pub(super) fn columns(w: f32) -> Vec<(Column, f32, f32)> {
    let mut shown = WIDTHS.to_vec();
    let sum = |s: &[(Column, f32)]| s.iter().map(|c| c.1).sum::<f32>();
    for d in DROPS {
        if NAME_LEAST + sum(&shown) <= w {
            break;
        }
        shown.retain(|c| c.0 != d);
    }
    let name = (w - sum(&shown)).max(0.0);
    let mut x = name;
    let mut out = vec![(Column::Name, 0.0, name)];
    for (c, cw) in shown {
        out.push((c, x, cw));
        x += cw;
    }
    out
}
pub(super) fn height(l: &Line) -> f32 {
    match l {
        Line::Group(..) => GROUP,
        _ => ROW,
    }
}
fn column_name(c: Column) -> &'static str {
    match c {
        Column::Name => tr("Name"),
        Column::Status => tr("Status"),
        Column::Cpu => tr("CPU"),
        Column::Memory => tr("Memory"),
        Column::Io => tr("I/O"),
        Column::Gpu => tr("GPU"),
        Column::Pid => tr("PID"),
    }
}
pub(super) fn group_name(g: Group) -> &'static str {
    match g {
        Group::Apps => tr("Apps"),
        Group::Background => tr("Background processes"),
        Group::Windows => tr("Windows processes"),
    }
}
fn status_name(s: Status) -> Option<&'static str> {
    match s {
        Status::Running => None,
        Status::Suspended => Some(tr("Suspended")),
        Status::Efficient => Some(tr("Efficiency mode")),
        Status::Hung => Some(tr("Not responding")),
    }
}
/// How much of something a cell stands for, 0–1: what decides how strongly it is tinted.
fn heat(c: Column, l: &Load, memory: u64) -> f32 {
    let v = match c {
        Column::Cpu => l.cpu,
        // A quarter of all memory is a lot for one program.
        Column::Memory => part(l.memory, memory) * 4.0,
        Column::Io => (l.io / (50.0 * 1048576.0)) as f32,
        Column::Gpu => l.gpu,
        _ => 0.0,
    };
    v.clamp(0.0, 1.0)
}

pub(super) fn draw(v: &mut V, area: Rect) {
    let (m, c) = (v.m, v.c);
    let mut a = area;
    search_row(v, a.cut_top(36.0));
    a.cut_top(10.0);
    let lw = a.w - BAR;
    let cols = columns(lw);
    header(v, rect(a.x, a.y, lw, HEADER), &cols);
    a.cut_top(HEADER);
    v.p.fill(rect(a.x, a.y, lw, 1.0), 0.0, c.line);
    a.cut_top(4.0);
    let body = a;
    let total = m.lines.iter().map(height).sum::<f32>() + 8.0;
    v.page.body = Some((body, total));
    if m.apps.is_empty() && m.order.search.is_empty() {
        return waiting(v, body, &cols);
    }
    if m.lines.is_empty() {
        return nothing(v, body);
    }
    v.p.clip(body);
    let mut y = body.y - m.scroll;
    for line in &m.lines {
        let lh = height(line);
        // Only the rows in sight are painted.
        if y + lh > body.y {
            row(v, line, rect(body.x, y, lw, lh), &cols, body);
        }
        y += lh;
        if y >= body.bottom() {
            break;
        }
    }
    v.p.unclip();
    if total > body.h {
        let (track, room) = (body.inset(0.0, 4.0), total - body.h);
        let th = (track.h * body.h / total).max(28.0);
        let ty = track.y + (track.h - th) * (m.scroll / room).clamp(0.0, 1.0);
        v.p.fill(rect(track.right() - 4.0, ty, 3.0, th), 1.5, if c.edge.is_some() { c.text } else { c.text.alpha(0.28) });
    }
}

fn search_row(v: &mut V, r: Rect) {
    let (m, c) = (v.m, v.c);
    let s = &m.stats;
    let known = s.mem_total > 0;
    let mut rings = vec![(tr("CPU"), s.cpu, Meter::Cpu), (tr("Memory"), part(s.mem_used, s.mem_total), Meter::Memory)];
    if let Some(gpu) = s.gpus.first() {
        rings.push((tr("GPU"), gpu.load, Meter::Gpu(0)));
    }
    let value_w = v.wide(&percent(1.0), 12.5, 600);
    let group = |v: &V, label: &str, words: bool| 18.0 + 6.0 + if words { v.wide(label, 12.5, 400) + 8.0 } else { 0.0 } + value_w;
    let all = |v: &V, words: bool| rings.iter().map(|g| group(v, g.0, words) + 18.0).sum::<f32>();
    let words = r.w - all(v, true) >= 190.0;
    let mut q = r;
    for (label, value, meter) in rings.iter().rev() {
        let g = q.cut_right(group(v, label, words));
        q.cut_right(18.0);
        let act = Act::Meter(*meter);
        let says = if known { percent(*value) } else { "—".into() };
        v.glow(g.inset(-6.0, 3.0), 8.0, &act);
        let mut gq = g;
        let ring = gq.cut_left(18.0);
        v.p.ring(ring.cx(), ring.cy(), 7.5, 2.5, if known { *value } else { 0.0 }, load_color(&c, *value), c.track);
        gq.cut_left(6.0);
        v.right(&says, gq.cut_right(value_w), 12.5, 600, if known { c.text } else { c.faint });
        if words {
            v.text(label, gq, 12.5, 400, c.dim);
        }
        v.focus(g.inset(-6.0, 3.0), 8.0, &act);
        v.hit(g.inset(-6.0, 3.0), act, format!("{label} {says}"), Role::Button);
    }
    q.cut_right(4.0);
    field(v, q);
}

fn field(v: &mut V, r: Rect) {
    let (m, c) = (v.m, v.c);
    let on = m.caret.is_some();
    let act = Act::Search;
    v.plate(r, 12.0, if on { c.raised.alpha(c.raised.a * 0.6) } else { c.well });
    if on && c.edge.is_some() {
        v.p.stroke(r, 12.0, 2.0, c.accent);
    } else if !on {
        v.glow(r, 12.0, &act);
    }
    v.focus(r, 12.0, &act);
    let mut a = r.inset(14.0, 0.0);
    v.p.icon(g::SEARCH, a.cut_left(16.0), 14.0, c.dim);
    a.cut_left(10.0);
    let text = &m.order.search;
    let placeholder = tr("Search name, PID or path");
    v.hit(r, act, placeholder, Role::Field);
    if !text.is_empty() {
        let x = a.cut_right(28.0).center(28.0, 28.0);
        a.cut_right(6.0);
        let act = Act::ClearSearch;
        v.glow(x, 8.0, &act);
        v.p.icon(g::CLOSE, x, 10.0, c.dim);
        v.focus(x, 8.0, &act);
        v.hit(x, act, tr("Clear the search"), Role::Button);
    }
    v.page.search = Some((a, 13.0));
    if text.is_empty() {
        return v.text(placeholder, a, 13.0, 400, c.faint);
    }
    // From where the text begins, which is its right end in a mirrored layout.
    let sh = v.p.shared();
    let (rtl, mirrored) = (starts_rtl(text), v.p.mirrored());
    let wide = sh.typed(text, 13.0, 400, rtl);
    let from_start = |x: f32| if mirrored { wide - x } else { x };
    let (caret, anchor) = m.caret.unwrap_or((text.chars().count(), text.chars().count()));
    let caret_x = from_start(sh.caret_at(text, 13.0, 400, caret, rtl));
    let shift = (caret_x - a.w + 4.0).max(0.0);
    v.p.clip(a.inset(-1.0, 0.0));
    if on && caret != anchor {
        for (l, r) in sh.pieces(text, 13.0, 400, (caret.min(anchor), caret.max(anchor)), rtl) {
            let (l, r) = if mirrored { (wide - r, wide - l) } else { (l, r) };
            v.p.fill(rect(a.x + l - shift, a.cy() - 10.0, r - l, 20.0), 4.0, c.accent.alpha(0.35));
        }
    }
    v.p.typed(text, rect(a.x - shift, a.y, wide, a.h), 13.0, 400, c.text, rtl);
    if on {
        v.p.fill(rect(a.x + caret_x - shift, a.cy() - 9.0, 1.6, 18.0), 0.8, c.text);
    }
    v.p.unclip();
}

fn header(v: &mut V, r: Rect, cols: &[(Column, f32, f32)]) {
    let (m, c) = (v.m, v.c);
    for (i, &(col, x, cw)) in cols.iter().enumerate() {
        let cell = rect(r.x + x, r.y, cw, r.h);
        if i > 0 {
            v.p.fill(rect(cell.x, cell.cy() - 7.0, 1.0, 14.0), 0.0, c.line);
        }
        let act = Act::Sort(col);
        let on = m.order.by == col;
        v.glow(cell.inset(2.0, 2.0), 8.0, &act);
        let label = column_name(col);
        let (ink, weight) = if on { (c.accent, 600) } else { (c.dim, 400) };
        let tw = v.wide(label, 12.0, weight);
        let arrow = if m.order.up { g::UP } else { g::DOWN };
        if matches!(col, Column::Name | Column::Status) {
            let start = if col == Column::Name { ICON } else { CELL };
            let t = rect(cell.x + start, cell.y, tw.min(cell.w - start - CELL - 14.0).max(0.0), cell.h);
            v.text(label, t, 12.0, weight, ink);
            if on {
                v.p.icon(arrow, rect(t.right() + 4.0, cell.y, 10.0, cell.h), 8.0, ink);
            }
        } else {
            let t = rect(cell.right() - CELL - tw.min(cell.w - CELL * 2.0), cell.y, tw.min(cell.w - CELL * 2.0), cell.h);
            v.right(label, t, 12.0, weight, ink);
            if on {
                v.p.icon(arrow, rect(t.x - 14.0, cell.y, 10.0, cell.h), 8.0, ink);
            }
        }
        v.focus(cell.inset(2.0, 2.0), 8.0, &act);
        v.hit(cell, act, tr("Sort by {}").replace("{}", label), Role::Button);
    }
}

/// One line of an app or of a process.
struct Item<'a> {
    pick: Pick,
    name: &'a str,
    exe: &'a str,
    /// How many processes an app has, and whether they are shown.
    count: Option<(usize, bool, &'a str)>,
    load: Load,
    status: Status,
    pid: Option<u32>,
    deep: bool,
}

fn row(v: &mut V, line: &Line, r: Rect, cols: &[(Column, f32, f32)], body: Rect) {
    let m = v.m;
    match *line {
        Line::Group(g, n) => group(v, g, n, r, body),
        Line::App(i) => {
            let Some(a) = m.apps.get(i) else { return };
            let single = (a.procs.len() == 1).then(|| a.procs[0].id.pid);
            let item = Item {
                pick: Pick::App(a.key.clone()),
                name: &a.name,
                exe: &a.exe,
                count: Some((a.procs.len(), m.order.open.contains(&a.key), &a.key)),
                load: a.load,
                status: a.status,
                pid: single,
                deep: false,
            };
            cells(v, &item, r, cols, body);
        }
        Line::Proc(i, j) => {
            let Some(p) = m.apps.get(i).and_then(|a| a.procs.get(j)) else { return };
            let name = if p.name.is_empty() { p.exe.rsplit(['\\', '/']).next().unwrap_or(&p.exe) } else { &p.name };
            let item = Item { pick: Pick::Proc(p.id), name, exe: &p.exe, count: None, load: p.load, status: p.status, pid: Some(p.id.pid), deep: true };
            cells(v, &item, r, cols, body);
        }
    }
}

fn group(v: &mut V, g: Group, n: usize, r: Rect, body: Rect) {
    let c = v.c;
    let bar = rect(r.x, r.y + 6.0, r.w, 32.0);
    let folded = v.m.order.folded.contains(&g);
    let act = Act::Fold(g);
    v.plate(bar, 10.0, c.card);
    v.glow(bar, 10.0, &act);
    v.p.icon(if folded { g::RIGHT } else { g::DOWN }, rect(bar.x + 8.0, bar.y, 16.0, bar.h), 10.0, c.dim);
    let says = format!("{} ({n})", group_name(g));
    v.text(&says, rect(bar.x + ICON, bar.y, bar.w - ICON - CELL, bar.h), 13.0, 600, c.text);
    v.focus(bar, 10.0, &act);
    if let Some(seen) = within(bar, body) {
        v.hit(seen, act, says, Role::Toggle(!folded));
    }
}

fn cells(v: &mut V, it: &Item, r: Rect, cols: &[(Column, f32, f32)], body: Rect) {
    let (m, c) = (v.m, v.c);
    let line = r.inset(0.0, 1.0);
    let act = Act::Pick(it.pick.clone());
    let chosen = m.pick.as_ref() == Some(&it.pick);
    if chosen {
        v.chosen(line, 8.0);
    } else {
        v.glow(line, 8.0, &act);
    }
    let text = v.ink(chosen, c.text);
    let quiet = v.ink(chosen, c.dim);
    let mut label = it.name.to_string();
    for &(col, x, cw) in cols {
        let cell = rect(r.x + x, r.y, cw, r.h);
        match col {
            Column::Name => {
                let at = if it.deep { ICON + INDENT } else { ICON };
                let icon = rect(cell.x + at, cell.cy() - 8.0, 16.0, 16.0);
                match m.icons.get(&it.exe.to_lowercase()) {
                    Some(b) => v.p.image_fit(b, icon, 1.0),
                    None => crate::ui::letter(v.p, &c, it.name, icon),
                }
                let mut q = rect(icon.right() + 10.0, cell.y, cell.right() - icon.right() - 10.0 - CELL, cell.h);
                if let Some((n, _, _)) = it.count.filter(|x| x.0 > 1) {
                    let says = format!("({n})");
                    let nw = v.wide(&says, 13.0, 400);
                    let tw = v.wide(it.name, 13.0, 400).min(q.w - nw - 4.0).max(0.0);
                    v.text(it.name, q.cut_left(tw), 13.0, 400, text);
                    q.cut_left(4.0);
                    v.text(&says, q, 13.0, 400, quiet);
                    label = format!("{} ({n})", it.name);
                } else {
                    v.text(it.name, q, 13.0, 400, if it.deep { quiet } else { text });
                }
            }
            Column::Status => {
                let glyph = match it.status {
                    Status::Running => None,
                    Status::Efficient => Some((g::LEAF, v.ink(chosen, c.good))),
                    Status::Suspended => Some((g::PAUSE, quiet)),
                    Status::Hung => Some((WARNING, v.ink(chosen, c.warn))),
                };
                if let Some((gl, col)) = glyph {
                    v.p.icon(gl, rect(cell.x + CELL - 1.5, cell.y, 16.0, cell.h), 13.0, col);
                }
            }
            Column::Pid => {
                let (says, col) = match it.pid {
                    Some(pid) => (pid.to_string(), quiet),
                    None => ("—".to_string(), v.ink(chosen, c.faint)),
                };
                v.right(&says, cell.inset(CELL, 0.0), 13.0, 400, col);
            }
            _ => {
                let (says, zero) = match col {
                    Column::Cpu => (share(it.load.cpu), it.load.cpu < 0.0005),
                    Column::Memory => (megabytes(it.load.memory as f64), it.load.memory == 0),
                    Column::Io => (format!("{} {}", one(it.load.io / 1048576.0), tr("MB/s")), it.load.io < 5243.0),
                    _ => (share(it.load.gpu), it.load.gpu < 0.0005),
                };
                let h = heat(col, &it.load, m.stats.mem_total);
                tint(v, cell, h, chosen);
                let weight = if c.edge.is_some() && h > 0.5 { 600 } else { 400 };
                v.right(&says, cell.inset(CELL, 0.0), 13.0, weight, if zero { quiet } else { text });
            }
        }
    }
    if let Some(s) = status_name(it.status) {
        label = format!("{label}, {s}");
    }
    v.focus(line, 8.0, &act);
    if let Some(seen) = within(line, body) {
        let h = v.hit(seen, act, label, Role::Radio(chosen));
        h.alt = Some(MenuOf::Row(it.pick.clone()));
        h.on = chosen;
    }
    // The arrow that shows the processes of an app lies on top of its row.
    if let Some((n, open, key)) = it.count.filter(|x| x.0 > 1) {
        let x = rect(r.x + 4.0, r.cy() - 12.0, 24.0, 24.0);
        let act = Act::Open(key.to_string());
        v.glow(x, 6.0, &act);
        v.p.icon(if open { g::DOWN } else { g::RIGHT }, x, 10.0, quiet);
        v.focus(x, 6.0, &act);
        if let Some(seen) = within(x, body) {
            let says = if open { tr("Hide the {} processes of {}") } else { tr("Show the {} processes of {}") };
            v.hit(seen, act, says.replacen("{}", &n.to_string(), 1).replacen("{}", it.name, 1), Role::Toggle(open));
        }
    }
}

/// The tint of a cell by how much it stands for: none at nothing, clearer the more it is.
fn tint(v: &V, cell: Rect, heat: f32, chosen: bool) {
    let c = v.c;
    if heat < 0.01 || c.edge.is_some() || chosen && heat < 0.2 {
        return;
    }
    let base = if heat > 0.8 { c.accent.mix(c.warn, (heat - 0.8) * 5.0) } else { c.accent };
    let a = if c.dark { 0.05 + 0.42 * heat } else { 0.05 + 0.32 * heat };
    v.p.fill(cell.inset(4.0, 4.0), 6.0, base.alpha(a));
}

/// The first moment, before anything has been read: the shape of the list, quietly.
fn waiting(v: &mut V, body: Rect, cols: &[(Column, f32, f32)]) {
    let c = v.c;
    let ink = c.track.alpha(c.track.a * 0.7);
    let names = [0.0, 150.0, 96.0, 128.0, 72.0, 112.0, 140.0, 88.0, 120.0, 104.0];
    let mut y = body.y;
    for (i, nw) in names.into_iter().enumerate() {
        let lh = if i == 0 { GROUP } else { ROW };
        if y + lh > body.bottom() {
            break;
        }
        if i == 0 {
            v.plate(rect(body.x, y + 6.0, cols.iter().map(|c| c.2).sum(), 32.0), 10.0, c.card);
            v.p.fill(rect(body.x + ICON, y + 6.0 + 11.0, 84.0, 10.0), 5.0, ink);
        } else {
            v.p.fill(rect(body.x + ICON, y + 8.0, 16.0, 16.0), 4.0, ink);
            v.p.fill(rect(body.x + ICON + 26.0, y + 11.0, nw, 10.0), 5.0, ink);
            for &(col, x, cw) in &cols[1..] {
                if !matches!(col, Column::Status) {
                    v.p.fill(rect(body.x + x + cw - CELL - 36.0, y + 11.0, 36.0, 10.0), 5.0, ink);
                }
            }
        }
        y += lh;
    }
}

fn nothing(v: &mut V, body: Rect) {
    let c = v.c;
    let a = body.center(body.w - 40.0, 78.0);
    v.p.icon(g::SEARCH, rect(a.x, a.y, a.w, 26.0), 22.0, c.faint);
    let title = tr("Nothing matches “{}”").replace("{}", &v.m.order.search);
    v.center(&title, rect(a.x, a.y + 34.0, a.w, 20.0), 13.0, 600, c.dim);
    v.center(tr("The search looks at names, PIDs and paths"), rect(a.x, a.y + 56.0, a.w, 18.0), 12.0, 400, c.faint);
}
