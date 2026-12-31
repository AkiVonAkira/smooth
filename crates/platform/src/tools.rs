use crate::{keys, taskbar, util, wins};
use std::net::UdpSocket;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_B, VK_LCONTROL, VK_LSHIFT, VK_LWIN};

#[link(name = "dnsapi", kind = "raw-dylib")]
extern "system" {
    fn DnsFlushResolverCache() -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Explorer,
    Graphics,
    Temp,
    Icons,
    Address,
    Dns,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub title: &'static str,
    pub body: String,
    pub copy: Option<String>,
}

pub fn run(tool: Tool) -> Option<Told> {
    let told = |title, body: String| Some(Told { title, body, copy: None });
    const FAILED: &str = "That did not work";
    match tool {
        Tool::Explorer => {
            stop_explorer();
            // Windows usually starts it again by itself.
            start_explorer(Duration::from_secs(3));
            None
        }
        Tool::Graphics => {
            // The keys reach nobody while the menu is still open.
            std::thread::sleep(Duration::from_millis(50));
            (!keys::shortcut(&[VK_LWIN, VK_LCONTROL, VK_LSHIFT], VK_B)).then(|| Told { title: "Restart the graphics driver", body: FAILED.into(), copy: None })
        }
        Tool::Temp => {
            let mut done = Cleaned::default();
            for root in temp_folders() {
                clean(&root, SystemTime::now() - OLD, &mut done);
            }
            told("Old temporary files", if done.files == 0 { "Nothing to delete".into() } else { format!("{} files deleted, {} MB", done.files, done.bytes >> 20) })
        }
        Tool::Icons => {
            stop_explorer();
            // It holds on to the files for a moment.
            std::thread::sleep(Duration::from_millis(600));
            let n = std::env::var_os("LOCALAPPDATA").map_or(0, |p| forget_icons(Path::new(&p)));
            start_explorer(Duration::from_secs(2));
            told("Icons and thumbnails", if n == 0 { FAILED.into() } else { "Windows draws them anew".into() })
        }
        Tool::Address => {
            // Nothing is sent: a connection of this kind only tells which address would be used.
            let of = |own: &str, to: &str| {
                let s = UdpSocket::bind(own).ok()?;
                s.connect(to).ok()?;
                Some(s.local_addr().ok()?.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified()).map(|ip| ip.to_string())
            };
            let all: Vec<String> = [of("0.0.0.0:0", "1.1.1.1:80"), of("[::]:0", "[2606:4700:4700::1111]:80")].into_iter().flatten().collect();
            match all.first() {
                Some(first) => Some(Told { title: "IP address copied", body: all.join(" · "), copy: Some(first.clone()) }),
                None => told("IP address", "Not connected".into()),
            }
        }
        Tool::Dns => told("DNS cache", if unsafe { DnsFlushResolverCache() } != 0 { "Windows asks for every address anew".into() } else { FAILED.into() }),
    }
}

fn stop_explorer() {
    let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
    pids.dedup();
    for p in pids {
        wins::end(p);
    }
}
fn start_explorer(wait: Duration) {
    std::thread::sleep(wait);
    if taskbar::explorer_bars().is_empty() {
        util::run(&util::explorer(), "", false);
    }
}

/// What is younger may belong to a program that is still at work and does not hold the file open.
const OLD: Duration = Duration::from_secs(2 * 86400);
#[derive(Default)]
struct Cleaned {
    files: usize,
    bytes: u64,
}
fn temp_folders() -> Vec<PathBuf> {
    let Some(own) = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Temp")) else { return vec![] };
    if own.is_dir() {
        vec![own]
    } else {
        vec![]
    }
}
/// Links are left alone, or it would delete what they point to.
fn clean(dir: &Path, before: SystemTime, done: &mut Cleaned) {
    const LINK: u32 = 0x400;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
        if m.file_attributes() & LINK != 0 {
            continue;
        }
        let old = [m.modified(), m.created()].into_iter().all(|t| t.is_ok_and(|t| t < before));
        if m.is_dir() {
            clean(&e.path(), before, done);
            if old {
                let _ = std::fs::remove_dir(e.path());
            }
        } else if old && std::fs::remove_file(e.path()).is_ok() {
            done.files += 1;
            done.bytes += m.len();
        }
    }
}
fn is_picture_cache(name: &str) -> bool {
    let name = name.to_lowercase();
    name.ends_with(".db") && (name.starts_with("iconcache") || name.starts_with("thumbcache"))
}
fn forget_icons(local: &Path) -> usize {
    [local.to_path_buf(), local.join(r"Microsoft\Windows\Explorer")]
        .iter()
        .flat_map(std::fs::read_dir)
        .flatten()
        .flatten()
        .filter(|e| is_picture_cache(&e.file_name().to_string_lossy()) && std::fs::remove_file(e.path()).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_caches_of_pictures_go() {
        for (name, goes) in [("iconcache_32.db", true), ("ThumbCache_256.DB", true), ("IconCache.db", true), ("notes.db", false), ("iconcache_32.txt", false)] {
            assert_eq!(is_picture_cache(name), goes, "{name}");
        }
    }
    #[test]
    fn young_files_stay_in_the_temporary_folder() {
        let root = std::env::temp_dir().join(format!("smooth-tools-{}", std::process::id()));
        std::fs::create_dir_all(root.join("in")).unwrap();
        std::fs::write(root.join("in/a.tmp"), b"12345").unwrap();
        let mut done = Cleaned::default();
        clean(&root, SystemTime::now() - OLD, &mut done);
        assert!(done.files == 0 && root.join("in/a.tmp").exists());
        clean(&root, SystemTime::now() + Duration::from_secs(60), &mut done);
        assert_eq!((done.files, done.bytes), (1, 5));
        assert!(root.is_dir() && !root.join("in").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
