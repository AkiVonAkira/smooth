//! What our fork lets the bar of a single screen have apart from the others, and when the pill names a language.
use super::*;
use smooth_core::config::Percentage;

impl State {
    pub fn order_on(&self, monitor: isize) -> &[String] {
        let key = self.pins_of(monitor).unwrap_or_default();
        self.orders.get(key).map_or_else(|| self.pins_on(monitor), Vec::as_slice)
    }
    pub fn refresh_orders(&mut self) {
        let mut old = std::mem::take(&mut self.orders);
        for &monitor in &self.bars {
            let key = self.pins_of(monitor).unwrap_or_default();
            if self.orders.contains_key(key) {
                continue;
            }
            let pins = self.pins_on(monitor);
            let mut order = old.remove(key).unwrap_or_default();
            let open = |t: &Task| t.windows.iter().any(|h| !self.own_only(monitor) || self.wins.iter().any(|w| w.hwnd == *h && self.belongs(w, monitor)));
            order.retain(|id| pins.contains(id) || self.tasks.iter().any(|t| t.id == *id && open(t)));
            if !order.iter().filter(|id| pins.contains(id)).eq(pins) {
                order.retain(|id| !pins.contains(id));
                order.splice(..0, pins.iter().cloned());
            }
            for t in self.tasks.iter().filter(|t| open(t)) {
                if !order.contains(&t.id) {
                    order.push(t.id.clone());
                }
            }
            self.orders.insert(key.to_owned(), order);
        }
        self.orders.extend(old);
    }
    pub fn save_order(&mut self, monitor: isize, order: Vec<String>, added: &[String]) -> Vec<String> {
        let pins = order.iter().filter(|p| added.contains(p) || self.pins_on(monitor).contains(p)).cloned().collect();
        self.orders.insert(self.pins_of(monitor).unwrap_or_default().to_owned(), order);
        pins
    }
    pub fn drop_shortcuts(&mut self, monitor: isize, ids: &[String], after: Option<&str>) -> Vec<String> {
        let mut order = self.order_on(monitor).to_vec();
        smooth_core::tasks::put(&mut order, ids, after);
        self.save_order(monitor, order, ids)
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
        let order = match &self.app_drag {
            Some(d) if d.to == Some(monitor) => &d.order,
            _ => self.order_on(monitor),
        };
        all.sort_by_key(|t| order.iter().position(|id| *id == t.id).unwrap_or(usize::MAX));
        if own && n > 0 || !own && n < self.recent_most() {
            all.retain(|t| !t.windows.is_empty() || t.pinned);
            let recent = self.tasks.iter().filter(|t| t.windows.is_empty() && !t.pinned);
            let more: Vec<Task> = recent.filter(|r| !all.iter().any(|t| t.id == r.id)).take(n.into()).cloned().collect();
            all.extend(more);
        }
        all
    }
    pub fn moved_pins(&mut self, id: &str, from: isize, to: isize, order: Option<Vec<String>>) -> [(Option<String>, Vec<String>); 2] {
        let source = self.pins_moved(from, id, from, to);
        let target = match order {
            Some(order) => self.save_order(to, order, &[id.to_owned()]),
            None => self.pins_moved(to, id, from, to),
        };
        [(self.pins_of(from).map(str::to_owned), source), (self.pins_of(to).map(str::to_owned), target)]
    }
    pub fn typed_with(&mut self, now: os::keyboard::Now, notice: &mut smooth_core::keyboard::Notice) -> Option<String> {
        let was = std::mem::replace(&mut self.keyboard, now);
        let now = &self.keyboard;
        let show = notice.show(was.window, was.id, now.window, now.id, Instant::now());
        // Another window may well have another language, or Windows may apply it moments after switching. That is no news, only a change is.
        if !self.cfg.tells_keyboard() || !show {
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
        for monitor in 1..=3 {
            st.wins.push(os::wins::Win { hwnd: monitor, monitor, title: "open".into(), aumid: "w".into(), exe: String::new(), pid: 1, minimized: false });
        }
        for bars in [vec![1, 2, 3], vec![1, 2], vec![1, 2, 3]] {
            st.bars = bars;
            refresh(&mut st);
            for &m in &st.bars {
                let shown = st.tasks_on(m);
                assert_eq!(shown.iter().filter(|t| t.pinned).map(|t| &t.id).collect::<Vec<_>>(), saved[m as usize - 1].iter().collect::<Vec<_>>());
                assert_eq!(shown.last().unwrap().id, "w");
            }
        }
    }
    fn refresh(st: &mut State) {
        let windows: Vec<_> = st.wins.iter().map(|w| (w.hwnd, w.aumid.clone())).collect();
        st.tasks = smooth_core::tasks::arrange(&mut vec![], &st.all_pins(), &windows, &[]);
        st.refresh_orders();
    }
    fn shown(st: &State) -> [String; 3] {
        [1, 2, 3].map(|m| st.tasks_on(m).iter().map(|t| t.id.as_str()).collect())
    }
    fn bars(main: &str, strip: &str, side: &str) -> State {
        let mut st = three();
        for (on, pins) in [(None, main), (Some("strip"), strip), (Some("side"), side)] {
            st.cfg.bar.set_pins(on, pins.chars().map(|c| c.to_string()).collect());
        }
        refresh(&mut st);
        st
    }
    fn transfer(st: &mut State, id: &str, order: Option<Vec<String>>) {
        for (on, pins) in st.moved_pins(id, 2, 3, order) {
            st.cfg.bar.set_pins(on.as_deref(), pins);
        }
        refresh(st);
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
    fn dragging_an_open_window_only_reorders_its_bar() {
        let mut st = bars("z", "x", "xz");
        st.wins.push(os::wins::Win { hwnd: 7, monitor: 1, title: "open".into(), aumid: "w".into(), exe: String::new(), pid: 1, minimized: false });
        refresh(&mut st);
        assert_eq!(shown(&st), ["zw", "x", "xz"]);
        let pins = st.save_order(1, vec!["w".into(), "z".into()], &[]);
        assert_eq!(pins, ["z"]);
        refresh(&mut st);
        assert_eq!(shown(&st), ["wz", "x", "xz"]);
    }
    #[test]
    fn a_reconnected_bar_keeps_an_open_window_ahead_of_its_pins() {
        let mut st = bars("z", "x", "xz");
        st.wins.push(os::wins::Win { hwnd: 7, monitor: 3, title: "open".into(), aumid: "w".into(), exe: String::new(), pid: 1, minimized: false });
        refresh(&mut st);
        st.save_order(3, vec!["w".into(), "x".into(), "z".into()], &[]);
        st.bars.pop();
        refresh(&mut st);
        st.bars.push(3);
        refresh(&mut st);
        assert_eq!(shown(&st), ["z", "x", "wxz"]);
    }
    #[test]
    fn dropping_a_shortcut_follows_the_destination_bar() {
        let mut st = bars("z", "x", "xz");
        let pins = st.drop_shortcuts(3, &["n".into()], Some("x"));
        st.cfg.bar.set_pins(Some("side"), pins);
        refresh(&mut st);
        assert_eq!(shown(&st), ["z", "x", "xnz"]);
    }
    #[test]
    fn cancelling_a_drag_leaves_no_order_after_reconnect() {
        let mut st = bars("zx", "a", "xz");
        st.app_drag = Some(AppDrag { id: "x".into(), from: 3, to: Some(3), order: vec!["z".into(), "x".into()] });
        assert_eq!(shown(&st), ["zx", "a", "zx"]);
        st.app_drag = None;
        st.bars.pop();
        refresh(&mut st);
        st.bars.push(3);
        refresh(&mut st);
        assert_eq!(shown(&st), ["zx", "a", "xz"]);
    }
    #[test]
    fn moving_between_secondary_bars_keeps_main_unchanged() {
        for (order, expected) in [(None, "xza"), (Some(vec!["x".into(), "a".into(), "z".into()]), "xaz")] {
            let mut st = bars("zx", "a", "xz");
            transfer(&mut st, "a", order);
            assert_eq!(shown(&st), ["zx", "", expected]);
        }
    }
    #[test]
    fn an_app_dragged_to_another_screen_keeps_its_place_after_a_restart() {
        let mut st = bars("ab", "b", "a");
        transfer(&mut st, "b", Some(vec!["b".into(), "a".into()]));
        assert_eq!(shown(&st), ["ab", "", "ba"]);
        let mut restored = three();
        restored.cfg = Config::parse(&st.cfg.text().unwrap());
        refresh(&mut restored);
        assert_eq!(shown(&restored), ["ab", "", "ba"]);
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
        let mut notice = smooth_core::keyboard::Notice::default();
        let mut asked = |st: &mut State, now| {
            notice.ask();
            st.typed_with(now, &mut notice)
        };
        assert_eq!(asked(&mut st, now(7, 1)), None, "what it was at the start is no news");
        assert_eq!(asked(&mut st, now(7, 2)).as_deref(), Some("PL"));
        assert!(st.pill(1) == Pill::Keyboard && wide(&st) == without, "and the bar still does not show it");
        st.hush();
        assert_eq!(asked(&mut st, now(8, 1)), None, "another window");
        st.cfg.pill.changes = false;
        assert_eq!(asked(&mut st, now(8, 2)), None);
        assert!(st.pill(1) != Pill::Keyboard);
        (st.cfg.pill.changes, st.cfg.status.keyboard_pill) = (true, false);
        assert_eq!(asked(&mut st, now(8, 1)), None);
        (st.cfg.pill.changes, st.cfg.status.keyboard_pill, st.cfg.status.keyboard) = (false, true, Shows::Auto);
        assert_eq!(asked(&mut st, now(8, 2)).as_deref(), Some("PL"));
        assert!(wide(&st) > without);
    }
}
