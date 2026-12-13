//! Compilazioni vere con i programmi installati (TeX Live): ogni test si
//! salta da solo se il programma manca, così la suite resta verde senza
//! TeX Live; dove c'è, verifica la catena completa comando → PDF →
//! SyncTeX → indice → diagnostiche.
use std::path::{Path, PathBuf};
use std::time::Duration;

use oxi_build::diagnostics::parse_latex_log;
use oxi_build::process::{ProcessOutput, run};
use oxi_build::{auxiliary_command, latex_build_command};

fn installed(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

fn workdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oxipad-live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const GOOD: &str = "\\documentclass{article}\n\
\\usepackage{makeidx}\n\
\\makeindex\n\
\\begin{document}\n\
\\section{Prima}\n\
Testo con accenti: perche, citta, gia.\\index{citta}\n\
\n\
\\newpage\n\
\\section{Seconda}\n\
Riga della seconda pagina.\n\
\\printindex\n\
\\end{document}\n";

fn build(profile: &str, dir: &Path, text: &str) -> ProcessOutput {
    std::fs::write(dir.join("doc.tex"), text).unwrap();
    let command = latex_build_command(profile, "doc.tex", false, false);
    run(
        &command.program,
        &command.args,
        Some(dir),
        Duration::from_secs(180),
    )
    .unwrap()
}

#[test]
fn every_installed_latex_profile_builds_a_pdf_with_synctex() {
    for profile in ["pdflatex", "xelatex", "lualatex", "latexmk"] {
        let program = latex_build_command(profile, "doc.tex", false, false).program;
        if !installed(&program) {
            eprintln!("{profile}: {program} non installato, salto");
            continue;
        }
        let dir = workdir(profile);
        let output = build(profile, &dir, GOOD);
        assert!(output.success(), "{profile}: {}", output.combined());
        assert!(dir.join("doc.pdf").is_file(), "{profile}: manca il PDF");
        let synctex = dir.join("doc.synctex.gz");
        assert!(synctex.is_file(), "{profile}: manca il synctex");
        // SyncTeX nativo sul file appena prodotto: riga 10 a pagina 2,
        // riga 6 a pagina 1, e ritorno dal PDF alla stessa riga.
        let index = oxi_synctex::SyncIndex::load(&synctex).unwrap();
        let source = dir.join("doc.tex");
        let second = index.forward(&source, 10).expect("forward riga 10");
        assert_eq!(second.page, 2, "{profile}");
        let first = index.forward(&source, 6).expect("forward riga 6");
        assert_eq!(first.page, 1, "{profile}");
        let (file, line) = index
            .backward(first.page, first.x + 5.0, first.y - 2.0)
            .unwrap();
        assert_eq!(file.file_name(), source.file_name(), "{profile}");
        assert_eq!(line, 6, "{profile}");
        // makeindex sul .idx prodotto dalla compilazione.
        if installed("makeindex") && profile != "latexmk" {
            let aux = auxiliary_command("makeindex", &dir.join("doc")).unwrap();
            let output = run(&aux.program, &aux.args, Some(&dir), Duration::from_secs(60)).unwrap();
            assert!(output.success(), "makeindex: {}", output.combined());
            assert!(dir.join("doc.ind").is_file());
        }
        eprintln!("{profile}: PDF, SyncTeX e indice verificati");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_real_latex_error_points_to_its_line() {
    if !installed("pdflatex") {
        eprintln!("pdflatex non installato, salto");
        return;
    }
    let dir = workdir("errore");
    let text = "\\documentclass{article}\n\\begin{document}\nPrima riga.\n\\comandoinesistente\n\\end{document}\n";
    let output = build("pdflatex", &dir, text);
    assert!(!output.success());
    let diagnostics = parse_latex_log(&output.combined(), Some(&dir.join("doc.tex")));
    let error = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.severity.eq_ignore_ascii_case("error"))
        .unwrap_or_else(|| panic!("nessun errore in {diagnostics:?}"));
    assert_eq!(error.line, Some(4), "{error:?}");
    assert!(
        error.message.contains("Undefined control sequence"),
        "{error:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
