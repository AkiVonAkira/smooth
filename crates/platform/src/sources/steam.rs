use crate::{
    apps::App,
    util::{read, reg_text},
};
use serde_json::{Map, Value};
use smooth_core::removal::Remove;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

fn space(s: &mut &str) {
    loop {
        *s = s.trim_start();
        if !s.starts_with("//") {
            return;
        }
        *s = s.split_once('\n').map_or("", |(_, rest)| rest);
    }
}

fn quoted(s: &mut &str) -> Option<String> {
    let mut chars = s.strip_prefix('"')?.chars();
    let mut value = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                *s = chars.as_str();
                return Some(value);
            }
            '\\' => match chars.next()? {
                c @ ('\\' | '"') => value.push(c),
                c => {
                    value.push('\\');
                    value.push(c);
                }
            },
            _ => value.push(c),
        }
    }
    None
}

fn object(s: &mut &str, depth: u8) -> Option<Value> {
    if depth > 16 {
        return None;
    }
    space(s);
    *s = s.strip_prefix('{')?;
    let mut values = Map::new();
    loop {
        space(s);
        if let Some(rest) = s.strip_prefix('}') {
            *s = rest;
            return Some(Value::Object(values));
        }
        let key = quoted(s)?.to_ascii_lowercase();
        space(s);
        let value = if s.starts_with('{') { object(s, depth + 1)? } else { Value::String(quoted(s)?) };
        values.insert(key, value);
    }
}

fn parse(mut s: &str, root: &str) -> Option<Value> {
    s = s.trim_start_matches('\u{feff}');
    space(&mut s);
    if !quoted(&mut s)?.eq_ignore_ascii_case(root) {
        return None;
    }
    object(&mut s, 0)
}

fn manifest(s: &str, apps: &Path) -> Option<App> {
    let data = parse(s, "AppState")?;
    let number = |key: &str| data[key].as_str()?.parse::<u32>().ok();
    let id = number("appid")?;
    let name = data["name"].as_str()?.trim();
    let lower = name.to_lowercase();
    if id == 0
        || number("stateflags")? & 4 == 0
        || name.is_empty()
        || lower.starts_with("proton ")
        || lower == "proton"
        || lower.starts_with("steamworks ")
        || lower.starts_with("steam linux runtime")
        || lower.ends_with(" dedicated server")
    {
        return None;
    }
    let dir = Path::new(data["installdir"].as_str()?);
    if dir.file_name()? != dir.as_os_str() {
        return None;
    }
    let place = apps.join("common").join(dir).to_string_lossy().replace('/', "\\");
    Some(App { id: format!("steam://rungameid/{id}"), name: name.into(), place, remove: Remove::Steam(id.to_string()), ..Default::default() })
}

fn libraries(s: &str) -> Vec<PathBuf> {
    let Some(data) = parse(s, "libraryfolders") else { return vec![] };
    data.as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter(|(k, _)| k.parse::<u32>().is_ok())
        .filter_map(|(_, v)| v["path"].as_str().or_else(|| v.as_str()))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect()
}

pub(crate) fn steam_libs() -> Vec<PathBuf> {
    let root = reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)\Steam"));
    let mut libs = libraries(&read(root.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default());
    if !libs.contains(&root) {
        libs.push(root);
    }
    libs
}

pub fn games() -> Vec<App> {
    let mut found = vec![];
    for lib in steam_libs() {
        let apps = lib.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&apps) else { continue };
        for entry in entries.flatten() {
            let file = entry.file_name();
            let file = file.to_string_lossy();
            if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                continue;
            }
            if let Some(game) = read(entry.path()).and_then(|s| manifest(&s, &apps)) {
                found.push(game);
            }
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found.dedup_by(|a, b| a.id == b.id);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn libraries_and_nested_apps() {
        let v = r#""libraryfolders" { "0" { "path" "D:\\Game Shelf" "apps" { "80000001" "234" } } "1" "E:\\More" }"#;
        assert_eq!(libraries(v), [PathBuf::from(r"D:\Game Shelf"), PathBuf::from(r"E:\More")]);
        assert!(libraries(&v[..v.len() - 2]).is_empty());
    }
    #[test]
    fn installed_games() {
        let acf = r#""AppState" { "appid" "80000001" "name" "Sky \"Run\"" "StateFlags" "6" "installdir" "Sky" }"#;
        let game = |s: &str| manifest(s, Path::new(r"D:\Games"));
        assert_eq!(game(acf).unwrap().id, "steam://rungameid/80000001");
        assert_eq!(game(acf).unwrap().name, "Sky \"Run\"");
        assert!(game(&acf.replace('6', "2")).is_none());
        for name in ["Proton Experimental", "Steamworks Common Redistributables"] {
            assert!(game(&acf.replace(r#"Sky \"Run\""#, name)).is_none());
        }
    }
}
