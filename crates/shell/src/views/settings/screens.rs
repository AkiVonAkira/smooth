use super::*;

pub fn show(l: &mut List, key: &str) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let battery = st.battery.is_some() && cfg.status.shows(Symbol::Battery);
    if cfg.bar.is_on(Island::Status, key) && (battery || cfg.status.devices) {
        l.section(island_name(Island::Status));
        if battery {
            let (now, all) = (cfg.battery_percent_on(key), cfg.status.battery_percent);
            let items = [(tr("Always"), Percentage::Always), (tr("When low"), Percentage::Low), (tr("Never"), Percentage::Never)].map(|(name, p)| {
                let key = key.to_owned();
                (name, now == p, Rc::new(move |c: &mut Config| c.bar.on_screen(&key, |s| s.battery_percent = (p != all).then_some(p))) as Change)
            });
            l.pick(tr("Battery percentage"), &tr("Low is {} or less").replace("{}", &percent(Status::LOW)), &items);
        }
        if cfg.status.devices {
            let (now, all, key) = (cfg.device_percent_on(key), cfg.status.device_percent, key.to_owned());
            let act = Act::Set(Rc::new(move |c: &mut Config| c.bar.on_screen(&key, |s| s.device_percent = (now == all).then_some(!now))));
            l.switch(tr("Show percentages"), tr("Batteries of devices"), now, act);
        }
    }
    if let Some(d) = st.only().filter(|_| cfg.bar.is_on(Island::Apps, key)) {
        l.section(island_name(Island::Apps));
        let n = st.recent_on(d.monitor);
        l.amount(tr("Recently used apps"), &n.to_string(), n as f32 / Bar::RECENT_MAX as f32, Slide::RecentOn(d.monitor));
    }
}

pub fn small_changes() -> &'static str {
    const THEIRS: &str = "Caps Lock, Num Lock and another sound output show for a moment";
    match tr(THEIRS) {
        THEIRS => "Caps Lock, Num Lock, another sound output and another keyboard language show for a moment",
        s => s,
    }
}
