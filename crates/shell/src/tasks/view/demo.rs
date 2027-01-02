//! Made-up programs for `--render tasks…`, never those of this computer.
use super::*;
use smooth_core::stats::Instance;
use smooth_core::taskmgr::{Load, Place, Proc, Status};
use smooth_platform::stats::{Disk, Gpu, Sensors};

const MB: f64 = 1048576.0;
const GB: u64 = 1 << 30;

/// The model behind a picture: `tasks`, `tasks-performance`, `tasks-gpu`, `tasks-startup`, `tasks-menu`, `tasks-ask`, `tasks-search`,
/// `tasks-nothing`, `tasks-wait`, `tasks-admin`, `tasks-locked`, `tasks-guarded`, `tasks-tip` or `tasks-least`.
pub fn demo(name: &str) -> Model {
    let mut m = Model { active: true, ..Default::default() };
    if name == "tasks-wait" {
        return m;
    }
    m.apps = apps();
    m.stats = stats();
    m.processor = Processor { name: "Halcyon Core 9 7950".into(), logical: 32, clock: 4.21 };
    m.history = history();
    m.startup = startup();
    m.icons = icons(&m.apps);
    m.order = Order { by: Column::Memory, up: false, ..Default::default() };
    let key = |k: &str| k.to_string();
    match name {
        "tasks-performance" => m.tab = Tab::Performance,
        "tasks-gpu" => (m.tab, m.meter, m.paused) = (Tab::Performance, Meter::Gpu(0), true),
        "tasks-startup" => (m.tab, m.hover) = (Tab::Startup, Some(Act::Startup(m.startup[1].key()))),
        "tasks-search" => {
            m.order.search = "lumen".into();
            m.caret = Some((5, 2));
            m.order.open.insert(key("lumen"));
        }
        "tasks-admin" => (m.tab, m.admin) = (Tab::Startup, true),
        "tasks-locked" => (m.tab, m.note, m.offer) = (Tab::Startup, Some("Changing this takes an administrator".into()), true),
        "tasks-tip" => (m.hover, m.tip) = (Some(Act::Refresh), true),
        "tasks-guarded" => {
            m.order.by = Column::Cpu;
            m.pick = Some(Pick::App(key("dwm")));
            m.menu = Some(Menu { at: (300.0, 380.0), of: MenuOf::Row(Pick::App(key("dwm"))) });
            m.hover = Some(Act::Elevate);
        }
        "tasks-nothing" => (m.order.search, m.caret) = ("qzx".into(), Some((3, 3))),
        "tasks-ask" => {
            m.pick = Some(Pick::App(key("lumen")));
            let all = m.apps.iter().find(|a| a.key == key("lumen")).map(|a| a.procs.clone()).unwrap_or_default();
            m.ask = Some(Ask::End(Pick::App(key("lumen")), "Lumen Browser".into(), all));
        }
        "tasks-menu" => {
            m.pick = Some(Pick::App(key("kiln")));
            m.menu = Some(Menu { at: (300.0, 232.0), of: MenuOf::Row(Pick::App(key("kiln"))) });
            m.hover = Some(Act::Efficiency(Pick::App(key("kiln"))));
        }
        "tasks-least" => {
            m.pick = Some(Pick::App(key("parley")));
            m.focus = Some(Act::Pick(Pick::App(key("parley"))));
            m.note = Some("Windows does not let System be ended".into());
        }
        _ => {
            m.order.open.insert(key("smooth"));
            m.pick = Some(Pick::App(key("smooth")));
            m.hover = Some(Act::Pick(Pick::App(key("kiln"))));
        }
    }
    m.startup.iter_mut().for_each(|s| s.locked &= !m.admin);
    m.lines = lines(&m.apps, &m.order);
    m
}

/// The lines the window puts together from apps and order, as simply as a picture needs.
fn lines(apps: &[App], o: &Order) -> Vec<Line> {
    let q = o.search.to_lowercase();
    let found = |a: &App| q.is_empty() || a.name.to_lowercase().contains(&q) || a.exe.to_lowercase().contains(&q) || a.procs.iter().any(|p| p.id.pid.to_string() == q);
    let by = |a: &App| -> f64 {
        match o.by {
            Column::Cpu => a.load.cpu as f64,
            Column::Io => a.load.io,
            Column::Gpu => a.load.gpu as f64,
            _ => a.load.memory as f64,
        }
    };
    let mut out = vec![];
    for g in [Group::Apps, Group::Background, Group::Windows] {
        let mut idx: Vec<usize> = (0..apps.len()).filter(|&i| apps[i].group == g && found(&apps[i])).collect();
        if idx.is_empty() {
            continue;
        }
        idx.sort_by(|a, b| by(&apps[*b]).total_cmp(&by(&apps[*a])));
        if o.up {
            idx.reverse();
        }
        out.push(Line::Group(g, idx.len()));
        if o.folded.contains(&g) {
            continue;
        }
        for i in idx {
            out.push(Line::App(i));
            if o.open.contains(&apps[i].key) && apps[i].procs.len() > 1 {
                out.extend((0..apps[i].procs.len()).map(|j| Line::Proc(i, j)));
            }
        }
    }
    out
}

/// A process: number, name, processor, megabytes, megabytes a second, graphics card.
fn p(pid: u32, exe: &str, name: &str, cpu: f32, mb: f64, io: f64, gpu: f32) -> Proc {
    let load = Load { cpu, memory: (mb * MB) as u64, io: io * MB, gpu };
    Proc {
        id: Instance { pid, started: pid as u64 * 7 },
        parent: 0,
        exe: exe.into(),
        name: name.into(),
        load,
        status: Status::Running,
        threads: 8 + pid % 40,
        handles: 200 + pid % 900,
        elevated: false,
        may_end: true,
    }
}
fn app(key: &str, name: &str, exe: &str, group: Group, status: Status, mut procs: Vec<Proc>) -> App {
    for q in &mut procs {
        q.exe = exe.into();
    }
    procs[0].status = status;
    let load = procs.iter().fold(Load::default(), |l, p| Load { cpu: l.cpu + p.load.cpu, memory: l.memory + p.load.memory, io: l.io + p.load.io, gpu: l.gpu.max(p.load.gpu) });
    App { key: key.into(), name: name.into(), exe: exe.into(), group, load, status, procs }
}

fn apps() -> Vec<App> {
    let lumen = "C:\\Program Files\\Lumen\\lumen.exe";
    let mut web: Vec<Proc> = vec![p(8120, "", "Lumen Browser", 0.0, 412.6, 0.0, 0.0)];
    let tabs = [(0.003, 301.2), (0.0, 214.8), (0.0, 162.4), (0.0, 118.0), (0.0, 96.3), (0.0, 71.9), (0.0, 64.2), (0.0, 48.5), (0.0, 37.0)];
    for (i, (cpu, mb)) in tabs.into_iter().enumerate() {
        web.push(p(8200 + i as u32 * 36, "", "Lumen Web Content", cpu, mb, 0.0, 0.0));
    }
    web.push(p(8590, "", "Lumen GPU Process", 0.0, 44.1, 0.0, 0.0));
    web.push(p(8622, "", "Lumen Utility", 0.0, 14.6, 0.0, 0.0));
    web.push(p(8650, "", "Lumen Crash Reporter", 0.0, 8.6, 0.0, 0.0));
    vec![
        app("lumen", "Lumen Browser", lumen, Group::Apps, Status::Efficient, web),
        app("kiln", "Kiln Video Encoder", "D:\\Tools\\Kiln\\kiln.exe", Group::Apps, Status::Running, vec![p(10412, "", "Kiln Video Encoder", 0.642, 2431.7, 38.4, 0.38)]),
        app(
            "parley",
            "Parley",
            "C:\\Program Files\\Parley\\parley.exe",
            Group::Apps,
            Status::Running,
            vec![p(6604, "", "Parley", 0.0, 112.3, 0.0, 0.0), p(6688, "", "Parley Helper", 0.0, 36.8, 0.0, 0.0)],
        ),
        app(
            "smooth",
            "Smooth",
            "C:\\Program Files\\Smooth\\smooth.exe",
            Group::Apps,
            Status::Running,
            vec![p(5120, "", "Smooth", 0.071, 61.0, 0.02, 0.002), p(5188, "", "Smooth task manager", 0.012, 19.6, 0.0, 0.0), p(5230, "", "Smooth updater", 0.001, 7.8, 0.0, 0.0)],
        ),
        app("atlas", "Atlas Maps", "C:\\Program Files\\Atlas\\atlas.exe", Group::Apps, Status::Hung, vec![p(7350, "", "Atlas Maps", 0.0, 386.2, 0.0, 0.0)]),
        app("tempo", "Tempo", "C:\\Program Files\\Tempo\\tempo.exe", Group::Apps, Status::Running, vec![p(4470, "", "Tempo", 0.012, 204.5, 0.1, 0.01)]),
        app(
            "cloudsync",
            "Cloudsync",
            "C:\\Program Files\\Cloudsync\\cloudsync.exe",
            Group::Background,
            Status::Running,
            vec![p(3310, "", "Cloudsync", 0.004, 81.0, 1.4, 0.0), p(3344, "", "Cloudsync Watcher", 0.0, 15.2, 0.0, 0.0)],
        ),
        app("pixel", "Pixel Daemon", "C:\\Program Files\\Pixel\\pixeld.exe", Group::Background, Status::Running, vec![p(2980, "", "Pixel Daemon", 0.002, 22.4, 0.0, 0.031)]),
        app("inkwell", "Inkwell Updater", "C:\\Program Files\\Inkwell\\update.exe", Group::Background, Status::Suspended, vec![p(3720, "", "Inkwell Updater", 0.0, 4.1, 0.0, 0.0)]),
        app("paperboy", "Paperboy Agent", "C:\\Program Files\\Paperboy\\agent.exe", Group::Background, Status::Running, vec![p(3904, "", "Paperboy Agent", 0.0, 11.7, 0.0, 0.0)]),
        app(
            "dwm",
            "Desktop Window Manager",
            "C:\\Windows\\System32\\dwm.exe",
            Group::Windows,
            Status::Running,
            vec![Proc { may_end: false, elevated: true, ..p(1460, "", "Desktop Window Manager", 0.021, 118.9, 0.0, 0.041) }],
        ),
        app("explorer", "Windows Explorer", "C:\\Windows\\explorer.exe", Group::Windows, Status::Running, vec![p(6012, "", "Windows Explorer", 0.003, 176.4, 0.0, 0.0)]),
        app("system", "System", "System", Group::Windows, Status::Running, vec![Proc { may_end: false, ..p(4, "", "System", 0.004, 0.1, 0.3, 0.0) }]),
    ]
}

fn stats() -> Stats {
    let sensors = Sensors {
        hottest: Some(52),
        memory_heat: Some(58),
        clock: Some(1410),
        memory_clock: Some(9501),
        power: Some(61),
        power_limit: Some(220),
        fan: Some(980),
        fan_part: Some(32),
        millivolts: Some(912),
    };
    Stats {
        cpu: 0.2,
        uptime: 3 * 86400 + 4 * 3600 + 12 * 60 + 55,
        mem_used: 15 * GB - 300 * (1 << 20),
        mem_total: 32 * GB,
        cache: 6 * GB,
        disks: vec![
            Disk { letter: 'C', label: "System".into(), free: 412 * GB, total: 953 * GB, busy: 0.04 },
            Disk { letter: 'D', label: "Games".into(), free: 880 * GB, total: 1863 * GB, busy: 0.12 },
        ],
        down: 2.4 * MB,
        up: 0.18 * MB,
        adapter: "Ethernet".into(),
        gpus: vec![
            Gpu { id: 1, name: "Halcyon G8 Graphics".into(), load: 0.38, used: 2 * GB + 200 * (1 << 20), total: 12 * GB, celsius: Some(48.0), sensors },
            Gpu { id: 2, name: "Halcyon Integrated Graphics".into(), load: 0.01, used: 300 * (1 << 20), total: 2 * GB, celsius: None, sensors: Sensors::default() },
        ],
        ..Default::default()
    }
}

/// A minute that looks lived in: waves with a few bursts.
fn wave(base: f32, swing: f32, seed: f32, bursts: &[(usize, f32)]) -> std::collections::VecDeque<f32> {
    (0..60)
        .map(|i| {
            let t = i as f32;
            let mut v = base + swing * ((t * 0.31 + seed).sin() * 0.6 + (t * 1.13 + seed * 2.0).sin() * 0.25 + (t * 2.7 + seed).sin() * 0.15);
            for &(at, high) in bursts {
                v += high * (-((t - at as f32) / 2.2).powi(2)).exp();
            }
            v.clamp(0.0, 1.0)
        })
        .collect()
}
fn history() -> History {
    let speed = |q: std::collections::VecDeque<f32>, top: f64| q.into_iter().map(|v| (v as f64 * top) as f32).collect();
    History {
        cpu: wave(0.17, 0.07, 0.4, &[(18, 0.22), (44, 0.3), (57, 0.05)]),
        memory: wave(0.455, 0.008, 1.0, &[(30, 0.01)]),
        down: speed(wave(0.12, 0.08, 2.0, &[(12, 0.7), (40, 0.5), (55, 0.3)]), 4.0 * MB),
        up: speed(wave(0.03, 0.02, 3.0, &[(41, 0.12)]), 4.0 * MB),
        disks: [('C', wave(0.03, 0.025, 0.7, &[(25, 0.3)])), ('D', wave(0.08, 0.05, 1.7, &[(9, 0.4), (48, 0.6)]))].into(),
        gpus: vec![wave(0.3, 0.1, 0.2, &[(44, 0.3)]), wave(0.01, 0.01, 0.9, &[])],
    }
}

fn startup() -> Vec<Startup> {
    let s = |place, name: &str, exe: &str, args: &str, on, locked| Startup {
        place,
        entry: name.into(),
        name: name.into(),
        command: format!("\"{exe}\" {args}").trim_end().into(),
        exe: exe.into(),
        on,
        locked,
    };
    vec![
        s(Place::UserRun, "Parley", "C:\\Program Files\\Parley\\parley.exe", "--minimized", true, false),
        s(Place::UserRun, "Cloudsync", "C:\\Program Files\\Cloudsync\\cloudsync.exe", "/background", true, false),
        s(Place::UserRun, "Smooth", "C:\\Program Files\\Smooth\\smooth.exe", "", true, false),
        s(Place::UserFolder, "Tempo", "C:\\Program Files\\Tempo\\tempo.exe", "--tray", false, false),
        s(Place::MachineRun, "Paperboy Agent", "C:\\Program Files\\Paperboy\\agent.exe", "-service", true, true),
        s(Place::MachineRun32, "Pixel Daemon", "C:\\Program Files\\Pixel\\pixeld.exe", "", false, true),
    ]
}

/// Little pictures in place of icons: a rounded square in a colour of its own with a white shape on it.
fn icons(apps: &[App]) -> HashMap<String, Rc<Bitmap>> {
    apps.iter().filter(|a| a.group != Group::Windows).enumerate().map(|(i, a)| (a.exe.to_lowercase(), picture(i as f32 * 47.0 + 250.0, i % 4))).collect()
}
fn picture(hue: f32, shape: usize) -> Rc<Bitmap> {
    const N: usize = 64;
    let mut px = vec![0u8; N * N * 4];
    let (top, bottom) = (Color::from_hsl(hue % 360.0, 0.72, 0.62), Color::from_hsl((hue + 28.0) % 360.0, 0.7, 0.44));
    let rounded = |x: f32, y: f32, half: f32, r: f32| {
        let (dx, dy) = ((x.abs() - half + r).max(0.0), (y.abs() - half + r).max(0.0));
        (dx * dx + dy * dy).sqrt() - r + (x.abs() - half + r).max(y.abs() - half + r).min(0.0)
    };
    for yy in 0..N {
        for xx in 0..N {
            let (x, y) = (xx as f32 + 0.5 - 32.0, yy as f32 + 0.5 - 32.0);
            let outer = (0.5 - rounded(x, y, 30.0, 14.0)).clamp(0.0, 1.0);
            let d = (x * x + y * y).sqrt();
            let mark = match shape {
                0 => 0.5 - (d - 13.0),
                1 => 0.5 - ((d - 14.0).abs() - 4.0),
                2 => 0.5 - rounded(x, y * 2.2, 15.0, 6.0) / 2.2,
                _ => 0.5 - rounded(x - 6.0, y + 6.0, 9.0, 4.0).min(rounded(x + 7.0, y - 7.0, 7.0, 3.0)),
            }
            .clamp(0.0, 1.0);
            let base = top.mix(bottom, yy as f32 / N as f32);
            let col = base.mix(Color::WHITE, mark * 0.92);
            let i = (yy * N + xx) * 4;
            px[i] = (col.b * outer * 255.0) as u8;
            px[i + 1] = (col.g * outer * 255.0) as u8;
            px[i + 2] = (col.r * outer * 255.0) as u8;
            px[i + 3] = (outer * 255.0) as u8;
        }
    }
    Bitmap::new(N as u32, N as u32, px)
}
