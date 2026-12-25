//! `cargo xtask dist` builds the files that every language package contains, into `dist/`:
//!
//! - `kaycue.wasm`, the compiled core.
//! - `LICENSE` and `NOTICE`, copied from the repository.
//! - `THIRD_PARTY_LICENSES.txt`, the licenses of the Rust libraries inside `kaycue.wasm`, which
//!   require that their text is included.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use serde_json::Value;

const TARGET: &str = "wasm32-unknown-unknown";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    if arguments != ["dist"] {
        eprintln!("Usage: cargo xtask dist");
        return ExitCode::FAILURE;
    }
    match dist() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn dist() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let build = ["build", "--locked", "--release", "-p", "kaycue-wasm", "--target", TARGET, "--target-dir", "target"];
    if !cargo(&root, &build).status()?.success() {
        return Err(format!("\nIf the error says that the target is missing, run: rustup target add {TARGET}").into());
    }
    let dist = root.join("dist");
    fs::create_dir_all(&dist)?;
    fs::copy(root.join("target").join(TARGET).join("release/kaycue_wasm.wasm"), dist.join("kaycue.wasm"))?;
    for name in ["LICENSE", "NOTICE"] {
        fs::copy(root.join(name), dist.join(name))?;
    }
    fs::write(dist.join("THIRD_PARTY_LICENSES.txt"), third_party_licenses(&root)?)?;
    println!("Wrote kaycue.wasm and the license files to dist/");
    Ok(())
}

fn cargo(root: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root).args(arguments);
    command
}

fn output(root: &Path, arguments: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = cargo(root, arguments).output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn third_party_licenses(root: &Path) -> Result<String, Box<dyn Error>> {
    // Macros run only during the build, so their code is not in the result.
    let edges = "normal,no-proc-macro";
    let tree = output(
        root,
        &[
            "tree",
            "--locked",
            "-p",
            "kaycue-wasm",
            "--target",
            TARGET,
            "-e",
            edges,
            "--prefix",
            "none",
            "--format",
            "{p}",
        ],
    )?;
    let included: BTreeSet<String> =
        tree.lines().map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect();
    let metadata: Value = serde_json::from_str(&output(root, &["metadata", "--locked", "--format-version", "1"])?)?;

    let mut sections = Vec::new();
    for package in metadata["packages"].as_array().ok_or("cargo metadata has no packages")? {
        let field = |name: &str| package[name].as_str().unwrap_or_default();
        let (name, version, license) = (field("name"), field("version"), field("license"));
        // Packages without a source are part of KayCue itself.
        if package["source"].is_null() || !included.contains(&format!("{name} v{version}")) {
            continue;
        }
        if license.contains(" AND ") || !license.split([' ', '/', '(', ')']).any(|word| word == "MIT") {
            return Err(format!("Check the license of {name} ({license}), and update xtask to include it.").into());
        }
        let path = Path::new(field("manifest_path")).with_file_name("LICENSE-MIT");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?.replace("\r\n", "\n");
        sections.push(format!("{name} {version}\n{}\n\n{}", field("repository"), text.trim()));
    }
    sections.sort();
    sections.insert(
        0,
        "KayCue contains compiled code from these projects. Each one is used under the MIT License.".to_owned(),
    );
    sections.push(format!(
        "The Rust standard library\nhttps://github.com/rust-lang/rust\n\n\
         Copyright (c) The Rust Project contributors\n\n{}",
        include_str!("mit.txt").trim()
    ));
    Ok(sections.join(&format!("\n\n{}\n\n", "-".repeat(78))) + "\n")
}
