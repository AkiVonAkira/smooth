//! Paints the task manager: a `Model` goes in, the picture and what can be clicked come out.
use super::*;
use crate::ui::{g, Role};
use smooth_compose::{Align, Painter, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::rect;

mod demo;
mod list;
mod meters;
mod over;
mod startup;
#[cfg(test)]
mod tests;

pub use demo::demo;

pub const SIZE: (f32, f32) = (980.0, 680.0);
pub const LEAST: (f32, f32) = (640.0, 420.0);

/// The strip of pages at the side, and where the pages begin.
const RAIL: f32 = 56.0;
/// How much of the ground glass keeps at least: a table is harder to read on what shows through than a pill.
const DENSE: f32 = 0.82;
const LEFT: f32 = 64.0;
const PAD: f32 = 16.0;
/// The row of the title. The buttons of the window are as high, as in a tall title bar of Windows.
const HEAD: f32 = 48.0;
const CAPTION: f32 = 46.0;
const BUTTON: f32 = 32.0;

/// Glyphs of the title bar, as Windows draws them.
const MINIMIZE: char = '\u{E921}';
const MAXIMIZE: char = '\u{E922}';
const RESTORE: char = '\u{E923}';
const CLOSE: char = '\u{E8BB}';
const WARNING: char = '\u{E7BA}';
const CHART: char = '\u{E9D2}';
/// The red of a close button under the pointer, in every theme.
const CLOSE_RED: Color = rgb(0xc42b1c);

pub fn draw(p: &mut Painter, m: &Model) -> Page {
    let c = m.pal.unwrap_or_else(|| Palette::new(true, rgb(0x8b7cf6), 0.8));
    p.mirror(m.rtl);
    let (w, h) = p.size;
    let mut v = V { p, m, c, hits: vec![], page: Page::default() };
    v.p.fill(rect(0.0, 0.0, w, h), 0.0, if m.glass { c.tint.0.alpha(c.tint.0.a.max(DENSE)) } else { c.solid });
    v.rail();
    v.head();
    let area = rect(LEFT, HEAD + 8.0, w - LEFT - PAD, h - HEAD - 8.0 - 12.0);
    match m.tab {
        Tab::Processes => list::draw(&mut v, area),
        Tab::Performance => meters::draw(&mut v, area),
        Tab::Startup => startup::draw(&mut v, area),
    }
    over::draw(&mut v);
    let V { p, mut hits, mut page, .. } = v;
    if p.mirrored() {
        hits.iter_mut().for_each(|h| h.r = h.r.mirror(w));
        page.caption = page.caption.mirror(w);
        page.maximize = page.maximize.mirror(w);
        page.body.iter_mut().chain(&mut page.search).for_each(|b| b.0 = b.0.mirror(w));
        p.mirror(false);
    }
    page.hits = hits;
    page
}

/// What the parts of the view share while they paint. Places count from where one begins to read until `draw` is done.
struct V<'a, 'p> {
    p: &'a mut Painter<'p>,
    m: &'a Model,
    c: Palette,
    hits: Vec<Hit>,
    page: Page,
}
impl V<'_, '_> {
    fn hit(&mut self, r: Rect, act: Act, label: impl Into<String>, role: Role) -> &mut Hit {
        self.hits.push(Hit { r, act, alt: None, label: label.into(), role, on: false, tip: false });
        self.hits.last_mut().unwrap()
    }
    fn hovered(&self, act: &Act) -> bool {
        self.m.hover.as_ref() == Some(act)
    }
    fn pressed(&self, act: &Act) -> bool {
        self.m.pressed.as_ref() == Some(act)
    }
    /// The light under the pointer, a little stronger while it is held.
    fn glow(&self, r: Rect, radius: f32, act: &Act) {
        if self.pressed(act) {
            self.p.fill(r, radius, self.c.track);
        } else if self.hovered(act) {
            self.p.fill(r, radius, self.c.glow);
        }
    }
    /// The frame that shows where the keyboard is.
    fn focus(&self, r: Rect, radius: f32, act: &Act) {
        if self.m.focus.as_ref() == Some(act) {
            self.p.stroke(r, radius, 2.0, self.c.accent);
        }
    }
    fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    /// Wrapped text from the top of `r`. Returns how high it is.
    fn para(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) -> f32 {
        let h = self.p.height(s, size, weight, r.w);
        self.p.text(s, rect(r.x, r.y, r.w, h + 1.0), TextStyle { size, weight, align: Align::Left, color, wrap: true });
        h
    }
    fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.p.measure(s, size, weight).ceil() + 1.0
    }
    /// A shape with a faint fill; in a contrast theme its outline shows it instead.
    fn plate(&self, r: Rect, radius: f32, col: Color) {
        match self.c.edge {
            Some(e) => {
                self.p.fill(r, radius, self.c.solid);
                self.p.stroke(r, radius, 1.0, e);
            }
            None => self.p.fill(r, radius, col),
        }
    }
    /// What is chosen: tinted, or in a contrast theme filled with the colour of the highlight.
    fn chosen(&self, r: Rect, radius: f32) {
        match self.c.edge {
            Some(_) => self.p.fill(r, radius, self.c.accent),
            None => self.p.fill(r, radius, self.c.accent.alpha(if self.c.dark { 0.2 } else { 0.14 })),
        }
    }
    /// The colour of text on what `chosen` painted.
    fn ink(&self, chosen: bool, col: Color) -> Color {
        if chosen && self.c.edge.is_some() {
            self.c.on_accent
        } else {
            col
        }
    }
    fn rail(&mut self) {
        let c = self.c;
        self.p.icon(g::SPEED, rect(0.0, 0.0, RAIL, HEAD), 17.0, c.accent);
        for (i, (tab, glyph, name)) in tabs().into_iter().enumerate() {
            let r = rect(8.0, HEAD + 8.0 + i as f32 * 48.0, 40.0, 40.0);
            let (on, act) = (self.m.tab == tab, Act::Tab(tab));
            if on {
                self.plate(r, 10.0, c.track);
                if c.edge.is_none() {
                    self.p.fill(rect(r.x, r.cy() - 8.0, 3.0, 16.0), 1.5, c.accent);
                }
            }
            self.glow(r, 10.0, &act);
            self.p.icon(glyph, r, 16.0, if on { c.accent } else { c.dim });
            self.focus(r, 10.0, &act);
            self.hit(r, act, name, Role::Radio(on)).tip = true;
        }
    }
    fn head(&mut self) {
        let (c, m) = (self.c, self.m);
        let w = self.p.size.0;
        self.page.caption = rect(0.0, 0.0, w, HEAD);
        let glyph_col = if m.active { c.text } else { c.faint };
        let maximize = if m.maximized { (RESTORE, "Restore") } else { (MAXIMIZE, "Maximize") };
        for (i, (act, glyph, label)) in [(Act::Minimize, MINIMIZE, "Minimize"), (Act::Maximize, maximize.0, maximize.1), (Act::Close, CLOSE, tr("Close"))].into_iter().enumerate() {
            let r = rect(w - (3 - i) as f32 * CAPTION, 0.0, CAPTION, HEAD);
            let lit = self.hovered(&act) || self.pressed(&act);
            let mut col = glyph_col;
            if act == Act::Close && lit && c.edge.is_none() {
                self.p.fill(r, 0.0, if self.pressed(&act) { CLOSE_RED.alpha(0.9) } else { CLOSE_RED });
                col = Color::WHITE;
            } else {
                self.glow(r, 0.0, &act);
            }
            self.p.icon(glyph, r, 10.0, col);
            self.focus(r.inset(2.0, 2.0), 4.0, &act);
            if act == Act::Maximize {
                self.page.maximize = r;
            }
            self.hit(r, act, label, Role::Button);
        }
        let mut row = rect(LEFT, (HEAD - BUTTON) / 2.0, w - 3.0 * CAPTION - 12.0 - LEFT, BUTTON);
        let title = match m.tab {
            Tab::Processes => "Processes",
            Tab::Performance => tr("Performance"),
            Tab::Startup => "Startup",
        };
        // A line between the buttons of the page and those of the window.
        self.p.fill(rect(row.right() + 5.5, row.cy() - 10.0, 1.0, 20.0), 0.0, c.line);
        let mut buttons: Vec<(char, &str, Act, Look)> = vec![];
        if m.tab != Tab::Startup {
            buttons.push((g::ADD, "Run new task", Act::Run, Look::Primary));
        }
        if m.tab == Tab::Processes {
            let can = m.pick.is_some();
            buttons.push((g::CLOSE, tr("End task"), Act::End, if can { Look::Normal } else { Look::Off }));
        }
        if !m.admin {
            buttons.push((g::SHIELD, RAISE, Act::Elevate, Look::Normal));
        }
        if m.tab != Tab::Performance {
            buttons.push((g::REFRESH, tr("Refresh"), Act::Refresh, Look::Icon));
        }
        buttons.push((g::MORE, "More", Act::More, Look::Icon));
        let full = |v: &V, b: &(char, &str, Act, Look)| match b.3 {
            Look::Icon => BUTTON,
            _ => 14.0 + 16.0 + 8.0 + v.wide(b.1, 13.0, 600) + 16.0,
        };
        let title_w = self.wide(title, 20.0, 600);
        let admin = m.admin.then(|| 12.0 + 14.0 + 6.0 + self.wide(ADMIN, 12.5, 600) + 12.0);
        let paused = m.paused.then(|| (tr("Paused"), 12.0 + 14.0 + 6.0 + self.wide(tr("Paused"), 12.5, 600) + 12.0));
        let gaps = 8.0 * buttons.len() as f32;
        let beside = gaps + 24.0 + title_w.min(160.0) + paused.map_or(0.0, |p| p.1 + 12.0) + admin.map_or(0.0, |w| w + 12.0);
        let room = row.w - beside;
        let tight = |v: &V, all: &[(char, &str, Act, Look)]| all.iter().map(|b| full(v, b)).sum::<f32>() > room;
        // The longest word goes first.
        if tight(self, &buttons) {
            buttons.iter_mut().filter(|b| b.2 == Act::Elevate).for_each(|b| b.3 = Look::Icon);
        }
        let narrow = tight(self, &buttons);
        for b in buttons.iter().rev() {
            let bw = if narrow { BUTTON } else { full(self, b) };
            let r = row.cut_right(bw);
            row.cut_right(8.0);
            self.button(r, b, narrow);
        }
        row.cut_right(16.0);
        let t = row.cut_left(title_w.min(row.w));
        self.text(title, t, 20.0, 600, if m.active { c.text } else { c.dim });
        if let Some(aw) = admin.filter(|w| row.w >= w + 12.0) {
            row.cut_left(12.0);
            let r = row.cut_left(aw).center(aw, 26.0);
            self.plate(r, 13.0, c.track);
            let mut q = r.inset(12.0, 0.0);
            self.p.icon(g::SHIELD, q.cut_left(14.0), 12.0, c.accent);
            q.cut_left(6.0);
            self.text(ADMIN, q, 12.5, 600, c.dim);
        }
        if let Some((says, pw)) = paused {
            row.cut_left(12.0);
            if row.w >= pw {
                let r = row.cut_left(pw).center(pw, 26.0);
                let act = Act::Pause;
                self.plate(r, 13.0, c.track);
                self.glow(r, 13.0, &act);
                let mut q = r.inset(12.0, 0.0);
                self.p.icon(g::PAUSE, q.cut_left(14.0), 11.0, c.dim);
                q.cut_left(6.0);
                self.text(says, q, 12.5, 600, c.dim);
                self.focus(r, 13.0, &act);
                self.hit(r, act, tr("Resume"), Role::Button);
            }
        }
    }
    fn button(&mut self, r: Rect, (glyph, label, act, look): &(char, &str, Act, Look), narrow: bool) {
        let c = self.c;
        let radius = 14.0;
        let (fg, back) = match look {
            Look::Primary => (c.on_accent, Some(c.accent)),
            Look::Normal => (c.text, None),
            Look::Off => (c.faint, None),
            Look::Icon => (c.dim, None),
        };
        match back {
            Some(b) => {
                self.p.fill(r, radius, b);
                if self.hovered(act) {
                    self.p.fill(r, radius, c.on_accent.alpha(0.1));
                }
                if self.pressed(act) {
                    self.p.fill(r, radius, Color::BLACK.alpha(0.1));
                }
            }
            None => {
                self.plate(r, radius, c.track.alpha(if *look == Look::Off { c.track.a * 0.6 } else { c.track.a }));
                if *look != Look::Off {
                    self.glow(r, radius, act);
                }
            }
        }
        if narrow || *look == Look::Icon {
            self.p.icon(*glyph, r, 14.0, fg);
        } else {
            let mut q = r.inset(14.0, 0.0);
            self.p.icon(*glyph, q.cut_left(16.0), 13.0, fg);
            q.cut_left(8.0);
            self.text(label, q, 13.0, 600, fg);
        }
        self.focus(r, radius, act);
        if *look != Look::Off {
            self.hit(r, act.clone(), *label, Role::Button).tip = narrow || *look == Look::Icon;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Normal,
    /// There is nothing it could do now.
    Off,
    Icon,
}

const RAISE: &str = "Run as administrator";
const ADMIN: &str = "Administrator";

fn tabs() -> [(Tab, char, &'static str); 3] {
    [(Tab::Processes, g::APPS, "Processes"), (Tab::Performance, CHART, tr("Performance")), (Tab::Startup, g::POWER, "Startup")]
}

/// With one digit after the point, also a zero, so that numbers stand in line.
fn one(v: f64) -> String {
    let s = format!("{v:.1}");
    if smooth_core::i18n::decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn megabytes(n: f64) -> String {
    format!("{} {}", one(n / 1048576.0), tr("MB"))
}
fn share(v: f32) -> String {
    smooth_core::i18n::percent(one(v as f64 * 100.0))
}
/// `r` cut down to what lies inside `to`, if anything does.
fn within(r: Rect, to: Rect) -> Option<Rect> {
    let (x, y) = (r.x.max(to.x), r.y.max(to.y));
    let (right, bottom) = (r.right().min(to.right()), r.bottom().min(to.bottom()));
    (right - x > 0.5 && bottom - y > 0.5).then(|| rect(x, y, right - x, bottom - y))
}
