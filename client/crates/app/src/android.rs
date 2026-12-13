//! Android entry point, called by `NativeActivity`.

use client_platform::folders::Folders;
use slint::fontique_012::{fontique::GenericFamily, shared_collection};

// SAFETY: the symbol is defined once, with the signature android-activity declares for it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    let folders = app.internal_data_path().map(Folders::inside);
    let opened =
        slint::android::init(app).map_err(|error| slint::PlatformError::Other(error.to_string()));
    if let Err(error) = opened.and_then(|()| {
        add_flags();
        crate::run(folders)
    }) {
        panic!("the window could not be opened: {error}");
    }
}

/// Android has the flags among the emoji in a font of their own since version 12. Slint only looks
/// into the other one and draws a box for a flag.
fn add_flags() {
    let mut fonts = shared_collection();
    let flags = fonts.family_id("Noto Color Emoji Flags");
    fonts.append_generic_families(GenericFamily::Emoji, flags.into_iter());
}
