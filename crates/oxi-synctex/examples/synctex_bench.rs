//! Tempi di lettura e ricerca SyncTeX su un file reale:
//! `cargo run --profile fast -p oxi-synctex --example synctex_bench -- file.synctex.gz file.tex`.

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use oxi_synctex::SyncIndex;

fn main() {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let path = args
        .next()
        .expect("uso: synctex_bench file.synctex.gz file.tex");
    let tex = args
        .next()
        .expect("uso: synctex_bench file.synctex.gz file.tex");
    let mut times = Vec::new();
    let mut index = None;
    for _ in 0..7 {
        let start = Instant::now();
        index = SyncIndex::load(&path).ok();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let index = index.expect("file synctex valido");
    println!(
        "lettura: mediana {:.1} ms, min {:.1} ms; {} pagine, {} punti",
        times[3],
        times[0],
        index.page_count(),
        index.stored_points()
    );
    // Impronta dei risultati: deve restare uguale quando si ottimizza.
    let mut digest = 0u64;
    let mut mix = |value: u64| digest = digest.rotate_left(5) ^ value.wrapping_mul(0x9E37_79B9);
    let start = Instant::now();
    let mut count = 0u32;
    for line in (1..50_000).step_by(37) {
        if let Some(spot) = black_box(index.forward(&tex, line)) {
            mix(spot.page as u64);
            mix(u64::from(spot.x.to_bits()));
            mix(u64::from(spot.y.to_bits()));
        }
        count += 1;
    }
    println!(
        "sorgente → PDF: {:.2} µs l'uno",
        start.elapsed().as_secs_f64() * 1e6 / f64::from(count)
    );
    let start = Instant::now();
    let mut count = 0u32;
    for page in 1..=index.page_count() {
        for y in (40..800).step_by(97) {
            for x in [90.0, 210.0, 400.0] {
                if let Some((file, line)) = black_box(index.backward(page, x, y as f32)) {
                    mix(line as u64);
                    mix(file.as_os_str().len() as u64);
                }
                count += 1;
            }
        }
    }
    println!(
        "PDF → sorgente: {:.2} µs l'uno",
        start.elapsed().as_secs_f64() * 1e6 / f64::from(count)
    );
    println!("impronta: {digest:016x}");
}
