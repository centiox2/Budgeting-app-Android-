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
    Read(Balances),
    /// The user hasn't granted READ_SMS (yet). `asked` is true if the system
    /// prompt was just shown.
    NoPermission { asked: bool },
    Unsupported,
    Failed(String),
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
