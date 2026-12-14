//! Scrive l'hash breve del commit nel sorgente generato usato da
//! «Aiuto › Informazioni su OxiPad» (`git_hash.txt` in `OUT_DIR`).
//! Priorità: variabile `OXIPAD_GIT_HASH` (CI), poi
//! `git rev-parse --short=12 HEAD` nel checkout, infine
//! `sconosciuto` (build da sorgente senza `.git`).

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=OXIPAD_GIT_HASH");
    let manifest =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let version_file = manifest.join("../../VERSION");
    println!("cargo:rerun-if-changed={}", version_file.display());
    let version = std::fs::read_to_string(&version_file)
        .map(|text| text.trim().to_string())
        .ok()
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    println!("cargo:rustc-env=OXIPAD_VERSION={version}");

    let hash = std::env::var("OXIPAD_GIT_HASH")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            let output = Command::new("git")
                .args(["rev-parse", "--short=12", "HEAD"])
                .current_dir(&manifest)
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            (!text.is_empty()).then_some(text)
        })
        .unwrap_or_else(|| "sconosciuto".to_string());
    let out_dir = std::env::var_os("OUT_DIR").expect("OUT_DIR set by cargo");
    std::fs::write(PathBuf::from(out_dir).join("git_hash.txt"), hash.trim())
        .expect("write git_hash.txt");
}
