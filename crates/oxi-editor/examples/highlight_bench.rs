//! Misura l'evidenziazione delle sole righe visibili.
//!
//! ```bash
//! cargo run --release -p oxi-editor --example highlight_bench -- OBSSv2.tex
//! ```
//!
//! Riporta il costo di un frame (stili + segmenti pronti da disegnare) su una
//! finestra di 50 righe, a freddo e a caldo, in tre punti del documento.

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use oxi_editor::Editor;

const ROWS: u64 = 50;
const COLUMNS: usize = 160;
const WARM_RUNS: usize = 500;

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("OBSSv2.tex"));
    let mut editor = Editor::open(&path).unwrap_or_else(|error| {
        eprintln!("{}: {error}", path.display());
        std::process::exit(1);
    });
    let last = editor.line_count().saturating_sub(1);
    println!(
        "{}: {} righe, {} byte, {:?}",
        path.display(),
        editor.line_count(),
        editor.buffer().len_bytes(),
        editor.highlight_mode()
    );

    for first in [0, last.saturating_sub(ROWS) / 2, last.saturating_sub(ROWS)] {
        let top = first.min(last);
        let bottom = (top + ROWS - 1).min(last);

        let cold = Instant::now();
        frame(&mut editor, top, bottom);
        let cold = cold.elapsed();

        let mut samples = Vec::with_capacity(WARM_RUNS);
        for _ in 0..WARM_RUNS {
            let start = Instant::now();
            frame(&mut editor, top, bottom);
            samples.push(start.elapsed().as_secs_f64() * 1e3);
        }
        samples.sort_by(f64::total_cmp);
        let p50 = samples[samples.len() / 2];
        let p99 = samples[(samples.len() * 99 / 100).min(samples.len() - 1)];
        println!(
            "righe {top:>7}..={bottom:<7} cold {:>7.2} ms  p50 {:>6.3} ms  p99 {:>6.3} ms",
            cold.as_secs_f64() * 1e3,
            p50,
            p99
        );
    }
}

fn frame(editor: &mut Editor, top: u64, bottom: u64) {
    let styles = editor.highlight_lines(top, bottom);
    for line in top..=bottom {
        let spans = &styles[(line - top) as usize];
        black_box(editor.styled_runs(line, 0, COLUMNS, spans));
    }
}
