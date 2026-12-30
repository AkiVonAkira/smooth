use crate::{
    jobs::{Link, Msg},
    state::{Act, Hit, IconRef, State, Tier},
    ui::g,
};
use smooth_core::{
    config::SearchCfg,
    i18n::tr,
    search::{encode, plain},
};
use smooth_platform::{
    apps::App,
    sources::{obsidian, t3, zed},
    util,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

struct Item {
    title: String,
    key: String,
    project_key: Option<String>,
    target: Target,
}
enum Target {
    Thread { project: String, updated: i64, link: String },
    Folder { exe: String, path: String },
    Note(obsidian::Note),
}

impl Item {
    fn new(title: String, target: Target) -> Self {
        let project_key = match &target {
            Target::Thread { project, .. } => Some(plain(project)),
            _ => None,
        };
        Self { key: plain(&title), title, target, project_key }
    }
    fn hit(&self, st: &State, (tier, score): (Tier, i32)) -> Hit {
        let (kind, sub, icon, act, more) = match &self.target {
            Target::Thread { project, updated, link } => {
                ("T3 Code", format!("{project} · {}", crate::views::home::ago(st, *updated)), g::LINK, Act::Url(link.clone()), vec![(g::COPY, "Copy link", Act::Copy(link.clone()))])
            }
            Target::Folder { exe, path } => {
                let quoted = format!("\"{path}\"");
                let wt = std::env::var("LOCALAPPDATA").unwrap_or_default() + r"\Microsoft\WindowsApps\wt.exe";
                (
                    "Zed",
                    path.clone(),
                    g::CODE,
                    Act::Program(exe.clone(), quoted.clone()),
                    vec![
                        (g::FOLDER, tr("File Explorer"), Act::Program(util::explorer(), quoted.clone())),
                        (g::WINDOW, "Windows Terminal", Act::Program(wt, format!("-d {quoted}"))),
                        (g::COPY, tr("Copy the path"), Act::Copy(path.clone())),
                    ],
                )
            }
            Target::Note(n) => {
                let vault = n.root.file_name().unwrap_or_default().to_string_lossy();
                let file = n.path.strip_prefix(&n.root).unwrap_or(&n.path).to_string_lossy().replace('\\', "/");
                let uri = format!("obsidian://open?vault={}&file={}", encode(&vault), encode(&file));
                let sub = match file.rsplit_once('/') {
                    Some((dir, _)) => format!("{vault} · {dir}"),
                    None => vault.into_owned(),
                };
                ("Obsidian", sub, g::EDIT, Act::Url(uri), vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(n.path.to_string_lossy().into_owned()))])
            }
        };
        Hit { tier, title: self.title.clone(), sub, icon: IconRef::Glyph(icon), kind, act, more, score }
    }
}

#[derive(Default, PartialEq)]
pub struct Games {
    entries: Vec<(String, App)>,
    aliases: HashSet<String>,
}

impl Games {
    pub fn new(apps: &[App], games: Vec<App>) -> Self {
        let path = |s: &str| PathBuf::from(s.to_lowercase());
        let folders: HashSet<_> = games.iter().filter(|g| !g.place.is_empty()).map(|g| path(&g.place)).collect();
        let entries: Vec<_> = games.into_iter().map(|g| (plain(&g.name), g)).collect();
        let names: HashSet<_> = entries.iter().map(|(key, _)| key.as_str()).collect();
        let aliases = apps
            .iter()
            .filter(|a| {
                let target = path(&a.target);
                a.target.starts_with("steam://rungameid/")
                    || target.ancestors().any(|p| folders.contains(p))
                    || (a.target.is_empty() || target.ends_with("steam.exe")) && names.contains(plain(&a.name).as_str())
            })
            .map(|a| a.id.clone())
            .collect();
        Self { entries, aliases }
    }
    pub fn includes(&self, app: &App) -> bool {
        app.id.starts_with("steam://rungameid/") || self.aliases.contains(&app.id)
    }
}

#[derive(Default)]
pub struct Index {
    loading: bool,
    threads: Vec<Item>,
    folders: Vec<Item>,
    notes: Option<(Instant, Arc<[Item]>)>,
}

pub fn rates(link: &Link, current: &smooth_core::convert::Rates) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    if !current.due(util::now()) || BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    let link = link.clone();
    util::thread("exchange rates", move || {
        let file = util::data_dir().join("ecb-rates.json");
        let mut rates: smooth_core::convert::Rates = smooth_core::store::load(&file);
        let now = util::now();
        if rates.due(now) {
            rates.check(now, || smooth_platform::web::get_up_to("https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml", 65536).ok());
            let _ = smooth_core::store::save(&file, &rates);
        }
        link.send(Msg::Rates(rates));
        BUSY.store(false, Ordering::Relaxed);
    });
}

pub fn refresh(link: &Link, cfg: &SearchCfg, old: &mut Index) {
    if old.loading {
        return;
    }
    old.loading = true;
    let link = link.clone();
    let cfg = cfg.clone();
    let notes = old.notes.clone();
    util::thread("start sources", move || {
        let mut index = Index::default();
        if cfg.t3 {
            index.threads = t3::threads().into_iter().map(|(title, project, updated, link)| Item::new(title, Target::Thread { project, updated, link })).collect();
        }
        if let Some(exe) = cfg.zed.then(zed::executable).flatten() {
            let mut seen = HashSet::new();
            for path in zed::workspaces().into_iter().chain(zed::projects(&cfg.projects_dirs)) {
                let Some(name) = path.file_name() else { continue };
                let path_string = path.to_string_lossy().into_owned();
                if seen.insert(path_string.replace('/', "\\").to_lowercase()) {
                    index.folders.push(Item::new(name.to_string_lossy().into_owned(), Target::Folder { exe: exe.to_string_lossy().into_owned(), path: path_string }));
                }
            }
        }
        if cfg.obsidian {
            index.notes = Some(notes.filter(|(at, _)| at.elapsed() < Duration::from_secs(60)).unwrap_or_else(|| {
                let items = obsidian::notes().into_iter().filter_map(|n| Some(Item::new(n.path.file_stem()?.to_string_lossy().into_owned(), Target::Note(n)))).collect();
                (Instant::now(), items)
            }));
        } else {
            index.notes = notes;
        }
        link.send(Msg::Sources(index));
    });
}

fn score(q: &str, key: &str) -> Option<(Tier, i32)> {
    if key == q {
        Some((Tier::SourceExact, 1000))
    } else if key.starts_with(q) {
        Some((Tier::SourcePrefix, 990))
    } else if key.contains(q) {
        Some((Tier::SourceContains, 980))
    } else if q.split_whitespace().all(|w| key.contains(w)) {
        Some((Tier::SourceContains, 970))
    } else {
        None
    }
}

pub fn append(st: &State, q: &str, out: &mut Vec<Hit>) {
    let cfg = &st.cfg.search;
    let q = plain(q);
    if q.trim().is_empty() {
        return;
    }
    let index = &st.sources;
    let mut add = |items: &[Item]| {
        let mut matches: Vec<_> = items
            .iter()
            .filter_map(|item| {
                let s = score(&q, &item.key).or_else(|| score(&q, item.project_key.as_deref()?).map(|(_, s)| (Tier::SourceContains, s - 50)))?;
                Some((s, item))
            })
            .collect();
        matches.sort_by_key(|(s, i)| (std::cmp::Reverse(*s), i.title.len()));
        out.extend(matches.into_iter().take(crate::views::start::ROWS).map(|(s, i)| i.hit(st, s)));
    };
    if cfg.t3 {
        add(&index.threads);
    }
    if cfg.zed {
        add(&index.folders);
    }
    if let Some((_, notes)) = index.notes.as_ref().filter(|_| cfg.obsidian) {
        add(notes);
    }
    if cfg.steam {
        for (key, app) in &st.steam_games.entries {
            let Some((tier, score)) = score(&q, key) else { continue };
            let mut h = crate::search::app_hit(st, app, score);
            h.tier = tier;
            h.sub = "Steam".into();
            out.push(h);
        }
    }
}

pub fn demo(st: &mut State) {
    st.sources.threads = vec![Item::new("Orbit controls".into(), Target::Thread { project: "Planetarium".into(), updated: util::now() - 720, link: "t3code://threads/demo/sample".into() })];
    st.sources.folders = vec![Item::new("Orbit Studio".into(), Target::Folder { exe: "zed.exe".into(), path: r"C:\Samples\Orbit Studio".into() })];
    st.sources.notes = Some((
        Instant::now(),
        Arc::from([Item::new("Orbit notes".into(), Target::Note(obsidian::Note { root: PathBuf::from(r"C:\Blue Sky"), path: PathBuf::from(r"C:\Blue Sky\Plans\Orbit notes.md") }))]),
    ));
    st.steam_games = Games::new(&[], vec![App { name: "Orbit Racers".into(), id: "steam://rungameid/80000001".into(), place: r"C:\Games\Orbit Racers".into(), ..Default::default() }]);
}

pub fn demo_code(st: &mut State) {
    st.apps = ["VS Code", "T3 Code"].map(|name| App { id: name.into(), name: name.into(), ..Default::default() }).into();
    st.wins.clear();
    st.owner.clear();
    for hwnd in 1..=5 {
        st.wins.push(smooth_platform::wins::Win { hwnd, title: format!("Editor {hwnd} · VS Code"), aumid: "VS Code".into(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
    }
    st.sources.notes = Some((Instant::now(), Arc::from([Item::new("code".into(), Target::Note(obsidian::Note { root: "C:/Sample".into(), path: "C:/Sample/code.md".into() }))])));
}
