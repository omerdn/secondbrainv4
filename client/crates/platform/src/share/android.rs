//! Android puts the image into Pictures and opens the share screen (`java/Share.java`).

use jni::objects::JValue;
use jni::{JavaVM, jni_sig, jni_str};

use super::ShareError;
use crate::system::android_class;

/// What `Share.share` answers.
const DONE: i32 = 0;
const UNSUPPORTED: i32 = 1;

#[allow(unsafe_code)]
pub(super) fn share(png: &[u8], name: &str) -> Result<(), ShareError> {
    // Loaded by `crate::system` at the start.
    let class = android_class().ok_or(ShareError::Failed)?;
    // SAFETY: android-activity put the process' VM here before `android_main`.
    let vm = unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) };
    let answer = vm.attach_current_thread(|env| -> jni::errors::Result<i32> {
        let bytes = env.byte_array_from_slice(png)?;
        let name = env.new_string(name)?;
        env.call_static_method(
            class,
            jni_str!("share"),
            jni_sig!("([BLjava/lang/String;)I"),
            &[JValue::Object(&bytes), JValue::Object(&name)],
        )?
        .i()
    });
    match answer {
        Ok(DONE) => Ok(()),
        Ok(UNSUPPORTED) => Err(ShareError::Unsupported),
        Ok(_) => Err(ShareError::Failed),
        Err(error) => {
            tracing::warn!(%error, "the share screen did not open");
            Err(ShareError::Failed)
        }
    }
}
