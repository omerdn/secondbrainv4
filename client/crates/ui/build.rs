//! Compiles the `.slint` files, with `Theme` made from the design's values.
// Cargo reads what is printed.
#![allow(clippy::expect_used, clippy::print_stdout, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::{env, fs};

#[path = "build_theme.rs"]
mod theme;

const TOKENS: &str = "../../../design/tokens/tokens.css";
/// The windows of `tests/<name>.rs`.
const SAMPLES: [&str; 5] = ["charts", "components", "layers", "pickers", "steps"];

fn main() -> Result<(), slint_build::CompileError> {
    println!("cargo::rerun-if-changed={TOKENS}");
    println!("cargo::rerun-if-changed=build_theme.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it"));
    let tokens = fs::read_to_string(TOKENS).expect("design/tokens/tokens.css");
    fs::write(out.join("theme.slint"), theme::theme(&tokens)).expect("OUT_DIR can be written");

    let debug = env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = || {
        slint_build::CompilerConfiguration::new()
            .with_style("fluent".into())
            // `theme.slint` is in the first one and finds `appearance.slint` in the second.
            .with_include_paths(vec![out.clone(), manifest_dir.join("slint")])
            // Lets tests find elements by their label; left out of release builds.
            .with_debug_info(debug)
            .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles)
    };
    if debug {
        println!("cargo::rerun-if-changed=slint");
        for name in SAMPLES {
            let source = format!("tests/{name}.slint");
            println!("cargo::rerun-if-changed={source}");
            let code = out.join(format!("{name}.rs"));
            slint_build::compile_with_output_path(manifest_dir.join(source), code, config())?;
        }
    }
    // The gallery is only in debug builds (T8.3.8).
    let root = if debug {
        "slint/dev.slint"
    } else {
        "slint/app.slint"
    };
    slint_build::compile_with_config(root, config())
}
