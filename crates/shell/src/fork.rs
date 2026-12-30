//! What makes this build ours and not upstream's: where its updates come from.
use crate::jobs::{Link, Msg};
use crate::update::Answer;
use smooth_core::release::feed;
use smooth_platform::util::thread;
use smooth_platform::web;
use windows::core::Result;
use windows::Win32::Foundation::E_INVALIDARG;

pub mod swap;

/// The releases of upstream lack what is in FORK.md, so none of them may take the place of this program.
pub const OURS: bool = true;
pub const ASKS: &str = "Asks releases.kayzel.com a few times a day; nothing is installed by itself";
pub const SILENT: &str = "releases.kayzel.com does not answer, or does not take the key in the file release-token";

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || link.send(Msg::Release(newest("stable", ask))));
}
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    if !feed::ours(url) {
        return Err(E_INVALIDARG.into());
    }
    let key = std::fs::read_to_string(crate::app::file("release-token")).unwrap_or_default();
    web::fetch_as(url, key.trim(), limit, so_far)
}
fn get(url: &str) -> Result<String> {
    fetch(url, 1 << 20, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
#[cfg(not(test))]
use get as ask;
#[cfg(test)]
use tests::ask;

fn newest(channel: &str, ask: impl Fn(&str) -> Result<String>) -> Answer {
    match ask(&feed::address(channel)) {
        Ok(t) => feed::read(&t).map_or(Answer::Nothing, Answer::Newest),
        Err(e) if web::missing(&e) || web::empty(&e) => Answer::Nothing,
        Err(_) => Answer::Silence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Update;
    use crate::update;
    use smooth_core::release::{Release, Version};
    use std::time::Duration;

    pub fn ask(url: &str) -> Result<String> {
        assert!(url.starts_with("https://releases.kayzel.com/smooth/stable/"), "{url}");
        let file = |platform| {
            let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
            format!(r#"{{"platform":"{platform}","file":"smooth.exe","size":3,"sha256":"{sum}","url":"https://releases.kayzel.com/smooth/0.7.9901/smooth.exe"}}"#)
        };
        Ok(format!(r#"{{"version":"0.7.9901","notes":"","artifacts":[{},{}]}}"#, file("windows-x86_64"), file("windows-aarch64")))
    }
    fn offered(version: Version) -> bool {
        let release = Release { version, notes: vec![], url: String::new(), size: 1, sum: String::new(), page: String::new() };
        Update { release: Some(release), ..Default::default() }.newer().is_some()
    }

    #[test]
    fn only_our_own_releases_are_looked_for() {
        let (link, answers) = Link::new(0);
        update::look(&link);
        let Ok(Msg::Release(Answer::Newest(r))) = answers.recv_timeout(Duration::from_secs(10)) else { panic!("our server was not asked") };
        assert_eq!(r.version, Version(0, 7, 9901));
        let github = r#"{"tag_name":"v9.0.0","assets":[{"name":"smooth.exe"}]}"#;
        assert!(matches!(newest("stable", |_| Ok(github.into())), Answer::Nothing));
    }
    #[test]
    fn the_key_goes_to_no_other_server() {
        for url in [
            "https://github.com/fursonek/smooth/releases/download/v9.0.0/smooth.exe",
            "https://releases.kayzel.com.example.com/smooth/0.7.102/smooth.exe",
            "https://releases.kayzel.com@example.com/smooth/0.7.102/smooth.exe",
            "https://releases.kayzel.com/smooth.example.com",
            "https://releases.kayzel.com/romp/stable/release.json",
            "http://releases.kayzel.com/smooth/0.7.102/smooth.exe",
        ] {
            assert_eq!(fetch(url, 10, |_| {}).unwrap_err().code(), E_INVALIDARG, "{url}");
        }
    }
    #[test]
    fn only_a_newer_version_is_offered() {
        let own = Version::own();
        assert!(offered(Version(own.0, own.1, own.2 + 1)));
        assert!(!offered(own) && !offered(Version(own.0, own.1, own.2 - 1)));
    }
    #[test]
    #[ignore = "asks the real server: SMOOTH_HOME names a folder with a release-token, SMOOTH_CHANNEL the channel"]
    fn the_release_on_the_server_is_whole_and_starts() {
        assert!(std::env::var_os("SMOOTH_HOME").is_some(), "never with the folder of the installed program");
        let channel = std::env::var("SMOOTH_CHANNEL").unwrap_or("stable".into());
        let Answer::Newest(r) = newest(&channel, get) else { panic!("{SILENT}") };
        println!("{channel} has {}, this is {}, offered: {}", r.version, Version::own(), offered(r.version));
        let (link, _answers) = Link::new(0);
        let bytes = update::bytes(&link, &r).unwrap();
        let exe = std::env::temp_dir().join(format!("smooth-feed-{}.exe", std::process::id()));
        std::fs::write(&exe, bytes).unwrap();
        let said = update::says(&exe, Duration::from_secs(20));
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(said, Some(format!("{} {}", smooth_core::APP, r.version)));
        println!("{} bytes with the sum {}, and it says {said:?}", r.size, r.sum);
    }
}
