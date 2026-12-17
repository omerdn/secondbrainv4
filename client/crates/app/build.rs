//! Writes the list of the libraries the app is made with and their licenses, for About (T8.4.5).
// Cargo reads what is printed; a build script stops with a message.
#![allow(clippy::expect_used, clippy::print_stdout)]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn main() {
    let workspace =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("../..");
    println!(
        "cargo::rerun-if-changed={}",
        workspace.join("Cargo.lock").display()
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it")).join("licenses.txt");
    let list = licenses(&workspace).unwrap_or_else(|reason| {
        println!("cargo::warning=the license list is missing: {reason}");
        String::new()
    });
    fs::write(out, list).expect("OUT_DIR can be written");
}

/// One line per library: `name: license`, sorted, each name once.
fn licenses(workspace: &PathBuf) -> Result<String, String> {
    let cargo = env::var_os("CARGO").ok_or("no CARGO")?;
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline"])
        .current_dir(workspace)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let members: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("no members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut lines: Vec<String> = metadata["packages"]
        .as_array()
        .ok_or("no packages")?
        .iter()
        .filter(|package| !members.contains(&package["id"].as_str().unwrap_or_default()))
        .map(|package| {
            let name = package["name"].as_str().unwrap_or_default();
            let license = package["license"].as_str().unwrap_or("see its source");
            format!("{name}: {license}")
        })
        .collect();
    lines.sort();
    lines.dedup();
    Ok(lines.join("\n"))
}
