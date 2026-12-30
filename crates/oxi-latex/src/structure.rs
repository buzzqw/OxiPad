//! Section-level LaTeX refactoring, ported from `core/latex_structure.py`.
//!
//! Promote/demote shifts a sectioning command and its whole subtree by one
//! level.  Edits are expressed per line so the UI can apply them through the
//! editor's undo stack without replacing the whole document.
//!
//! The Python module mixes character offsets (regex on `str`) with line and
//! column arithmetic.  Here everything is byte-based internally, with a single
//! byte -> character conversion at the end, so the returned columns keep
//! Python's meaning.

use std::sync::OnceLock;

use fancy_regex::Regex;

use crate::mask_latex_comments;

/// Sectioning levels, from the outermost to the innermost.
pub const SECTION_LEVELS: [&str; 7] = [
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];

/// Replace `line[start_column:end_column]` with `replacement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionEdit {
    pub line: usize,
    pub start_column: usize,
    pub end_column: usize,
    pub replacement: String,
}

/// Replace a possibly multi-line selection with `replacement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionEdit {
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub replacement: String,
}

/// Wrap `selected` in `\begin{environment}` / `\end`.
pub fn wrap_with_environment(selected: &str, environment: &str, options: &str) -> String {
    let mut opening = format!("\\begin{{{environment}}}");
    if !options.is_empty() {
        opening.push_str(&format!("[{options}]"));
    }
    let body = selected.trim_end_matches('\n');
    format!("{opening}\n{body}\n\\end{{{environment}}}")
}

/// Byte offset of every character boundary (for byte -> char conversion).
fn char_boundaries(text: &str) -> Vec<usize> {
    text.char_indices().map(|(byte, _)| byte).collect()
}

/// Character index for a byte offset on a char boundary.
fn to_char(boundaries: &[usize], byte: usize) -> usize {
    match boundaries.binary_search(&byte) {
        Ok(index) => index,
        Err(insert) => insert,
    }
}

/// Byte offset of a character index, without materialising all boundaries.
fn char_to_byte(text: &str, char_index: usize) -> Option<usize> {
    let mut count = 0usize;
    for (byte, _) in text.char_indices() {
        if count == char_index {
            return Some(byte);
        }
        count += 1;
    }
    (count == char_index).then_some(text.len())
}

/// Character index of a byte offset on a char boundary.
fn byte_to_char(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

/// Character positions of the newlines.
fn newline_chars(text: &str) -> Vec<usize> {
    text.char_indices()
        .enumerate()
        .filter(|&(_, (_, c))| c == '\n')
        .map(|(char_index, _)| char_index)
        .collect()
}

/// `(line, column)` for a character offset.
fn line_and_column(newlines: &[usize], offset: usize) -> (usize, usize) {
    let line = newlines.partition_point(|&newline| newline < offset);
    let line_start = if line > 0 { newlines[line - 1] + 1 } else { 0 };
    (line, offset - line_start)
}

struct MathPattern {
    regex: Regex,
    kind: &'static str,
}

fn math_patterns() -> &'static [MathPattern] {
    static PATTERNS: OnceLock<Vec<MathPattern>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        // Same expressions as _MATH_PATTERNS; `(?s)` is re.DOTALL.
        let sources = [
            (r"(?<!\\)\$\$(.+?)(?<!\\)\$\$", "dollar2"),
            (r"\\\[(.*?)\\\]", "bracket"),
            (r"\\\((.*?)\\\)", "paren"),
            (r"\\begin\{(equation|align|gather|multline|alignat|flalign|eqnarray)(\*?)\}(.*?)\\end\{\1\2\}", "env"),
            (r"(?<!\$)(?<!\\)\$([^$\n]+?)(?<!\\)\$(?!\$)", "inline"),
        ];
        sources
            .iter()
            .map(|(source, kind)| MathPattern {
                // INVARIANT: constant patterns, exercised by the tests.
                regex: Regex::new(&format!("(?s){source}")).expect("constant regex is valid"),
                kind,
            })
            .collect()
    })
}

/// Cycle the math delimiters around the cursor.
///
/// `$...$` <-> `\(...\)`, `$$...$$` -> `\[...\]`, `\[...\]` -> `equation*` ->
/// `align*` -> `\[...\]`.  Converting `align*` back to `\[...\]` is refused
/// when the body contains `&`.
pub fn toggle_math_delimiters(
    text: &str,
    line_index: usize,
    column: usize,
) -> Option<SelectionEdit> {
    // Le regex non devono scorrere un documento da megabyte a ogni chiamata:
    // si lavora sul paragrafo attorno al cursore.
    let (start, end, first_line) = math_window(text, line_index);
    let mut edit = toggle_math_delimiters_in(&text[start..end], line_index - first_line, column)?;
    edit.start_line += first_line;
    edit.end_line += first_line;
    Some(edit)
}

/// Righe di contorno cercate al massimo attorno al cursore.
const MATH_WINDOW_LINES: usize = 200;

/// Finestra di testo attorno alla riga `line`: `(byte iniziale, byte finale,
/// prima riga)`. Si ferma alle righe vuote (una formula non le attraversa) e
/// a `MATH_WINDOW_LINES` righe per lato.
fn math_window(text: &str, line: usize) -> (usize, usize, usize) {
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let first_wanted = line.saturating_sub(MATH_WINDOW_LINES);
    let mut offset = 0usize;
    for (index, piece) in text.split_inclusive('\n').enumerate() {
        if index > line + MATH_WINDOW_LINES {
            break;
        }
        if index >= first_wanted {
            lines.push((offset, offset + piece.len()));
        }
        offset += piece.len();
    }
    let blank = |&(a, b): &(usize, usize)| text[a..b].trim().is_empty();
    let Some(current) = line.checked_sub(first_wanted).filter(|&i| i < lines.len()) else {
        return (0, 0, line);
    };
    if blank(&lines[current]) {
        return (lines[current].0, lines[current].1, line);
    }
    let mut top = current;
    while top > 0 && !blank(&lines[top - 1]) {
        top -= 1;
    }
    let mut bottom = current;
    while bottom + 1 < lines.len() && !blank(&lines[bottom + 1]) {
        bottom += 1;
    }
    (lines[top].0, lines[bottom].1, first_wanted + top)
}

fn toggle_math_delimiters_in(
    text: &str,
    line_index: usize,
    column: usize,
) -> Option<SelectionEdit> {
    if text.is_empty() {
        return None;
    }
    let newlines = newline_chars(text);
    if line_index > newlines.len() {
        return None;
    }
    let line_start = if line_index > 0 {
        newlines[line_index - 1] + 1
    } else {
        0
    };
    let offset = line_start + column;
    let masked = mask_latex_comments(text);
    let cursor_byte = char_to_byte(&masked, offset)?;

    struct Best {
        kind: &'static str,
        whole_start: usize,
        whole_end: usize,
        /// Byte spans in `masked` of capture groups 1..=3.
        groups: [Option<(usize, usize)>; 3],
        chars: usize,
    }
    let mut best: Option<Best> = None;
    for pattern in math_patterns() {
        for result in pattern.regex.captures_iter(&masked) {
            let Ok(captures) = result else {
                continue;
            };
            let Some(whole) = captures.get(0) else {
                continue;
            };
            if !(whole.start() <= cursor_byte && cursor_byte <= whole.end()) {
                continue;
            }
            let span_chars = masked[whole.start()..whole.end()].chars().count();
            if best.as_ref().is_some_and(|best| span_chars >= best.chars) {
                continue;
            }
            best = Some(Best {
                kind: pattern.kind,
                whole_start: whole.start(),
                whole_end: whole.end(),
                groups: [
                    captures.get(1).map(|m| (m.start(), m.end())),
                    captures.get(2).map(|m| (m.start(), m.end())),
                    captures.get(3).map(|m| (m.start(), m.end())),
                ],
                chars: span_chars,
            });
        }
    }
    let best = best?;
    let group = |index: usize| -> Option<String> {
        let (start_byte, end_byte) = best.groups[index - 1]?;
        let start_char = byte_to_char(&masked, start_byte);
        let end_char = byte_to_char(&masked, end_byte);
        let start = char_to_byte(text, start_char)?;
        let end = char_to_byte(text, end_char)?;
        Some(text[start..end].to_string())
    };

    let replacement: String = match best.kind {
        "inline" => format!("\\({}\\)", group(1)?),
        "paren" => format!("${}$", group(1)?),
        "dollar2" => format!("\\[{}\\]", group(1)?),
        "bracket" => format!("\\begin{{equation*}}{}\\end{{equation*}}", group(1)?),
        "env" => {
            let environment = group(1)?;
            let starred = group(2).is_some_and(|s| s == "*");
            let inner = group(3)?;
            if !starred {
                return None;
            }
            if environment == "equation" {
                format!("\\begin{{align*}}{inner}\\end{{align*}}")
            } else if inner.contains('&') {
                return None;
            } else {
                format!("\\[{inner}\\]")
            }
        }
        _ => return None,
    };

    let start = byte_to_char(&masked, best.whole_start);
    let end = byte_to_char(&masked, best.whole_end);
    let (start_line, start_column) = line_and_column(&newlines, start);
    let (end_line, end_column) = line_and_column(&newlines, end);
    Some(SelectionEdit {
        start_line,
        start_column,
        end_line,
        end_column,
        replacement,
    })
}

/// Corpo della formula matematica che contiene `char_offset`
/// (offset in caratteri), la più piccola fra i delimitatori noti.
/// `None` se il punto non è dentro nessuna formula.
pub fn extract_math_at(text: &str, char_offset: usize) -> Option<String> {
    let cursor = char_to_byte(text, char_offset)?;
    let line = text[..cursor].matches('\n').count();
    let (start, end, _) = math_window(text, line);
    if cursor < start || cursor > end {
        return None;
    }
    let relative = text[start..cursor].chars().count();
    extract_math_at_in(&text[start..end], relative)
}

fn extract_math_at_in(text: &str, char_offset: usize) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    let masked = mask_latex_comments(text);
    let cursor_byte = char_to_byte(&masked, char_offset)?;
    struct Best {
        kind: &'static str,
        body: (usize, usize),
        env: Option<(usize, usize)>,
        chars: usize,
    }
    let mut best: Option<Best> = None;
    for pattern in math_patterns() {
        for result in pattern.regex.captures_iter(&masked) {
            let Ok(captures) = result else {
                continue;
            };
            let Some(whole) = captures.get(0) else {
                continue;
            };
            if !(whole.start() <= cursor_byte && cursor_byte <= whole.end()) {
                continue;
            }
            let span_chars = masked[whole.start()..whole.end()].chars().count();
            if best.as_ref().is_some_and(|best| span_chars >= best.chars) {
                continue;
            }
            let body_group = if pattern.kind == "env" { 3 } else { 1 };
            let Some(body) = captures.get(body_group) else {
                continue;
            };
            best = Some(Best {
                kind: pattern.kind,
                body: (body.start(), body.end()),
                env: (pattern.kind == "env")
                    .then(|| captures.get(1).map(|m| (m.start(), m.end())))
                    .flatten(),
                chars: span_chars,
            });
        }
    }
    let best = best?;
    let slice_chars = |range: (usize, usize)| -> Option<String> {
        let start_char = byte_to_char(&masked, range.0);
        let end_char = byte_to_char(&masked, range.1);
        let start = char_to_byte(text, start_char)?;
        let end = char_to_byte(text, end_char)?;
        Some(text[start..end].to_string())
    };
    let mut body = slice_chars(best.body)?;
    let alignat = best
        .env
        .is_some_and(|range| &masked[range.0..range.1] == "alignat");
    if best.kind == "env" && alignat {
        // `\begin{alignat}{2}`: il conteggio colonne non è formula.
        let trimmed = body.trim_start();
        if let Some(rest) = trimmed.strip_prefix('{')
            && let Some(close) = rest.find('}')
        {
            body = rest[close + 1..].to_string();
        }
    }
    Some(body)
}

/// Rimuove `\name{...}` (argomento bilanciato) dal testo.
fn remove_command_arg(text: &str, name: &str) -> String {
    let needle = format!("\\{name}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(&needle) {
        out.push_str(&rest[..found]);
        let after = &rest[found + needle.len()..];
        let after = after.strip_prefix('*').unwrap_or(after);
        let after_trimmed = after.trim_start_matches([' ', '\t']);
        if let Some(group) = after_trimmed.strip_prefix('{') {
            let mut depth = 1usize;
            let mut consumed = 0usize;
            for (index, ch) in group.char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            // +1 per la `{` iniziale già strippata.
                            consumed = index + ch.len_utf8() + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if depth == 0 {
                rest = &after_trimmed[consumed..];
                continue;
            }
        }
        out.push_str(&rest[found..found + needle.len()]);
        rest = &rest[found + needle.len()..];
    }
    out.push_str(rest);
    out
}

/// Normalizza una formula per l'anteprima (fedeltà dichiaratamente
/// parziale, come upstream): solo la prima riga (niente `&` né
/// separatori multi-riga), removendo label/tag, operatorname in
/// mathrm, `&` in spazio.
#[must_use]
pub fn normalize_math_for_preview(formula: &str) -> String {
    let first_row = formula.split("\\\\").next().unwrap_or(formula);
    let without_label = remove_command_arg(first_row, "label");
    let without_tag = remove_command_arg(&without_label, "tag");
    without_tag
        .replace("\\operatorname", "\\mathrm")
        .replace('&', " ")
        .trim()
        .to_string()
}

/// `(start, end, level, starred)` for real section commands, in character offsets.
fn section_spans(text: &str) -> Vec<(usize, usize, usize, bool)> {
    let masked = mask_latex_comments(text);
    let boundaries = char_boundaries(&masked);
    let bytes = masked.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some(backslash) = masked[index..].find('\\').map(|p| p + index) else {
            break;
        };
        index = backslash + 1;
        let Some((command_end, name)) = crate::command_name(&masked, backslash) else {
            continue;
        };
        let Some(level) = SECTION_LEVELS.iter().position(|&level| level == name) else {
            continue;
        };
        let starred = bytes.get(command_end) == Some(&b'*');
        let mut cursor = command_end + usize::from(starred);
        while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
            cursor += 1;
        }
        // \sectioning{...} or \sectionfoo must not be treated as a section.
        if cursor >= bytes.len() || !matches!(bytes[cursor], b'[' | b'{') {
            continue;
        }
        spans.push((
            to_char(&boundaries, backslash),
            to_char(&boundaries, command_end + usize::from(starred)),
            level,
            starred,
        ));
    }
    spans
}

/// Edits that promote/demote the section at `line_index`.
///
/// The whole subtree (until the next section at the same or a higher level)
/// is shifted.  An empty list means the operation is not possible.
pub fn section_shift_edits(text: &str, line_index: usize, delta: i32) -> Vec<SectionEdit> {
    if text.is_empty() || delta == 0 {
        return Vec::new();
    }
    let spans = section_spans(text);
    if spans.is_empty() {
        return Vec::new();
    }
    let newlines = newline_chars(text);

    let line_of = |offset: usize| newlines.partition_point(|&newline| newline < offset);

    let with_lines: Vec<((usize, usize, usize, bool), usize)> =
        spans.iter().map(|&span| (span, line_of(span.0))).collect();
    let mut current: Option<usize> = None;
    for (index, (_span, line)) in with_lines.iter().enumerate() {
        if *line <= line_index {
            current = Some(index);
        } else {
            break;
        }
    }
    let Some(current) = current else {
        return Vec::new();
    };

    let current_level = with_lines[current].0.2;
    let mut end = with_lines.len();
    for (index, (span, _line)) in with_lines.iter().enumerate().skip(current + 1) {
        if span.2 <= current_level {
            end = index;
            break;
        }
    }
    let subtree = &with_lines[current..end];
    for (span, _line) in subtree {
        let target = span.2 as i32 + delta;
        if target < 0 || target >= SECTION_LEVELS.len() as i32 {
            return Vec::new();
        }
    }

    let mut edits = Vec::with_capacity(subtree.len());
    for (span, line) in subtree.iter().rev() {
        let (start, stop, level, starred) = *span;
        let line_start = if *line > 0 {
            newlines[*line - 1] + 1
        } else {
            0
        };
        let target = (level as i32 + delta) as usize;
        edits.push(SectionEdit {
            line: *line,
            start_column: start - line_start,
            end_column: stop - line_start,
            replacement: format!(
                "\\{}{}",
                SECTION_LEVELS[target],
                if starred { "*" } else { "" }
            ),
        });
    }
    edits
}

/// `(span, riga 0-based)` di una sezione.
type SpanWithLine = ((usize, usize, usize, bool), usize);

/// Sezioni con la loro riga (0-based) e le righe fisiche del testo
/// (`split_inclusive('\n')`: ogni pezzo conserva il suo `\n` finale).
fn sections_with_lines(text: &str) -> (Vec<SpanWithLine>, Vec<&str>) {
    let pieces: Vec<&str> = text.split_inclusive('\n').collect();
    if text.is_empty() {
        return (Vec::new(), pieces);
    }
    let spans = section_spans(text);
    let newlines = newline_chars(text);
    let line_of = |offset: usize| newlines.partition_point(|&newline| newline < offset);
    let with_lines = spans.iter().map(|&span| (span, line_of(span.0))).collect();
    (with_lines, pieces)
}

/// Fine esclusiva (riga 0-based) del sottoalbero che parte da
/// `with_lines[index]`: la prossima sezione a livello ≤, o fine file.
fn block_end_line(with_lines: &[SpanWithLine], index: usize, total_lines: usize) -> usize {
    let level = with_lines[index].0.2;
    with_lines[index + 1..]
        .iter()
        .find(|(span, _)| span.2 <= level)
        .map_or(total_lines, |(_, line)| *line)
}

/// Righe `(inizio, fine_esclusiva)` del sottoalbero della sezione che
/// inizia esattamente alla riga `line_index` (0-based); `None` se a
/// quella riga non inizia nessuna sezione.
pub fn section_block_lines(text: &str, line_index: usize) -> Option<(usize, usize)> {
    let (with_lines, pieces) = sections_with_lines(text);
    let index = with_lines
        .iter()
        .position(|(_, line)| *line == line_index)?;
    Some((line_index, block_end_line(&with_lines, index, pieces.len())))
}

/// Esito di uno spostamento di sezione nello stesso file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionMove {
    /// Riga di inizio del blocco sorgente (0-based).
    pub from_line: usize,
    /// Fine esclusiva del blocco sorgente nel testo originale.
    pub from_end: usize,
    /// Intervallo di righe (testo originale) da sostituire con un
    /// unico edit: copre sorgente e destinazione.
    pub range_start: usize,
    pub range_end: usize,
    /// Riga (0-based) nel testo risultante dove inizia il blocco.
    pub caret_line: usize,
    /// Testo completo dopo lo spostamento.
    pub new_text: String,
}

/// Sposta il sottoalbero della sezione a `from_line` nella posizione
/// della sezione a `to_line` (righe 0-based, entrambe inizi di
/// sezione): trascinando verso il basso il blocco finisce dopo il
/// blocco di destinazione, verso l'alto appena prima di esso (come
/// il drop sulle tree view).
///
/// Rifiuti (`None`): destinazione dentro il proprio sottoalbero,
/// destinazione più profonda della sorgente (la inserirebbe in un
/// contesto più interno, cambiando la struttura oltre il blocco),
/// righe che non iniziano una sezione.
pub fn move_section_same_file(text: &str, from_line: usize, to_line: usize) -> Option<SectionMove> {
    let (with_lines, pieces) = sections_with_lines(text);
    let src = with_lines.iter().position(|(_, line)| *line == from_line)?;
    let tgt = with_lines.iter().position(|(_, line)| *line == to_line)?;
    if src == tgt {
        return None;
    }
    let total = pieces.len();
    let from_end = block_end_line(&with_lines, src, total);
    let tgt_end = block_end_line(&with_lines, tgt, total);
    if to_line > from_line && to_line < from_end {
        return None;
    }
    if with_lines[tgt].0.2 > with_lines[src].0.2 {
        return None;
    }
    let mut lines: Vec<String> = pieces.iter().map(|piece| (*piece).to_string()).collect();
    let block: Vec<String> = lines.drain(from_line..from_end).collect();
    let insert_at = if to_line < from_line {
        to_line
    } else {
        tgt_end - (from_end - from_line)
    };
    let mut block = block;
    // Una sezione senza newline finale (ultima riga del file) spostata in
    // mezzo deve riacquistare il newline o si incolla alla riga seguente.
    if insert_at < lines.len()
        && block.last().is_some_and(|line| !line.ends_with('\n'))
        && let Some(last) = block.last_mut()
    {
        last.push('\n');
    }
    for (offset, piece) in block.into_iter().enumerate() {
        lines.insert(insert_at + offset, piece);
    }
    Some(SectionMove {
        from_line,
        from_end,
        range_start: from_line.min(to_line),
        range_end: from_end.max(tgt_end),
        caret_line: insert_at,
        new_text: lines.concat(),
    })
}

/// Estrae il blocco del sottoalbero alla riga `from_line` (0-based):
/// `(fine_esclusiva, testo_del_blocco)` con le righe fisiche esatte
/// (newline conservati). Per lo spostamento cross-file.
pub fn extract_section_block(text: &str, from_line: usize) -> Option<(usize, String)> {
    let (start, end) = section_block_lines(text, from_line)?;
    let pieces: Vec<&str> = text.split_inclusive('\n').collect();
    Some((end, pieces[start..end].concat()))
}

/// Inserisce `block` (righe intere, da [`extract_section_block`])
/// prima della riga `to_line` (0-based); `None` se `to_line` è oltre
/// la fine del testo o il blocco è vuoto.
pub fn insert_section_block(text: &str, to_line: usize, block: &str) -> Option<String> {
    if block.is_empty() {
        return None;
    }
    let mut pieces: Vec<&str> = text.split_inclusive('\n').collect();
    if to_line > pieces.len() {
        return None;
    }
    let block_pieces: Vec<&str> = block.split_inclusive('\n').collect();
    for (offset, piece) in block_pieces.iter().enumerate() {
        pieces.insert(to_line + offset, piece);
    }
    Some(pieces.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_selection() {
        assert_eq!(
            wrap_with_environment("a\nb\n", "itemize", ""),
            "\\begin{itemize}\na\nb\n\\end{itemize}"
        );
        assert_eq!(
            wrap_with_environment("x", "equation", "split"),
            "\\begin{equation}[split]\nx\n\\end{equation}"
        );
    }

    #[test]
    fn shifts_a_subtree() {
        // Shifting the subsection moves only its own subtree, not its parent.
        let text = "\\section{A}\na\n\\subsection{B}\n\\subsubsection{C}\nb\n\\section{D}\n";
        let edits = section_shift_edits(text, 2, 1);
        assert_eq!(edits.len(), 2);
        // Applied bottom-up: the deepest section first.
        assert_eq!(edits[0].line, 3);
        assert_eq!(edits[0].replacement, "\\paragraph");
        assert_eq!(edits[1].line, 2);
        assert_eq!(edits[1].replacement, "\\subsubsection");
        // A single subsection with no children yields one edit.
        let edits = section_shift_edits("\\section{A}\na\n\\subsection{B}\nb\n", 2, 1);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].replacement, "\\subsubsection");
    }

    #[test]
    fn refuses_shift_out_of_range() {
        let text = "\\part{A}\n";
        assert!(section_shift_edits(text, 0, -1).is_empty());
    }

    #[test]
    fn toggles_inline_math() {
        let text = "before $x + y$ after";
        let edit = toggle_math_delimiters(text, 0, 10).unwrap();
        assert_eq!(edit.replacement, "\\(x + y\\)");
        assert_eq!((edit.start_column, edit.end_column), (7, 14));
    }

    #[test]
    fn toggles_bracket_to_equation() {
        let text = "\\[a b\\]\n";
        let edit = toggle_math_delimiters(text, 0, 2).unwrap();
        assert_eq!(edit.replacement, "\\begin{equation*}a b\\end{equation*}");
    }

    #[test]
    fn ignores_escaped_dollar() {
        let text = "cost \\$5 and $x$";
        let edit = toggle_math_delimiters(text, 0, 14).unwrap();
        assert_eq!(edit.replacement, "\\(x\\)");
    }
    #[test]
    fn section_block_lines_e_move_tra_sezioni() {
        let text =
            "\\chapter{A}\naaa\n\\section{B}\nbbb\n\\subsection{B1}\nccc\n\\section{C}\nddd\n";
        // B: righe 2..6 (include B1), C: 6..8
        assert_eq!(section_block_lines(text, 2), Some((2, 6)));
        assert_eq!(section_block_lines(text, 4), Some((4, 6)));
        assert_eq!(section_block_lines(text, 6), Some((6, 8)));
        assert_eq!(section_block_lines(text, 1), None);
        assert_eq!(section_block_lines(text, 0), Some((0, 8)));

        // Muovi C prima di B: il blocco B resta intatto dopo.
        let mv = move_section_same_file(text, 6, 2).expect("move C->B");
        assert_eq!(mv.caret_line, 2);
        assert_eq!((mv.range_start, mv.range_end), (2, 8));
        assert_eq!(
            mv.new_text,
            "\\chapter{A}\naaa\n\\section{C}\nddd\n\\section{B}\nbbb\n\\subsection{B1}\nccc\n"
        );

        // Muovi B dopo C (insert prima di C): caret a riga 4 (dopo aaa + C decade: righe 0,1,2,3)
        let mv = move_section_same_file(text, 2, 6).expect("move B->C");
        assert_eq!(mv.caret_line, 4);
        assert_eq!(
            mv.new_text,
            "\\chapter{A}\naaa\n\\section{C}\nddd\n\\section{B}\nbbb\n\\subsection{B1}\nccc\n"
        );
    }

    #[test]
    fn move_sezione_rifiuta_destinazioni_non_valide() {
        let text = "\\section{A}\naaa\n\\subsection{A1}\nbbb\n\\section{B}\nccc\n";
        // Dentro il proprio sottoalbero (B1 è dentro A).
        assert_eq!(move_section_same_file(text, 0, 2), None);
        // Su se stessa.
        assert_eq!(move_section_same_file(text, 0, 0), None);
        // Riga che non inizia una sezione.
        assert_eq!(move_section_same_file(text, 4, 1), None);
        assert_eq!(move_section_same_file(text, 1, 4), None);
        // Verso una sezione più profonda (B dentro A1): rifiuto.
        assert_eq!(move_section_same_file(text, 4, 2), None);
        // B1 prima di A: promossa fuori, consentita.
        let mv = move_section_same_file(text, 2, 0).expect("B1 prima di A");
        assert_eq!(mv.caret_line, 0);
        assert!(
            mv.new_text
                .starts_with("\\subsection{A1}\nbbb\n\\section{A}")
        );
    }

    #[test]
    fn move_sezione_starred_e_fine_senza_newline() {
        let text = "\\section*{A}\nx\n\\section*{B}\ny";
        let mv = move_section_same_file(text, 2, 0).expect("move B* prima di A*");
        assert_eq!(mv.new_text, "\\section*{B}\ny\n\\section*{A}\nx\n");
        assert_eq!(mv.caret_line, 0);
    }
    #[test]
    fn extract_math_inline_display_ed_env() {
        let text =
            "testo $x+1$ fine\n$$y^2$$\n\\[z_1\\]\n\\begin{equation}\na=b\n\\end{equation}\n";
        let at = |needle: &str| text[..text.find(needle).unwrap()].chars().count();
        assert_eq!(extract_math_at(text, at("x+1")).as_deref(), Some("x+1"));
        assert_eq!(extract_math_at(text, at("y^2")).as_deref(), Some("y^2"));
        assert_eq!(extract_math_at(text, at("z_1")).as_deref(), Some("z_1"));
        assert_eq!(extract_math_at(text, at("a=b")).as_deref(), Some("\na=b\n"));
        assert_eq!(extract_math_at(text, at("testo")), None);
        assert_eq!(extract_math_at(text, at("fine")), None);
    }

    #[test]
    fn normalize_math_rimuove_label_tag_e_separators() {
        let raw = "\\frac{a}{b} & c \\\\\nseconda riga";
        assert_eq!(normalize_math_for_preview(raw), "\\frac{a}{b}   c");
        assert_eq!(
            normalize_math_for_preview("x \\label{sec:x} + \\tag{1} y"),
            "x  +  y"
        );
        assert_eq!(
            normalize_math_for_preview("\\operatorname{rank}(A)"),
            "\\mathrm{rank}(A)"
        );
        assert_eq!(
            normalize_math_for_preview("  \\alpha + \\beta  "),
            "\\alpha + \\beta"
        );
    }
    #[test]
    fn extract_e_insert_block_cross_file() {
        let src = "\\section{A}\naaa\n\\subsection{A1}\nbbb\n\\section{B}\nccc\n";
        let (end, block) = extract_section_block(src, 0).expect("blocco A");
        assert_eq!(end, 4);
        assert_eq!(block, "\\section{A}\naaa\n\\subsection{A1}\nbbb\n");

        let dst = "\\section{X}\nx\n\\section{Y}\ny\n";
        // Inserisci prima di Y (riga 2): ordine X, A+figlio, Y.
        let merged = insert_section_block(dst, 2, &block).expect("insert");
        assert_eq!(
            merged,
            "\\section{X}\nx\n\\section{A}\naaa\n\\subsection{A1}\nbbb\n\\section{Y}\ny\n"
        );
        // Rimozione dal sorgente: resta solo B.
        let rest: String = src.lines().skip(end).collect::<Vec<_>>().join("\n");
        assert_eq!(rest, "\\section{B}\nccc");
        // Guardie.
        assert_eq!(extract_section_block(src, 1), None);
        assert_eq!(insert_section_block(dst, 99, &block), None);
        assert_eq!(insert_section_block(dst, 0, ""), None);
    }

    #[test]
    fn math_toggle_is_local_on_huge_documents() {
        let filler = "Testo $a$ e \\(b\\) con è accentata % commento\n\n";
        let mut text = filler.repeat(40_000);
        text.push_str("riga $x+1$ fine\n\nultimo\n");
        let line = text.matches('\n').count() - 3;
        let started = std::time::Instant::now();
        let edit = toggle_math_delimiters(&text, line, 8).expect("formula trovata");
        assert!(started.elapsed().as_secs() < 2, "troppo lento");
        assert_eq!(edit.replacement, "\\(x+1\\)");
        assert_eq!((edit.start_line, edit.start_column), (line, 5));
        assert_eq!((edit.end_line, edit.end_column), (line, 10));
        let offset = text.chars().count() - "fine\n\nultimo\n".chars().count() - 3;
        assert_eq!(extract_math_at(&text, offset).as_deref(), Some("x+1"));
    }
}
