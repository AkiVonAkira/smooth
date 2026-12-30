//! What T3 Code said last, written down for the next start: asking it takes seconds, and until then there would only be sources of one's own.
//! No address is in it, only the initials and the colour that were made of one.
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
        Known { id: a.id.clone(), plan: a.plan.clone(), capacity: a.capacity, spare: a.spare }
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
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Kept {
    /// When T3 Code answered.
    pub at: i64,
    accounts: Vec<Account>,
    known: Vec<Known>,
    promotions: Vec<Promotion>,
    notices: Vec<String>,
}
impl Kept {
    pub fn new(at: i64, report: &Report, plans: &Plans) -> Kept {
        let told = |a: &Account| {
            let mut a = a.clone();
            plans.tell(&mut a);
            Known::of(&a)
        };
        let faceless = |a: &Account| Account { face: face(a), email: None, ..a.clone() };
        Kept { at, accounts: report.accounts.iter().map(faceless).collect(), known: report.accounts.iter().map(told).collect(), promotions: plans.promotions.clone(), notices: report.notices.clone() }
    }
    pub fn read(json: &str) -> Option<Kept> {
        serde_json::from_str(json).ok()
    }
    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    pub fn open(self) -> (Report, Plans) {
        (Report { accounts: self.accounts, notices: self.notices, hubs: vec![] }, Plans { known: self.known, promotions: self.promotions, ..Plans::NONE })
    }
}
