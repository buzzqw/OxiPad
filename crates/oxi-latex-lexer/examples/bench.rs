//! Quick throughput check of the pure Rust scanner.
//!
//! cargo run --release --example bench -- <file>

use std::time::Instant;

use oxi_latex_lexer::{Mode, style};

const CHUNK: usize = 256 * 1024;

fn main() {
    let path = std::env::args().nth(1).expect("usage: bench <file>");
    let text = std::fs::read(&path).expect("read file");
    let mut data = text.clone();
    while data.len() < 3 * 1024 * 1024 {
        data.extend_from_slice(&text);
    }
    data.truncate(3 * 1024 * 1024);

    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let mut bytes = 0usize;
        for pos in (0..data.len()).step_by(CHUNK) {
            let out = style(
                &data,
                pos,
                (pos + CHUNK).min(data.len()),
                Mode::Default,
                &[],
            );
            bytes += out.styles.len();
        }
        std::hint::black_box(bytes);
        best = best.min(start.elapsed().as_secs_f64());
    }
    println!(
        "{:.1} MB in {:.1} ms ({:.1} MB/s, best of 5)",
        data.len() as f64 / 1048576.0,
        best * 1000.0,
        (data.len() as f64 / 1048576.0) / best
    );
}
