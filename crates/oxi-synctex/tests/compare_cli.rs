//! Confronto con `synctex view/edit` su PDF veri (dati raccolti fuori).
//! `SYNC_CMP=<cartella con main.synctex.gz, view.tsv, edit.tsv>`;
//! `SYNC_REMOTE=<cartella del sorgente al momento della compilazione>`;
//! `SYNC_NAME=<nome del job>` (predefinito `main`).
//! `view.tsv`: `file<TAB>riga<TAB>pagina,x,y;...` da `synctex view`;
//! `edit.tsv`: `pagina<TAB>x<TAB>y<TAB>file<TAB>riga` da `synctex edit`.
//! `cargo test -p oxi-synctex --test compare_cli -- --ignored --nocapture`
use std::path::{Path, PathBuf};

use oxi_synctex::SyncIndex;

#[test]
#[ignore]
fn native_index_matches_the_synctex_cli() {
    let dir = PathBuf::from(std::env::var("SYNC_CMP").unwrap());
    let remote = PathBuf::from(std::env::var("SYNC_REMOTE").unwrap());
    let name = std::env::var("SYNC_NAME").unwrap_or_else(|_| "main".into());
    let t = std::time::Instant::now();
    let index = SyncIndex::load(&dir.join(format!("{name}.synctex.gz"))).unwrap();
    eprintln!(
        "load {:?}, {} pagine, {} punti",
        t.elapsed(),
        index.page_count(),
        index.stored_points()
    );

    let view = std::fs::read_to_string(dir.join("view.tsv")).unwrap();
    let (mut total, mut same_page, mut close, mut none) = (0, 0, 0, 0);
    let mut misses = Vec::new();
    for row in view.lines() {
        let mut cols = row.split('\t');
        let (file, line, results) = (
            cols.next().unwrap(),
            cols.next().unwrap(),
            cols.next().unwrap_or(""),
        );
        let cli: Vec<(usize, f32, f32)> = results
            .split(';')
            .filter(|r| !r.is_empty())
            .map(|r| {
                let v: Vec<&str> = r.split(',').collect();
                (
                    v[0].trim().parse().unwrap(),
                    v[1].trim().parse().unwrap(),
                    v[2].trim().parse().unwrap(),
                )
            })
            .collect();
        if cli.is_empty() {
            continue;
        }
        total += 1;
        let line: usize = line.parse().unwrap();
        match index.forward(&remote.join(file), line) {
            None => none += 1,
            Some(hit) => {
                if hit.page == cli[0].0 {
                    same_page += 1;
                } else {
                    eprintln!(
                        "  PAGINA {file}:{line} nativo p{} y{:.1} cli {:?}",
                        hit.page,
                        hit.y,
                        &cli[..cli.len().min(3)]
                    );
                }
                if cli
                    .iter()
                    .any(|c| c.0 == hit.page && (c.2 - hit.y).abs() <= 3.0)
                {
                    close += 1;
                } else if misses.len() < 60 {
                    misses.push(format!(
                        "{file}:{line} nativo p{} y{:.1} cli {:?}",
                        hit.page,
                        hit.y,
                        &cli[..cli.len().min(3)]
                    ));
                }
            }
        }
    }
    eprintln!(
        "view: {total} righe, pagina uguale {same_page}, y entro 3pt {close}, senza risultato {none}"
    );
    for miss in &misses {
        eprintln!("  {miss}");
    }

    let edit = std::fs::read_to_string(dir.join("edit.tsv")).unwrap();
    let (mut total, mut exact, mut near, mut none) = (0, 0, 0, 0);
    let (mut body, mut body_exact, mut body_near) = (0, 0, 0);
    let mut misses = Vec::new();
    let t = std::time::Instant::now();
    for row in edit.lines() {
        let cols: Vec<&str> = row.split('\t').collect();
        if cols.len() < 5 || cols[4].trim().is_empty() {
            continue;
        }
        total += 1;
        let (page, x, y): (usize, f32, f32) = (
            cols[0].parse().unwrap(),
            cols[1].parse().unwrap(),
            cols[2].parse().unwrap(),
        );
        let cli_file = Path::new(cols[3].trim()).file_name().unwrap().to_owned();
        let cli_line: usize = cols[4].trim().parse().unwrap();
        match index.backward(page, x, y) {
            None => none += 1,
            Some((file, line)) => {
                let same_file = file.file_name() == Some(cli_file.as_os_str());
                // Corpo del testo: fuori da testatina e piè di pagina.
                if (120.0..=680.0).contains(&y) {
                    body += 1;
                    if same_file && line == cli_line {
                        body_exact += 1;
                    } else if same_file && line.abs_diff(cli_line) <= 2 {
                        body_near += 1;
                    }
                }
                if same_file && line == cli_line {
                    exact += 1;
                } else if same_file && line.abs_diff(cli_line) <= 2 {
                    near += 1;
                } else if misses.len() < 60 {
                    misses.push(format!(
                        "p{page} ({x},{y}) nativo {}:{line} cli {:?}:{cli_line}",
                        file.display(),
                        cli_file
                    ));
                }
            }
        }
    }
    eprintln!(
        "edit: {total} punti, riga esatta {exact}, entro 2 righe {near}, senza risultato {none}, tempo {:?}",
        t.elapsed()
    );
    eprintln!("edit nel corpo: {body} punti, riga esatta {body_exact}, entro 2 righe {body_near}");
    for miss in &misses {
        eprintln!("  {miss}");
    }
}
