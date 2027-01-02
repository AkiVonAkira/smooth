use super::*;
use crate::stats::{may_end, top};

const MB: u64 = 1 << 20;
fn sample(pid: u32, parent: u32, exe: &str, memory: u64) -> Sample {
    Sample { id: Instance { pid, started: pid as u64 }, parent, exe: exe.into(), cpu: memory as f32 / 10_000.0, memory: memory * MB }
}
const ZEN: &str = r"C:\Programs\Zen\zen.exe";
const APP: &str = r"C:\Programs\T3\T3 Code (Nightly).exe";
const SERVER: &str = r"C:\Programs\T3\bin\t3.exe";
const SHARE: &str = r"C:\Programs\ShareX\ShareX.exe";
/// The processes of a real computer, as far as they matter. The ones with a window are 20, 40, 60 and 81.
fn tree() -> Vec<Sample> {
    vec![
        sample(4, 0, "System", 2),
        sample(5, 4, "Memory Compression", 598),
        sample(6, 4, "Secure System", 111),
        sample(7, 4, "Registry", 40),
        sample(10, 1, r"C:\Windows\System32\svchost.exe", 90),
        // The server of T3 Code runs without the window, started by a console that nobody sees.
        sample(30, 10, r"C:\Windows\System32\conhost.exe", 0),
        sample(31, 30, SERVER, 400),
        sample(32, 31, SERVER, 46),
        sample(33, 31, r"C:\Programs\T3\bin\cloudflared.exe", 15),
        sample(34, 31, r"C:\Programs\T3\bin\t3-resource-monitor.exe", 1),
        sample(35, 31, r"C:\Windows\System32\cmd.exe", 1),
        sample(36, 35, r"C:\Tools\node.exe", 60),
        sample(37, 36, r"C:\Tools\claude.exe", 300),
        sample(38, 37, r"C:\Tools\node.exe", 80),
        sample(39, 31, r"C:\Tools\codex.exe", 20),
        sample(20, 10, ZEN, 700),
        sample(21, 20, ZEN, 500),
        sample(40, 10, APP, 400),
        sample(41, 40, APP, 247),
        sample(50, 10, r"C:\Windows\System32\conhost.exe", 0),
        sample(51, 50, r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", 19),
        sample(52, 51, SHARE, 111),
        sample(60, 10, r"C:\Programs\ChatGPT\ChatGPT.exe", 313),
        sample(61, 60, r"C:\Windows\System32\cmd.exe", 1),
        sample(62, 61, r"C:\Tools\codex.exe", 20),
        sample(70, 10, "MsMpEng.exe", 413),
        sample(80, 10, r"C:\Programs\Terminal\WindowsTerminal.exe", 90),
        sample(81, 80, r"C:\Programs\Editor\editor.exe", 30),
    ]
}
fn windows() -> HashSet<u32> {
    [20, 40, 60, 81].into()
}
fn rows(all: &[Sample], windows: &HashSet<u32>) -> Vec<Process> {
    top(all, windows, usize::MAX, By::Memory, |_| 0.0)
}
fn row<'a>(all: &'a [Process], exe: &str) -> &'a Process {
    all.iter().find(|p| file(&p.exe) == file(exe)).unwrap_or_else(|| panic!("no row for {exe}"))
}
fn pids(all: &[Instance]) -> Vec<u32> {
    let mut v: Vec<_> = all.iter().map(|i| i.pid).collect();
    v.sort_unstable();
    v
}

#[test]
fn what_a_hidden_console_runs_goes_by_its_own_name() {
    let all = rows(&tree(), &windows());
    assert_eq!((row(&all, SHARE).memory, row(&all, SHARE).count()), (111 * MB, 1));
    assert_eq!(row(&all, "powershell.exe").memory, 19 * MB, "the console itself stays what it is");
    assert_eq!(pids(&row(&all, "conhost.exe").all), [30, 50]);
    // Between an app and its helper it still counts to the app.
    assert_eq!(pids(&row(&all, "ChatGPT.exe").all), [60, 61, 62]);
    // One with a window is an app like any other.
    let console = [sample(1, 0, "cmd.exe", 1), sample(2, 1, "tool.exe", 2)];
    assert_eq!(rows(&console, &[1].into())[0].exe, "cmd.exe");
    assert_eq!(rows(&console, &HashSet::new())[0].exe, "tool.exe");
}
#[test]
fn what_the_server_runs_in_a_shell_stays_with_it_without_a_window() {
    let all = [sample(10, 1, SERVER, 400), sample(11, 10, r"C:\Windows\pwsh.exe", 80), sample(12, 11, r"C:\Tools\claude.exe", 300)];
    let of = rows(&all, &HashSet::new());
    assert_eq!((of.len(), of[0].exe.as_str(), of[0].memory), (1, SERVER, 780 * MB));
    // Beside it, a shell takes nothing along that is in another folder.
    let all = [sample(11, 1, r"C:\Windows\pwsh.exe", 80), sample(12, 11, r"C:\Tools\claude.exe", 300)];
    assert_eq!(rows(&all, &HashSet::new()).len(), 2);
}
#[test]
fn the_server_counts_to_the_window_of_t3_but_is_never_ended_with_it() {
    let all = rows(&tree(), &windows());
    let t3 = row(&all, APP);
    let below = 400 + 46 + 15 + 1 + 1 + 60 + 300 + 80 + 20;
    assert_eq!((t3.memory, t3.back(), t3.window), ((647 + below) * MB, 647 * MB, true));
    assert_eq!((pids(&t3.all), pids(&t3.server)), (vec![40, 41], (31..40).collect()));
    assert!(all.iter().all(|p| file(&p.exe) != "t3.exe" && file(&p.exe) != "claude.exe"));
    let may = |p: &Process| may_end(p, r"C:\Windows\", r"C:\Smooth\smooth.exe");
    assert!(may(t3));
    // Without the window it has a row of its own, which nobody can end either.
    let alone: Vec<_> = tree().into_iter().filter(|s| s.id.pid / 10 != 4).collect();
    let all = rows(&alone, &windows());
    let server = row(&all, SERVER);
    assert_eq!((server.memory, server.all.len(), server.count(), may(server)), (below * MB, 0, 9, false));
    assert_eq!((known(&server.exe), known(APP), known(r"C:\a\t3-tool.exe")), (Some("T3 Code"), Some("T3 Code"), None));
}
#[test]
fn windows_itself_is_no_program() {
    let all = rows(&tree(), &windows());
    assert!(all.iter().all(|p| !system(&p.exe)));
    assert_eq!(all.iter().map(|p| p.count()).sum::<usize>(), tree().len() - 4, "all others count once");
    assert!(!system(r"C:\Games\System"), "with a path it is somebody else");
    assert!(system(r"C:\Windows\System32\wbem\WmiPrvSE.exe") && system("csrss.exe") && !system(r"C:\Games\services.exe"));
    assert!(!system(r"C:\Windows\System32\svchost.exe"), "they are most of what Windows takes, so they have a row");
}
#[test]
fn a_row_is_open_and_shows_its_parts() {
    let (all, windows) = (tree(), windows());
    let kind = |s: &Sample| if s.id.pid == 21 { Kind::Tabs } else { Kind::Main };
    let open = |exe: &str| parts(&all, &windows, exe, By::Memory, kind, |_| 0.0).into_iter().map(|p| (p.label, p.count, p.memory / MB)).collect::<Vec<_>>();
    assert_eq!(open(ZEN), [(Label::Own(Kind::Main), 1, 700), (Label::Own(Kind::Tabs), 1, 500)]);
    assert_eq!(open(&APP.to_uppercase()).len(), 6, "however its path is written");
    // The server, what watches it, the console between it and an agent. An agent has with it what it runs.
    let server = [(Label::App, 2, 647), (Label::Server, 4, 448), (Label::Agent("Claude"), 2, 380), (Label::Agent("Node"), 1, 60), (Label::Agent("Codex"), 1, 20), (Label::Tunnel, 1, 15)];
    assert_eq!(open(APP), server);
    let chat = open(r"C:\Programs\ChatGPT\ChatGPT.exe");
    assert_eq!(chat[1], (Label::Other(r"C:\Tools\codex.exe".into(), Kind::Main), 1, 20));
    // Every reading counts for the same thing as in the row.
    for p in rows(&all, &windows) {
        let v = parts(&all, &windows, &p.exe, By::Cpu, kind, |_| 0.0);
        assert_eq!((v.iter().map(|x| x.memory).sum::<u64>(), v.iter().map(|x| x.count).sum::<usize>()), (p.memory, p.count()), "{}", p.exe);
        assert!(v.windows(2).all(|x| x[0].cpu >= x[1].cpu));
    }
}
#[test]
fn one_word_of_the_command_line_is_enough() {
    let is = |command: &str, exe: &str| kind(&command.encode_utf16().collect::<Vec<_>>(), exe);
    for (command, kind) in [
        (r#""C:\chrome.exe" --type=renderer --token=secret"#, Kind::Tabs),
        (r#""C:\chrome.exe" --type=gpu-process"#, Kind::Graphics),
        (r#""C:\chrome.exe" --type=utility --utility-sub-type=network"#, Kind::Helpers),
        (r#""C:\chrome.exe" --type=crashpad-handler"#, Kind::Helpers),
        (r#""C:\chrome.exe" --profile-directory=tab"#, Kind::Main),
        ("", Kind::Main),
    ] {
        assert_eq!(is(command, r"C:\chrome.exe"), kind, "{command}");
    }
    assert_eq!(is("a.exe --type=renderer", r"C:\Discord.exe"), Kind::Windows, "it is no browser");
    for (last, kind) in [("tab", Kind::Tabs), ("gpu", Kind::Graphics), ("rdd", Kind::Helpers), ("socket", Kind::Helpers), ("utility\0", Kind::Helpers)] {
        assert_eq!(is(&format!("zen.exe -contentproc -parentPid 7 {{a}} 12 {last}"), ZEN), kind, "{last}");
    }
    assert_eq!(is(r"zen.exe C:\tab", ZEN), Kind::Main);
    assert_eq!(is("zen.exe a tab", ZEN), Kind::Main);
}

#[test]
fn the_four_parts_are_all_there_is() {
    const GB: u64 = 1 << 30;
    assert_eq!(memory(32 * GB, 4 * GB, 13 * GB, 6 * GB), [6 * GB, 9 * GB, 13 * GB, 4 * GB]);
    // The readings are not from the very same moment, so they may not fit together.
    for (free, cache, programs) in [(0, 0, 0), (4, 30, 6), (4, 13, 40), (40, 1, 1), (32, 9, 9), (1, 31, 0)] {
        let all = memory(32 * GB, free * GB, cache * GB, programs * GB);
        assert_eq!(all.iter().sum::<u64>(), 32 * GB, "{all:?}");
    }
    assert_eq!(memory(0, 5, 5, 5), [0; 4]);
}
#[test]
fn programs_windows_and_the_rest_are_a_hundred_percent() {
    assert_eq!(load(0.42, 0.30), [30, 12, 58]);
    assert_eq!(load(0.10, 0.30), [10, 0, 90], "programs never take more than there was");
    for i in 0..=200 {
        let (all, programs) = (i as f32 / 200.0, (i * 7 % 201) as f32 / 200.0);
        let v = load(all, programs);
        assert_eq!(v.iter().sum::<u32>(), 100);
        assert_eq!(v[0] + v[1], (all * 100.0).round() as u32, "the number beside them says the same");
    }
    assert_eq!(load(f32::NAN, 2.0).iter().sum::<u32>(), 100);
}

#[test]
fn rows_keep_their_places_while_somebody_aims_at_them() {
    let p = |exe: &str, cpu: f32| Process { exe: exe.into(), cpu, ..Default::default() };
    let part = |label, cpu| Part { label, count: 1, memory: 0, cpu, gpu: 0.0, gone: false };
    let (main, tabs) = (Label::Own(Kind::Main), Label::Own(Kind::Tabs));
    let old = vec![Process { parts: vec![part(main.clone(), 0.2), part(tabs.clone(), 0.1)], ..p("a.exe", 0.3) }, p("b.exe", 0.2), p("c.exe", 0.1)];
    let new = vec![p("new.exe", 0.9), p("c.exe", 0.5), Process { parts: vec![part(tabs.clone(), 0.3), part(main.clone(), 0.1)], ..p("A.EXE", 0.4) }];
    let now = keep(&old, new, false);
    assert_eq!(now.iter().map(|p| (p.exe.as_str(), p.cpu)).collect::<Vec<_>>(), [("A.EXE", 0.4), ("c.exe", 0.5), ("new.exe", 0.9)]);
    assert_eq!(now[0].parts.iter().map(|x| x.label.clone()).collect::<Vec<_>>(), [main, tabs]);
}
#[test]
fn what_is_below_goes_first_when_there_is_no_room() {
    let (rows, below) = ([38.0, 100.0, 38.0], [38.0, 38.0]);
    assert_eq!(fit(&rows, &below, 34.0, 286.0), (3, 2));
    assert_eq!(fit(&rows, &below, 34.0, 285.0), (3, 0));
    assert_eq!(fit(&rows, &below, 34.0, 176.0), (3, 0));
    assert_eq!(fit(&rows, &below, 34.0, 175.0), (2, 0));
    assert_eq!(fit(&rows, &below, 34.0, 10.0), (0, 0));
}

fn look(p: &Process) -> Look<'_> {
    Look { p, may: true, front: false, plays: false, unused: Some(7200), average: Some(0.1) }
}
#[test]
fn who_counts_as_not_used() {
    let p = |exe: &str, mb: u64| Process { exe: exe.into(), memory: mb * MB, window: true, ..Default::default() };
    let a = p(r"C:\a.exe", 300);
    let names = |v: Vec<Aside>| v.iter().map(|a| file(a.exe()).to_string()).collect::<Vec<_>>();
    let one = |l: Look| idle([l].into_iter()).len() == 1;
    assert!(one(look(&a)));
    assert_eq!(idle([look(&a)].into_iter()), [Aside::Idle(a.exe.clone(), 7200)]);
    assert!(!one(Look { may: false, ..look(&a) }) && !one(Look { front: true, ..look(&a) }) && !one(Look { plays: true, ..look(&a) }));
    assert!(one(Look { unused: Some(3600), ..look(&a) }) && !one(Look { unused: Some(3599), ..look(&a) }) && !one(Look { unused: None, ..look(&a) }));
    for no in [
        Process { elevated: true, ..a.clone() },
        Process { gone: true, ..a.clone() },
        Process { window: false, ..a.clone() },
        Process { cpu: 0.011, ..a.clone() },
        // What stays does not count.
        Process { kept: 251 * MB, ..a.clone() },
        p(r"C:\WindowsTerminal.exe", 300),
        p(r"C:\pwsh.exe", 300),
        p(r"C:\b.exe", 49),
    ] {
        assert!(!one(look(&no)), "{no:?}");
    }
    let all = [p("b.exe", 60), p("c.exe", 90), p("d.exe", 70), p("e.exe", 80)];
    assert_eq!(names(idle(all.iter().map(look))), ["c.exe", "e.exe", "d.exe"]);
}
#[test]
fn who_works_in_the_background() {
    let p = |exe: &str| Process { exe: exe.into(), ..Default::default() };
    let (a, term) = (p("a.exe"), p("WindowsTerminal.exe"));
    let one = |l: Look| busy([l].into_iter()).len() == 1;
    assert!(one(look(&a)) && one(look(&term)), "a terminal works, too, and nobody needs a window for it");
    assert!(one(Look { average: Some(0.03), ..look(&a) }) && !one(Look { average: Some(0.029), ..look(&a) }) && !one(Look { average: None, ..look(&a) }));
    assert!(!one(Look { may: false, ..look(&a) }) && !one(Look { front: true, ..look(&a) }) && !one(Look { plays: true, ..look(&a) }));
    assert!(!one(look(&Process { elevated: true, ..a.clone() })));
    let all: Vec<_> = (0..5).map(|i| p(&format!("{i}.exe"))).collect();
    let most = busy(all.iter().enumerate().map(|(i, p)| Look { average: Some(i as f32 / 10.0), ..look(p) }));
    assert_eq!(most, [Aside::Busy("4.exe".into(), 0.4), Aside::Busy("3.exe".into(), 0.3), Aside::Busy("2.exe".into(), 0.2)]);
}
#[test]
fn a_window_was_used_until_another_came_to_the_front() {
    let mut u = Used::default();
    u.front(1, 0);
    u.windows([1, 2].into_iter(), 10);
    assert_eq!((u.unused(&[1], 5000), u.unused(&[2], 5000), u.unused(&[1, 2], 5000)), (None, Some(4990), None));
    u.front(2, 6000);
    assert_eq!((u.unused(&[1], 6100), u.unused(&[2], 6100)), (Some(100), None), "it was in front until then");
    // One that is there for the first time was not left alone since the beginning.
    u.windows([1, 2, 3].into_iter(), 7000);
    assert_eq!((u.unused(&[3], 7000), u.unused(&[1, 3], 7001), u.unused(&[1], 7000)), (Some(0), Some(1), Some(1000)));
    u.windows([2].into_iter(), 7000);
    assert_eq!((u.unused(&[1], 8000), u.unused(&[], 8000)), (None, None), "a closed one is forgotten");
}
#[test]
fn the_average_is_over_the_time_somebody_looks() {
    let mut w = Work::default();
    w.look([("a.exe", 1.0)].into_iter(), 100.0);
    w.look([("a.exe", 0.1)].into_iter(), 104.0);
    assert_eq!(w.average("a.exe"), None, "too early to say");
    w.look([("A.exe", 0.4), ("b.exe", 0.2)].into_iter(), 106.0);
    let near = |v: Option<f32>, to: f32| assert!((v.unwrap() - to).abs() < 1e-6, "{v:?}");
    near(w.average("a.exe"), (0.1 * 4.0 + 0.4 * 2.0) / 6.0);
    near(w.average("b.exe"), 0.4 / 6.0);
    near(w.average("c.exe"), 0.0);
}

#[test]
fn letting_go_early_does_nothing() {
    let (now, ms) = (Instant::now(), Duration::from_millis);
    let mut h = Hold::default();
    assert_eq!(h.done(now + ms(5000)), None);
    h.begin("a", now);
    assert_eq!(h.done(now + ms(799)), None);
    assert!(h.stop());
    assert_eq!((h.done(now + ms(5000)), h.stop()), (None, false));
    h.begin("a", now);
    h.begin("b", now + ms(500));
    assert_eq!(h.done(now + ms(900)), None, "each has to be held as long");
    assert_eq!(h.done(now + ms(1300)), Some("b"));
    assert_eq!(h.done(now + ms(5000)), None, "and counts once");
}
#[test]
fn slow_and_back_to_what_each_was() {
    let [a, b, c, d] = [1, 2, 3, 4].map(|pid| Instance { pid, started: 9 });
    let was = |priority, eco| Was { priority, eco };
    let priority = std::cell::RefCell::new(HashMap::from([(a, was(32, Some((1, 0)))), (b, was(0x4000, None)), (c, was(Slowed::IDLE, Some((0, 0))))]));
    let slow = |i: Instance| priority.borrow_mut().insert(i, was(Slowed::IDLE, Some((1, 1))));
    let row = |all: &[Instance]| Process { all: all.into(), ..Default::default() };
    let mut s = Slowed::default();
    assert!(!s.on(&row(&[a])));
    assert!(s.slow(&[a, b], slow));
    assert!(s.on(&row(&[c, b])) && !s.on(&row(&[c])));
    assert!(s.slow(&[a, b, c], slow));
    assert_eq!(priority.borrow().values().collect::<HashSet<_>>().len(), 1);
    let all = s.all();
    s.back(&all, |i, was| _ = priority.borrow_mut().insert(i, was));
    assert_eq!(
        *priority.borrow(),
        HashMap::from([(a, was(32, Some((1, 0)))), (b, was(0x4000, None)), (c, was(32, Some((0, 0))))]),
        "neither slow from the beginning nor lost, and its own efficiency setting"
    );
    assert!(!s.on(&row(&[a, b, c])));
    assert!(!s.slow(&[d], |_| None) && !s.on(&row(&[d])), "one that Windows protects");
}
#[test]
fn some_go_by_the_name_people_know() {
    let names = ["MsMpEng.exe", r"C:\Apps\T3 Code (Nightly).exe", r"C:\Apps\t3.exe", "dwm.exe", r"C:\Apps\zen.exe"].map(known);
    assert_eq!(names, [Some("Microsoft Defender"), Some("T3 Code"), Some("T3 Code"), Some("Desktop Window Manager"), None]);
    let windows = ["svchost.exe", "SearchHost.exe", "StartMenuExperienceHost.exe"].map(|e| known(&format!(r"C:\Windows\{e}")));
    assert_eq!(windows, [Some("Windows services"), Some("Windows Search"), Some("Start menu")]);
}
#[test]
fn nothing_moves_under_a_pointer_even_when_a_program_ends() {
    let part = |k, cpu| Part { label: Label::Own(k), count: 1, memory: 0, cpu, gpu: 0.0, gone: false };
    let p = |exe: &str, cpu: f32, parts: Vec<Part>| Process { exe: exe.into(), cpu, parts, ..Default::default() };
    let old = vec![p("a.exe", 0.4, vec![]), p("b.exe", 0.3, vec![part(Kind::Tabs, 0.2), part(Kind::Main, 0.1), part(Kind::Helpers, 0.0)]), p("c.exe", 0.2, vec![])];
    let new = || vec![p("new.exe", 0.9, vec![]), p("c.exe", 0.8, vec![part(Kind::Main, 0.8)]), p("B.exe", 0.1, vec![part(Kind::Graphics, 0.1), part(Kind::Main, 0.1)])];
    let rows = |all: &[Process]| all.iter().map(|p| (p.exe.clone(), p.cpu, p.gone)).collect::<Vec<_>>();
    let mut now = keep(&old, new(), true);
    let there = [("a.exe".into(), 0.4, true), ("B.exe".into(), 0.1, false), ("c.exe".into(), 0.8, false), ("new.exe".into(), 0.9, false)];
    assert_eq!(rows(&now), there);
    let of = |p: &Process| p.parts.iter().map(|x| (x.label.clone(), x.gone)).collect::<Vec<_>>();
    assert_eq!(of(&now[1]), [(Label::Own(Kind::Tabs), true), (Label::Own(Kind::Main), false), (Label::Own(Kind::Helpers), true)], "as many lines as before");
    assert_eq!(of(&now[2]).len(), 1, "one that was just opened shows them");
    now = keep(&now, new(), true);
    assert_eq!(rows(&now), there);
    let_go(&mut now);
    assert_eq!((rows(&now), of(&now[0])), (there[1..].to_vec(), vec![(Label::Own(Kind::Main), false)]));
    assert_eq!(rows(&keep(&old, new(), false)), there[1..].to_vec(), "with a row open and nobody there they go at once");

    let idle = |e: &str, secs| Aside::Idle(e.into(), secs);
    let below = [idle("a.exe", 1), idle("b.exe", 2)];
    let next = || vec![idle("c.exe", 3), idle("b.exe", 4)];
    assert_eq!(keep_aside(&below, next(), true), [idle("a.exe", 1), idle("b.exe", 4)]);
    assert_eq!(keep_aside(&[], next(), true), [], "none comes, for that would push the list up");
    assert_eq!(keep_aside(&below, next(), false), [idle("b.exe", 4), idle("c.exe", 3)]);
}
#[test]
fn a_number_that_belongs_to_another_program_by_now_closes_nothing() {
    let [a, b, c] = [1, 2, 3].map(|pid| Instance { pid, started: 10 });
    let windows = [(100, 1), (200, 2), (300, 3), (400, 9), (500, 1), (600, 3)];
    let started = |pid| (pid != 3).then_some(if pid == 2 { 11 } else { 10 }).or(Some(10));
    let owner = |w| match w {
        500 => 7,
        600 => 0,
        w => (w / 100) as u32,
    };
    assert_eq!(still_theirs(&[a, b, c], windows.into_iter(), owner, started), [(100, a), (300, c), (600, c)]);
    assert_eq!(still_theirs(&[a], windows.into_iter(), owner, |_| None), [], "it has ended");
}
#[test]
fn a_program_starts_again_with_its_own_words() {
    const EXE: &str = r"C:\Some Apps\Zen.exe";
    let of = |line: &str| arguments(&line.encode_utf16().collect::<Vec<_>>(), EXE).map(|w| String::from_utf16(&w).unwrap());
    let is = |line: &str, words: &str| assert_eq!(of(line).as_deref(), Some(words), "{line}");
    is(r#""C:\Some Apps\Zen.exe" --profile-directory="Profile 1"  -P "a b" "C:\x y\\" z"#, r#" --profile-directory="Profile 1" -P "a b" "C:\x y\\" z"#);
    is(r"c:\some apps\zen.EXE --portable", " --portable");
    is("zen --x", " --x");
    is(r"D:\zen.exe", "");
    assert_eq!((of(r"C:\Some Apps\Other.exe --x"), of(r#""never closed"#)), (None, None), "half a path is no word");
    is(r#"zen.exe -silent --a --start-minimized -os-autostart --hidden /minimized "--background" --autostart -Tray b"#, " --a b");
    is(r#""C:\Some Apps\Zen.exe" --no-startup-window --win-session-start --user-data-dir="C:\my one""#, r#" --user-data-dir="C:\my one""#);
    is("zen.exe --tray=1 --hidden-tabs hidden tray ---tray", " --tray=1 --hidden-tabs hidden tray ---tray");
    is(r#"zen.exe say \"hello --tray\" "--x --tray""#, r#" say \"hello --tray\" "--x --tray""#);
    is(r#"zen.exe --say "in the --tray of it""#, r#" --say "in the --tray of it""#);
}
#[test]
fn a_helper_is_started_by_its_own_program() {
    let up = r"C:\Apps\Steam\steam.exe";
    assert!(helper(r"C:\apps\steam\bin\webhelper.exe", up) && helper(up, up) && helper(r"C:\Apps\Chat\Chat.exe", r"C:\Apps\Chat\app-1\Update.exe"));
    assert!(!helper(r"C:\Apps\Zen\zen.exe", up) && !helper(r"C:\Apps\Steam2\a.exe", up), "a link in another program");
    assert!(!helper(r"C:\Windows\notepad.exe", r"C:\Windows\explorer.exe") && !helper(r"C:\Windows\System32\a.exe", r"C:\Windows\System32\cmd.exe") && !helper(up, "steam.exe"));
}
