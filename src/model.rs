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
    /// M-PESA transaction code when imported from (or matched to) an SMS.
    #[serde(default)]
    pub code: Option<String>,
    /// Part of the demo data shown before the first real import.
    #[serde(default)]
    pub sample: bool,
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
    /// Turn M-PESA confirmations into transactions.
    #[serde(default = "yes")]
    pub import_sms: bool,
}

fn yes() -> bool {
    true
}

/// Imported transactions don't reach further back than this.
pub const IMPORT_DAYS: i64 = 62;
pub const OTHER: u32 = 17;
pub const RECEIVED: u32 = 57;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ImportReport {
    pub added: usize,
    pub matched: usize,
    pub removed: usize,
    pub cleared_sample: bool,
}

/// Payee keywords → category name, for first-time payees. Keywords match
/// whole words ("mart" fits "Quick Mart", not "Martin"); a trailing `*`
/// matches the start of a word ("pharma*" fits "Pharmacy").
const RULES: &[(&str, &[&str])] = &[
    ("Groceries", &["naivas", "carrefour", "quickmart", "quick mart", "chandarana", "magunas", "cleanshelf", "supermarket*", "mart", "minimart", "grocer*", "butchery"]),
    ("Dining", &["java", "kfc", "chicken", "cafe", "caffe", "artcaffe", "restaurant*", "hotel*", "pizza*", "eatery", "grill", "bistro", "kitchen*", "bakery", "coffee", "nyama"]),
    ("Transport", &["uber", "bolt", "little cab", "sacco", "shuttle", "fuel", "petrol", "shell", "totalenergies", "rubis", "parking", "matatu"]),
    ("Water", &["water"]),
    ("Bills", &["kplc", "kenya power", "zuku", "dstv", "gotv", "safaricom home", "faiba", "startimes", "fibre", "internet", "nhif"]),
    ("Airtime", &["airtime", "bundle*"]),
    ("Health", &["hospital*", "pharma*", "chemist*", "clinic*", "medical", "dental"]),
    ("School fees", &["school*", "academy", "college", "university"]),
    ("Rent", &["rent", "apartment*", "propert*"]),
    ("Fun", &["cinema", "netflix", "spotify", "showmax", "imax"]),
    ("Shopping", &["jumia", "kilimall", "boutique", "fashion*", "shop", "shops"]),
    ("Chama", &["chama"]),
];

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
        Settings { name: "Kamau".into(), accent: 0, dark: false, reduce_motion: false, sms_asked: false, import_sms: true }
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
    /// Codes of imported transactions the user deleted or Safaricom reversed.
    #[serde(default)]
    pub ignored_codes: Vec<String>,
    #[serde(default)]
    pub version: u32,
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
                match serde_json::from_str::<Store>(&text) {
                    Ok(mut s) => {
                        s.path = path.clone();
                        s.migrate();
                        return s;
                    }
                    Err(e) => {
                        // Never write over data we can't read: keep a copy to recover from.
                        eprintln!("Could not read {}: {e}", p.display());
                        let _ = std::fs::copy(p, p.with_extension(format!("unreadable-{}.json", now().timestamp())));
                    }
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
            c(4, "Bills", "receipt", Needs, 15_000, true),
            c(5, "Airtime", "phone", Needs, 3_000, true),
            c(6, "Family", "heart", Savings, 6_000, true),
            c(7, "Fun", "star", Wants, 5_000, true),
            c(8, "Rent", "home", Needs, 25_000, false),
            c(9, "School fees", "cap", Needs, 0, false),
            c(10, "Health", "pulse", Needs, 4_000, false),
            c(11, "Water", "drop", Needs, 1_000, false),
            c(12, "Shopping", "bag", Wants, 5_000, false),
            c(13, "Gifts", "gift", Wants, 3_000, false),
            c(14, "Chama", "people", Savings, 5_000, false),
            c(15, "Emergency", "shield", Savings, 15_000, false),
            c(16, "Giving", "hand", Savings, 2_000, false),
            c(OTHER, "Other", "tag", Wants, 0, false),
            // Income
            c(50, "Salary", "briefcase", Group::Income, 0, true),
            c(51, "Business", "store", Group::Income, 0, true),
            c(52, "Side hustle", "laptop", Group::Income, 0, true),
            c(53, "Gift", "gift", Group::Income, 0, true),
            c(54, "Refund", "refresh", Group::Income, 0, true),
            c(55, "Chama", "people", Group::Income, 0, true),
            c(56, "Interest", "trend", Group::Income, 0, true),
            c(RECEIVED, "Received", "receive", Group::Income, 0, false),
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
                code: None,
                sample: true,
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
        Store {
            categories,
            transactions,
            settings: Settings::default(),
            wallet,
            ignored_codes: Vec::new(),
            version: 3,
            next_id,
            path: None,
        }
    }

    /// Brings data saved by older versions up to date.
    fn migrate(&mut self) {
        if self.version < 2 {
            // v1 stored the demo data without marking it.
            let seed = Store::seed();
            for t in &mut self.transactions {
                t.sample = seed.transactions.iter().any(|x| x.id == t.id && x.title == t.title && x.amount == t.amount);
            }
            for c in seed.categories.iter().filter(|c| c.id == OTHER || c.id == RECEIVED) {
                if self.category(c.id).is_none() {
                    self.categories.push(c.clone());
                }
            }
            self.version = 2;
            self.save();
        }
        if self.version < 3 {
            // Better-fitting icons for built-in categories, unless the user changed them.
            for (id, old, new) in [(4, "bolt", "receipt"), (9, "book", "cap"), (52, "bolt", "laptop"), (RECEIVED, "wallet", "receive")] {
                if let Some(c) = self.categories.iter_mut().find(|c| c.id == id && c.icon == old) {
                    c.icon = new.into();
                }
            }
            self.version = 3;
            self.save();
        }
    }

    pub fn has_sample(&self) -> bool {
        self.transactions.iter().any(|t| t.sample)
    }

    fn category_named(&self, name: &str) -> Option<u32> {
        self.categories.iter().find(|c| c.name.eq_ignore_ascii_case(name) && c.group != Group::Income).map(|c| c.id)
    }

    /// Picks a category for an imported transaction: whatever this payee got
    /// last time, else a keyword match, else Other / Received.
    pub fn guess_category(&self, t: &crate::sms::SmsTx) -> u32 {
        let kind = if t.flow == crate::sms::Flow::In { Kind::Income } else { Kind::Expense };
        if let Some(prev) = self
            .transactions
            .iter()
            .rev()
            .find(|x| !x.sample && x.kind == kind && x.title.eq_ignore_ascii_case(&t.party) && self.category(x.category).is_some())
        {
            return prev.category;
        }
        if kind == Kind::Income {
            return RECEIVED;
        }
        let name = t.party.to_lowercase();
        if t.kind_hint == "airtime" {
            if let Some(id) = self.category_named("Airtime") {
                return id;
            }
        }
        let words_of = |s: &str| -> Vec<String> {
            s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
        };
        let payee = words_of(&name);
        // Does `key` (one or more words) appear as whole words in the payee?
        let fits = |key: &str| -> bool {
            let (key, prefix) = match key.strip_suffix('*') {
                Some(k) => (k, true),
                None => (key, false),
            };
            let key = words_of(key);
            payee.windows(key.len()).any(|win| {
                win.iter().zip(&key).enumerate().all(|(i, (w, k))| {
                    if prefix && i == key.len() - 1 { w.starts_with(k.as_str()) } else { w == k }
                })
            })
        };
        for (cat, words) in RULES {
            if words.iter().any(|w| fits(w)) {
                if let Some(id) = self.category_named(cat) {
                    return id;
                }
            }
        }
        OTHER
    }

    /// Adds new M-PESA transactions from the inbox. Returns what changed.
    pub fn import_sms(&mut self, inbox: &crate::sms::Inbox, now: i64) -> ImportReport {
        use crate::sms::Flow;
        let mut report = ImportReport::default();
        for id in [OTHER, RECEIVED] {
            if self.category(id).is_none() {
                if let Some(c) = Store::seed().categories.into_iter().find(|c| c.id == id) {
                    self.categories.push(c);
                }
            }
        }

        // Reversed by Safaricom: drop it and never bring it back.
        for code in &inbox.reversed {
            let before = self.transactions.len();
            self.transactions.retain(|t| t.code.as_deref() != Some(code.as_str()));
            report.removed += before - self.transactions.len();
            if !self.ignored_codes.contains(code) {
                self.ignored_codes.push(code.clone());
            }
        }

        let since = now - IMPORT_DAYS * 86_400;
        let mut fresh: Vec<&crate::sms::SmsTx> = inbox
            .txs
            .iter()
            .filter(|t| t.at >= since)
            .filter(|t| !self.ignored_codes.contains(&t.code) && !inbox.reversed.contains(&t.code))
            .filter(|t| !self.transactions.iter().any(|x| x.code.as_deref() == Some(t.code.as_str())))
            .collect();
        fresh.sort_by_key(|t| t.at);

        if !fresh.is_empty() && self.has_sample() {
            // Real money arrived: the demo data has served its purpose.
            self.transactions.retain(|t| !t.sample);
            report.cleared_sample = true;
        }

        let shillings = |c: i64| (c + 50) / 100;
        for t in fresh {
            let kind = if t.flow == Flow::In { Kind::Income } else { Kind::Expense };
            let principal = shillings(t.cents);
            let total = shillings(t.cents + t.fee_cents);
            let fee_note = if t.fee_cents > 0 { format!("Includes KES {} fee", group_digits(shillings(t.fee_cents))) } else { String::new() };

            // Already logged by hand? Attach the SMS to that entry instead.
            if let Some(m) = self.transactions.iter_mut().find(|x| {
                x.code.is_none() && !x.sample && x.kind == kind && (x.amount == principal || x.amount == total) && (x.at - t.at).abs() <= 6 * 3600
            }) {
                m.code = Some(t.code.clone());
                m.method = "M-Pesa".into();
                if total != principal {
                    m.amount = total;
                    if m.note.is_empty() {
                        m.note = fee_note;
                    }
                }
                report.matched += 1;
                continue;
            }

            let category = self.guess_category(t);
            self.transactions.push(Transaction {
                id: self.next_id,
                kind,
                amount: total,
                category,
                title: t.party.clone(),
                note: fee_note,
                method: "M-Pesa".into(),
                at: t.at,
                repeats: false,
                code: Some(t.code.clone()),
                sample: false,
            });
            self.next_id += 1;
            report.added += 1;
        }
        if report != ImportReport::default() {
            self.transactions.sort_by_key(|t| t.at);
            self.save();
        }
        report
    }

    /// Changes a transaction's category. Other imports from the same payee
    /// still sitting in Other / Received follow along. Returns how many moved.
    pub fn set_category(&mut self, id: u64, category: u32) -> usize {
        let Some(title) = self.transactions.iter().find(|t| t.id == id).map(|t| t.title.clone()) else { return 0 };
        let mut moved = 0;
        for t in &mut self.transactions {
            let same_payee = t.code.is_some() && t.title.eq_ignore_ascii_case(&title) && (t.category == OTHER || t.category == RECEIVED);
            if t.id == id || same_payee {
                if t.category != category {
                    t.category = category;
                    moved += 1;
                }
            }
        }
        self.save();
        moved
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
        // Deleting an imported transaction keeps it from coming back on the next sync.
        if let Some(code) = self.transactions.iter().find(|t| t.id == id).and_then(|t| t.code.clone()) {
            if !self.ignored_codes.contains(&code) {
                self.ignored_codes.push(code);
            }
        }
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

    fn sms_tx(code: &str, flow: crate::sms::Flow, cents: i64, party: &str, at: i64) -> crate::sms::SmsTx {
        crate::sms::SmsTx { code: code.into(), flow, cents, fee_cents: 0, party: party.into(), kind_hint: "", at }
    }

    #[test]
    fn import_flow() {
        use crate::sms::{Flow, Inbox};
        let mut s = Store::seed();
        let now = super::now().timestamp();
        // A manual entry that the SMS should merge into.
        s.transactions.push(Transaction {
            id: 999, kind: Kind::Expense, amount: 650, category: 1, title: "Lunch".into(), note: String::new(),
            method: "M-Pesa".into(), at: now - 600, repeats: false, code: None, sample: false,
        });
        let inbox = Inbox {
            txs: vec![
                sms_tx("AAA1111111", Flow::Out, 65_000, "Java House", now - 500),
                sms_tx("BBB2222222", Flow::Out, 47_000, "Naivas Westlands", now - 400),
                sms_tx("CCC3333333", Flow::In, 1_000_000, "Acme LTD", now - 300),
                sms_tx("DDD4444444", Flow::Out, 30_000, "Jane Doe", now - 200),
                sms_tx("OLD0000000", Flow::Out, 100, "Ancient", now - 400 * 86_400),
            ],
            ..Default::default()
        };
        let r = s.import_sms(&inbox, now);
        assert!(r.cleared_sample);
        assert_eq!((r.added, r.matched), (3, 1));
        assert!(!s.has_sample());
        fn by(s: &Store, c: &str) -> Transaction { s.transactions.iter().find(|t| t.code.as_deref() == Some(c)).unwrap().clone() }
        assert_eq!(by(&s, "AAA1111111").title, "Lunch"); // merged, kept the user's name
        assert_eq!(s.category(by(&s, "BBB2222222").category).unwrap().name, "Groceries");
        assert_eq!(by(&s, "CCC3333333").category, RECEIVED);
        assert_eq!(by(&s, "DDD4444444").category, OTHER);

        // Syncing again adds nothing.
        assert_eq!(s.import_sms(&inbox, now), ImportReport::default());

        // Recategorise Jane once; her next transfer follows.
        let jane = by(&s, "DDD4444444").id;
        s.set_category(jane, 6);
        let more = Inbox { txs: vec![sms_tx("EEE5555555", Flow::Out, 20_000, "JANE DOE", now)], ..Default::default() };
        s.import_sms(&more, now);
        assert_eq!(by(&s, "EEE5555555").category, 6);

        // Deleted imports and reversals stay gone.
        s.remove(by(&s, "BBB2222222").id);
        assert_eq!(s.import_sms(&inbox, now).added, 0);
        let rev = Inbox { reversed: vec!["EEE5555555".into()], ..Default::default() };
        assert_eq!(s.import_sms(&rev, now).removed, 1);
    }

    #[test]
    fn keywords_match_whole_words() {
        use crate::sms::{Flow, SmsTx};
        let s = Store::seed();
        let cat = |party: &str| {
            let t = SmsTx { code: "X".into(), flow: Flow::Out, cents: 100, fee_cents: 0, party: party.into(), kind_hint: "", at: 0 };
            s.category(s.guess_category(&t)).unwrap().name.clone()
        };
        assert_eq!(cat("Martin Otieno"), "Other");
        assert_eq!(cat("Florence Wanjiku"), "Other");
        assert_eq!(cat("Shelly Akinyi"), "Other");
        assert_eq!(cat("Quick Mart Kilimani"), "Groceries");
        assert_eq!(cat("Naivas Supermarket"), "Groceries");
        assert_eq!(cat("Goodlife Pharmacy"), "Health");
        assert_eq!(cat("Shell Westlands"), "Transport");
        assert_eq!(cat("Kenya Power Prepaid"), "Bills");
        assert_eq!(cat("Java House Rupa"), "Dining");
    }

    #[test]
    fn unreadable_data_is_kept() {
        let dir = std::env::temp_dir().join(format!("pesa-corrupt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("data.json");
        std::fs::write(&p, "{ not json").unwrap();
        let s = Store::load_or_seed(Some(p.clone()));
        assert!(s.has_sample());
        let kept = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().contains("unreadable"));
        assert!(kept, "the unreadable file should be copied aside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_v1_sample_data() {
        let mut s = Store::seed();
        s.version = 1;
        for t in &mut s.transactions {
            t.sample = false;
        }
        s.categories.retain(|c| c.id != OTHER && c.id != RECEIVED);
        s.migrate();
        assert!(s.transactions.iter().all(|t| t.sample));
        assert!(s.category(OTHER).is_some() && s.category(RECEIVED).is_some());
        assert_eq!(s.category(9).unwrap().icon, "cap");
    }

    #[test]
    fn icon_migration_keeps_user_choices() {
        let mut s = Store::seed();
        s.version = 2;
        s.categories.iter_mut().find(|c| c.id == 9).unwrap().icon = "book".into();
        s.categories.iter_mut().find(|c| c.id == 4).unwrap().icon = "star".into();
        s.migrate();
        assert_eq!(s.category(9).unwrap().icon, "cap");
        assert_eq!(s.category(4).unwrap().icon, "star");
        assert_eq!(s.version, 3);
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
            code: None,
            sample: false,
        });
        assert_eq!(s.transactions.len(), n + 1);
        s.remove(id);
        assert_eq!(s.transactions.len(), n);
    }
}
