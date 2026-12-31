//! The panel of the AI limits as T3 Code draws them under Usage, Limits: a card for each service and in it a bar for each limit, in which every
//! account has its part. The numbers come from `usage::pools`.
use super::bar::utc;
use super::marks;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Count, Showing};
use smooth_core::i18n::{percent, span, tr};
use smooth_core::layout::{move_item, reorder};
use smooth_core::usage::pools::*;
use smooth_core::{rect, Rect};

const WIDTH: f32 = 456.0;
const GAP: f32 = 10.0;
/// Above and below what is in a card, and beside it.
const PAD: (f32, f32) = (15.0, 11.0);
const HEAD: f32 = 26.0;
/// The words of a limit, its bar, and the space in front of both.
const WORDS: f32 = 19.0;
const BAR: f32 = 24.0;
const ROW: f32 = 9.0 + WORDS + 3.0 + BAR;
const LINE: f32 = 22.0;
pub(super) const ROUND: f32 = 7.0;
/// How large a dot of what comes back is.
pub(super) const DOT: f32 = 2.0;
/// The picture of an account, in the first line and on a bar.
const FACE: f32 = 24.0;
const SMALL: f32 = 19.0;
/// How narrow a part of a bar may be and still say how much it is, and whose.
const NUMBER: f32 = 40.0;
const BOTH: f32 = 66.0;
/// Beside the words of an offer, both sides together, and between two offers.
const CHIP: f32 = 14.0;
const BESIDE: f32 = 5.0;

pub fn on(st: &State) -> bool {
    st.cfg.ai.style == Style::Pooled
}
pub fn width(st: &State) -> f32 {
    if on(st) {
        WIDTH
    } else {
        404.0
    }
}
fn all(st: &State) -> Vec<Pool> {
    let mut all = st.found.pools.pools(|id| st.cfg.ai.accounts.get(id) == Some(&Showing::Hidden), utc(st));
    in_order(&mut all, st.limits_drag.as_ref().map_or(&st.cfg.ai.order, |d| &d.order));
    all
}

/// A card on the pointer. The settings change when it is let go.
pub struct Held {
    driver: String,
    /// How far below its upper edge it is held, and where that edge is.
    grip: f32,
    top: f32,
    /// All services as they stand now.
    order: Vec<String>,
}
/// The service a place in the panel is the head of.
pub fn head_of(spot: &Spot) -> Option<&String> {
    match &spot.alt {
        Act::Open(What::Menu(Menu::LimitsCard(driver))) => Some(driver),
        _ => None,
    }
}
/// Takes the card of a service at that height of the list.
pub fn take(st: &mut State, driver: &str, y: f32) {
    let (now, pools) = (utc(st), all(st));
    let Some(i) = pools.iter().position(|p| p.driver == driver) else { return };
    let top = pools[..i].iter().map(|p| card_height(p, now) + GAP).sum();
    st.limits_drag = Some(Held { driver: driver.into(), grip: y - top, top, order: pools.into_iter().map(|p| p.driver).collect() });
}
/// Moves it there, and the others make room.
pub fn drag(st: &mut State, y: f32) {
    let (now, mut pools) = (utc(st), all(st));
    let Some(d) = &mut st.limits_drag else { return };
    d.top = y - d.grip;
    let Some(from) = pools.iter().position(|p| p.driver == d.driver) else { return };
    let mut above = 0.0;
    let passed = pools.iter().filter(|p| p.driver != d.driver).take_while(|p| {
        let h = card_height(p, now);
        above += h + GAP;
        above - GAP - h / 2.0 < d.top
    });
    let to = passed.count();
    move_item(&mut pools, from, to);
    d.order = pools.into_iter().map(|p| p.driver).collect();
}
/// The new order for the settings.
pub fn drop(st: &mut State) -> Option<Vec<String>> {
    Some(reorder(&st.cfg.ai.order, &st.limits_drag.take()?.order))
}
/// For pictures: a card held that far from its place.
pub fn hold(st: &mut State, driver: &str, by: f32) {
    take(st, driver, 0.0);
    let y = st.limits_drag.as_ref().map_or(0.0, |_| by);
    drag(st, y);
}
/// The order after a card has changed places with the one above or below it, if there is one.
pub fn moved(st: &State, driver: &str, up: bool) -> Option<Vec<String>> {
    let mut order: Vec<String> = all(st).into_iter().map(|p| p.driver).collect();
    let from = order.iter().position(|d| d == driver)?;
    let to = if up { from.checked_sub(1)? } else { Some(from + 1).filter(|i| *i < order.len())? };
    order.swap(from, to);
    Some(reorder(&st.cfg.ai.order, &order))
}
/// What the menu of a card can do. `true`: upwards.
pub fn moves(st: &State, driver: &str) -> Vec<(bool, Act)> {
    let act = |up| Some((up, moved(st, driver, up).map(|order| Act::Set(std::rc::Rc::new(move |c| c.ai.order = order.clone())))?));
    [true, false].into_iter().filter_map(act).collect()
}
/// When nobody has heard of a service for a while.
fn old(p: &Pool, now: i64) -> Option<String> {
    let seen = p.accounts.iter().map(|a| a.seen).max()?;
    (now - seen > 1800).then(|| tr("Last seen {} ago").replace("{}", &span(now - seen)))
}
fn balances(p: &Pool) -> impl Iterator<Item = (usize, &smooth_core::usage::Money)> {
    p.accounts.iter().enumerate().filter_map(|(i, a)| Some((i, a.balance.as_ref()?)))
}
fn card_height(p: &Pool, now: i64) -> f32 {
    let lines = old(p, now).is_some() as usize + balances(p).count();
    PAD.1 * 2.0 + HEAD + p.windows.len() as f32 * ROW + lines as f32 * LINE
}
pub fn height(st: &State) -> f32 {
    let (now, pools) = (utc(st), all(st));
    let cards: f32 = pools.iter().map(|p| card_height(p, now) + GAP).sum();
    (cards + st.found.pools.notices(&pools).count() as f32 * LINE - GAP).max(0.0)
}
pub fn body(ui: &mut Ui) {
    let (st, now) = (ui.st, utc(ui.st));
    let mut a = ui.p.area();
    let pools = all(st);
    let mut held = None;
    let whole = a;
    for p in &pools {
        let r = a.cut_top(card_height(p, now));
        a.cut_top(GAP);
        match st.limits_drag.as_ref().filter(|d| d.driver == p.driver) {
            Some(d) => {
                ui.p.fill(r, ui.shape(r, 16.0), ui.c.track.alpha(ui.c.track.a * 0.5));
                held = Some((p, r, d.top));
            }
            None => card(ui, r, p, now, pools.len() > 1),
        }
    }
    let below = a;
    if let Some((p, r, top)) = held {
        let r = rect(r.x, whole.y + top.clamp(0.0, (below.y - GAP - whole.y - r.h).max(0.0)), r.w, r.h);
        let round = ui.shape(r, 16.0);
        for i in 1..=6 {
            let by = i as f32 * 1.5;
            ui.p.fill(rect(r.x - by, r.y - by + 3.0, r.w + 2.0 * by, r.h + 2.0 * by), round + by, Color::BLACK.alpha(0.05));
        }
        ui.p.fill(r, round, ui.c.solid.alpha(1.0));
        card(ui, r, p, now, true);
        ui.p.stroke(r, round, 1.0, ui.c.text.alpha(0.18));
    }
    for n in st.found.pools.notices(&pools) {
        ui.text(n, a.cut_top(LINE).inset(4.0, 0.0), 11.5, 400, ui.c.faint);
    }
}

/// The colours T3 Code has for them, or simply that of the text.
fn colour(c: &Palette, driver: &str) -> Color {
    match driver {
        "claudeAgent" => rgb(0xd97757),
        "antigravity" => rgb(0x8c7bd1),
        "cursor" => rgb(0x8b8b8b),
        "opencode" => rgb(0x5b9bbd),
        "pi" => rgb(0x4d9f8a),
        "githubCopilot" => rgb(0xbe62bb),
        "muse" => rgb(0x0866ff),
        _ => c.text.alpha(1.0),
    }
}
/// How long until then, rounded down as T3 Code does it, so that both say the same.
fn left(at: i64, now: i64) -> String {
    match at - now {
        ..=0 => span(0),
        s => span((s / 60).max(1) * 60),
    }
}

/// `moves`: there are others it can change places with.
fn card(ui: &mut Ui, r: Rect, p: &Pool, now: i64, moves: bool) {
    let c = ui.c;
    ui.card(r);
    if moves {
        let s = ui.spot(rect(r.x, r.y, r.w, PAD.1 + HEAD), label(&p.driver), 0.0, Act::None);
        s.glow = None;
        s.alt = Act::Open(What::Menu(Menu::LimitsCard(p.driver.clone())));
    }
    let mut a = r.inset(PAD.0, PAD.1);
    let standings = p.standings();
    head(ui, a.cut_top(HEAD), p, &standings, now);
    if let Some(t) = old(p, now) {
        ui.text(&t, a.cut_top(LINE), 11.5, 400, c.faint);
    }
    for (i, b) in balances(p) {
        let mut l = a.cut_top(LINE);
        ui.right(&b.text(), l.cut_right(110.0), 13.0, 600, if b.amount > 0.0 { c.text } else { c.bad });
        let name = p.accounts[i].name.as_deref().filter(|_| p.accounts.len() > 1);
        ui.text(name.unwrap_or(tr("Balance")), l, 13.0, 400, c.dim);
    }
    for w in &p.windows {
        a.cut_top(9.0);
        words(ui, a.cut_top(WORDS), w, now);
        a.cut_top(3.0);
        bar(ui, a.cut_top(BAR), p, w, now);
    }
}

/// The service, how its accounts are doing, and their pictures.
fn head(ui: &mut Ui, mut r: Rect, p: &Pool, standings: &[Standing], now: i64) {
    let (st, c) = (ui.st, ui.c);
    let name = label(&p.driver);
    logo(ui, r.cut_left(20.0).center(18.0, 18.0), &p.driver);
    r.cut_left(8.0);
    // Room for the name and a few words more comes first.
    let most = (((r.w - 230.0) / (FACE + 5.0)) as usize).max(1);
    let shown = if standings.len() > most { most - 1 } else { standings.len() };
    if shown < standings.len() {
        let t = format!("+{}", standings.len() - shown);
        let w = ui.p.measure(&t, 11.5, 600) + 2.0;
        ui.right(&t, r.cut_right(w), 11.5, 600, c.dim);
        r.cut_right(4.0);
    }
    for s in standings[..shown].iter().rev() {
        let account = &p.accounts[s.account];
        if let Some(n) = account.spare.filter(|n| *n > 0) {
            let n = n.to_string();
            let w = ui.p.measure(&n, 11.5, 600) + 1.0;
            ui.text(&n, r.cut_right(w), 11.5, 600, c.text);
            r.cut_right(2.0);
            ticket(ui, r.cut_right(13.0));
            r.cut_right(4.0);
        }
        face(ui, r.cut_right(FACE).center(FACE, FACE), account, s.left, s.left == Some(0));
        r.cut_right(5.0);
    }
    let w = ui.p.measure(name, 14.5, 600).min(r.w) + 8.0;
    ui.text(name, r.cut_left(w), 14.5, 600, c.text);
    if standings.len() > 1 {
        let usable = usable(standings);
        let n = format!("{usable}/{}", standings.len());
        let w = ui.p.measure(&n, 12.0, 600) + 4.0;
        ui.text(&n, r.cut_left(w), 12.0, 600, if usable == 0 { c.bad } else { c.text });
        let mut t = "usable".to_string();
        if let Some(at) = next_free(standings, now) {
            t += &format!(" · next in {}", left(at, now));
        }
        let w = ui.p.measure(&t, 12.0, 400) + 8.0;
        ui.text(&t, r.cut_left(w), 12.0, 400, c.dim);
    } else if let Some(t) = p.accounts.first().and_then(|a| plan_name(a).or(a.name.as_deref().filter(|n| *n != name))) {
        let w = ui.p.measure(t, 12.0, 400) + 8.0;
        ui.text(t, r.cut_left(w), 12.0, 400, c.dim);
    }
    offers(ui, r, &st.found.pools.promotions(&p.driver, now).collect::<Vec<_>>(), now);
}
/// More of a service for a while, one after the other. Without room for all of them, only how much more.
fn offers(ui: &mut Ui, mut r: Rect, all: &[&Promotion], now: i64) {
    let c = ui.c;
    let chips: Vec<_> = all
        .iter()
        .map(|o| {
            let (times, until) = (format!("{}×", o.multiplier), format!("for {}", left(o.ends, now)));
            let (a, b) = (ui.p.measure(&times, 11.5, 600) + 1.0, ui.p.measure(&until, 11.5, 400) + 1.0);
            (times, a, until, b)
        })
        .collect();
    let full = whole(&chips.iter().map(|x| x.1 + 3.0 + x.3 + CHIP).collect::<Vec<_>>(), r.w);
    for (times, a, until, b) in chips {
        let wide = if full { a + 3.0 + b + CHIP } else { a + CHIP };
        if wide > r.w {
            break;
        }
        let chip = r.cut_left(wide).center(wide, 18.0);
        ui.p.fill(chip, 5.0, c.accent.alpha(0.14));
        let mut t = chip.inset(CHIP / 2.0, 0.0);
        ui.text(&times, t.cut_left(a), 11.5, 600, c.accent);
        if full {
            t.cut_left(3.0);
            ui.text(&until, t, 11.5, 400, c.dim);
        }
        r.cut_left(BESIDE);
    }
}
/// Whether all of them fit next to each other.
fn whole(widths: &[f32], room: f32) -> bool {
    widths.iter().map(|w| w + BESIDE).sum::<f32>() - BESIDE <= room
}

/// How much is left of a limit, what it is called, whether it lasts, and what comes back when.
fn words(ui: &mut Ui, mut r: Rect, w: &Pooled, now: i64) {
    let (st, c) = (ui.st, ui.c);
    let used = st.cfg.ai.count == Count::Used;
    let f = w.fill(used, now);
    ui.text(&percent(f.percent), r.cut_left(44.0), 14.0, 600, if w.remaining == 0 { c.bad } else { c.text });
    let one = (w.members.len() == 1).then(|| &w.members[0].cap);
    let when = match (f.next, one.and_then(|o| o.resets_at)) {
        (Some(n), _) => {
            let t = left(n.at, now);
            let wide = ui.p.measure(&t, 12.0, 400).max(50.0) + 2.0;
            ui.right(&t, r.cut_right(wide), 12.0, 400, c.dim);
            let t = format!("+{}", percent(n.percent));
            let wide = ui.p.measure(&t, 12.0, 600) + 2.0;
            ui.right(&t, r.cut_right(wide), 12.0, 600, c.text);
            ui.p.icon(g::REFRESH, r.cut_right(15.0), 10.0, c.text);
            None
        }
        (None, Some(at)) if at > now => Some(tr("resets in {}").replace("{}", &left(at, now))),
        _ => None,
    };
    // Of a limit on spending the sum says more than the time.
    let sum = one.and_then(|o| Some(smooth_core::usage::Money { amount: o.worth.as_ref()?.amount * f.percent as f64 / 100.0, unit: o.worth.as_ref()?.unit.clone() }.text()));
    for t in [when, sum].into_iter().flatten() {
        let wide = ui.p.measure(&t, 12.0, 400) + 2.0;
        ui.right(&t, r.cut_right(wide), 12.0, 400, c.dim);
        r.cut_right(6.0);
    }
    let name = match w.label.as_str() {
        "Limit" => tr("Limit"),
        "Session" => tr("Session"),
        l => l,
    };
    let wide = ui.p.measure(name, 13.0, 400) + 1.0;
    ui.text(name, r.cut_left(wide.min(r.w - 20.0)), 13.0, 400, c.dim);
    r.cut_left(6.0);
    let icon = r.cut_left(14.0).center(14.0, 14.0);
    match w.pace {
        Some(pace) => trend(ui, icon, pace),
        _ if w.waits() => ui.p.icon(g::CLOCK, icon, 12.0, c.faint),
        _ => {}
    }
}

/// A stretch of a bar. The ends of the bar are round, wherever it begins and ends.
pub(super) fn piece(ui: &mut Ui, bar: Rect, from: f32, to: f32, col: Color) {
    ui.p.clip(rect(bar.x + from, bar.y, to - from, bar.h));
    ui.p.fill(bar, ROUND, col);
    ui.p.unclip();
}
fn bar(ui: &mut Ui, r: Rect, p: &Pool, w: &Pooled, now: i64) {
    let c = ui.c;
    let f = w.fill(ui.st.cfg.ai.count == Count::Used, now);
    let col = colour(&c, &p.driver);
    let wide = |percent: f64| (percent / 100.0) as f32 * r.w;
    ui.p.fill(r, ROUND, c.track);
    let mut x = 0.0;
    let mut places = vec![];
    for (i, s) in f.segments.iter().enumerate() {
        let to = (x + wide(s.width)).min(r.w);
        // A line between two accounts, as far as there is something of both.
        let end = if i + 1 < f.segments.len() && f.segments[i + 1].width > 0.0 { to - 1.5 } else { to };
        piece(ui, r, x, end.max(x), col.alpha(if i % 2 == 0 { 0.5 } else { 0.34 }));
        places.push((x, to));
        x = to;
    }
    if f.refill > 0.0 {
        dotted(ui, r, x + 1.0, (x + wide(f.refill)).min(r.w), col.alpha(0.45));
    }
    if let Some(at) = f.pace {
        let x = r.x + wide(at as f64).clamp(3.0, r.w - 3.0) - 1.0;
        ui.p.fill(rect(x, r.y, 2.0, r.h), 0.0, c.text.alpha(0.24));
        for y in [r.y, r.bottom() - 4.0] {
            ui.p.fill(rect(x, y, 2.0, 4.0), 0.0, c.text.alpha(0.95));
        }
    }
    // The last one with something left has room behind it.
    let last = f.segments.iter().rposition(|s| s.width > 0.0).or((f.segments.len() == 1).then_some(0));
    for (i, (s, (from, to))) in f.segments.iter().zip(places).enumerate() {
        let account = &p.accounts[s.account];
        let left = shown(s.left, ui.st.cfg.ai.count == Count::Used);
        let says = if s.unlimited { "No limit".into() } else { percent(left) };
        let text = ui.p.measure(&says, 12.0, 600) + 2.0;
        let mut a = rect(r.x + from, r.y, to - from, r.h);
        let need = SMALL + 11.0 + text;
        if a.w >= need.max(BOTH) {
            a.cut_left(3.0);
            face(ui, a.cut_left(SMALL).center(SMALL, SMALL), account, Some(s.left), false);
            a.cut_left(4.0);
            ui.text(&says, a, 12.0, 600, c.text);
        } else if Some(i) == last {
            let mut chip = rect(a.right() + 3.0, r.y, need - 1.0, r.h).center(need - 1.0, SMALL + 2.0);
            if chip.right() <= r.right() {
                ui.p.fill(chip, chip.h / 2.0, if c.dark { c.solid.alpha(0.72) } else { c.solid.alpha(0.8) });
                chip.cut_left(1.0);
                face(ui, chip.cut_left(SMALL).center(SMALL, SMALL), account, Some(s.left), false);
                chip.cut_left(4.0);
                ui.text(&says, chip, 12.0, 600, readable(&c, col));
            }
        } else if a.w >= NUMBER.max(text + 10.0) {
            ui.text(&says, a.inset(5.0, 0.0), 12.0, 600, c.text);
        }
    }
    if let Some(edge) = c.edge {
        ui.p.stroke(r, ROUND, 1.0, edge);
    }
}
/// The colour of a service as writing.
fn readable(c: &Palette, col: Color) -> Color {
    col.mix(c.text.alpha(1.0), if c.dark { 0.35 } else { 0.45 })
}
/// Whether a dot of T3 Code is there, in its 4 by 4 pattern, when `share` of all are.
pub(super) fn lit(x: usize, y: usize, share: f32) -> bool {
    const ORDER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    share > (ORDER[(y % 4) * 4 + x % 4] as f32 + 0.5) / 16.0
}
/// The dots between two places of a bar: many next to what is left, few where it ends. Each is where a run of them begins, its height and
/// how long the run is. Only whole ones that keep inside the round ends.
fn dots(w: f32, h: f32, from: f32, to: f32) -> Vec<(f32, f32, f32)> {
    let inside = |x: f32, y: f32| {
        let away = |v: f32, len: f32| (ROUND - v).max(v - (len - ROUND)).max(0.0);
        let (dx, dy) = (away(x, w), away(y, h));
        dx * dx + dy * dy <= ROUND * ROUND
    };
    let (first, end) = ((from / DOT).ceil() as usize, (to / DOT).floor().max(0.0) as usize);
    let mut runs: Vec<(f32, f32, f32)> = vec![];
    for row in 0..(h / DOT) as usize {
        let mut next = usize::MAX;
        for column in first..end {
            let (x, y) = (column as f32 * DOT, row as f32 * DOT);
            let along = ((column - first) as f32 + 0.5) / (end - first) as f32;
            let whole = [(x, y), (x + DOT, y), (x, y + DOT), (x + DOT, y + DOT)].iter().all(|c| inside(c.0, c.1));
            if !whole || !lit(column - first, row, 0.8 - 0.6 * along) {
                continue;
            }
            match runs.last_mut().filter(|_| next == column) {
                Some(run) => run.2 += DOT,
                None => runs.push((x, y, DOT)),
            }
            next = column + 1;
        }
    }
    runs
}
/// What comes back, in dots.
pub(super) fn dotted(ui: &Ui, bar: Rect, from: f32, to: f32, col: Color) {
    // Only the box of an outline is mirrored, not the points in it.
    let across = |x: f32| if ui.p.mirrored() { bar.w - x } else { x };
    let box_of = |(x, y, long): (f32, f32, f32)| vec![(across(x), y), (across(x + long), y), (across(x + long), y + DOT), (across(x), y + DOT)];
    ui.p.contours(&dots(bar.w, bar.h, from, to).into_iter().map(box_of).collect::<Vec<_>>(), bar, col);
}

/// The initials of an account, in a ring as full as what it has left.
fn face(ui: &Ui, r: Rect, a: &Account, left: Option<i32>, out: bool) {
    let c = &ui.c;
    // One that is out turns grey.
    let quiet = |col: Color| if out { Color::BLACK.mix(Color::WHITE, col.luminance().powf(0.45)).alpha(0.45) } else { col };
    let (width, radius) = (r.w * 0.1, r.w / 2.0);
    ui.p.circle(r.cx(), r.cy(), radius, c.solid.alpha(1.0));
    let track = c.solid.mix(c.text, 0.18).alpha(1.0);
    ui.p.ring(r.cx(), r.cy(), radius - width / 2.0, width, left.unwrap_or(0) as f32 / 100.0, quiet(colour(c, &a.driver)), track);
    let inner = radius - width - 0.6;
    match initials(a) {
        Some(t) => {
            let hue = tint(a) as f32;
            ui.p.circle(r.cx(), r.cy(), inner, quiet(oklch(0.85, 0.08, hue)));
            let ink = oklch(0.35, 0.1, hue);
            ui.center(&t, r, r.w * 0.38, 600, if out { ink.alpha(0.7) } else { ink });
        }
        None => logo(ui, r.center(inner * 1.3, inner * 1.3), &a.driver),
    }
}
/// The colours of accounts are given as lightness, chroma and hue.
fn oklch(l: f32, chroma: f32, hue: f32) -> Color {
    let (b, a) = hue.to_radians().sin_cos();
    let (a, b) = (a * chroma, b * chroma);
    let [l, m, s] = [l + 0.396_337_78 * a + 0.215_803_76 * b, l - 0.105_561_346 * a - 0.063_854_17 * b, l - 0.089_484_18 * a - 1.291_485_5 * b].map(|v| v * v * v);
    let linear = [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s];
    let [r, g, b] = linear.map(|v| if v <= 0.003_130_8 { 12.92 * v.max(0.0) } else { 1.055 * v.min(1.0).powf(1.0 / 2.4) - 0.055 });
    Color { r, g, b, a: 1.0 }
}

fn logo(ui: &Ui, r: Rect, driver: &str) {
    let name = label(driver);
    let app = ui.st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(name));
    if driver == "antigravity" {
        arch(ui, r);
    } else if marks::known(name).is_some() {
        marks::draw(ui.p, name, r, colour(&ui.c, driver));
    } else if let Some(a) = app {
        ui.picture(&IconRef::App(a.id.clone()), r);
    } else {
        letter(ui.p, &ui.c, name, r);
    }
}
/// An arch in the colours of the rainbow, for Antigravity.
fn arch(ui: &Ui, r: Rect) {
    const COLOURS: [u32; 6] = [0x3186ff, 0x2fa8c8, 0x4fbf67, 0xf5b52e, 0xf0642f, 0x5b74f0];
    let bow = |t: f32, foot: f32, top: f32| {
        // Steep at the feet and round above.
        let x = (t * 2.0 - 1.0) * foot;
        (0.5 + x, top + (1.0 - top) * (x.abs() / foot).powf(1.7))
    };
    for (i, col) in COLOURS.into_iter().enumerate() {
        let part = |k: usize| (i as f32 + k as f32 / 6.0) / COLOURS.len() as f32;
        let outer = (0..=6).map(|k| bow(part(k), 0.49, 0.08));
        let inner = (0..=6).rev().map(|k| bow(part(k), 0.34, 0.42));
        let points = outer.chain(inner).map(|(x, y)| (x * r.w, (y * 0.94) * r.h)).collect();
        ui.p.contours(&[points], r, rgb(col));
    }
}
/// A reset that can still be used.
fn ticket(ui: &Ui, r: Rect) {
    let (t, col) = (r.center(12.0, 8.5), ui.c.text);
    ui.p.stroke(t, 2.0, 1.2, col);
    for y in [2.2, 5.0] {
        ui.p.fill(rect(t.x + 6.8, t.y + y, 1.2, 1.5), 0.0, col);
    }
}

/// Lines from point to point as one outline.
fn line(points: &[(f32, f32)], width: f32) -> Vec<(f32, f32)> {
    let side = |s: f32| {
        let normal = |a: (f32, f32), b: (f32, f32)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy).max(1e-3);
            (-dy / len, dx / len)
        };
        (0..points.len()).map(move |i| {
            let before = (i > 0).then(|| normal(points[i - 1], points[i]));
            let after = (i + 1 < points.len()).then(|| normal(points[i], points[i + 1]));
            let (a, b) = (before.or(after).unwrap_or_default(), after.or(before).unwrap_or_default());
            let (x, y) = (a.0 + b.0, a.1 + b.1);
            let k = s * width / (x * x + y * y).max(0.5);
            (points[i].0 + x * k, points[i].1 + y * k)
        })
    };
    side(1.0).chain(side(-1.0).collect::<Vec<_>>().into_iter().rev()).collect()
}
/// Whether things go too fast, slowly enough, or just right. The outlines are those of Lucide (lucide.dev, ISC), on a grid of 24.
fn trend(ui: &Ui, r: Rect, pace: Pace) {
    let (k, col) = (r.w / 24.0, ui.c.dim);
    let draw = |points: &[(f32, f32)]| {
        let at = |p: &(f32, f32)| (p.0 * k, if pace == Pace::Under { 24.0 - p.1 } else { p.1 } * k);
        ui.p.contours(&[line(&points.iter().map(at).collect::<Vec<_>>(), 1.3)], r, col);
    };
    if pace == Pace::On {
        for (from, to) in [(0.0, 0.33), (0.67, 1.0)] {
            ui.p.arc(r.cx(), r.y + 14.0 * k, 10.0 * k, 1.3, from, to, col);
        }
        return draw(&[(12.0, 14.0), (16.0, 10.0)]);
    }
    draw(&[(2.0, 17.0), (8.5, 10.5), (13.5, 15.5), (22.0, 7.0)]);
    draw(&[(16.0, 7.0), (22.0, 7.0), (22.0, 13.0)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};

    #[test]
    fn colours_are_turned_into_those_of_the_screen() {
        // What a browser makes of oklch(0.85 0.08 298) and oklch(0.35 0.1 10).
        for (ours, theirs) in [(oklch(1.0, 0.0, 0.0), "#ffffff"), (oklch(0.627_955, 0.257_683, 29.234), "#ff0000"), (oklch(0.866_44, 0.294_827, 142.495), "#00ff00")] {
            let near = Color::parse(theirs).unwrap();
            assert!((ours.r - near.r).abs() < 0.01 && (ours.g - near.g).abs() < 0.01 && (ours.b - near.b).abs() < 0.01, "{} is not {theirs}", ours.hex());
        }
    }
    #[test]
    fn a_source_of_ones_own_has_the_colours_of_its_services() {
        let mut st = state();
        crate::t3limits::demo(&mut st, false, false, true);
        let pools = all(&st);
        let plain = colour(&st.pal, "");
        let grey: Vec<_> = pools.iter().filter(|p| p.driver != "codex" && colour(&st.pal, &p.driver) == plain).map(|p| label(&p.driver)).collect();
        assert_eq!((pools.len(), grey), (4, vec!["Printer"]));
        assert!(pools[..3].iter().all(|p| p.driver == "antigravity" || marks::known(label(&p.driver)).is_some()));
    }
    #[test]
    fn dots_keep_to_their_part_of_the_bar_and_thin_out() {
        let (from, to) = (181.0, 330.0);
        let all = dots(400.0, BAR, from, to);
        assert!(all.iter().all(|d| d.0 >= from && d.0 + d.2 <= to), "whole ones only");
        let between = |a: f32, b: f32| all.iter().map(|d| ((d.0 + d.2).min(b) - d.0.max(a)).max(0.0) * DOT).sum::<f32>() / ((b - a) * BAR);
        let (begin, middle, end) = (between(182.0, 214.0), between(240.0, 272.0), between(298.0, 330.0));
        assert!(begin > 0.65 && begin < 0.85 && middle > 0.4 && middle < 0.6 && end > 0.15 && end < 0.35, "{begin} {middle} {end}");
        // At the round end the corners stay free.
        let last = dots(400.0, BAR, 300.0, 400.0);
        let furthest = |y: f32| last.iter().filter(|d| d.1 == y).map(|d| d.0 + d.2).fold(0.0, f32::max);
        assert_eq!((furthest(0.0) <= 393.0, furthest(BAR - DOT) <= 393.0, furthest(8.0)), (true, true, 398.0));
        assert_eq!(dots(400.0, BAR, 201.0, 202.0), []);
    }
    fn names(st: &State) -> Vec<String> {
        all(st).into_iter().map(|p| p.driver).collect()
    }
    #[test]
    fn a_card_goes_where_it_is_dragged_and_stays_there() {
        let easel = Easel::new();
        let mut st = state();
        crate::t3limits::demo(&mut st, true, false, true);
        assert_eq!(names(&st), ["claudeAgent", "codex", "antigravity", "Printer"]);
        let size = (WIDTH, height(&st));
        let draw = |st: &State| easel.draw(st, screen(1080.0), size, body);
        let heads = |st: &State| draw(st).spots.iter().filter_map(|s| Some((head_of(s)?.clone(), s.r.y))).collect::<Vec<_>>();
        let before = heads(&st);
        assert_eq!(before.iter().map(|h| &h.0[..]).collect::<Vec<_>>(), ["claudeAgent", "codex", "antigravity", "Printer"], "each one can be taken by its head");
        // Codex upwards: a little is not enough, past the middle of Claude is.
        let y = before[1].1 + 10.0;
        take(&mut st, "codex", y);
        drag(&mut st, y - 20.0);
        assert_eq!(names(&st)[..2], ["claudeAgent", "codex"]);
        drag(&mut st, y - before[1].1 * 0.7);
        assert_eq!(names(&st)[..2], ["codex", "claudeAgent"]);
        assert_eq!(height(&st), size.1);
        assert_eq!(heads(&st).last().map(|h| &h.0[..]), Some("codex"), "it lies above the others");
        assert!(st.cfg.ai.order.is_empty(), "nothing is settled yet");
        // Far below everything is last.
        drag(&mut st, 9999.0);
        assert_eq!(names(&st), ["claudeAgent", "antigravity", "Printer", "codex"]);
        st.cfg.ai.order = drop(&mut st).unwrap();
        assert!(st.limits_drag.is_none() && drop(&mut st).is_none());
        assert_eq!(names(&st), ["claudeAgent", "antigravity", "Printer", "codex"]);
        // What is not there any more keeps its place, and what is new comes last.
        let own = std::mem::take(&mut st.found.pools);
        crate::t3limits::demo(&mut st, false, false, false);
        st.found.pools = Default::default();
        assert_eq!(names(&st), [""; 0]);
        st.found.pools = own;
        st.cfg.ai.order = vec!["cursor".into(), "codex".into(), "gone".into(), "claudeAgent".into()];
        assert_eq!(names(&st), ["codex", "claudeAgent", "antigravity", "Printer"]);
        st.cfg.ai.order = moved(&st, "codex", false).unwrap();
        assert_eq!(st.cfg.ai.order, ["cursor", "claudeAgent", "gone", "codex", "antigravity", "Printer"]);
        assert_eq!((moved(&st, "claudeAgent", true), moved(&st, "Printer", false), moved(&st, "cursor", true)), (None, None, None));
        assert_eq!([moves(&st, "claudeAgent").len(), moves(&st, "codex").len()], [1, 2]);
    }
    #[test]
    fn times_are_rounded_down() {
        assert_eq!([4979, 59, 1, 0].map(|s| left(1000 + s, 1000)), ["1h 22m", "1m", "1m", "0m"]);
    }
    #[test]
    fn all_offers_show_and_say_less_where_there_is_no_room() {
        assert!(whole(&[80.0, 80.0], 165.0) && !whole(&[80.0, 80.0], 164.0) && whole(&[], 0.0));
        let easel = Easel::new();
        let mut st = state();
        crate::t3limits::demo(&mut st, true, true, false);
        let now = utc(&st);
        let of = |driver| st.found.pools.promotions(driver, now).count();
        assert_eq!([of("claudeAgent"), of("codex"), of("antigravity")], [2, 2, 0]);
        easel.draw(&st, screen(1080.0), (WIDTH, height(&st)), body);
    }
    #[test]
    fn the_panel_is_as_high_as_what_is_in_it() {
        let easel = Easel::new();
        let mut st = state();
        assert_eq!(height(&st), 0.0);
        crate::t3limits::demo(&mut st, true, false, false);
        let rows = |p: &Pool| PAD.1 * 2.0 + HEAD + p.windows.len() as f32 * ROW;
        let pools = all(&st);
        assert_eq!(pools.iter().map(|p| (label(&p.driver), p.windows.len())).collect::<Vec<_>>(), [("Claude", 3), ("Codex", 2), ("Antigravity", 4)]);
        assert_eq!(height(&st), pools.iter().map(rows).sum::<f32>() + 2.0 * GAP, "without the notice of Antigravity, which has numbers");
        // Neither what is used, nor accounts of which one is hidden, nor nothing at all is a problem to draw.
        let draw = |st: &State| easel.draw(st, screen(1080.0), (WIDTH, height(st)), body);
        draw(&st);
        st.cfg.ai.count = Count::Used;
        draw(&st);
        st.cfg.ai.accounts.insert(st.accounts[0].id.clone(), Showing::Hidden);
        draw(&st);
        assert_eq!(all(&st).len(), 2);
    }
}
