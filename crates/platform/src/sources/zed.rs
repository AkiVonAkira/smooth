use crate::{sqlite::Db, util::reg_text};
use std::path::PathBuf;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

pub fn executable() -> Option<PathBuf> {
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .filter_map(|h| reg_text(h, r"Software\Microsoft\Windows\CurrentVersion\App Paths\zed.exe", ""))
        .map(|s| PathBuf::from(s.trim_matches('"')))
        .chain(std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Programs\Zed\Zed.exe")))
        .find(|p| p.is_file())
}

fn paths(s: &str) -> impl Iterator<Item = PathBuf> + '_ {
    s.lines().map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn workspaces() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return vec![] };
    let rows = Db::open(&PathBuf::from(local).join(r"Zed\db\0-stable\db.sqlite"))
        .and_then(|db| db.rows(c"SELECT paths FROM workspaces WHERE remote_connection_id IS NULL ORDER BY timestamp DESC", 0))
        .unwrap_or_default();
    rows.iter().flat_map(|r| paths(&r[0])).filter(|p| p.is_dir()).collect()
}

pub fn projects(dirs: &[String]) -> Vec<PathBuf> {
    dirs.iter().filter(|d| std::path::Path::new(d).is_absolute()).flat_map(std::fs::read_dir).flatten().flatten().map(|entry| entry.path()).filter(|p| p.join(".git").exists()).collect()
}

#[test]
fn workspace_roots() {
    assert_eq!(paths("C:\\Two Words\nD:\\Sample\nrelative").collect::<Vec<_>>(), [PathBuf::from(r"C:\Two Words"), PathBuf::from(r"D:\Sample")]);
}
