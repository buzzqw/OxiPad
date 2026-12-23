//! Tempi e memoria dell'anteprima su un PDF reale:
//! `cargo run --profile fast -p oxi-pdf --example preview_bench -- file.pdf`.

use std::time::Instant;

fn rss_mb() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|text| text.split(' ').nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4096 / 1024 / 1024)
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("uso: preview_bench file.pdf");
    let start = Instant::now();
    let elapsed = |from: Instant| from.elapsed().as_secs_f64() * 1000.0;
    let bytes = std::fs::read(&path).expect("PDF leggibile");
    println!("lettura: {:.1} ms, RSS {} MB", elapsed(start), rss_mb());
    let start = Instant::now();
    let doc = oxi_pdf::PdfDocument::open(bytes).expect("PDF valido");
    let pages = doc.page_count();
    println!("apertura: {:.1} ms, {pages} pagine", elapsed(start));
    let margins = (0.0, 0.0, 0.0, 0.0);
    for (name, first) in [("prima finestra", 0), ("finestra a metà", pages / 2)] {
        let indices: Vec<usize> = (first..(first + 5).min(pages)).collect();
        let start = Instant::now();
        let window = doc
            .render_window(&indices, 1.5, margins, false)
            .expect("rendering riuscito");
        println!("{name}: {:.1} ms ({} pagine)", elapsed(start), window.len());
    }
    let start = Instant::now();
    let _ = doc.page_links(0);
    println!(
        "link pronti: +{:.1} ms, RSS {} MB",
        elapsed(start),
        rss_mb()
    );
    let start = Instant::now();
    let (mut count, mut digest) = (0usize, 0u64);
    for page in 0..pages {
        for link in doc.page_links(page).unwrap_or_default() {
            count += 1;
            for byte in format!("{link:?}").bytes() {
                digest = digest.rotate_left(5) ^ u64::from(byte).wrapping_mul(0x9E37_79B9);
            }
        }
    }
    println!(
        "link di tutte le pagine: {:.1} ms, {count}, impronta {digest:016x}",
        elapsed(start)
    );
    println!("indice: {} voci, RSS {} MB", doc.outline().len(), rss_mb());
}
