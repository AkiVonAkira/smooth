use super::*;
use smooth_core::usage::pools::Style;

/// What the panel looks like. How the accounts of a card are put together only matters where there are cards.
pub fn panel(l: &mut List) {
    let ai = &l.ui.st.cfg.ai;
    let ways = [("All accounts together", Style::Pooled), ("A card for each account", Style::Cards)];
    let ways = ways.map(|(name, style)| (name, ai.style == style, Rc::new(move |c: &mut Config| c.ai.style = style) as Change));
    l.pick(tr("In the panel"), "", &ways);
    if ai.style == Style::Cards {
        l.toggle(tr("Accounts of one service together"), tr("In short lines, for those who have many"), ai.grouped, |c| c.ai.grouped ^= true);
    }
}
