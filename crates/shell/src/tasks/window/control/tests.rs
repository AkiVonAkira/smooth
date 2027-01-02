use super::*;
use crate::ui::Role;
use smooth_core::rect;
use smooth_core::stats::Instance;
use smooth_core::taskmgr::{App, Group, Proc};

const NONE: Mods = Mods { ctrl: false, shift: false, alt: false };
const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };
const SHIFT: Mods = Mods { ctrl: false, shift: true, alt: false };

fn proc(pid: u32, exe: &str) -> Proc {
    Proc { id: Instance { pid, started: pid as u64 }, exe: exe.into(), name: exe.into(), may_end: true, ..Default::default() }
}
fn app(key: &str, group: Group, pids: &[u32]) -> App {
    let exe = format!(r"C:\Programs\{key}.exe");
    App { key: key.into(), name: key.into(), exe: exe.clone(), group, procs: pids.iter().map(|p| proc(*p, &exe)).collect(), ..Default::default() }
}
fn model() -> Model {
    let apps = vec![app("notes", Group::Apps, &[10]), app("paint", Group::Apps, &[20, 21, 22]), app("sync", Group::Background, &[30])];
    let lines = vec![Line::Group(Group::Apps, 2), Line::App(0), Line::App(1), Line::Group(Group::Background, 1), Line::App(2)];
    Model { apps, lines, ..Default::default() }
}
fn open_paint(m: &mut Model) {
    m.order.open.insert("paint".into());
    m.lines = vec![Line::Group(Group::Apps, 2), Line::App(0), Line::App(1), Line::Proc(1, 0), Line::Proc(1, 1), Line::Proc(1, 2), Line::Group(Group::Background, 1), Line::App(2)];
}
fn hit(r: Rect, act: Act) -> Hit {
    Hit { r, act, alt: None, label: "x".into(), role: Role::Button, on: false, tip: false }
}
fn page(m: &Model, seen: std::ops::Range<usize>) -> Page {
    let body = rect(0.0, 100.0, 800.0, 300.0);
    let mut hits = vec![hit(rect(10.0, 10.0, 80.0, 30.0), Act::Run), hit(rect(100.0, 50.0, 300.0, 30.0), Act::Search), hit(rect(700.0, 10.0, 30.0, 30.0), Act::More)];
    for i in seen {
        if let Some(p) = pick_of(m, i) {
            hits.push(hit(rect(0.0, body.y + i as f32 * 30.0 - m.scroll, 800.0, 30.0), Act::Pick(p)));
        }
    }
    Page { hits, caption: rect(0.0, 0.0, 800.0, 44.0), maximize: rect(740.0, 0.0, 46.0, 44.0), body: Some((body, m.lines.len() as f32 * 30.0)), search: None }
}
fn keys(c: &mut Control, m: &mut Model, all: &[(VIRTUAL_KEY, Mods)]) -> Vec<Effect> {
    let p = page(m, 0..m.lines.len());
    all.iter().filter_map(|(v, k)| c.key(m, &p, v.0, *k)).collect()
}

#[test]
fn only_what_an_administrator_could_do_offers_the_rights() {
    let guarded = Proc { elevated: true, may_end: false, ..proc(40, "service") };
    assert!(Effect::End(vec![guarded.clone()]).barred() && Effect::Efficiency(vec![proc(41, "x"), guarded.clone()], true).barred());
    assert!(!Effect::End(vec![proc(41, "x")]).barred(), "ours to end, so it failed for another reason");
    assert!(!Effect::End(vec![Proc { id: Instance { pid: 4, started: 0 }, ..guarded }]).barred(), "nobody ends System");
    let entry = |locked| Startup { place: smooth_core::taskmgr::Place::MachineRun, entry: String::new(), name: String::new(), command: String::new(), exe: String::new(), on: true, locked };
    assert!(Effect::Startup(entry(true)).barred() && !Effect::Startup(entry(false)).barred());
}
#[test]
fn the_one_with_the_rights_goes_on_where_the_other_was() {
    let mut m = model();
    (m.tab, m.pick) = (Tab::Startup, Some(Pick::App("paint".into())));
    let whole = Resume::of(&m, 77);
    assert_eq!(whole.text(), "after=77 tab=startup app=20:20");
    m.pick = Some(Pick::Proc(Instance { pid: 21, started: 21 }));
    let one = Resume::of(&m, 77);
    for r in [whole, one, Resume::default()] {
        assert_eq!(Resume::parse(r.text().split(' ')), r);
    }
    let mut new = model();
    assert_eq!(whole.pick(&mut new), Some(Pick::App("paint".into())));
    assert!(new.order.open.is_empty());
    assert_eq!(one.pick(&mut new), m.pick);
    assert!(new.order.open.contains("paint"), "or its row could not be seen");
    let mut other = |pid, started| Resume { pick: Some((Instance { pid, started }, true)), ..one }.pick(&mut new);
    assert_eq!(other(99, 99), None, "it ended meanwhile");
    assert_eq!(other(20, 500), None, "its number belongs to another one now");
}

#[test]
fn typing_anywhere_searches_and_escape_clears_it_then_leaves_the_field() {
    let (mut c, mut m) = (Control::default(), model());
    "pai".chars().for_each(|ch| c.char(&mut m, ch));
    assert_eq!((m.order.search.as_str(), m.caret), ("pai", Some((3, 3))));
    keys(&mut c, &mut m, &[(VK_BACK, NONE)]);
    assert_eq!(m.order.search, "pa");
    keys(&mut c, &mut m, &[(VK_ESCAPE, NONE)]);
    assert_eq!((m.order.search.as_str(), m.caret.is_some()), ("", true), "first the text goes");
    keys(&mut c, &mut m, &[(VK_ESCAPE, NONE)]);
    assert_eq!(m.caret, None, "then the field lets go");
    c.char(&mut m, '\u{8}');
    assert_eq!(m.caret, None, "a control character is no typing");
}

#[test]
fn ctrl_f_marks_what_was_searched_for() {
    let (mut c, mut m) = (Control::default(), model());
    "sync".chars().for_each(|ch| c.char(&mut m, ch));
    keys(&mut c, &mut m, &[(VK_ESCAPE, NONE), (VK_ESCAPE, NONE)]);
    "sync".chars().for_each(|ch| c.char(&mut m, ch));
    m.caret = None;
    keys(&mut c, &mut m, &[(VK_F, CTRL)]);
    assert_eq!((m.caret, c.search.selected().as_str()), (Some((4, 0)), "sync"));
    assert_eq!(keys(&mut c, &mut m, &[(VK_C, CTRL)]), [Effect::Copy("sync".into())], "Ctrl+C copies what is marked in the field");
}

#[test]
fn arrows_go_down_the_rows_past_the_group_bars() {
    let (mut c, mut m) = (Control::default(), model());
    keys(&mut c, &mut m, &[(VK_DOWN, NONE)]);
    assert_eq!(m.pick, Some(Pick::App("notes".into())));
    keys(&mut c, &mut m, &[(VK_DOWN, NONE), (VK_DOWN, NONE)]);
    assert_eq!(m.pick, Some(Pick::App("sync".into())), "the bar of the background group is skipped");
    keys(&mut c, &mut m, &[(VK_DOWN, NONE)]);
    assert_eq!(m.pick, Some(Pick::App("sync".into())), "the last stays");
    keys(&mut c, &mut m, &[(VK_HOME, NONE)]);
    assert_eq!(m.pick, Some(Pick::App("notes".into())));
    keys(&mut c, &mut m, &[(VK_END, NONE), (VK_UP, NONE)]);
    assert_eq!(m.pick, Some(Pick::App("paint".into())));
}

#[test]
fn right_opens_an_app_and_goes_into_it_and_left_comes_back() {
    let (mut c, mut m) = (Control::default(), model());
    m.pick = Some(Pick::App("paint".into()));
    keys(&mut c, &mut m, &[(VK_RIGHT, NONE)]);
    assert!(m.order.open.contains("paint"));
    open_paint(&mut m);
    keys(&mut c, &mut m, &[(VK_RIGHT, NONE)]);
    assert_eq!(m.pick, Some(Pick::Proc(Instance { pid: 20, started: 20 })));
    keys(&mut c, &mut m, &[(VK_LEFT, NONE)]);
    assert_eq!(m.pick, Some(Pick::App("paint".into())));
    keys(&mut c, &mut m, &[(VK_LEFT, NONE)]);
    assert!(!m.order.open.contains("paint"));
    m.pick = Some(Pick::App("notes".into()));
    keys(&mut c, &mut m, &[(VK_RIGHT, NONE)]);
    assert!(!m.order.open.contains("notes"), "one process has nothing to open");
}

#[test]
fn arrows_point_the_other_way_from_right_to_left() {
    let (mut c, mut m) = (Control::default(), model());
    m.rtl = true;
    m.pick = Some(Pick::App("paint".into()));
    keys(&mut c, &mut m, &[(VK_LEFT, NONE)]);
    assert!(m.order.open.contains("paint"));
}

#[test]
fn the_question_counts_only_what_may_be_ended() {
    let (mut c, mut m) = (Control::default(), model());
    m.pick = Some(Pick::App("paint".into()));
    let of = |m: &mut Model, may: usize| {
        let paint = m.apps.iter_mut().find(|a| a.key == "paint").unwrap();
        paint.procs.iter_mut().enumerate().for_each(|(i, p)| p.may_end = i < may);
        paint.procs.clone()
    };
    let one = of(&mut m, 1)[..1].to_vec();
    assert_eq!(keys(&mut c, &mut m, &[(VK_DELETE, NONE)]), []);
    assert_eq!(m.ask.take(), Some(Ask::End(Pick::App("paint".into()), "paint".into(), one)));
    // None: nothing to ask, and the answer says why.
    let none = of(&mut m, 0);
    assert_eq!(keys(&mut c, &mut m, &[(VK_DELETE, NONE)]), [Effect::End(none)]);
    assert_eq!(m.ask, None);
}
#[test]
fn ending_an_app_of_several_processes_asks_first() {
    let (mut c, mut m) = (Control::default(), model());
    m.pick = Some(Pick::App("paint".into()));
    assert_eq!(keys(&mut c, &mut m, &[(VK_DELETE, NONE)]), []);
    let paint = |m: &Model| m.apps.iter().find(|a| a.key == "paint").unwrap().procs.clone();
    assert_eq!(m.ask, Some(Ask::End(Pick::App("paint".into()), "paint".into(), paint(&m))));
    assert_eq!(keys(&mut c, &mut m, &[(VK_ESCAPE, NONE)]), []);
    assert_eq!(m.ask, None);
    keys(&mut c, &mut m, &[(VK_DELETE, NONE)]);
    let p = Page { hits: vec![hit(rect(0.0, 0.0, 9.0, 9.0), Act::EndNow(Pick::App("paint".into()))), hit(rect(9.0, 0.0, 9.0, 9.0), Act::Dismiss)], ..Default::default() };
    c.key(&mut m, &p, VK_TAB.0, NONE);
    // One more starts while the question is open.
    let asked = paint(&m);
    let late = Proc { id: Instance { pid: 999, started: 999 }, ..asked[0].clone() };
    m.apps.iter_mut().find(|a| a.key == "paint").unwrap().procs.push(late);
    assert_eq!(c.key(&mut m, &p, VK_RETURN.0, NONE), Some(Effect::End(asked)), "only what was asked about");
    assert_eq!(m.ask, None);
    m.pick = Some(Pick::App("notes".into()));
    assert_eq!(keys(&mut c, &mut m, &[(VK_DELETE, NONE)]), [Effect::End(m.apps.iter().find(|a| a.key == "notes").unwrap().procs.clone())], "one process goes at once");
}

#[test]
fn a_click_ends_the_efficiency_mode_that_the_menu_shows() {
    let (mut c, mut m) = (Control::default(), model());
    let paint = Pick::App("paint".into());
    let on = |c: &mut Control, m: &mut Model| match c.apply(m, &Act::Efficiency(paint.clone()), (0.0, 0.0)) {
        Some(Effect::Efficiency(all, on)) => (all.len(), on),
        e => panic!("{e:?}"),
    };
    assert_eq!(on(&mut c, &mut m), (3, true));
    m.apps.iter_mut().find(|a| a.key == "paint").unwrap().procs[1].status = Status::Efficient;
    assert_eq!(on(&mut c, &mut m), (3, false));
}

#[test]
fn a_switch_is_for_the_entry_it_was_drawn_for() {
    let (mut c, mut m) = (Control::default(), model());
    let entry = |name: &str| smooth_core::taskmgr::Startup { entry: name.into(), ..Default::default() };
    m.startup = vec![entry("one"), entry("two")];
    let act = Act::Startup(m.startup[1].key());
    m.startup.insert(0, entry("new"));
    assert_eq!(c.apply(&mut m, &act, (0.0, 0.0)), Some(Effect::Startup(entry("two"))));
}

#[test]
fn delete_in_the_field_deletes_text_not_the_app() {
    let (mut c, mut m) = (Control::default(), model());
    m.pick = Some(Pick::App("notes".into()));
    "ab".chars().for_each(|ch| c.char(&mut m, ch));
    assert_eq!(keys(&mut c, &mut m, &[(VK_LEFT, NONE), (VK_DELETE, NONE)]), []);
    assert_eq!(m.order.search, "a");
}

#[test]
fn ctrl_tab_goes_through_the_pages_and_tab_through_the_controls() {
    let (mut c, mut m) = (Control::default(), model());
    keys(&mut c, &mut m, &[(VK_TAB, CTRL)]);
    assert_eq!(m.tab, Tab::Performance);
    keys(&mut c, &mut m, &[(VK_TAB, Mods { ctrl: true, shift: true, alt: false }), (VK_TAB, Mods { ctrl: true, shift: true, alt: false })]);
    assert_eq!(m.tab, Tab::Startup);
    m.tab = Tab::Processes;
    keys(&mut c, &mut m, &[(VK_TAB, NONE)]);
    assert_eq!(m.focus, Some(Act::Run));
    keys(&mut c, &mut m, &[(VK_TAB, NONE)]);
    assert_eq!((m.focus.clone(), m.caret), (Some(Act::Search), Some((0, 0))), "the field takes the keyboard");
    keys(&mut c, &mut m, &[(VK_TAB, NONE), (VK_TAB, NONE)]);
    assert_eq!((m.focus.clone(), m.caret), (Some(Act::Pick(Pick::App("notes".into()))), None), "the rows are one stop");
    keys(&mut c, &mut m, &[(VK_TAB, NONE)]);
    assert_eq!(m.focus, Some(Act::Run), "and round again");
    keys(&mut c, &mut m, &[(VK_TAB, SHIFT)]);
    assert!(matches!(m.focus, Some(Act::Pick(_))));
}

#[test]
fn the_menu_key_opens_the_menu_of_the_row_and_escape_closes_it_first() {
    let (mut c, mut m) = (Control::default(), model());
    "s".chars().for_each(|ch| c.char(&mut m, ch));
    m.pick = Some(Pick::App("sync".into()));
    keys(&mut c, &mut m, &[(VK_F10, SHIFT)]);
    assert_eq!(m.menu.as_ref().map(|x| &x.of), Some(&MenuOf::Row(Pick::App("sync".into()))));
    keys(&mut c, &mut m, &[(VK_ESCAPE, NONE)]);
    assert_eq!((m.menu.is_none(), m.order.search.as_str()), (true, "s"), "the menu goes before the search");
    keys(&mut c, &mut m, &[(VK_APPS, NONE)]);
    assert!(m.menu.is_some());
}

#[test]
fn ctrl_c_copies_the_path_and_f5_refreshes() {
    let (mut c, mut m) = (Control::default(), model());
    m.pick = Some(Pick::App("sync".into()));
    assert_eq!(keys(&mut c, &mut m, &[(VK_C, CTRL), (VK_F5, NONE)]), [Effect::Copy(r"C:\Programs\sync.exe".into()), Effect::Refresh]);
    m.apps[2].exe = "Registry".into();
    assert_eq!(keys(&mut c, &mut m, &[(VK_C, CTRL)]), [], "a bare name is no path");
}

#[test]
fn sorting_twice_turns_the_order_around_and_numbers_start_with_the_largest() {
    let (mut c, mut m) = (Control::default(), model());
    c.apply(&mut m, &Act::Sort(Column::Cpu), (0.0, 0.0));
    assert_eq!((m.order.by, m.order.up), (Column::Cpu, false));
    c.apply(&mut m, &Act::Sort(Column::Cpu), (0.0, 0.0));
    assert!(m.order.up);
    c.apply(&mut m, &Act::Sort(Column::Name), (0.0, 0.0));
    assert_eq!((m.order.by, m.order.up), (Column::Name, true));
}

#[test]
fn a_process_that_ended_leaves_its_app_picked() {
    let mut m = model();
    open_paint(&mut m);
    m.pick = Some(Pick::Proc(Instance { pid: 21, started: 21 }));
    let old = m.apps.clone();
    m.apps[1].procs.remove(1);
    m.lines.remove(4);
    keep_pick(&mut m, &old);
    assert_eq!(m.pick, Some(Pick::App("paint".into())));
    m.pick = Some(Pick::App("gone".into()));
    keep_pick(&mut m, &old);
    assert_eq!(m.pick, None);
}

#[test]
fn a_notch_glides_and_a_touchpad_follows_the_fingers() {
    let (mut c, mut m) = (Control::default(), model());
    open_paint(&mut m);
    m.lines.extend((0..20).map(|_| Line::App(0)));
    let p = page(&m, 0..0);
    c.wheel(&mut m, &p, 90.0, false);
    assert_eq!((m.scroll, c.to), (0.0, 90.0));
    let mut frames = 0;
    while c.glide(&mut m, &p, 1.0 / 60.0) {
        frames += 1;
        assert!(m.scroll <= 90.0);
    }
    assert!((5..40).contains(&frames), "{frames} frames");
    assert_eq!(m.scroll, 90.0);
    c.wheel(&mut m, &p, 3.0, true);
    assert_eq!(m.scroll, 93.0, "at once");
    c.wheel(&mut m, &p, -500.0, false);
    assert_eq!(c.to, 0.0, "not above the top");
    c.wheel(&mut m, &p, 1e5, true);
    assert_eq!(m.scroll, most(&p), "nor below the end");
    keys(&mut c, &mut m, &[(VK_PRIOR, NONE)]);
    assert_eq!(c.to, most(&p) - 300.0, "a page is as high as the list");
}

#[test]
fn the_thumb_can_be_dragged_and_the_track_pages() {
    let (mut c, mut m) = (Control::default(), model());
    m.lines.extend((0..35).map(|_| Line::App(0)));
    let p = page(&m, 0..0);
    let (body, all) = p.body.unwrap();
    let t = thumb(body, all, 0.0).unwrap();
    assert!(c.press_bar(&mut m, &p, t.cx(), t.y + 5.0));
    assert!(c.drag_bar(&mut m, &p, body.bottom()));
    assert_eq!(m.scroll, most(&p));
    c.drag = None;
    assert!(c.press_bar(&mut m, &p, t.cx(), body.y + 1.0));
    assert_eq!(c.to, most(&p) - body.h);
    assert!(!c.press_bar(&mut m, &p, 300.0, 200.0), "the list itself is no bar");
    assert_eq!(thumb(body, body.h, 0.0), None, "nothing to scroll");
}

#[test]
fn a_row_picked_by_key_is_scrolled_into_sight() {
    let (mut c, mut m) = (Control::default(), model());
    m.apps.extend((0..30).map(|i| app(&format!("app{i}"), Group::Background, &[100 + i])));
    m.lines.extend((3..33).map(Line::App));
    m.pick = Some(Pick::App("app4".into()));
    let p = page(&m, 0..10);
    for _ in 0..8 {
        c.key(&mut m, &p, VK_DOWN.0, NONE);
    }
    let at = line_of(&m, m.pick.as_ref().unwrap()).unwrap();
    assert_eq!(at, 17);
    assert_eq!(c.to, (at + 1) as f32 * 30.0 - 300.0, "its bottom at the bottom of the list");
}

#[test]
fn the_window_comes_back_where_it_was_if_that_screen_is_there() {
    let left = Screen { work: (-1920, 0, 1920, 1040), dpi: 96, primary: false };
    let main = Screen { work: (0, 0, 2560, 1400), dpi: 144, primary: true };
    let was = Place { x: -1500, y: 100, w: 1000, h: 700, dpi: 96, maximized: true };
    assert_eq!(restore(Some(was), &[left, main]), was);
    let gone = restore(Some(was), &[main]);
    assert_eq!(gone, Place { x: (2560 - 1470) / 2, y: (1400 - 1020) / 2, w: 1470, h: 1020, dpi: 144, maximized: false }, "in the middle of the main screen");
    let bigger = restore(Some(Place { x: 100, y: 100, dpi: 96, ..was }), &[main]);
    assert_eq!((bigger.w, bigger.h, bigger.dpi), (1500, 1050, 144), "the same size to the eye");
    let off = restore(Some(Place { x: 2400, y: -20, w: 1000, h: 700, dpi: 144, maximized: false }), &[main]);
    assert_eq!((off.x, off.y), (2560 - 1000, 0), "pulled in where it hung over the edge");
    let small = restore(Some(Place { x: 100, y: 100, w: 300, h: 200, dpi: 144, maximized: false }), &[main]);
    assert_eq!((small.w, small.h), (960, 630), "never smaller than the least size");
    assert_eq!(restore(None, &[]).dpi, 96);
}

#[test]
fn where_the_window_was_is_kept_as_one_line() {
    let p = Place { x: -5, y: 7, w: 900, h: 600, dpi: 120, maximized: true };
    assert_eq!(Place::parse(&p.text()), Some(p));
    for bad in ["", "1 2 3", "1 2 0 4 96 0", "a b c d e f", "1 2 3 4 0 0"] {
        assert_eq!(Place::parse(bad), None, "{bad}");
    }
}

#[test]
fn windows_is_told_where_the_caption_and_its_maximise_button_are() {
    let m = model();
    let p = page(&m, 0..0);
    assert_eq!(edge(&p, 800.0, 750.0, 20.0, 6.0, false), Edge::Maximize);
    assert_eq!(edge(&p, 800.0, 400.0, 20.0, 6.0, false), Edge::Caption);
    assert_eq!(edge(&p, 800.0, 20.0, 20.0, 6.0, false), Edge::Client, "a button in the caption");
    assert_eq!(edge(&p, 800.0, 400.0, 2.0, 6.0, false), Edge::Top);
    assert_eq!(edge(&p, 800.0, 3.0, 2.0, 6.0, false), Edge::TopLeft);
    assert_eq!(edge(&p, 800.0, 798.0, 2.0, 6.0, false), Edge::TopRight);
    assert_eq!(edge(&p, 800.0, 400.0, 2.0, 6.0, true), Edge::Caption, "a maximised window has no edge to size");
    assert_eq!(edge(&p, 800.0, 400.0, 200.0, 6.0, false), Edge::Client);
}

#[test]
fn a_window_is_covered_only_where_nothing_of_it_shows() {
    let me = (0, 0, 100, 100);
    assert!(!covered(me, &[]));
    assert!(covered(me, &[(-10, -10, 200, 200)]));
    assert!(covered(me, &[(0, 0, 60, 100), (50, 0, 100, 100)]), "two together");
    assert!(!covered(me, &[(0, 0, 60, 100), (61, 0, 100, 100)]), "a gap of a pixel");
    assert!(!covered(me, &[(0, 0, 100, 99)]));
    assert!(covered((5, 5, 5, 9), &[]), "nothing to see");
}

#[test]
fn history_keeps_a_minute() {
    let mut h = History::default();
    let s = smooth_platform::stats::Stats { cpu: 0.5, mem_used: 1, mem_total: 4, ..Default::default() };
    (0..70).for_each(|_| record(&mut h, &s));
    assert_eq!((h.cpu.len(), h.memory.back().copied()), (60, Some(0.25)));
}
