//! `java/SystemEvents.java` and `java/Share.java`, loaded from memory.

use std::sync::OnceLock;

use jni::errors::Error;
use jni::objects::{JClass, JClassLoader, JObject, JValue};
use jni::refs::{Global, LoaderContext};
use jni::sys::jboolean;
use jni::{EnvUnowned, JavaVM, NativeMethod, jni_sig, jni_str};

/// Made by build.rs.
static CLASSES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/classes.dex"));

/// `dev.routune.client.Share`, for `crate::share`.
static SHARE: OnceLock<Global<JClass<'static>>> = OnceLock::new();

pub(crate) fn share_class() -> Option<&'static Global<JClass<'static>>> {
    SHARE.get()
}

#[allow(unsafe_code)]
pub(super) fn start() -> Result<(), Error> {
    let context = ndk_context::android_context();
    // SAFETY: android-activity put the process' VM here before `android_main`.
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) };
    vm.attach_current_thread(|env| {
        let application = context.context().cast();
        // SAFETY: a global reference to the `Application`, valid as long as the process.
        let application = unsafe { env.as_cast_raw::<JObject<'_>>(&application)? };

        // SAFETY: the data is static, and the class loader only reads it.
        let classes =
            unsafe { env.new_direct_byte_buffer(CLASSES.as_ptr().cast_mut(), CLASSES.len())? };
        let parent = JClassLoader::null();
        let loader = env.new_object(
            jni_str!("dalvik/system/InMemoryDexClassLoader"),
            jni_sig!("(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V"),
            &[JValue::Object(&classes), JValue::Object(&parent)],
        )?;
        let loader = env.cast_local::<JClassLoader<'_>>(loader)?;
        let class = LoaderContext::Loader(&loader).load_class(
            env,
            jni_str!("dev.routune.client.SystemEvents"),
            true,
        )?;
        let share = LoaderContext::Loader(&loader).load_class(
            env,
            jni_str!("dev.routune.client.Share"),
            true,
        )?;
        let _ = SHARE.set(env.new_global_ref(&share)?);
        // SAFETY: static methods with exactly these parameters.
        unsafe {
            env.register_native_methods(
                &class,
                &[
                    NativeMethod::from_raw_parts(
                        jni_str!("network"),
                        jni_str!("(Z)V"),
                        network as *mut _,
                    ),
                    NativeMethod::from_raw_parts(
                        jni_str!("resumed"),
                        jni_str!("()V"),
                        resumed as *mut _,
                    ),
                ],
            )?;
        }
        env.call_static_method(
            &class,
            jni_str!("start"),
            jni_sig!("(Landroid/app/Application;)V"),
            &[JValue::Object(&application)],
        )?;
        Ok(())
    })
}

extern "system" fn network(_env: EnvUnowned<'_>, _class: JClass<'_>, available: jboolean) {
    super::network(available);
}

extern "system" fn resumed(_env: EnvUnowned<'_>, _class: JClass<'_>) {
    super::resumed();
}
