//! When a download is complete. Browsers write to a file with an ending of their own and give it its name at the end.

use std::time::{Duration, Instant};

const UNFINISHED: [&str; 7] = [".crdownload", ".part", ".partial", ".opdownload", ".download", ".!ut", ".!qb"];

fn unfinished(name: &str) -> bool {
    let name = name.to_lowercase();
    // Word saves into `~WRD0001.tmp` and then gives it the name of the document. That is no download.
    UNFINISHED.iter().any(|e| name.ends_with(e)) || name.ends_with(".tmp") && !name.starts_with('~')
}
/// Whether opening the file starts something, which nobody should do by a click on what has just come up in the pill.
pub fn starts_something(name: &str) -> bool {
    // Also what is carried out by another program, and disks, which show up as a drive.
    const PROGRAMS: &str = "exe com scr pif cpl msc msi msp msix msixbundle appx appxbundle appinstaller application appref-ms \
        bat cmd ps1 psm1 vbs vbe js jse wsf wsh ws wsc sct hta chm jar jnlp py pyw ahk xll reg inf diagcab \
        lnk url rdp website library-ms search-ms settingcontent-ms iso img vhd vhdx";
    name.rsplit_once('.').is_some_and(|(_, end)| PROGRAMS.split_whitespace().any(|p| p == end.trim_end().to_lowercase()))
}
/// Whether a file that was called `from` and is now called `to` has just been downloaded.
pub fn complete(from: &str, to: &str) -> bool {
    unfinished(from) && !unfinished(to)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub source: &'static str,
    pub name: String,
    pub done: u64,
    pub total: u64,
    pub speed: f64,
}
impl Load {
    pub fn part(&self) -> Option<f32> {
        (self.total > 0).then(|| (self.done as f64 / self.total as f64).min(1.0) as f32)
    }
    pub fn left(&self) -> Option<i64> {
        (self.total > self.done && self.speed >= 1.0).then(|| ((self.total - self.done) as f64 / self.speed).ceil() as i64)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    done: u64,
    at: Instant,
    pub grown: bool,
    pub speed: f64,
}
impl Pace {
    pub fn new(done: u64, at: Instant) -> Self {
        Self { done, at, grown: false, speed: 0.0 }
    }
    pub fn next(self, done: u64, now: Instant) -> Self {
        let secs = now.saturating_duration_since(self.at).as_secs_f64();
        if done <= self.done || secs <= 0.0 {
            return self;
        }
        let fresh = (done - self.done) as f64 / secs;
        let speed = if self.grown { self.speed * 0.7 + fresh * 0.3 } else { fresh };
        Self { done, at: now, grown: true, speed }
    }
    pub fn since(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_file_that_grows_is_under_way() {
        let at = Instant::now();
        let s = |n| at + Duration::from_secs(n);
        let old = Pace::new(500, at).next(500, s(3));
        assert!(!old.grown && old.since(s(20)) == Duration::from_secs(20), "left behind by a browser");
        let p = Pace::new(500, at).next(2500, s(2));
        assert_eq!((p.grown, p.speed, p.since(s(5))), (true, 1000.0, Duration::from_secs(3)));
        let load = |total| Load { source: "Firefox", name: "a.zip".into(), done: 2500, total, speed: p.speed };
        assert_eq!((load(10_000).part(), load(10_000).left()), (Some(0.25), Some(8)));
        assert_eq!((load(0).part(), load(0).left()), (None, None));
    }
    #[test]
    fn programs_are_not_opened_by_a_click() {
        assert!(["setup.exe", "photo.jpg.SCR", "tool.PS1", "game.url", "disk.iso"].iter().all(|n| starts_something(n)));
        assert!(["report.pdf", "exe", "notes.exe.txt", "archive.zip"].iter().all(|n| !starts_something(n)));
    }
    #[test]
    fn complete_when_it_gets_its_name() {
        assert!(complete("Unconfirmed 482913.crdownload", "report.pdf"));
        assert!(complete("setup.x7Kd.exe.part", "setup.exe"));
        assert!(!complete("Unconfirmed 482913.crdownload", "report.pdf.crdownload"), "still on its way");
        assert!(!complete("report.pdf", "report (old).pdf"), "somebody tidies up");
        assert!(!complete("~WRL0001.tmp", "~WRL0002.tmp"));
        assert!(!complete("~WRD0001.tmp", "letter.docx"), "Word saves a document like this");
        assert!(complete("3f2a9c1e-7b40.tmp", "report.pdf"));
    }
}
