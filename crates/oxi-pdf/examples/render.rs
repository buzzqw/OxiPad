//! `cargo run --release -p oxi-pdf --example render -- input.pdf output.png`

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(input) = args.next() else {
        eprintln!("uso: render input.pdf output.png");
        std::process::exit(1);
    };
    let output = args.next().unwrap_or_else(|| "page-1.png".to_string());
    let bytes = std::fs::read(&input).expect("PDF leggibile");
    let png = oxi_pdf::render_first_page_png(bytes, 1.5).expect("rendering riuscito");
    std::fs::write(&output, png).expect("PNG scrivibile");
    println!("{output}");
}
