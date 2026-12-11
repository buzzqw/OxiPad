//! Rilevamento encoding (ADR-0010) sul corpus di `tests/fixtures`.
//!
//! I campioni e `chardet.tsv` sono generati da `tests/fixtures/genera.py`
//! con `chardet` 5.2.0: Python serve solo a produrre le fixture.

use std::path::PathBuf;

use oxi_encoding::{Bom, LineEnding, Method, decode_bytes, detect_encoding, encode_text};

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.bin"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

struct Oracle {
    name: String,
    expected: String,
    chardet: String,
    confidence: f32,
}

fn oracle() -> Vec<Oracle> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chardet.tsv");
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            Oracle {
                name: cols[0].to_owned(),
                expected: cols[1].to_owned(),
                chardet: cols[2].to_owned(),
                confidence: cols[3].parse().unwrap(),
            }
        })
        .collect()
}

/// Nome `chardet` → etichetta `encoding_rs` con lo stesso significato.
/// `None` per i nomi senza BOM esplicita (`UTF-16`, `UTF-32`) e per `ascii`,
/// che si confrontano a parte.
fn chardet_to_label(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "utf-8" | "utf-8-sig" | "ascii" => "UTF-8",
        "utf-16le" => "UTF-16LE",
        "utf-16be" => "UTF-16BE",
        "windows-1252" => "windows-1252",
        "windows-1251" => "windows-1251",
        "koi8-r" => "KOI8-R",
        "shift_jis" => "Shift_JIS",
        // WHATWG: ISO-8859-1 è un alias di windows-1252 (DIV-014).
        "iso-8859-1" => "windows-1252",
        // WHATWG: GB2312 è un alias di GBK (DIV-014).
        "gb2312" => "GBK",
        _ => return None,
    })
}

/// Divergenze reali da `chardet`, documentate in `docs/divergences.md`.
const DIVERGENZE: &[(&str, &str)] = &[
    // DIV-015: chardet dice GB2312, che non decodifica le sequenze a quattro
    // byte; la 2.3.0 ripiega su Latin-1. Qui: gb18030.
    ("gb18030", "GBK"),
    // DIV-016: chardetng propone KOI8-U, superset WHATWG di KOI8-R; il testo
    // russo decodifica identico, cambiano solo 8 byte pseudografici.
    ("koi8r", "KOI8-R"),
];

#[test]
fn corpus_matches_expected_labels_and_round_trips() {
    for case in oracle() {
        let raw = fixture(&case.name);
        let decoded = decode_bytes(&raw);
        let d = &decoded.detection;
        assert_eq!(d.label, case.expected, "{}: {d:?}", case.name);
        assert!(!d.needs_review, "{}: {d:?}", case.name);
        assert!(!decoded.text.contains('\u{fffd}'), "{}", case.name);

        // Round-trip: ricodifica + BOM = byte identici (ADR-0010).
        let mut out = Vec::new();
        match d.bom {
            Some(Bom::Utf8) => out.extend_from_slice(b"\xef\xbb\xbf"),
            Some(Bom::Utf16Le) => out.extend_from_slice(b"\xff\xfe"),
            Some(Bom::Utf16Be) => out.extend_from_slice(b"\xfe\xff"),
            Some(Bom::Utf32Le) => out.extend_from_slice(b"\xff\xfe\x00\x00"),
            Some(Bom::Utf32Be) => out.extend_from_slice(b"\x00\x00\xfe\xff"),
            None => {}
        }
        match d.label {
            "UTF-32LE" => decoded
                .text
                .chars()
                .for_each(|c| out.extend_from_slice(&(c as u32).to_le_bytes())),
            "UTF-32BE" => decoded
                .text
                .chars()
                .for_each(|c| out.extend_from_slice(&(c as u32).to_be_bytes())),
            "UTF-16LE" => decoded
                .text
                .encode_utf16()
                .for_each(|u| out.extend_from_slice(&u.to_le_bytes())),
            "UTF-16BE" => decoded
                .text
                .encode_utf16()
                .for_each(|u| out.extend_from_slice(&u.to_be_bytes())),
            _ => {
                let encoding = d.encoding().unwrap();
                let (bytes, _, unmappable) = encoding.encode(&decoded.text);
                assert!(!unmappable, "{}", case.name);
                out.extend_from_slice(&bytes);
            }
        }
        assert_eq!(out, raw, "{}: round-trip", case.name);
    }
}

/// Confronto con `chardet` 5.2.0 dove ha senso: si escludono i casi
/// deterministici in cui chardet non distingue l'ordine dei byte (`UTF-16`,
/// `UTF-32` con BOM) e il file vuoto (chardet: `None`).
#[test]
fn chardet_agrees_except_documented_divergences() {
    let mut compared = 0;
    for case in oracle() {
        let Some(theirs) = chardet_to_label(&case.chardet) else {
            continue;
        };
        let ours = detect_encoding(&fixture(&case.name)).label;
        compared += 1;
        match DIVERGENZE.iter().find(|(name, _)| *name == case.name) {
            Some((_, documented)) => {
                assert_eq!(theirs, *documented, "{}: divergenza cambiata", case.name);
                assert_ne!(ours, theirs, "{}: divergenza sparita", case.name);
            }
            None => assert_eq!(
                ours, theirs,
                "{}: chardet {} ({})",
                case.name, case.chardet, case.confidence
            ),
        }
    }
    assert!(compared >= 13, "solo {compared} casi confrontati");
}

#[test]
fn methods_and_confidence() {
    let cases: &[(&str, Method, Option<Bom>, Option<f32>)] = &[
        ("vuoto", Method::Empty, None, Some(1.0)),
        ("ascii", Method::Ascii, None, Some(1.0)),
        ("utf8", Method::Utf8Strict, None, Some(1.0)),
        ("utf8_bom", Method::Bom, Some(Bom::Utf8), Some(1.0)),
        ("utf16le_bom", Method::Bom, Some(Bom::Utf16Le), Some(1.0)),
        ("utf16be_bom", Method::Bom, Some(Bom::Utf16Be), Some(1.0)),
        ("utf16le_nobom", Method::BomlessUnicode, None, Some(1.0)),
        ("utf32le_bom", Method::Bom, Some(Bom::Utf32Le), Some(1.0)),
        ("utf32be_bom", Method::Bom, Some(Bom::Utf32Be), Some(1.0)),
        ("latin1_it", Method::Guess, None, None),
        ("shift_jis", Method::Guess, None, None),
        ("gb18030", Method::Guess, None, None),
    ];
    for (name, method, bom, confidence) in cases {
        let d = detect_encoding(&fixture(name));
        assert_eq!(d.method, *method, "{name}");
        assert_eq!(d.bom, *bom, "{name}");
        assert_eq!(d.confidence, *confidence, "{name}");
    }
}

#[test]
fn python_codec_names() {
    let cases = [
        ("utf8", "utf-8"),
        ("utf8_bom", "utf-8-sig"),
        ("utf16le_bom", "utf-16-le"),
        ("utf32be_bom", "utf-32-be"),
        ("latin1_it", "cp1252"),
        ("shift_jis", "cp932"),
        ("gbk", "gbk"),
        ("gb18030", "gb18030"),
    ];
    for (name, codec) in cases {
        assert_eq!(
            detect_encoding(&fixture(name)).python_codec(),
            codec,
            "{name}"
        );
    }
}

#[test]
fn line_ending_is_detected_on_decoded_text() {
    // 4 LF e 4 CRLF: a parità vince CRLF, come `LineEnding.detect`.
    assert_eq!(
        detect_encoding(&fixture("ascii")).line_ending,
        LineEnding::CrLf
    );
    assert_eq!(
        detect_encoding(&fixture("vuoto")).line_ending,
        LineEnding::Lf
    );

    let crlf: Vec<u8> = "riga uno\r\nriga due\r\n"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    let d = detect_encoding(&[b"\xff\xfe".as_slice(), &crlf].concat());
    assert_eq!((d.label, d.line_ending), ("UTF-16LE", LineEnding::CrLf));

    let cr = b"citt\xe0\rper\xf2\rcaff\xe8\r";
    let d = detect_encoding(cr);
    assert_eq!((d.label, d.line_ending), ("windows-1252", LineEnding::Cr));
}

#[test]
fn broken_bom_falls_through_like_python() {
    // BOM UTF-8 seguita da byte non UTF-8: la 2.3.0 prosegue con gli altri
    // passi invece di fallire.
    let d = detect_encoding(b"\xef\xbb\xbfcaff\xe8 e citt\xe0\n");
    assert_eq!(d.bom, None);
    assert_eq!(d.method, Method::Guess);
    assert_eq!(d.label, "windows-1252");

    // UTF-32 con BOM ma lunghezza non multipla di 4: come la 2.3.0 non si
    // riprova UTF-16LE, si passa al rilevamento statistico.
    let d = detect_encoding(b"\xff\xfe\x00\x00a\x00");
    assert_eq!((d.bom, d.method), (None, Method::Guess));
}

#[test]
fn ascii_and_strict_utf8_are_preferred() {
    let d = detect_encoding(b"just ascii");
    assert_eq!((d.label, d.method), ("UTF-8", Method::Ascii));
    // Valido sia come UTF-8 sia come windows-1252 ("cittÃ "): vince UTF-8.
    let d = detect_encoding("città".as_bytes());
    assert_eq!((d.label, d.method), ("UTF-8", Method::Utf8Strict));
}

#[test]
fn unsafe_candidate_needs_review() {
    // Shift_JIS valido seguito da un primo byte orfano: chardetng propone
    // comunque un encoding, ma il round-trip fallisce → sola lettura.
    let mut raw = fixture("shift_jis");
    raw.extend_from_slice(b"\x82");
    let decoded = decode_bytes(&raw);
    let d = &decoded.detection;
    assert!(d.needs_review && d.read_only(), "{d:?}");
    assert_eq!(d.confidence, None);
    assert!(decoded.text.contains('\u{fffd}'));
}

#[test]
fn koi8_u_differs_from_koi8_r_only_on_box_drawing() {
    // DIV-016: le lettere russe coincidono, 0xA4 è `╓` in KOI8-R e `є` in KOI8-U.
    let raw = fixture("koi8r");
    let russian = encoding_rs::KOI8_U.decode_without_bom_handling(&raw).0;
    let as_r = encoding_rs::KOI8_R.decode_without_bom_handling(&raw).0;
    assert_eq!(russian, as_r);
    assert_eq!(
        encoding_rs::KOI8_R.decode_without_bom_handling(b"\xa4").0,
        "╓"
    );
    assert_eq!(
        encoding_rs::KOI8_U.decode_without_bom_handling(b"\xa4").0,
        "є"
    );
}

#[test]
fn encode_round_trips_every_fixture() {
    let fixtures: &[(&str, &[u8])] = &[
        ("utf8", include_bytes!("fixtures/utf8.bin")),
        ("utf8_bom", include_bytes!("fixtures/utf8_bom.bin")),
        ("utf16le_bom", include_bytes!("fixtures/utf16le_bom.bin")),
        ("utf16be_bom", include_bytes!("fixtures/utf16be_bom.bin")),
        (
            "utf16le_nobom",
            include_bytes!("fixtures/utf16le_nobom.bin"),
        ),
        ("utf32le_bom", include_bytes!("fixtures/utf32le_bom.bin")),
        ("utf32be_bom", include_bytes!("fixtures/utf32be_bom.bin")),
        ("latin1_it", include_bytes!("fixtures/latin1_it.bin")),
        ("cp1252_euro", include_bytes!("fixtures/cp1252_euro.bin")),
        ("shift_jis", include_bytes!("fixtures/shift_jis.bin")),
        ("gbk", include_bytes!("fixtures/gbk.bin")),
        ("gb18030", include_bytes!("fixtures/gb18030.bin")),
        ("cp1251", include_bytes!("fixtures/cp1251.bin")),
        ("koi8r", include_bytes!("fixtures/koi8r.bin")),
    ];
    for (name, bytes) in fixtures {
        let decoded = oxi_encoding::decode_bytes(bytes);
        if decoded.detection.needs_review {
            continue;
        }
        let encoded = oxi_encoding::encode_text(&decoded.text, &decoded.detection)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(&encoded, bytes, "{name}");
    }
}

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state >> 33
}

#[test]
fn deterministic_encodings_round_trip_random_unicode() {
    let mut state = 0x1234_5678_9abc_def0_u64;
    let alphabet = [
        'a', 'Z', '0', ' ', '\t', '\n', 'à', '€', '日', '🙂', '—', 'ß',
    ];
    for _ in 0..120 {
        let len = (lcg(&mut state) as usize) % 80;
        let text: String = (0..len)
            .map(|_| alphabet[(lcg(&mut state) as usize) % alphabet.len()])
            .collect();
        for (label, bom) in [
            ("UTF-8", None),
            ("UTF-8", Some(Bom::Utf8)),
            ("UTF-16LE", Some(Bom::Utf16Le)),
            ("UTF-16BE", Some(Bom::Utf16Be)),
            ("UTF-32LE", Some(Bom::Utf32Le)),
            ("UTF-32BE", Some(Bom::Utf32Be)),
        ] {
            let detection = oxi_encoding::Detection {
                label,
                bom,
                confidence: Some(1.0),
                method: if bom.is_some() {
                    Method::Bom
                } else {
                    Method::Ascii
                },
                needs_review: false,
                line_ending: LineEnding::Lf,
            };
            let bytes = encode_text(&text, &detection).unwrap();
            let decoded = decode_bytes(&bytes);
            assert_eq!(decoded.text, text, "{label} bom={bom:?}");
        }
    }
}
