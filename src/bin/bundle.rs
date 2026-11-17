//! Construit `target/bundle/Nimaigai.app` (exécutable, 5 auxiliaires, framework Chromium, interface).
//!
//! `cargo run --bin bundle` (debug) ou `cargo run --bin bundle -- --release`.

#[cfg(target_os = "macos")]
fn main() -> anyhow::Result<()> {
    use cef::build_util::mac::{BundleInfo, bundle};
    use std::{path::PathBuf, process::Command};

    let release = std::env::args().any(|a| a == "--release");
    let profile = if release { "release" } else { "debug" };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for bin in ["nimaigai", "nimaigai_helper"] {
        let mut cmd = Command::new(env!("CARGO"));
        cmd.current_dir(&root).args(["build", "--bin", bin]);
        if release {
            cmd.arg("--release");
        }
        anyhow::ensure!(cmd.status()?.success(), "compilation de {bin} échouée");
    }
    let out = root.join("target/bundle");
    std::fs::create_dir_all(&out)?;
    let info = BundleInfo::new(
        "Nimaigai",
        "dev.nimaigai.browser",
        "Nimaigai",
        "French",
        semver::Version::new(0, 1, 0),
    );
    let app = bundle(
        &out,
        &root.join("target").join(profile),
        "nimaigai",
        "nimaigai_helper",
        Some(root.join("resources")),
        info,
    )?;
    println!("Application prête : {}", app.display());
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Le bundle n'est pris en charge que sur macOS pour l'instant.");
}
