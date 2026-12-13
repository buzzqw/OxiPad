//! Scrive DOCX/ODT/LaTeX di prova per la verifica esterna (LibreOffice).
//!
//! Uso: cargo run -p oxi-build --example export_samples -- /tmp/cartella

use std::path::PathBuf;

fn main() -> Result<(), String> {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("oxipad-export-samples"));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let markdown = "# Titolo di prova\n\nTesto **grassetto**, *corsivo* e `codice`.\n\n\
                    ## Elenco\n\n- primo\n- secondo\n  - annidato\n\n\
                    1. uno\n2. due\n\n\
                    | Colonna A | Colonna B |\n|---|---|\n| valore 1 | valore 2 |\n\n\
                    > Citazione di prova.\n\n```rust\nfn main() { println!(\"ciao\"); }\n```\n";
    oxi_build::markdown_doc::write_docx(markdown, &dir.join("prova.docx"))?;
    oxi_build::markdown_doc::write_odt(markdown, &dir.join("prova.odt"))?;
    oxi_build::markdown_doc::write_latex(markdown, &dir.join("prova.tex"))?;
    println!("scritti in {}", dir.display());
    Ok(())
}
