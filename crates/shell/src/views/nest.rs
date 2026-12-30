//! One rule for the corners of whatever lies inside something else: the outer radius minus the gap between them.
use crate::state::State;
use smooth_core::{rect, Rect};
use std::cell::RefCell;

const LEAST: f32 = 3.0;
/// From this gap on two shapes are not seen as one inside the other, and the inner one keeps its own corners.
const FAR: f32 = 12.0;
/// The same for a control on a card, which stands beside others that are not at its corner.
const APART: f32 = 8.0;

pub fn inner(outer: f32, gap: f32) -> f32 {
    (outer - gap).max(LEAST.min(outer))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    r: Rect,
    radius: f32,
}
impl Shape {
    /// How far `r` is from the nearest side and from the nearest end, unless it sticks out.
    fn gaps(&self, r: Rect) -> Option<(f32, f32)> {
        let x = (r.x - self.r.x).min(self.r.right() - r.right());
        let y = (r.y - self.r.y).min(self.r.bottom() - r.bottom());
        (x > -0.01 && y > -0.01).then_some((x.max(0.0), y.max(0.0)))
    }
}

#[derive(Default)]
pub struct Nest {
    round: f32,
    glass: Option<Shape>,
    shapes: RefCell<Vec<Shape>>,
}
impl Nest {
    pub fn new(st: &State) -> Self {
        Nest { round: st.cfg.look.corners / 100.0, ..Default::default() }
    }
    pub fn glass(&mut self, r: Rect, radius: f32) {
        self.glass = Some(Shape { r, radius });
    }
    /// The glass as a list at `at` sees it. Only its sides count, since the list scrolls.
    pub fn beside(&self, at: Rect) -> Option<Shape> {
        self.glass.map(|g| Shape { r: rect(g.r.x - at.x, -1e6, g.r.w, 2e6), ..g })
    }
    pub fn within(&mut self, glass: Option<Shape>) {
        self.glass = glass;
    }
    pub fn put(&self, r: Rect, radius: f32) -> f32 {
        // What covers all of the glass is the glass.
        if self.glass.is_none_or(|g| g.r != r) {
            self.shapes.borrow_mut().push(Shape { r, radius });
        }
        radius
    }
    /// The radius of `r`. `own`: what it has when it is far from everything and corners are fully round.
    pub fn fit(&self, r: Rect, own: f32) -> f32 {
        let shapes = self.shapes.borrow();
        let around = shapes.iter().filter_map(|s| Some((s, s.gaps(r)?))).min_by(|a, b| (a.0.r.w * a.0.r.h).total_cmp(&(b.0.r.w * b.0.r.h)));
        // Along the edge of the glass things stand in a row, and all of them look like those at its ends. On a card there
        // are single controls, which have to be near both sides of a corner to be seen with it.
        let near = match around {
            Some((s, (x, y))) => Some((s.radius, x.max(y), APART)),
            None => self.glass.and_then(|g| Some((g.radius, g.gaps(r).map(|(x, y)| x.min(y))?, FAR))),
        };
        let q = match near {
            Some((outer, gap, far)) if gap < far => inner(outer, gap),
            _ => own * self.round,
        };
        q.min(r.w / 2.0).min(r.h / 2.0)
    }
}

/// The live picture of a window on its card. The compositor rounds it, so it is the same for all.
pub fn picture(st: &State) -> f32 {
    inner(16.0 * st.cfg.look.corners / 100.0, 7.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::state;

    fn nest(corners: f32) -> Nest {
        let mut st = state();
        st.cfg.look.corners = corners;
        Nest::new(&st)
    }
    fn island(corners: f32, r: Rect, own: f32) -> f32 {
        let mut n = nest(corners);
        n.glass(rect(0.0, 0.0, 400.0, 40.0), 20.0 * corners / 100.0);
        n.fit(r, own)
    }

    #[test]
    fn the_gap_is_taken_off() {
        assert_eq!([inner(20.0, 4.0), inner(10.0, 4.0), inner(18.0, 0.0)], [16.0, 6.0, 18.0]);
    }
    #[test]
    fn a_corner_never_gets_sharper_than_the_least_unless_the_outer_one_is() {
        assert_eq!([inner(10.0, 9.0), inner(2.0, 1.0), inner(0.0, 4.0)], [LEAST, 2.0, 0.0]);
    }
    #[test]
    fn square_half_and_round_islands() {
        let start = rect(3.0, 3.0, 38.0, 34.0);
        assert_eq!([0.0, 50.0, 100.0].map(|c| island(c, start, 11.0)), [0.0, 7.0, 17.0]);
        assert_eq!(island(50.0, start.offset(170.0, 0.0), 11.0), 7.0);
    }
    #[test]
    fn at_a_round_end_it_shares_the_centre_of_the_curve() {
        for (corners, outer) in [(50.0, 10.0), (100.0, 20.0)] {
            let r = rect(4.0, 4.0, 60.0, 32.0);
            let q = island(corners, r, 11.0);
            assert_eq!((r.x + q, r.y + q), (outer, outer));
        }
    }
    #[test]
    fn far_from_the_edge_it_keeps_its_own() {
        for (corners, q) in [(0.0, 0.0), (50.0, 8.5), (100.0, 17.0)] {
            let mut n = nest(corners);
            n.glass(rect(0.0, 0.0, 400.0, 600.0), 28.0 * corners / 100.0);
            assert_eq!(n.fit(rect(16.0, 16.0, 180.0, 60.0), 17.0), q);
        }
    }
    #[test]
    fn a_highlight_is_as_round_as_the_card_it_covers() {
        let n = nest(50.0);
        let card = rect(20.0, 20.0, 300.0, 56.0);
        n.put(card, n.fit(card, 14.0));
        assert_eq!(n.fit(card, 17.0), 7.0);
        assert_eq!(n.fit(rect(204.0, 32.0, 100.0, 32.0), 14.0), 7.0);
        assert_eq!(n.fit(rect(294.0, 24.0, 22.0, 22.0), 11.0), 3.0);
        assert_eq!(n.fit(rect(210.0, 30.0, 100.0, 36.0), 14.0), 7.0);
    }
    #[test]
    fn rows_of_a_list_are_beside_the_glass() {
        let mut n = nest(100.0);
        n.glass(rect(0.0, 0.0, 200.0, 300.0), 18.0);
        let mut list = nest(100.0);
        list.within(n.beside(rect(7.0, 7.0, 186.0, 286.0)));
        assert_eq!(list.fit(rect(0.0, 900.0, 186.0, 34.0), 14.0), 11.0);
    }
}
