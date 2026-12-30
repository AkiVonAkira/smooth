//! The releases of this fork, as our own release server lists them. Upstream's on GitHub are never read.
use super::{notes, Release, Version, LARGEST};
use serde_json::Value;

pub const BASE: &str = "https://releases.kayzel.com/smooth";
const PAGE: &str = "https://github.com/AkiVonAkira/smooth/commits/main";
const PLATFORM: &str = if cfg!(target_arch = "aarch64") { "windows-aarch64" } else { "windows-x86_64" };
const FILE: &str = "smooth.exe";

pub fn address(channel: &str) -> String {
    format!("{BASE}/{channel}/release.json?platform={PLATFORM}")
}

/// Whether an address is on our server, which alone may hear the key.
pub fn ours(url: &str) -> bool {
    url.strip_prefix(BASE).is_some_and(|path| path.starts_with('/'))
}

pub fn read(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let file = v.get("artifacts")?.as_array()?.iter().find(|a| text(a, "platform") == PLATFORM && text(a, "file") == FILE)?;
    let r = Release {
        version: Version::parse(&text(&v, "version"))?,
        notes: notes(&text(&v, "notes")),
        url: text(file, "url"),
        size: file.get("size")?.as_u64()?,
        sum: text(file, "sha256").to_lowercase(),
        page: PAGE.into(),
    };
    let there = r.url == format!("{BASE}/{}/{FILE}", r.version);
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (there && whole).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release::{self, Note};

    const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "version": "0.7.102", "date": "2026-12-30T06:00:00.000Z", "notes": "### New\n\n- Updates of our own\n",
            "artifacts": [{
                "platform": PLATFORM, "kind": "portable", "file": FILE, "size": 3000000, "sha256": SUM,
                "url": "https://releases.kayzel.com/smooth/0.7.102/smooth.exe",
            }],
        });
        change(&mut v);
        read(&v.to_string())
    }

    #[test]
    fn a_release_of_ours() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 7, 102), 3_000_000));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates of our own".into())]);
    }
    #[test]
    fn a_release_of_upstream_is_none_of_ours() {
        let name = if cfg!(target_arch = "aarch64") { "smooth-arm64.exe" } else { "smooth.exe" };
        let github = serde_json::json!({
            "tag_name": "v9.0.0", "draft": false, "prerelease": false, "body": "",
            "html_url": "https://github.com/fursonek/smooth/releases/tag/v9.0.0",
            "assets": [{
                "name": name, "size": 3000000, "digest": format!("sha256:{SUM}"),
                "browser_download_url": format!("https://github.com/fursonek/smooth/releases/download/v9.0.0/{name}"),
            }],
        })
        .to_string();
        assert!(release::read(&github).is_some(), "upstream's own reader takes it");
        assert_eq!(read(&github), None);
        for url in [
            "https://github.com/fursonek/smooth/releases/download/v0.7.102/smooth.exe",
            "https://releases.kayzel.com/romp/0.7.102/smooth.exe",
            "https://releases.kayzel.com/smooth/0.7.101/smooth.exe",
            "http://releases.kayzel.com/smooth/0.7.102/smooth.exe",
        ] {
            assert_eq!(answer(|v| v["artifacts"][0]["url"] = url.into()), None, "{url}");
        }
    }
    #[test]
    fn what_cannot_be_checked_is_not_offered() {
        assert_eq!(answer(|v| v["artifacts"][0]["sha256"] = "12".into()), None);
        assert_eq!(answer(|v| v["artifacts"][0]["size"] = 0.into()), None);
        assert_eq!(answer(|v| v["artifacts"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["artifacts"][0]["platform"] = "linux-x86_64".into()), None);
        assert_eq!(answer(|v| v["version"] = "0.7.1-kayzel.2".into()), None);
    }
    #[test]
    fn our_numbers_are_above_upstreams_until_its_middle_number_changes() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("0.7.101") > v("0.7.1") && v("0.7.101") > v("0.7.2") && v("0.7.101") > v("0.7.99"));
        assert!(v("0.7.102") > v("0.7.101") && v("0.7.201") > v("0.7.199") && v("0.7.1001") > v("0.7.999"));
        assert!(v("0.8.1") > v("0.7.9999"));
        assert!(v("0.8.0") > v("0.7.101"), "so only the address keeps upstream's 0.8.0 out");
    }
}
