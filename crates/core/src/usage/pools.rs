//! The accounts of one service as one pool, the way T3 Code counts them: how much of it is left, whether that lasts, and what comes back next.
//! The numbers follow `collectLimitPools` and what it needs in its `packages/shared/src/usageLimits.ts`, and `PoolSection` and `windowFill` in
//! `UsageLimitsPooled.tsx`. The tests compare them with what those answer. Kept apart from the rest of `usage`, which looks at each account alone.
use super::{moment, num, Money, Plan, Window};
use crate::date::DAY;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::io::Read;

mod kept;
pub use kept::Kept;

/// What the panel of the AI limits shows: a bar for all accounts of a service together, or a card for each account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    #[default]
    Pooled,
    Cards,
}

/// What T3 Code calls a service, how it is written, and what else people call it.
const DRIVERS: [(&str, &str, &[&str]); 11] = [
    ("claudeAgent", "Claude", &["claude code", "claude", "anthropic"]),
    ("codex", "Codex", &["openai", "chatgpt"]),
    ("antigravity", "Antigravity", &["gemini"]),
    ("cursor", "Cursor", &[]),
    ("grok", "Grok", &[]),
    ("githubCopilot", "GitHub Copilot", &["copilot"]),
    ("opencode", "OpenCode", &[]),
    ("muse", "Muse Code", &[]),
    ("kiro", "Kiro", &[]),
    ("pi", "Pi", &[]),
    ("fx", "fx", &[]),
];
/// The service a name begins with, and the rest of the name: `Codex Pro 100`, `Gemini AI Pro`.
fn service(name: &str) -> Option<(&'static str, &str)> {
    let name = name.trim();
    let rest = |word: &str| {
        let (start, rest) = name.split_at_checked(word.len())?;
        (start.eq_ignore_ascii_case(word) && !rest.starts_with(char::is_alphanumeric)).then(|| rest.trim())
    };
    DRIVERS.iter().find_map(|(d, label, more)| Some((*d, more.iter().chain([label, d]).find_map(|w| rest(w))?)))
}
/// The service somebody means, or what they wrote if it is none of those.
fn driver(maker: &str) -> String {
    service(maker).map_or(maker.trim(), |s| s.0).to_string()
}
/// The one behind an instance: `antigravity`, `codex_work`.
fn driver_of_instance(id: &str) -> Option<&'static str> {
    DRIVERS.iter().map(|d| d.0).find(|d| id.strip_prefix(d).is_some_and(|rest| rest.is_empty() || rest.starts_with(['_', '-'])))
}
pub fn label(driver: &str) -> &str {
    DRIVERS.iter().find(|d| d.0 == driver).map_or(driver, |d| d.1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Session,
    Weekly,
    Monthly,
    Other,
}
/// One limit of an account.
#[derive(Clone, Debug, PartialEq)]
pub struct Cap {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    /// Per cent.
    pub used: f64,
    /// Unix seconds, like all times here.
    pub resets_at: Option<i64>,
    pub minutes: Option<f64>,
    pub worth: Option<Money>,
}
/// What of it is written down for the next start is said in `kept`.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    /// The `Plan` it is on the bar and in the settings. Never the one T3 Code uses, which has an address in it.
    pub id: String,
    pub driver: String,
    pub name: Option<String>,
    /// Only for the initials, their colour and the plan. It is not shown and not written down.
    pub email: Option<String>,
    /// The initials and the colour, where the address is not known any more.
    face: Option<(String, u32)>,
    pub plan: Option<String>,
    /// How many times the smallest paid plan that is, if somebody said.
    pub capacity: Option<f64>,
    pub seen: i64,
    pub caps: Vec<Cap>,
    /// How often a limit can still be reset by hand, if somebody said.
    pub spare: Option<u32>,
    pub balance: Option<Money>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    /// Its place in the pool.
    pub account: usize,
    pub cap: Cap,
    pub refill: f64,
    /// It has no session of its own, so it takes part with all it has.
    pub unlimited: bool,
    /// Its part of the pool, 0–1.
    pub share: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Ahead,
    On,
    Under,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refill {
    pub at: i64,
    /// Per cent of the pool.
    pub percent: i32,
}
/// One limit of all the accounts together.
#[derive(Clone, Debug, PartialEq)]
pub struct Pooled {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub members: Vec<Member>,
    pub used: i32,
    pub remaining: i32,
    pub pace: Option<Pace>,
    /// Where an even pace would be by now, in per cent left.
    pub pace_remaining: Option<i32>,
    /// The next ones first.
    pub refills: Vec<Refill>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    pub driver: String,
    pub accounts: Vec<Account>,
    pub windows: Vec<Pooled>,
}

/// `Math.round`: a half goes up.
fn round(n: f64) -> i32 {
    (n + 0.5).floor() as i32
}
pub fn remaining(cap: &Cap) -> i32 {
    round(100.0 - cap.used.clamp(0.0, 100.0))
}
/// `usageLimitDisplayPercent`.
pub fn shown(remaining: i32, used: bool) -> i32 {
    if used {
        100 - remaining
    } else {
        remaining
    }
}
/// How much of its time has gone by, 0–1.
fn elapsed(cap: &Cap, now: i64) -> Option<f64> {
    let length = cap.minutes? * 60.0;
    let left = (cap.resets_at? - now) as f64;
    (length > 0.0).then(|| ((length - left) / length).clamp(0.0, 1.0))
}
fn pace(used: f64, elapsed: f64) -> Pace {
    match used - elapsed * 100.0 {
        gap if gap > 5.0 => Pace::Ahead,
        gap if gap < -5.0 => Pace::Under,
        _ => Pace::On,
    }
}

/// Plans T3 Code names, as multiples of the smallest one that costs something.
fn capacity(a: &Account, kind: Kind) -> f64 {
    let known = || {
        let plan = a.plan.as_deref()?;
        match a.driver.as_str() {
            "codex" => [("ChatGPT Plus Subscription", 1.0), ("ChatGPT Pro 100 Subscription", 5.0), ("ChatGPT Pro 200 Subscription", 20.0)].into_iter().find(|p| p.0 == plan).map(|p| p.1),
            // It calls the larger Max "Ultra".
            "claudeAgent" => [("Pro", 1.0), ("Max", 5.0), ("Ultra", 20.0)].into_iter().find(|p| p.0 == bare(plan, "Claude ")).map(|p| p.1),
            _ => None,
        }
    };
    match kind {
        Kind::Session | Kind::Weekly => a.capacity.filter(|c| *c > 0.0).or_else(known).unwrap_or(1.0),
        _ => 1.0,
    }
}
/// `Claude Max Subscription` without what every plan of that service has in its name.
fn bare<'a>(plan: &'a str, service: &str) -> &'a str {
    fn without<'a>(s: &'a str, part: &str, cut: impl Fn(&'a str, usize) -> Option<(&'a str, &'a str)>) -> &'a str {
        cut(s, part.len()).filter(|(_, p)| p.eq_ignore_ascii_case(part)).map_or(s, |(rest, _)| rest)
    }
    let s = without(plan, service, |s, n| s.split_at_checked(n).map(|(a, b)| (b, a)));
    without(s, " Subscription", |s, n| s.split_at_checked(s.len().checked_sub(n)?))
}
/// The plan of an account in a word or two; nothing if it says no more than the service.
pub fn plan_name(a: &Account) -> Option<&str> {
    let plan = a.plan.as_deref()?;
    let own = bare(bare(plan, "ChatGPT "), &format!("{} ", label(&a.driver))).trim();
    let says = |s: &str| !own.eq_ignore_ascii_case(s);
    (says("") && says("Subscription") && says(label(&a.driver))).then_some(own)
}

/// The two slots of Codex change their places, so only their kind counts. Its credits are something else.
fn pool_key(driver: &str, cap: &Cap) -> String {
    if driver == "codex" && cap.id != "individual" {
        format!("{:?}", cap.kind)
    } else {
        own_key(cap)
    }
}
fn own_key(cap: &Cap) -> String {
    format!("{:?}:{}", cap.kind, cap.id)
}

/// A session is worth nothing while the week behind it is used up.
fn member(a: &Account, account: usize, cap: &Cap, now: i64) -> Member {
    let is_week = |w: &&Cap| w.used >= 100.0 && if a.driver == "claudeAgent" { w.id == "seven_day" } else { a.driver == "codex" && w.kind == Kind::Weekly };
    let whole = |cap: Cap, refill| Member { account, cap, refill, unlimited: false, share: 0.0 };
    let Some(week) = a.caps.iter().find(is_week).filter(|_| cap.kind == Kind::Session) else { return whole(cap.clone(), cap.used) };
    let cutoff = now.max(a.seen);
    // Without a clock nobody knows when it can be used again.
    let (resets_at, refill) = match (week.resets_at, cap.resets_at) {
        (Some(w), Some(s)) if w > cutoff && s > cutoff => {
            if s <= w {
                (Some(w), 100.0)
            } else if cap.used >= 100.0 {
                (Some(s), 100.0)
            } else {
                (Some(w), 100.0 - cap.used.clamp(0.0, 100.0))
            }
        }
        _ => (None, 0.0),
    };
    // Nobody spent that session, so it has no pace either.
    whole(Cap { used: 100.0, resets_at, minutes: None, ..cap.clone() }, refill)
}

/// Adds up small numbers and large ones without losing the small ones (Neumaier).
fn sum(values: &[f64]) -> f64 {
    let (mut sum, mut lost) = (0.0f64, 0.0);
    for v in values {
        let next = sum + v;
        lost += if sum.abs() >= v.abs() { sum - next + v } else { v - next + sum };
        sum = next;
    }
    sum + lost
}

fn windows(accounts: &[Account], now: i64) -> Vec<Pooled> {
    let mut by_key: Vec<(String, Vec<Member>)> = vec![];
    for (i, a) in accounts.iter().enumerate() {
        for cap in &a.caps {
            let m = member(a, i, cap, now);
            let mut key = pool_key(&a.driver, &m.cap);
            if by_key.iter().any(|(k, all)| *k == key && all.iter().any(|m| m.account == i)) {
                key = own_key(&m.cap);
            }
            match by_key.iter_mut().find(|x| x.0 == key) {
                Some(x) => x.1.push(m),
                None => by_key.push((key, vec![m])),
            }
        }
    }
    uncapped(accounts, &mut by_key, now);
    let driver = accounts.first().map_or("", |a| a.driver.as_str());
    let mut all: Vec<Pooled> = by_key.into_iter().map(|(key, members)| pooled(accounts, key, members, now)).collect();
    all.sort_by(|a, b| compare(driver, (&a.id, a.kind, &a.label), (&b.id, b.kind, &b.label)));
    all
}
/// An account of Claude or Codex that has a week but no session has no limit there, so it counts as one that is full.
fn uncapped(accounts: &[Account], by_key: &mut [(String, Vec<Member>)], now: i64) {
    if !accounts.first().is_some_and(|a| ["codex", "claudeAgent"].contains(&a.driver.as_str())) {
        return;
    }
    let mut sessions = by_key.iter_mut().filter(|(_, m)| m[0].cap.kind == Kind::Session);
    let (Some((_, members)), None) = (sessions.next(), sessions.next()) else { return };
    let like = Cap { used: 0.0, resets_at: None, minutes: None, worth: None, ..members[0].cap.clone() };
    for (i, a) in accounts.iter().enumerate() {
        if members.iter().any(|m| m.account == i) || !a.caps.iter().any(|c| c.kind == Kind::Weekly) {
            continue;
        }
        let m = member(a, i, &like, now);
        members.push(Member { unlimited: m.cap.used == 0.0, ..m });
    }
}
fn pooled(accounts: &[Account], key: String, mut members: Vec<Member>, now: i64) -> Pooled {
    let first = members[0].cap.clone();
    let weights: Vec<f64> = members.iter().map(|m| capacity(&accounts[m.account], first.kind)).collect();
    let total: f64 = weights.iter().sum();
    // In the order of their size, so that the order of the resets does not change what is rounded.
    let mut spent: Vec<f64> = members.iter().zip(&weights).map(|(m, w)| m.cap.used * w).collect();
    spent.sort_by(f64::total_cmp);
    let used = (sum(&spent) / total).clamp(0.0, 100.0);
    // Only those with a clock have a pace.
    let timed: Vec<(f64, f64, f64)> = members.iter().zip(&weights).filter_map(|(m, w)| Some((m.cap.used, elapsed(&m.cap, now)?, *w))).collect();
    let weight: f64 = timed.iter().map(|t| t.2).sum();
    let mean = |of: fn(&(f64, f64, f64)) -> f64| timed.iter().map(|t| of(t) * t.2).sum::<f64>() / weight;
    let gone = (!timed.is_empty()).then(|| mean(|t| t.1));
    let mut refills: Vec<Refill> = members.iter().zip(&weights).filter_map(|(m, w)| Some(Refill { at: m.cap.resets_at?, percent: round(m.refill * w / total) })).collect();
    refills.sort_by_key(|r| r.at);
    members.iter_mut().zip(&weights).for_each(|(m, w)| m.share = w / total);
    Pooled {
        id: if accounts[members[0].account].driver == "codex" { key } else { first.id },
        kind: first.kind,
        label: first.label,
        members,
        used: round(used),
        remaining: round(100.0 - used),
        pace: gone.map(|g| pace(mean(|t| t.0), g)),
        pace_remaining: gone.map(|g| round((1.0 - g) * 100.0)),
        refills,
    }
}

type Named<'a> = (&'a str, Kind, &'a str);
/// Antigravity has a session and a week for its own models and for those of others, which stay together.
fn family((id, _, label): Named) -> (u8, String) {
    let label = label.trim().to_lowercase();
    let of_label = label.split_once(" · ").map(|x| x.0).or_else(|| [" session", " weekly"].iter().find_map(|end| label.strip_suffix(end))).map(str::trim).filter(|l| !l.is_empty());
    let of_id = id.rsplit_once('-').filter(|(a, b)| !a.is_empty() && !b.is_empty()).map(|x| x.0.to_lowercase());
    let is = |of: &str| of_id.as_deref().is_some_and(|i| i == of || i.starts_with(&format!("{of}-")));
    if is("gemini") || label == "session" || label == "weekly" || label.starts_with("gemini ") || of_label.is_some_and(|l| l.starts_with("gemini")) {
        return (0, of_id.unwrap_or("gemini".into()));
    }
    if is("3p") || label.starts_with("claude and gpt ") || of_label.is_some_and(|l| l.contains("claude") || l.contains("gpt")) {
        return (1, of_id.unwrap_or("3p".into()));
    }
    (2, of_id.or_else(|| of_label.filter(|l| *l != "antigravity").map(String::from)).unwrap_or(id.to_lowercase()))
}
fn compare(driver: &str, a: Named, b: Named) -> Ordering {
    if driver == "antigravity" {
        return family(a).cmp(&family(b)).then(a.1.cmp(&b.1)).then_with(|| a.0.cmp(b.0));
    }
    a.1.cmp(&b.1)
}

/// `collectLimitPools`: accounts by service, in the order of first sight. The one whose first limit starts over soonest comes first.
pub fn pools(accounts: &[Account], now: i64) -> Vec<Pool> {
    let mut by_driver: Vec<(String, Vec<Account>)> = vec![];
    for a in accounts {
        match by_driver.iter_mut().find(|x| x.0 == a.driver) {
            Some(x) => x.1.push(a.clone()),
            None => by_driver.push((a.driver.clone(), vec![a.clone()])),
        }
    }
    let pool = |(driver, mut accounts): (String, Vec<Account>)| {
        let named = |c: &&Cap, d: &&Cap| compare(&driver, (&c.id, c.kind, &c.label), (&d.id, d.kind, &d.label));
        let first = accounts.iter().flat_map(|a| &a.caps).min_by(named).map(|c| pool_key(&driver, c));
        let reset = |a: &Account| {
            let cap = a.caps.iter().find(|c| Some(pool_key(&driver, c)) == first)?;
            member(a, 0, cap, now).cap.resets_at
        };
        let name = |a: &Account| a.name.as_ref().or(a.email.as_ref()).unwrap_or(&a.id).to_lowercase();
        accounts.sort_by_cached_key(|a| (reset(a).unwrap_or(i64::MAX), name(a), a.id.clone()));
        let windows = display(&driver, windows(&accounts, now), &accounts);
        Pool { driver, accounts, windows }
    };
    by_driver.into_iter().map(pool).collect()
}
/// `displayLimitWindows`: of Cursor's three the sum is left out where it says nothing new.
fn display(driver: &str, mut all: Vec<Pooled>, accounts: &[Account]) -> Vec<Pooled> {
    const ORDER: [&str; 3] = ["totalPercentUsed", "autoPercentUsed", "apiPercentUsed"];
    if driver != "cursor" {
        return all;
    }
    let [total, auto, api] = ORDER.map(|id| all.iter().find(|w| w.id == id));
    let twice = |(t, a): (&Pooled, &Pooled)| {
        let same = |m: &Member| accounts[m.account].caps.iter().any(|c| c.id == a.id && c.kind == a.kind && c.used == m.cap.used && c.resets_at == m.cap.resets_at);
        all.len() == 2 && t.members.len() == a.members.len() && t.members.iter().all(same)
    };
    if auto.is_some() && api.is_some() || total.zip(auto).is_some_and(twice) {
        all.retain(|w| w.id != ORDER[0]);
    }
    all.sort_by_key(|w| ORDER.iter().position(|id| *id == w.id).unwrap_or(ORDER.len()));
    all
}

/// How an account is doing: its limit with the least left, for once that is empty the account is out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub account: usize,
    pub left: Option<i32>,
    resets_at: Option<i64>,
}
impl Pool {
    /// The one with the most left first.
    pub fn standings(&self) -> Vec<Standing> {
        let of = |account: usize| {
            let own = self.windows.iter().filter_map(|w| w.members.iter().find(|m| m.account == account));
            let lowest = own.min_by_key(|m| remaining(&m.cap));
            Standing { account, left: lowest.map(|m| remaining(&m.cap)), resets_at: lowest.and_then(|m| m.cap.resets_at) }
        };
        let mut all: Vec<_> = (0..self.accounts.len()).map(of).collect();
        all.sort_by_key(|s| -s.left.unwrap_or(-1));
        all
    }
}
pub fn usable(all: &[Standing]) -> usize {
    all.iter().filter(|s| s.left != Some(0)).count()
}
/// When the next one that is out gets something back.
pub fn next_free(all: &[Standing], now: i64) -> Option<i64> {
    all.iter().filter(|s| s.left == Some(0)).filter_map(|s| s.resets_at).filter(|at| *at > now).min()
}

/// The part of a bar that belongs to one account.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub account: usize,
    /// Of its own limit, in per cent, and of the whole bar.
    pub left: i32,
    pub width: f64,
    pub unlimited: bool,
}
/// What a bar shows, in per cent of its width.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub segments: Vec<Segment>,
    /// What comes back next, behind the segments.
    pub refill: f64,
    pub next: Option<Refill>,
    pub percent: i32,
    pub pace: Option<i32>,
}
impl Pooled {
    /// `windowFill`. `used`: the numbers say what is spent instead of what is left.
    pub fn fill(&self, used: bool, now: i64) -> Fill {
        let segment = |m: &Member| {
            let left = remaining(&m.cap);
            Segment { account: m.account, left, width: shown(left, used) as f64 * m.share, unlimited: m.unlimited }
        };
        let mut segments: Vec<_> = self.members.iter().map(segment).collect();
        segments.sort_by(|a, b| b.width.total_cmp(&a.width));
        let next = self.refills.iter().find(|r| r.at > now && r.percent > 0).copied();
        let filled: f64 = segments.iter().map(|s| s.width).sum();
        Fill {
            refill: next.filter(|_| !used).map_or(0.0, |n| (n.percent as f64).min(100.0 - filled).max(0.0)),
            percent: shown(self.remaining, used),
            pace: self.pace_remaining.map(|p| shown(p, used)),
            segments,
            next,
        }
    }
    /// Nothing is spent and no clock runs, so its time has not begun.
    pub fn waits(&self) -> bool {
        self.pace.is_none() && self.members.iter().all(|m| m.cap.used == 0.0 && m.cap.resets_at.is_none())
    }
}

/// `accountInitials` for an address. A name gives the first letters of its first word and its last.
pub fn initials(a: &Account) -> Option<String> {
    if let (None, Some(f)) = (&a.email, &a.face) {
        return Some(f.0.clone());
    }
    let first = |s: &str| s.chars().next().map(String::from).unwrap_or_default();
    let letters = match (&a.email, &a.name) {
        (Some(e), _) => {
            let mut parts = e.split('@');
            [parts.next(), parts.next()].into_iter().flatten().map(first).collect::<String>()
        }
        (None, Some(n)) if !n.eq_ignore_ascii_case(label(&a.driver)) => {
            // What all accounts of a service have in their names says nothing.
            let mut words = service(n).map_or(n.as_str(), |s| s.1).split_whitespace();
            [words.next(), words.next_back()].into_iter().flatten().map(first).collect()
        }
        _ => return None,
    };
    Some(if letters.is_empty() { "?".into() } else { letters.to_uppercase() })
}
/// The colour behind the initials, as an angle.
pub fn tint(a: &Account) -> u32 {
    match (&a.email, &a.face) {
        (None, Some(f)) => f.1,
        _ => hue(a.email.as_deref().or(a.name.as_deref()).unwrap_or_default()),
    }
}
fn face(a: &Account) -> Option<(String, u32)> {
    Some((initials(a)?, tint(a)))
}
/// `accountHue`, in degrees.
fn hue(who: &str) -> u32 {
    who.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32)).unsigned_abs() % 360
}

/// What `t3 usage limits` prints. T3 Code has already put together what it knows about one account from more than one place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub accounts: Vec<Account>,
    pub notices: Vec<String>,
    /// Where the plans of its accounts may be asked for.
    pub hubs: Vec<String>,
}
impl Report {
    /// `None` if this is no such answer. One without accounts is.
    pub fn read(json: &str) -> Option<Report> {
        let v: Value = serde_json::from_str(json.trim()).ok()?;
        let list = |v: &Value, k: &str| v.get(k).map_or(Some(vec![]), |l| l.as_array().cloned());
        let (own, sources) = (v.get("accounts")?.as_array()?, list(&v, "quotaSources")?);
        let mut accounts = readable(own.iter().map(account).collect())?;
        let mut quotas = vec![];
        for s in &sources {
            quotas.extend(list(s, "accounts")?.iter().map(|a| quota(s, a)));
        }
        accounts.extend(readable(quotas)?);
        let mut hubs: Vec<String> = own.iter().chain(&sources).flat_map(|x| ["origin", "endpoint"].map(|k| plans_of(text(x, k)?))).flatten().collect();
        hubs.sort();
        hubs.dedup();
        let notices = list(&v, "notices").unwrap_or_default().iter().filter_map(Value::as_str).map(scrub).collect();
        Some(Report { accounts, notices, hubs })
    }
}
/// A source of limits in the settings of T3 Code. There is a key beside these, which is passed over while reading and must not get a field here.
#[derive(Debug, Deserialize)]
struct Source {
    kind: String,
    url: String,
    #[serde(default = "yes")]
    enabled: bool,
}
fn yes() -> bool {
    true
}
#[derive(Debug, Default, Deserialize)]
struct Settings {
    #[serde(default, rename = "usageLimitSources")]
    sources: BTreeMap<String, Source>,
}
impl Settings {
    /// Straight from the file, so that no copy of the whole is kept. Whatever is not as expected is as good as nothing.
    fn read(file: impl Read) -> Settings {
        serde_json::from_reader(std::io::BufReader::new(file)).unwrap_or_default()
    }
}
impl Report {
    /// Adds the hubs whose addresses stand in the settings of T3 Code, each one once.
    pub fn add_hubs(&mut self, settings: impl Read) {
        let sources = Settings::read(settings).sources.into_values();
        self.hubs.extend(sources.filter(|s| s.enabled && ["cliproxy", "http"].contains(&&s.kind[..])).filter_map(|s| plans_of(s.url.trim())));
        self.hubs.sort();
        self.hubs.dedup();
    }
}
/// Those with limits. `None` if there are some and not one of them can be read: then they are written in a new way, and nobody knows what they say.
fn readable(all: Vec<Option<Account>>) -> Option<Vec<Account>> {
    let some = !all.is_empty();
    let read: Vec<_> = all.into_iter().flatten().collect();
    (!some || !read.is_empty()).then(|| read.into_iter().filter(|a| !a.caps.is_empty()).collect())
}
fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str().map(str::trim).filter(|t| !t.is_empty())
}
/// A text without what nobody should see or find in a file: the initials take the place of an address, and nothing that of a link or a key.
fn scrub(text: &str) -> String {
    let word = |w: &str| {
        let core = w.trim_matches(|c: char| !c.is_alphanumeric());
        let small = core.to_lowercase().replace("%40", "@");
        let hides = if is_link(&small) || is_key(&small) {
            "…".into()
        } else if small.contains('@') {
            initials(&Account { email: Some(small), ..Account::new("", "") }).unwrap_or_default()
        } else {
            return w.to_string();
        };
        w.replacen(core, &hides, 1)
    };
    text.split(char::is_whitespace).map(word).collect::<Vec<_>>().join(" ")
}
/// `https://…`, `www.…`, and a host with a port or a path behind it.
fn is_link(word: &str) -> bool {
    let host = |h: &str| h.contains('.') && h.chars().all(|c| c.is_alphanumeric() || ".-".contains(c));
    let port = |p: &str| p.starts_with(|c: char| c.is_ascii_digit());
    word.contains("://") || word.starts_with("www.") || word.split_once('/').is_some_and(|x| host(x.0)) || word.split_once(':').is_some_and(|x| host(x.0) && port(x.1))
}
/// Something long with digits in it that nobody would call a word, or what says itself that it is one.
fn is_key(word: &str) -> bool {
    let says = ["sk-", "key=", "token=", "secret=", "password=", "apikey="].iter().any(|k| word.contains(k));
    says || word.split(|c: char| !(c.is_ascii_alphanumeric() || "-_.+/=~".contains(c))).any(|run| run.len() >= 20 && run.contains(|c: char| c.is_ascii_digit()))
}
/// An id that is no secret stays as it is, for the settings and the pools know it by that.
fn safe_id(id: &str) -> String {
    if id.starts_with("t3-") || scrub(id) == id {
        id.into()
    } else {
        hidden(id)
    }
}
impl Account {
    fn new(id: impl Into<String>, driver: &str) -> Account {
        Account { id: id.into(), driver: driver.into(), name: None, email: None, face: None, plan: None, capacity: None, seen: 0, caps: vec![], spare: None, balance: None }
    }
}
fn cap(w: &Value) -> Option<Cap> {
    let kind = match text(w, "kind")? {
        "session" => Kind::Session,
        "weekly" => Kind::Weekly,
        "monthly" => Kind::Monthly,
        _ => Kind::Other,
    };
    Some(Cap {
        id: safe_id(text(w, "id")?),
        kind,
        label: scrub(text(w, "label")?),
        used: num(w, &["usedPercent"])?,
        resets_at: w.get("resetsAt").and_then(moment),
        minutes: num(w, &["windowDurationMins"]),
        worth: None,
    })
}
fn caps(v: &Value) -> Option<Vec<Cap>> {
    let all = v.get("windows")?.as_array()?;
    let read: Vec<_> = all.iter().filter_map(cap).collect();
    (all.is_empty() || !read.is_empty()).then_some(read)
}
fn account(v: &Value) -> Option<Account> {
    let (driver, limits, whole) = (text(v, "driver")?, v.get("limits")?, text(v, "id")?);
    // In front stands the computer. What T3 Code reads itself is called like its file, see `t3`.
    let own = whole.split_once(':').map_or(whole, |x| x.1);
    let id = match own {
        "claudeAgent" => "claude".into(),
        i if text(v, "sourceLabel").is_none() => safe_id(i),
        i => hidden(i),
    };
    Some(Account {
        name: text(v, "displayName").map(scrub),
        email: text(v, "email").map(String::from),
        plan: text(v, "plan").map(scrub),
        seen: limits.get("checkedAt").and_then(moment).unwrap_or(0),
        spare: limits.pointer("/resetCredits/availableCount").and_then(Value::as_u64).map(|n| n as u32),
        caps: caps(limits)?,
        ..Account::new(id, driver)
    })
}
/// An account of a source that only knows percentages.
fn quota(source: &Value, v: &Value) -> Option<Account> {
    let (id, name) = (text(v, "id")?, text(v, "label")?);
    let driver = text(v, "providerInstanceId").and_then(driver_of_instance).or_else(|| text(source, "label")).unwrap_or("T3 Code");
    let mut caps = caps(v)?;
    for c in caps.iter_mut().filter(|c| c.minutes.is_none()) {
        c.minutes = named_minutes(c);
    }
    if driver == "antigravity" {
        caps.sort_by(|a, b| compare(driver, (&a.id, a.kind, &a.label), (&b.id, b.kind, &b.label)));
    }
    let mail = name.contains('@');
    Some(Account {
        name: (!mail).then(|| scrub(name)),
        email: mail.then(|| name.into()),
        seen: source.get("checkedAt").and_then(moment).unwrap_or(0),
        caps,
        ..Account::new(hidden(&format!("{}:{id}", text(source, "id").unwrap_or_default())), &scrub(driver))
    })
}
/// `quotaWindowMinutes`: how long a limit lasts may stand in its name: `gemini-5h`, `7d`, `Weekly`.
fn named_minutes(c: &Cap) -> Option<f64> {
    let words = format!("{} {}", c.id, c.label).to_lowercase();
    let count = |unit: char| {
        let ends = |at: usize| !words[at + 1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        words.char_indices().filter(|(at, c)| *c == unit && ends(*at)).find_map(|(at, _)| {
            let before = words[..at].trim_end();
            before[before.trim_end_matches(|c: char| c.is_ascii_digit()).len()..].parse::<f64>().ok()
        })
    };
    let week = || words.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == "weekly").then_some(7.0 * 24.0 * 60.0);
    count('h').map(|h| h * 60.0).or_else(|| count('d').map(|d| d * 24.0 * 60.0)).or_else(week)
}
/// A name that stays the same and does not tell the address in it: it goes into the settings (FNV-1a).
fn hidden(id: &str) -> String {
    format!("t3-{:016x}", id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}
/// Where a hub tells the plans of its accounts. Only an address that says how to reach it is one: a name with dots in it may be anything.
fn plans_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let (scheme, host) = (scheme.to_ascii_lowercase(), rest.split(['/', '?', '#', '\\']).next()?.to_ascii_lowercase());
    // The port everybody expects is left out, so that one hub is not two.
    let host = host.strip_suffix(if scheme == "https" { ":443" } else { ":80" }).unwrap_or(&host);
    let (name, port) = host.rsplit_once(':').filter(|x| !x.1.ends_with(']')).map_or((host, None), |(n, p)| (n, Some(p)));
    let inner = name.strip_prefix('[').and_then(|n| n.strip_suffix(']'));
    let fine = match inner {
        Some(n) => n.parse::<std::net::Ipv6Addr>().is_ok(),
        None => !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)),
    };
    (["http", "https"].contains(&&scheme[..]) && fine && port.is_none_or(|p| p.parse::<u16>().is_ok())).then(|| format!("{scheme}://{host}/fork/t3-plans"))
}

/// More of a service for a while.
#[derive(Clone, Debug, PartialEq)]
pub struct Promotion {
    pub driver: String,
    pub label: String,
    pub multiplier: f64,
    pub starts: Option<i64>,
    pub ends: i64,
}
/// What hubs tell about their accounts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plans {
    plans: Vec<(String, String, String, f64)>,
    /// Resets that only the hub knows of.
    spares: Vec<(String, String, u32)>,
    pub promotions: Vec<Promotion>,
    /// From the last time this ran, until a hub answers.
    known: Vec<kept::Known>,
}
impl Plans {
    pub const NONE: Plans = Plans { plans: vec![], spares: vec![], promotions: vec![], known: vec![] };
    pub fn read(json: &str) -> Option<Plans> {
        let v: Value = serde_json::from_str(json).ok().filter(|v: &Value| v["version"] == 1)?;
        let plan = |p: &Value| Some((text(p, "driver")?.into(), text(p, "email")?.to_lowercase(), text(p, "plan")?.into(), num(p, &["capacity"])?));
        let promotion = |p: &Value| {
            let starts = p.get("startsAt").map(moment);
            Some(Promotion {
                driver: text(p, "driver")?.into(),
                label: text(p, "label")?.into(),
                multiplier: num(p, &["multiplier"]).filter(|m| *m > 1.0)?,
                starts: if starts == Some(None) { return None } else { starts.flatten() },
                ends: p.get("endsAt").and_then(moment)?,
            })
        };
        let all = |k: &str| v.get(k).and_then(Value::as_array).into_iter().flatten();
        v.get("plans")?.as_array()?;
        Some(Plans { plans: all("plans").filter_map(plan).collect(), promotions: all("promotions").filter_map(promotion).collect(), ..Plans::NONE })
    }
    /// What `/fork/t3-resets` answers: T3 Code does not ask Claude for them.
    pub fn read_resets(json: &str) -> Option<Plans> {
        let v: Value = serde_json::from_str(json).ok().filter(|v: &Value| v["version"] == 1)?;
        let reset = |a: &Value| {
            text(a, "nextCreditId")?;
            let n = a.get("availableCount")?.as_u64().filter(|n| *n > 0)?;
            Some((text(a, "driver")?.into(), text(a, "email")?.to_lowercase(), n as u32))
        };
        Some(Plans { spares: v.get("accounts")?.as_array()?.iter().filter_map(reset).collect(), ..Plans::NONE })
    }
    /// The address beside that of the plans.
    pub fn resets_of(plans: &str) -> String {
        plans.replace("/fork/t3-plans", "/fork/t3-resets")
    }
    /// Puts new answers in the place of old ones. Of what nobody has answered, the old one stays.
    pub fn renew(&mut self, plans: Option<Plans>, resets: Option<Plans>) {
        self.known.iter_mut().for_each(|k| k.forget(plans.is_some(), resets.is_some()));
        if let Some(p) = plans {
            (self.plans, self.promotions) = (p.plans, p.promotions);
        }
        if let Some(r) = resets {
            self.spares = r.spares;
        }
    }
    pub fn add(&mut self, more: Plans) {
        self.plans.extend(more.plans);
        self.spares.extend(more.spares);
        for p in more.promotions {
            if !self.promotions.contains(&p) {
                self.promotions.push(p);
            }
        }
    }
    /// `withAccountPlans` and `hubResetsFor`.
    fn tell(&self, a: &mut Account) {
        if let Some(email) = a.email.as_ref().map(|e| e.to_lowercase()) {
            if let Some(p) = self.plans.iter().rfind(|p| p.0 == a.driver && p.1 == email) {
                (a.plan, a.capacity) = (Some(p.2.clone()), Some(p.3));
            }
            a.spare = a.spare.or_else(|| Some(self.spares.iter().find(|s| s.0 == a.driver && s.1 == email)?.2));
        }
        self.known.iter().for_each(|k| k.tell(a));
    }
}

/// Everything the panel shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub accounts: Vec<Account>,
    pub promotions: Vec<Promotion>,
    pub notices: Vec<String>,
}
impl Board {
    /// Those who take part. What was used stays used after a reset until somebody has read it again, as in T3 Code.
    pub fn pools(&self, hidden: impl Fn(&str) -> bool, now: i64) -> Vec<Pool> {
        let all: Vec<Account> = self.accounts.iter().filter(|a| !hidden(&a.id)).cloned().collect();
        pools(&all, now)
    }
    /// `activePromotions`.
    pub fn promotions<'a>(&'a self, driver: &'a str, now: i64) -> impl Iterator<Item = &'a Promotion> {
        self.promotions.iter().filter(move |p| p.driver == driver && p.ends > now && p.starts.is_none_or(|s| s <= now))
    }
    /// What went wrong, except where the service has numbers all the same.
    pub fn notices<'a>(&'a self, pools: &'a [Pool]) -> impl Iterator<Item = &'a String> {
        self.notices.iter().filter(|n| !pools.iter().any(|p| n.split_once(": ").is_some_and(|(who, _)| who == label(&p.driver))))
    }
}
/// The services in the order somebody gave them; the others stay as they are and come after.
pub fn in_order(pools: &mut [Pool], order: &[String]) {
    pools.sort_by_key(|p| order.iter().position(|d| *d == p.driver).unwrap_or(usize::MAX));
}
/// Puts what T3 Code says beside what else was found, `plans`, and gives back both: what the bar and the settings show, and what the panel does.
/// Of two readings of one account the newer one counts, for all of them. What is not one of the accounts T3 Code knows is one more.
pub fn board(mut plans: Vec<Plan>, report: Option<&Report>, told: &Plans, now: i64) -> (Vec<Plan>, Board) {
    let report = report.cloned().unwrap_or_default();
    let mut accounts = report.accounts;
    accounts.iter_mut().for_each(|a| told.tell(a));
    let from_t3 = accounts.len();
    let read: Vec<Account> = plans.iter().map(Account::from).collect();
    let find = |p: &Plan, new| accounts.iter().position(|a| a.id == p.id).or_else(|| accounts.iter().position(|a| same(a, new, now)));
    let mut met: Vec<Option<usize>> = plans.iter().zip(&read).map(|(p, new)| find(p, new)).collect();
    for i in (0..met.len()).filter(|i| by_hand(&plans[*i])) {
        // The name of a plan says less than a clock, so it only finds an account that nothing else is.
        if met[i].is_none() {
            met[i] = by_plan(&accounts, &read[i], now).filter(|at| !met.contains(&Some(*at)));
        }
    }
    for ((p, new), at) in plans.iter().zip(read).zip(&met) {
        let known = &mut accounts[..from_t3];
        // What the tools left here does not say whose it is. T3 Code does, so without a clock to compare it is the one that counts.
        let nobody = !by_hand(p) && new.caps.iter().all(|c| c.resets_at.is_none()) && p.balance.is_none();
        if let Some(a) = at.map(|at| &mut known[at]) {
            // Somebody may have written down by hand what T3 Code knows too. It keeps its place on the bar and its name in the settings.
            if a.id.starts_with("t3-") {
                a.id.clone_from(&p.id);
            }
            a.hear(new, by_hand(p));
        } else if !(nobody && known.iter().any(|a| a.driver == new.driver)) {
            accounts.push(new);
        }
    }
    let known = &accounts[..from_t3];
    let name = |i: usize| {
        let a = &known[i];
        let twin = known.iter().enumerate().any(|(j, b)| i != j && called(b) == called(a));
        if twin {
            format!("{} {}", label(&a.driver), initials(a).unwrap_or_default())
        } else {
            called(a)
        }
    };
    for (p, at) in plans.iter_mut().zip(&met) {
        let Some(i) = *at else { continue };
        let now = Plan::from(&known[i]);
        if by_hand(p) {
            // Only the limits somebody asked for.
            for w in &mut p.windows {
                if let Some(n) = now.windows.iter().find(|n| plain(&n.label) == plain(&w.label) && n.length == w.length) {
                    *w = Window { label: std::mem::take(&mut w.label), worth: w.worth.take().or_else(|| n.worth.clone()), ..n.clone() };
                    p.seen = now.seen;
                }
            }
        } else {
            *p = Plan { id: std::mem::take(&mut p.id), name: name(i), ..now };
        }
    }
    let more = (0..from_t3).filter(|i| !met.contains(&Some(*i)));
    plans.extend(more.map(|i| Plan { name: name(i), ..(&known[i]).into() }));
    let all = super::in_order(super::merge(plans));
    accounts.sort_by_key(|a| ["claudeAgent", "codex"].iter().position(|d| *d == a.driver).unwrap_or(2));
    (all, Board { accounts, promotions: told.promotions.clone(), notices: report.notices })
}
/// From a source of one's own, whose accounts are called like the file and their name.
fn by_hand(p: &Plan) -> bool {
    p.id.contains('#')
}
/// The only one of that service with the same plan, unless their clocks say that it is another one.
fn by_plan(known: &[Account], new: &Account, now: i64) -> Option<usize> {
    let plan = plan_name(new)?;
    let mut all = known.iter().enumerate().filter(|(_, a)| a.driver == new.driver && plan_name(a).is_some_and(|p| p.eq_ignore_ascii_case(plan)));
    all.next().filter(|x| all.next().is_none() && agree(x.1, new, now).is_some()).map(|x| x.0)
}
/// How much newer something written by hand has to be: T3 Code looks every few minutes, and as long as it does, its numbers are shown.
const LATE: i64 = 900;
impl Account {
    /// Another reading of this one. The newer one counts, but it may not speak of every limit, and when one starts over is as true as before if
    /// only the older one says it.
    fn hear(&mut self, other: Account, by_hand: bool) {
        let (seen, newer) = (self.seen, other.seen > self.seen + if by_hand { LATE } else { 0 });
        for c in other.caps {
            match self.caps.iter_mut().find(|o| o.kind == c.kind && o.label.eq_ignore_ascii_case(&c.label)) {
                Some(o) if newer => {
                    (o.used, o.minutes, o.worth) = (c.used, c.minutes.or(o.minutes), c.worth.or(o.worth.take()));
                    o.resets_at = c.resets_at.or(o.resets_at.filter(|at| *at > other.seen));
                }
                Some(o) if o.resets_at.is_none() => o.resets_at = c.resets_at.filter(|at| *at > seen),
                None if newer && !by_hand => self.caps.push(c),
                _ => {}
            }
        }
        if newer {
            self.seen = other.seen;
            // Not every reading tells of them.
            self.spare = other.spare.or(self.spare);
            self.balance = other.balance.or(self.balance.take());
        }
    }
}
/// What the bar and the settings call it.
fn called(a: &Account) -> String {
    match (&a.name, plan_name(a)) {
        (Some(n), _) => n.clone(),
        (None, Some(p)) => format!("{} {p}", label(&a.driver)),
        _ => label(&a.driver).into(),
    }
}
/// Two readings of one account: where both have a clock, it shows the same time. A single one could be chance between two services.
fn same(a: &Account, b: &Account, now: i64) -> bool {
    agree(a, b, now).is_some_and(|met| met >= if a.driver == b.driver { 1 } else { 2 })
}
/// How many clocks both have. `None` if one shows another time.
fn agree(a: &Account, b: &Account, now: i64) -> Option<usize> {
    let clock = |c: &Cap| c.resets_at.filter(|at| *at > now);
    let mut met = 0;
    for (kind, at) in b.caps.iter().filter_map(|c| Some((c.kind, clock(c)?))) {
        let mut theirs = a.caps.iter().filter(|c| c.kind == kind).filter_map(clock).peekable();
        if theirs.peek().is_none() {
            continue;
        }
        if !theirs.any(|t| (t - at).abs() <= 120) {
            return None;
        }
        met += 1;
    }
    Some(met)
}
/// Limits on everything, which Smooth has no word for.
const WHOLE: [&str; 4] = ["Session", "Weekly", "Monthly", "Overall"];
/// The name of a limit in small letters, and nothing if it only says how long it is.
fn plain(label: &str) -> String {
    let l = label.trim().to_lowercase();
    if ["session", "5h", "week", "weekly", "7d", "month", "monthly", "30d", "overall"].contains(&&l[..]) {
        String::new()
    } else {
        l
    }
}
impl From<&Account> for Plan {
    fn from(a: &Account) -> Plan {
        let window = |c: &Cap| Window {
            label: if WHOLE.contains(&c.label.as_str()) { String::new() } else { c.label.clone() },
            used: c.used as f32,
            resets_at: c.resets_at.unwrap_or(0),
            length: (c.minutes.unwrap_or(0.0) * 60.0) as i64,
            worth: c.worth.clone(),
        };
        let windows = a.caps.iter().map(window).collect();
        Plan { id: a.id.clone(), name: called(a), maker: label(&a.driver).into(), windows, balance: a.balance.clone(), seen: a.seen, spare: a.spare.unwrap_or(0) }
    }
}
impl From<&Plan> for Account {
    fn from(p: &Plan) -> Account {
        let driver = driver(&p.maker);
        // Somebody may have called it like its plan.
        let plan = service(&p.name).filter(|s| by_hand(p) && s.0 == driver && !s.1.is_empty()).map(|s| s.1.to_string());
        let capacity = plan.as_deref().and_then(|plan| {
            let sizes: &[_] = match &driver[..] {
                "codex" => &[("Plus", 1.0), ("Pro 100", 5.0), ("Pro 200", 20.0)],
                "claudeAgent" => &[("Pro", 1.0), ("Max 5x", 5.0), ("Max 20x", 20.0)],
                _ => &[],
            };
            sizes.iter().find(|s| s.0.eq_ignore_ascii_case(plan)).map(|s| s.1)
        });
        let one = |w: &Window| {
            let kind = match w.length / DAY {
                _ if w.length <= 0 => Kind::Other,
                0 | 1 => Kind::Session,
                2..=10 => Kind::Weekly,
                _ => Kind::Monthly,
            };
            let name = if kind == Kind::Other { w.label.to_lowercase() } else { plain(&w.label) };
            let word: String = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_");
            // The names T3 Code has for them, so that the accounts it does not know come into the same pool.
            let id = match (driver.as_str(), kind, word.as_str()) {
                ("claudeAgent", Kind::Session, "") => "five_hour".into(),
                ("claudeAgent", Kind::Weekly, "") => "seven_day".into(),
                ("claudeAgent", Kind::Weekly, w) => format!("seven_day_{w}"),
                ("antigravity", Kind::Session, "") => "gemini-5h".into(),
                ("antigravity", Kind::Weekly, "") => "gemini-weekly".into(),
                (_, k, "") => format!("{k:?}").to_lowercase(),
                (_, k, w) => format!("{w}-{}", format!("{k:?}").to_lowercase()),
            };
            let label = if name.is_empty() { ["Session", "Weekly", "Monthly", "Limit"][kind as usize].into() } else { w.label.clone() };
            Cap { id, kind, label, used: w.used as f64, resets_at: (w.resets_at > 0).then_some(w.resets_at), minutes: (w.length > 0).then_some(w.length as f64 / 60.0), worth: w.worth.clone() }
        };
        Account {
            name: Some(p.name.clone()),
            plan,
            capacity,
            seen: p.seen,
            caps: p.windows.iter().map(one).collect(),
            spare: (p.spare > 0).then_some(p.spare),
            balance: p.balance.clone(),
            ..Account::new(p.id.clone(), &driver)
        }
    }
}

#[cfg(test)]
mod tests;
