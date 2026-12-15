//! Integration test with a real TeX Live installation. It is skipped silently
//! when `pdflatex` or `synctex` is not available, so kernel CI stays green on
//! machines without TeX.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use oxi_synctex::SyncTex;

fn tool_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn real_synctex_round_trip_when_texlive_is_installed() {
    if !tool_available("pdflatex") || !tool_available("synctex") {
        return;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("oxi-synctex-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let tex = dir.join("main.tex");
    fs::write(
        &tex,
        "\\documentclass{article}\n\\begin{document}\nHello SyncTeX.\n\\end{document}\n",
    )
    .unwrap();

    let status = Command::new("pdflatex")
        .args([
            "-interaction=nonstopmode",
            "-halt-on-error",
            "-synctex=1",
            "main.tex",
        ])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());

    let pdf = dir.join("main.pdf");
    let sync = SyncTex::new(&tex, &pdf);
    assert!(sync.has_synctex_file());

    let forward = sync.tex_to_pdf(3, 1).expect("forward SyncTeX result");
    assert!(forward.page >= 1);
    let backward = sync
        .pdf_to_tex(forward.page, forward.x, forward.y)
        .expect("backward SyncTeX result");
    assert_eq!(backward.file, tex);
    assert!(backward.line >= 1);

    fs::remove_dir_all(dir).unwrap();
}

/// Same round trip through Tectonic: its `.synctex.gz` tags the input
/// with the absolute path, so forward SyncTeX works when OxiPad passes
/// the absolute `.tex` path (as `SyncTex` does here).
#[test]
fn real_synctex_round_trip_with_tectonic_when_installed() {
    if !tool_available("tectonic") || !tool_available("synctex") {
        return;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("oxi-tectonic-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let tex = dir.join("main.tex");
    fs::write(
        &tex,
        "\\documentclass{article}\n\\begin{document}\nHello SyncTeX tectonic.\n\nSecondo paragrafo.\n\\end{document}\n",
    )
    .unwrap();

    let status = Command::new("tectonic")
        .args(["--synctex", "--keep-logs", "main.tex"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success(), "tectonic failed");

    let pdf = dir.join("main.pdf");
    let sync = SyncTex::new(&tex, &pdf);
    assert!(sync.has_synctex_file(), "tectonic wrote no .synctex.gz");

    let forward = sync.tex_to_pdf(3, 1).expect("forward SyncTeX result");
    assert!(forward.page >= 1);
    let backward = sync
        .pdf_to_tex(forward.page, forward.x, forward.y)
        .expect("backward SyncTeX result");
    assert_eq!(backward.file, tex);
    assert!(backward.line >= 1);

    fs::remove_dir_all(dir).unwrap();
}

fn _assert_path_is_pathbuf(_: PathBuf) {}
