use crate::util::read;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

fn vaults(s: &str) -> Vec<PathBuf> {
    let Ok(data) = serde_json::from_str::<serde_json::Value>(s) else { return vec![] };
    data["vaults"].as_object().into_iter().flat_map(|v| v.values()).filter_map(|v| v["path"].as_str()).map(PathBuf::from).filter(|p| p.is_absolute()).collect()
}

pub struct Note {
    pub root: PathBuf,
    pub path: PathBuf,
}

pub fn notes() -> Vec<Note> {
    let Some(json) = std::env::var_os("APPDATA").and_then(|d| read(PathBuf::from(d).join(r"obsidian\obsidian.json"))) else { return vec![] };
    let mut notes = vec![];
    for root in vaults(&json) {
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                let path = entry.path();
                if meta.is_dir() {
                    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 && !matches!(entry.file_name().to_string_lossy().to_ascii_lowercase().as_str(), ".obsidian" | ".trash") {
                        dirs.push(path);
                    }
                } else if meta.is_file() && path.extension().is_some_and(|s| s.eq_ignore_ascii_case("md")) {
                    notes.push(Note { root: root.clone(), path });
                    if notes.len() == 20_000 {
                        return notes;
                    }
                }
            }
        }
    }
    notes
}

#[test]
fn vault_locations() {
    assert_eq!(vaults(r#"{"vaults":{"a":{"path":"C:\\Sample"},"b":{},"c":{"path":"relative"}}}"#), [PathBuf::from(r"C:\Sample")]);
    assert!(vaults("{").is_empty());
}
