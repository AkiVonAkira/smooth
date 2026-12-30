use crate::state::State;
use crate::surface::PRESSED;
use crate::ui::Out;
use smooth_compose::Painter;
use std::cell::RefCell;

thread_local!(static ON: RefCell<Vec<(String, f32)>> = const { RefCell::new(vec![]) });

pub fn ask(args: &[String]) {
    let named = |a: &String, key, by| Some((a.strip_prefix(key)?.to_lowercase(), by));
    ON.set(args.iter().filter_map(|a| named(a, "hover=", 0.0).or_else(|| named(a, "press=", PRESSED))).collect());
}
pub fn light(p: &Painter, st: &State, out: &Out) {
    ON.with_borrow(|on| {
        for s in &out.spots {
            let label = s.label.to_lowercase();
            let Some((_, by)) = on.iter().find(|(n, _)| s.glow.is_some() && (n == "all" || label.starts_with(n.as_str()))) else { continue };
            let (r, q) = (s.r.inset(*by, *by), s.corner(*by));
            match st.pal.edge {
                Some(_) => p.stroke(r, q, 2.0, st.pal.accent),
                None => p.fill(r, q, st.pal.glow),
            }
        }
    });
}
