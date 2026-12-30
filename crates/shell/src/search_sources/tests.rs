use super::*;
use crate::search::results;

fn state() -> State {
    let mut st = State::new(Default::default(), util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
    demo(&mut st);
    st
}

#[test]
fn title_before_project() {
    let mut st = state();
    st.sources.threads.push(Item::new("Build".into(), Target::Thread { project: "Orbit".into(), updated: util::now(), link: "t3code://threads/demo/build".into() }));
    let hits = results(&st, "orbit");
    let mut threads = hits.iter().filter(|h| h.kind == "T3 Code");
    let first = threads.next().unwrap();
    assert_eq!(first.title, "Orbit controls");
    assert!(matches!((&first.act,&first.more[0].2),(Act::Url(link),Act::Copy(copy)) if link==copy && link=="t3code://threads/demo/sample"));
    let second = threads.next().unwrap();
    assert_eq!(second.title, "Build");
    assert!(first.tier > second.tier);
}

#[test]
fn keyword_shortcut_beats_exact_names() {
    let mut st = state();
    let q = "yt orbit";
    st.apps.push(App { id: "sample".into(), name: q.into(), ..Default::default() });
    st.sources.folders[0] = Item::new(q.into(), Target::Folder { exe: "zed.exe".into(), path: r"C:\Sample".into() });
    let hits = results(&st, q);
    assert!(matches!(&hits[1].act,Act::Launch(id) if id=="sample"));
    assert_eq!(hits[2].kind, "Zed");
    assert!(matches!(&hits[0].act, Act::Url(url) if url.contains("youtube.com")));
    let scores = ["orbit", "orbit studio", "an orbit path"].map(|s| score("orbit", s).unwrap());
    assert!(scores[0] > scores[1] && scores[1] > scores[2] && scores[2] > score("orbit path", "path in orbit").unwrap());
    assert_eq!(score("orbit", "moon"), None);
}

#[test]
fn exact_note_visible_with_five_editor_windows() {
    let mut st = state();
    demo_code(&mut st);
    let hits = results(&st, "code");
    assert_eq!(hits[0].kind, "Obsidian");
    assert!(hits[1..3].iter().all(|h| h.tier == Tier::AppPrefix));
    assert_eq!(hits.iter().filter(|h| h.tier == Tier::Window).count(), 5);
    assert!(hits.iter().take(crate::views::start::ROWS).any(|h| h.kind == "Obsidian"));
}

#[test]
fn wikipedia_before_matching_note() {
    let mut st = state();
    st.sources.notes = Some((Instant::now(), Arc::from([Item::new("New rust setup".into(), Target::Note(obsidian::Note { root: "C:/Sample".into(), path: "C:/Sample/New rust setup.md".into() }))])));
    let hits = results(&st, "w rust");
    assert!(matches!(&hits[0].act, Act::Url(url) if url.contains("wikipedia.org")));
    assert!(hits.iter().any(|h| h.kind == "Obsidian"));
}

#[test]
fn exact_names_before_prefixes() {
    let mut st = state();
    for name in ["Notepad", "Google Chrome"] {
        st.apps.push(App { id: name.into(), name: name.into(), ..Default::default() })
    }
    st.sources.threads.push(Item::new("Build".into(), Target::Thread { project: "Chrome tools".into(), updated: 0, link: "t3code://threads/demo/build".into() }));
    let notes =
        ["note", "notebook", "my note", "lock", "run", "sound"].map(|s| Item::new(s.into(), Target::Note(obsidian::Note { root: "C:/Sample".into(), path: format!("C:/Sample/{s}.md").into() })));
    st.sources.notes = Some((Instant::now(), Arc::from(notes)));
    let hits = results(&st, "note");
    assert_eq!(hits[0].title, "note");
    assert_eq!(hits[1].title, "Notepad");
    assert_eq!(hits.iter().filter(|h| h.kind == "Obsidian").map(|h| h.title.as_str()).collect::<Vec<_>>(), ["note", "notebook", "my note"]);
    assert_eq!(results(&st, "chrome")[0].title, "Google Chrome");
    assert!(matches!(results(&st, "lock")[0].act, Act::Session(crate::state::Session::Lock)));
    assert!(matches!(results(&st, "run")[0].act, Act::RunDialog));
    assert!(matches!(&results(&st,"sound")[0].act,Act::Url(url) if url=="ms-settings:sound"));
}

#[test]
fn open_workspace_with_spaces() {
    let hits = results(&state(), "orbit studio");
    assert!(matches!(&hits[0].act,Act::Program(exe,args) if exe=="zed.exe" && args==r#""C:\Samples\Orbit Studio""#));
    assert!(matches!(&hits[0].more[1].2,Act::Program(_,args) if args==r#"-d "C:\Samples\Orbit Studio""#));
}

#[test]
fn note_uri_encodes_vault_and_file() {
    let note = obsidian::Note { root: PathBuf::from(r"C:\Blue Sky"), path: PathBuf::from(r"C:\Blue Sky\Plans\Å & B.md") };
    let hit = Item::new("Å & B".into(), Target::Note(note)).hit(&state(), (Tier::SourceExact, 1000));
    assert!(matches!(hit.act,Act::Url(uri) if uri=="obsidian://open?vault=Blue%20Sky&file=Plans%2F%C3%85%20%26%20B.md"));
    assert!(matches!(&hit.more[0].2,Act::Reveal(path) if path.ends_with("Å & B.md")));
}

#[test]
fn installed_game_once() {
    let mut st = state();
    st.apps.push(st.steam_games.entries[0].1.clone());
    let hits = results(&st, "orbit racers");
    assert_eq!(hits.iter().filter(|h| h.title == "Orbit Racers" && h.score > 40).count(), 1);
    assert!(matches!(&hits[0].act,Act::Launch(id) if id=="steam://rungameid/80000001"));
    assert!(matches!(&hits[0].more[0].2,Act::Url(u) if u=="https://store.steampowered.com/app/80000001/"));
    assert!(matches!(&hits[0].more[1].2,Act::Url(p) if p==r"C:\Games\Orbit Racers"));
}

#[test]
fn ordinary_game_links_follow_the_steam_switch() {
    let mut st = state();
    let game = st.steam_games.entries[0].1.clone();
    for (id, target) in [("launch.lnk", "C:/Games/Orbit Racers/bin/play.exe"), ("launcher.lnk", "C:/Apps/Steam.exe"), ("same.lnk", "steam://rungameid/80000001")] {
        st.apps.push(App { id: id.into(), target: target.into(), name: game.name.clone(), ..Default::default() });
    }
    st.apps.push(App { id: "editor".into(), target: "C:/Games/Orbit Racers Editor/edit.exe".into(), name: "Orbit Racers Editor".into(), ..Default::default() });
    st.steam_games = Games::new(&st.apps, vec![game]);
    for enabled in [true, false] {
        st.cfg.search.steam = enabled;
        let hits = results(&st, "orbit racers");
        let ids = hits.iter().filter_map(|h| if let Act::Launch(id) = &h.act { Some(id.as_str()) } else { None }).collect::<Vec<_>>();
        assert_eq!(ids, if enabled { vec!["editor", "steam://rungameid/80000001"] } else { vec!["editor"] });
    }
}

#[test]
fn sources_obey_switches() {
    let mut st = state();
    let mut hits = vec![];
    append(&st, "orbit", &mut hits);
    assert_eq!(hits.len(), 4);
    assert!(hits.iter().all(|h| h.tier == Tier::SourcePrefix));
    let cfg = &mut st.cfg.search;
    (cfg.t3, cfg.zed, cfg.obsidian, cfg.steam) = (false, false, false, false);
    hits.clear();
    append(&st, "orbit", &mut hits);
    assert!(hits.is_empty());
}

#[test]
fn prefixes_windows_and_substrings_stay_in_order() {
    let mut st = state();
    for name in ["SunRun", "Overrun"] {
        st.apps.push(App { id: name.into(), name: name.into(), ..Default::default() });
    }
    st.sources.notes = Some((
        Instant::now(),
        Arc::from(["Run errands", "A run"].map(|name| Item::new(name.into(), Target::Note(obsidian::Note { root: "C:/Sample".into(), path: format!("C:/Sample/{name}.md").into() })))),
    ));
    st.wins.push(smooth_platform::wins::Win { hwnd: 1, title: "Run".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
    let hits = results(&st, "ru");
    let ordered = [Tier::AppPrefix, Tier::ActionPrefix, Tier::SourcePrefix, Tier::Window, Tier::AppOther, Tier::SourceContains];
    let positions = ordered.map(|tier| hits.iter().position(|h| h.tier == tier).unwrap());
    assert!(positions.windows(2).all(|p| p[0] < p[1]));
}
