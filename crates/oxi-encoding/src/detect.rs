//! Rilevamento completo dell'encoding (ADR-0010).
//!
//! Ordine, lo stesso di `FileManager.decode_bytes` nella 2.3.0:
//!
//! 1. file vuoto → UTF-8;
//! 2. BOM (UTF-8, UTF-16 LE/BE, UTF-32 LE/BE), se il resto decodifica;
//! 3. UTF-16/UTF-32 senza BOM dal pattern dei NUL ([`crate::detect_bomless_unicode`]);
//! 4. UTF-8 stretto (l'ASCII puro ricade qui);
//! 5. `chardetng` per tutto il resto.
//!
//! `chardetng` non espone una confidenza numerica. Al suo posto il candidato
//! è "sufficiente" quando decodifica senza errori **e** la ricodifica del testo
//! restituisce esattamente i byte di partenza (round-trip, requisito di
//! ADR-0010). Se non lo è, il risultato chiede revisione umana e il file va
//! aperto in sola lettura: nessun encoding "probabile" distruttivo.

use encoding_rs::{Encoding, GB18030, GBK, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

use crate::{
    LineEnding, decode_utf32, detect_bom, detect_bomless_unicode_text, detect_line_ending,
    encoding_sample,
};

/// Byte-order mark trovato all'inizio del file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bom {
    Utf8,
    Utf16Le,
    Utf16Be,
    Utf32Le,
    Utf32Be,
}

impl Bom {
    /// Lunghezza in byte della firma.
    pub fn byte_len(self) -> usize {
        match self {
            Self::Utf8 => 3,
            Self::Utf16Le | Self::Utf16Be => 2,
            Self::Utf32Le | Self::Utf32Be => 4,
        }
    }

    fn from_name(name: &str) -> Self {
        match name {
            "UTF-8-SIG" => Self::Utf8,
            "UTF-16-LE" => Self::Utf16Le,
            "UTF-16-BE" => Self::Utf16Be,
            "UTF-32-LE" => Self::Utf32Le,
            _ => Self::Utf32Be,
        }
    }

    fn charset(self) -> Charset {
        match self {
            Self::Utf8 => Charset::Rs(UTF_8),
            Self::Utf16Le => Charset::Rs(UTF_16LE),
            Self::Utf16Be => Charset::Rs(UTF_16BE),
            Self::Utf32Le => Charset::Utf32 { big_endian: false },
            Self::Utf32Be => Charset::Utf32 { big_endian: true },
        }
    }
}

/// Come è stato deciso l'encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Input vuoto: UTF-8 per convenzione.
    Empty,
    /// Firma BOM valida e contenuto decodificabile.
    Bom,
    /// UTF-16/UTF-32 senza BOM riconosciuto dal pattern dei NUL.
    BomlessUnicode,
    /// Solo byte ASCII (è anche UTF-8 valido).
    Ascii,
    /// UTF-8 stretto valido con byte non ASCII.
    Utf8Strict,
    /// Candidato di `chardetng`.
    Guess,
}

/// `encoding_rs` non supporta UTF-32: lo gestiamo a parte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charset {
    Rs(&'static Encoding),
    Utf32 { big_endian: bool },
}

impl Charset {
    fn label(self) -> &'static str {
        match self {
            Self::Rs(encoding) => encoding.name(),
            Self::Utf32 { big_endian: false } => "UTF-32LE",
            Self::Utf32 { big_endian: true } => "UTF-32BE",
        }
    }

    /// Decodifica stretta di `body` (BOM già rimossa).
    fn decode_strict(self, body: &[u8]) -> Option<String> {
        match self {
            Self::Rs(encoding) => encoding
                .decode_without_bom_handling_and_without_replacement(body)
                .map(|text| text.into_owned()),
            Self::Utf32 { big_endian } => {
                if body.len() % 4 != 0 {
                    return None;
                }
                decode_utf32(body, big_endian)
            }
        }
    }

    /// Decodifica con carattere di sostituzione, per la sola lettura.
    fn decode_lossy(self, body: &[u8]) -> String {
        match self {
            Self::Rs(encoding) => encoding.decode_without_bom_handling(body).0.into_owned(),
            Self::Utf32 { big_endian } => body
                .chunks(4)
                .map(|chunk| {
                    if chunk.len() < 4 {
                        return '\u{fffd}';
                    }
                    let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
                    let value = if big_endian {
                        u32::from_be_bytes(bytes)
                    } else {
                        u32::from_le_bytes(bytes)
                    };
                    char::from_u32(value).unwrap_or('\u{fffd}')
                })
                .collect(),
        }
    }
}

/// Esito del rilevamento.
#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// Etichetta canonica: il nome WHATWG di `encoding_rs` (`UTF-8`,
    /// `windows-1252`, `Shift_JIS`, `gb18030`, `UTF-16LE`, ...), oppure
    /// `UTF-32LE`/`UTF-32BE`, che `encoding_rs` non conosce.
    pub label: &'static str,
    /// BOM presente all'inizio del file (da saltare in decodifica e da
    /// riscrivere al salvataggio).
    pub bom: Option<Bom>,
    /// Confidenza in `[0, 1]`, quando esiste. `Some(1.0)` per i casi
    /// deterministici (vuoto, BOM, ASCII, UTF-8 stretto, pattern NUL);
    /// `None` per `chardetng`, che non la espone.
    pub confidence: Option<f32>,
    /// Il passo che ha deciso.
    pub method: Method,
    /// `true` se il candidato non supera il round-trip: il file va segnalato
    /// all'utente e aperto in sola lettura (ADR-0010).
    pub needs_review: bool,
    /// Fine riga prevalente del testo decodificato.
    pub line_ending: LineEnding,
}

impl Detection {
    /// L'encoding `encoding_rs` corrispondente; `None` per UTF-32.
    pub fn encoding(&self) -> Option<&'static Encoding> {
        Encoding::for_label(self.label.as_bytes())
    }

    /// Nome del codec Python equivalente, per l'impalcatura della Fase 0.
    pub fn python_codec(&self) -> &'static str {
        python_codec(self.label, self.bom.is_some())
    }

    /// Il file va aperto in sola lettura.
    pub fn read_only(&self) -> bool {
        self.needs_review
    }
}

/// Testo decodificato più l'esito del rilevamento.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub detection: Detection,
    /// Testo senza BOM. Se `detection.needs_review`, contiene U+FFFD al
    /// posto delle sequenze non valide e **non** va salvato così com'è.
    pub text: String,
}

/// Rileva l'encoding senza restituire il testo.
pub fn detect_encoding(raw: &[u8]) -> Detection {
    decode_bytes(raw).detection
}

/// Rileva l'encoding e decodifica `raw` in un passo solo.
pub fn decode_bytes(raw: &[u8]) -> Decoded {
    let certain = |label, bom, method, text: String| Decoded {
        detection: Detection {
            label,
            bom,
            confidence: Some(1.0),
            method,
            needs_review: false,
            line_ending: detect_line_ending(&text),
        },
        text,
    };

    if raw.is_empty() {
        return certain(UTF_8.name(), None, Method::Empty, String::new());
    }

    if let Some((name, bom_len)) = detect_bom(raw) {
        let bom = Bom::from_name(name);
        let charset = bom.charset();
        // Come la 2.3.0: se il contenuto dopo la BOM non decodifica, si
        // prosegue con gli altri passi.
        if let Some(text) = charset.decode_strict(&raw[bom_len..]) {
            return certain(charset.label(), Some(bom), Method::Bom, text);
        }
    }

    // Il rilevamento ha già decodificato tutto il file in modo stretto
    // (`String::from_utf16`/`char::from_u32` rifiutano surrogati spaiati
    // come il decoder stretto di encoding_rs): il testo si riusa.
    if let Some((name, text)) = detect_bomless_unicode_text(raw) {
        let charset = match name {
            "UTF-16-LE" => Charset::Rs(UTF_16LE),
            "UTF-16-BE" => Charset::Rs(UTF_16BE),
            "UTF-32-LE" => Charset::Utf32 { big_endian: false },
            _ => Charset::Utf32 { big_endian: true },
        };
        return certain(charset.label(), None, Method::BomlessUnicode, text);
    }

    if let Ok(text) = std::str::from_utf8(raw) {
        let method = if raw.is_ascii() {
            Method::Ascii
        } else {
            Method::Utf8Strict
        };
        return certain(UTF_8.name(), None, method, text.to_owned());
    }

    guess(raw)
}

/// Byte di righe non ASCII passati a `chardetng`.
const GUESS_SAMPLE_BYTES: usize = 64 * 1024;

/// Passo 5: `chardetng`, poi verifica di round-trip.
fn guess(raw: &[u8]) -> Decoded {
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    // `last = false`: una sequenza multibyte troncata in coda non squalifica
    // il candidato. Senza, un file Shift_JIS con un solo byte orfano finale
    // diventa windows-1252 (round-trip valido ma testo illeggibile, lo stesso
    // mojibake Latin-1 della 2.3.0); così invece resta Shift_JIS, il
    // round-trip fallisce e il file va in revisione.
    // Solo le righe con byte non ASCII (fino a 64 KiB): sono le uniche
    // che informano il detector, e su file grandi il feed dell'intero
    // contenuto era il costo dominante dell'apertura.
    detector.feed(&encoding_sample(raw, GUESS_SAMPLE_BYTES), false);
    // UTF-8 è già escluso dal passo 4.
    let guessed = detector.guess(None, chardetng::Utf8Detection::Deny);

    // `chardetng` restituisce GBK anche per GB18030: stesso decoder, ma il
    // codificatore GBK non produce le sequenze a quattro byte. Si sceglie il
    // primo dei due che ricostruisce i byte originali.
    let candidates: &[&'static Encoding] = if guessed == GBK {
        &[GBK, GB18030]
    } else if guessed == UTF_8 {
        // Escluso da `Utf8Detection::Deny`; ripiego prudente.
        &[WINDOWS_1252]
    } else {
        std::slice::from_ref(&guessed)
    };

    for &encoding in candidates {
        if let Some(text) = round_trip(encoding, raw) {
            return Decoded {
                detection: Detection {
                    label: encoding.name(),
                    bom: None,
                    confidence: None,
                    method: Method::Guess,
                    needs_review: false,
                    line_ending: detect_line_ending(&text),
                },
                text,
            };
        }
    }

    let encoding = candidates[candidates.len() - 1];
    let text = Charset::Rs(encoding).decode_lossy(raw);
    Decoded {
        detection: Detection {
            label: encoding.name(),
            bom: None,
            confidence: None,
            method: Method::Guess,
            needs_review: true,
            line_ending: detect_line_ending(&text),
        },
        text,
    }
}

/// Decodifica stretta più ricodifica identica ai byte di partenza.
fn round_trip(encoding: &'static Encoding, raw: &[u8]) -> Option<String> {
    let text = encoding
        .decode_without_bom_handling_and_without_replacement(raw)?
        .into_owned();
    let (bytes, _, unmappable) = encoding.encode(&text);
    (!unmappable && bytes.as_ref() == raw).then_some(text)
}

/// Codec Python equivalente a un'etichetta canonica.
pub fn python_codec(label: &str, bom: bool) -> &'static str {
    match (label, bom) {
        ("UTF-8", true) => "utf-8-sig",
        ("UTF-8", false) => "utf-8",
        ("UTF-16LE", _) => "utf-16-le",
        ("UTF-16BE", _) => "utf-16-be",
        ("UTF-32LE", _) => "utf-32-le",
        ("UTF-32BE", _) => "utf-32-be",
        ("windows-1252", _) => "cp1252",
        ("windows-1250", _) => "cp1250",
        ("windows-1251", _) => "cp1251",
        ("windows-1253", _) => "cp1253",
        ("windows-1254", _) => "cp1254",
        ("windows-1255", _) => "cp1255",
        ("windows-1256", _) => "cp1256",
        ("windows-1257", _) => "cp1257",
        ("windows-1258", _) => "cp1258",
        ("windows-874", _) => "cp874",
        ("IBM866", _) => "cp866",
        ("KOI8-R", _) => "koi8-r",
        ("KOI8-U", _) => "koi8-u",
        ("ISO-8859-2", _) => "iso-8859-2",
        ("ISO-8859-4", _) => "iso-8859-4",
        ("ISO-8859-5", _) => "iso-8859-5",
        ("ISO-8859-6", _) => "iso-8859-6",
        ("ISO-8859-7", _) => "iso-8859-7",
        ("ISO-8859-8", _) => "iso-8859-8",
        ("ISO-8859-8-I", _) => "iso-8859-8",
        ("ISO-8859-13", _) => "iso-8859-13",
        ("ISO-8859-15", _) => "iso-8859-15",
        ("Shift_JIS", _) => "cp932",
        ("EUC-JP", _) => "euc-jp",
        ("ISO-2022-JP", _) => "iso-2022-jp",
        ("EUC-KR", _) => "cp949",
        ("Big5", _) => "big5hkscs",
        ("GBK", _) => "gbk",
        ("gb18030", _) => "gb18030",
        ("macintosh", _) => "mac-roman",
        _ => "latin-1",
    }
}

/// Errore di codifica: il testo contiene caratteri non rappresentabili o
/// l'encoding non è supportato in scrittura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeError {
    Unsupported,
    Unmappable,
}

impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => write!(f, "encoding non supportato in scrittura"),
            Self::Unmappable => write!(f, "caratteri non rappresentabili nell'encoding"),
        }
    }
}

impl std::error::Error for EncodeError {}

/// Codifica `text` nell'encoding rilevato, ripristinando la BOM.
///
/// Serve a salvare un file senza cambiarne l'encoding. Se un carattere non è
/// rappresentabile restituisce [`EncodeError::Unmappable`]: il chiamante deve
/// rifiutare il salvataggio, non sostituire caratteri.
pub fn encode_text(text: &str, detection: &Detection) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    match detection.label {
        "UTF-32LE" | "UTF-32BE" => {
            let big = detection.label == "UTF-32BE";
            if let Some(bom) = detection.bom {
                out.extend_from_slice(bom.bytes());
            }
            for ch in text.chars() {
                let value = ch as u32;
                let raw = if big {
                    value.to_be_bytes()
                } else {
                    value.to_le_bytes()
                };
                out.extend_from_slice(&raw);
            }
            return Ok(out);
        }
        "UTF-16LE" | "UTF-16BE" => {
            let big = detection.label == "UTF-16BE";
            if let Some(bom) = detection.bom {
                out.extend_from_slice(bom.bytes());
            }
            for unit in text.encode_utf16() {
                let raw = if big {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                };
                out.extend_from_slice(&raw);
            }
            return Ok(out);
        }
        _ => {}
    }
    let encoding = detection.encoding().ok_or(EncodeError::Unsupported)?;
    let (bytes, _, unmappable) = encoding.encode(text);
    if unmappable {
        return Err(EncodeError::Unmappable);
    }
    if let Some(bom) = detection.bom {
        // `encoding_rs::encode` non emette la BOM per UTF-8/16/32.
        out.extend_from_slice(bom.bytes());
    }
    out.extend_from_slice(&bytes);
    Ok(out)
}

impl Bom {
    /// Bytes della firma.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Utf8 => &[0xef, 0xbb, 0xbf],
            Self::Utf16Le => &[0xff, 0xfe],
            Self::Utf16Be => &[0xfe, 0xff],
            Self::Utf32Le => &[0xff, 0xfe, 0, 0],
            Self::Utf32Be => &[0, 0, 0xfe, 0xff],
        }
    }
}
