//! Utilità del menu Strumenti (conversioni, statistiche, testi segnaposto).
//!
//! Funzioni pure e testabili; il desktop si limita a mostrare il risultato o a
//! inserirlo nel documento.

use oxi_regex::python_compat::{CompiledRegex, Flags, RegexError, find_all, sub};
use std::path::Path;

pub fn rot13(text: &str) -> Result<String, String> {
    Ok(text
        .chars()
        .map(|c| match c {
            'a'..='z' => char::from(b'a' + (c as u8 - b'a' + 13) % 26),
            'A'..='Z' => char::from(b'A' + (c as u8 - b'A' + 13) % 26),
            _ => c,
        })
        .collect())
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~')
}

pub fn url_encode(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if is_unreserved(byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(out)
}

pub fn url_decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).map_err(|error| format!("UTF-8 non valido: {error}"))
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(char::from(BASE64[(n >> 18) as usize & 63]));
        out.push(char::from(BASE64[(n >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 {
            char::from(BASE64[(n >> 6) as usize & 63])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(BASE64[n as usize & 63])
        } else {
            '='
        });
    }
    Ok(out)
}

pub fn base64_decode(text: &str) -> Result<String, String> {
    let clean: Vec<u8> = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace() && *byte != b'=')
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in clean {
        let value = BASE64
            .iter()
            .position(|candidate| *candidate == byte)
            .ok_or_else(|| format!("carattere Base64 non valido: {}", char::from(byte)))?;
        buffer = (buffer << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xFF) as u8);
        }
    }
    String::from_utf8(out).map_err(|error| format!("UTF-8 non valido: {error}"))
}

pub fn html_escape(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    Ok(out)
}

pub fn html_unescape(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        let tail = &rest[index..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            return Ok(out);
        };
        let entity = &tail[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

pub fn hex_encode(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        out.push_str(&format!("{byte:02x}"));
    }
    Ok(out)
}

pub fn hex_decode(text: &str) -> Result<String, String> {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if !clean.is_ascii() {
        return Err("esadecimale non valido: carattere non ASCII".to_string());
    }
    if !clean.len().is_multiple_of(2) {
        return Err("numero di cifre esadecimali dispari".to_string());
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for pair in clean.as_bytes().as_chunks::<2>().0 {
        let pair = std::str::from_utf8(pair).expect("ASCII filtrato");
        out.push(
            u8::from_str_radix(pair, 16)
                .map_err(|error| format!("esadecimale non valido: {error}"))?,
        );
    }
    String::from_utf8(out).map_err(|error| format!("UTF-8 non valido: {error}"))
}

/// Interpreta un intero decimale, esadecimale (`0x`), ottale (`0o`) o binario
/// (`0b`), con `_` come separatore e segno opzionale.
pub fn parse_integer(text: &str) -> Option<i128> {
    let cleaned = text.trim().replace('_', "");
    let (negative, body) = match cleaned.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, cleaned.strip_prefix('+').unwrap_or(&cleaned)),
    };
    let (radix, digits) =
        if let Some(rest) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
            (16, rest)
        } else if let Some(rest) = body.strip_prefix("0o").or_else(|| body.strip_prefix("0O")) {
            (8, rest)
        } else if let Some(rest) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
            (2, rest)
        } else {
            (10, body)
        };
    let value = i128::from_str_radix(digits, radix).ok()?;
    Some(if negative { -value } else { value })
}

/// I quattro campi del convertitore numerico (dec, esadecimale, binario,
/// ottale) senza prefisso, come il dialogo upstream.
#[must_use]
pub fn number_fields(value: i128) -> [String; 4] {
    let unsigned = value.unsigned_abs();
    let dec = value.to_string();
    let hex = if value < 0 {
        format!("-{unsigned:X}")
    } else {
        format!("{unsigned:X}")
    };
    let bin = if value < 0 {
        format!("-{unsigned:b}")
    } else {
        format!("{unsigned:b}")
    };
    let oct = if value < 0 {
        format!("-{unsigned:o}")
    } else {
        format!("{unsigned:o}")
    };
    [dec, hex, bin, oct]
}

/// Interpreta il contenuto di un campo del convertitore nella base `radix`
/// (2, 8, 10, 16); accetta un segno e, per comodità, il prefisso `0x/0o/0b`.
#[must_use]
pub fn parse_number_base(text: &str, radix: u32) -> Option<i128> {
    let cleaned = text.trim().replace('_', "");
    if cleaned.is_empty() {
        return None;
    }
    let (negative, body) = match cleaned.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, cleaned.strip_prefix('+').unwrap_or(&cleaned)),
    };
    let body = match radix {
        16 => body
            .strip_prefix("0x")
            .or_else(|| body.strip_prefix("0X"))
            .unwrap_or(body),
        8 => body
            .strip_prefix("0o")
            .or_else(|| body.strip_prefix("0O"))
            .unwrap_or(body),
        2 => body
            .strip_prefix("0b")
            .or_else(|| body.strip_prefix("0B"))
            .unwrap_or(body),
        _ => body,
    };
    let magnitude = u128::from_str_radix(body, radix).ok()?;
    if negative {
        if magnitude == i128::MAX as u128 + 1 {
            Some(i128::MIN)
        } else {
            i128::try_from(magnitude).ok().map(|value| -value)
        }
    } else {
        i128::try_from(magnitude).ok()
    }
}

/// Estrae i numeri come `extract_numbers` dell'upstream (virgola decimale
/// italiana compresa).
#[must_use]
pub fn extract_numbers(text: &str) -> Vec<f64> {
    // `3,14` → `3.14`, ma `1,000` resta un separatore di migliaia.
    let mut normalized = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    for (index, c) in chars.iter().copied().enumerate() {
        if c == ','
            && index > 0
            && index + 1 < chars.len()
            && chars[index - 1].is_ascii_digit()
            && chars[index + 1].is_ascii_digit()
        {
            normalized.push('.');
        } else {
            normalized.push(c);
        }
    }
    let pattern = r"[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?";
    find_all(pattern, &normalized, Flags::default())
        .map(|matches| {
            matches
                .into_iter()
                .filter_map(|found| normalized[found.start..found.end].parse::<f64>().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Statistiche di colonna pronte per la tabella del dialogo upstream.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnStats {
    pub numbers: usize,
    pub rows: Vec<(String, String)>,
}

/// Calcola le statistiche come `ui/column_stats.py` (le stesse dieci voci,
/// nello stesso ordine).
#[must_use]
pub fn column_stats(text: &str) -> ColumnStats {
    let numbers = extract_numbers(text);
    let n = numbers.len();
    if numbers.is_empty() {
        return ColumnStats {
            numbers: 0,
            rows: Vec::new(),
        };
    }
    let total: f64 = numbers.iter().sum();
    let mean = total / n as f64;
    let mut sorted = numbers.clone();
    sorted.sort_by(f64::total_cmp);
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    let min = sorted[0];
    let max = sorted[n - 1];
    let variance = numbers.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
    let std_dev = variance.sqrt();
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for value in &numbers {
        *counts.entry(format!("{value:.6}")).or_insert(0) += 1;
    }
    let max_freq = counts.values().copied().max().unwrap_or(0);
    let modes: Vec<String> = counts
        .iter()
        .filter(|(_, count)| **count == max_freq)
        .map(|(value, _)| {
            value
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        })
        .collect();
    let mut mode = modes.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if modes.len() > 3 {
        mode.push('…');
    }
    ColumnStats {
        numbers: n,
        rows: vec![
            ("Conteggio".to_string(), format_thousands(n)),
            ("Somma".to_string(), format_sig(total, 6)),
            ("Media".to_string(), format_sig(mean, 6)),
            ("Mediana".to_string(), format_sig(median, 6)),
            ("Moda".to_string(), mode),
            ("Minimo".to_string(), format_sig(min, 6)),
            ("Massimo".to_string(), format_sig(max, 6)),
            ("Range".to_string(), format_sig(max - min, 6)),
            ("Deviazione standard".to_string(), format_sig(std_dev, 6)),
            ("Varianza".to_string(), format_sig(variance, 6)),
        ],
    }
}

/// `f"{value:.6g}"` di Python, senza notazione esponenziale esasperata.
fn format_sig(value: f64, digits: i32) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let exponent = value.abs().log10().floor() as i32;
    let decimals = (digits - 1 - exponent).max(0) as usize;
    let text = format!("{value:.decimals$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let text = if text == "-0" { "0" } else { text };
    text.to_string()
}

fn format_thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

impl ColumnStats {
    /// Testo copiabile negli appunti (una voce per riga).
    #[must_use]
    pub fn to_clipboard_text(&self) -> String {
        self.rows
            .iter()
            .map(|(label, value)| format!("{label}: {value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Tester regex: prime 50 corrispondenze con riga e colonna (1-based).
/// Analizza un colore come `#RGB`, `#RRGGBB`, nome CSS o
/// `rgb(r, g, b)` (percentuali incluse), come `QColor` upstream.
#[must_use]
pub fn parse_color_input(input: &str) -> Option<(u8, u8, u8)> {
    let text = input.trim();
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        let digit = |byte: u8| (byte as char).to_digit(16).map(|d| d as u8);
        let bytes = hex.as_bytes();
        return match bytes.len() {
            3 => Some((
                digit(bytes[0])? * 17,
                digit(bytes[1])? * 17,
                digit(bytes[2])? * 17,
            )),
            6 => Some((
                digit(bytes[0])? * 16 + digit(bytes[1])?,
                digit(bytes[2])? * 16 + digit(bytes[3])?,
                digit(bytes[4])? * 16 + digit(bytes[5])?,
            )),
            _ => None,
        };
    }
    if let Some(inner) = text
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() != 3 {
            return None;
        }
        let mut rgb = [0u8; 3];
        for (index, part) in parts.iter().enumerate() {
            let part = part.trim();
            rgb[index] = if let Some(percent) = part.strip_suffix('%') {
                let value: f32 = percent.trim().parse().ok()?;
                (value.clamp(0.0, 100.0) / 100.0 * 255.0).round() as u8
            } else {
                part.parse::<u8>().ok()?
            };
        }
        return Some((rgb[0], rgb[1], rgb[2]));
    }
    crate::css_colors::hex_for_name(text).map(|rgb| (rgb[0], rgb[1], rgb[2]))
}

/// `hsl(h, s%, l%)` per un colore sRGB (arrotondamenti come Qt).
#[must_use]
pub fn hsl_string(r: u8, g: u8, b: u8) -> String {
    let (r, g, b) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    let lightness = (max + min) / 2.0;
    let saturation = if chroma == 0.0 {
        0.0
    } else {
        chroma / (1.0 - (2.0 * lightness - 1.0).abs())
    };
    let hue = if chroma == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / chroma) % 6.0)
    } else if max == g {
        60.0 * (((b - r) / chroma) + 2.0)
    } else {
        60.0 * (((r - g) / chroma) + 4.0)
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    format!(
        "hsl({}, {}%, {}%)",
        hue.round() as u32,
        (saturation * 100.0).round() as u32,
        (lightness * 100.0).round() as u32
    )
}

/// `rgb(r%, g%, b%)` per un colore sRGB.
#[must_use]
pub fn rgb_percent_string(r: u8, g: u8, b: u8) -> String {
    let percent = |channel: u8| (f32::from(channel) / 255.0 * 100.0).round() as u32;
    format!("rgb({}%, {}%, {}%)", percent(r), percent(g), percent(b))
}

/// Flag del tester regex: i quattro checkbox del dialogo upstream
/// (`regex_tester.py`: `re.IGNORECASE`, `MULTILINE`, `DOTALL`, `VERBOSE`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegexTestFlags {
    pub ignore_case: bool,
    pub multiline: bool,
    pub dot_all: bool,
    pub verbose: bool,
}

impl RegexTestFlags {
    fn engine(self) -> Flags {
        Flags {
            case_insensitive: self.ignore_case,
            multiline: self.multiline,
            dot_all: self.dot_all,
            verbose: self.verbose,
        }
    }
}

/// Gruppo catturato di un match; `None` = gruppo non partecipante
/// (Python `m.group(n) is None`, mostrato come «None»).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexGroupRow {
    pub index: usize,
    pub text: Option<String>,
}

/// Un match del tester, con offset in **caratteri** come Python.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexMatchRow {
    /// Testo del match troncato a 80 caratteri (come l'oracle).
    pub text: String,
    pub start: usize,
    pub end: usize,
    /// Gruppi 1..=ultimo gruppo partecipante.
    pub groups: Vec<RegexGroupRow>,
}

/// Tetto del testo analizzato e dei match elencati: incollare un documento
/// intero non deve bloccare la UI a ogni tasto (il dialogo upstream
/// riduceva il campione esterno a 10.000 caratteri).
pub const REGEX_TEST_MAX_CHARS: usize = 200_000;
pub const REGEX_TEST_MAX_MATCHES: usize = 1_000;

/// Esito del tester regex; gli errori sono già presentati all'utente.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegexTestReport {
    pub error: Option<String>,
    pub matches: Vec<RegexMatchRow>,
    /// Il testo di prova è stato troncato a [`REGEX_TEST_MAX_CHARS`].
    pub truncated: bool,
    /// Sono stati elencati solo i primi [`REGEX_TEST_MAX_MATCHES`] match.
    pub limited_matches: bool,
    /// Risultato della sostituzione, calcolato solo con template non vuoto
    /// e almeno un match (come l'oracle).
    pub replacement: Option<Result<String, String>>,
}

impl RegexTestReport {
    /// Etichetta del conteggio con le stesse forme dell'oracle.
    #[must_use]
    pub fn count_label(&self) -> String {
        match self.matches.len() {
            0 => "0 match trovati".to_string(),
            1 => "1 match trovato".to_string(),
            n if self.limited_matches => format!("{n}+ match trovati"),
            n => format!("{n} match trovati"),
        }
    }
}

fn regex_error_text(error: &RegexError) -> String {
    match error {
        RegexError::Unsupported(construct) => {
            format!("costrutto non supportato: {construct}")
        }
        RegexError::Invalid(message) => format!("espressione non valida: {message}"),
        RegexError::MissingGroup(group) => format!("gruppo inesistente: {group}"),
    }
}

/// Tester espressioni regolari come `ui/regex_tester.py`: guardia ReDoS,
/// flag, elenco match con offset/gruppi e anteprima sostituzione.
#[must_use]
pub fn regex_test(
    pattern: &str,
    replacement: &str,
    text: &str,
    flags: RegexTestFlags,
) -> RegexTestReport {
    if pattern.is_empty() {
        return RegexTestReport::default();
    }
    if let Some(unsafe_pattern) = oxi_regex::has_catastrophic_backtracking(pattern).then(|| {
        "Pattern regex potenzialmente catastrofico: evita quantificatori annidati come (a+)+ o (.*)*."
            .to_string()
    }) {
        return RegexTestReport {
            error: Some(format!("⚠ {unsafe_pattern}")),
            ..RegexTestReport::default()
        };
    }
    // Campione limitato: l'offset in caratteri si calcola in un solo passo.
    let mut cut = text.len();
    for (seen, (index, _)) in text.char_indices().enumerate() {
        if seen == REGEX_TEST_MAX_CHARS {
            cut = index;
            break;
        }
    }
    let truncated = cut < text.len();
    let sample = &text[..cut];

    let engine = flags.engine();
    let compiled = match CompiledRegex::new(pattern, engine) {
        Ok(compiled) => compiled,
        Err(error) => {
            return RegexTestReport {
                error: Some(format!("⚠ {}", regex_error_text(&error))),
                ..RegexTestReport::default()
            };
        }
    };
    let mut rows: Vec<RegexMatchRow> = Vec::new();
    let mut limited_matches = false;
    let mut pos = 0usize;
    let mut byte_cursor = 0usize;
    let mut char_cursor = 0usize;
    loop {
        let spans = match compiled.captures_at(sample, pos) {
            Ok(Some(spans)) => spans,
            Ok(None) => break,
            Err(error) => {
                return RegexTestReport {
                    error: Some(format!("⚠ {}", regex_error_text(&error))),
                    ..RegexTestReport::default()
                };
            }
        };
        let (start, end) = spans[0].expect("group 0 always participates");
        char_cursor += sample[byte_cursor..start].chars().count();
        let start_char = char_cursor;
        let end_char = start_char + sample[start..end].chars().count();
        byte_cursor = start;
        let last_group = spans.iter().rposition(Option::is_some).unwrap_or(0);
        let groups = (1..=last_group)
            .map(|index| RegexGroupRow {
                index,
                text: spans
                    .get(index)
                    .copied()
                    .flatten()
                    .map(|(group_start, group_end)| sample[group_start..group_end].to_string()),
            })
            .collect();
        rows.push(RegexMatchRow {
            text: sample[start..end].chars().take(80).collect(),
            start: start_char,
            end: end_char,
            groups,
        });
        if rows.len() >= REGEX_TEST_MAX_MATCHES {
            limited_matches = true;
            break;
        }
        if end > start {
            pos = end;
        } else if end >= sample.len() {
            break;
        } else {
            // Match vuoto: Python avanza di un carattere e lo riporta.
            pos = end + sample[end..].chars().next().map_or(1, char::len_utf8);
        }
    }
    let replacement = if replacement.is_empty() || rows.is_empty() {
        None
    } else {
        Some(match sub(pattern, replacement, sample, engine) {
            Ok(result) => Ok(result.text),
            Err(error) => Err(format!("Errore sostituzione: {}", regex_error_text(&error))),
        })
    };
    RegexTestReport {
        error: None,
        matches: rows,
        truncated,
        limited_matches,
        replacement,
    }
}

/// Titolo e livello di un'intestazione Markdown.
struct Heading {
    level: usize,
    title: String,
    slug: String,
}

fn strip_inline_markdown(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '`' || c == '*' || c == '_' || c == '~' {
            continue;
        }
        if c == '[' {
            let mut label = String::new();
            let mut closed = false;
            for inner in chars.by_ref() {
                if inner == ']' {
                    closed = true;
                    break;
                }
                label.push(inner);
            }
            if closed {
                out.push_str(label.trim_start_matches('!'));
                if chars.peek() == Some(&'(') {
                    for inner in chars.by_ref() {
                        if inner == ')' {
                            break;
                        }
                    }
                }
                continue;
            }
        }
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn slugify(title: &str) -> String {
    let mut out = String::new();
    for c in strip_inline_markdown(title).to_lowercase().chars() {
        if c.is_alphanumeric() || c == '-' || c.is_whitespace() {
            out.push(if c.is_whitespace() { '-' } else { c });
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "section".to_string()
    } else {
        trimmed
    }
}

fn headings(text: &str) -> Vec<Heading> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut used: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut fence: Option<char> = None;
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker = trimmed.chars().next().unwrap_or('`');
            match fence {
                None => fence = Some(marker),
                Some(open) if open == marker => fence = None,
                _ => {}
            }
            index += 1;
            continue;
        }
        if fence.is_some() {
            index += 1;
            continue;
        }
        let mut level = trimmed.chars().take_while(|c| *c == '#').count();
        let mut title = String::new();
        if (1..=6).contains(&level) && trimmed.chars().nth(level) == Some(' ') {
            title = trimmed[level..]
                .trim()
                .trim_end_matches('#')
                .trim()
                .to_string();
        } else if !trimmed.is_empty()
            && index + 1 < lines.len()
            && (lines[index + 1].trim_start().starts_with("===")
                || lines[index + 1].trim_start().starts_with("---"))
            && !trimmed.starts_with("- ")
            && !trimmed.starts_with("* ")
            && !trimmed.starts_with("+ ")
            && !trimmed.starts_with('>')
        {
            level = if lines[index + 1].trim_start().starts_with('=') {
                1
            } else {
                2
            };
            title = trimmed.to_string();
            index += 1;
        }
        if !title.is_empty() {
            level = level.max(1);
            let base = slugify(&title);
            let count = used.get(&base).copied().unwrap_or(0);
            used.insert(base.clone(), count + 1);
            let slug = if count == 0 {
                base
            } else {
                format!("{base}-{count}")
            };
            out.push(Heading { level, title, slug });
        }
        index += 1;
    }
    out
}

/// Inserisce o aggiorna il blocco `<!-- TOC --> … <!-- /TOC -->`.
#[must_use]
pub fn markdown_toc(text: &str, cursor: usize) -> crate::textops::Edit {
    let all = headings(text);
    let found: Vec<&Heading> = all.iter().filter(|h| h.level <= 3).collect();
    let min = found.iter().map(|h| h.level).min().unwrap_or(1);
    let toc = found
        .iter()
        .map(|h| {
            format!(
                "{}- [{}](#{})",
                "  ".repeat(h.level.saturating_sub(min)),
                h.title,
                h.slug
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let block = format!("<!-- TOC -->\n{toc}\n<!-- /TOC -->");
    if let Some(start) = text.find("<!-- TOC -->")
        && let Some(relative) = text[start..].find("<!-- /TOC -->")
    {
        let end = start + relative + "<!-- /TOC -->".len();
        return crate::textops::Edit {
            start,
            end,
            text: block,
            selection: (start, start),
        };
    }
    let position = cursor.min(text.len());
    let mut inserted = String::new();
    if position > 0 && !text[..position].ends_with('\n') {
        inserted.push('\n');
    }
    inserted.push_str(&block);
    if position == text.len() || !text[position..].starts_with('\n') {
        inserted.push('\n');
    }
    let caret = position + inserted.len();
    crate::textops::Edit {
        start: position,
        end: position,
        text: inserted,
        selection: (caret, caret),
    }
}

/// Percorso di un wikilink relativo a `base`, senza estensione solo per i
/// documenti Markdown (come l'upstream); gli altri file la conservano.
#[must_use]
pub fn wikilink_target(path: &Path, base: &Path) -> String {
    let mut relative = path
        .strip_prefix(base)
        .map_or_else(|_| path.to_path_buf(), Path::to_path_buf);
    let markdown = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        });
    if markdown {
        relative.set_extension("");
    }
    let target = relative.to_string_lossy().replace('\\', "/");
    if target.is_empty() {
        path.display().to_string()
    } else {
        target
    }
}

/// Testo inserito da «Inserisci wikilink Markdown…».
#[must_use]
pub fn wikilink_snippet(path: &Path, base: &Path, selected: &str) -> String {
    let target = wikilink_target(path, base);
    let label = selected.trim();
    if label.is_empty() {
        format!("[[{target}]]")
    } else {
        format!("[[{target}|{label}]]")
    }
}

/// Vero se `text` contiene un wikilink che punta al documento con stem
/// `stem` (`[[note]]`, `[[note|alias]]`, `[[cartella/note#titolo]]`).
///
/// Il confronto è sul nome completo: `[[notebook]]` non è un backlink di
/// `note.md`, come nel resolver dell'upstream.
#[must_use]
pub fn wikilinks_to(text: &str, stem: &str) -> bool {
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            break;
        };
        let target = after[..end]
            .split('|')
            .next()
            .unwrap_or_default()
            .split('#')
            .next()
            .unwrap_or_default()
            .trim()
            .replace('\\', "/");
        if !target.is_empty() {
            let name = target.rsplit('/').next().unwrap_or(&target);
            let (file_stem, extension) = match name.rsplit_once('.') {
                Some((file_stem, extension)) if !file_stem.is_empty() => {
                    (file_stem, Some(extension))
                }
                _ => (name, None),
            };
            let markdown = extension.is_none_or(|extension| {
                extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
            });
            if markdown && file_stem == stem {
                return true;
            }
        }
        rest = &after[end + 2..];
    }
    false
}

/// Allinea le colonne di una tabella Markdown (`|`), LaTeX (`&`) o a tab.
#[must_use]
pub fn align_table(text: &str) -> Option<String> {
    let newline = if text.contains("\r\n") {
        "\r\n"
    } else if text.contains('\r') {
        "\r"
    } else {
        "\n"
    };
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let separator = if lines.iter().any(|line| line.contains('|')) {
        '|'
    } else if lines.iter().any(|line| line.contains('&')) {
        '&'
    } else if lines.iter().any(|line| line.contains('\t')) {
        '\t'
    } else {
        return None;
    };
    let mut rows: Vec<Option<(Vec<String>, bool)>> = Vec::new();
    let mut widths: Vec<usize> = Vec::new();
    for line in &lines {
        let trimmed = line.trim();
        let data = match separator {
            '|' => {
                if !trimmed.contains('|') {
                    rows.push(None);
                    continue;
                }
                let inner = trimmed.trim_start_matches('|').trim_end_matches('|');
                inner
                    .split('|')
                    .map(|cell| cell.trim().to_string())
                    .collect::<Vec<_>>()
            }
            '&' => {
                if !trimmed.contains('&') {
                    // Comandi come \hline passano intatti.
                    rows.push(None);
                    continue;
                }
                let suffix = trimmed.ends_with("\\\\");
                let body = trimmed.trim_end_matches('\\').trim_end();
                let cells = body
                    .split('&')
                    .map(|cell| cell.trim().to_string())
                    .collect::<Vec<_>>();
                rows.push(Some((cells.clone(), suffix)));
                for (index, cell) in cells.iter().enumerate() {
                    let width = cell.chars().count();
                    if widths.len() <= index {
                        widths.push(width);
                    } else {
                        widths[index] = widths[index].max(width);
                    }
                }
                continue;
            }
            _ => {
                if !trimmed.contains('\t') {
                    rows.push(None);
                    continue;
                }
                trimmed.split('\t').map(str::to_string).collect::<Vec<_>>()
            }
        };
        for (index, cell) in data.iter().enumerate() {
            let width = cell.chars().count();
            if widths.len() <= index {
                widths.push(width);
            } else {
                widths[index] = widths[index].max(width);
            }
        }
        rows.push(Some((data, false)));
    }
    if widths.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(rows.len());
    for (row, original) in rows.into_iter().zip(lines.iter()) {
        let Some((cells, latex_suffix)) = row else {
            out.push((*original).to_string());
            continue;
        };
        let is_markdown_separator = cells
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':')));
        let padded = cells
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                if is_markdown_separator {
                    "---".to_string()
                } else {
                    let width = widths.get(index).copied().unwrap_or(0);
                    format!("{cell:<width$}")
                }
            })
            .collect::<Vec<_>>();
        let line = match separator {
            '|' => format!("| {} |", padded.join(" | ")),
            '&' => {
                let body = padded.join(" & ");
                if latex_suffix {
                    format!("{body} \\\\")
                } else {
                    body
                }
            }
            _ => padded.join("\t"),
        };
        out.push(line);
    }
    Some(out.join(newline))
}

fn table_row_cells(trimmed: &str) -> Option<Vec<String>> {
    if trimmed.is_empty() {
        return None;
    }
    let cells: Vec<String> = if trimmed.contains('|') {
        trimmed
            .trim_start_matches('|')
            .trim_end_matches('|')
            .split('|')
            .map(|cell| cell.trim().to_string())
            .collect()
    } else if trimmed.contains('\t') {
        trimmed
            .split('\t')
            .map(|cell| cell.trim().to_string())
            .collect()
    } else if trimmed.contains('&') {
        trimmed
            .trim_end_matches("\\\\")
            .trim()
            .split('&')
            .map(|cell| cell.trim().to_string())
            .collect()
    } else if trimmed.contains(',') {
        trimmed
            .split(',')
            .map(|cell| cell.trim().to_string())
            .collect()
    } else {
        return None;
    };
    (cells.len() >= 2).then_some(cells)
}

/// Primo blocco contiguo di righe-tabella: righe, intervallo byte
/// (dall'inizio della prima riga alla fine dell'ultima, newline incluso).
fn table_block(text: &str) -> Option<(Vec<Vec<String>>, usize, usize)> {
    let mut rows = Vec::new();
    let mut block_start: Option<usize> = None;
    let mut block_end = 0usize;
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        let start = offset;
        offset += raw.len();
        let trimmed = raw.trim_end_matches(['\n', '\r']).trim();
        if trimmed.is_empty() {
            if block_start.is_some() {
                break;
            }
            continue;
        }
        let separator = trimmed.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
            && trimmed.chars().any(|c| matches!(c, '|' | '-' | ':'));
        if separator {
            if block_start.is_some() {
                block_end = offset;
                continue;
            }
            continue;
        }
        let Some(cells) = table_row_cells(trimmed) else {
            if block_start.is_some() {
                break;
            }
            continue;
        };
        if block_start.is_none() {
            block_start = Some(start);
        }
        rows.push(cells);
        block_end = offset;
    }
    let start = block_start?;
    (!rows.is_empty()).then_some((rows, start, block_end))
}

fn compose_block(text: &str, start: usize, end: usize, replacement: &str) -> String {
    let eol = if text.contains("\r\n") {
        "\r\n"
    } else if text.contains('\r') {
        "\r"
    } else {
        "\n"
    };
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..start]);
    out.push_str(replacement);
    let suffix = &text[end..];
    if !suffix.is_empty() || text[..end].ends_with('\n') {
        out.push_str(eol);
    }
    out.push_str(suffix);
    out
}

/// Converte una tabella ASCII/Markdown/CSV in una tabella Markdown.
#[must_use]
pub fn table_to_markdown(text: &str) -> Option<String> {
    let (rows, start, end) = table_block(text)?;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let mut cells = row.clone();
        cells.resize(columns, String::new());
        out.push(format!("| {} |", cells.join(" | ")));
        if index == 0 {
            out.push(format!("| {} |", vec!["---"; columns].join(" | ")));
        }
    }
    Some(compose_block(text, start, end, &out.join(eol)))
}

fn latex_escape(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    for c in cell.chars() {
        match c {
            '&' => out.push_str("\\&"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            '#' => out.push_str("\\#"),
            '$' => out.push_str("\\$"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '^' => out.push_str("\\^{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            _ => out.push(c),
        }
    }
    out
}

/// Converte una tabella ASCII/Markdown/CSV in `tabularx`.
#[must_use]
pub fn table_to_latex(text: &str) -> Option<String> {
    let (rows, start, end) = table_block(text)?;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let numeric = (0..columns).map(|index| {
        if index == 0 {
            return false;
        }
        let values = rows
            .iter()
            .skip(1)
            .map(|row| row.get(index).map_or("", String::as_str).trim());
        let mut seen = false;
        for value in values {
            if value.is_empty() {
                continue;
            }
            seen = true;
            if value.parse::<f64>().is_err() {
                return false;
            }
        }
        seen
    });
    let spec: String = numeric
        .map(|is_numeric| if is_numeric { 'r' } else { 'l' })
        .collect();
    let mut out = vec![
        format!("\\begin{{tabularx}}{{\\linewidth}}{{{spec}}}"),
        "\\toprule".to_string(),
    ];
    for (index, row) in rows.iter().enumerate() {
        let mut cells = row.clone();
        cells.resize(columns, String::new());
        out.push(
            cells
                .iter()
                .map(|cell| latex_escape(cell))
                .collect::<Vec<_>>()
                .join(" & ")
                + " \\\\",
        );
        if index == 0 {
            out.push("\\midrule".to_string());
        }
    }
    out.push("\\bottomrule".to_string());
    out.push("\\end{tabularx}".to_string());
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    Some(compose_block(text, start, end, &out.join(eol)))
}

/// Spezza in righe di al massimo `width` colonne, preservando i paragrafi
/// (righe vuote) e le parole.
#[must_use]
pub fn wrap_text(text: &str, width: usize) -> String {
    let newline = if text.contains("\r\n") {
        "\r\n"
    } else if text.contains('\r') {
        "\r"
    } else {
        "\n"
    };
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let width = width.max(10);
    let mut out: Vec<String> = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let flush = |paragraph: &mut Vec<&str>, out: &mut Vec<String>| {
        if paragraph.is_empty() {
            return;
        }
        let mut line = String::new();
        for word in paragraph.drain(..) {
            if line.is_empty() {
                line.push_str(word);
            } else if line.chars().count() + 1 + word.chars().count() <= width {
                line.push(' ');
                line.push_str(word);
            } else {
                out.push(std::mem::take(&mut line));
                line.push_str(word);
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
    };
    for line in normalized.split('\n') {
        if line.trim().is_empty() {
            flush(&mut paragraph, &mut out);
            out.push(String::new());
        } else {
            paragraph.extend(line.split_whitespace());
        }
    }
    flush(&mut paragraph, &mut out);
    out.join(newline)
}

/// Vocabolario di `ui/lorem_ipsum.py` (stesse parole, stessa distribuzione).
const LOREM_WORDS: &[&str] = &[
    "lorem",
    "ipsum",
    "dolor",
    "sit",
    "amet",
    "consectetur",
    "adipiscing",
    "elit",
    "sed",
    "eiusmod",
    "tempor",
    "incididunt",
    "labore",
    "dolore",
    "magna",
    "aliqua",
    "enim",
    "minim",
    "veniam",
    "quis",
    "nostrud",
    "exercitation",
    "ullamco",
    "laboris",
    "nisi",
    "aliquip",
    "commodo",
    "consequat",
    "duis",
    "aute",
    "irure",
    "reprehenderit",
    "voluptate",
    "velit",
    "esse",
    "cillum",
    "fugiat",
    "nulla",
    "pariatur",
    "excepteur",
    "sint",
    "occaecat",
    "cupidatat",
    "proident",
    "culpa",
    "officia",
    "deserunt",
    "mollit",
    "anim",
    "laborum",
    "perspiciatis",
    "unde",
    "omnis",
    "natus",
    "error",
    "voluptatem",
    "accusantium",
    "doloremque",
    "laudantium",
    "totam",
    "aperiam",
    "eaque",
    "ipsa",
    "quae",
    "illo",
    "inventore",
    "veritatis",
    "quasi",
    "architecto",
    "beatae",
    "vitae",
    "dicta",
    "explicabo",
    "nemo",
    "ipsam",
    "quia",
    "voluptas",
    "aspernatur",
    "odit",
    "fugit",
    "consequuntur",
    "magni",
    "dolores",
    "ratione",
    "sequi",
    "nesciunt",
    "neque",
    "porro",
    "quisquam",
    "adipisci",
    "numquam",
    "eius",
    "modi",
    "tempora",
    "incidunt",
    "dolorem",
    "laborum",
];

const LOREM_FIRST: &[&str] = &[
    "lorem",
    "ipsum",
    "dolor",
    "sit",
    "amet",
    "consectetur",
    "adipiscing",
    "elit",
    "sed",
    "eiusmod",
    "tempor",
    "incididunt",
    "labore",
    "dolore",
    "magna",
    "aliqua",
];

fn lorem_next(state: &mut u64) -> u64 {
    // xorshift64*: deterministico e sufficiente per il segnaposto.
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Genera testo segnaposto come `ui/lorem_ipsum.py`:
/// paragrafi, frasi per paragrafo (6–14 parole), primo paragrafo classico
/// opzionale e separatore scelto. `seed` diverso = testo diverso
/// (il pulsante «Genera» incrementa il seed).
#[must_use]
pub fn lorem_with(
    paragraphs: usize,
    sentences_per_paragraph: usize,
    classic_first: bool,
    separator: &str,
    seed: u64,
) -> String {
    let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut result: Vec<String> = Vec::with_capacity(paragraphs.max(1));
    for paragraph in 0..paragraphs.max(1) {
        let mut sentences: Vec<String> = Vec::with_capacity(sentences_per_paragraph.max(1));
        for sentence in 0..sentences_per_paragraph.max(1) {
            if classic_first && paragraph == 0 && sentence == 0 {
                let mut words = LOREM_FIRST.join(" ");
                if let Some(first) = words.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                words.push('.');
                sentences.push(words);
                continue;
            }
            let count = 6 + (lorem_next(&mut rng) % 9) as usize;
            let words: Vec<&str> = (0..count)
                .map(|_| LOREM_WORDS[(lorem_next(&mut rng) as usize) % LOREM_WORDS.len()])
                .collect();
            let mut sentence = words.join(" ");
            if let Some(first) = sentence.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            sentence.push('.');
            sentences.push(sentence);
        }
        result.push(sentences.join(" "));
    }
    result.join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_round_trip() {
        let text = "Ciao, mondo & caffè 🌍";
        for (encode, decode) in [
            (
                url_encode as fn(&str) -> Result<String, String>,
                url_decode as fn(&str) -> Result<String, String>,
            ),
            (base64_encode, base64_decode),
            (html_escape, html_unescape),
            (hex_encode, hex_decode),
        ] {
            let encoded = encode(text).unwrap();
            assert_ne!(encoded, text);
            assert_eq!(decode(&encoded).unwrap(), text);
        }
        assert_eq!(rot13("Ciao").unwrap(), "Pvnb");
        assert_eq!(rot13(&rot13("Ciao").unwrap()).unwrap(), "Ciao");
    }

    #[test]
    fn integers_and_bases() {
        assert_eq!(parse_integer("255"), Some(255));
        assert_eq!(parse_integer("0xFF"), Some(255));
        assert_eq!(parse_integer("0b1010"), Some(10));
        assert_eq!(parse_integer("0o17"), Some(15));
        assert_eq!(parse_integer("-16"), Some(-16));
    }

    #[test]
    fn numbers_and_stats() {
        assert_eq!(extract_numbers("3,25 e 2.5e2"), vec![3.25, 250.0]);
        let report = column_stats("1\n2\n3\n");
        assert_eq!(report.numbers, 3);
        let value = |label: &str| {
            report
                .rows
                .iter()
                .find(|(row, _)| row == label)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(value("Conteggio"), Some("3"));
        assert_eq!(value("Media"), Some("2"));
        assert_eq!(value("Mediana"), Some("2"));
        assert_eq!(report.to_clipboard_text().lines().count(), 10);
        assert!(column_stats("nessun numero").rows.is_empty());
    }

    #[test]
    fn lorem_generator_honours_the_dialog_options() {
        let text = lorem_with(3, 4, true, "\n\n", 7);
        assert_eq!(text.split("\n\n").count(), 3);
        assert!(text.starts_with("Lorem ipsum dolor sit amet"));
        // 4 frasi per paragrafo: 12 punti fermi in totale.
        assert_eq!(text.matches('.').count(), 12);
        // Separatore a capo singolo e nessun paragrafo classico.
        let text = lorem_with(2, 2, false, "\n", 3);
        assert_eq!(text.split('\n').count(), 2);
        assert!(!text.starts_with("Lorem ipsum"));
        assert_eq!(text.matches('.').count(), 4);
        // Seed diverso = testo diverso (il pulsante «Genera»).
        assert_ne!(
            lorem_with(1, 3, false, " ", 1),
            lorem_with(1, 3, false, " ", 2)
        );
    }

    #[test]
    fn number_converter_fields_round_trip() {
        assert_eq!(
            number_fields(255),
            [
                "255".to_string(),
                "FF".to_string(),
                "11111111".to_string(),
                "377".to_string()
            ]
        );
        assert_eq!(parse_number_base("FF", 16), Some(255));
        assert_eq!(parse_number_base("0xff", 16), Some(255));
        assert_eq!(parse_number_base("-0b101", 2), Some(-5));
        assert_eq!(parse_number_base("1_000", 10), Some(1000));
        assert_eq!(parse_number_base("", 10), None);
        assert_eq!(parse_number_base("z", 10), None);
        for value in [-1_000_000_i128, -1, 0, 42, i128::from(i64::MAX), i128::MIN] {
            let fields = number_fields(value);
            for (index, radix) in [10, 16, 2, 8].into_iter().enumerate() {
                assert_eq!(
                    parse_number_base(&fields[index], radix),
                    Some(value),
                    "campo {index} di {value}"
                );
            }
        }
    }

    #[test]
    fn regex_tester_lists_matches_groups_and_char_offsets() {
        let report = regex_test(
            r"(?P<n>\w+)@(\w+)",
            "",
            "é a@b c@d",
            RegexTestFlags::default(),
        );
        assert!(report.error.is_none());
        assert_eq!(report.count_label(), "2 match trovati");
        assert_eq!(report.matches[0].text, "a@b");
        // Offset in caratteri come Python (é conta 1, non 2 byte).
        assert_eq!((report.matches[0].start, report.matches[0].end), (2, 5));
        assert_eq!(report.matches[0].groups.len(), 2);
        assert_eq!(report.matches[0].groups[0].text.as_deref(), Some("a"));
        assert_eq!(report.matches[0].groups[1].text.as_deref(), Some("b"));
        // Un gruppo non partecipante resta nella lista (come str(m.group(n))).
        let report = regex_test("(a)|(b)", "", "b", RegexTestFlags::default());
        assert_eq!(report.matches[0].groups.len(), 2);
        assert_eq!(report.matches[0].groups[0].text, None);
        assert_eq!(report.matches[0].groups[1].text.as_deref(), Some("b"));
    }

    #[test]
    fn regex_tester_honours_the_four_flags() {
        let ignore = RegexTestFlags {
            ignore_case: true,
            ..RegexTestFlags::default()
        };
        assert_eq!(regex_test("alfa", "", "ALFA alfa", ignore).matches.len(), 2);
        assert_eq!(
            regex_test("alfa", "", "ALFA alfa", RegexTestFlags::default())
                .matches
                .len(),
            1
        );

        let multiline = RegexTestFlags {
            multiline: true,
            ..RegexTestFlags::default()
        };
        assert_eq!(regex_test("^b", "", "a\nb", multiline).matches.len(), 1);
        assert_eq!(
            regex_test("^b", "", "a\nb", RegexTestFlags::default())
                .matches
                .len(),
            0
        );

        let dot_all = RegexTestFlags {
            dot_all: true,
            ..RegexTestFlags::default()
        };
        assert_eq!(regex_test("a.b", "", "a\nb", dot_all).matches.len(), 1);
        assert_eq!(
            regex_test("a.b", "", "a\nb", RegexTestFlags::default())
                .matches
                .len(),
            0
        );

        let verbose = RegexTestFlags {
            verbose: true,
            ..RegexTestFlags::default()
        };
        // Spazi e commento ignorati: il pattern è `ab`.
        assert_eq!(
            regex_test(" a b # commento", "", "ab", verbose)
                .matches
                .len(),
            1
        );
    }

    #[test]
    fn regex_tester_reports_python_empty_matches() {
        let report = regex_test("a|", "", "a", RegexTestFlags::default());
        assert_eq!(report.matches.len(), 2);
        assert_eq!((report.matches[0].start, report.matches[0].end), (0, 1));
        assert_eq!((report.matches[1].start, report.matches[1].end), (1, 1));
        // Il campione enorme viene troncato, non analizzato per intero.
        let huge = "x".repeat(REGEX_TEST_MAX_CHARS + 10);
        let report = regex_test("x", "", &huge, RegexTestFlags::default());
        assert!(report.truncated);
        assert_eq!(report.matches.len(), REGEX_TEST_MAX_MATCHES);
        assert!(report.limited_matches);
    }

    #[test]
    fn regex_tester_previews_backreference_replacement() {
        let report = regex_test(
            r"(?P<name>\w+)-(\d+)",
            r"\g<name>:\2",
            "a-1 b-22",
            RegexTestFlags::default(),
        );
        assert_eq!(report.replacement, Some(Ok("a:1 b:22".to_string())));
        // Template vuoto: nessuna anteprima (come l'oracle).
        assert_eq!(
            regex_test("a", "", "a", RegexTestFlags::default()).replacement,
            None
        );
        // Gruppo inesistente: errore guidato, non panico.
        let report = regex_test("a", r"\9", "a", RegexTestFlags::default());
        assert!(matches!(report.replacement, Some(Err(_))));
    }

    #[test]
    fn regex_tester_reports_errors_and_guards_redos() {
        let invalid = regex_test("(", "", "x", RegexTestFlags::default());
        assert!(
            invalid
                .error
                .as_deref()
                .is_some_and(|e| e.starts_with("⚠ "))
        );
        assert!(invalid.matches.is_empty());
        let unsafe_pattern = regex_test(r"(a+)+", "", "aaa", RegexTestFlags::default());
        assert!(
            unsafe_pattern
                .error
                .as_deref()
                .is_some_and(|e| e.contains("catastrofico")),
            "{:?}",
            unsafe_pattern.error
        );
        // Pattern vuoto: dialogo pulito, nessun errore.
        let empty = regex_test("", "", "x", RegexTestFlags::default());
        assert!(empty.error.is_none() && empty.matches.is_empty());
        assert_eq!(empty.count_label(), "0 match trovati");
    }

    #[test]
    fn wikilink_targets_keep_non_markdown_extensions() {
        let base = Path::new("/tmp/progetto");
        assert_eq!(wikilink_target(&base.join("note.md"), base), "note");
        assert_eq!(wikilink_target(&base.join("note.markdown"), base), "note");
        assert_eq!(
            wikilink_target(&base.join("figure.png"), base),
            "figure.png"
        );
        assert_eq!(
            wikilink_snippet(&base.join("note.md"), base, "  Titolo  "),
            "[[note|Titolo]]"
        );
        assert_eq!(
            wikilink_snippet(&base.join("note.md"), base, ""),
            "[[note]]"
        );
    }

    #[test]
    fn backlinks_match_the_whole_wikilink_target() {
        assert!(wikilinks_to("Vedi [[note]]", "note"));
        assert!(wikilinks_to("Vedi [[note|alias]]", "note"));
        assert!(wikilinks_to("Vedi [[cartella/note#titolo]]", "note"));
        assert!(wikilinks_to("Vedi [[note.markdown]]", "note"));
        assert!(!wikilinks_to("Vedi [[notebook]]", "note"));
        assert!(!wikilinks_to("Vedi [[note-img]]", "note"));
        assert!(!wikilinks_to("Vedi [[note.png]]", "note"));
        assert!(!wikilinks_to("Vedi [[altra]]", "note"));
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;

    #[test]
    fn aligns_pipe_and_latex_tables() {
        let md = align_table("a | b\n1 | 22").unwrap();
        assert_eq!(md, "| a | b  |\n| 1 | 22 |");
        let tex = align_table("a & b \\\\\n1 & 22 \\\\").unwrap();
        assert_eq!(tex, "a & b  \\\\\n1 & 22 \\\\");
    }

    #[test]
    fn converts_to_markdown_and_latex() {
        let md = table_to_markdown("a\tb\n1\t2").unwrap();
        assert_eq!(md, "| a | b |\n| --- | --- |\n| 1 | 2 |");
        let tex = table_to_latex("a\tb\n1\t2").unwrap();
        assert!(tex.contains("\\begin{tabularx}{\\linewidth}{lr}"), "{tex}");
        assert!(tex.contains("a & b \\\\"), "{tex}");
    }

    #[test]
    fn table_conversion_preserves_surrounding_prose_and_crlf() {
        let text = "prosa prima\r\na\tb\r\n1\t2\r\nprosa dopo";
        let md = table_to_markdown(text).expect("tabella");
        assert_eq!(
            md,
            "prosa prima\r\n| a | b |\r\n| --- | --- |\r\n| 1 | 2 |\r\nprosa dopo"
        );
        let aligned = align_table("a | b\r\n1 | 22").expect("allineata");
        assert!(aligned.contains("\r\n") && !aligned.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn wraps_at_word_boundaries() {
        assert_eq!(wrap_text("uno due tre quattro", 9), "uno due\ntre\nquattro");
    }
}

#[cfg(test)]
mod panic_regression_tests {
    use super::{hex_decode, parse_color_input};

    #[test]
    fn non_ascii_hex_and_color_inputs_do_not_panic() {
        assert!(hex_decode("aéa").is_err());
        assert_eq!(parse_color_input("#aééa"), None);
        assert_eq!(parse_color_input("#ff0000"), Some((255, 0, 0)));
    }
}
