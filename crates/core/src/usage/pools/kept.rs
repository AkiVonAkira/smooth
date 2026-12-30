//! What T3 Code said last, written down for the next start: asking it takes seconds, and until then there would only be sources of one's own.
//! Only what is named here goes into the file, and every text in it is `scrub`bed. What went wrong the last time is left out.
use super::*;

/// What is known of an account from elsewhere, by its name in the settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Known {
    id: String,
    plan: Option<String>,
    capacity: Option<f64>,
    spare: Option<u32>,
}
impl Known {
    fn of(a: &Account) -> Known {
        Known { id: safe_id(&a.id), plan: a.plan.as_deref().map(scrub), capacity: a.capacity, spare: a.spare }
    }
    /// Fills in what nobody else has said.
    pub(super) fn tell(&self, a: &mut Account) {
        if self.id == a.id {
            if a.capacity.is_none() && self.capacity.is_some() {
                (a.plan, a.capacity) = (self.plan.clone(), self.capacity);
            }
            a.spare = a.spare.or(self.spare);
        }
    }
    /// A hub has said it anew.
    pub(super) fn forget(&mut self, plan: bool, spare: bool) {
        if plan {
            (self.plan, self.capacity) = (None, None);
        }
        if spare {
            self.spare = None;
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Limit {
    id: String,
    kind: Kind,
    label: String,
    used: f64,
    resets_at: Option<i64>,
    minutes: Option<f64>,
}
impl Limit {
    fn of(c: &Cap) -> Limit {
        Limit { id: safe_id(&c.id), kind: c.kind, label: scrub(&c.label), used: c.used, resets_at: c.resets_at, minutes: c.minutes }
    }
    fn cap(self) -> Cap {
        Cap { id: self.id, kind: self.kind, label: self.label, used: self.used, resets_at: self.resets_at, minutes: self.minutes, worth: None }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Seat {
    id: String,
    driver: String,
    label: Option<String>,
    face: Option<(String, u32)>,
    plan: Option<String>,
    capacity: Option<f64>,
    spare: Option<u32>,
    seen: i64,
    limits: Vec<Limit>,
}
impl Seat {
    fn of(a: &Account) -> Seat {
        Seat {
            id: safe_id(&a.id),
            driver: scrub(&a.driver),
            label: a.name.as_deref().map(scrub),
            face: face(a),
            plan: a.plan.as_deref().map(scrub),
            capacity: a.capacity,
            spare: a.spare,
            seen: a.seen,
            limits: a.caps.iter().map(Limit::of).collect(),
        }
    }
    fn account(self) -> Account {
        let caps = self.limits.into_iter().map(Limit::cap).collect();
        Account { name: self.label, face: self.face, plan: self.plan, capacity: self.capacity, spare: self.spare, seen: self.seen, caps, ..Account::new(self.id, &self.driver) }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Offer {
    driver: String,
    multiplier: f64,
    starts: Option<i64>,
    ends: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Kept {
    /// When T3 Code answered.
    pub at: i64,
    accounts: Vec<Seat>,
    known: Vec<Known>,
    offers: Vec<Offer>,
}
impl Kept {
    pub fn new(at: i64, report: &Report, plans: &Plans) -> Kept {
        let told = |a: &Account| {
            let mut a = a.clone();
            plans.tell(&mut a);
            Known::of(&a)
        };
        let offer = |p: &Promotion| Offer { driver: scrub(&p.driver), multiplier: p.multiplier, starts: p.starts, ends: p.ends };
        Kept { at, accounts: report.accounts.iter().map(Seat::of).collect(), known: report.accounts.iter().map(told).collect(), offers: plans.promotions.iter().map(offer).collect() }
    }
    pub fn read(json: &str) -> Option<Kept> {
        serde_json::from_str(json).ok()
    }
    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    pub fn open(self) -> (Report, Plans) {
        // Nobody shows what an offer is called.
        let offer = |o: Offer| Promotion { driver: o.driver, label: String::new(), multiplier: o.multiplier, starts: o.starts, ends: o.ends };
        let report = Report { accounts: self.accounts.into_iter().map(Seat::account).collect(), ..Default::default() };
        (report, Plans { known: self.known, promotions: self.offers.into_iter().map(offer).collect(), ..Plans::NONE })
    }
}
