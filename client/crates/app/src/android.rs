//! Android entry point, called by `NativeActivity`.

// SAFETY: the symbol is defined once, with the signature android-activity declares for it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    if let Err(error) = slint::android::init(app).and_then(|()| crate::run()) {
        panic!("the window could not be opened: {error}");
    }
}
