//! Compiles the Java part for Android into the library (`src/system/android.rs`, `src/share/android.rs`). Slint does the
//! same, so this needs nothing new: the Android SDK and a JDK.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::{env, fs};

use android_build::{Dexer, JavaBuild};

const SOURCES: [&str; 2] = ["java/SystemEvents.java", "java/Share.java"];

fn main() {
    for source in SOURCES {
        println!("cargo:rerun-if-changed={source}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "android" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let classes = out.join("java");
    let _ = fs::remove_dir_all(&classes);
    fs::create_dir_all(&classes).unwrap();
    let android = android_build::android_jar(None).expect("the Android SDK (ANDROID_HOME)");

    let mut build = JavaBuild::new();
    for source in SOURCES {
        build.file(source);
    }
    let compiled = build
        .class_path(&android)
        .classes_out_dir(&classes)
        .java_source_version(8)
        .java_target_version(8)
        .compile()
        .expect("a JDK");
    assert!(compiled.success(), "the Java part could not be compiled");

    let packed = Dexer::new()
        .android_jar(&android)
        .class_path(&classes)
        .collect_classes(&classes)
        .unwrap()
        .release(true)
        // Below 21 everything goes into one file, `classes.dex`.
        .android_min_api(20)
        .out_dir(out)
        .run()
        .expect("d8 of the Android SDK");
    assert!(packed.success(), "d8 failed");
}
