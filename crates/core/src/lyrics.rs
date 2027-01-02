//! The words of a song and when each line of them is sung.
use crate::search::encode;
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Seconds from the start.
    pub at: f64,
    /// Empty while nobody sings.
    pub text: String,
    /// When each word or syllable is sung, if that is known.
    pub words: Vec<Word>,
}
/// A word or a syllable of a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    /// Seconds from the start of the song.
    pub from: f64,
    pub to: f64,
    /// Where it ends in the text of the line, in bytes.
    pub end: usize,
}
/// One recording of a song.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub duration: f64,
    pub lines: Arc<[Line]>,
}

/// Seconds in `mm:ss`, `mm:ss.xx` or `mm:ss:xx`.
fn time(s: &str) -> Option<f64> {
    let (m, rest) = s.split_once(':')?;
    let m: u32 = m.trim().parse().ok()?;
    let s: f64 = rest.trim().replacen(':', ".", 1).parse().ok()?;
    (s.is_finite() && (0.0..60.0).contains(&s)).then_some(m as f64 * 60.0 + s)
}
/// Lines like `[01:02.50] words`, with several times in front if they are sung again.
pub fn parse(lrc: &str) -> Vec<Line> {
    let (mut out, mut offset) = (vec![], 0.0);
    // Some LRC text starts with the UTF-8 signature. It is not part of the first tag.
    for l in lrc.strip_prefix('\u{feff}').unwrap_or(lrc).lines() {
        let (mut rest, mut times) = (l.trim(), vec![]);
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(tag) {
                times.push(t);
            } else if let Some(ms) = tag.strip_prefix("offset:").and_then(|o| o.trim().parse::<i32>().ok()) {
                offset = ms as f64 / 1000.0;
            } else {
                break;
            }
            rest = after.trim_start();
        }
        out.extend(times.into_iter().map(|at| Line { at, text: rest.trim().to_string(), words: vec![] }));
    }
    // A positive offset means the words come sooner.
    out.iter_mut().for_each(|l| l.at = (l.at - offset).max(0.0));
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// The title without what shops and video sites add to it.
fn plain(title: &str) -> String {
    const WORDS: [&str; 8] = ["feat", "featuring", "ft", "audio", "áudio", "explicit", "4k", "hd"];
    const BEGINNINGS: [&str; 7] = ["official", "video", "vídeo", "clipe", "lyric", "remaster", "visuali"];
    let extra = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w) || BEGINNINGS.iter().any(|b| w.starts_with(b)));
    let mut t = title.trim().to_string();
    while let Some(open) = t.char_indices().filter(|c| matches!(c.1, '(' | '[')).map(|c| c.0).find(|i| extra(t[*i..].split([')', ']']).next().unwrap_or(""))) {
        let end = t[open..].find([')', ']']).map_or(t.len(), |e| open + e + 1);
        t.replace_range(open..end, "");
    }
    if let Some((song, more)) = t.rsplit_once(" - ") {
        if extra(more) {
            t = song.to_string();
        }
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        title.trim().to_string()
    } else {
        t
    }
}
/// Apple Music for Windows reports “artist — album” as the artist in its media session.
pub fn lookup_artist<'a>(app: &str, artist: &'a str) -> &'a str {
    if !app.eq_ignore_ascii_case("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App") {
        return artist;
    }
    match artist.split_once(" — ") {
        Some((name, album)) if !name.trim().is_empty() && !album.trim().is_empty() => name.trim(),
        _ => artist,
    }
}

/// The song and who sings it, without what does not belong to either; `None` for what is hardly one.
fn asked(title: &str, artist: &str, duration: f64) -> Option<(String, String)> {
    let artist = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim();
    if title.trim().is_empty() || artist.is_empty() || duration > 0.0 && !(40.0..1200.0).contains(&duration) {
        return None;
    }
    // Video sites put the artist in front, and some channels leave out the spaces of the name. This goes before
    // anything else is cut away: "Video Games" behind it is the song.
    let name = |s: &str| s.split_whitespace().collect::<String>().to_lowercase();
    let (artist, title) = title.split_once(" - ").filter(|(a, _)| name(a) == name(artist)).unwrap_or((artist, title));
    Some((plain(title), artist.trim().to_string()))
}
/// Where lrclib.net knows about a song.
pub fn address(title: &str, artist: &str, duration: f64) -> Option<String> {
    let (title, artist) = asked(title, artist, duration)?;
    Some(format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(&title), encode(&artist)))
}
/// The title without the guests Spotify names in it: "Song (with Somebody)".
fn alone(title: &str) -> &str {
    let lower = title.to_ascii_lowercase();
    [" (with ", " [with "].iter().filter_map(|w| lower.find(w)).min().map_or(title, |i| &title[..i])
}
/// Where lrc.red, which often knows when each word is sung, looks for a song.
pub fn word_address(title: &str, artist: &str, duration: f64) -> Option<String> {
    let (title, artist) = asked(title, artist, duration)?;
    Some(format!("https://lrc.red/match.json?track={}&artist={}&duration={}", encode(alone(&title)), encode(&artist), duration.round()))
}
/// Which of the songs in its answer this is: the first with that name that is as long. It also finds slower and faster ones,
/// and songs of somebody else. This is where its words are.
pub fn word_match(json: &str, title: &str, artist: &str, duration: f64) -> Option<String> {
    let name = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let (title, artist) = asked(title, artist, duration)?;
    let (title, artist) = (name(alone(&title)), name(&artist));
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let same = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && (a.contains(b) || b.contains(a));
    let hit = v["hits"].as_array()?.iter().find(|h| {
        let text = |k: &str| h[k].as_str().unwrap_or_default();
        name(alone(&plain(text("title")))) == title && same(&name(text("artist")), &artist) && h["duration"].as_f64().is_some_and(|d| (d - duration).abs() <= OFF)
    })?;
    let id = hit["isrc"].as_str().filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric()))?;
    Some(format!("https://lrc.red/s/{id}.song.json"))
}
const LONGEST: f64 = 86_400.0;
/// The song at that address.
pub fn word_song(json: &str) -> Option<Song> {
    let v: Value = serde_json::from_str(json).ok()?;
    let by_word = v["lyrics"]["sync"] == "word";
    let time = |x: &Value, k: &str| x[k].as_f64().filter(|t| (0.0..=LONGEST).contains(t));
    let line = |l: &Value| {
        let (at, text) = (time(l, "begin")?, l["text"].as_str()?.trim());
        let (mut words, mut end) = (vec![], 0);
        for s in l["words"].as_array().into_iter().flatten().filter_map(Value::as_array).flatten().filter(|_| by_word) {
            let of = || {
                let part = s["text"].as_str()?.trim();
                Some(Word { from: time(s, "begin")?, to: time(s, "end")?, end: end + text[end..].find(part)? + part.len() })
            };
            // Words that are not those of the line would light up the wrong ones.
            let before = words.last().map_or(at, |w: &Word| w.from);
            let Some(w) = of().filter(|w| before <= w.from && w.from <= w.to) else {
                words.clear();
                break;
            };
            end = w.end;
            words.push(w);
        }
        Some((Line { at, text: text.into(), words }, time(l, "end").unwrap_or(at)))
    };
    let mut all: Vec<(Line, f64)> = v["lyrics"]["lines"].as_array()?.iter().filter_map(line).filter(|l| !l.0.text.is_empty()).collect();
    all.sort_by(|a, b| a.0.at.total_cmp(&b.0.at));
    let mut lines: Vec<Line> = vec![];
    let mut done = f64::MAX;
    for (l, end) in all {
        // The last words do not stay while only the band plays.
        if l.at - done > 4.0 {
            lines.push(Line { at: done + 0.5, ..Default::default() });
        }
        done = end.max(l.at);
        lines.push(l);
    }
    (lines.len() > 1).then_some(Song { duration: v["duration"].as_f64()?, lines: lines.into() })
}
/// The recordings in an answer that say when each line is sung.
pub fn songs(json: &str) -> Vec<Song> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let song = |x: &Value| {
        let lines = parse(x["syncedLyrics"].as_str()?);
        (lines.len() > 1).then_some(Song { duration: x["duration"].as_f64()?, lines: lines.into() })
    };
    v.as_array().into_iter().flatten().filter_map(song).collect()
}
/// Another recording is off by more seconds than this.
const OFF: f64 = 3.0;
/// The recording that is as long as what is playing. In another one the words would come at the wrong time.
pub fn pick(songs: &[Song], duration: f64) -> Option<&Song> {
    let off = |s: &Song| (s.duration - duration).abs();
    songs.iter().filter(|s| duration > 0.0 && off(s) <= OFF).min_by(|a, b| off(a).total_cmp(&off(b)))
}
/// The line at `t`, unless the first one is still to come.
pub fn line_at(lines: &[Line], t: f64) -> Option<usize> {
    lines.partition_point(|l| l.at <= t).checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_lines_in_order() {
        let l = parse("[ar:Somebody]\n[00:12.50] First\n[01:02.00][00:30:25] Again \n[00:20.00]\nno time\n[99] [00:61.0] odd\n[00:01.5");
        let want = [(12.5, "First"), (20.0, ""), (30.25, "Again"), (62.0, "Again")];
        assert_eq!(l, want.map(|(at, text)| Line { at, text: text.into(), words: vec![] }));
        assert_eq!(parse("[offset:500]\n[00:02.00]a\n[00:00.10]b").iter().map(|l| l.at).collect::<Vec<_>>(), [0.0, 1.5]);
        assert_eq!([0.0, 12.5, 29.0, 500.0].map(|t| line_at(&l, t)), [None, Some(0), Some(1), Some(3)]);
    }
    #[test]
    fn a_utf8_bom_does_not_hide_the_first_lyric_or_offset() {
        let lines = "[00:01.00]first\r\n[00:02.00]second";
        assert_eq!(parse(&format!("\u{feff}{lines}")), parse(lines));
        let with_offset = format!("[offset:500]\r\n{lines}");
        assert_eq!(parse(&format!("\u{feff}{with_offset}")), parse(&with_offset));
        let answer = serde_json::json!([{"duration": 80.0, "syncedLyrics": format!("\u{feff}{lines}")}]);
        let recordings = songs(&answer.to_string());
        let recording = pick(&recordings, 80.0).expect("a two-line recording with a BOM is still synchronized");
        assert_eq!(&*recording.lines, parse(lines));
        assert_eq!(line_at(&recording.lines, 1.5), Some(0));
        assert_eq!(parse("[00:01.00]text\u{feff}here")[0].text, "text\u{feff}here", "only a leading BOM is removed");
    }
    #[test]
    fn asks_for_the_song_itself() {
        for (title, want) in [
            ("Song (feat. Other) [Official Video]", "Song"),
            ("Song - 2011 Remaster", "Song"),
            ("Song (Part 2)", "Song (Part 2)"),
            ("Song - Live", "Song - Live"),
            ("Canção (Clipe Oficial", "Canção"),
            ("(Official Video)", "(Official Video)"),
            ("Song (Defeated)", "Song (Defeated)"),
            ("Song (Remastered 2009) [HD]", "Song"),
        ] {
            assert_eq!(plain(title), want);
        }
        assert_eq!(address("Band - A Song (Official Audio)", "Band - Topic", 200.0).unwrap(), "https://lrclib.net/api/search?track_name=A%20Song&artist_name=Band");
        // The words that are cut away can also be a part of the song.
        assert_eq!(address("A Band - Video Games (Official Video)", "A Band", 200.0).unwrap(), "https://lrclib.net/api/search?track_name=Video%20Games&artist_name=A%20Band");
        // Such channels are written without spaces.
        assert_eq!(address("A Band - Song", "ABandVEVO", 200.0).unwrap(), "https://lrclib.net/api/search?track_name=Song&artist_name=A%20Band");
        assert_eq!((address("Talk", "", 200.0), address("Talk", "Channel", 5000.0), address(" ", "x", 200.0)), (None, None, None));
    }
    #[test]
    fn finds_the_song_whose_words_are_timed() {
        let hits = r#"{"hits":[{"isrc":"AA1","title":"A Song (Slowed)","artist":"One, Two","duration":200.0},{"isrc":"AA2","title":"A Song","artist":"Else","duration":200.0},
            {"isrc":"AA3","title":"A Song","artist":"One, Two","duration":250.0},{"isrc":"AA4","title":"A Song","artist":"One, Two","duration":201.2}]}"#;
        let found = |title: &str, duration| word_match(hits, title, "One", duration);
        assert_eq!(found("A Song (with Two)", 200.0).unwrap(), "https://lrc.red/s/AA4.song.json");
        assert_eq!((found("Another", 200.0), found("A Song", 300.0)), (None, None));
        assert_eq!(word_match(r#"{"hits":[{"isrc":"../x","title":"A","artist":"One","duration":200}]}"#, "A", "One", 200.0), None);
        assert_eq!(word_address("A Song (with Two)", "One", 200.4).unwrap(), "https://lrc.red/match.json?track=A%20Song&artist=One&duration=200");
    }
    #[test]
    fn knows_when_each_syllable_is_sung() {
        let s = word_song(
            r#"{"duration":60.5,"lyrics":{"sync":"word","lines":[
            {"begin":9.0,"end":10.0,"text":"Bye","words":[[{"begin":9.0,"end":10.0,"text":"other"}]]},
            {"begin":1.0,"end":3.0,"text":"You're sub\u00admissive ","words":[[{"begin":1.0,"end":1.5,"text":"You're"}],[{"begin":1.6,"end":2.0,"text":"sub"},{"begin":2.0,"end":3.0,"text":"missive"}]]}]}}"#,
        )
        .unwrap();
        assert_eq!(s.lines.iter().map(|l| (l.at, l.words.len())).collect::<Vec<_>>(), [(1.0, 3), (3.5, 0), (9.0, 0)]);
        let first = &s.lines[0];
        assert_eq!(first.words.iter().map(|w| &first.text[..w.end]).collect::<Vec<_>>(), ["You're", "You're sub", "You're sub\u{ad}missive"]);
        assert_eq!((word_song("<html>"), word_song(r#"{"duration":1,"lyrics":{"lines":[]}}"#)), (None, None));
        let odd = |from: &str, to: &str| {
            let words = format!(r#"[[{{"text":"One","begin":1,"end":2}},{{"text":"two","begin":{from},"end":{to}}}]]"#);
            word_song(&format!(r#"{{"duration":9,"lyrics":{{"sync":"word","lines":[{{"begin":1,"end":4,"text":"One two","words":{words}}},{{"begin":5,"end":6,"text":"x"}}]}}}}"#)).unwrap().lines[0]
                .words
                .len()
        };
        assert_eq!([odd("2", "3"), odd("2", "1e30"), odd("3", "2"), odd("0.5", "3")], [2, 0, 0, 0]);
    }
    #[test]
    fn apple_music_puts_the_album_in_the_artist_field() {
        let app = "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App";
        let artist = "Taylor Swift — evermore (deluxe version)";
        assert_eq!(address("champagne problems", lookup_artist(app, artist), 244.0), address("champagne problems", "Taylor Swift", 244.0));
        assert_eq!(lookup_artist(app, "Taylor Swift"), "Taylor Swift");
        assert_eq!(lookup_artist(app, "Artist — "), "Artist — ");
        assert_eq!(lookup_artist("OtherPlayer", artist), artist);
    }
    #[test]
    fn takes_the_recording_of_the_same_length() {
        let s = songs(
            r#"[{"duration":200.0,"syncedLyrics":"[00:01.00]a\n[00:02.00]b"},{"duration":203.4,"syncedLyrics":"[00:03.00]c\n[00:04.00]d"},{"duration":201,"syncedLyrics":null},{"duration":201,"syncedLyrics":""}]"#,
        );
        assert_eq!(s.len(), 2);
        assert_eq!([199.0, 202.9, 210.0, 0.0].map(|d| pick(&s, d).map(|s| s.lines[0].text.as_str())), [Some("a"), Some("c"), None, None]);
        assert!(songs("<html>").is_empty());
    }
}
