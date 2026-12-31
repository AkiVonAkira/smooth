//! The performance page: every meter with a small graph, and the chosen one large with its numbers.
use super::*;
use crate::ui::bytes;
use crate::views::bar::{load_color, part, percent};
use std::collections::VecDeque;

const LIST: f32 = 232.0;
const ITEM: f32 = 60.0;

/// The meters there are, in the order of the list.
pub(super) fn all(m: &Model) -> Vec<Meter> {
    let mut out = vec![Meter::Cpu, Meter::Memory];
    out.extend(m.stats.disks.iter().map(|d| Meter::Disk(d.letter)));
    out.push(Meter::Network);
    out.extend((0..m.stats.gpus.len()).map(Meter::Gpu));
    out
}

pub(super) fn name(m: &Model, k: Meter) -> String {
    match k {
        Meter::Cpu => tr("Processor").into(),
        Meter::Memory => tr("Memory").into(),
        Meter::Disk(l) => m.stats.disks.iter().find(|d| d.letter == l).map_or_else(|| format!("{l}:"), |d| d.name()),
        Meter::Network => tr("Network").into(),
        Meter::Gpu(i) => m.stats.gpus.get(i).map_or_else(|| tr("Graphics card").into(), |g| g.name.clone()),
    }
}

fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

/// What a meter says in one line, and how full it is.
fn now(m: &Model, k: Meter) -> (String, f32) {
    let s = &m.stats;
    match k {
        Meter::Cpu => {
            let clock = if m.processor.clock > 0.0 { format!("  {} {}", one(m.processor.clock as f64), tr("GHz")) } else { String::new() };
            (format!("{}{clock}", percent(s.cpu)), s.cpu)
        }
        Meter::Memory => {
            let v = part(s.mem_used, s.mem_total);
            (format!("{} / {}  ({})", bytes(s.mem_used), bytes(s.mem_total), percent(v)), v)
        }
        Meter::Disk(l) => {
            let busy = s.disks.iter().find(|d| d.letter == l).map_or(0.0, |d| d.busy);
            (percent(busy), busy)
        }
        Meter::Network => (format!("↓ {}  ↑ {}", speed(s.down), speed(s.up)), 0.0),
        Meter::Gpu(i) => {
            let g = s.gpus.get(i);
            let load = g.map_or(0.0, |g| g.load);
            let heat = g.and_then(|g| g.celsius).map(|t| format!("  {t:.0} °C")).unwrap_or_default();
            (format!("{}{heat}", percent(load)), load)
        }
    }
}

/// The last minute of a meter, 0–1, and for the network both ways at the same scale.
fn history(m: &Model, k: Meter) -> Vec<Vec<f32>> {
    let h = &m.history;
    let shares = |q: Option<&VecDeque<f32>>| q.map(|q| q.iter().copied().collect()).unwrap_or_default();
    match k {
        Meter::Cpu => vec![shares(Some(&h.cpu))],
        Meter::Memory => vec![shares(Some(&h.memory))],
        Meter::Disk(l) => vec![shares(h.disks.get(&l))],
        Meter::Gpu(i) => vec![shares(h.gpus.get(i))],
        Meter::Network => {
            let top = network_top(m);
            vec![h.down.iter().map(|v| v / top).collect(), h.up.iter().map(|v| v / top).collect()]
        }
    }
}
fn network_top(m: &Model) -> f32 {
    m.history.down.iter().chain(&m.history.up).copied().fold(128.0 * 1024.0, f32::max)
}

pub(super) fn draw(v: &mut V, area: Rect) {
    let (m, c) = (v.m, v.c);
    let meters = all(m);
    let mut a = area;
    let narrow = a.w < 560.0;
    let list = a.cut_left(if narrow { 188.0 } else { LIST });
    a.cut_left(16.0);
    let step = (list.h / meters.len() as f32).min(ITEM + 4.0);
    let chosen = if meters.contains(&m.meter) { m.meter } else { Meter::Cpu };
    for (i, &k) in meters.iter().enumerate() {
        let r = rect(list.x, list.y + i as f32 * step, list.w, step - 4.0);
        let (on, act) = (k == chosen, Act::Meter(k));
        if on {
            v.plate(r, 12.0, c.track);
            if c.edge.is_none() {
                v.p.fill(rect(r.x, r.cy() - 10.0, 3.0, 20.0), 1.5, c.accent);
            }
        } else {
            v.glow(r, 12.0, &act);
        }
        let (says, _) = now(m, k);
        let name = name(m, k);
        let mut q = r.inset(14.0, 0.0);
        let graph = step >= 52.0 && !narrow;
        if graph {
            let g = q.cut_right(56.0).center(56.0, 26.0);
            for (j, line) in history(m, k).iter().enumerate() {
                v.p.chart(g, line, 1.5, if j == 0 { c.accent } else { c.accent.mix(c.text, 0.5) }, j == 0);
            }
            q.cut_right(10.0);
        }
        let two = q.h >= 40.0;
        if two {
            v.text(&name, rect(q.x, q.cy() - 19.0, q.w, 20.0), 13.0, 600, c.text);
            v.text(&says, rect(q.x, q.cy() + 1.0, q.w, 18.0), 12.0, 400, c.dim);
        } else {
            v.text(&name, q, 13.0, 600, c.text);
        }
        v.focus(r, 12.0, &act);
        v.hit(r, act, format!("{name}, {says}"), Role::Radio(on));
    }
    large(v, a, chosen);
}

fn large(v: &mut V, mut a: Rect, k: Meter) {
    let (m, c) = (v.m, v.c);
    let s = &m.stats;
    let mut head = a.cut_top(32.0);
    let title = name(m, k);
    let sub = match k {
        Meter::Cpu => m.processor.name.clone(),
        Meter::Network => s.adapter.clone(),
        Meter::Memory => String::new(),
        Meter::Disk(l) => format!("{l}:"),
        Meter::Gpu(_) => String::new(),
    };
    let sw = v.wide(&sub, 12.5, 400).min(head.w * 0.5);
    v.right(&sub, head.cut_right(sw), 12.5, 400, c.dim);
    head.cut_right(12.0);
    v.text(&title, head, 17.0, 600, c.text);
    a.cut_top(8.0);
    let numbers = numbers(m, k);
    let cols = ((a.w / 140.0).floor() as usize).clamp(2, 4);
    let rows = numbers.len().div_ceil(cols);
    let stats_h = rows as f32 * 56.0;
    let chart = a.cut_top((a.h - stats_h - 12.0).max(120.0));
    a.cut_top(12.0);
    v.plate(chart, 14.0, c.card);
    let inner = chart.inset(14.0, 12.0);
    let mut g = inner;
    let top_line = g.cut_top(16.0);
    let bottom_line = g.cut_bottom(16.0);
    g.cut_top(4.0);
    g.cut_bottom(4.0);
    for i in 1..4 {
        v.p.fill(rect(g.x, g.y + g.h * i as f32 / 4.0, g.w, 1.0), 0.0, c.line);
    }
    let (most, legend) = match k {
        Meter::Network => (speed(network_top(m) as f64), true),
        _ => (percent(1.0), false),
    };
    v.text(&most, top_line, 11.0, 400, c.faint);
    v.text(tr("60 seconds"), bottom_line, 11.0, 400, c.faint);
    if legend {
        let mut l = top_line;
        for (i, word) in [tr("Receive"), tr("Send")].iter().enumerate().rev() {
            let col = if i == 0 { c.accent } else { c.accent.mix(c.text, 0.5) };
            let ww = v.wide(word, 11.0, 400);
            v.text(word, l.cut_right(ww), 11.0, 400, c.dim);
            l.cut_right(6.0);
            let sign = l.cut_right(12.0);
            v.p.fill(rect(sign.x, sign.cy() - 1.0, 12.0, 2.0), 1.0, col);
            l.cut_right(14.0);
        }
    }
    let (_, value) = now(m, k);
    for (j, line) in history(m, k).iter().enumerate() {
        let col = if j == 0 {
            if legend {
                c.accent
            } else {
                load_color(&c, value)
            }
        } else {
            c.accent.mix(c.text, 0.5)
        };
        v.p.chart(g, line, 2.0, col, j == 0);
    }
    let cw = a.w / cols as f32;
    for (i, (label, says)) in numbers.iter().enumerate() {
        let cell = rect(a.x + (i % cols) as f32 * cw, a.y + (i / cols) as f32 * 56.0, cw - 12.0, 52.0);
        v.text(label, rect(cell.x, cell.y + 4.0, cell.w, 18.0), 12.0, 400, c.dim);
        v.text(says, rect(cell.x, cell.y + 22.0, cell.w, 26.0), 18.0, 600, c.text);
    }
}

/// The numbers under the large graph.
fn numbers(m: &Model, k: Meter) -> Vec<(&'static str, String)> {
    let s = &m.stats;
    let some = |v: Option<u32>, unit: &str| v.map(|v| format!("{v} {unit}"));
    match k {
        Meter::Cpu => {
            let procs: usize = m.apps.iter().map(|a| a.procs.len()).sum();
            let threads: u32 = m.apps.iter().flat_map(|a| &a.procs).map(|p| p.threads).sum();
            let (d, rest) = (s.uptime / 86400, s.uptime % 86400);
            let up = format!("{d}:{:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60);
            let mut out = vec![(tr("Use"), percent(s.cpu))];
            if m.processor.clock > 0.0 {
                out.push((tr("Speed"), format!("{} {}", one(m.processor.clock as f64), tr("GHz"))));
            }
            if m.processor.logical > 0 {
                out.push((tr("Logical processors"), m.processor.logical.to_string()));
            }
            out.extend([(tr("Processes"), procs.to_string()), (tr("Threads"), threads.to_string()), (tr("Up time"), up)]);
            out
        }
        Meter::Memory => {
            vec![(tr("In use"), bytes(s.mem_used)), (tr("Available"), bytes(s.mem_total.saturating_sub(s.mem_used))), (tr("File cache"), bytes(s.cache)), (tr("Installed"), bytes(s.mem_total))]
        }
        Meter::Disk(l) => match s.disks.iter().find(|d| d.letter == l) {
            Some(d) => vec![(tr("Active time"), percent(d.busy)), (tr("Free"), bytes(d.free)), (tr("Used"), bytes(d.total.saturating_sub(d.free))), (tr("Size"), bytes(d.total))],
            None => vec![],
        },
        Meter::Network => vec![(tr("Receive"), speed(s.down)), (tr("Send"), speed(s.up))],
        Meter::Gpu(i) => {
            let Some(g) = s.gpus.get(i) else { return vec![] };
            let x = &g.sensors;
            let mut out = vec![(tr("Use"), percent(g.load)), (tr("Memory"), format!("{} / {}", bytes(g.used), bytes(g.total)))];
            let heat = g.celsius.map(|t| t.round() as u32).or(x.hottest);
            let pairs = [
                (tr("Temperature"), some(heat, "°C")),
                (tr("Memory temperature"), some(x.memory_heat, "°C")),
                (tr("Clock"), some(x.clock, tr("MHz"))),
                (tr("Memory clock"), some(x.memory_clock, tr("MHz"))),
                (tr("Power"), x.power.map(|p| x.power_limit.map_or(format!("{p} W"), |l| format!("{p} / {l} W")))),
                (tr("Fan"), x.fan.map(|f| x.fan_part.map_or(format!("{f} {}", tr("rpm")), |p| format!("{f} {}  ({})", tr("rpm"), smooth_core::i18n::percent(p))))),
                (tr("Voltage"), x.millivolts.map(|mv| format!("{:.2} V", mv as f64 / 1000.0))),
            ];
            out.extend(pairs.into_iter().filter_map(|(l, v)| Some((l, v?))));
            out
        }
    }
}
