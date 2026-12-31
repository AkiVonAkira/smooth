//! Taken from damian5602/smooth by way of 123gg456atonix/smooth. Files are only read, and nothing runs while nothing is downloaded.
mod chromium;

use crate::Post;
use serde_json::Value;
use smooth_core::downloads::{Load, Pace};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Owned, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::FOLDERID_Downloads;

const LOOK: Duration = Duration::from_secs(1);
const STUCK: Duration = Duration::from_secs(15);

struct Entry {
    source: &'static str,
    current: PathBuf,
    target: PathBuf,
    total: u64,
}

fn local(path: &Path) -> bool {
    let Some(root) = path.to_str().and_then(|s| s.get(..3)) else { return false };
    path.is_absolute() && root.as_bytes()[1] == b':' && matches!(unsafe { GetDriveTypeW(&HSTRING::from(root)) }, 2 | 3 | 6)
}
fn read(path: &Path, limit: u64) -> Option<String> {
    let mut text = String::new();
    File::open(path).ok()?.take(limit + 1).read_to_string(&mut text).ok()?;
    (text.len() <= limit as usize).then_some(text)
}

/// Those of Firefox and its relatives. What was begun in a private window is left out.
fn firefox(app_data: &Path) -> Vec<Entry> {
    let mut out = vec![];
    for (source, rel) in [("Firefox", r"Mozilla\Firefox"), ("Zen", "zen"), ("LibreWolf", "LibreWolf"), ("Floorp", "Floorp"), ("Waterfox", "Waterfox")] {
        let root = app_data.join(rel);
        let ini = read(&root.join("profiles.ini"), 128 * 1024).unwrap_or_default();
        for path in ini.lines().filter_map(|l| l.trim().strip_prefix("Path=")).take(32) {
            let profile = root.join(path);
            if !local(&profile) || profile.components().any(|c| c == Component::ParentDir) {
                continue;
            }
            let data = read(&profile.join("downloads.json"), 4 * 1024 * 1024).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
            for row in data["list"].as_array().into_iter().flatten().take(256) {
                let over = row["canceled"] == true || row["succeeded"] == true || !row["errorObj"].is_null();
                if over || row["source"]["isPrivate"] == true || row["isPrivate"] == true {
                    continue;
                }
                let (Some(to), Some(part)) = (row["target"]["path"].as_str(), row["target"]["partFilePath"].as_str()) else { continue };
                if part.ends_with(".part") && local(Path::new(part)) && local(Path::new(to)) {
                    out.push(Entry { source, current: part.into(), target: to.into(), total: row["totalBytes"].as_u64().unwrap_or(0) });
                }
            }
        }
    }
    out
}

#[derive(Default)]
struct Files {
    chromium: chromium::Index,
    seen: HashMap<PathBuf, Pace>,
}
impl Files {
    fn look(&mut self, dir: &Path, now: Instant) -> (Vec<Load>, bool) {
        let ends = |end: &str| fs::read_dir(dir).into_iter().flatten().flatten().any(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case(end)));
        let mut all = if ends("part") { std::env::var_os("APPDATA").map(|d| firefox(Path::new(&d))).unwrap_or_default() } else { vec![] };
        if ends("crdownload") || ends("opdownload") {
            self.chromium.refresh(now);
            all.append(&mut self.chromium.files.iter().map(|e| Entry { source: e.source, current: e.current.clone(), target: e.target.clone(), total: e.total }).collect());
        } else {
            self.chromium = Default::default();
        }
        let mut was = std::mem::take(&mut self.seen);
        let (mut out, mut soon) = (vec![], false);
        for e in all {
            // The folder does not know how long a file is that is still being written, but the file itself does.
            let open = File::options().access_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(&e.current);
            let Some(done) = open.and_then(|f| f.metadata()).ok().filter(|m| m.is_file()).map(|m| m.len()) else { continue };
            let pace = was.remove(&e.current).unwrap_or_else(|| Pace::new(done, now)).next(done, now);
            soon |= pace.since(now) < STUCK;
            if pace.grown && pace.since(now) < STUCK {
                let name: String = e.target.file_name().unwrap_or_default().to_string_lossy().chars().filter(|c| !c.is_control()).take(120).collect();
                out.push(Load { source: e.source, name, done, total: e.total, speed: pace.speed });
            }
            self.seen.insert(e.current, pace);
        }
        (out, soon)
    }
}

struct Quit(Owned<HANDLE>);
unsafe impl Send for Quit {}
unsafe impl Sync for Quit {}
impl Quit {
    fn within(&self, time: Duration) -> bool {
        unsafe { WaitForSingleObject(*self.0, time.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}
static WATCH: Mutex<Option<Arc<Quit>>> = Mutex::new(None);
pub fn stop() {
    if let Some(quit) = WATCH.lock().unwrap().take() {
        let _ = unsafe { SetEvent(*quit.0) };
    }
}
/// Sleeps until something happens in the folder for downloads, and looks every second while something is being downloaded.
pub fn watch(post: Post<Vec<Load>>) {
    stop();
    let Ok(event) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else { return };
    let quit = Arc::new(Quit(unsafe { Owned::new(event) }));
    *WATCH.lock().unwrap() = Some(quit.clone());
    crate::util::thread("loading", move || {
        let Some(dir) = crate::apps::known_dir(&FOLDERID_Downloads).filter(|d| local(d)) else { return };
        let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE;
        let Ok(change) = (unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, what) }) else { return };
        let (mut files, mut told) = (Files::default(), vec![]);
        loop {
            let (now, soon) = files.look(&dir, Instant::now());
            if quit.within(Duration::ZERO) {
                break;
            }
            if now != told {
                told = now;
                post(told.clone());
            }
            if quit.within(LOOK) {
                break;
            }
            if soon {
                continue;
            }
            unsafe {
                if WaitForMultipleObjects(&[*quit.0, change], false, INFINITE).0 != WAIT_OBJECT_0.0 + 1 || FindNextChangeNotification(change).is_err() {
                    break;
                }
            }
        }
        unsafe {
            let _ = FindCloseChangeNotification(change);
        }
    });
}
