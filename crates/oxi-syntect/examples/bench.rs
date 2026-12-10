//! Copertura e prestazioni syntect sulle 12 lingue.
//!
//! `cargo run --release -p oxi-syntect --example bench`

use std::time::Instant;

fn sample(alias: &str) -> &'static str {
    match alias {
        "rust" => {
            "fn main() {\n    // commento\n    let x: i32 = 42;\n    println!(\"ciao {x}\");\n}\n"
        }
        "go" => {
            "package main\n\n// commento\nfunc main() {\n    x := 42\n    println(\"ciao\", x)\n}\n"
        }
        "toml" => "[package]\nname = \"oxi\"\nversion = \"0.1\"\n",
        _ => "// commento\nfunc main() {\n    let x = 42;\n    let s = \"ciao\";\n}\n",
    }
}

fn main() {
    let available = oxi_syntect::available_languages();
    println!("disponibili: {available:?}");
    for alias in [
        "go", "rust", "php", "swift", "kotlin", "scala", "dart", "r", "haskell", "elixir", "julia",
        "toml",
    ] {
        if !available.contains(&alias) {
            println!("{alias:>8}  MANCANTE");
            continue;
        }
        let mut text = String::new();
        while text.len() < 8 * 1024 {
            text.push_str(sample(alias));
        }
        let text = text.repeat(1);
        let start = Instant::now();
        let styles = oxi_syntect::style_bytes(alias, &text).unwrap();
        let elapsed = start.elapsed().as_secs_f64() * 1e3;
        let styled = styles.iter().filter(|style| **style != 0).count();
        println!(
            "{alias:>8}  {:>6.2} ms  {:>5.1}% colorato  {} byte",
            elapsed,
            styled as f64 * 100.0 / styles.len().max(1) as f64,
            styles.len()
        );
    }
}
