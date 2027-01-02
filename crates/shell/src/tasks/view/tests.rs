use super::*;
use windows::Win32::System::WinRT::*;

const ALL: [&str; 14] = [
    "tasks-admin",
    "tasks-locked",
    "tasks-tip",
    "tasks-guarded",
    "tasks",
    "tasks-performance",
    "tasks-gpu",
    "tasks-startup",
    "tasks-menu",
    "tasks-ask",
    "tasks-search",
    "tasks-nothing",
    "tasks-wait",
    "tasks-least",
];

/// Paints out of sight, as `--render` does.
fn page(name: &str, (w, h): (f32, f32), rtl: bool) -> Page {
    static STAYS: std::sync::Once = std::sync::Once::new();
    STAYS.call_once(|| {
        let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    });
    let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
    let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
    let gfx = smooth_compose::Gfx::new().unwrap();
    let mut m = demo(name);
    m.rtl = rtl;
    let mut out = None;
    gfx.offscreen(w as u32, h as u32, 1.0, |p| out = Some(draw(p, &m))).unwrap();
    out.unwrap()
}
fn inside(a: Rect, b: Rect) -> bool {
    a.x >= b.x - 0.01 && a.y >= b.y - 0.01 && a.right() <= b.right() + 0.01 && a.bottom() <= b.bottom() + 0.01
}

#[test]
fn hits_stay_on_the_page_and_apart_at_the_least_size() {
    let all = rect(0.0, 0.0, LEAST.0, LEAST.1);
    for name in ALL {
        for rtl in [false, true] {
            let page = page(name, LEAST, rtl);
            assert!(!page.hits.is_empty(), "{name}");
            for h in &page.hits {
                assert!(inside(h.r, all), "{name}: {} at {:?} leaves the page", h.label, h.r);
                assert!(!h.label.trim().is_empty(), "{name}: {:?} has no label", h.act);
            }
            // Two that overlap are one inside the other: an arrow on its row, a menu on what it closes.
            for (i, a) in page.hits.iter().enumerate() {
                // The button in a note lies on top of the page.
                for b in page.hits[i + 1..].iter().filter(|b| b.act != Act::ElevateNote) {
                    if within(a.r, b.r).is_some() {
                        assert!(inside(a.r, b.r) || inside(b.r, a.r), "{name}: {} {:?} and {} {:?} cover each other", a.label, a.r, b.label, b.r);
                    }
                }
            }
        }
    }
}

#[test]
fn what_is_under_a_menu_or_a_question_cannot_be_hit() {
    let menu = page("tasks-menu", SIZE, false);
    assert_eq!(menu.hits[0].act, Act::Dismiss, "a click beside the menu closes it");
    assert!(menu.hits[1..].iter().all(|h| matches!(h.act, Act::End | Act::EndNow(_) | Act::Efficiency(_) | Act::ShowFile(_) | Act::CopyPath(_))));
    let ask = page("tasks-ask", SIZE, false);
    let acts: Vec<_> = ask.hits.iter().map(|h| &h.act).collect();
    assert_eq!(acts, [&Act::EndNow(Pick::App("lumen".into())), &Act::Dismiss], "only the answers");
}

#[test]
fn the_rights_are_offered_where_they_are_missing_and_only_then() {
    let offers = |name: &str, size| page(name, size, false).hits.iter().filter(|h| matches!(h.act, Act::Elevate | Act::ElevateNote)).count();
    for size in [SIZE, LEAST] {
        let notes = page("tasks-locked", size, false).hits.iter().filter(|h| h.act == Act::ElevateNote).count();
        assert_eq!(notes, 1, "the one in the note is another one, or Tab passes it by");
        assert_eq!((offers("tasks", size), offers("tasks-performance", size), offers("tasks-startup", size)), (1, 1, 1), "on every page");
        assert_eq!((offers("tasks-locked", size), offers("tasks-guarded", size)), (2, 1), "in the note, and in the menu");
        assert_eq!((offers("tasks-admin", size), offers("tasks-menu", size)), (0, 0), "nothing is missing");
    }
}

#[test]
fn columns_line_up_and_the_least_important_go_first() {
    for w in [LEAST.0, 760.0, SIZE.0, 1400.0] {
        let page = page("tasks", (w, SIZE.1), false);
        let heads: Vec<(Column, Rect)> = page.hits.iter().filter_map(|h| if let Act::Sort(c) = h.act { Some((c, h.r)) } else { None }).collect();
        let lw = w - LEFT - PAD - 10.0;
        let cols = list::columns(lw);
        assert_eq!(heads.len(), cols.len());
        for ((c, r), (col, x, cw)) in heads.iter().zip(&cols) {
            assert_eq!((*c, r.x, r.w), (*col, LEFT + x, *cw), "the header stands over its cells at {w}");
        }
        assert!(heads.windows(2).all(|p| (p[0].1.right() - p[1].1.x).abs() < 0.01), "no gaps between columns at {w}");
        assert!((heads.last().unwrap().1.right() - (LEFT + lw)).abs() < 0.01);
        assert!(cols[0].2 >= 200.0, "the name keeps its room at {w}");
        // Every row is as wide as the header.
        for h in page.hits.iter().filter(|h| matches!(h.act, Act::Pick(_))) {
            assert_eq!((h.r.x, h.r.w), (LEFT, lw));
        }
    }
    let shown = |w: f32| list::columns(w).iter().map(|c| c.0).collect::<Vec<_>>();
    assert_eq!(shown(900.0), [Column::Name, Column::Status, Column::Cpu, Column::Memory, Column::Io, Column::Gpu, Column::Pid]);
    assert!(!shown(LEAST.0 - LEFT - PAD - 10.0).contains(&Column::Pid), "the number goes first");
    assert!(shown(LEAST.0 - LEFT - PAD - 10.0).contains(&Column::Cpu) && shown(LEAST.0).contains(&Column::Memory));
}

#[test]
fn the_question_tells_what_stays_and_what_belongs_to_windows() {
    assert_eq!(over::asks(13, 13, false), "All 13 of its processes end with it. What is not saved in them is lost.");
    let services = over::asks(8, 69, true);
    assert!(services.starts_with("8 of its 69 processes end.") && services.contains("Windows may not work"), "{services}");
}
