//! Android entry point, called by `NativeActivity`.

use client_platform::folders::Folders;

// SAFETY: the symbol is defined once, with the signature android-activity declares for it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    let folders = app.internal_data_path().map(Folders::inside);
    let opened =
        slint::android::init(app).map_err(|error| slint::PlatformError::Other(error.to_string()));
    if let Err(error) = opened.and_then(|()| crate::run(folders)) {
        panic!("the window could not be opened: {error}");
    }
}
