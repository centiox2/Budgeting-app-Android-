//! Plain-Rust data layer: categories, transactions, budgets, settings and the
//! numbers every screen shows. Nothing in here knows about Slint.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Group {
    Needs,
    Wants,
    Savings,
    Income,
}

impl Group {
    pub fn index(self) -> i32 {
        match self {
            Group::Needs => 0,
            Group::Wants => 1,
            Group::Savings => 2,
            Group::Income => 3,
        }
    }
    pub fn from_index(i: i32) -> Group {
        match i {
            1 => Group::Wants,
            2 => Group::Savings,
            3 => Group::Income,
            _ => Group::Needs,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Category {
    pub id: u32,
    pub name: String,
    /// Icon key, resolved to path data by [`crate::icons`].
    pub icon: String,
    pub group: Group,
    /// Monthly budget in whole shillings (0 = no budget).
    pub budget: i64,
    /// Shown in the add sheet's eight quick tiles.
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Expense,
    Income,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transaction {
    pub id: u64,
    pub kind: Kind,
    pub amount: i64,
    pub category: u32,
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub method: String,
    /// Unix timestamp, seconds.
    pub at: i64,
    #[serde(default)]
    pub repeats: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub name: String,
    pub accent: i32,
    pub dark: bool,
    pub reduce_motion: bool,
    /// The SMS permission prompt has been shown once already.
    #[serde(default)]
    pub sms_asked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Sms,
    Manual,
    Sample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Balance {
    pub cents: i64,
    /// When this figure was true: the SMS time, or when it was typed.
    pub at: i64,
    pub source: Source,
}

/// What's actually in the user's accounts (as opposed to budgets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wallet {
    pub mpesa: Option<Balance>,
    pub mshwari: Option<Balance>,
}

impl Wallet {
    /// Takes SMS balances that are newer than what we have (sample figures
    /// always give way). Returns true if anything changed.
    pub fn merge_sms(&mut self, found: &crate::sms::Balances) -> bool {
        let mut changed = false;
        for (slot, f) in [(&mut self.mpesa, found.mpesa), (&mut self.mshwari, found.mshwari)] {
            if let Some(f) = f {
                let newer = match slot {
                    None => true,
                    Some(b) => b.source == Source::Sample || f.at >= b.at,
                };
                let next = Some(Balance { cents: f.cents, at: f.at, source: Source::Sms });
                if newer && *slot != next {
                    *slot = next;
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn set(&mut self, account: crate::sms::Account, cents: i64, at: i64) {
        let b = Some(Balance { cents, at, source: Source::Manual });
        match account {
            crate::sms::Account::Mpesa => self.mpesa = b,
            crate::sms::Account::Mshwari => self.mshwari = b,
        }
    }

    pub fn total_cents(&self) -> Option<i64> {
        match (self.mpesa, self.mshwari) {
            (None, None) => None,
            (a, b) => Some(a.map_or(0, |x| x.cents) + b.map_or(0, |x| x.cents)),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings { name: "Kamau".into(), accent: 0, dark: false, reduce_motion: false, sms_asked: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    pub categories: Vec<Category>,
    pub transactions: Vec<Transaction>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub wallet: Wallet,
    pub next_id: u64,
    #[serde(skip)]
    pub path: Option<PathBuf>,
}

pub fn now() -> DateTime<Local> {
    Local::now()
}

fn ts(d: NaiveDate, h: u32, m: u32) -> i64 {
    Local
        .from_local_datetime(&d.and_hms_opt(h, m, 0).unwrap())
        .earliest()
        .map(|t| t.timestamp())
        .unwrap_or(0)
}

pub fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap()
}

pub fn days_in_month(d: NaiveDate) -> u32 {
    let first = month_start(d);
    let next = if first.month() == 12 {
        NaiveDate::from_ymd_opt(first.year() + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1).unwrap()
    };
    (next - first).num_days() as u32
}

pub fn date_of(at: i64) -> DateTime<Local> {
    Local.timestamp_opt(at, 0).single().unwrap_or_else(now)
}

impl Store {
    pub fn load_or_seed(path: Option<PathBuf>) -> Store {
        if let Some(p) = &path {
            if let Ok(text) = std::fs::read_to_string(p) {
                if let Ok(mut s) = serde_json::from_str::<Store>(&text) {
                    s.path = path.clone();
                    return s;
                }
            }
        }
        let mut s = Store::seed();
        s.path = path;
        s.save();
        s
    }

    pub fn save(&self) {
        if let Some(p) = &self.path {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(text) = serde_json::to_string_pretty(self) {
                let tmp = p.with_extension("tmp");
                if std::fs::write(&tmp, text).is_ok() {
                    let _ = std::fs::rename(&tmp, p);
                }
            }
        }
    }

    /// Sample data that matches the design screens, placed in the current month.
    pub fn seed() -> Store {
        use Group::{Needs, Savings, Wants};
        let c = |id, name: &str, icon: &str, group, budget, pinned| Category {
            id,
            name: name.into(),
            icon: icon.into(),
            group,
            budget,
            pinned,
        };
        let categories = vec![
            c(1, "Dining", "dining", Wants, 8_000, true),
            c(2, "Groceries", "cart", Needs, 20_000, true),
            c(3, "Transport", "bus", Needs, 12_000, true),
            c(4, "Bills", "bolt", Needs, 15_000, true),
            c(5, "Airtime", "phone", Needs, 3_000, true),
            c(6, "Family", "heart", Savings, 6_000, true),
            c(7, "Fun", "star", Wants, 5_000, true),
            c(8, "Rent", "home", Needs, 25_000, false),
            c(9, "School fees", "book", Needs, 0, false),
            c(10, "Health", "pulse", Needs, 4_000, false),
            c(11, "Water", "drop", Needs, 1_000, false),
            c(12, "Shopping", "bag", Wants, 5_000, false),
            c(13, "Gifts", "gift", Wants, 3_000, false),
            c(14, "Chama", "people", Savings, 5_000, false),
            c(15, "Emergency", "shield", Savings, 15_000, false),
            c(16, "Giving", "hand", Savings, 2_000, false),
            // Income
            c(50, "Salary", "briefcase", Group::Income, 0, true),
            c(51, "Business", "store", Group::Income, 0, true),
            c(52, "Side hustle", "bolt", Group::Income, 0, true),
            c(53, "Gift", "gift", Group::Income, 0, true),
            c(54, "Refund", "refresh", Group::Income, 0, true),
            c(55, "Chama", "people", Group::Income, 0, true),
            c(56, "Interest", "trend", Group::Income, 0, true),
        ];

        let today = now().date_naive();
        let start = month_start(today);
        let day = |n: i64| {
            let d = today - Duration::days(n);
            if d < start { start } else { d }
        };
        let mut id = 0u64;
        let mut t = |kind, amount, category, title: &str, method: &str, d: NaiveDate, h, m| {
            id += 1;
            Transaction {
                id,
                kind,
                amount,
                category,
                title: title.into(),
                note: String::new(),
                method: method.into(),
                at: ts(d, h, m),
                repeats: false,
            }
        };
        use Kind::{Expense, Income};
        let mut transactions = vec![
            t(Income, 71_000, 50, "Salary", "Bank", start, 9, 0),
            t(Expense, 25_000, 8, "Rent", "M-Pesa", start, 10, 15),
            t(Expense, 6_550, 15, "Emergency fund", "M-Pesa", start, 10, 30),
            t(Income, 49_000, 51, "Shop sales", "M-Pesa", day(12), 17, 40),
            t(Expense, 5_200, 2, "Carrefour", "Card", day(14), 18, 5),
            t(Expense, 4_100, 2, "Quickmart", "M-Pesa", day(9), 19, 22),
            t(Expense, 4_830, 2, "Naivas", "M-Pesa", day(5), 12, 0),
            t(Expense, 1_200, 1, "Artcaffe", "Card", day(11), 13, 10),
            t(Expense, 2_400, 1, "Nyama choma", "M-Pesa", day(6), 20, 0),
            t(Expense, 2_400, 1, "CJ's", "M-Pesa", day(3), 13, 30),
            t(Expense, 2_400, 3, "Uber", "M-Pesa", day(10), 22, 10),
            t(Expense, 3_680, 3, "Fuel", "Card", day(7), 8, 0),
            t(Expense, 1_900, 5, "Safaricom bundles", "M-Pesa", day(8), 9, 0),
            t(Expense, 2_000, 7, "Cinema", "M-Pesa", day(4), 19, 0),
            t(Expense, 1_500, 4, "KPLC tokens", "M-Pesa", day(1), 19, 20),
            t(Expense, 3_000, 6, "Sent to Mum", "M-Pesa", day(1), 12, 5),
            t(Expense, 470, 2, "Naivas", "M-Pesa", today, 7, 55),
            t(Expense, 120, 3, "Matatu fare", "Cash", today, 8, 10),
            t(Expense, 650, 1, "Java House", "M-Pesa", today, 13, 42),
        ];
        transactions.sort_by_key(|t| t.at);
        let next_id = id + 1;
        // Placeholder balances until the first SMS sync (or the user types them).
        let sample = |cents| Some(Balance { cents, at: ts(today, 13, 42), source: Source::Sample });
        let wallet = Wallet { mpesa: sample(907_950), mshwari: sample(550_000) };
        Store { categories, transactions, settings: Settings::default(), wallet, next_id, path: None }
    }

    pub fn category(&self, id: u32) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    pub fn add(&mut self, mut t: Transaction) -> u64 {
        t.id = self.next_id;
        self.next_id += 1;
        let id = t.id;
        self.transactions.push(t);
        self.transactions.sort_by_key(|t| t.at);
        self.save();
        id
    }

    pub fn remove(&mut self, id: u64) {
        self.transactions.retain(|t| t.id != id);
        self.save();
    }

    pub fn add_category(&mut self, name: &str, icon: &str, group: Group, budget: i64) -> u32 {
        let id = self.categories.iter().map(|c| c.id).filter(|&i| i < 1000).max().unwrap_or(0) + 1;
        let id = if group == Group::Income { id + 1000 } else { id };
        self.categories.push(Category {
            id,
            name: name.trim().into(),
            icon: icon.into(),
            group,
            budget,
            pinned: false,
        });
        self.save();
        id
    }

    fn in_month(&self, at: i64, today: NaiveDate) -> bool {
        let d = date_of(at).date_naive();
        d.year() == today.year() && d.month() == today.month()
    }

    pub fn spent_in(&self, category: u32, today: NaiveDate) -> i64 {
        self.transactions
            .iter()
            .filter(|t| t.kind == Kind::Expense && t.category == category && self.in_month(t.at, today))
            .map(|t| t.amount)
            .sum()
    }

    pub fn month_totals(&self, today: NaiveDate) -> (i64, i64) {
        let mut spent = 0;
        let mut received = 0;
        for t in self.transactions.iter().filter(|t| self.in_month(t.at, today)) {
            match t.kind {
                Kind::Expense => spent += t.amount,
                Kind::Income => received += t.amount,
            }
        }
        (spent, received)
    }

    pub fn total_budget(&self) -> i64 {
        self.categories.iter().filter(|c| c.group != Group::Income).map(|c| c.budget).sum()
    }

    /// The money still free this month: budget plan minus what's spent,
    /// or income minus spending when no budgets are set.
    pub fn left_to_spend(&self, today: NaiveDate) -> i64 {
        let (spent, received) = self.month_totals(today);
        let budget = self.total_budget();
        let plan = if budget > 0 { budget } else { received };
        plan - spent
    }

    /// What can be spent today without breaking the budget or overdrawing
    /// the accounts.
    pub fn safe_today(&self, today: NaiveDate) -> i64 {
        let mut left = self.left_to_spend(today);
        if let Some(c) = self.wallet.total_cents() {
            left = left.min(c / 100);
        }
        (left / Self::days_left(today).max(1)).max(0)
    }

    pub fn days_left(today: NaiveDate) -> i64 {
        (days_in_month(today) - today.day() + 1) as i64
    }

    /// Repeat expenses worth a one-tap "Log again": the most frequent
    /// (title, amount) pairs from recent history.
    pub fn quick_logs(&self) -> Vec<(String, i64, u32)> {
        let mut seen: Vec<(String, i64, u32, usize, i64)> = Vec::new();
        for t in self.transactions.iter().filter(|t| t.kind == Kind::Expense && t.amount <= 2_000) {
            if let Some(e) = seen.iter_mut().find(|e| e.0 == t.title && e.1 == t.amount) {
                e.3 += 1;
                e.4 = e.4.max(t.at);
            } else {
                seen.push((t.title.clone(), t.amount, t.category, 1, t.at));
            }
        }
        seen.sort_by(|a, b| b.3.cmp(&a.3).then(b.4.cmp(&a.4)));
        seen.into_iter().take(6).map(|e| (short_title(&e.0), e.1, e.2)).collect()
    }
}

fn short_title(s: &str) -> String {
    s.strip_suffix(" fare").unwrap_or(s).to_string()
}

/// "48,250"
pub fn group_digits(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg { format!("−{out}") } else { out }
}

pub fn day_label(d: NaiveDate, today: NaiveDate) -> String {
    if d == today {
        "Today".into()
    } else if d == today - Duration::days(1) {
        "Yesterday".into()
    } else {
        d.format("%a %-d").to_string()
    }
}

pub fn greeting(t: DateTime<Local>) -> &'static str {
    match t.hour() {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(650), "650");
        assert_eq!(group_digits(48250), "48,250");
        assert_eq!(group_digits(1234567), "1,234,567");
        assert_eq!(group_digits(-1500), "−1,500");
    }

    #[test]
    fn seed_is_consistent() {
        let s = Store::seed();
        let today = now().date_naive();
        assert!(s.spent_in(1, today) > 0);
        assert!(s.total_budget() > 0);
        assert!(!s.quick_logs().is_empty());
        for t in &s.transactions {
            assert!(s.category(t.category).is_some(), "{} has no category", t.title);
        }
    }

    #[test]
    fn wallet_merge() {
        use crate::sms::{Balances, Found};
        let mut w = Store::seed().wallet;
        assert_eq!(w.total_cents(), Some(1_457_950));
        // Sample figures give way to any SMS, however old.
        let b = Balances { mpesa: Some(Found { cents: 100, at: 1 }), mshwari: None, scanned: 1 };
        assert!(w.merge_sms(&b));
        assert_eq!(w.mpesa.unwrap().source, Source::Sms);
        // A newer manual entry is kept over an older SMS…
        w.set(crate::sms::Account::Mpesa, 5_000, 50);
        assert!(!w.merge_sms(&b));
        assert_eq!(w.mpesa.unwrap().cents, 5_000);
        // …until a newer SMS arrives.
        let newer = Balances { mpesa: Some(Found { cents: 7_000, at: 60 }), mshwari: None, scanned: 1 };
        assert!(w.merge_sms(&newer));
        assert_eq!(w.mpesa.unwrap().cents, 7_000);
        // The same SMS again changes nothing.
        assert!(!w.merge_sms(&newer));
    }

    #[test]
    fn add_and_remove() {
        let mut s = Store::seed();
        let n = s.transactions.len();
        let id = s.add(Transaction {
            id: 0,
            kind: Kind::Expense,
            amount: 100,
            category: 5,
            title: "Airtime".into(),
            note: String::new(),
            method: "M-Pesa".into(),
            at: now().timestamp(),
            repeats: false,
        });
        assert_eq!(s.transactions.len(), n + 1);
        s.remove(id);
        assert_eq!(s.transactions.len(), n);
    }
}
