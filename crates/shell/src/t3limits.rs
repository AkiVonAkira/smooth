//! Asks T3 Code for the limits of all accounts it knows, with its own command `t3 usage limits`, and the hubs behind it for the names of the
//! plans. T3 Code answers from what it has read already; Smooth sees percentages and times, and addresses only to make initials of them.
use crate::ask::Audience;
use crate::jobs::{Found, Link, Msg};
use crate::state::State;
use smooth_core::config::Ai;
use smooth_core::usage::pools::{board, Kept, Plans, Promotion, Report};
use smooth_core::usage::Plan;
use smooth_platform::ask::{talk_while, Next};
use smooth_platform::{agents, util, web};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// It takes three to six seconds.
const PATIENCE: Duration = Duration::from_secs(15);
/// Seconds between two questions, and until the next one when there was no answer.
const AGAIN: i64 = 300;
const RETRY: i64 = 60;
/// The same for the plans, which hardly ever change.
const PLANS: i64 = 600;
/// An answer that old is no longer worth more than what lies on the disk. The panel says how old it is long before.
const OLD: i64 = 7 * 86400;

struct Memory {
    /// When it was last asked.
    at: Option<i64>,
    /// The last good answer.
    report: Option<(i64, Report)>,
    plans_at: Option<i64>,
    plans: Plans,
    /// Why there was no answer the last time.
    trouble: Option<String>,
    /// Whether the answer from before this start was looked for.
    opened: bool,
}
static MEMORY: Mutex<Memory> = Mutex::new(Memory::NEW);
/// Whether the island, the panel or its settings can be seen right now.
static WATCHED: AtomicBool = AtomicBool::new(false);
impl Memory {
    const NEW: Memory = Memory { at: None, report: None, plans_at: None, plans: Plans::NONE, trouble: None, opened: false };
    /// What to write down for the next start.
    fn text(&self) -> Option<String> {
        self.report.as_ref().map(|(at, r)| Kept::new(*at, r, &self.plans).text())
    }
    /// The answer from before this start counts until there is a new one.
    fn open(&mut self, read: impl Fn() -> Option<String>) {
        if !std::mem::replace(&mut self.opened, true) && self.report.is_none() {
            if let Some(k) = read().and_then(|t| Kept::read(&t)) {
                let at = k.at;
                let (report, plans) = k.open();
                (self.report, self.plans) = (Some((at, report)), plans);
            }
        }
    }
}
fn kept() -> PathBuf {
    util::data_dir().join("t3-limits.json")
}
fn keep(m: &Mutex<Memory>) {
    let text = m.lock().unwrap().text();
    if let Some(t) = text {
        let _ = smooth_core::store::write_atomic(&kept(), t.as_bytes());
    }
}
fn within(time: i64, at: Option<i64>, now: i64) -> bool {
    at.is_some_and(|t| (0..time).contains(&(now - t)))
}

/// Puts what T3 Code said last beside what was found, for the panel, the bar and the settings.
pub fn pool(cfg: &Ai, all: &mut Vec<Plan>, found: &mut Found) {
    let mut m = MEMORY.lock().unwrap();
    if cfg.t3 {
        m.open(|| util::read(kept()));
    }
    let now = util::now();
    found.t3_trouble = m.trouble.clone();
    let report = m.report.as_ref().filter(|r| cfg.t3 && within(OLD, Some(r.0), now)).map(|r| &r.1);
    if let Some(r) = report {
        found.t3 = Some(r.accounts.len());
    }
    (*all, found.pools) = board(std::mem::take(all), report, &m.plans, now);
}

/// How many milliseconds until the limits are looked at again. `usual`: if there were an answer. Without one it is asked again as soon as it may be.
pub fn wait(cfg: &Ai, by: Audience, usual: u64) -> u64 {
    wait_in(&MEMORY, cfg, by, usual, util::now())
}
fn wait_in(memory: &Mutex<Memory>, cfg: &Ai, by: Audience, usual: u64, now: i64) -> u64 {
    let m = memory.lock().unwrap();
    let next = m.at.filter(|_| cfg.t3 && by != Audience::Nobody && m.trouble.is_some()).map(|at| at + AGAIN - now);
    // If it may be asked already, that is what happens now, and what comes of it is told.
    next.filter(|s| *s > 0).map_or(usual, |s| usual.min((s as u64 + 1) * 1000))
}

/// Somebody begins or ends to look. When nobody does any more, a question that still runs is ended.
pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Relaxed);
}
fn watched() -> bool {
    WATCHED.load(Ordering::Relaxed)
}

/// What came of a question.
enum Answer {
    Good(Report),
    /// None, or one that makes no sense, and why.
    Bad(String),
    /// Nobody wants to know any more.
    Unwanted,
}
/// How to ask and whether somebody looks, so that a test can say so.
struct World<W: Fn() -> bool, R: Fn() -> Answer, F: Fn(&str) -> Option<String>, T: Fn(), N: Fn() -> i64> {
    watched: W,
    run: R,
    fetch: F,
    /// There are new numbers already, and more to come.
    tell: T,
    now: N,
}

/// Asks again if it is time to and somebody would see the answer. `true` if there is something new to tell.
pub fn ask(link: &Link, cfg: &Ai) -> bool {
    if !cfg.t3 {
        let _ = std::fs::remove_file(kept());
    }
    let run = || find().map_or_else(|| Answer::Bad("t3.exe was not found".into()), |exe| run(&exe, watched));
    let tell = || {
        keep(&MEMORY);
        link.send(Msg::MoreLimits);
    };
    let new = ask_in(&MEMORY, cfg, World { watched, run, fetch: |url: &str| web::get(url).ok(), tell, now: util::now });
    if new {
        keep(&MEMORY);
    }
    new
}
fn ask_in(memory: &Mutex<Memory>, cfg: &Ai, world: World<impl Fn() -> bool, impl Fn() -> Answer, impl Fn(&str) -> Option<String>, impl Fn(), impl Fn() -> i64>) -> bool {
    let now = (world.now)();
    let before = {
        let mut m = memory.lock().unwrap();
        if !cfg.t3 {
            *m = Memory::NEW;
            return false;
        }
        // The other readings may have taken long, so this counts now and not when they began.
        if !(world.watched)() || within(AGAIN, m.at, now) {
            return false;
        }
        // Nobody else asks while this one waits for the answer.
        m.at.replace(now)
    };
    let answer = (world.run)();
    let hubs = {
        let mut m = memory.lock().unwrap();
        // It was switched off meanwhile.
        if m.at.is_none() {
            return false;
        }
        let report = match answer {
            Answer::Good(r) => r,
            // The last good one stays.
            Answer::Bad(why) => {
                m.at = Some(now - AGAIN + RETRY);
                m.trouble = Some(why);
                // The settings show it, and whoever is told sets the clock for the next try, see `wait`.
                return true;
            }
            Answer::Unwanted => {
                m.at = before;
                // Somebody may look again already.
                return (world.watched)();
            }
        };
        let hubs = report.hubs.clone();
        (m.report, m.trouble) = (Some(((world.now)(), report)), None);
        if hubs.is_empty() || !(world.watched)() || within(PLANS, m.plans_at, now) {
            return true;
        }
        m.plans_at = Some(now);
        hubs
    };
    // A hub may take its time; the numbers are there already.
    (world.tell)();
    // A hub may know of the plans and not of the resets, or the other way round.
    let all = |address: fn(&str) -> String, read: fn(&str) -> Option<Plans>| {
        let answers = hubs.iter().filter(|_| (world.watched)()).filter_map(|url| read(&(world.fetch)(&address(url))?));
        answers.reduce(|mut a, b| {
            a.add(b);
            a
        })
    };
    let (plans, resets) = (all(str::to_string, Plans::read), all(Plans::resets_of, Plans::read_resets));
    let none = plans.is_none() && resets.is_none();
    let mut m = memory.lock().unwrap();
    if (plans.is_none() || resets.is_none()) && !(world.watched)() {
        m.plans_at = None;
    }
    m.plans.renew(plans, resets);
    !none
}

fn run(exe: &Path, wanted: impl Fn() -> bool) -> Answer {
    let mut all = String::new();
    let hear = |line: &str| {
        all += line;
        all.push('\n');
        Next::Listen
    };
    if !wanted() {
        return Answer::Unwanted;
    }
    match talk_while(exe, &["usage", "limits"], &util::data_dir(), PATIENCE, None, hear, &wanted) {
        Ok(true) => Report::read(&all).map_or_else(
            || Answer::Bad(if all.trim().is_empty() { "it said nothing" } else { "its answer made no sense" }.into()),
            |mut r| {
                // The command does not say where the hubs are.
                if let Some(settings) = agents::root().and_then(|t3| File::open(t3.join(r"userdata\settings.json")).ok()) {
                    r.add_hubs(settings);
                }
                Answer::Good(r)
            },
        ),
        _ if !wanted() => Answer::Unwanted,
        Ok(false) => Answer::Bad(format!("it took longer than {} seconds", PATIENCE.as_secs())),
        Err(e) => Answer::Bad(format!("it did not start: {e}")),
    }
}

/// The program itself. The command for the terminal is a script that names it, and every new version lies in a folder of its own.
fn find() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let named = home.and_then(|h| util::read(h.join(r".local\bin\t3.cmd"))).and_then(|s| in_script(&s));
    named.filter(|p| p.is_absolute() && p.is_file()).or_else(|| newest(&agents::root()?.join(r"runtime\versions")))
}
/// The first path between quotes that ends in `t3.exe`.
fn in_script(s: &str) -> Option<PathBuf> {
    let quoted = s.lines().flat_map(|l| l.split('"').skip(1).step_by(2));
    quoted.map(PathBuf::from).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("t3.exe")))
}
fn newest(versions: &Path) -> Option<PathBuf> {
    let all = std::fs::read_dir(versions).ok()?.flatten().map(|e| (numbers(&e.file_name().to_string_lossy()), e.path().join("t3.exe")));
    all.filter(|v| v.1.is_file()).max().map(|v| v.1)
}
/// `0.1.19-nightly.20261229.6992` as numbers, for 10 comes after 9.
fn numbers(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// For pictures: what T3 Code answers, with made-up accounts, as if it were now. Without it, the accounts there are. `many`: more offers at once.
/// `own`: the same accounts from a page of one's own, with other names.
pub fn demo(st: &mut State, t3: bool, many: bool, own: bool) {
    const READ: i64 = 1_798_591_752;
    let now = util::now();
    let mut told = Plans::default();
    let report = t3.then(|| {
        let mut r = Report::read(include_str!("../../core/tests/t3/usage-limits.json")).unwrap_or_default();
        told = Plans::read(include_str!("../../core/tests/t3/plans.json")).unwrap_or_default();
        told.add(Plans::read_resets(include_str!("../../core/tests/t3/resets.json")).unwrap_or_default());
        r.accounts.iter_mut().for_each(|a| {
            a.seen = now;
            a.caps.iter_mut().filter_map(|c| c.resets_at.as_mut()).for_each(|at| *at += now - READ);
        });
        told.promotions.iter_mut().for_each(|p| p.ends += now - READ);
        if many {
            let more = |driver: &str, multiplier, days: i64| Promotion { driver: driver.into(), label: "More".into(), multiplier, starts: None, ends: now + days * 86400 };
            told.promotions.extend([more("claudeAgent", 1.5, 9), more("codex", 2.0, 3), more("codex", 3.0, 12)]);
        }
        st.accounts.clear();
        r
    });
    if own {
        st.accounts = smooth_core::usage::own(include_str!("../../core/tests/t3/own.json"), "own", now);
        for p in &mut st.accounts {
            p.seen += now - READ;
            p.windows.iter_mut().filter(|w| w.resets_at > 0).for_each(|w| w.resets_at += now - READ);
        }
    }
    (st.accounts, st.found.pools) = board(std::mem::take(&mut st.accounts), report.as_ref(), &told, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::time::Instant;

    #[test]
    fn the_script_names_the_program() {
        let exe = r"C:\Users\me\.t3\runtime\versions\0.1.19-nightly.20261229.6992\t3.exe";
        assert_eq!(in_script(&format!("@echo off\r\n\"{exe}\" %*\r\n")), Some(exe.into()));
        assert_eq!(in_script(&format!("@\"C:\\node.exe\" \"{exe}\" %*")), Some(exe.into()));
        for none in ["", "@echo off", "t3.exe %*", "\"C:\\bin\\node.exe\" \"C:\\t3.js\""] {
            assert_eq!(in_script(none), None, "{none}");
        }
    }
    #[test]
    fn without_a_script_the_newest_version_counts() {
        let dir = std::env::temp_dir().join(format!("smooth-t3-{}", std::process::id()));
        let of = |v: &str| dir.join(v).join("t3.exe");
        assert_eq!(newest(&dir), None);
        for v in ["0.1.9", "0.1.19-nightly.20261229.6978", "0.1.19-nightly.20261229.10002", "0.1.19-nightly.20261227.6898"] {
            std::fs::create_dir_all(dir.join(v)).unwrap();
            std::fs::write(of(v), "").unwrap();
        }
        // One that is not there yet.
        std::fs::create_dir_all(dir.join("0.2.0")).unwrap();
        let found = newest(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, Some(of("0.1.19-nightly.20261229.10002")));
    }
    #[test]
    fn it_is_asked_every_five_minutes_at_most() {
        assert!(!within(AGAIN, None, 1000) && within(AGAIN, Some(1000), 1299) && !within(AGAIN, Some(1000), 1300));
        assert!(!within(AGAIN, Some(2000), 1000), "the clock was set back");
    }
    const SEEN: &str = include_str!("../../core/tests/t3/usage-limits.json");
    fn cfg() -> Ai {
        Ai { t3: true, ..Default::default() }
    }
    /// Asks a T3 Code that answers like this. Gives how often it was asked as well.
    fn asked(m: &Mutex<Memory>, looks: &Cell<bool>, run: impl Fn() -> Answer) -> (bool, u32) {
        let times = Cell::new(0);
        let run = || {
            times.set(times.get() + 1);
            run()
        };
        (ask_in(m, &cfg(), World { watched: || looks.get(), run, fetch: |_| None, tell: || {}, now: util::now }), times.get())
    }
    fn good() -> Answer {
        Answer::Good(Report::read(SEEN).unwrap())
    }
    #[test]
    fn nobody_looks_so_nothing_is_started() {
        let (m, looks) = (Mutex::new(Memory::NEW), Cell::new(false));
        assert_eq!(asked(&m, &looks, good), (false, 0));
        looks.set(true);
        assert_eq!(asked(&m, &looks, good), (true, 1), "that did not count as a question");
        assert_eq!(asked(&m, &looks, good), (false, 0), "not again within five minutes");
    }
    #[test]
    fn a_question_ends_when_nobody_looks_any_more_and_is_asked_again_later() {
        let (m, looks) = (Mutex::new(Memory::NEW), Cell::new(true));
        let closed = || {
            looks.set(false);
            Answer::Unwanted
        };
        assert_eq!(asked(&m, &looks, closed), (false, 1));
        assert!(m.lock().unwrap().at.is_none() && m.lock().unwrap().report.is_none());
        looks.set(true);
        assert_eq!(asked(&m, &looks, good), (true, 1), "it need not wait five minutes");
    }
    #[test]
    fn a_program_nobody_waits_for_is_ended() {
        let dir = std::env::temp_dir().join(format!("smooth-t3-ends-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Windows does not let go of the file of a program that still runs.
        let (other, script) = (dir.join("other.exe"), dir.join("t3.cmd"));
        std::fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\ping.exe"), &other).unwrap();
        std::fs::write(&script, "@\"%~dp0other.exe\" -n 300 127.0.0.1\r\n").unwrap();
        let since = Instant::now();
        let answer = run(&script, || since.elapsed() < Duration::from_millis(1500));
        assert!(matches!(answer, Answer::Unwanted) && since.elapsed() < Duration::from_secs(8), "{:?}", since.elapsed());
        let gone = (0..50).any(|_| {
            std::fs::remove_file(&other).is_ok() || {
                std::thread::sleep(Duration::from_millis(100));
                false
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
        assert!(gone, "it still runs");
    }
    #[test]
    fn an_answer_that_makes_no_sense_leaves_the_last_good_one() {
        let (m, looks) = (Mutex::new(Memory::NEW), Cell::new(true));
        asked(&m, &looks, good);
        m.lock().unwrap().at = None;
        let bad = || Answer::Bad("it said nothing".into());
        assert_eq!(asked(&m, &looks, bad), (true, 1), "the settings say why");
        let next = |m: &Mutex<Memory>| m.lock().unwrap().at.unwrap() + AGAIN - util::now();
        assert!((RETRY - 5..=RETRY).contains(&next(&m)), "it is asked again soon");
        {
            let m = m.lock().unwrap();
            assert_eq!((m.report.as_ref().map(|r| r.1.accounts.len()), m.trouble.as_deref()), (Some(5), Some("it said nothing")));
        }
        m.lock().unwrap().at = None;
        assert_eq!(asked(&m, &looks, bad), (true, 1), "or nobody would set the clock for the next try");
        m.lock().unwrap().at = None;
        assert!(asked(&m, &looks, good).0 && m.lock().unwrap().trouble.is_none());
    }
    /// The timer of the main loop: `Tick::Limits` sets it with `wait`, and `Msg::MoreLimits` to a second from now if that is sooner.
    fn questions(by: Audience, usual: u64, until: i64, run: impl Fn(i64) -> Answer) -> Vec<i64> {
        let (m, clock, all) = (Mutex::new(Memory::NEW), Cell::new(1_000_000), RefCell::new(vec![]));
        let start = clock.get();
        while clock.get() - start <= until {
            let mut next = clock.get() * 1000 + wait_in(&m, &cfg(), by, usual, clock.get()) as i64;
            let run = || {
                all.borrow_mut().push(clock.get() - start);
                // It takes a while.
                clock.set(clock.get() + 3);
                run(clock.get() - start)
            };
            if ask_in(&m, &cfg(), World { watched: || by != Audience::Nobody, run, fetch: |_| None, tell: || {}, now: || clock.get() }) {
                next = next.min(clock.get() * 1000 + 1000);
            }
            clock.set((next + 999) / 1000);
        }
        all.into_inner()
    }
    #[test]
    fn the_clock_is_set_for_the_next_try_when_there_was_no_answer() {
        let bad = |_| Answer::Bad("no".into());
        assert_eq!(questions(Audience::Panel, 600_000, 200, bad), [0, 61, 122, 183]);
        let on_bar = questions(Audience::Bar, 60_000, 200, bad);
        assert!(on_bar.len() >= 3 && on_bar.windows(2).all(|w| (60..=65).contains(&(w[1] - w[0]))), "{on_bar:?}");
        assert_eq!(questions(Audience::Nobody, 600_000, 2000, bad), [0; 0]);
        let later = |t| if t < 100 { Answer::Bad("no".into()) } else { good() };
        assert_eq!(questions(Audience::Panel, 600_000, 900, later)[..3], [0, 61, 122]);
        assert!(questions(Audience::Panel, 600_000, 900, later)[3] > 700);
    }
    #[test]
    fn a_program_that_does_not_answer_says_why() {
        let dir = std::env::temp_dir().join(format!("smooth-t3-says-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let why = |script: &str| {
            let exe = dir.join("t3.cmd");
            std::fs::write(&exe, script).unwrap();
            match run(&exe, || true) {
                Answer::Bad(why) => why,
                _ => panic!("{script}"),
            }
        };
        let says = [why("@exit /b 1\r\n"), why("@echo unknown command\r\n@exit /b 1\r\n")];
        let Answer::Bad(none) = run(&dir.join("none.exe"), || true) else { panic!() };
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(says, ["it said nothing", "its answer made no sense"]);
        assert!(none.starts_with("it did not start"), "{none}");
    }
    /// What the panel showed after a start: grey cards of a page of one's own, until T3 Code had answered, and for five minutes more if it had not.
    #[test]
    fn the_last_answer_is_shown_until_there_is_a_new_one() {
        let now = util::now();
        let shows = |m: &Memory| {
            let mut own = smooth_core::usage::own(include_str!("../../core/tests/t3/own.json"), "own", now);
            own.retain(|p| p.name != "Printer");
            let (_, b) = board(own, m.report.as_ref().map(|r| &r.1), &m.plans, now);
            b.pools(|_| false, now).iter().map(|p| p.accounts.len()).collect::<Vec<_>>()
        };
        let (m, looks) = (Mutex::new(Memory::NEW), Cell::new(true));
        asked(&m, &looks, good);
        let whole = shows(&m.lock().unwrap());
        let file = m.lock().unwrap().text().unwrap();
        // A new start. The question is still running, and then there is no answer.
        let m = Mutex::new(Memory::NEW);
        m.lock().unwrap().open(|| Some(file.clone()));
        assert_eq!(shows(&m.lock().unwrap()), whole);
        asked(&m, &looks, || {
            assert_eq!(shows(&m.lock().unwrap()), whole);
            Answer::Bad("no".into())
        });
        assert_eq!(shows(&m.lock().unwrap()), whole);
        // It is read once, and nothing in it is no problem.
        m.lock().unwrap().open(|| panic!());
        let mut none = Memory::NEW;
        none.open(|| None);
        assert!(none.report.is_none());
    }
    fn hub(url: &str) -> Option<String> {
        Some(if url.ends_with("/fork/t3-resets") { include_str!("../../core/tests/t3/resets.json") } else { include_str!("../../core/tests/t3/plans.json") }.into())
    }
    #[test]
    fn plans_and_resets_are_asked_for_apart() {
        // T3 Code itself says nothing of the resets of Claude.
        let json = SEEN.replacen("\"resetCredits\"", "\"was\"", 1);
        let run = || {
            let mut r = Report::read(&json).unwrap();
            r.add_hubs(include_bytes!("../../core/tests/t3/settings.json").as_slice());
            Answer::Good(r)
        };
        let m = Mutex::new(Memory::NEW);
        let ask = |fetch: &dyn Fn(&str) -> Option<String>| {
            (m.lock().unwrap().at, m.lock().unwrap().plans_at) = (None, None);
            let new = ask_in(&m, &cfg(), World { watched: || true, run, fetch, tell: || {}, now: util::now });
            let m = m.lock().unwrap();
            let (bar, b) = board(vec![], m.report.as_ref().map(|r| &r.1), &m.plans, util::now());
            (new, bar[0].spare, b.promotions.len(), b.accounts[0].capacity)
        };
        let only = |end: &'static str| move |url: &str| hub(url).filter(|_| url.ends_with(end));
        // 404 for the plans.
        assert_eq!(ask(&only("resets")), (true, 1, 0, None));
        // The other way round, what was known stays.
        assert_eq!(ask(&only("plans")), (true, 1, 3, Some(5.0)));
        assert_eq!(ask(&only("resets")), (true, 1, 3, Some(5.0)));
        assert_eq!(ask(&|_| None), (false, 1, 3, Some(5.0)));
        // One answer that makes no sense is as good as none.
        assert_eq!(ask(&|url| if url.ends_with("plans") { Some("404".into()) } else { hub(url) }), (true, 1, 3, Some(5.0)));
    }
    #[test]
    fn a_hub_is_asked_only_if_it_has_an_address_and_somebody_looks() {
        let ask = |origin: &str, looks: [bool; 3]| {
            let (m, urls, at) = (Mutex::new(Memory::NEW), RefCell::new(vec![]), Cell::new(0));
            let json = SEEN.replacen("\"sourceLabel\": \"hub.example\"", &format!("\"sourceLabel\": \"hub.example\"{origin}"), 1);
            let watched = || looks[(at.replace(at.get() + 1)).min(2)];
            let fetch = |url: &str| {
                urls.borrow_mut().push(url.to_string());
                hub(url)
            };
            ask_in(&m, &cfg(), World { watched, run: || Report::read(&json).map_or(Answer::Bad(String::new()), Answer::Good), fetch, tell: || {}, now: util::now });
            let m = m.into_inner().unwrap();
            assert!(looks[2] || m.plans_at.is_none(), "it is asked the next time");
            (urls.into_inner(), m.plans.promotions.len())
        };
        let origin = ",\"origin\":\"http://hub.example:8080\"";
        assert_eq!(ask("", [true; 3]), (vec![], 0));
        assert_eq!(ask(origin, [true; 3]), (["plans", "resets"].map(|w| format!("http://hub.example:8080/fork/t3-{w}")).into(), 3));
        assert_eq!(ask(origin, [true, true, false]), (vec![], 0), "closed while it was asked");
    }
    #[test]
    fn hubs_from_the_settings_are_asked_once_and_never_hear_a_key() {
        let (m, urls) = (Mutex::new(Memory::NEW), RefCell::new(vec![]));
        let run = || {
            let mut r = Report::read(SEEN).unwrap();
            r.add_hubs(include_bytes!("../../core/tests/t3/settings.json").as_slice());
            Answer::Good(r)
        };
        let fetch = |url: &str| {
            urls.borrow_mut().push(url.to_string());
            hub(url)
        };
        let ask = || ask_in(&m, &cfg(), World { watched: || true, run, fetch, tell: || {}, now: util::now });
        assert!(ask() && m.lock().unwrap().plans.promotions.len() == 3);
        // Five minutes later there are new limits, but the plans are good for ten.
        m.lock().unwrap().at = None;
        assert!(ask());
        assert_eq!(*urls.borrow(), ["https://hub.example/fork/t3-plans", "https://hub.example/fork/t3-resets"]);
    }
    #[test]
    #[ignore = "needs T3 Code, and that it runs"]
    fn t3_answers() {
        let Answer::Good(r) = run(&find().expect("no t3.exe"), || true) else { panic!("no answer") };
        println!("{} accounts, {} hubs, {} notices", r.accounts.len(), r.hubs.len(), r.notices.len());
        for url in &r.hubs {
            println!("plans: {:?}", web::get(url).map(|t| Plans::read(&t).map(|p| p.promotions.len())).map_err(|e| e.code()));
            println!("resets: {:?}", web::get(&Plans::resets_of(url)).map(|t| Plans::read_resets(&t).is_some()).map_err(|e| e.code()));
        }
        assert!(!r.accounts.is_empty());
    }
}
