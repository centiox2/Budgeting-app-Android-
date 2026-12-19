//! Quick add — a calm, fast budgeting app. Rust + Slint, built for Android.

slint::include_modules!();

pub mod app;
pub mod model;

/// Desktop entry point (also used for development on Linux/macOS/Windows).
pub fn run_desktop() -> Result<(), slint::PlatformError> {
    let ui = app::build(None)?;
    ui.run()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android_app: slint::android::AndroidApp) {
    let data_dir = android_app.internal_data_path();
    slint::android::init(android_app).expect("Slint Android backend failed to start");
    let ui = app::build(data_dir).expect("Could not build the window");
    ui.run().expect("Event loop ended with an error");
}
