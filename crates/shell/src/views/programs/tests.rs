use super::*;
use smooth_platform::stats::Instance;

fn state() -> State {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    crate::render::programs::demo(&mut st);
    st
}
fn says(st: &State, p: &Process) -> Vec<String> {
    lines(st, p).into_iter().map(|l| l.map_or("-".into(), |l| l.label)).collect()
}
#[test]
fn the_panel_grows_with_its_rows_but_not_beyond_the_screen() {
    let mut st = state();
    let least = HEAD + TOP as f32 * ROW;
    assert_eq!(height(&st, 2000.0), least);
    st.programs.open = Some(st.top[1].exe.clone());
    let open = least + 5.0 * LINE + FOOT;
    assert_eq!(height(&st, 2000.0), open);
    st.programs.aside = vec![Aside::Idle(st.top[6].exe.clone(), 7200)];
    let whole = open + GAP + HEAD + ROW;
    assert_eq!((height(&st, whole), fits(&st, whole)), (whole, (6, 1)));
    assert_eq!((height(&st, whole - 1.0), fits(&st, whole - 1.0)), (open, (6, 0)), "what is below goes first");
    assert_eq!((height(&st, open - 1.0), fits(&st, open - 1.0)), (open - ROW, (5, 0)), "then the last row");
    st.top.clear();
    assert_eq!(height(&st, 2000.0), least, "there is room for them before they are known");
}
#[test]
fn a_menu_offers_only_what_is_possible() {
    let mut st = state();
    let (zen, t3) = (st.top[0].clone(), st.top[1].clone());
    let all = ["Close", "Restart", "Slow down", "Show in folder", "-", "Hold to end task"];
    assert_eq!((says(&st, &zen), says(&st, &t3)), (all.map(String::from).into(), all.map(String::from).into()));
    assert_eq!(lines(&st, &t3)[0].as_ref().unwrap().back, format!("{} back", bytes(647 << 20)), "the server stays");
    let raised = Process { elevated: true, ..zen.clone() };
    assert_eq!(says(&st, &raised), ["Show in folder", "-", "Hold to end task"]);
    let server = Process { exe: r"C:\Apps\t3.exe".into(), window: false, all: vec![], server: t3.server.clone(), ..Default::default() };
    assert_eq!(says(&st, &server), ["Show in folder"]);
    st.programs.by = By::Gpu;
    assert!(!says(&st, &zen).contains(&"Slow down".into()));
}
#[test]
fn slow_down_has_a_check_while_it_is_on() {
    let mut st = state();
    let p = Process { all: vec![Instance { pid: 1, started: 1 }], ..st.top[0].clone() };
    let on = |st: &State| lines(st, &p).into_iter().flatten().find_map(|l| l.on);
    assert_eq!(on(&st), Some(false));
    st.programs.slowed.slow(&p.all, |_| Some(0x20));
    assert_eq!(on(&st), Some(true));
}
#[test]
fn a_finger_opens_the_row_where_a_pointer_sees_the_x() {
    let p = state().top[0].clone();
    let opens = |at, finger| matches!(crate::programs::tapped(Act::Programs(Do::Close(p.clone(), at)), finger), Act::Programs(Do::Row(e, true)) if e == p.exe);
    assert_eq!((opens(Some(true), true), opens(Some(true), false), opens(None, true)), (true, false, false), "the menu says Close, so it closes");
}
