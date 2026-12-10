//! Benchmark riproducibile del motore sintassi su 8 KB per lingua.
//!
//! `cargo run --release -p oxi-syntax --example bench_8k [alias...]`
//!
//! Corpus: il campione del differenziale Python ripetuto fino a 8 KB
//! (tagliato all'ultimo a capo); `rust/src` ripete `lib.rs`, un sorgente
//! reale che non cambia con il motore.
//! Stampa il migliore di 5 esecuzioni e un'impronta FNV dei token, così un
//! cambio del motore che altera i token si vede a colpo d'occhio.

use std::time::{Duration, Instant};

use oxi_syntax::engine::{Lexer, TABLES_JSON};

mod samples;

const SIZE: usize = 8 * 1024;

fn corpus(base: &str) -> String {
    let mut text = String::new();
    while text.len() < SIZE {
        text.push_str(base);
    }
    text.truncate(SIZE);
    let cut = text.rfind('\n').map_or(text.len(), |index| index + 1);
    text.truncate(cut);
    text
}

fn fingerprint(tokens: &[oxi_syntax::engine::Token]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for token in tokens {
        feed(&token.start.to_le_bytes());
        feed(&token.end.to_le_bytes());
        feed(token.token_type.as_bytes());
    }
    hash
}

fn main() {
    let filter: Vec<String> = std::env::args().skip(1).collect();
    let real = [("rust/src", include_str!("../../src/lib.rs"))];
    for (label, sample) in samples::SAMPLES.iter().chain(real.iter()) {
        let alias = label.split('/').next().unwrap_or(label);
        if !filter.is_empty() && !filter.iter().any(|wanted| wanted == alias) {
            continue;
        }
        let lexer = Lexer::from_tables(TABLES_JSON, alias).expect("lexer");
        let text = corpus(sample);
        let mut best = Duration::MAX;
        let mut tokens = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            tokens = lexer.tokenize(&text);
            best = best.min(started.elapsed());
        }
        println!(
            "{label:8} {:>6} B {:>9.3} ms {:>6} token fnv={:016x}",
            text.len(),
            best.as_secs_f64() * 1e3,
            tokens.len(),
            fingerprint(&tokens)
        );
    }
}
