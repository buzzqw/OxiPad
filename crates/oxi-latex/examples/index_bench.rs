//! Tempi delle fasi dell'indice LaTeX su un documento reale:
//! `cargo run --profile fast -p oxi-latex --example index_bench -- file.tex`.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use oxi_latex::index::{IndexedSource, LatexIndex};

fn best(name: &str, mut run: impl FnMut()) {
    let mut times: Vec<f64> = (0..9)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{name:<22} mediana {:8.2} ms  min {:8.2} ms",
        times[4], times[0]
    );
}

fn main() {
    let path = PathBuf::from(std::env::args().nth(1).expect("uso: index_bench file.tex"));
    let text = std::fs::read_to_string(&path).expect("file leggibile");
    println!("{} byte", text.len());
    let code = oxi_latex::mask_latex_comments(&text);
    best("mask_latex_comments", || {
        black_box(oxi_latex::mask_latex_comments(&text));
    });
    best("scan_annotations", || {
        black_box(oxi_latex::annotations::scan_annotations(&code, true, true));
    });
    best("scan_document", || {
        black_box(oxi_latex::tokenizer::scan_document(&code));
    });
    best("scan_bib_entries", || {
        black_box(oxi_latex::tokenizer::scan_bib_entries(&code));
    });
    best("scan_bibitems", || {
        black_box(oxi_latex::tokenizer::scan_bibitems(&code));
    });
    best("parse_bibtex_entries", || {
        black_box(oxi_bibtex::parse_bibtex_entries(&code));
    });
    best("command_tokens", || {
        black_box(oxi_latex::index::command_tokens(&code).count());
    });
    best("IndexedSource::new", || {
        black_box(IndexedSource::new(Some(path.clone()), text.clone()));
    });
    best("indice completo", || {
        let source = IndexedSource::new(Some(path.clone()), text.clone());
        black_box(LatexIndex::build(vec![source], Some(path.clone())));
    });
    // Impronta del risultato: deve restare uguale quando si ottimizza.
    let source = IndexedSource::new(Some(path.clone()), text.clone());
    let mut index = LatexIndex::build(vec![source], Some(path.clone()));
    let bigrams: BTreeMap<_, BTreeMap<_, _>> = std::mem::take(&mut index.command_bigrams)
        .into_iter()
        .map(|(key, next)| (key, next.into_iter().collect()))
        .collect();
    let details: BTreeMap<_, _> = std::mem::take(&mut index.bibtex_details)
        .into_iter()
        .collect();
    let mut hasher = DefaultHasher::new();
    format!("{index:?}{bigrams:?}{details:?}").hash(&mut hasher);
    println!(
        "impronta: {:016x} ({} etichette, {} riferimenti, {} sezioni)",
        hasher.finish(),
        index.definitions.len(),
        index.references.len(),
        index.sections.len()
    );
}
