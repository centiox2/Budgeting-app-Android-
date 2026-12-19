//! Glue between the data layer ([`crate::model`]) and the Slint UI.

use crate::model::{self, Group, Kind, Store, Transaction};
use crate::sms;
use std::sync::Arc;
use crate::{ActivityRow, App, AppWindow, Cat, QuickLog, SavedInfo, Theme, Tx};
use chrono::{Datelike, Duration, NaiveDate, Timelike};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

struct State {
    store: Store,
    filter: i32,
    activity_query: String,
    category_query: String,
    last_saved: Option<u64>,
    syncing: bool,
    /// Messages scanned in the last successful sync.
    sms_found: Option<usize>,
}

type Shared = Rc<RefCell<State>>;

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn today() -> NaiveDate {
    model::now().date_naive()
}

fn safe_today(store: &Store, d: NaiveDate) -> i64 {
    store.safe_today(d)
}

/// Reads balances from SMS on a worker thread. `ask` allows the permission prompt.
pub type SmsReader = Arc<dyn Fn(bool) -> sms::Outcome + Send + Sync>;

thread_local! {
    static CTX: RefCell<Option<(Shared, slint::Weak<AppWindow>, Option<SmsReader>)>> = const { RefCell::new(None) };
}

/// Starts an SMS balance sync (no-op if one is running or there's no reader).
pub fn sync_sms(ask: bool) {
    let Some((st, weak, reader)) = CTX.with(|c| c.borrow().clone()) else { return };
    let Some(ui) = weak.upgrade() else { return };
    let app = ui.global::<App>();
    let Some(reader) = reader else {
        app.set_sms_state(3);
        return;
    };
    if st.borrow().syncing {
        return;
    }
    st.borrow_mut().syncing = true;
    if ask {
        let mut s = st.borrow_mut();
        s.store.settings.sms_asked = true;
        s.store.save();
    }
    app.set_sms_state(1);
    std::thread::spawn(move || {
        let outcome = reader(ask);
        let _ = slint::invoke_from_event_loop(move || apply_sms(outcome));
    });
}

/// Applies a finished SMS read on the UI thread (public for the screenshot tool).
pub fn apply_sms(outcome: sms::Outcome) {
    let Some((st, weak, _)) = CTX.with(|c| c.borrow().clone()) else { return };
    let Some(ui) = weak.upgrade() else { return };
    let mut s = st.borrow_mut();
    s.syncing = false;
    let state = match &outcome {
        sms::Outcome::Read(inbox) => {
            if s.store.wallet.merge_sms(&inbox.balances) {
                s.store.save();
            }
            s.sms_found = Some(inbox.balances.scanned);
            if s.store.settings.import_sms {
                let r = s.store.import_sms(inbox, model::now().timestamp());
                let plural = |n: usize| if n == 1 { "" } else { "s" };
                let mut parts = Vec::new();
                if r.added > 0 {
                    parts.push(format!("{} M-PESA transaction{} added", r.added, plural(r.added)));
                }
                if r.matched > 0 {
                    parts.push(format!("{} matched", r.matched));
                }
                if r.removed > 0 {
                    parts.push(format!("{} reversed", r.removed));
                }
                if !parts.is_empty() {
                    let msg = parts.join(" · ");
                    ui.invoke_toast(ss(msg));
                }
            }
            0
        }
        sms::Outcome::NoPermission { .. } => 2,
        sms::Outcome::Unsupported => 3,
        sms::Outcome::Failed(e) => {
            eprintln!("SMS sync failed: {e}");
            4
        }
    };
    ui.global::<App>().set_sms_state(state);
    refresh(&ui, &s);
}

fn ago(at: i64, today: NaiveDate) -> String {
    let t = model::date_of(at);
    format!("{} {:02}:{:02}", model::day_label(t.date_naive(), today), t.hour(), t.minute())
}

fn balance_note(b: Option<model::Balance>, today: NaiveDate) -> String {
    match b {
        None => "Not found yet".into(),
        Some(b) => match b.source {
            model::Source::Sms => format!("From SMS · {}", ago(b.at, today)),
            model::Source::Manual => format!("Entered by you · {}", ago(b.at, today)),
            model::Source::Sample => "Sample figure".into(),
        },
    }
}

fn refresh_wallet(ui: &AppWindow, st: &State) {
    let app = ui.global::<App>();
    let w = &st.store.wallet;
    let d = today();
    let shillings = |b: Option<model::Balance>| b.map_or(0, |b| ((b.cents + 50) / 100) as i32);
    app.set_mpesa_balance(shillings(w.mpesa));
    app.set_mshwari_balance(shillings(w.mshwari));
    app.set_has_mpesa(w.mpesa.is_some());
    app.set_has_mshwari(w.mshwari.is_some());
    app.set_balance_known(w.total_cents().is_some());
    app.set_total_balance(w.total_cents().map_or(0, |c| ((c + 50) / 100) as i32));
    app.set_mpesa_note(ss(balance_note(w.mpesa, d)));
    app.set_mshwari_note(ss(balance_note(w.mshwari, d)));
    // One line under the total: the freshest source.
    let newest = [w.mpesa, w.mshwari].into_iter().flatten().max_by_key(|b| b.at);
    let note = match newest {
        None => "Tap to add your balances".to_string(),
        Some(b) if b.source == model::Source::Sample => "Sample balances · tap to sync".to_string(),
        Some(b) => balance_note(Some(b), d),
    };
    app.set_balance_note(ss(note));
    if st.sms_found == Some(0) {
        app.set_sms_hint(ss("No M-PESA messages found on this phone yet."));
    } else {
        app.set_sms_hint(ss(""));
    }
}

fn to_tx(store: &Store, t: &Transaction, with_date: bool) -> Tx {
    let cat = store.category(t.category);
    let when = model::date_of(t.at);
    let time = format!("{:02}:{:02}", when.hour(), when.minute());
    let cat_name = cat.map(|c| c.name.as_str()).unwrap_or("Other");
    let cat_name = if t.title == cat_name { t.method.as_str() } else { cat_name };
    let subtitle = if with_date {
        format!("{cat_name} · {}", model::day_label(when.date_naive(), today()))
    } else {
        format!("{cat_name} · {time}")
    };
    Tx {
        id: t.id as i32,
        title: ss(&t.title),
        subtitle: ss(subtitle),
        amount: t.amount as i32,
        income: t.kind == Kind::Income,
        icon: ss(cat.map(|c| c.icon.as_str()).unwrap_or("tag")),
        group: cat.map(|c| c.group.index()).unwrap_or(0),
        category: t.category as i32,
        source: ss(match &t.code {
            Some(code) => format!("From M-PESA SMS · {code}"),
            None if t.sample => "Sample entry".into(),
            None => format!("Added by you · {}", t.method),
        }),
        note: ss(&t.note),
    }
}

fn to_cat(store: &Store, c: &model::Category, d: NaiveDate) -> Cat {
    let spent = store.spent_in(c.id, d);
    let progress = if c.budget > 0 { spent as f32 / c.budget as f32 } else { 0.0 };
    let left = c.budget - spent;
    let days = Store::days_left(d);
    let warn = c.budget > 0 && progress >= 0.8 && c.group != Group::Savings;
    let caption = if c.budget == 0 {
        if spent > 0 { format!("{} spent · no budget", model::group_digits(spent)) } else { "No budget yet".into() }
    } else if c.group == Group::Savings && c.icon == "shield" {
        if left > 0 {
            format!("Move {} by month end to hit your goal", model::group_digits(left))
        } else {
            "Goal reached this month".into()
        }
    } else if left < 0 {
        format!("{} over budget", model::group_digits(-left))
    } else if left == 0 {
        "Fully used".into()
    } else if warn {
        format!("{} left · close to limit", model::group_digits(left))
    } else if c.group == Group::Needs && left > 0 && days > 1 {
        format!("{} left · about {} a day", model::group_digits(left), model::group_digits(left / days))
    } else {
        format!("{} left", model::group_digits(left))
    };
    Cat {
        id: c.id as i32,
        name: ss(&c.name),
        icon: ss(&c.icon),
        group: c.group.index(),
        spent: spent as i32,
        budget: c.budget as i32,
        progress,
        caption: ss(caption),
        warn,
    }
}

fn refresh(ui: &AppWindow, st: &State) {
    let s = &st.store;
    let app = ui.global::<App>();
    let now = model::now();
    let d = now.date_naive();

    // Header
    let name = s.settings.name.trim();
    app.set_name(ss(name));
    app.set_initial(ss(name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or("·".into())));
    app.set_greeting(ss(model::greeting(now)));
    app.set_month(ss(d.format("%B").to_string()));
    let (spent, received) = s.month_totals(d);
    let budget = s.total_budget();
    app.set_left(s.left_to_spend(d) as i32);
    app.set_budget_total(budget as i32);
    app.set_spent_total(spent as i32);
    app.set_received_total(received as i32);
    app.set_spent_progress(if budget > 0 { spent as f32 / budget as f32 } else { 0.0 });
    app.set_safe_today(safe_today(s, d) as i32);
    refresh_wallet(ui, st);
    app.set_days_left(Store::days_left(d) as i32);

    // Home
    let quick: Vec<QuickLog> = s
        .quick_logs()
        .into_iter()
        .take(3)
        .map(|(title, amount, category)| QuickLog { title: ss(title), amount: amount as i32, category: category as i32 })
        .collect();
    app.set_quick_logs(model(quick));
    let mut today_txs: Vec<Tx> = s
        .transactions
        .iter()
        .filter(|t| model::date_of(t.at).date_naive() == d)
        .map(|t| to_tx(s, t, false))
        .collect();
    // Chronological, newest few kept.
    if today_txs.len() > 5 {
        today_txs.drain(..today_txs.len() - 5);
    }
    app.set_today(model(today_txs));

    // Budget alert: the most-used category above 80% of its budget.
    let days = Store::days_left(d);
    let alert = s
        .categories
        .iter()
        .filter(|c| c.budget > 0 && c.group != Group::Savings && c.group != Group::Income)
        .map(|c| (c, s.spent_in(c.id, d) as f64 / c.budget as f64))
        // Exactly 100% is usually a planned fixed payment (rent), not a surprise.
        .filter(|(c, p)| *p >= 0.8 && s.spent_in(c.id, d) != c.budget)
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    match alert {
        Some((c, p)) if p > 1.0 => {
            app.set_alert(ss(format!("{} is over budget by {}", c.name, model::group_digits(s.spent_in(c.id, d) - c.budget))));
            app.set_alert_category(c.id as i32);
        }
        Some((c, p)) => {
            app.set_alert(ss(format!("{} is at {}% with {} days to go", c.name, (p * 100.0).round(), days)));
            app.set_alert_category(c.id as i32);
        }
        None => {
            app.set_alert(ss(""));
            app.set_alert_category(-1);
        }
    }

    // Activity
    refresh_activity(ui, st);

    // Categories
    refresh_categories(ui, st);

    // Budgets
    let mut budgets: Vec<Cat> = s
        .categories
        .iter()
        .filter(|c| c.budget > 0 && c.group != Group::Income)
        .map(|c| to_cat(s, c, d))
        .collect();
    // Needs & wants first by spend, savings goals last (as in the design).
    budgets.sort_by_key(|c| c.group == 2);
    app.set_budgets(model(budgets));
    let ideal = (d.day() as f64 / model::days_in_month(d) as f64) * budget as f64;
    let pace = if budget == 0 {
        "Set a budget to see your pace".to_string()
    } else {
        let diff = (spent as f64 - ideal) / budget as f64 * 100.0;
        if diff.abs() < 1.0 {
            "Right on your usual pace".into()
        } else if diff < 0.0 {
            format!("{}% under your usual pace", diff.abs().round())
        } else {
            format!("{}% over your usual pace", diff.round())
        }
    };
    app.set_pace(ss(pace));

    // Theme
    let theme = ui.global::<Theme>();
    theme.set_accent(s.settings.accent);
    theme.set_dark(s.settings.dark);
    theme.set_reduce_motion(s.settings.reduce_motion);
    app.set_import_sms(s.settings.import_sms);
}

fn refresh_activity(ui: &AppWindow, st: &State) {
    let s = &st.store;
    let app = ui.global::<App>();
    let d = today();
    let q = st.activity_query.to_lowercase();
    let mut rows: Vec<ActivityRow> = Vec::new();
    let mut current: Option<NaiveDate> = None;
    let mut header_index = 0usize;
    let mut day_total: i64 = 0;

    let matches = |t: &&Transaction| -> bool {
        let f = match st.filter {
            1 => t.kind == Kind::Expense,
            2 => t.kind == Kind::Income,
            3 => t.method == "M-Pesa",
            _ => true,
        };
        let cat = s.category(t.category).map(|c| c.name.to_lowercase()).unwrap_or_default();
        f && (q.is_empty() || t.title.to_lowercase().contains(&q) || cat.contains(&q) || t.note.to_lowercase().contains(&q))
    };
    let close = |rows: &mut Vec<ActivityRow>, idx: usize, total: i64| {
        if let Some(r) = rows.get_mut(idx) {
            r.total = ss(if total > 0 { format!("+{}", model::group_digits(total)) } else { model::group_digits(total) });
        }
    };
    for t in s.transactions.iter().rev().filter(matches).take(300) {
        let day = model::date_of(t.at).date_naive();
        if current != Some(day) {
            if current.is_some() {
                close(&mut rows, header_index, day_total);
            }
            current = Some(day);
            day_total = 0;
            header_index = rows.len();
            rows.push(ActivityRow { header: true, label: ss(model::day_label(day, d)), total: ss(""), tx: Tx::default() });
        }
        day_total += if t.kind == Kind::Income { t.amount } else { -t.amount };
        rows.push(ActivityRow { header: false, label: ss(""), total: ss(""), tx: to_tx(s, t, false) });
    }
    if current.is_some() {
        close(&mut rows, header_index, day_total);
    }
    app.set_activity(model(rows));

    let week_start = d - Duration::days(d.weekday().num_days_from_monday() as i64);
    let week: i64 = s
        .transactions
        .iter()
        .filter(|t| t.kind == Kind::Expense && model::date_of(t.at).date_naive() >= week_start)
        .map(|t| t.amount)
        .sum();
    app.set_week_spent(week as i32);
    app.set_activity_filter(st.filter);
}

fn refresh_categories(ui: &AppWindow, st: &State) {
    let s = &st.store;
    let app = ui.global::<App>();
    let d = today();
    let q = st.category_query.to_lowercase();
    let pick = |g: Group| -> Vec<Cat> {
        s.categories
            .iter()
            .filter(|c| c.group == g && (q.is_empty() || c.name.to_lowercase().contains(&q)))
            .map(|c| to_cat(s, c, d))
            .collect()
    };
    let budget_of = |g: Group| -> i32 {
        s.categories.iter().filter(|c| c.group == g).map(|c| c.budget).sum::<i64>() as i32
    };
    app.set_needs(model(pick(Group::Needs)));
    app.set_wants(model(pick(Group::Wants)));
    app.set_savings(model(pick(Group::Savings)));
    app.set_income(model(pick(Group::Income)));
    app.set_needs_budget(budget_of(Group::Needs));
    app.set_wants_budget(budget_of(Group::Wants));
    app.set_savings_budget(budget_of(Group::Savings));

    let pinned = |income: bool| -> Vec<Cat> {
        s.categories
            .iter()
            .filter(|c| c.pinned && (c.group == Group::Income) == income)
            .take(7)
            .map(|c| to_cat(s, c, d))
            .collect()
    };
    app.set_pinned_expense(model(pinned(false)));
    app.set_pinned_income(model(pinned(true)));
}

fn show_saved(ui: &AppWindow, st: &State, t: &Transaction) {
    let s = &st.store;
    let d = today();
    let cat = s.category(t.category);
    let name = cat.map(|c| c.name.clone()).unwrap_or_default();
    let spent = s.spent_in(t.category, d);
    let budget = cat.map(|c| c.budget).unwrap_or(0);
    let income = t.kind == Kind::Income;
    let left = budget - spent;
    let days = Store::days_left(d);
    let caption = if income {
        let (_, received) = s.month_totals(d);
        format!("{} received in {} so far.", model::group_digits(received), d.format("%B"))
    } else if budget == 0 {
        format!("{} spent on {} this month.", model::group_digits(spent), name)
    } else if left < 0 {
        format!("That's {} over for {}. The rest of your budget can cover it.", model::group_digits(-left), name)
    } else {
        let per = left / days.max(1);
        let tail = if left as f64 / budget as f64 > 0.15 { " — still on track." } else { ". Worth easing off for a bit." };
        if days > 1 {
            format!("KES {} left for {} days. That's about {} a day{}", model::group_digits(left), days, model::group_digits(per), tail)
        } else {
            format!("KES {} left for today{}", model::group_digits(left), tail)
        }
    };
    let info = SavedInfo {
        income,
        amount: t.amount as i32,
        line: ss(format!("{} · {}", name, t.method)),
        cat_name: ss(&name),
        spent_before: if income { 0 } else { (spent - t.amount) as i32 },
        spent: spent as i32,
        budget: budget as i32,
        warn: budget > 0 && spent as f64 / budget as f64 >= 0.8 && cat.map(|c| c.group != Group::Savings).unwrap_or(true),
        caption: ss(caption),
        safe_today: safe_today(s, d) as i32,
        has_budget: budget > 0 && !income,
    };
    ui.global::<App>().set_saved(info);
}

fn data_path(base: Option<PathBuf>) -> Option<PathBuf> {
    base.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/quick-add")))
        .map(|p| p.join("data.json"))
}

/// Builds the window, loads data and wires every callback.
pub fn build(data_dir: Option<PathBuf>, sms_reader: Option<SmsReader>) -> Result<AppWindow, slint::PlatformError> {
    let ui = AppWindow::new()?;
    let store = Store::load_or_seed(data_path(data_dir));
    let state: Shared = Rc::new(RefCell::new(State {
        store,
        filter: 0,
        activity_query: String::new(),
        category_query: String::new(),
        last_saved: None,
        syncing: false,
        sms_found: None,
    }));
    let first_launch = !state.borrow().store.settings.sms_asked;
    CTX.with(|c| *c.borrow_mut() = Some((state.clone(), ui.as_weak(), sms_reader.clone())));
    refresh(&ui, &state.borrow());
    ui.global::<App>().set_sms_state(if sms_reader.is_some() { 0 } else { 3 });
    // Read balances at launch; the very first time this shows the permission prompt.
    // Wait until the window is up and drawn before touching JNI or showing a dialog.
    if sms_reader.is_some() {
        slint::Timer::single_shot(std::time::Duration::from_millis(1200), move || sync_sms(first_launch));
    }

    let app = ui.global::<App>();

    // Live hint under the amount: the consequence before you commit.
    app.on_hint({
        let st = state.clone();
        move |kind, category, amount| {
            let st = st.borrow();
            let s = &st.store;
            let d = today();
            let amount = amount as i64;
            if kind == 1 {
                return ss(if amount > 0 {
                    format!("Adds KES {} to assign in {}", model::group_digits(amount), d.format("%B"))
                } else {
                    "Type the amount you received".into()
                });
            }
            let Some(c) = s.category(category as u32) else { return ss("Pick a category") };
            if c.budget == 0 {
                return ss(format!("{} has no budget yet", c.name));
            }
            let left = c.budget - s.spent_in(c.id, d) - amount;
            if left >= 0 {
                ss(format!("{} will have KES {} left", c.name, model::group_digits(left)))
            } else {
                ss(format!("{} will be KES {} over", c.name, model::group_digits(-left)))
            }
        }
    });
    app.on_category_name({
        let st = state.clone();
        move |id| ss(st.borrow().store.category(id as u32).map(|c| c.name.as_str()).unwrap_or(""))
    });
    app.on_category_icon({
        let st = state.clone();
        move |id| ss(st.borrow().store.category(id as u32).map(|c| c.icon.as_str()).unwrap_or("tag"))
    });

    app.on_is_pinned({
        let st = state.clone();
        move |id| st.borrow().store.category(id as u32).map(|c| c.pinned).unwrap_or(false)
    });
    app.on_budget_of({
        let st = state.clone();
        move |id| st.borrow().store.category(id as u32).map(|c| c.budget as i32).unwrap_or(0)
    });
    app.on_day_label(|ago| {
        let d = today() - Duration::days(ago.max(0) as i64);
        ss(model::day_label(d, today()))
    });

    app.on_save_entry({
        let st = state.clone();
        let weak = ui.as_weak();
        move |kind, amount, category, method, day_offset, place, note, repeats| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            let kind = if kind == 1 { Kind::Income } else { Kind::Expense };
            let cat_name = st.store.category(category as u32).map(|c| c.name.clone()).unwrap_or_default();
            let now = model::now();
            let at = (now - Duration::days(day_offset.max(0) as i64)).timestamp();
            let title = if !place.trim().is_empty() {
                place.trim().split(',').next().unwrap_or("").trim().to_string()
            } else {
                cat_name
            };
            let t = Transaction {
                id: 0,
                kind,
                amount: amount as i64,
                category: category as u32,
                title,
                note: note.to_string(),
                method: method.to_string(),
                at,
                repeats,
                code: None,
                sample: false,
            };
            let id = st.store.add(t.clone());
            st.last_saved = Some(id);
            refresh(&ui, &st);
            show_saved(&ui, &st, &t);
        }
    });

    app.on_quick_log({
        let st = state.clone();
        let weak = ui.as_weak();
        move |index| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            let Some((title, amount, category)) = st.store.quick_logs().get(index as usize).cloned() else { return };
            // Reuse the full title and method from the most recent match.
            let prev = st
                .store
                .transactions
                .iter()
                .rev()
                .find(|t| t.category == category && t.amount == amount)
                .cloned();
            let t = Transaction {
                id: 0,
                kind: Kind::Expense,
                amount,
                category,
                title: prev.as_ref().map(|p| p.title.clone()).unwrap_or(title),
                note: String::new(),
                method: prev.map(|p| p.method).unwrap_or_else(|| "M-Pesa".into()),
                at: model::now().timestamp(),
                repeats: false,
                code: None,
                sample: false,
            };
            let id = st.store.add(t.clone());
            st.last_saved = Some(id);
            refresh(&ui, &st);
            show_saved(&ui, &st, &t);
        }
    });

    app.on_undo_last({
        let st = state.clone();
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            if let Some(id) = st.last_saved.take() {
                st.store.remove(id);
                refresh(&ui, &st);
            }
        }
    });

    app.on_delete_tx({
        let st = state.clone();
        let weak = ui.as_weak();
        move |id| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            st.store.remove(id as u64);
            refresh(&ui, &st);
        }
    });

    app.on_set_filter({
        let st = state.clone();
        let weak = ui.as_weak();
        move |f| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            st.filter = f;
            refresh_activity(&ui, &st);
        }
    });

    app.on_search_activity({
        let st = state.clone();
        let weak = ui.as_weak();
        move |q| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            st.activity_query = q.to_string();
            refresh_activity(&ui, &st);
        }
    });

    app.on_search_categories({
        let st = state.clone();
        let weak = ui.as_weak();
        move |q| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            st.category_query = q.to_string();
            refresh_categories(&ui, &st);
        }
    });

    app.on_create_category({
        let st = state.clone();
        let weak = ui.as_weak();
        move |name, group, icon, budget| -> i32 {
            let Some(ui) = weak.upgrade() else { return -1 };
            let mut st = st.borrow_mut();
            let name = name.trim();
            if name.is_empty() {
                return -1;
            }
            let id = st.store.add_category(name, &icon, Group::from_index(group), budget.max(0) as i64);
            refresh(&ui, &st);
            id as i32
        }
    });

    app.on_set_budget({
        let st = state.clone();
        let weak = ui.as_weak();
        move |id, amount| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            if let Some(c) = st.store.categories.iter_mut().find(|c| c.id == id as u32) {
                c.budget = amount.max(0) as i64;
            }
            st.store.save();
            refresh(&ui, &st);
        }
    });

    app.on_delete_category({
        let st = state.clone();
        let weak = ui.as_weak();
        move |id| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            let in_use = st.store.transactions.iter().any(|t| t.category == id as u32);
            if in_use {
                // Keep history intact: just drop the budget.
                if let Some(c) = st.store.categories.iter_mut().find(|c| c.id == id as u32) {
                    c.budget = 0;
                    c.pinned = false;
                }
            } else {
                st.store.categories.retain(|c| c.id != id as u32);
            }
            st.store.save();
            refresh(&ui, &st);
        }
    });

    let settings_cb = |f: fn(&mut model::Settings, Option<i32>, Option<bool>, Option<&str>)| {
        let st = state.clone();
        let weak = ui.as_weak();
        move |i: Option<i32>, b: Option<bool>, s: Option<&str>| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            f(&mut st.store.settings, i, b, s);
            st.store.save();
            refresh(&ui, &st);
        }
    };
    let accent = settings_cb(|s, i, _, _| s.accent = i.unwrap_or(0));
    app.on_set_accent(move |i| accent(Some(i), None, None));
    let dark = settings_cb(|s, _, b, _| s.dark = b.unwrap_or(false));
    app.on_set_dark(move |b| dark(None, Some(b), None));
    let motion = settings_cb(|s, _, b, _| s.reduce_motion = b.unwrap_or(false));
    app.on_set_reduce_motion(move |b| motion(None, Some(b), None));
    let name = settings_cb(|s, _, _, n| {
        let n = n.unwrap_or("").trim();
        if !n.is_empty() {
            s.name = n.chars().take(24).collect();
        }
    });
    app.on_set_name(move |n| name(None, None, Some(n.as_str())));

    app.on_reset_data({
        let st = state.clone();
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            let path = st.store.path.clone();
            let settings = st.store.settings.clone();
            let wallet = st.store.wallet;
            let mut fresh = Store::seed();
            fresh.path = path;
            fresh.settings = settings;
            // Real balances aren't sample data: keep them.
            if [wallet.mpesa, wallet.mshwari].iter().flatten().any(|b| b.source != model::Source::Sample) {
                fresh.wallet = wallet;
            }
            fresh.save();
            st.store = fresh;
            st.last_saved = None;
            refresh(&ui, &st);
        }
    });

    app.on_sync_sms(|| sync_sms(true));
    let import = settings_cb(|s, _, b, _| s.import_sms = b.unwrap_or(true));
    app.on_set_import_sms(move |b| {
        import(None, Some(b), None);
        if b {
            sync_sms(false);
        }
    });
    app.on_set_tx_category({
        let st = state.clone();
        let weak = ui.as_weak();
        move |id, cat| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            st.store.set_category(id as u64, cat as u32);
            refresh(&ui, &st);
        }
    });
    app.on_set_balance({
        let st = state.clone();
        let weak = ui.as_weak();
        move |account, amount| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            let acc = if account == 1 { sms::Account::Mshwari } else { sms::Account::Mpesa };
            st.store.wallet.set(acc, amount.max(0) as i64 * 100, model::now().timestamp());
            st.store.save();
            refresh(&ui, &st);
        }
    });

    // Keep "today", greetings and day counts right if the app stays open past midnight.
    let timer = slint::Timer::default();
    {
        let st = state.clone();
        let weak = ui.as_weak();
        // The greeting changes during the day too, so watch both.
        let stamp = || (today(), model::greeting(model::now()));
        let last = RefCell::new(stamp());
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(60), move || {
            let now = stamp();
            if *last.borrow() != now {
                *last.borrow_mut() = now;
                if let Some(ui) = weak.upgrade() {
                    refresh(&ui, &st.borrow());
                }
            }
        });
    }
    std::mem::forget(timer);

    Ok(ui)
}
