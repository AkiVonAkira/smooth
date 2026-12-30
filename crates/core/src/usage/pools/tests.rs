//! `tests/t3` holds an answer of `t3 usage limits` with made-up addresses, one with what that has none of, and beside each what the functions of
//! T3 Code themselves make of it.
use super::*;

const SEEN: &str = include_str!("../../../tests/t3/usage-limits.json");
const SEEN_POOLS: &str = include_str!("../../../tests/t3/usage-limits.expected.json");
/// The same answer a little later, when the sessions have started over and nobody has read them again.
const LATER_POOLS: &str = include_str!("../../../tests/t3/usage-limits-later.expected.json");
const MIXED: &str = include_str!("../../../tests/t3/usage-limits-mixed.json");
const MIXED_POOLS: &str = include_str!("../../../tests/t3/usage-limits-mixed.expected.json");
const PLANS: &str = include_str!("../../../tests/t3/plans.json");
const RESETS: &str = include_str!("../../../tests/t3/resets.json");
const COPY: &str = include_str!("../../../tests/t3/own.json");
const SETTINGS: &str = include_str!("../../../tests/t3/settings.json");

fn at(json: &str) -> i64 {
    moment(&serde_json::from_str::<Value>(json).unwrap()["readAt"]).unwrap()
}
fn told() -> Plans {
    Plans::read(PLANS).unwrap()
}
fn close(a: f64, b: &Value) -> bool {
    (a - b.as_f64().unwrap()).abs() < 1e-5
}
fn compare_with_t3(json: &str, plans: &Plans, expected: &str, now: i64) {
    let ours = board(vec![], Some(&Report::read(json).unwrap()), plans, now).1.pools(|_| false, now);
    let theirs: Vec<Value> = serde_json::from_str(expected).unwrap();
    assert_eq!(ours.len(), theirs.len());
    for (p, t) in ours.iter().zip(&theirs) {
        assert_eq!(p.driver, t["driver"]);
        let mail = |i: usize| p.accounts[i].email.clone().unwrap();
        let standings = p.standings();
        assert_eq!(usable(&standings) as u64, t["usable"], "{}", p.driver);
        assert_eq!(next_free(&standings, now).map(|s| s * 1000), t["next"].as_i64(), "{}", p.driver);
        for (s, t) in standings.iter().zip(t["accounts"].as_array().unwrap()) {
            assert_eq!((mail(s.account), s.left.map(i64::from), p.accounts[s.account].plan.as_deref()), (t["email"].as_str().unwrap().into(), t["left"].as_i64(), t["plan"].as_str()));
        }
        let windows = t["windows"].as_array().unwrap();
        assert_eq!(p.windows.iter().map(|w| &w.label[..]).collect::<Vec<_>>(), windows.iter().map(|w| w["label"].as_str().unwrap()).collect::<Vec<_>>());
        for (w, t) in p.windows.iter().zip(windows) {
            let what = format!("{} {}", p.driver, w.label);
            assert_eq!((w.remaining, w.used), (t["remaining"].as_i64().unwrap() as i32, t["used"].as_i64().unwrap() as i32), "{what}");
            assert_eq!(w.pace.map(|p| format!("{p:?}").to_lowercase()).as_deref(), t["pace"].as_str(), "{what}");
            assert_eq!(w.pace_remaining.map(i64::from), t["paceRemaining"].as_i64(), "{what}");
            for (used, segments) in [(false, &t["segments"]), (true, &t["usedSegments"])] {
                let fill = w.fill(used, now);
                assert_eq!(fill.segments.len(), segments.as_array().unwrap().len(), "{what}");
                for (s, t) in fill.segments.iter().zip(segments.as_array().unwrap()) {
                    assert!(mail(s.account) == t["email"] && close(s.width, &t["width"]), "{what}: {s:?} is not {t}");
                }
            }
            let fill = w.fill(false, now);
            let unlimited: Vec<_> = fill.segments.iter().filter(|s| s.unlimited).map(|s| Value::from(mail(s.account))).collect();
            assert_eq!(unlimited, *t["unlimited"].as_array().unwrap(), "{what}");
            match (fill.next, &t["refill"]) {
                (None, Value::Null) => assert_eq!(fill.refill, 0.0),
                (Some(n), r) => assert!(n.at * 1000 == r["at"] && n.percent == r["percent"] && close(fill.refill, &r["width"]), "{what}: {fill:?} is not {r}"),
                x => panic!("{what}: {x:?}"),
            }
        }
    }
}

#[test]
fn pools_and_pace_are_those_of_t3s_own_functions() {
    compare_with_t3(SEEN, &told(), SEEN_POOLS, at(SEEN));
}
#[test]
fn what_was_used_stays_used_after_a_reset_as_in_t3s_own_functions() {
    compare_with_t3(SEEN, &told(), LATER_POOLS, moment(&"2026-12-30T04:00:00Z".into()).unwrap());
}
#[test]
fn plans_of_all_sizes_and_missing_clocks_count_as_in_t3s_own_functions() {
    compare_with_t3(MIXED, &Plans::default(), MIXED_POOLS, at(MIXED));
}

#[test]
fn reads_the_answer_of_t3() {
    let r = Report::read(SEEN).unwrap();
    let who: Vec<_> = r.accounts.iter().map(|a| (a.driver.as_str(), initials(a).unwrap(), a.caps.len(), a.spare.unwrap_or(0), plan_name(a))).collect();
    assert_eq!(
        who,
        [
            ("claudeAgent", "AE".into(), 3, 1, None),
            ("codex", "AE".into(), 2, 0, Some("Plus")),
            ("codex", "AE".into(), 1, 0, Some("Pro 100")),
            ("antigravity", "AE".into(), 4, 0, None),
            ("antigravity", "AE".into(), 4, 0, None)
        ]
    );
    assert!(r.hubs.is_empty(), "hub.example is only a name");
    let mut ids: Vec<_> = r.accounts.iter().map(|a| a.id.clone()).collect();
    assert!(ids.iter().all(|i| i.starts_with("t3-") && !i.contains('@')), "{ids:?}");
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 5);
    // Those windows do not say how long they are, only their names do.
    assert_eq!(r.accounts[3].caps.iter().map(|c| c.minutes).collect::<Vec<_>>(), [Some(300.0), Some(10080.0), Some(300.0), Some(10080.0)]);
}
#[test]
fn accounts_t3_reads_itself_keep_the_names_they_have_in_the_settings() {
    let of = |id: &str| {
        let json = format!(
            r#"{{"accounts":[{{"id":"env:{id}","driver":"claudeAgent","displayName":"Work","sourceLabel":null,"limits":{{"windows":[{{"id":"a","kind":"session","label":"Session","usedPercent":1}}]}}}}]}}"#
        );
        Report::read(&json).unwrap().accounts.remove(0).id
    };
    assert_eq!([of("claudeAgent"), of("claude_work")], ["claude", "claude_work"]);
}
#[test]
fn a_broken_or_missing_answer_gives_nothing() {
    for bad in ["", "null", "[]", "{}", "T3 Code is not running", r#"{"accounts":7}"#, &SEEN[..SEEN.len() / 2]] {
        assert_eq!(Report::read(bad), None);
    }
    let odd = r#"{"accounts":[7,{},{"id":"x","driver":"codex","limits":{"windows":[{"id":"a","kind":"weekly","label":"W","usedPercent":"NaN"}]}}],"quotaSources":[{"accounts":[{}]}],"notices":[1]}"#;
    assert_eq!(Report::read(odd), None);
    let (plans, b) = board(vec![], None, &Plans::default(), 0);
    assert!(plans.is_empty() && b == Board::default() && b.pools(|_| false, 0).is_empty());
    for bad in ["", "[]", r#"{"version":2,"plans":[]}"#, r#"{"version":1}"#] {
        assert_eq!(Plans::read(bad), None, "{bad}");
    }
}
#[test]
fn an_answer_nobody_can_read_is_not_an_empty_one() {
    for empty in [r#"{"accounts":[]}"#, r#"{"accounts":[],"quotaSources":[{"id":"q","label":"Q"}]}"#, r#"{"accounts":[{"id":"e:codex","driver":"codex","limits":{"windows":[]}}]}"#] {
        assert_eq!(Report::read(empty), Some(Report::default()), "{empty}");
    }
    // The names of what is in it have changed: in every account, or in every one of those that only have percentages.
    for changed in [
        SEEN.replace("\"usedPercent\"", "\"spent\""),
        SEEN.replace("\"driver\"", "\"service\""),
        SEEN.replace("\"gemini-", "7, \"was\": \"").replace("\"3p-", "7, \"was\": \""),
        SEEN.replace("\"quotaSources\": [", "\"quotaSources\": 7, \"were\": ["),
    ] {
        assert!(serde_json::from_str::<Value>(&changed).is_ok() && changed != SEEN);
        assert_eq!(Report::read(&changed), None);
    }
    // One of them alone does not take the others along.
    assert_eq!(Report::read(&SEEN.replacen("\"driver\"", "\"service\"", 1)).unwrap().accounts.len(), 4);
}
#[test]
fn plans_are_asked_for_only_where_an_address_is_given() {
    let of = |url: &str| plans_of(url);
    assert_eq!(of("https://hub.example").as_deref(), Some("https://hub.example/fork/t3-plans"));
    assert_eq!(of("HTTP://10.0.0.5:8317/fork/t3-quota?x=1").as_deref(), Some("http://10.0.0.5:8317/fork/t3-plans"));
    assert_eq!(of("http://[::1]:80/").as_deref(), Some("http://[::1]/fork/t3-plans"));
    assert_eq!(of("https://Hub.example:443").as_deref(), Some("https://hub.example/fork/t3-plans"));
    assert_eq!(of("http://hub.example:443").as_deref(), Some("http://hub.example:443/fork/t3-plans"));
    for no in ["hub.example", "Work v1.2", "", "https://", "ftp://hub.example", "file:///c:/x", "https://me:secret@hub.example", "https://hub.example:port", "https://a b/", "http://[x]/"] {
        assert_eq!(of(no), None, "{no}");
    }
    let given = SEEN.replace("\"sourceLabel\": \"hub.example\"", "\"sourceLabel\": \"hub.example\", \"origin\": \"http://hub.example\"");
    assert_eq!(Report::read(&given).unwrap().hubs, ["http://hub.example/fork/t3-plans"], "once for all its accounts");
}
#[test]
fn the_settings_of_t3_tell_the_hubs_but_no_key() {
    let all = Settings::read(SETTINGS.as_bytes());
    assert_eq!(all.sources.len(), 4);
    let key = "dummy-key-1";
    assert!(SETTINGS.contains(key) && !format!("{all:?}").contains(key) && !format!("{all:?}").contains("managementKey"));
    let hubs = |settings: &str| {
        let mut r = Report::read(SEEN).unwrap();
        r.add_hubs(settings.as_bytes());
        assert!(!format!("{r:?}").contains("dummy-key"));
        r.hubs
    };
    assert_eq!(hubs(SETTINGS), ["https://hub.example/fork/t3-plans"], "two share one, one is off and one is a file");
    for none in ["", "{}", "null", "[]", "not json", r#"{"usageLimitSources":{}}"#, r#"{"usageLimitSources":7}"#, r#"{"usageLimitSources":{"a":{"kind":"http"}}}"#, &SETTINGS[..200]] {
        assert!(hubs(none).is_empty(), "{none}");
    }
}
#[test]
fn an_offer_shows_while_it_runs() {
    let b = Board { promotions: told().promotions, ..Default::default() };
    let now = at(SEEN);
    let of = |driver, days| b.promotions(driver, now + days * DAY).map(|p| p.label.as_str()).collect::<Vec<_>>();
    assert_eq!(of("claudeAgent", 0), ["Holiday usage"]);
    assert_eq!((of("claudeAgent", 30), of("codex", 0), of("codex", 40)), (vec![], vec![], vec!["Later"]));
}
#[test]
fn all_offers_that_run_show() {
    let more = r#"{"version":1,"plans":[],"promotions":[
        {"driver":"codex","label":"One","multiplier":2,"endsAt":"2027-01-04T00:00:00Z"},
        {"driver":"claudeAgent","label":"Other","multiplier":2,"endsAt":"2027-01-04T00:00:00Z"},
        {"driver":"codex","label":"Two","multiplier":1.5,"startsAt":"2026-12-01T00:00:00Z","endsAt":"2027-01-09T00:00:00Z"}]}"#;
    let b = Board { promotions: Plans::read(more).unwrap().promotions, ..Default::default() };
    assert_eq!(b.promotions("codex", at(SEEN)).map(|p| (p.label.as_str(), p.multiplier)).collect::<Vec<_>>(), [("One", 2.0), ("Two", 1.5)]);
}

/// What somebody wrote down by hand.
const OWN: &str = r#"{"accounts":[
    {"name":"Codex Plus","maker":"Codex","windows":[{"used":99,"resets_at":"2026-12-30T02:04:30Z","minutes":300},{"used":60,"resets_at":"2027-01-04T23:34:00Z","minutes":10080}]},
    {"name":"Claude spare","maker":"Claude","windows":[{"used":50,"resets_at":"2026-12-30T04:00:00Z","minutes":300},{"used":10,"resets_at":"2027-01-01T00:00:00Z","minutes":10080},{"label":"Fable","used":40,"resets_at":"2027-01-01T00:00:00Z","minutes":10080}]},
    {"name":"Office","maker":"Printer","windows":[{"label":"Pages","used":30,"of":120}]},
    {"name":"Lab","maker":"Printer","windows":[{"label":"Pages","used":90}]},
    {"name":"Purse","balance":12.4,"currency":"USD"}]}"#;

#[test]
fn sources_of_ones_own_are_pools_too() {
    let now = at(SEEN);
    let (plans, b) = board(super::super::own(OWN, "f", now), None, &Plans::default(), now);
    assert_eq!(plans.len(), 5);
    let all = b.pools(|_| false, now);
    assert_eq!(all.iter().map(|p| (label(&p.driver), p.accounts.len(), p.windows.len())).collect::<Vec<_>>(), [("Claude", 1, 3), ("Codex", 1, 2), ("Printer", 2, 1), ("Purse", 1, 0)]);
    let pages = &all[2].windows[0];
    assert_eq!((&pages.label[..], pages.remaining, pages.pace), ("Pages", 43, None), "a quarter and nine tenths used");
    assert_eq!((all[1].accounts[0].plan.as_deref(), all[1].accounts[0].capacity), (Some("Plus"), Some(1.0)), "it is called like its plan");
    assert_eq!(all[2].accounts.iter().filter_map(initials).collect::<Vec<_>>(), ["L", "O"]);
    assert_eq!(all[0].windows.iter().map(|w| &w.id[..]).collect::<Vec<_>>(), ["five_hour", "seven_day", "seven_day_fable"]);
    assert!(all[3].accounts[0].balance.is_some());
}
#[test]
fn what_is_written_by_hand_joins_the_pools_of_t3_without_counting_twice() {
    let now = at(SEEN);
    let r = Report::read(SEEN).unwrap();
    let local = Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), windows: vec![Window { used: 3.0, length: 18000, ..Default::default() }], ..Default::default() };
    // As old as what T3 Code says, which then counts.
    let mut own = super::super::own(OWN, "f", r.accounts[1].seen);
    own.push(local);
    let (plans, b) = board(own, Some(&r), &told(), now);
    let all = b.pools(|_| false, now);
    assert_eq!(
        all.iter().map(|p| (label(&p.driver), p.accounts.len())).collect::<Vec<_>>(),
        [("Claude", 2), ("Codex", 2), ("Antigravity", 2), ("Printer", 2), ("Purse", 1)],
        "the spare Claude is another account"
    );
    assert!(plans.iter().any(|p| p.name == "Claude spare" && p.id == "f#Claude spare"));
    // The one T3 Code knows as well keeps its name and its place on the bar, and there is no second one.
    let codex: Vec<_> = plans.iter().filter(|p| p.maker == "Codex").map(|p| (&p.id[..2], &p.name[..])).collect();
    assert_eq!(codex, [("f#", "Codex Plus"), ("t3", "Codex Pro 100")]);
    assert_eq!(b.pools(|id| id == "f#Codex Plus", now)[1].accounts.len(), 1, "hidden there, hidden here");
    let two: Vec<_> = plans.iter().filter(|p| p.maker == "Antigravity").map(|p| &p.name[..]).collect();
    assert_eq!(two, ["Antigravity AE", "Antigravity AE"]);
    assert!(plans.iter().all(|p| !p.name.contains('@') && !p.id.contains('@')));
}
#[test]
fn another_service_is_only_the_same_account_if_both_clocks_agree() {
    let cap = |kind, at| Cap { id: String::new(), kind, label: String::new(), used: 0.0, resets_at: Some(at), minutes: None, worth: None };
    let of = |driver: &str, caps| Account { caps, ..Account::new("x", driver) };
    let t3 = of("antigravity", vec![cap(Kind::Session, 1000), cap(Kind::Weekly, 9000)]);
    assert!(same(&t3, &of("Gemini", vec![cap(Kind::Session, 1060), cap(Kind::Weekly, 9000)]), 0));
    assert!(!same(&t3, &of("Gemini", vec![cap(Kind::Weekly, 9000)]), 0));
    assert!(same(&t3, &of("antigravity", vec![cap(Kind::Weekly, 9000)]), 0));
    assert!(!same(&t3, &of("antigravity", vec![cap(Kind::Session, 1000), cap(Kind::Weekly, 7000)]), 0));
}
#[test]
fn the_newest_reading_counts_for_the_panel_and_the_bar() {
    let now = at(SEEN);
    // T3 Code reads this one itself, so the file it leaves on the disk has the same name.
    let r = Report::read(&SEEN.replacen("hub.example:account1@example.com\"", "claudeAgent\"", 1).replace("cliproxy-claudeAgent", "claudeAgent")).unwrap();
    assert_eq!(r.accounts[0].id, "claude");
    let seen = r.accounts[0].seen;
    let file = |used: f32, seen| {
        let window = |label: &str, length, used| Window { label: label.into(), used, length, resets_at: now + 3600, ..Default::default() };
        Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), windows: vec![window("", 18000, used), window("", 7 * DAY, 30.0)], seen, ..Default::default() }
    };
    let used = |file: Plan| {
        let (plans, b) = board(vec![file], Some(&r), &told(), now);
        let bar: Vec<_> = plans.iter().filter(|p| p.maker == "Claude").map(|p| (p.windows.iter().map(|w| w.used as i32).collect::<Vec<_>>(), p.seen, p.spare)).collect();
        assert_eq!(bar.len(), 1);
        let pool = b.pools(|_| false, now).remove(0);
        assert_eq!((pool.driver.as_str(), pool.accounts.len(), pool.accounts[0].seen), ("claudeAgent", 1, bar[0].1));
        assert_eq!(pool.windows.iter().map(|w| w.used).collect::<Vec<_>>(), bar[0].0, "both say the same");
        assert_eq!(bar[0].2, 1, "the reset that can still be used stays");
        bar[0].0.clone()
    };
    assert_eq!(used(file(55.0, seen + 60)), [55, 30, 0], "the file is newer, and does not speak of the third");
    assert_eq!(used(file(55.0, seen - 60)), [17, 24, 0], "the answer is newer");
    assert_eq!(used(file(55.0, seen)), [17, 24, 0]);
}
#[test]
fn a_newer_source_of_ones_own_counts_as_well() {
    let now = at(SEEN);
    let r = Report::read(SEEN).unwrap();
    let used = |seen| {
        let (plans, b) = board(super::super::own(OWN, "f", seen), Some(&r), &told(), now);
        let bar = plans.iter().find(|p| p.id == "f#Codex Plus").unwrap();
        let pool = b.pools(|_| false, now).into_iter().find(|p| p.driver == "codex").unwrap();
        let account = pool.accounts.iter().find(|a| a.id == "f#Codex Plus").unwrap();
        assert_eq!(account.caps.iter().map(|c| c.used as f32).collect::<Vec<_>>(), bar.windows.iter().map(|w| w.used).collect::<Vec<_>>());
        bar.windows.iter().map(|w| w.used).collect::<Vec<_>>()
    };
    assert_eq!((used(now + 3600), used(now + 60), used(now - DAY)), (vec![99.0, 60.0], vec![100.0, 61.0], vec![100.0, 61.0]), "T3 Code comes first as long as it looks");
}
#[test]
fn a_copy_of_what_t3_knows_changes_nothing() {
    let now = at(SEEN);
    let r = Report::read(SEEN).unwrap();
    let copy = || {
        let mut all = super::super::own(COPY, "f", now);
        all.retain(|p| p.name != "Claude Pro" && !p.name.contains("other"));
        all
    };
    let (_, alone) = board(vec![], Some(&r), &told(), now);
    let (plans, both) = board(copy(), Some(&r), &told(), now);
    let (alone, mut both) = (alone.pools(|_| false, now), both.pools(|_| false, now));
    assert_eq!(both.pop().map(|p| p.driver).as_deref(), Some("Printer"));
    assert_eq!(both.iter().map(|p| (&p.driver, &p.windows)).collect::<Vec<_>>(), alone.iter().map(|p| (&p.driver, &p.windows)).collect::<Vec<_>>());
    // On the bar and in the settings as well there is one of each.
    let named: Vec<_> = plans.iter().map(|p| (p.maker.as_str(), p.id.starts_with("f#"))).collect();
    assert_eq!(named, [("Claude Max 5x", true), ("Codex Plus", true), ("Codex Pro 100", true), ("Gemini AI Pro 1", true), ("Printer", true), ("Antigravity", false)]);
}
#[test]
fn an_account_t3_does_not_know_stays_beside_those_it_does() {
    let now = at(SEEN);
    let r = Report::read(SEEN).unwrap();
    let names = |r: &Report, own: Vec<Plan>| {
        let (plans, b) = board(own, Some(r), &told(), now);
        let pools = b.pools(|_| false, now);
        let shown: Vec<_> = pools.iter().flat_map(|p| &p.accounts).filter(|a| a.id.starts_with("f#")).map(|a| a.id[2..].to_string()).collect();
        assert!(shown.iter().all(|n| plans.iter().any(|p| p.name == *n)), "on the bar as well");
        (pools.iter().map(|p| p.accounts.len()).collect::<Vec<_>>(), shown)
    };
    let copy = || super::super::own(COPY, "f", now);
    let (all, shown) = names(&r, copy());
    assert_eq!(all, [2, 2, 3, 1]);
    assert!(["Claude Pro", "Antigravity other AI Pro 1"].iter().all(|n| shown.iter().any(|s| s == n)), "{shown:?}");
    // The last answer of T3 Code, kept from before a start, takes nothing away either.
    let (old, _) = Kept::read(&Kept::new(now, &r, &told()).text()).unwrap().open();
    assert_eq!(names(&old, copy()).0, all);
    let max = |resets_at: i64| Plan {
        id: format!("f#{resets_at}"),
        name: "Claude Max 5x".into(),
        maker: "Claude Max 5x".into(),
        windows: vec![Window { length: 7 * DAY, resets_at, ..Default::default() }],
        ..Default::default()
    };
    let of = |own| board(own, Some(&r), &told(), now).1.pools(|_| false, now)[0].accounts.len();
    assert_eq!([of(vec![max(0)]), of(vec![max(now + DAY)]), of(vec![max(0), max(1798930800)])], [2, 2, 2]);
}
#[test]
fn the_same_plan_without_a_clock_is_another_account() {
    let now = at(SEEN);
    let r = Report::read(SEEN).unwrap();
    let plus = |used: f32, resets_at: i64| Plan {
        id: "f#Codex Plus".into(),
        name: "Codex Plus".into(),
        maker: "Codex Plus".into(),
        windows: vec![Window { used, length: 7 * DAY, resets_at, ..Default::default() }],
        seen: now + DAY,
        ..Default::default()
    };
    let codex = |own| {
        let (plans, b) = board(vec![own], Some(&r), &told(), now);
        let week = |a: &Account| (a.id.starts_with("f#"), a.caps.iter().find(|c| c.kind == Kind::Weekly).unwrap().used as i32);
        let mut all: Vec<_> = b.pools(|_| false, now).into_iter().find(|p| p.driver == "codex").unwrap().accounts.iter().map(week).collect();
        all.sort();
        (all, plans.iter().filter(|p| p.maker.starts_with("Codex")).count())
    };
    assert_eq!(codex(plus(5.0, 0)), (vec![(false, 61), (false, 100), (true, 5)], 3), "nobody says that it is the Plus T3 Code knows");
    assert_eq!(codex(plus(5.0, 1799105632)), (vec![(false, 100), (true, 5)], 2), "the clock says it");
}
#[test]
fn accounts_of_ones_own_belong_to_the_service_in_their_name() {
    let now = at(SEEN);
    let (_, b) = board(super::super::own(COPY, "f", now), None, &Plans::default(), now);
    let pools = b.pools(|_| false, now);
    let all: Vec<_> = pools.iter().map(|p| (label(&p.driver), p.accounts.iter().filter_map(plan_name).collect::<Vec<_>>())).collect();
    assert_eq!(all, [("Claude", vec!["Pro", "Max 5x"]), ("Codex", vec!["Plus", "Pro 100"]), ("Antigravity", vec!["AI Pro 1", "other AI Pro 1"]), ("Printer", vec![])]);
    assert_eq!(pools[1].windows.iter().map(|w| (&w.label[..], w.members.len())).collect::<Vec<_>>(), [("Session", 2), ("Weekly", 2)], "5h and Week are the same limits");
    let of = |name| service(name);
    assert_eq!(
        [of("Claude Code"), of("chatgpt Plus"), of("Gemini"), of("Geminids"), of("Piano"), of("")],
        [Some(("claudeAgent", "")), Some(("codex", "Plus")), Some(("antigravity", "")), None, None, None]
    );
}
#[test]
fn resets_only_the_hub_knows_of_are_shown() {
    let now = at(SEEN);
    let mut plans = told();
    plans.add(Plans::read_resets(RESETS).unwrap());
    let spares = |json: &str, plans: &Plans| {
        Report::read(json)
            .unwrap()
            .accounts
            .into_iter()
            .map(|mut a| {
                plans.tell(&mut a);
                a.spare
            })
            .collect::<Vec<_>>()
    };
    // T3 Code says itself that Codex has none.
    let live = SEEN.replacen("\"resetCredits\"", "\"was\"", 1);
    let live = live.replacen("\"driver\": \"codex\",", "\"driver\": \"codex\", \"x\": 0,", 1);
    assert_eq!(spares(&live, &told())[0], None);
    assert_eq!(spares(&live, &plans)[0], Some(1));
    let (bar, _) = board(vec![], Some(&Report::read(&live).unwrap()), &plans, now);
    assert_eq!(bar[0].spare, 1);
    assert_eq!(Plans::resets_of("https://hub.example/fork/t3-plans"), "https://hub.example/fork/t3-resets");
    for bad in ["", "[]", r#"{"version":2,"accounts":[]}"#, r#"{"version":1}"#] {
        assert_eq!(Plans::read_resets(bad), None, "{bad}");
    }
    let own = Account { spare: Some(0), email: Some("account1@example.com".into()), ..Account::new("x", "claudeAgent") };
    let mut a = own.clone();
    plans.tell(&mut a);
    assert_eq!(a.spare, Some(0), "what T3 Code says itself stands");
}
#[test]
fn the_last_answer_is_kept_without_addresses() {
    let now = at(SEEN);
    let r = Report::read(SEEN).unwrap();
    let mut plans = told();
    plans.add(Plans::read_resets(RESETS).unwrap());
    let text = Kept::new(now, &r, &plans).text();
    assert!(!text.contains('@') && !text.contains("example"), "{text}");
    // Wherever T3 Code puts one, and also if nothing has cleaned it on the way.
    let (mail, link, key) = ("account4@example.com", "https://hub.example.com:8317/x?y=z", "sk-ab12cd34ef56ab12cd34ef56");
    let bad = format!("Work {mail} {link} {key}");
    let told_all = SEEN
        .replacen("\"displayName\": null", &format!("\"displayName\": \"{bad}\""), 1)
        .replacen("\"label\": \"Fable\"", &format!("\"label\": \"{bad}\""), 1)
        .replacen("\"id\": \"seven_day_fable\"", &format!("\"id\": \"{key}\""), 1)
        .replacen("ChatGPT Plus Subscription", &bad, 1)
        .replacen("\"notices\": [", &format!("\"notices\": [\"{bad}\", "), 1);
    let mut said = Report::read(&told_all).unwrap();
    let secrets = [mail, "account4", link, "hub.example", key, "ab12cd34"];
    let clean = |text: &str| secrets.iter().all(|s| !text.contains(s));
    assert_eq!((said.accounts[0].name.as_deref(), said.notices[0].as_str()), (Some("Work AE … …"), "Work AE … …"), "not on the screen either");
    said.accounts[0].name = Some(bad.clone());
    said.accounts[0].driver = bad.clone();
    said.accounts[0].plan = Some(bad.clone());
    said.accounts[0].id = mail.into();
    said.accounts[0].caps[0].label = bad.clone();
    said.accounts[0].caps[0].id = link.into();
    said.notices.push(bad.clone());
    let mut offers = plans.clone();
    offers.promotions[0].label = bad.clone();
    offers.promotions[0].driver = bad.clone();
    offers.plans[0].2 = bad;
    let dirty = Kept::new(now, &said, &offers).text();
    assert!(clean(&dirty) && !dirty.contains('@') && !dirty.contains("://") && !dirty.contains("notice"), "{dirty}");
    // Nothing gets into the file that is not named here.
    let mut keys = std::collections::BTreeSet::new();
    fn names(v: &Value, keys: &mut std::collections::BTreeSet<String>) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, v)| {
                keys.insert(k.clone());
                names(v, keys);
            }),
            Value::Array(a) => a.iter().for_each(|v| names(v, keys)),
            _ => {}
        }
    }
    names(&serde_json::from_str(&dirty).unwrap(), &mut keys);
    let named = "accounts at capacity driver ends face id kind known label limits minutes multiplier offers plan resets_at seen spare starts used";
    assert_eq!(keys.into_iter().collect::<Vec<_>>().join(" "), named);
    let kept = Kept::read(&text).unwrap();
    assert_eq!(kept.at, now);
    let (old, known) = kept.open();
    let show = |r: &Report, plans: &Plans| {
        let (bar, b) = board(vec![], Some(r), plans, now);
        let pools = b.pools(|_| false, now);
        let faces: Vec<_> = pools.iter().flat_map(|p| &p.accounts).map(|a| (initials(a), tint(a), plan_name(a).map(String::from), a.spare)).collect();
        let offers: Vec<_> = b.promotions.into_iter().map(|p| (p.driver, p.multiplier, p.starts, p.ends)).collect();
        (bar, pools.into_iter().map(|p| (p.driver, p.windows)).collect::<Vec<_>>(), faces, offers)
    };
    assert_eq!(show(&old, &known), show(&r, &plans), "after a start it looks as before");
    // The next answer comes before the hub has said again what it knows.
    assert_eq!(show(&r, &known), show(&r, &plans));
    assert!(Kept::read("").is_none() && Kept::read("{}").is_none());
}
#[test]
fn the_order_of_the_services_outlives_a_start() {
    let now = at(SEEN);
    let mut cfg = crate::config::Config::default();
    assert!(cfg.ai.order.is_empty());
    cfg.ai.order = ["antigravity", "gone", "claudeAgent"].map(String::from).into();
    let cfg: crate::config::Config = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
    let mut pools = board(super::super::own(COPY, "f", now), Some(&Report::read(SEEN).unwrap()), &told(), now).1.pools(|_| false, now);
    in_order(&mut pools, &cfg.ai.order);
    assert_eq!(pools.iter().map(|p| &p.driver[..]).collect::<Vec<_>>(), ["antigravity", "claudeAgent", "codex", "Printer"]);
}
#[test]
fn addresses_links_and_keys_are_scrubbed_and_words_are_not() {
    for (text, clean) in [
        ("<account1@example.com>, (Account2@Example.com)", "<AE>, (AE)"),
        ("account1%40example.com", "AE"),
        ("see https://hub.example.com/a?b=c.", "see …."),
        ("www.example.com hub.example.com/a 10.0.0.5:8317", "… … …"),
        ("http://me:secret@hub.example.com", "…"),
        ("Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0", "Bearer …"),
        ("key=1 token=abc", "… …"),
        ("Claude and GPT Session", "Claude and GPT Session"),
        ("GPT-5.6 v1.2 5h/7d hub.example: No.", "GPT-5.6 v1.2 5h/7d hub.example: No."),
        ("seven_day_oauth_applications", "seven_day_oauth_applications"),
        ("disk-space risk-free Task-based task-based-on-everything-there-is sk-short", "disk-space risk-free Task-based task-based-on-everything-there-is sk-short"),
        ("sk-abcdefghijklmnop (sk-ABCDEFGH_ijklmnop) key:sk-abcdefghijklmnop", "… (…) …"),
        ("", ""),
    ] {
        assert_eq!(scrub(text), clean);
        assert_eq!(scrub(clean), clean, "once is enough");
    }
}
#[test]
fn ids_are_scrubbed_whatever_they_begin_with() {
    let now = at(SEEN);
    for json in [SEEN, MIXED] {
        let r = Report::read(json).unwrap();
        for id in r.accounts.iter().flat_map(|a| a.caps.iter().map(|c| &c.id).chain([&a.id])) {
            assert_eq!(safe_id(id), *id, "the settings know it by that");
        }
    }
    let mut r = Report::read(SEEN).unwrap();
    for bad in ["t3-user@host", "t3-https://hub.example.com/x", "t3-sk-abcdefghijklmnop"] {
        let safe = safe_id(bad);
        assert!(safe != bad && safe == safe_id(&safe), "{safe}");
        r.accounts[0].id = bad.into();
        r.accounts[0].caps[0].id = bad.into();
        let text = Kept::new(now, &r, &told()).text();
        assert!(!text.contains(bad) && text.matches(&safe).count() == 3, "{text}");
    }
}
#[test]
fn addresses_are_never_shown() {
    let r = Report { notices: vec![scrub("hub · account1@example.com: Could not read limits."), "Antigravity: Could not read limits.".into(), "Cursor: No.".into()], ..Report::read(SEEN).unwrap() };
    let (_, b) = board(vec![], Some(&r), &told(), at(SEEN));
    let pools = b.pools(|_| false, at(SEEN));
    assert_eq!(b.notices(&pools).collect::<Vec<_>>(), ["hub · AE: Could not read limits.", "Cursor: No."], "Antigravity has numbers all the same");
}
#[test]
fn colours_of_accounts_are_those_of_t3() {
    // accountHue in UsageLimitsPooled.tsx.
    assert_eq!(["account1@example.com", "account2@example.com", "account3@example.com", ""].map(hue), [209, 82, 315, 0]);
}
