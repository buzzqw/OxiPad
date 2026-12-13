//! Scrive un PDF Markdown impaginato per la verifica con `pdftotext`.
//!
//! Uso: cargo run -p oxi-pdf --example rich_sample -- /tmp/prova.pdf

use oxi_pdf::{RichBlock, RichRun, rich_pdf_with_base};
use std::path::PathBuf;

fn run(text: &str, bold: bool) -> RichRun {
    RichRun {
        text: text.to_string(),
        bold,
        ..RichRun::default()
    }
}

fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("oxipad-rich.pdf"));
    let picture = image::RgbaImage::from_pixel(8, 8, image::Rgba([230, 30, 30, 255]));
    picture
        .save(path.with_file_name("fig.png"))
        .map_err(|error| error.to_string())?;
    let blocks = vec![
        RichBlock::Heading {
            level: 1,
            runs: vec![run("Titolo di prova", true)],
        },
        RichBlock::Paragraph(vec![run("Testo ", false), run("grassetto", true)]),
        RichBlock::List {
            ordered: false,
            start: 1,
            items: vec![
                vec![RichBlock::Paragraph(vec![run("primo elemento", false)])],
                vec![RichBlock::Paragraph(vec![run("secondo elemento", false)])],
            ],
        },
        RichBlock::Table {
            header: vec![vec![run("Colonna A", true)], vec![run("Colonna B", true)]],
            rows: vec![vec![
                vec![run("valore 1", false)],
                vec![run("valore 2", false)],
            ]],
        },
        RichBlock::Image {
            path: "fig.png".to_string(),
            alt: "figura di prova".to_string(),
        },
        RichBlock::Code("fn main() { println!(\"ciao\"); }".to_string()),
        RichBlock::Paragraph(vec![run("Parola finale unica XYZ", false)]),
    ];
    std::fs::write(
        &path,
        rich_pdf_with_base(
            &blocks,
            "A4",
            [40.0, 40.0, 40.0, 40.0],
            false,
            path.parent(),
        ),
    )
    .map_err(|error| error.to_string())?;
    println!("scritto {}", path.display());
    Ok(())
}
