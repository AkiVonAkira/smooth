//! What our fork lets the bar of a single screen have apart from the others, and when the pill names a language.
use super::*;
use smooth_core::config::Percentage;

fn order_pins<T>(items: &mut [T], pins: &[String], id: impl Fn(&T) -> &str) {
    let mut start = 0;
    for pin in pins {
        let Some(at) = items[start..].iter().position(|item| id(item) == pin) else { continue };
        let next = items[start..start + at].iter().position(|item| pins.iter().any(|p| p == id(item))).unwrap_or(at);
        items.swap(start + next, start + at);
        start += next + 1;
    }
}

impl State {
    pub fn order_on(&self, monitor: isize, mut order: Vec<String>) -> Vec<String> {
        order_pins(&mut order, self.pins_on(monitor), String::as_str);
        order
    }
    pub fn begin_reorder(&mut self, monitor: isize) {
        if !self.reordering {
            self.order = self.order_on(monitor, self.order.clone());
            self.reordering = true;
        }
    }
    pub fn device_percent_on(&self, monitor: isize) -> bool {
        self.cfg.device_percent_on(self.key(monitor))
    }
    pub fn battery_percent_on(&self, monitor: isize) -> Percentage {
        self.cfg.battery_percent_on(self.key(monitor))
    }
    /// How many recent apps the bar of a screen has while nothing is said about it alone: none where only its own windows are.
    pub fn recent_unsaid(&self, monitor: isize) -> u8 {
        if self.own_only(monitor) {
            0
        } else {
            self.cfg.bar.recent
        }
    }
    pub fn recent_on(&self, monitor: isize) -> u8 {
        self.cfg.bar.screens.get(self.key(monitor)).and_then(|s| s.recent).unwrap_or_else(|| self.recent_unsaid(monitor))
    }
    pub fn recent_most(&self) -> u8 {
        self.bars.iter().map(|m| self.recent_on(*m)).max().unwrap_or(self.cfg.bar.recent)
    }
    pub fn apps_on(&self, monitor: isize) -> Vec<Task> {
        let (mut all, n) = (self.apps_beside_recent(monitor), self.recent_on(monitor));
        let own = self.own_only(monitor);
        if self.pins_of(monitor).is_some() && !self.reordering && self.app_drag.is_none() {
            order_pins(&mut all, self.pins_on(monitor), |t| &t.id);
        }
        if own && n > 0 || !own && n < self.recent_most() {
            all.retain(|t| !t.windows.is_empty() || t.pinned);
            let recent = self.tasks.iter().filter(|t| t.windows.is_empty() && !t.pinned);
            let more: Vec<Task> = recent.filter(|r| !all.iter().any(|t| t.id == r.id)).take(n.into()).cloned().collect();
            all.extend(more);
        }
        all
    }
    /// The bars whose pins changed during a drag, including a move to another screen.
    pub fn pins_sorted(&self, moved: Option<(&str, isize, isize)>) -> Vec<(Option<String>, Vec<String>)> {
        let sorted = |m: &isize| {
            let mut pins = moved.map_or_else(|| self.pins_on(*m).to_vec(), |(id, from, to)| self.pins_moved(*m, id, from, to));
            pins.sort_by_key(|p| self.order.iter().position(|o| o == p).unwrap_or(usize::MAX));
            (pins != self.pins_on(*m)).then(|| (self.pins_of(*m).map(str::to_owned), pins))
        };
        self.bars.iter().filter_map(sorted).collect()
    }
    pub fn typed_with(&mut self, now: os::keyboard::Now) -> Option<String> {
        let was = std::mem::replace(&mut self.keyboard, now);
        let now = &self.keyboard;
        // Another window may well have another language. That is no news, only a change is.
        if !self.cfg.tells_keyboard() || was.id == 0 || was.id == now.id || was.window != now.window {
            return None;
        }
        let name = now.layout().map_or(String::new(), |l| l.name.clone());
        self.hush();
        self.keyboard_until = Some(Instant::now() + Duration::from_millis(1500));
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state};
    use crate::ui::Ctx;
    use smooth_core::config::Shows;
    use smooth_core::keyboard::Layout;

    fn two() -> State {
        let mut st = state();
        (st.main, st.bars) = (1, vec![1, 2]);
        st.displays = [(1, "desk"), (2, "strip")].map(|(monitor, key)| Display { monitor, key: key.into(), name: key.into() }).to_vec();
        st
    }
    fn ids(st: &State) -> [String; 2] {
        [1, 2].map(|m| st.tasks_on(m).iter().map(|t| t.id.as_str()).collect())
    }
    fn list(st: &mut State) {
        st.tasks = vec![Task { id: "p".into(), windows: vec![], pinned: true }, Task { id: "w".into(), windows: vec![7], pinned: false }];
        let recent = smooth_core::tasks::recent(&st.tasks, ["x", "y", "z"].into_iter(), st.recent_most().into());
        st.tasks.extend(recent);
    }

    #[test]
    fn a_screen_has_as_many_recent_apps_as_it_is_told() {
        let mut st = two();
        st.cfg.bar.recent = 3;
        list(&mut st);
        assert_eq!(ids(&st), ["pwxyz", "pwxyz"]);
        st.cfg.bar.on_screen("strip", |s| s.recent = Some(1));
        list(&mut st);
        assert_eq!(ids(&st), ["pwxyz", "pwx"]);
        st.cfg.bar.on_screen("strip", |s| s.recent = Some(0));
        list(&mut st);
        assert_eq!(ids(&st), ["pwxyz", "pw"]);
        st.cfg.bar.recent = 0;
        st.cfg.bar.on_screen("strip", |s| s.recent = Some(2));
        list(&mut st);
        assert_eq!(ids(&st), ["pw", "pwxy"], "more than the others works too");
        st.cfg.bar.on_screen("strip", |s| s.recent = None);
        list(&mut st);
        assert_eq!(ids(&st), ["pw", "pw"]);
    }
    #[test]
    fn a_screen_with_only_its_own_apps_has_recent_ones_when_told() {
        let mut st = two();
        (st.cfg.bar.apps_on, st.cfg.bar.recent) = (AppsOn::Own, 3);
        st.wins.push(os::wins::Win { hwnd: 7, title: "x".into(), aumid: "w".into(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
        st.taskbar_pins = vec!["p".into()];
        list(&mut st);
        assert_eq!(ids(&st), ["pw", ""], "as it was before");
        st.cfg.bar.on_screen("strip", |s| s.recent = Some(2));
        list(&mut st);
        assert_eq!(ids(&st), ["pw", "xy"]);
    }
    fn three() -> State {
        let mut st = two();
        st.bars.push(3);
        st.displays.push(Display { monitor: 3, key: "side".into(), name: "side".into() });
        st.cfg.bar.apps_on = AppsOn::Own;
        st
    }
    fn restart_with(saved: [Vec<String>; 3]) {
        let mut st = three();
        for (on, pins) in [None, Some("strip"), Some("side")].into_iter().zip(&saved) {
            st.cfg.bar.set_pins(on, pins.clone());
        }
        st.cfg = Config::parse(&st.cfg.text().unwrap());
        let pins = st.all_pins();
        st.tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &[], &[]);
        let shown = [1, 2, 3].map(|m| st.tasks_on(m).into_iter().map(|t| t.id).collect::<Vec<_>>());
        assert_eq!(shown, saved);
    }
    #[test]
    fn a_third_bar_orders_two_shared_pins_after_restart() {
        restart_with([vec!["z".into()], vec!["x".into()], vec!["x".into(), "z".into()]]);
    }
    #[test]
    fn three_bars_restore_independent_pin_orders() {
        let mut seed = 1911u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 16
        };
        for _ in 0..128 {
            restart_with(std::array::from_fn(|_| {
                let mut pins = ["a", "b", "c", "d", "e"];
                pins.sort_by_cached_key(|_| next());
                pins.into_iter().take(next() as usize % 6).map(String::from).collect()
            }));
        }
    }
    #[test]
    fn a_drag_starts_from_the_order_on_that_bar() {
        let mut st = three();
        st.cfg.bar.set_pins(Some("side"), vec!["x".into(), "z".into()]);
        st.order = vec!["z".into(), "open".into(), "x".into()];
        st.begin_reorder(3);
        assert_eq!(st.order, ["x", "open", "z"]);
        st.order.swap(0, 2);
        st.begin_reorder(3);
        let pins = st.all_pins();
        st.tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &[], &[]);
        assert_eq!(st.tasks_on(3).iter().map(|t| t.id.as_str()).collect::<String>(), "zx");
    }
    #[test]
    fn an_app_dragged_to_another_screen_keeps_its_place_after_a_restart() {
        let mut st = three();
        st.cfg.bar.set_pins(None, vec!["a".into(), "b".into()]);
        st.cfg.bar.set_pins(Some("strip"), vec!["b".into()]);
        st.cfg.bar.set_pins(Some("side"), vec!["a".into()]);
        let shown = |st: &mut State| {
            let pins = st.all_pins();
            st.tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &[], &[]);
            [1, 2, 3].map(|m| st.tasks_on(m).iter().map(|t| t.id.as_str()).collect::<String>())
        };
        assert_eq!(shown(&mut st), ["ab", "b", "a"]);
        smooth_core::tasks::put(&mut st.order, &["b".into()], None);
        for (on, pins) in st.pins_sorted(Some(("b", 2, 3))) {
            st.cfg.bar.set_pins(on.as_deref(), pins);
        }
        assert_eq!(shown(&mut st), ["ba", "", "ba"]);
        st.order.clear();
        assert_eq!(shown(&mut st), ["ba", "", "ba"], "after a restart");
        assert!(st.pins_sorted(None).is_empty());
    }
    #[test]
    fn numbers_beside_batteries_are_there_where_they_are_wanted() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let wide = |st: &State| [1, 2].map(|monitor| crate::views::bar::size(st, &sh, Ctx { monitor, ..screen(1080.0) }, Island::Status).0);
        let mut st = two();
        st.cfg.status.devices = true;
        st.peripherals = smooth_core::peripherals::demo();
        st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: None });
        let [desk, strip] = wide(&st);
        assert_eq!(desk, strip);
        st.cfg.bar.on_screen("strip", |s| s.device_percent = Some(false));
        let [desk_then, no_rings] = wide(&st);
        assert!(desk_then == desk && no_rings + 80.0 < strip, "{desk_then} {no_rings} {strip}");
        st.cfg.bar.on_screen("strip", |s| s.battery_percent = Some(Percentage::Never));
        let [desk_then, no_numbers] = wide(&st);
        assert!(desk_then == desk && no_numbers + 15.0 < no_rings, "{desk_then} {no_numbers} {no_rings}");
    }
    #[test]
    fn the_pill_names_the_language_without_the_sign_on_the_bar() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let now = |window, id| {
            let layout = |id, short: &str| Layout { id, name: short.into(), short: short.into(), ..Default::default() };
            os::keyboard::Now { window, id, layouts: vec![layout(1, "EN"), layout(2, "PL")], ..Default::default() }
        };
        let wide = |st: &State| crate::views::bar::size(st, &sh, screen(1080.0), Island::Status).0;
        let mut st = state();
        (st.cfg.status.keyboard, st.cfg.pill.changes) = (Shows::Never, true);
        assert!(st.cfg.watches_keyboard(|| vec![1, 2]));
        let without = wide(&st);
        assert_eq!(st.typed_with(now(7, 1)), None, "what it was at the start is no news");
        assert_eq!(st.typed_with(now(7, 2)).as_deref(), Some("PL"));
        assert!(st.pill(1) == Pill::Keyboard && wide(&st) == without, "and the bar still does not show it");
        st.hush();
        assert_eq!(st.typed_with(now(8, 1)), None, "another window");
        st.cfg.pill.changes = false;
        assert_eq!(st.typed_with(now(8, 2)), None);
        assert!(st.pill(1) != Pill::Keyboard);
        (st.cfg.pill.changes, st.cfg.status.keyboard_pill) = (true, false);
        assert_eq!(st.typed_with(now(8, 1)), None);
        (st.cfg.pill.changes, st.cfg.status.keyboard_pill, st.cfg.status.keyboard) = (false, true, Shows::Auto);
        assert_eq!(st.typed_with(now(8, 2)).as_deref(), Some("PL"));
        assert!(wide(&st) > without);
    }
}
