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
    let reader: app::SmsReader = std::sync::Arc::new(move |ask| {
        // A failure reading SMS must never take the app down with it.
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| android_sms::read(&for_sms, ask)))
            .unwrap_or_else(|_| sms::Outcome::Failed("SMS reader panicked".into()))
    });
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

/// Slint's Android renderer links a prebuilt Skia that was compiled against a
/// newer libc++ than any NDK ships today. It needs one out-of-line helper,
/// `std::__ndk1::__hash_memory(const void*, size_t)`, which the NDK's
/// `libc++_static` lacks, so the library failed to load ("cannot locate
/// symbol") and the app closed at launch. Skia only needs the hash to be
/// consistent with itself, so a solid 64-bit hash (FNV-1a, finished with
/// a murmur3 mix) does the job.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "C" fn _ZNSt6__ndk113__hash_memoryEPKvm(ptr: *const u8, len: usize) -> usize {
    if ptr.is_null() || len == 0 {
        return 0xcbf2_9ce4_8422_2325u64 as usize;
    }
    // SAFETY: libc++ passes a readable buffer of `len` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^= h >> 33;
    h as usize
}
