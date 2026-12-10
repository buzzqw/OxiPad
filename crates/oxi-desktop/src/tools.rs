//! Utilità del menu Strumenti (conversioni, statistiche, testi segnaposto).
//!
//! Funzioni pure e testabili; il desktop si limita a mostrare il risultato o a
//! inserirlo nel documento.

use oxi_regex::python_compat::{Flags, find_all};
use std::path::Path;

/// Converte testo applicando `op`; `None` se l'input non è valido.
pub type Conversion = fn(&str) -> Result<String, String>;

/// Operazioni di «Converti testo…» nell'ordine del dialogo.
pub const CONVERSIONS: &[(&str, Conversion)] = &[
    ("ROT13", rot13),
    ("URL encode", url_encode),
    ("URL decode", url_decode),
    ("Base64 encode", base64_encode),
    ("Base64 decode", base64_decode),
    ("HTML escape", html_escape),
    ("HTML unescape", html_unescape),
    ("Hex encode", hex_encode),
    ("Hex decode", hex_decode),
];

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
    if !clean.len().is_multiple_of(2) {
        return Err("numero di cifre esadecimali dispari".to_string());
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for index in (0..clean.len()).step_by(2) {
        out.push(
            u8::from_str_radix(&clean[index..index + 2], 16)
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

#[must_use]
pub fn number_report(text: &str) -> Option<String> {
    let value = parse_integer(text)?;
    let dec = value.to_string();
    let hex = if value < 0 {
        format!("-0x{:x}", value.unsigned_abs())
    } else {
        format!("0x{value:x}")
    };
    let oct = if value < 0 {
        format!("-0o{:o}", value.unsigned_abs())
    } else {
        format!("0o{value:o}")
    };
    let bin = if value < 0 {
        format!("-0b{:b}", value.unsigned_abs())
    } else {
        format!("0b{value:b}")
    };
    Some(format!(
        "Decimale: {dec}\nEsadecimale: {hex}\nOttale: {oct}\nBinario: {bin}\nCarattere: {}",
        char::from_u32(u32::try_from(value).ok()?)
            .map_or_else(|| "—".to_string(), |c| format!("{c:?}"))
    ))
}

/// Estrae i numeri come `extract_numbers` di NotePadPQ (virgola decimale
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

#[must_use]
pub fn column_stats(text: &str) -> String {
    let numbers = extract_numbers(text);
    if numbers.is_empty() {
        return "Nessun numero nel testo.\n".to_string();
    }
    let n = numbers.len();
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
    let mode = counts
        .iter()
        .filter(|(_, count)| **count == max_freq)
        .map(|(value, _)| {
            value
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        })
        .take(3)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Numeri: {n}\nSomma: {total:.6}\nMedia: {mean:.6}\nMediana: {median:.6}\nModa: {mode}\nMinimo: {min:.6}\nMassimo: {max:.6}\nIntervallo: {:.6}\nDeviazione standard: {std_dev:.6}\nVarianza: {variance:.6}\n",
        max - min
    )
}

/// Tester regex: prime 50 corrispondenze con riga e colonna (1-based).
/// Analizza un colore come `#RGB`, `#RRGGBB`, nome CSS o
/// `rgb(r, g, b)` (percentuali incluse), come `QColor` upstream.
#[must_use]
pub fn parse_color_input(input: &str) -> Option<(u8, u8, u8)> {
    let text = input.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let channels = |pair: &str| u8::from_str_radix(pair, 16).ok();
        return match hex.len() {
            3 => {
                let mut parts = [0u8; 3];
                for (index, ch) in hex.chars().enumerate() {
                    parts[index] = channels(&ch.to_string().repeat(2))?;
                }
                Some((parts[0], parts[1], parts[2]))
            }
            6 => {
                let red = channels(&hex[0..2])?;
                let green = channels(&hex[2..4])?;
                let blue = channels(&hex[4..6])?;
                Some((red, green, blue))
            }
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

pub fn regex_report(pattern: &str, text: &str) -> Result<String, String> {
    if pattern.is_empty() {
        return Err("espressione vuota".to_string());
    }
    let matches = find_all(pattern, text, Flags::default()).map_err(|error| error.to_string())?;
    if matches.is_empty() {
        return Ok("Nessuna corrispondenza.\n".to_string());
    }
    let mut out = format!("{} corrispondenze:\n", matches.len());
    for (index, found) in matches.iter().take(50).enumerate() {
        let before = &text[..found.start];
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(1, |s| s.chars().count() + 1);
        let mut snippet: String = text[found.start..found.end].chars().take(60).collect();
        if snippet.len() < found.end - found.start {
            snippet.push('…');
        }
        out.push_str(&format!(
            "{}. riga {line}, colonna {column}: {snippet:?}\n",
            index + 1
        ));
    }
    if matches.len() > 50 {
        out.push_str("…\n");
    }
    Ok(out)
}

/// Frequenza delle parole (top 50), come `action_word_frequency` di NotePadPQ.
#[must_use]
pub fn word_frequency(text: &str) -> String {
    let mut words = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || c == '\'' {
            current.push(c);
        } else if !current.is_empty() {
            words.push(current.to_lowercase());
            current.clear();
        }
    }
    if !current.is_empty() {
        words.push(current.to_lowercase());
    }
    if words.is_empty() {
        return "Nessuna parola trovata.\n".to_string();
    }
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for word in &words {
        *counts.entry(word.clone()).or_insert(0) += 1;
    }
    let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut out = format!(
        "Parole totali: {}  —  Uniche: {}\n\n",
        words.len(),
        entries.len()
    );
    for (word, count) in entries.iter().take(50) {
        out.push_str(&format!("{count:>5}  {word}\n"));
    }
    out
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
/// documenti Markdown (come NotePadPQ); gli altri file la conservano.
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
/// `note.md`, come nel resolver di NotePadPQ.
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
    let lines: Vec<&str> = text.split('\n').collect();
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
    Some(out.join("\n"))
}

fn table_rows(text: &str) -> Option<Vec<Vec<String>>> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            continue;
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
            continue;
        };
        if cells.len() >= 2 {
            rows.push(cells);
        }
    }
    (!rows.is_empty()).then_some(rows)
}

/// Converte una tabella ASCII/Markdown/CSV in una tabella Markdown.
#[must_use]
pub fn table_to_markdown(text: &str) -> Option<String> {
    let rows = table_rows(text)?;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let mut cells = row.clone();
        cells.resize(columns, String::new());
        out.push(format!("| {} |", cells.join(" | ")));
        if index == 0 {
            out.push(format!("| {} |", vec!["---"; columns].join(" | ")));
        }
    }
    Some(out.join("\n"))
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
    let rows = table_rows(text)?;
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
    Some(out.join("\n"))
}

/// Spezza in righe di al massimo `width` colonne, preservando i paragrafi
/// (righe vuote) e le parole.
#[must_use]
pub fn wrap_text(text: &str, width: usize) -> String {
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
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush(&mut paragraph, &mut out);
            out.push(String::new());
        } else {
            paragraph.extend(line.split_whitespace());
        }
    }
    flush(&mut paragraph, &mut out);
    out.join("\n")
}

/// Testo segnaposto in italiano, come il generatore di NotePadPQ.
#[must_use]
pub fn lorem(paragraphs: usize) -> String {
    const SENTENCES: [&str; 6] = [
        "Lorem ipsum dolor sit amet, consectetur adipiscing elit.",
        "Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.",
        "Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris.",
        "Duis aute irure dolor in reprehenderit in voluptate velit esse.",
        "Excepteur sint occaecat cupidatat non proident, sunt in culpa.",
        "Qui officia deserunt mollit anim id est laborum.",
    ];
    let mut out = String::new();
    for paragraph in 0..paragraphs.max(1) {
        if paragraph > 0 {
            out.push_str("\n\n");
        }
        for sentence in 0..5 {
            let index = (paragraph * 5 + sentence) % SENTENCES.len();
            out.push_str(SENTENCES[index]);
            out.push(' ');
        }
        out.pop();
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_round_trip() {
        let text = "Ciao, mondo & caffè 🌍";
        for (encode, decode) in [
            (url_encode as Conversion, url_decode as Conversion),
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
        let report = number_report("255").unwrap();
        assert!(report.contains("Esadecimale: 0xff"));
        assert!(report.contains("Binario: 0b11111111"));
    }

    #[test]
    fn numbers_and_stats() {
        assert_eq!(extract_numbers("3,25 e 2.5e2"), vec![3.25, 250.0]);
        let report = column_stats("1\n2\n3\n");
        assert!(report.contains("Numeri: 3"));
        assert!(report.contains("Media: 2.000000"));
        assert!(report.contains("Mediana: 2.000000"));
    }

    #[test]
    fn regex_lists_matches() {
        let report = regex_report(r"\bfoo\b", "foo bar\nfoo").unwrap();
        assert!(report.contains("2 corrispondenze"));
        assert!(report.contains("riga 1, colonna 1"));
        assert!(report.contains("riga 2, colonna 1"));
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
    fn wraps_at_word_boundaries() {
        assert_eq!(wrap_text("uno due tre quattro", 9), "uno due\ntre\nquattro");
    }
}
