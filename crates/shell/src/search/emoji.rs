use super::*;

pub(super) fn results(q: &str) -> Vec<Hit> {
    let query = q.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    let mut hits = vec![];
    for line in include_str!("emoji.txt").lines() {
        let Some((symbol, name)) = line.split_once(' ') else { continue };
        let key = name.to_ascii_lowercase().replace('-', " ");
        if !query.split_whitespace().all(|w| key.contains(w)) {
            continue;
        }
        let score = if key == query {
            1000
        } else if key.starts_with(&query) {
            990
        } else {
            980
        };
        let mut h = hit(name, "", IconRef::Emoji(symbol), "Emoji", Act::Emoji(symbol), score);
        h.more.push((g::COPY, tr("Only copy"), Act::Copy(symbol.into())));
        hits.push(h);
    }
    sort(&mut hits);
    hits.truncate(crate::views::start::ROWS);
    hits
}

#[test]
fn short_names() {
    let mut unique = std::collections::HashSet::new();
    for line in include_str!("emoji.txt").lines() {
        let (symbol, name) = line.split_once(' ').unwrap();
        assert!(!name.is_empty() && unique.insert(symbol));
    }
    assert!(matches!(results("fire")[0].act, Act::Emoji("🔥")));
    assert!(matches!(results("heart on fire")[0].act, Act::Emoji("❤️‍🔥")));
    assert!(matches!(results("thumbs_up")[0].act, Act::Emoji("👍")));
}
