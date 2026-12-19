//! Renders every screen headlessly with Slint's software renderer and writes
//! PNGs, advancing a fake clock so animations settle (or are caught mid-way).
//!
//!     cargo run --example screenshot -- <out-dir>

use pesa::{App, AppWindow, Draft};
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, Model, PhysicalSize};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

thread_local! { static CLOCK: Cell<Duration> = const { Cell::new(Duration::ZERO) }; }

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        CLOCK.with(|c| c.get())
    }
}

// Phone size in dp and system-bar insets; override with SHOT_W, SHOT_H,
// SHOT_TOP and SHOT_BOTTOM to check other devices. The default is the
// OPPO A5 (2025): a 720 × 1604 px panel, 360 × 802 dp at 2× density.
fn env_or(name: &str, default: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}
thread_local! {
    static W: f32 = env_or("SHOT_W", 360.0);
    static H: f32 = env_or("SHOT_H", 802.0);
}
fn w() -> f32 { W.with(|w| *w) }
fn h() -> f32 { H.with(|h| *h) }
const SCALE: f32 = 2.0;

thread_local! { static FRAME: std::cell::RefCell<Option<(Rc<MinimalSoftwareWindow>, Vec<PremultipliedRgbaColor>)>> = const { std::cell::RefCell::new(None) }; }

fn advance(ms: u64) {
    // Step in ~60 fps frames and draw each one, so bindings are evaluated the
    // way they are on a device (animations start from what was on screen).
    let mut left = ms;
    while left > 0 {
        let step = left.min(16);
        CLOCK.with(|c| c.set(c.get() + Duration::from_millis(step)));
        slint::platform::update_timers_and_animations();
        FRAME.with(|f| {
            if let Some((win, buf)) = f.borrow_mut().as_mut() {
                let pw = (w() * SCALE) as usize;
                win.draw_if_needed(|r| {
                    r.render(buf, pw);
                });
            }
        });
        left -= step;
    }
}

/// A finger drag from `from` to `to` (logical px) over `ms`, like a scroll on a phone.
fn drag(window: &MinimalSoftwareWindow, from: (f32, f32), to: (f32, f32), ms: u64) {
    use slint::platform::PointerEventButton::Left;
    use slint::LogicalPosition as P;
    window.dispatch_event(WindowEvent::PointerPressed { position: P::new(from.0, from.1), button: Left });
    let steps = (ms / 16).max(1);
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let p = P::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        advance(16);
        window.dispatch_event(WindowEvent::PointerMoved { position: p });
    }
    window.dispatch_event(WindowEvent::PointerReleased { position: P::new(to.0, to.1), button: Left });
    window.dispatch_event(WindowEvent::PointerExited);
}

fn shot(window: &MinimalSoftwareWindow, dir: &str, name: &str) {
    let (pw, ph) = ((w() * SCALE) as usize, (h() * SCALE) as usize);
    let mut buf = vec![PremultipliedRgbaColor::default(); pw * ph];
    window.request_redraw();
    window.draw_if_needed(|r| {
        r.render(&mut buf, pw);
    });
    let mut bytes = Vec::with_capacity(pw * ph * 3);
    for p in &buf {
        // Opaque window background, so premultiplied == straight.
        bytes.extend_from_slice(&[p.red, p.green, p.blue]);
    }
    let path = format!("{dir}/{name}.png");
    let file = std::fs::File::create(&path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pw as u32, ph as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&bytes).unwrap();
    println!("wrote {path}");
}

/// Three M-PESA texts from "just now", newest first, like the inbox query returns them.
fn sample_inbox() -> Vec<(&'static str, i64)> {
    let now = chrono::Local::now().timestamp();
    vec![
        ("TLR4BN5MK6 Confirmed. Ksh300.00 sent to JANE DOE 0722000000 on 19/12/26 at 3:00 PM. New M-PESA balance is Ksh19,038.67. Transaction cost, Ksh7.00.", now - 60),
        ("TLK1AB2CD3 Confirmed.You have received Ksh7,000.00 from ACME LTD 0712345678 on 19/12/26 at 2:00 PM  New M-PESA balance is Ksh19,345.67.", now - 120),
        ("TLJ4K2M8QZ Confirmed. Ksh650.00 paid to JAVA HOUSE RUPA. on 19/12/26 at 1:42 PM.New M-PESA balance is Ksh12,345.67. Transaction cost, Ksh0.00.", now - 180),
    ]
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "screenshots".into());
    std::fs::create_dir_all(&dir).unwrap();
    let data = std::env::temp_dir().join(format!("quick-add-shot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless { window: window.clone() })).unwrap();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: SCALE });
    window.set_size(PhysicalSize::new((w() * SCALE) as u32, (h() * SCALE) as u32));

    FRAME.with(|f| {
        *f.borrow_mut() = Some((window.clone(), vec![PremultipliedRgbaColor::default(); (w() * SCALE * h() * SCALE) as usize]))
    });
    let ui: AppWindow = pesa::app::build(Some(data.clone()), None).unwrap();
    ui.set_extra_top_inset(env_or("SHOT_TOP", 32.0));
    ui.set_extra_bottom_inset(env_or("SHOT_BOTTOM", 16.0));
    ui.show().unwrap();
    let app = ui.global::<App>();
    let draft = ui.global::<Draft>();
    let only: Vec<String> = std::env::args().skip(2).collect();
    let want = |n: &str| only.is_empty() || only.iter().any(|o| n.starts_with(o.as_str()));

    advance(3000);
    if want("01") { shot(&window, &dir, "01-home"); }
    // Scroll the home screen: from the list, then from the header.
    drag(&window, (w() / 2.0, h() - 200.0), (w() / 2.0, h() - 600.0), 300);
    advance(1500);
    if want("19") { shot(&window, &dir, "19-home-scrolled"); }
    drag(&window, (w() / 2.0, 200.0), (w() / 2.0, 700.0), 300);
    advance(1500);
    if want("19") { shot(&window, &dir, "19b-home-back"); }

    ui.set_balance_open(true);
    advance(1200);
    if want("16") { shot(&window, &dir, "16-balances"); }
    ui.set_balance_open(false);
    advance(800);

    // Mid-animation sanity frames
    ui.set_add_open(true);
    ui.invoke_open_add(0, 1);
    draft.set_digits("650".into());
    advance(180);
    if want("02a") { shot(&window, &dir, "02a-add-opening"); }
    advance(1200);
    if want("02") { shot(&window, &dir, "02-add-expense"); }

    ui.set_details_open(true);
    draft.set_place("Java House, Rupa Mall".into());
    draft.set_note("Lunch with the team".into());
    advance(1200);
    if want("03") { shot(&window, &dir, "03-details"); }
    ui.set_details_open(false);
    advance(800);

    app.invoke_save_entry(0, 650, 1, "M-Pesa".into(), 0, "".into(), "".into(), false);
    ui.set_saved_open(true);
    ui.set_add_open(false);
    for (i, step) in [100u64, 150, 150, 200, 300].iter().enumerate() {
        advance(*step);
        if want("04a") { shot(&window, &dir, &format!("04a-saved-reveal-{i}")); }
    }
    advance(2000);
    if want("04") { shot(&window, &dir, "04-saved"); }
    ui.set_saved_open(false);
    advance(800);

    ui.invoke_open_add(1, -1);
    draft.set_digits("71000".into());
    advance(1400);
    if want("05") { shot(&window, &dir, "05-add-income"); }
    ui.set_add_open(false);
    advance(800);

    ui.set_picker_mode(1);
    advance(1500);
    if want("06") { shot(&window, &dir, "06-choose-category"); }
    ui.set_picker_mode(0);
    advance(800);

    ui.set_tab(1);
    advance(1800);
    if want("07") { shot(&window, &dir, "07-activity"); }

    ui.set_tab(2);
    if only.iter().any(|o| o == "fr") {
        // Frame-by-frame look at the tab transition (not part of the docs set).
        for (i, ms) in [0u64, 60, 120, 200, 320, 500, 800, 1200].iter().enumerate() {
            let prev = if i == 0 { 0 } else { [0u64, 60, 120, 200, 320, 500, 800, 1200][i - 1] };
            advance(ms - prev);
            shot(&window, &dir, &format!("fr-budgets-{ms:04}"));
        }
        // Second visit: should be a plain cross-fade with everything already in place.
        ui.set_tab(0);
        advance(600);
        ui.set_tab(2);
        advance(60);
        shot(&window, &dir, "fr-budgets-revisit-0060");
        advance(200);
        shot(&window, &dir, "fr-budgets-revisit-0260");
    } else {
        advance(450);
    }
    if want("08a") { shot(&window, &dir, "08a-budgets-entering"); }
    advance(2000);
    if want("08") { shot(&window, &dir, "08-budgets"); }

    ui.set_tab(3);
    advance(1800);
    if want("09") { shot(&window, &dir, "09-categories"); }

    ui.set_tab(0);
    ui.set_settings_open(true);
    advance(1500);
    if want("10") { shot(&window, &dir, "10-settings"); }
    ui.set_settings_open(false);
    advance(800);

    // An M-PESA import arriving, then the details of one imported payment.
    pesa::app::apply_sms(pesa::sms::Outcome::Read(pesa::sms::read_inbox(sample_inbox())));
    advance(1500);
    if want("17") { shot(&window, &dir, "17-imported"); }
    if let Some(t) = app.get_today().iter().last() {
        ui.invoke_show_tx(t);
    }
    advance(1200);
    if want("18") { shot(&window, &dir, "18-imported-detail"); }
    ui.set_tx_open(false);
    advance(800);

    // Theme switch: catch the cross-fade, then each accent.
    app.invoke_set_accent(1);
    advance(300);
    if want("11a") { shot(&window, &dir, "11a-theme-crossfade"); }
    ui.set_settings_open(false);
    advance(1500);
    if want("11") { shot(&window, &dir, "11-home-ocean"); }
    app.invoke_set_accent(2);
    app.invoke_set_dark(true);
    advance(1500);
    if want("12") { shot(&window, &dir, "12-home-plum-dark"); }
    ui.set_tab(2);
    advance(2400);
    if want("13") { shot(&window, &dir, "13-budgets-plum-dark"); }
    app.invoke_set_accent(3);
    app.invoke_set_dark(false);
    ui.set_tab(0);
    ui.invoke_open_add(0, 2);
    draft.set_digits("1200".into());
    advance(1800);
    if want("14") { shot(&window, &dir, "14-add-ember"); }
    ui.set_add_open(false);
    app.invoke_set_accent(4);
    ui.set_create_open(true);
    advance(1800);
    if want("15") { shot(&window, &dir, "15-create-graphite"); }

    // Stress: long names and big numbers, to catch text that doesn't fit.
    if only.iter().any(|o| o == "stress") {
        app.invoke_set_accent(0);
        app.invoke_set_dark(false);
        ui.set_create_open(false);
        let id = app.invoke_create_category("Kids school transport".into(), 0, "moto".into(), 1_250_000);
        app.invoke_create_category("Electricity".into(), 0, "bulb".into(), 45_000);
        app.invoke_set_balance(0, 1_234_567);
        app.invoke_set_balance(1, 2_345_678);
        let now = chrono::Local::now().timestamp();
        let big = "TMX1Q2W3E4 Confirmed. Ksh1,234,567.00 paid to MAMA MBOGA WHOLESALE AND RETAIL SUPPLIES KAWANGWARE BRANCH. on 19/12/26 at 3:00 PM.New M-PESA balance is Ksh1,234,567.00. Transaction cost, Ksh105.00.";
        pesa::app::apply_sms(pesa::sms::Outcome::Read(pesa::sms::read_inbox(vec![(big, now - 30)])));
        let _ = id;
        ui.set_tab(0);
        advance(2500);
        shot(&window, &dir, "stress-home");
        ui.set_balance_open(true);
        advance(1200);
        shot(&window, &dir, "stress-balances");
        ui.set_balance_open(false);
        advance(800);
        if let Some(t) = app.get_today().iter().last() {
            ui.invoke_show_tx(t);
        }
        advance(1200);
        shot(&window, &dir, "stress-tx");
        ui.set_tx_open(false);
        for (tab, name) in [(1, "activity"), (2, "budgets"), (3, "categories")] {
            ui.set_tab(tab);
            advance(2500);
            shot(&window, &dir, &format!("stress-{name}"));
        }
        ui.set_tab(0);
        ui.invoke_open_add(0, id);
        draft.set_digits("9999999".into());
        advance(1500);
        shot(&window, &dir, "stress-add");
        ui.set_add_open(false);
        app.invoke_quick_log(0);
        ui.set_saved_open(true);
        advance(2000);
        shot(&window, &dir, "stress-saved");
    }

    let _ = std::fs::remove_dir_all(&data);
}
