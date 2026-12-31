//! Encoding helpers ported from `core/file_manager.py`.
//!
//! The deterministic parts (BOM detection, the NUL-pattern heuristic for
//! BOM-less UTF-16/UTF-32, the encoding-informative sample, the binary check
//! and line endings) are straight ports.  The full detector, built on
//! `encoding_rs` + `chardetng` as decided in ADR-0010, lives in [`detect`].

mod detect;

pub use detect::{
    Bom, Decoded, Detection, EncodeError, Method, decode_bytes, detect_encoding, encode_text,
    python_codec,
};

/// BOM signatures, longest first: `(bom, encoding name)`.
const BOM_MAP: &[(&[u8], &str)] = &[
    (b"\xff\xfe\x00\x00", "UTF-32-LE"),
    (b"\x00\x00\xfe\xff", "UTF-32-BE"),
    (b"\xff\xfe", "UTF-16-LE"),
    (b"\xfe\xff", "UTF-16-BE"),
    (b"\xef\xbb\xbf", "UTF-8-SIG"),
];

/// Default number of bytes used as the encoding sample.
pub const ENCODING_SAMPLE_BYTES: usize = 8192;

/// Detect a BOM at the start of the file: `(encoding, bom_len)`.
pub fn detect_bom(raw: &[u8]) -> Option<(&'static str, usize)> {
    BOM_MAP
        .iter()
        .find(|(bom, _)| raw.starts_with(bom))
        .map(|(bom, name)| (*name, bom.len()))
}

/// Whitespace/category rule behind Python's `str.isprintable()`, as used by
/// the original heuristic: control chars are excluded, whitespace is excluded
/// except the plain space.
fn is_printable(c: char) -> bool {
    if c.is_control() {
        return false;
    }
    if c.is_whitespace() {
        return c == ' ';
    }
    // Python also rejects the Unicode line/paragraph separators and format
    // characters; the common ones are covered here.
    !matches!(
        c,
        '\u{2028}' | '\u{2029}' | '\u{200b}'..='\u{200f}' | '\u{feff}'
    )
}

fn decode_utf32(data: &[u8], big_endian: bool) -> Option<String> {
    let mut out = String::with_capacity(data.len() / 4);
    for chunk in data.as_chunks::<4>().0 {
        let value = if big_endian {
            u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
        } else {
            u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
        };
        out.push(char::from_u32(value)?);
    }
    Some(out)
}

/// Verifica stampabilità dei primi 4096 caratteri mentre decodifica:
/// un candidato sbagliato su un file enorme viene scartato presto, invece
/// di allocare l'intera decodifica prima di guardarne solo l'inizio.
struct Printability {
    total: usize,
    printable: usize,
}

impl Printability {
    fn new() -> Self {
        Self {
            total: 0,
            printable: 0,
        }
    }

    fn push(&mut self, c: char) -> bool {
        if self.total < 4096 {
            self.total += 1;
            self.printable += usize::from(is_printable(c));
            if self.total == 4096 && (self.printable as f64 / self.total as f64) < 0.85 {
                return false;
            }
        }
        true
    }

    fn acceptable(&self) -> bool {
        self.total > 0 && (self.printable as f64 / self.total as f64) >= 0.85
    }
}

fn decode_utf16_verified(data: &[u8], big_endian: bool) -> Option<String> {
    let units = data.as_chunks::<2>().0.iter().map(|c| {
        if big_endian {
            u16::from_be_bytes([c[0], c[1]])
        } else {
            u16::from_le_bytes([c[0], c[1]])
        }
    });
    let mut out = String::with_capacity(data.len() / 2);
    let mut check = Printability::new();
    for decoded in char::decode_utf16(units) {
        let c = decoded.ok()?;
        if !check.push(c) {
            return None;
        }
        out.push(c);
    }
    check.acceptable().then_some(out)
}

fn decode_utf32_verified(data: &[u8], big_endian: bool) -> Option<String> {
    let mut out = String::with_capacity(data.len() / 4);
    let mut check = Printability::new();
    for chunk in data.as_chunks::<4>().0 {
        let value = if big_endian {
            u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
        } else {
            u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
        };
        let c = char::from_u32(value)?;
        if !check.push(c) {
            return None;
        }
        out.push(c);
    }
    check.acceptable().then_some(out)
}

/// Recognise BOM-less UTF-16/UTF-32 from the NUL-byte pattern.
///
/// A UTF-16LE ASCII file looks like `x\0y\0...`: it is valid UTF-8, so without
/// this check it would be opened with NULs and corrupt on save.  The pattern
/// must be very regular and the decoding mostly textual, so binaries are not
/// mistaken for text.
pub fn detect_bomless_unicode(raw: &[u8]) -> Option<&'static str> {
    detect_bomless_unicode_text(raw).map(|(name, _)| name)
}

/// Come [`detect_bomless_unicode`], restituendo anche il testo già
/// decodificato (la verifica decodifica tutto il file: `decode_bytes`
/// prima lo decodificava una seconda volta).
pub(crate) fn detect_bomless_unicode_text(raw: &[u8]) -> Option<(&'static str, String)> {
    let sample = &raw[..raw.len().min(8192)];
    if sample.len() < 4 || !sample.contains(&0) {
        return None;
    }

    let mut counts = [0usize; 4];
    let mut totals = [0usize; 4];
    for (index, &value) in sample.iter().enumerate() {
        let slot = index % 4;
        totals[slot] += 1;
        if value == 0 {
            counts[slot] += 1;
        }
    }
    let ratios: [f64; 4] = std::array::from_fn(|i| {
        if totals[i] == 0 {
            0.0
        } else {
            counts[i] as f64 / totals[i] as f64
        }
    });

    let mut candidates: Vec<&'static str> = Vec::new();
    // UTF-32 before UTF-16: UTF-32LE also has NULs in odd positions and would
    // be recognised as UTF-16LE.
    if ratios[1] > 0.7 && ratios[2] > 0.7 && ratios[3] > 0.7 {
        candidates.push("utf-32-le");
    }
    if ratios[0] > 0.7 && ratios[1] > 0.7 && ratios[2] > 0.7 {
        candidates.push("utf-32-be");
    }
    if ratios[1] > 0.55 && ratios[0] < 0.2 {
        candidates.push("utf-16-le");
    }
    if ratios[0] > 0.55 && ratios[1] < 0.2 {
        candidates.push("utf-16-be");
    }

    for candidate in candidates {
        let width = if candidate.contains("32") { 4 } else { 2 };
        if !raw.len().is_multiple_of(width) {
            continue;
        }
        let text = match candidate {
            "utf-32-le" => decode_utf32_verified(raw, false),
            "utf-32-be" => decode_utf32_verified(raw, true),
            "utf-16-le" => decode_utf16_verified(raw, false),
            _ => decode_utf16_verified(raw, true),
        };
        let Some(text) = text else { continue };
        let name = match candidate {
            "utf-32-le" => "UTF-32-LE",
            "utf-32-be" => "UTF-32-BE",
            "utf-16-le" => "UTF-16-LE",
            _ => "UTF-16-BE",
        };
        return Some((name, text));
    }
    None
}

/// Keep only the lines that carry encoding information.
///
/// The detector's cost grows with its input, while pure-ASCII lines tell it
/// nothing: feeding it whole lines that contain non-ASCII bytes keeps the word
/// context it needs and is much faster with the same result.
pub fn encoding_sample(raw: &[u8], limit: usize) -> Vec<u8> {
    if raw.is_ascii() {
        return raw[..raw.len().min(limit)].to_vec();
    }
    let mut lines: Vec<&[u8]> = Vec::new();
    let mut size = 0usize;
    let mut pos = 0usize;
    let total = raw.len();
    while pos < total && size < limit {
        let end = raw[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(total, |p| p + pos);
        let line = &raw[pos..end];
        if !line.is_ascii() {
            // Una singola riga lunghissima non deve superare il limite:
            // prima veniva copiata intera (anche centinaia di MB).
            let remaining = limit.saturating_sub(size);
            if remaining > 1 {
                let keep = line.len().min(remaining - 1);
                lines.push(&line[..keep]);
                size += keep + 1;
            }
        }
        pos = end + 1;
    }
    let mut out = Vec::with_capacity(size.min(limit + 1));
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(line);
    }
    out
}

/// Heuristic for search/replace: skip binary files, keep UTF-16/32 text.
pub fn looks_binary(raw: &[u8]) -> bool {
    let sample = &raw[..raw.len().min(4096)];
    if !sample.contains(&0) {
        return false;
    }
    if detect_bom(sample).is_some() {
        return false;
    }
    detect_bomless_unicode(sample).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_detection_prefers_longest_signature() {
        assert_eq!(detect_bom(b"\xff\xfe\x00\x00x"), Some(("UTF-32-LE", 4)));
        assert_eq!(detect_bom(b"\xff\xfex"), Some(("UTF-16-LE", 2)));
        assert_eq!(detect_bom(b"\xef\xbb\xbfx"), Some(("UTF-8-SIG", 3)));
        assert_eq!(detect_bom(b"plain"), None);
    }

    #[test]
    fn bomless_utf16_is_recognised() {
        let text = "hello world, this is a test of utf-16 without a bom. ";
        let le: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let be: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
        assert_eq!(detect_bomless_unicode(&le), Some("UTF-16-LE"));
        assert_eq!(detect_bomless_unicode(&be), Some("UTF-16-BE"));
        assert_eq!(detect_bomless_unicode(b"plain ascii"), None);
    }

    #[test]
    fn sample_keeps_only_non_ascii_lines() {
        let raw = b"ascii\ncitt\xc3\xa0\nmore ascii\n";
        assert_eq!(encoding_sample(raw, 8192), b"citt\xc3\xa0");
        assert_eq!(encoding_sample(b"ascii only", 4), b"asci");
        assert_eq!(encoding_sample(b"ascii only", 8192), b"ascii only");
    }

    #[test]
    fn binary_check_keeps_text() {
        assert!(!looks_binary(b"plain text"));
        assert!(looks_binary(b"PK\x03\x04\x00\x00\x00\x00"));
        assert!(!looks_binary("\u{feff}text".as_bytes()));
    }
}

/// Predominant line ending of a text, like `LineEnding.detect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
    Cr,
}

impl LineEnding {
    pub fn name(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
            Self::Cr => "CR",
        }
    }
}

/// Choose the predominant line ending; ties prefer CRLF, then LF.
pub fn detect_line_ending(text: &str) -> LineEnding {
    // Un solo passaggio sui byte (prima tre scanner completi del testo).
    let bytes = text.as_bytes();
    let (mut crlf, mut cr, mut lf) = (0usize, 0usize, 0usize);
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' if bytes.get(index + 1) == Some(&b'\n') => {
                crlf += 1;
                index += 2;
                continue;
            }
            b'\r' => cr += 1,
            b'\n' => lf += 1,
            _ => {}
        }
        index += 1;
    }
    if crlf == 0 && cr == 0 && lf == 0 {
        return LineEnding::Lf;
    }
    if crlf >= cr && crlf >= lf {
        return LineEnding::CrLf;
    }
    if cr > lf {
        return LineEnding::Cr;
    }
    LineEnding::Lf
}

#[cfg(test)]
mod line_ending_tests {
    use super::*;

    #[test]
    fn predominant_ending_is_chosen() {
        assert_eq!(detect_line_ending(""), LineEnding::Lf);
        assert_eq!(detect_line_ending("a\nb\n"), LineEnding::Lf);
        assert_eq!(detect_line_ending("a\r\nb\r\n"), LineEnding::CrLf);
        assert_eq!(detect_line_ending("a\rb\r"), LineEnding::Cr);
        assert_eq!(detect_line_ending("a\r\nb\n\n"), LineEnding::Lf);
        assert_eq!(detect_line_ending("a\r\nb\r"), LineEnding::CrLf);
    }
}
