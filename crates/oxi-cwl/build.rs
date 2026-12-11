//! Embeds the bundled CWL corpus (`fixtures/cwl/*.cwl`, the same 73
//! files shipped by NotePadPQ 2.3.0 in `editor/cwl/`) as a static
//! table so the desktop binary carries its own completion data.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest.join("../../fixtures/cwl");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "cwl") {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut out = String::from("pub static BUNDLED_CWL: &[(&str, &str)] = &[\n");
    for path in files {
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        out.push_str(&format!("    ({name:?}, {text:?}),\n"));
    }
    out.push_str("];\n");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out_dir.join("bundled_cwl.rs"), out).unwrap();
}
