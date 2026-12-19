//! Reads M-PESA and M-Shwari balances out of Safaricom SMS confirmations.
//!
//! Safaricom states the balance at the end of most confirmations, e.g.
//!
//! * `… New M-PESA balance is Ksh12,345.67. Transaction cost, Ksh0.00.`
//! * `… M-Shwari balance is Ksh4,500.00 .M-PESA balance is Ksh2,234.00 .`
//! * `… New M-Shwari saving account balance is Ksh5,500.00.`
//! * `Your account balance was: M-PESA Account : Ksh1,234.00 …`
//!
//! The parser looks for an account name followed closely by "balance" (or
//! "Account :") and then an amount, and ignores Fuliza limits and amounts
//! owed. Only the newest message that states each balance counts.

/// A balance in cents, with the time (Unix seconds) of the message it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub cents: i64,
    pub at: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Balances {
    pub mpesa: Option<Found>,
    pub mshwari: Option<Found>,
    /// How many Safaricom messages were looked at.
    pub scanned: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    Mpesa,
    Mshwari,
}

/// What a sync attempt produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Read(Inbox),
    /// The user hasn't granted READ_SMS (yet). `asked` is true if the system
    /// prompt was just shown.
    NoPermission { asked: bool },
    Unsupported,
    Failed(String),
}

/// Everything useful in the inbox: balances plus money in and out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inbox {
    pub balances: Balances,
    pub txs: Vec<SmsTx>,
    /// Transaction codes Safaricom says were reversed.
    pub reversed: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Out,
    In,
}

/// One M-PESA transaction from a confirmation SMS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmsTx {
    pub code: String,
    pub flow: Flow,
    pub cents: i64,
    pub fee_cents: i64,
    /// Who was paid or who paid, tidied up ("Java House Rupa").
    pub party: String,
    /// "airtime" for airtime purchases; otherwise empty.
    pub kind_hint: &'static str,
    pub at: i64,
}

/// Reads balances and transactions from messages given newest first as (body, unix seconds).
pub fn read_inbox<'a>(messages: impl IntoIterator<Item = (&'a str, i64)> + Clone) -> Inbox {
    let balances = scan(messages.clone());
    let mut txs = Vec::new();
    let mut reversed = Vec::new();
    for (body, at) in messages {
        if let Some(code) = reversal(body) {
            reversed.push(code);
        } else if let Some(t) = transaction(body, at) {
            if !txs.iter().any(|x: &SmsTx| x.code == t.code) {
                txs.push(t);
            }
        }
    }
    Inbox { balances, txs, reversed }
}

fn code_of(body: &str) -> Option<String> {
    let first = body.split_whitespace().next()?;
    let ok = (8..=12).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && first.chars().any(|c| c.is_ascii_digit());
    ok.then(|| first.to_string())
}

fn reversal(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    let i = lower.find("has been reversed")?;
    // "... Transaction SLJ4K2M8QZ has been reversed."
    let before = &body[..i];
    let code = before.split_whitespace().last()?.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    code_of(code).or_else(|| (code.len() >= 8).then(|| code.to_string()))
}

/// Text right after `key` up to where the date part starts (" on 19/12/24"),
/// "for account", or the end of the sentence.
fn party_after(body: &str, lower: &str, key: &str) -> Option<String> {
    let start = lower.find(key)? + key.len();
    let rest = &body[start..];
    let rest_l = &lower[start..];
    let mut end = rest.len();
    for stop in [" for account", ". on ", ".on ", " on ", ". new m-pesa", " new m-pesa"] {
        let mut from = 0;
        while let Some(p) = rest_l[from..].find(stop) {
            let at = from + p;
            // " on " must be followed by a date to count as the end.
            let is_date = !stop.contains(" on") || rest_l[at + stop.len()..].starts_with(|c: char| c.is_ascii_digit());
            if is_date {
                end = end.min(at);
                break;
            }
            from = at + stop.len();
        }
    }
    let raw = rest[..end].trim().trim_end_matches('.').trim();
    // Drop a trailing phone number ("JANE DOE 0722000000", "254722***000").
    let words: Vec<&str> = raw
        .split_whitespace()
        .filter(|w| !(w.len() >= 9 && w.chars().all(|c| c.is_ascii_digit() || c == '*')))
        .collect();
    let name = tidy(&words.join(" "));
    (!name.is_empty()).then_some(name)
}

/// "JAVA HOUSE RUPA" → "Java House Rupa"; vowel-less words such as KPLC stay.
pub fn tidy(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let has_vowel = w.chars().any(|c| "aeiouAEIOU".contains(c));
            if !has_vowel || w.len() <= 2 {
                w.to_string()
            } else {
                let mut cs = w.chars();
                match cs.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn amount_after(lower: &str, key: &str) -> Option<i64> {
    let i = lower.find(key)? + key.len();
    let rest = &lower[i..];
    let k = rest.find("ksh")?;
    if k > 12 {
        return None;
    }
    amount(&rest[k + 3..])
}

fn transaction(body: &str, at: i64) -> Option<SmsTx> {
    let code = code_of(body)?;
    let lower = body.to_ascii_lowercase();
    if !lower.contains("confirmed") {
        return None;
    }
    // Moving your own money around isn't spending.
    let own_money = ["m-shwari", "withdraw ksh", "give ksh", "lock savings", "kcb m-pesa", "fuliza m-pesa amount"];
    if own_money.iter().any(|w| lower.contains(w)) && !lower.contains(" paid to ") {
        return None;
    }
    let fee = amount_after(&lower, "transaction cost").unwrap_or(0);
    let tx = |flow, cents, party: String, kind_hint| SmsTx { code: code.clone(), flow, cents, fee_cents: fee, party, kind_hint, at };

    if lower.contains("you have received") {
        let cents = amount_after(&lower, "you have received")?;
        let party = party_after(body, &lower, " from ").unwrap_or_else(|| "M-PESA".into());
        return Some(SmsTx { fee_cents: 0, ..tx(Flow::In, cents, party, "") });
    }
    if lower.contains("of airtime") {
        let i = lower.find("ksh")?;
        let cents = amount(&lower[i + 3..])?;
        return Some(tx(Flow::Out, cents, "Airtime".into(), "airtime"));
    }
    for key in [" paid to ", " sent to "] {
        if let Some(p) = lower.find(key) {
            let before = &lower[..p];
            let k = before.rfind("ksh")?;
            let cents = amount(&before[k + 3..])?;
            let party = party_after(body, &lower, key)?;
            return Some(tx(Flow::Out, cents, party, ""));
        }
    }
    None
}

/// Scans messages given newest first as (body, unix seconds).
pub fn scan<'a>(messages: impl IntoIterator<Item = (&'a str, i64)>) -> Balances {
    let mut out = Balances::default();
    for (body, at) in messages {
        out.scanned += 1;
        let (m, s) = parse(body);
        if out.mpesa.is_none() {
            out.mpesa = m.map(|cents| Found { cents, at });
        }
        if out.mshwari.is_none() {
            out.mshwari = s.map(|cents| Found { cents, at });
        }
        if out.mpesa.is_some() && out.mshwari.is_some() {
            break;
        }
    }
    out
}

/// Balances stated in one message: (M-PESA, M-Shwari), in cents.
pub fn parse(body: &str) -> (Option<i64>, Option<i64>) {
    let lower = body.to_lowercase();
    let mut mpesa = None;
    let mut mshwari = None;
    for (key, account) in [
        ("m-pesa", Account::Mpesa),
        ("mpesa", Account::Mpesa),
        ("m-shwari", Account::Mshwari),
        ("mshwari", Account::Mshwari),
    ] {
        let mut from = 0;
        while let Some(pos) = lower[from..].find(key) {
            let start = from + pos;
            from = start + key.len();
            // "Fuliza M-PESA …" is credit, never a balance.
            if lower[..start].trim_end().ends_with("fuliza") {
                continue;
            }
            if let Some(cents) = balance_after(&lower, from) {
                let slot = match account {
                    Account::Mpesa => &mut mpesa,
                    Account::Mshwari => &mut mshwari,
                };
                if slot.is_none() {
                    *slot = Some(cents);
                }
                break;
            }
        }
    }
    (mpesa, mshwari)
}

/// Looks for "… balance … Ksh<amount>" shortly after an account name.
fn balance_after(lower: &str, from: usize) -> Option<i64> {
    let rest = &lower[from..];
    let ksh = rest.find("ksh")?;
    let between = &rest[..ksh];
    if between.len() > 48 {
        return None;
    }
    let says_balance = between.contains("balance") || between.contains("account :") || between.contains("account:");
    let other_account = ["m-pesa", "mpesa", "m-shwari", "mshwari", "fuliza", "limit", "amount", "owe"]
        .iter()
        .any(|w| between.contains(w));
    if !says_balance || other_account {
        return None;
    }
    amount(&rest[ksh + 3..])
}

/// Parses "12,345.67" (after optional "." or spaces) into cents.
fn amount(s: &str) -> Option<i64> {
    let s = s.trim_start_matches(['.', ' ', ':']);
    let mut whole: i64 = 0;
    let mut cents: i64 = 0;
    let mut digits = 0;
    let mut frac_digits = 0;
    let mut in_frac = false;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        match c {
            '0'..='9' if !in_frac => {
                whole = whole.checked_mul(10)?.checked_add(c as i64 - '0' as i64)?;
                digits += 1;
            }
            '0'..='9' if in_frac && frac_digits < 2 => {
                cents = cents * 10 + (c as i64 - '0' as i64);
                frac_digits += 1;
            }
            ',' if !in_frac && digits > 0 => {}
            '.' if !in_frac && digits > 0 && bytes.get(i + 1).is_some_and(|b| b.is_ascii_digit()) => in_frac = true,
            _ => break,
        }
        i += 1;
    }
    if digits == 0 {
        return None;
    }
    if frac_digits == 1 {
        cents *= 10;
    }
    Some(whole * 100 + cents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paid_to_merchant() {
        let m = "SLJ4K2M8QZ Confirmed. Ksh650.00 paid to JAVA HOUSE RUPA. on 19/12/24 at 1:42 PM.New M-PESA balance is Ksh12,345.67. Transaction cost, Ksh0.00. Amount you can transact within the day is 499,350.00.";
        assert_eq!(parse(m), (Some(1_234_567), None));
    }

    #[test]
    fn received() {
        let m = "SLK1AB2CD3 Confirmed.You have received Ksh71,000.00 from ACME LTD 0712345678 on 15/12/24 at 9:00 AM  New M-PESA balance is Ksh83,120.00. Earn interest daily on Ziidi MMF";
        assert_eq!(parse(m), (Some(8_312_000), None));
    }

    #[test]
    fn to_mshwari() {
        let m = "SLM9XY8ZW7 Confirmed.Ksh500.00 transferred to M-Shwari account on 19/12/24 at 8:12 PM. M-PESA balance is Ksh1,234.00 .New M-Shwari saving account balance is Ksh5,500.00. Transaction cost Ksh.0.00";
        assert_eq!(parse(m), (Some(123_400), Some(550_000)));
    }

    #[test]
    fn from_mshwari() {
        let m = "SLN2QW3ER4 Confirmed.Ksh1,000.00 transferred from M-Shwari account on 18/12/24 at 7:05 AM. M-Shwari balance is Ksh4,500.00 .M-PESA balance is Ksh2,234.00 .Transaction cost Ksh.0.00";
        assert_eq!(parse(m), (Some(223_400), Some(450_000)));
    }

    #[test]
    fn balance_enquiry() {
        let m = "SLP5TY6UI7 Confirmed. Your account balance was: M-PESA Account : Ksh9,079.50 Business Account : Ksh0.00 on 19/12/24 at 4:10 PM. Transaction cost, Ksh0.00.";
        assert_eq!(parse(m), (Some(907_950), None));
    }

    #[test]
    fn fuliza_is_ignored() {
        let m = "SLQ1ZX2CV3 Confirmed. Fuliza M-PESA amount is Ksh 200.00. Access Fee charged Ksh 2.00. Total Fuliza M-PESA outstanding amount is Ksh 202.00 due on 18/01/25. To check daily charges, Dial *234*0#OK Select Query Charges";
        assert_eq!(parse(m), (None, None));
        let m = "SLR4BN5MK6 Confirmed. Ksh300.00 sent to JANE DOE 0722000000 on 19/12/24 at 6:00 PM. New M-PESA balance is Ksh0.00. Transaction cost, Ksh7.00. Available Fuliza M-PESA limit is Ksh1,000.00.";
        assert_eq!(parse(m), (Some(0), None));
    }

    #[test]
    fn unrelated_messages() {
        assert_eq!(parse("Dear customer, get 1GB for Ksh 50. Dial *544#"), (None, None));
        assert_eq!(parse("M-PESA: Your PIN was changed."), (None, None));
    }

    fn one(m: &str) -> Option<SmsTx> {
        let i = read_inbox([(m, 100)]);
        i.txs.into_iter().next()
    }

    #[test]
    fn transactions() {
        let t = one("SLJ4K2M8QZ Confirmed. Ksh650.00 paid to JAVA HOUSE RUPA. on 19/12/24 at 1:42 PM.New M-PESA balance is Ksh12,345.67. Transaction cost, Ksh0.00. Amount you can transact within the day is 499,350.00.").unwrap();
        assert_eq!((t.code.as_str(), t.flow, t.cents, t.fee_cents, t.party.as_str()), ("SLJ4K2M8QZ", Flow::Out, 65_000, 0, "Java House Rupa"));

        let t = one("SLR4BN5MK6 Confirmed. Ksh300.00 sent to JANE DOE 0722000000 on 19/12/24 at 6:00 PM. New M-PESA balance is Ksh0.00. Transaction cost, Ksh7.00.").unwrap();
        assert_eq!((t.cents, t.fee_cents, t.party.as_str()), (30_000, 700, "Jane Doe"));

        let t = one("SLS7DF8GH9 Confirmed. Ksh1,500.00 sent to KPLC PREPAID for account 37123456789 on 18/12/24 at 7:20 PM New M-PESA balance is Ksh2,000.00. Transaction cost, Ksh0.00.").unwrap();
        assert_eq!((t.cents, t.party.as_str()), (150_000, "KPLC Prepaid"));

        let t = one("SLK1AB2CD3 Confirmed.You have received Ksh71,000.00 from ACME LTD 0712345678 on 15/12/24 at 9:00 AM  New M-PESA balance is Ksh83,120.00.").unwrap();
        assert_eq!((t.flow, t.cents, t.party.as_str()), (Flow::In, 7_100_000, "Acme LTD"));

        let t = one("SLT2JK3LZ4 Confirmed. You bought Ksh100.00 of airtime on 19/12/24 at 8:00 AM. New M-PESA balance is Ksh1,900.00. Transaction cost, Ksh0.00.").unwrap();
        assert_eq!((t.cents, t.kind_hint, t.party.as_str()), (10_000, "airtime", "Airtime"));
    }

    #[test]
    fn own_money_is_skipped() {
        assert!(one("SLM9XY8ZW7 Confirmed.Ksh500.00 transferred to M-Shwari account on 19/12/24 at 8:12 PM. M-PESA balance is Ksh1,234.00 .New M-Shwari saving account balance is Ksh5,500.00.").is_none());
        assert!(one("SLU5QW6ER7 Confirmed.on 19/12/24 at 2:00 PMWithdraw Ksh2,000.00 from 123456 - JOHN AGENT SHOP New M-PESA balance is Ksh1,000.00. Transaction cost, Ksh29.00.").is_none());
        assert!(one("SLV8TY9UI0 Confirmed. On 19/12/24 at 3:00 PM Give Ksh1,000.00 cash to JANE AGENT New M-PESA balance is Ksh3,000.00.").is_none());
        assert!(one("Dear customer, get 1GB for Ksh 50. Dial *544#").is_none());
    }

    #[test]
    fn reversals_and_duplicates() {
        let m = "SLJ4K2M8QZ Confirmed. Ksh650.00 paid to JAVA HOUSE. on 19/12/24 at 1:42 PM.New M-PESA balance is Ksh1.00.";
        let r = "SLW1ZX2CV3 Confirmed. Transaction SLJ4K2M8QZ has been reversed. Your account balance is now Ksh651.00.";
        let i = read_inbox([(r, 300), (m, 200), (m, 100)]);
        assert_eq!(i.txs.len(), 1);
        assert_eq!(i.reversed, vec!["SLJ4K2M8QZ".to_string()]);
    }

    #[test]
    fn tidy_names() {
        assert_eq!(tidy("NAIVAS SUPERMARKET"), "Naivas Supermarket");
        assert_eq!(tidy("KFC  CJ'S"), "KFC CJ'S");
    }

    #[test]
    fn newest_wins() {
        let msgs = [
            ("Ksh100.00 sent to X. New M-PESA balance is Ksh900.00.", 300),
            ("Ksh50.00 transferred from M-Shwari account. M-Shwari balance is Ksh4,950.00 .M-PESA balance is Ksh1,000.00 .", 200),
            ("New M-PESA balance is Ksh1.00.", 100),
        ];
        let b = scan(msgs.iter().map(|(b, t)| (*b, *t)));
        assert_eq!(b.mpesa, Some(Found { cents: 90_000, at: 300 }));
        assert_eq!(b.mshwari, Some(Found { cents: 495_000, at: 200 }));
        assert_eq!(b.scanned, 2);
    }
}
