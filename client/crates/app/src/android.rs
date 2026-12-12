//! Android entry point, called by `NativeActivity`.

// SAFETY: the symbol is defined once, with the signature android-activity declares for it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    let opened = slint::android::init(app).map_err(slint::PlatformError::from);
    if let Err(error) = opened.and_then(|()| crate::run()) {
        panic!("the window could not be opened: {error}");
    }
}
