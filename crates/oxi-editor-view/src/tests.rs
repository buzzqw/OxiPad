use std::io::Write;
use std::ops::Range;

use crate::index::CHECKPOINT;
use crate::{Geometry, LineIndex, MAX_VIRTUAL_HEIGHT, TextFile, display_line, truncate_utf8};

/// Riferimento ingenuo: per ogni riga (inizio, contenuto senza terminatore).
fn reference(bytes: &[u8]) -> Vec<(usize, Range<usize>)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            let end = if i > start && bytes[i - 1] == b'\r' {
                i - 1
            } else {
                i
            };
            out.push((start, start..end));
            start = i + 1;
        }
    }
    out.push((start, start..bytes.len()));
    out
}

fn check_against_reference(bytes: &[u8]) {
    let index = LineIndex::build(bytes);
    let lines = reference(bytes);
    assert_eq!(index.line_count(), lines.len() as u64);
    for (n, (start, range)) in lines.iter().enumerate() {
        let n = n as u64;
        assert_eq!(
            index.line_start(bytes, n),
            Some(*start as u64),
            "start riga {n}"
        );
        assert_eq!(
            index.line_range(bytes, n),
            Some(range.clone()),
            "range riga {n}"
        );
        // Inizio, fine contenuto e terminatore appartengono alla riga.
        assert_eq!(index.line_of_offset(bytes, *start as u64), n);
        assert_eq!(index.line_of_offset(bytes, range.end as u64), n);
        if range.end > range.start {
            assert_eq!(index.line_of_offset(bytes, range.end as u64 - 1), n);
        }
    }
    assert_eq!(index.line_start(bytes, lines.len() as u64), None);
    assert_eq!(
        index.line_of_offset(bytes, u64::MAX),
        lines.len() as u64 - 1
    );
}

#[test]
fn vuoto_e_newline_finale() {
    let empty = TextFile::from_bytes(Vec::new());
    assert_eq!(empty.line_count(), 1);
    assert_eq!(empty.line_bytes(0), Some(&b""[..]));
    assert_eq!(empty.line_of_offset(0), 0);

    let one = TextFile::from_bytes(b"a\n".to_vec());
    assert_eq!(one.line_count(), 2);
    assert_eq!(one.line_bytes(0), Some(&b"a"[..]));
    assert_eq!(one.line_bytes(1), Some(&b""[..]));
    assert_eq!(one.line_bytes(2), None);
    assert_eq!(
        one.line_of_offset(1),
        0,
        "il \\n appartiene alla riga che chiude"
    );
    assert_eq!(one.line_of_offset(2), 1);

    check_against_reference(b"");
    check_against_reference(b"\n");
    check_against_reference(b"\n\n\n");
    check_against_reference(b"senza newline");
}

#[test]
fn crlf_e_misti() {
    let bytes = b"uno\r\ndue\ntre\r\r\n\r\nquattro\rcinque\r";
    let file = TextFile::from_bytes(bytes.to_vec());
    let got: Vec<&[u8]> = (0..file.line_count())
        .map(|n| file.line_bytes(n).unwrap())
        .collect();
    assert_eq!(
        got,
        vec![&b"uno"[..], b"due", b"tre\r", b"", b"quattro\rcinque\r"],
        "solo \\r\\n e \\n terminano; \\r isolato resta nel testo"
    );
    // Il \r di un CRLF appartiene alla riga che termina.
    assert_eq!(file.line_of_offset(3), 0);
    assert_eq!(file.line_of_offset(4), 0);
    assert_eq!(file.line_of_offset(5), 1);
    check_against_reference(bytes);

    let crlf: Vec<u8> = (0..3000)
        .flat_map(|i| format!("riga {i}\r\n").into_bytes())
        .collect();
    check_against_reference(&crlf);
    let file = TextFile::from_bytes(crlf);
    assert_eq!(file.line_count(), 3001);
    assert_eq!(file.line_text(2047, 4096).unwrap(), "riga 2047");
    let window: Vec<&[u8]> = file.lines_from(1022, 4).collect();
    assert_eq!(
        window,
        vec![&b"riga 1022"[..], b"riga 1023", b"riga 1024", b"riga 1025"]
    );
}

#[test]
fn utf8_multibyte() {
    let text = "àèì\n日本語のテキスト\n😀x\r\nΩ\tβ\n";
    let file = TextFile::from_bytes(text.as_bytes().to_vec());
    assert_eq!(file.line_count(), 5);
    assert_eq!(file.line_text(0, 4096).unwrap(), "àèì");
    assert_eq!(file.line_text(1, 4096).unwrap(), "日本語のテキスト");
    assert_eq!(file.line_text(2, 4096).unwrap(), "😀x");
    assert_eq!(file.line_start(1), Some("àèì\n".len() as u64));
    // Offset dentro un carattere multibyte: stessa riga.
    assert_eq!(file.line_of_offset("àèì\n日".len() as u64 - 1), 1);
    check_against_reference(text.as_bytes());

    // Troncamento sul confine di carattere: niente U+FFFD finti.
    let s = "日本語".as_bytes(); // 3 caratteri × 3 byte
    assert_eq!(truncate_utf8(s, 9), s);
    assert_eq!(truncate_utf8(s, 8), "日本".as_bytes());
    assert_eq!(truncate_utf8(s, 4), "日".as_bytes());
    assert_eq!(truncate_utf8(s, 2), b"");
    assert_eq!(truncate_utf8("😀😀".as_bytes(), 7), "😀".as_bytes());
    assert_eq!(display_line("😀😀".as_bytes(), 5, 4), "😀");
    assert_eq!(file.line_text(1, 7).unwrap(), "日本");

    // Byte non validi: lossy, non panic.
    let bad = TextFile::from_bytes(vec![b'a', 0xFF, b'b', b'\n', 0xC3]);
    assert_eq!(bad.line_text(0, 4096).unwrap(), "a\u{FFFD}b");
    assert_eq!(bad.line_text(1, 4096).unwrap(), "\u{FFFD}");
}

#[test]
fn espansione_tab() {
    assert_eq!(display_line(b"\tx", 4096, 4), "    x");
    assert_eq!(display_line(b"ab\tc", 4096, 4), "ab  c");
    assert_eq!(display_line(b"abcd\te", 4096, 4), "abcd    e");
    assert_eq!(display_line("Ω\tβ".as_bytes(), 4096, 4), "Ω   β");
    assert_eq!(display_line(b"a\tb", 4096, 8), "a       b");
}

#[test]
fn checkpoint_con_righe_variabili() {
    // Righe di lunghezza variabile (anche vuote), a cavallo di più checkpoint.
    let mut bytes = Vec::new();
    for i in 0..(CHECKPOINT * 4 + 17) {
        let len = (i * 7919 % 53) as usize;
        bytes.extend(std::iter::repeat_n(b'a' + (i % 26) as u8, len));
        bytes.extend_from_slice(if i % 3 == 0 { b"\r\n" } else { b"\n" });
    }
    check_against_reference(&bytes);
    let index = LineIndex::build(&bytes);
    assert_eq!(
        index.checkpoint_count() as u64,
        index.line_count() / CHECKPOINT + 1
    );
}

#[test]
fn file_da_100k_righe_via_mmap() {
    const N: u64 = 100_000;
    let path =
        std::env::temp_dir().join(format!("oxi-editor-view-100k-{}.txt", std::process::id()));
    {
        let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        for i in 0..N {
            // Righe a larghezza variabile, CRLF ogni 5, un carattere multibyte.
            let eol = if i % 5 == 0 { "\r\n" } else { "\n" };
            write!(out, "{i:06} è {}{eol}", "x".repeat((i % 40) as usize)).unwrap();
        }
    }
    let file = TextFile::open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();

    assert_eq!(
        file.line_count(),
        N + 1,
        "newline finale → riga vuota in coda"
    );
    assert_eq!(file.line_bytes(N), Some(&b""[..]));
    assert!(file.index().checkpoint_count() < 100, "indice sparso");

    let reference = reference(file.bytes());
    for n in (0..N)
        .step_by(37)
        .chain((1..=N / CHECKPOINT).flat_map(|k| [k * CHECKPOINT - 1, k * CHECKPOINT]))
    {
        let expected = format!("{n:06} è {}", "x".repeat((n % 40) as usize));
        assert_eq!(file.line_text(n, 4096).unwrap(), expected, "riga {n}");
        let (start, range) = &reference[n as usize];
        assert_eq!(file.line_start(n), Some(*start as u64));
        assert_eq!(file.line_of_offset(*start as u64), n);
        assert_eq!(file.line_of_offset(range.end as u64), n);
    }

    // Finestra contigua a cavallo di un checkpoint.
    let window: Vec<String> = file
        .lines_from(CHECKPOINT * 50 - 2, 4)
        .map(|b| String::from_utf8(b.to_vec()).unwrap())
        .collect();
    for (i, line) in window.iter().enumerate() {
        assert!(line.starts_with(&format!("{:06} è", CHECKPOINT * 50 - 2 + i as u64)));
    }
    // In coda l'iteratore si ferma da solo.
    assert_eq!(file.lines_from(N - 1, 10).count(), 2);
}

#[test]
fn geometria_esatta() {
    let g = Geometry::new(100_000, 18.0);
    assert!(!g.is_scaled());
    assert_eq!(g.content_height(), 1_800_000.0);
    let vh = 720.0;
    assert_eq!(g.rows_fitting(vh), 40);
    assert_eq!(g.max_top_line(vh), 99_960);
    for line in [0, 1, 12_345, 99_959, 99_960] {
        let off = g.offset_for_line(line, vh);
        assert_eq!(off, line as f32 * 18.0);
        assert_eq!(g.line_for_offset(off, vh), (line, 0.0));
    }
    assert_eq!(g.line_for_offset(18.0 * 10.0 + 5.0, vh), (10, 5.0));
    // L'offset non supera mai il massimo dello scrollable.
    assert_eq!(g.offset_for_line(u64::MAX, vh), g.max_offset(vh));
}

#[test]
fn geometria_scalata_4gb() {
    // 4 GiB con righe da 64 byte.
    let lines = 4u64 * 1024 * 1024 * 1024 / 64;
    let g = Geometry::new(lines, 18.0);
    assert!(g.is_scaled());
    assert_eq!(g.content_height(), MAX_VIRTUAL_HEIGHT);
    let vh = 800.0;
    let max_line = g.max_top_line(vh);
    assert_eq!(max_line, lines - 44);

    // Estremi esatti: la barra in cima è la riga 0, in fondo l'ultima pagina.
    assert_eq!(g.offset_for_line(0, vh), 0.0);
    assert_eq!(g.offset_for_line(max_line, vh), g.max_offset(vh));
    assert_eq!(g.line_for_offset(0.0, vh).0, 0);
    assert_eq!(g.line_for_offset(g.max_offset(vh), vh).0, max_line);
    assert_eq!(g.line_for_offset(1e12, vh).0, max_line);

    // Monotonia e proporzionalità: metà barra ≈ metà file.
    let mid = g.line_for_offset(g.max_offset(vh) / 2.0, vh).0;
    assert!((mid as f64 - max_line as f64 / 2.0).abs() < 64.0, "{mid}");
    let mut last = 0;
    for step in 0..=1000 {
        let off = g.max_offset(vh) * step as f32 / 1000.0;
        let line = g.line_for_offset(off, vh).0;
        assert!(line >= last);
        last = line;
    }
    // Andata e ritorno: errore ≤ righe per passo f32 (≈ 0,5 px virtuali).
    let lines_per_px = max_line as f64 / g.max_offset(vh) as f64;
    for line in [1, 1000, 1_234_567, max_line / 3, max_line - 1] {
        let back = g.line_for_offset(g.offset_for_line(line, vh), vh).0;
        assert!(
            (back as f64 - line as f64).abs() <= lines_per_px,
            "{line} → {back}"
        );
    }
}

#[test]
fn geometria_file_piu_corto_del_viewport() {
    let g = Geometry::new(3, 18.0);
    assert_eq!(g.max_offset(800.0), 0.0);
    assert_eq!(g.max_top_line(800.0), 0);
    assert_eq!(g.offset_for_line(2, 800.0), 0.0);
    assert_eq!(g.line_for_offset(50.0, 800.0), (0, 0.0));
}
