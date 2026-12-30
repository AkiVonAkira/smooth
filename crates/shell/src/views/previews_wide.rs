//! Previews of windows wider than 16:9 are as wide as the window asks for, at the height they all have.
use super::widgets::PREVIEW;
use crate::state::*;
use crate::ui::Ctx;
use smooth_core::{rect, Rect};
use smooth_platform::util::hwnd;
use smooth_platform::wins::Win;
use windows::Win32::Graphics::Dwm::*;

/// What a card has around its picture, and what lies between two cards.
const AROUND: (f32, f32) = (16.0, 42.0);
const GAP: f32 = 6.0;
const ORDINARY: f32 = 16.0 / 9.0;
/// The widest screens there are. A window that is only a strip gets no wider card than one that fills such a screen.
const WIDEST: f32 = 32.0 / 9.0;

/// Ask how large the pictures in the open panel are. `ours`: any window of this program, which the window manager wants to know.
pub fn look(st: &mut State, panel: Option<&What>, ours: Option<isize>) {
    let (Some(What::Windows(id)), Some(ours)) = (panel, ours) else { return };
    st.shapes = st.wins.iter().filter(|w| st.owner.get(&w.hwnd) == Some(id)).filter_map(|w| Some((w.hwnd, measure(ours, w.hwnd)?))).collect();
}
/// The same size that the live picture is fitted by, also for a minimized window.
fn measure(ours: isize, window: isize) -> Option<(f32, f32)> {
    unsafe {
        let t = DwmRegisterThumbnail(hwnd(ours), hwnd(window)).ok()?;
        let size = DwmQueryThumbnailSourceSize(t);
        let _ = DwmUnregisterThumbnail(t);
        size.ok().filter(|s| s.cx > 0 && s.cy > 0).map(|s| (s.cx as f32, s.cy as f32))
    }
}

/// How wide the card of a window would like to be.
fn wish(st: &State, w: &Win) -> f32 {
    let shape = st.shapes.get(&w.hwnd).map_or(ORDINARY, |(w, h)| w / h);
    if shape <= ORDINARY {
        return PREVIEW.0;
    }
    ((PREVIEW.1 - AROUND.1) * shape.min(WIDEST) + AROUND.0).round().max(PREVIEW.0)
}
/// Where each card begins in its row, and how wide it is. `most`: how many stand next to each other.
pub fn cards(st: &State, ctx: Ctx, list: &[&Win], most: usize) -> Vec<(f32, f32)> {
    let bar = if st.cfg.bar.edge.upright() { crate::layout::strip(st) } else { 0.0 };
    let mut all = vec![];
    for row in list.chunks(most) {
        let wishes: Vec<f32> = row.iter().map(|w| wish(st, w)).collect();
        // The wide ones share what the others leave of the screen.
        let wide = wishes.iter().filter(|w| **w > PREVIEW.0).count();
        let room = ctx.w - bar - 36.0 - (row.len() - wide) as f32 * (PREVIEW.0 + GAP);
        let limit = (room / wide.max(1) as f32 - GAP).floor().max(PREVIEW.0);
        let mut x = 0.0;
        for w in wishes {
            all.push((x, w.min(limit)));
            x += w.min(limit) + GAP;
        }
    }
    all
}
/// The width of the longest row.
pub fn across(st: &State, ctx: Ctx, id: &str, most: usize) -> f32 {
    cards(st, ctx, &st.windows_on(id, ctx.monitor), most).iter().map(|(x, w)| x + w + GAP).fold(PREVIEW.0 + GAP, f32::max)
}

/// The part of its place that the picture of a window fills, for drawings without a window manager.
pub fn filled(st: &State, window: isize, at: Rect) -> Rect {
    let Some((w, h)) = st.shapes.get(&window) else { return at };
    let k = (at.w / w).min(at.h / h).min(1.0);
    let (w, h) = (w * k, h * k);
    rect(at.x + (at.w - w) / 2.0, at.y + (at.h - h) / 2.0, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Easel;
    use crate::views::widgets;
    use smooth_core::config::Edge;

    const SCREEN: Ctx = Ctx { apps: 10, monitor: 1, w: 3440.0, h: 1440.0 };
    const ULTRAWIDE: (f32, f32) = (3440.0, 1440.0);

    /// An app with windows of these sizes.
    fn app(shapes: &[(f32, f32)]) -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        for (hwnd, shape) in (1..).zip(shapes) {
            st.owner.insert(hwnd, "a".into());
            st.wins.push(Win { hwnd, title: "x".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
            st.shapes.insert(hwnd, *shape);
        }
        st
    }
    fn panel(st: &State, ctx: Ctx) -> (f32, f32) {
        widgets::size(st, ctx, &What::Windows("a".into()))
    }

    #[test]
    fn only_a_window_wider_than_usual_gets_a_wider_card() {
        let usual = (PREVIEW.0 + 26.0, PREVIEW.1 + 26.0);
        let mut unknown = app(&[ULTRAWIDE]);
        unknown.shapes.clear();
        assert_eq!(panel(&unknown, SCREEN), usual);
        for shape in [(1920.0, 1080.0), (1280.0, 1024.0), (1080.0, 1920.0)] {
            assert_eq!(panel(&app(&[shape]), SCREEN), usual, "{shape:?}");
        }
        let (w, h) = panel(&app(&[ULTRAWIDE]), SCREEN);
        assert!(w > usual.0 && h == usual.1, "{w} x {h}");
        assert_eq!(panel(&app(&[(3000.0, 100.0)]), SCREEN), panel(&app(&[(5120.0, 1440.0)]), SCREEN), "a strip");
    }

    #[test]
    fn an_ultrawide_window_fills_its_place_and_neighbours_stay_apart() {
        let st = app(&[ULTRAWIDE, (1920.0, 1080.0), ULTRAWIDE]);
        let what = What::Windows("a".into());
        let size = panel(&st, SCREEN);
        let out = Easel::new().draw(&st, SCREEN, size, |ui| widgets::draw(ui, &what));
        let (window, at) = out.thumbs[0];
        let q = filled(&st, window, at);
        assert!(at.w - q.w < 1.0 && at.h - q.h < 1.0, "{q:?} in {at:?}");
        let cards: Vec<_> = out.spots.iter().filter(|s| matches!(s.act, Act::Window(_))).map(|s| s.r).collect();
        assert_eq!(cards.len(), 3);
        assert_eq!(cards[1].w, PREVIEW.0);
        assert!(cards.windows(2).all(|c| c[0].right() < c[1].x) && cards[2].right() < size.0);
    }

    #[test]
    fn wide_cards_never_leave_the_screen() {
        for (n, w) in [(1, 400.0), (2, 600.0), (3, 1000.0), (4, 1280.0), (6, 1280.0)] {
            let ctx = Ctx { w, ..SCREEN };
            for edge in [Edge::Bottom, Edge::Left] {
                let mut st = app(&vec![(5120.0, 1440.0); n]);
                st.cfg.bar.edge = edge;
                let wide = panel(&st, ctx);
                let icon = rect(12.0, 700.0, 38.0, 38.0);
                assert!(wide.0 <= w - 16.0, "{n} on {w}: {}", wide.0);
                assert!(edge == Edge::Bottom || crate::layout::above(&st, ctx, icon, wide, 10.0).x >= icon.right(), "{n} on {w}");
                st.shapes.clear();
                let usual = panel(&st, ctx);
                assert!(wide.0 > usual.0 && wide.1 == usual.1, "{n} on {w}: {wide:?}, usually {usual:?}");
            }
        }
    }
}
