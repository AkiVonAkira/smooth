//! What our fork lets a single screen have apart from the others, and when the pill names the language of the keyboard.
use super::*;

impl Config {
    pub fn device_percent_on(&self, screen: &str) -> bool {
        self.bar.screens.get(screen).and_then(|s| s.device_percent).unwrap_or(self.status.device_percent)
    }
    pub fn battery_percent_on(&self, screen: &str) -> Percentage {
        self.bar.screens.get(screen).and_then(|s| s.battery_percent).unwrap_or(self.status.battery_percent)
    }
    /// Whether the pill names the new language of the keyboard. It is one of the small changes, and beside the language on
    /// the bar it is there without them too, as it was in older settings.
    pub fn tells_keyboard(&self) -> bool {
        self.status.keyboard_pill && (self.pill.changes || self.status.keyboard != Shows::Never)
    }
    pub fn watches_keyboard(&self, layouts: impl FnOnce() -> Vec<isize>) -> bool {
        let tells = self.tells_keyboard();
        if self.status.keyboard == Shows::Never && !tells {
            return false;
        }
        let layouts = layouts();
        self.status.names_keyboard(&layouts) || tells && Status { keyboard: Shows::Auto, ..self.status.clone() }.names_keyboard(&layouts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_differ_only_on_the_screen_that_says_so() {
        let c = Config::parse("[status]\nbattery_percent = 'low'\n[bar.screens.strip]\ndevice_percent = false\nbattery_percent = 'never'");
        assert_eq!(["strip", "desk"].map(|s| c.device_percent_on(s)), [false, true]);
        assert_eq!(["strip", "desk"].map(|s| c.battery_percent_on(s)), [Percentage::Never, Percentage::Low]);
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        (c.status.device_percent, c.status.battery_percent) = (false, Percentage::Always);
        c.bar.on_screen("strip", |s| s.device_percent = Some(true));
        assert_eq!(["strip", "desk"].map(|s| c.device_percent_on(s)), [true, false]);
        assert_eq!(["strip", "desk"].map(|s| c.battery_percent_on(s)), [Percentage::Never, Percentage::Always]);
        c.bar.on_screen("strip", |s| (s.device_percent, s.battery_percent) = (None, None));
        assert!(c.bar.screens.is_empty() && !c.device_percent_on("strip"));
    }
    #[test]
    fn a_screen_has_no_more_recent_apps_than_there_can_be() {
        let c = Config::parse("[bar.screens.strip]\nrecent = 99\n[bar.screens.desk]\nhide = 'always'");
        assert_eq!((c.bar.screens["strip"].recent, c.bar.screens["desk"].recent), (Some(Bar::RECENT_MAX), None));
    }
    #[test]
    fn the_keyboard_is_watched_for_the_bar_or_the_pill() {
        let (pl, en) = (0x0415_0415, 0x0809_0809);
        let watches = |t: &str, layouts: &[isize]| Config::parse(t).watches_keyboard(|| layouts.to_vec());
        let small = "[pill]\nchanges = true\n[status]\nkeyboard = 'never'";
        assert!(watches(small, &[pl, en]), "the pill still tells");
        assert!(!watches(small, &[pl]), "it can never change");
        assert!(!watches("[status]\nkeyboard = 'never'", &[pl, en]), "without the small changes nobody does");
        assert!(!watches(&format!("{small}\nkeyboard_pill = false"), &[pl, en]));
        assert!(watches("[status]\nkeyboard_pill = false", &[pl, en]) && !Config::parse("[status]\nkeyboard_pill = false").tells_keyboard());
        assert!(watches("[status]\nkeyboard = 'always'", &[pl]));
        assert!(Config::parse("[status]\nkeyboard_pill = true\n[pill]\nchanges = false").tells_keyboard());
    }
}
