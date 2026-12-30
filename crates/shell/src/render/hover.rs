use crate::state::State;
use crate::ui::Out;
use smooth_compose::Painter;
use std::cell::RefCell;

thread_local!(static ON: RefCell<Vec<String>> = const { RefCell::new(vec![]) });

pub fn ask(args: &[String]) {
    ON.set(args.iter().filter_map(|a| a.strip_prefix("hover=")).map(str::to_lowercase).collect());
}
pub fn light(p: &Painter, st: &State, out: &Out) {
    ON.with_borrow(|on| {
        for s in &out.spots {
            let label = s.label.to_lowercase();
            let Some(q) = s.glow.filter(|_| on.iter().any(|n| n == "all" || label.starts_with(n.as_str()))) else { continue };
            match st.pal.edge {
                Some(_) => p.stroke(s.r, q, 2.0, st.pal.accent),
                None => p.fill(s.r, q, st.pal.glow),
            }
        }
    });
}
