//! Quick add — a calm, fast budgeting app. Rust + Slint, built for Android.

slint::include_modules!();

pub mod app;
pub mod model;
pub mod sms;
#[cfg(target_os = "android")]
mod android_sms;

/// Desktop entry point (also used for development on Linux/macOS/Windows).
pub fn run_desktop() -> Result<(), slint::PlatformError> {
    let ui = app::build(None, None)?;
    ui.run()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android_app: slint::android::AndroidApp) {
    use slint::android::android_activity::{MainEvent, PollEvent};
    let data_dir = android_app.internal_data_path();
    let for_sms = android_app.clone();
    let reader: app::SmsReader = std::sync::Arc::new(move |ask| android_sms::read(&for_sms, ask));
    slint::android::init_with_event_listener(android_app, |event| {
        // Back from the permission dialog, or from the M-PESA app: re-read balances.
        if let PollEvent::Main(MainEvent::Resume { .. }) = event {
            let _ = slint::invoke_from_event_loop(|| app::sync_sms(false));
        }
    })
    .expect("Slint Android backend failed to start");
    let ui = app::build(data_dir, Some(reader)).expect("Could not build the window");
    ui.run().expect("Event loop ended with an error");
}
