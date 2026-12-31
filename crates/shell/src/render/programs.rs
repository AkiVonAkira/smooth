//! Programs for the pictures of the panels that list them.
use crate::state::*;
use smooth_core::config::Island;
use smooth_core::programs::{Aside, Kind, Label, Part};
use smooth_platform::stats::{By, Instance, Process};

const MB: u64 = 1 << 20;
/// A tenth of a GB.
const TENTH: u64 = (1 << 30) / 10;

fn all(from: u32, n: u32) -> Vec<Instance> {
    (from..from + n).map(|pid| Instance { pid, started: 1 }).collect()
}
fn part(label: Label, count: usize, mb: u64, cpu: f32) -> Part {
    Part { label, count, memory: mb * MB, cpu, gpu: 0.0, gone: false }
}
pub fn demo(st: &mut State) {
    let one = |from: u32, exe: &str, n, mb: u64, cpu: f32| Process { exe: exe.into(), cpu, gpu: cpu * 2.0, memory: mb * MB, all: all(from, n), window: true, ..Default::default() };
    let own = |k, n, mb, cpu| part(Label::Own(k), n, mb, cpu);
    let mut zen = one(1000, r"C:\Program Files\Zen Browser\zen.exe", 14, 1331, 0.092);
    zen.parts = vec![own(Kind::Tabs, 9, 742, 0.061), own(Kind::Main, 1, 388, 0.019), own(Kind::Graphics, 1, 121, 0.011), own(Kind::Helpers, 3, 80, 0.001)];
    let mut t3 = one(2000, r"C:\Program Files\T3 Code\T3 Code.exe", 5, 1126, 0.054);
    (t3.server, t3.kept) = (all(2100, 4), 479 * MB);
    t3.parts = vec![
        part(Label::App, 5, 647, 0.012),
        part(Label::Server, 1, 284, 0.009),
        part(Label::Agent("Claude"), 1, 103, 0.021),
        part(Label::Agent("Codex"), 1, 77, 0.012),
        part(Label::Tunnel, 1, 15, 0.0),
    ];
    let mut defender = one(3000, "MsMpEng.exe", 1, 413, 0.034);
    defender.window = false;
    st.top = vec![
        zen,
        t3,
        defender,
        one(4000, r"C:\Program Files\Everything\Everything.exe", 1, 374, 0.002),
        one(5000, r"C:\Program Files\ChatGPT\ChatGPT.exe", 16, 336, 0.061),
        one(6000, r"C:\Program Files\Proton\VPN\ProtonVPN.exe", 1, 305, 0.003),
        one(7000, r"C:\Program Files\Spotify\Spotify.exe", 6, 199, 0.001),
        one(8000, r"C:\Program Files\Discord\Discord.exe", 6, 150, 0.029),
    ];
    for (path, name) in [("zen.exe", "Zen"), ("ProtonVPN.exe", "Proton VPN")] {
        let exe = st.top.iter().map(|p| p.exe.clone()).find(|e| e.ends_with(path));
        st.names.extend(exe.map(|e| (e, name.into())));
    }
    (st.stats.mem_used, st.stats.mem_total, st.stats.cache) = (281 * TENTH, 319 * TENTH, 135 * TENTH);
    st.stats.programs = (60 * TENTH, 0.29);
}
fn path(st: &State, name: &str) -> String {
    st.top.iter().map(|p| p.exe.clone()).find(|e| e.contains(name)).unwrap_or_default()
}
fn sort(st: &mut State) {
    let order = |a: (u64, f32, f32), b: (u64, f32, f32)| By::Cpu.order(a, b);
    st.top.sort_by(|a, b| order((a.memory, a.cpu, a.gpu), (b.memory, b.cpu, b.gpu)));
    for p in &mut st.top {
        p.parts.sort_by(|a, b| order((a.memory, a.cpu, a.gpu), (b.memory, b.cpu, b.gpu)));
    }
}
/// The panels with something open in them, and the menu of a row.
pub fn staged(st: &mut State, name: &str) -> What {
    let island = if name.starts_with("cpu") { Island::Cpu } else { Island::Memory };
    if island == Island::Cpu {
        (st.programs.by, st.programs.load) = (By::Cpu, Some(st.stats.programs.1));
        sort(st);
    }
    match name {
        "cpu-open" => st.programs.open = Some(path(st, "zen")),
        "cpu-busy" => {
            st.programs.aside = [("ChatGPT", 0.064), ("Discord", 0.031)].map(|(p, a)| Aside::Busy(path(st, p), a)).into();
            st.programs.over = Some((path(st, "ChatGPT"), false));
        }
        "memory-open" => st.programs.open = Some(path(st, "T3 Code")),
        "memory-idle" => {
            const HOUR: i64 = 3600;
            st.programs.aside = [("ChatGPT", 3), ("Spotify", 2), ("Discord", 5)].map(|(p, h)| Aside::Idle(path(st, p), h * HOUR)).into();
            st.programs.over = Some((path(st, "zen"), false));
        }
        "menu-program" | "menu-hold" => {
            st.programs.filled = (name == "menu-hold").then_some(0.75);
            return What::Menu(Menu::Program(st.top[0].clone()));
        }
        _ => {}
    }
    What::Widget(island)
}
