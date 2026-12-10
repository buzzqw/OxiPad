//! Operazioni di testo dei menu Modifica/Testo: funzioni pure sul documento.
//!
//! Ogni operazione riceve il testo e la selezione (byte) e restituisce un
//! [`Edit`]: l'intervallo da sostituire, il testo nuovo e la selezione da
//! ripristinare (in coordinate del testo *dopo* la modifica). Il desktop la
//! applica con `set_selection` + `insert`, quindi resta annullabile.
//!
//! Regola uniforme: senza selezione le operazioni per riga agiscono sulla
//! riga del cursore; ordinamento, duplicati e righe vuote sull'intero
//! documento (ordinare una riga sola non ha senso).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// `(anchor, head)` dopo la modifica.
    pub selection: (usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    Upper,
    Lower,
    Title,
    Invert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOp {
    SortAsc,
    SortDesc,
    SortCaseInsensitive,
    SortLengthAsc,
    SortLengthDesc,
    Reverse,
    Dedup,
    RemoveEmpty,
    RemoveBlank,
    TrimTrailing,
    TabsToSpaces,
    SpacesToTabs,
    Indent,
    Outdent,
    Join,
    Duplicate,
    Delete,
    MoveUp,
    MoveDown,
}

impl LineOp {
    /// Senza selezione agisce su tutto il documento invece che sulla riga.
    fn whole_document_by_default(self) -> bool {
        matches!(
            self,
            Self::SortAsc
                | Self::SortDesc
                | Self::SortCaseInsensitive
                | Self::SortLengthAsc
                | Self::SortLengthDesc
                | Self::Reverse
                | Self::Dedup
                | Self::RemoveEmpty
                | Self::RemoveBlank
        )
    }
}

fn eol_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    if end > 0 && text.as_bytes().get(end.wrapping_sub(1)) == Some(&b'\r') && end > at {
        end - 1
    } else {
        end
    }
}

/// Righe intere coperte da `start..end`. Una selezione che termina a
/// colonna 0 non include quella riga.
fn line_block(text: &str, start: usize, end: usize) -> (usize, usize) {
    let mut end = end;
    if end > start && line_start(text, end) == end {
        end -= 1;
        if end > start && text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
    }
    (line_start(text, start), line_end(text, end))
}

fn split_lines(block: &str) -> Vec<&str> {
    block
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

fn leading_width(line: &str, tab: usize) -> (usize, usize) {
    let mut width = 0;
    let mut bytes = 0;
    for c in line.chars() {
        match c {
            ' ' => width += 1,
            '\t' => width += tab - width % tab,
            _ => break,
        }
        bytes += c.len_utf8();
    }
    (width, bytes)
}

fn expand_tabs(line: &str, tab: usize) -> String {
    let mut out = String::with_capacity(line.len());
    let mut column = 0;
    for c in line.chars() {
        if c == '\t' {
            let n = tab - column % tab;
            out.extend(std::iter::repeat_n(' ', n));
            column += n;
        } else {
            out.push(c);
            column += 1;
        }
    }
    out
}

fn transform_lines(lines: Vec<&str>, op: LineOp, tab: usize) -> Vec<String> {
    let tab = tab.max(1);
    let owned = || lines.iter().map(|l| (*l).to_string()).collect::<Vec<_>>();
    match op {
        LineOp::SortAsc => {
            let mut v = owned();
            v.sort();
            v
        }
        LineOp::SortDesc => {
            let mut v = owned();
            v.sort_by(|a, b| b.cmp(a));
            v
        }
        LineOp::SortCaseInsensitive => {
            let mut v = owned();
            v.sort_by_key(|line| line.to_lowercase());
            v
        }
        LineOp::SortLengthAsc => {
            let mut v = owned();
            v.sort_by_key(|line| line.chars().count());
            v
        }
        LineOp::SortLengthDesc => {
            let mut v = owned();
            v.sort_by_key(|line| std::cmp::Reverse(line.chars().count()));
            v
        }
        LineOp::Reverse => {
            let mut v = owned();
            v.reverse();
            v
        }
        LineOp::Dedup => {
            let mut seen = std::collections::HashSet::new();
            lines
                .into_iter()
                .filter(|line| seen.insert(*line))
                .map(str::to_string)
                .collect()
        }
        LineOp::RemoveEmpty => lines
            .into_iter()
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect(),
        LineOp::RemoveBlank => lines
            .into_iter()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect(),
        LineOp::TrimTrailing => lines
            .into_iter()
            .map(|line| line.trim_end().to_string())
            .collect(),
        LineOp::TabsToSpaces => lines.into_iter().map(|l| expand_tabs(l, tab)).collect(),
        LineOp::SpacesToTabs => lines
            .into_iter()
            .map(|line| {
                let (width, bytes) = leading_width(line, tab);
                format!(
                    "{}{}{}",
                    "\t".repeat(width / tab),
                    " ".repeat(width % tab),
                    &line[bytes..]
                )
            })
            .collect(),
        LineOp::Indent => lines
            .into_iter()
            .map(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    format!("{}{line}", " ".repeat(tab))
                }
            })
            .collect(),
        LineOp::Outdent => lines
            .into_iter()
            .map(|line| {
                let mut removed = 0;
                let mut bytes = 0;
                for c in line.chars() {
                    if removed >= tab {
                        break;
                    }
                    match c {
                        ' ' => removed += 1,
                        '\t' => removed = tab,
                        _ => break,
                    }
                    bytes += c.len_utf8();
                }
                line[bytes..].to_string()
            })
            .collect(),
        LineOp::Join => {
            let mut joined = String::new();
            for (i, line) in lines.iter().enumerate() {
                if i == 0 {
                    joined.push_str(line.trim_end());
                } else {
                    let part = line.trim();
                    if !part.is_empty() {
                        if !joined.is_empty() {
                            joined.push(' ');
                        }
                        joined.push_str(part);
                    }
                }
            }
            vec![joined]
        }
        LineOp::Duplicate => {
            let mut v = owned();
            v.extend(lines.iter().map(|l| (*l).to_string()));
            v
        }
        LineOp::Delete => Vec::new(),
        LineOp::MoveUp | LineOp::MoveDown => owned(),
    }
}

/// Applica un'operazione per riga. `None` se non cambia nulla.
#[must_use]
pub fn line_op(text: &str, sel: (usize, usize), op: LineOp, tab: usize) -> Option<Edit> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let had_selection = a != b;
    let eol = eol_of(text);
    let (start, end) = if !had_selection && op.whole_document_by_default() {
        (0, text.len())
    } else {
        line_block(text, a, b)
    };

    match op {
        LineOp::MoveUp | LineOp::MoveDown => return move_lines(text, (a, b), start, end, op),
        LineOp::Delete => return Some(delete_lines(text, start, end)),
        LineOp::Join if !had_selection => {
            // Unisce la riga corrente con la successiva.
            if end >= text.len() {
                return None;
            }
            let next_start = end
                + if text[end..].starts_with("\r\n") {
                    2
                } else {
                    1
                };
            let next_end = line_end(text, next_start);
            let block = &text[start..next_end];
            let joined = transform_lines(split_lines(block), op, tab);
            let replacement = joined.join(eol);
            let caret = start + text[start..end].trim_end().len();
            return Some(Edit {
                start,
                end: next_end,
                text: replacement,
                selection: (caret, caret),
            });
        }
        _ => {}
    }

    let block = &text[start..end];
    // Con tutto il documento, l'ultima riga vuota (newline finale) non si tocca.
    let (block, tail) = if start == 0 && end == text.len() && block.ends_with('\n') {
        let trimmed = block.trim_end_matches(['\n', '\r']);
        (trimmed, &block[trimmed.len()..])
    } else {
        (block, "")
    };
    let lines = transform_lines(split_lines(block), op, tab);
    let mut replacement = lines.join(eol);
    replacement.push_str(tail);
    if replacement == text[start..end] {
        return None;
    }
    let new_len = replacement.len();
    let selection = if had_selection {
        (start, start + new_len - tail.len())
    } else if op == LineOp::Duplicate {
        let offset = block.len() + eol.len();
        (sel.1 + offset, sel.1 + offset)
    } else {
        let caret = start + (sel.1 - start).min(new_len);
        (caret, caret)
    };
    Some(Edit {
        start,
        end,
        text: replacement,
        selection,
    })
}

fn delete_lines(text: &str, start: usize, end: usize) -> Edit {
    // Rimuove anche il terminatore di riga (o quello precedente sull'ultima).
    let (from, to) = if end < text.len() {
        let skip = if text[end..].starts_with("\r\n") {
            2
        } else {
            1
        };
        (start, end + skip)
    } else if start > 0 {
        let back = if text[..start].ends_with("\r\n") {
            2
        } else {
            1
        };
        (start - back, end)
    } else {
        (start, end)
    };
    let caret = if to == end && from < start {
        line_start(text, from)
    } else {
        from
    };
    Edit {
        start: from,
        end: to,
        text: String::new(),
        selection: (caret, caret),
    }
}

fn move_lines(
    text: &str,
    sel: (usize, usize),
    start: usize,
    end: usize,
    op: LineOp,
) -> Option<Edit> {
    let eol = eol_of(text);
    let block = &text[start..end];
    if op == LineOp::MoveUp {
        if start == 0 {
            return None;
        }
        let prev_end = start
            - if text[..start].ends_with("\r\n") {
                2
            } else {
                1
            };
        let prev_start = line_start(text, prev_end);
        let prev = &text[prev_start..prev_end];
        let replacement = format!("{block}{eol}{prev}");
        let shift = start - prev_start;
        Some(Edit {
            start: prev_start,
            end,
            text: replacement,
            selection: (sel.0 - shift, sel.1 - shift),
        })
    } else {
        if end >= text.len() {
            return None;
        }
        let next_start = end
            + if text[end..].starts_with("\r\n") {
                2
            } else {
                1
            };
        let next_end = line_end(text, next_start);
        let next = &text[next_start..next_end];
        let replacement = format!("{next}{eol}{block}");
        let shift = next.len() + eol.len();
        Some(Edit {
            start,
            end: next_end,
            text: replacement,
            selection: (sel.0 + shift, sel.1 + shift),
        })
    }
}

/// Commenta/decommenta le righe con `prefix` (es. `%`, `//`, `#`).
/// Se tutte le righe non vuote sono commentate, rimuove il commento.
#[must_use]
pub fn toggle_comment(text: &str, sel: (usize, usize), prefix: &str) -> Option<Edit> {
    if prefix.is_empty() {
        return None;
    }
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let (start, end) = line_block(text, a, b);
    let lines = split_lines(&text[start..end]);
    let commented = |line: &str| line.trim_start().starts_with(prefix);
    let all = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .all(|l| commented(l));
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let out: Vec<String> = lines
        .iter()
        .map(|line| {
            if line.trim().is_empty() {
                (*line).to_string()
            } else if all {
                let lead = line.len() - line.trim_start().len();
                let rest = &line[lead + prefix.len()..];
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                format!("{}{rest}", &line[..lead])
            } else {
                format!("{}{prefix} {}", &line[..indent], &line[indent..])
            }
        })
        .collect();
    let replacement = out.join(eol_of(text));
    if replacement == text[start..end] {
        return None;
    }
    let selection = if a != b {
        (start, start + replacement.len())
    } else {
        let caret = start + replacement.len();
        (caret, caret)
    };
    Some(Edit {
        start,
        end,
        text: replacement,
        selection,
    })
}

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = c != '\'' && c != '’';
        }
    }
    out
}

/// Maiuscole/minuscole sulla selezione, o sulla riga corrente.
#[must_use]
pub fn change_case(text: &str, sel: (usize, usize), case: Case) -> Option<Edit> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let (start, end) = if a == b {
        line_block(text, a, b)
    } else {
        (a, b)
    };
    let source = &text[start..end];
    let replacement = match case {
        Case::Upper => source.to_uppercase(),
        Case::Lower => source.to_lowercase(),
        Case::Title => title_case(source),
        Case::Invert => source
            .chars()
            .flat_map(|c| {
                if c.is_uppercase() {
                    c.to_lowercase().collect::<Vec<_>>()
                } else {
                    c.to_uppercase().collect::<Vec<_>>()
                }
            })
            .collect(),
    };
    if replacement == source {
        return None;
    }
    let selection = if a == b {
        let caret = (start + (a - start)).min(start + replacement.len());
        (caret, caret)
    } else {
        (start, start + replacement.len())
    };
    Some(Edit {
        start,
        end,
        text: replacement,
        selection,
    })
}

/// Racchiude la selezione tra `before` e `after`; senza selezione mette il
/// cursore tra i due.
#[must_use]
pub fn wrap(text: &str, sel: (usize, usize), before: &str, after: &str) -> Edit {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let inner = &text[a..b];
    let replacement = format!("{before}{inner}{after}");
    let selection = if inner.is_empty() {
        let caret = a + before.len();
        (caret, caret)
    } else {
        (a + before.len(), a + before.len() + inner.len())
    };
    Edit {
        start: a,
        end: b,
        text: replacement,
        selection,
    }
}

/// `_insert` di NotePadPQ: sostituisce la selezione con `text`, cursore in
/// fondo. Con `caret` il cursore va a quell'offset (byte) dentro `text`.
#[must_use]
pub fn insert(text: &str, sel: (usize, usize), inserted: &str, caret: Option<usize>) -> Edit {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let _ = text;
    let at = a + caret.unwrap_or(inserted.len()).min(inserted.len());
    Edit {
        start: a,
        end: b,
        text: inserted.to_string(),
        selection: (at, at),
    }
}

/// `_insert_env` di NotePadPQ: con selezione `\begin{env}opt\nSEL\n\end{env}`;
/// senza, una riga vuota rientrata di 4 spazi con il cursore lì.
#[must_use]
pub fn insert_env(text: &str, sel: (usize, usize), env: &str, options: &str) -> Edit {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let open = format!("\\begin{{{env}}}{options}\n");
    let close = format!("\\end{{{env}}}");
    if a != b {
        let body = format!("{open}{}\n{close}", &text[a..b]);
        let end = a + body.len();
        Edit {
            start: a,
            end: b,
            text: body,
            selection: (end, end),
        }
    } else {
        let body = format!("{open}    \n{close}");
        let caret = a + open.len() + 4;
        Edit {
            start: a,
            end: a,
            text: body,
            selection: (caret, caret),
        }
    }
}

/// `_insert_magic_comment`: riga in cima al file (con a capo), cursore
/// spostato di conseguenza.
#[must_use]
pub fn insert_at_top(sel: (usize, usize), line: &str) -> Edit {
    let mut inserted = line.to_string();
    if !inserted.ends_with('\n') {
        inserted.push('\n');
    }
    let shift = inserted.len();
    Edit {
        start: 0,
        end: 0,
        selection: (sel.0 + shift, sel.1 + shift),
        text: inserted,
    }
}

/// Offset in byte della colonna `column` (in caratteri) della riga `line`
/// (0-based); le funzioni di `oxi-latex` lavorano in caratteri come Python.
#[must_use]
pub fn char_position_to_byte(text: &str, line: usize, column: usize) -> usize {
    let mut start = 0;
    for _ in 0..line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    text[start..]
        .char_indices()
        .nth(column)
        .map_or_else(|| start + line_end(text, start) - start, |(i, _)| start + i)
}

/// Riga e colonna (in caratteri) dell'offset `at`.
#[must_use]
pub fn byte_to_char_position(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count())
}

/// `\label{...}` nel documento, in ordine: `(offset, chiave)`.
#[must_use]
pub fn latex_labels(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find("\\label{") {
        let start = from + i;
        let key_start = start + "\\label{".len();
        match text[key_start..].find('}') {
            Some(len) if len > 0 && !text[key_start..key_start + len].contains('\n') => {
                out.push((start, text[key_start..key_start + len].to_string()));
                from = key_start + len;
            }
            _ => from = key_start,
        }
    }
    out
}

/// `_insert_ref_next`/`_prev`: `\ref{chiave}` della label dopo (o prima) del
/// cursore, ciclando come NotePadPQ.
#[must_use]
pub fn ref_to_label(text: &str, sel: (usize, usize), next: bool) -> Option<Edit> {
    let labels = latex_labels(text);
    let cursor = sel.1;
    let key = if next {
        labels
            .iter()
            .find(|(at, _)| *at > cursor)
            .or_else(|| labels.first())
    } else {
        labels
            .iter()
            .rev()
            .find(|(at, _)| *at < cursor)
            .or_else(|| labels.last())
    }?
    .1
    .clone();
    let inserted = format!("\\ref{{{key}}}");
    let at = cursor + inserted.len();
    Some(Edit {
        start: cursor,
        end: cursor,
        text: inserted,
        selection: (at, at),
    })
}

/// Inizio della riga 1-based `line` (clamp sull'ultima).
#[must_use]
pub fn offset_of_line(text: &str, line: usize, column: usize) -> usize {
    let mut offset = 0;
    for _ in 1..line.max(1) {
        match text[offset..].find('\n') {
            Some(i) => offset += i + 1,
            None => break,
        }
    }
    let end = line_end(text, offset);
    let mut at = offset;
    for (count, (i, c)) in text[offset..end].char_indices().enumerate() {
        if count + 1 >= column.max(1) {
            at = offset + i;
            break;
        }
        at = offset + i + c.len_utf8();
    }
    if column <= 1 { offset } else { at }
}

/// Parole, caratteri e righe del testo.
#[must_use]
pub fn word_count(text: &str) -> (usize, usize, usize) {
    let words = text.split_whitespace().count();
    let chars = text.chars().count();
    let lines = if text.is_empty() {
        0
    } else {
        text.lines().count()
    };
    (words, chars, lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, edit: &Edit) -> String {
        format!("{}{}{}", &text[..edit.start], edit.text, &text[edit.end..])
    }

    #[test]
    fn sort_without_selection_sorts_the_document_keeping_final_newline() {
        let text = "c\na\nb\n";
        let edit = line_op(text, (0, 0), LineOp::SortAsc, 4).unwrap();
        assert_eq!(apply(text, &edit), "a\nb\nc\n");
    }

    #[test]
    fn sort_with_selection_touches_only_the_selected_lines() {
        let text = "z\nc\na\nb\n";
        // seleziona da "c" fino a inizio di "b": righe c, a
        let edit = line_op(text, (2, 6), LineOp::SortAsc, 4).unwrap();
        assert_eq!(apply(text, &edit), "z\na\nc\nb\n");
    }

    #[test]
    fn dedup_keeps_first_occurrence_and_order() {
        let text = "b\na\nb\nc\na";
        let edit = line_op(text, (0, 0), LineOp::Dedup, 4).unwrap();
        assert_eq!(apply(text, &edit), "b\na\nc");
    }

    #[test]
    fn crlf_is_preserved() {
        let text = "b\r\na\r\n";
        let edit = line_op(text, (0, 0), LineOp::SortAsc, 4).unwrap();
        assert_eq!(apply(text, &edit), "a\r\nb\r\n");
    }

    #[test]
    fn remove_blank_and_empty() {
        let text = "a\n\n  \nb";
        let e = line_op(text, (0, 0), LineOp::RemoveEmpty, 4).unwrap();
        assert_eq!(apply(text, &e), "a\n  \nb");
        let e = line_op(text, (0, 0), LineOp::RemoveBlank, 4).unwrap();
        assert_eq!(apply(text, &e), "a\nb");
    }

    #[test]
    fn duplicate_and_delete_current_line() {
        let text = "uno\ndue\ntre";
        let e = line_op(text, (5, 5), LineOp::Duplicate, 4).unwrap();
        assert_eq!(apply(text, &e), "uno\ndue\ndue\ntre");
        assert_eq!(e.selection, (9, 9));
        let e = line_op(text, (5, 5), LineOp::Delete, 4).unwrap();
        assert_eq!(apply(text, &e), "uno\ntre");
        let e = line_op(text, (9, 9), LineOp::Delete, 4).unwrap();
        assert_eq!(apply(text, &e), "uno\ndue");
    }

    #[test]
    fn move_lines_up_and_down() {
        let text = "uno\ndue\ntre";
        let e = line_op(text, (5, 5), LineOp::MoveUp, 4).unwrap();
        assert_eq!(apply(text, &e), "due\nuno\ntre");
        assert_eq!(e.selection, (1, 1));
        let e = line_op(text, (5, 5), LineOp::MoveDown, 4).unwrap();
        assert_eq!(apply(text, &e), "uno\ntre\ndue");
        assert!(line_op(text, (1, 1), LineOp::MoveUp, 4).is_none());
        assert!(line_op(text, (9, 9), LineOp::MoveDown, 4).is_none());
    }

    #[test]
    fn indent_outdent_and_tabs() {
        let text = "a\n\tb";
        let e = line_op(text, (0, 4), LineOp::Indent, 2).unwrap();
        assert_eq!(apply(text, &e), "  a\n  \tb");
        let text = "    a\n\tb";
        let e = line_op(text, (0, text.len()), LineOp::Outdent, 4).unwrap();
        assert_eq!(apply(text, &e), "a\nb");
        let e = line_op("\tx", (0, 2), LineOp::TabsToSpaces, 4).unwrap();
        assert_eq!(e.text, "    x");
        let e = line_op("      x", (0, 7), LineOp::SpacesToTabs, 4).unwrap();
        assert_eq!(e.text, "\t  x");
    }

    #[test]
    fn join_current_line_with_next() {
        let text = "uno  \n   due\ntre";
        let e = line_op(text, (1, 1), LineOp::Join, 4).unwrap();
        assert_eq!(apply(text, &e), "uno due\ntre");
    }

    #[test]
    fn toggle_comment_round_trip() {
        let text = "  a\n\n  b";
        let e = toggle_comment(text, (0, text.len()), "%").unwrap();
        let commented = apply(text, &e);
        assert_eq!(commented, "  % a\n\n  % b");
        let e = toggle_comment(&commented, (0, commented.len()), "%").unwrap();
        assert_eq!(apply(&commented, &e), text);
    }

    #[test]
    fn case_changes() {
        let text = "ciao MONDO";
        let e = change_case(text, (0, text.len()), Case::Title).unwrap();
        assert_eq!(e.text, "Ciao Mondo");
        let e = change_case(text, (0, text.len()), Case::Invert).unwrap();
        assert_eq!(e.text, "CIAO mondo");
        let e = change_case(text, (2, 2), Case::Upper).unwrap();
        assert_eq!(e.text, "CIAO MONDO");
    }

    #[test]
    fn wrap_places_the_caret_inside() {
        let e = wrap("x", (1, 1), "\\textbf{", "}");
        assert_eq!(e.text, "\\textbf{}");
        assert_eq!(e.selection, (9, 9));
        let e = wrap("abc", (0, 3), "**", "**");
        assert_eq!(e.text, "**abc**");
        assert_eq!(e.selection, (2, 5));
    }

    #[test]
    fn goto_offsets() {
        let text = "uno\ndue\ntre";
        assert_eq!(offset_of_line(text, 1, 1), 0);
        assert_eq!(offset_of_line(text, 2, 1), 4);
        assert_eq!(offset_of_line(text, 3, 2), 9);
        assert_eq!(offset_of_line(text, 99, 1), 8);
        assert_eq!(offset_of_line(text, 2, 99), 7);
    }

    #[test]
    fn notepadpq_insert_semantics() {
        // _insert_env senza selezione: riga rientrata, cursore lì.
        let e = insert_env("x", (1, 1), "center", "");
        assert_eq!(e.text, "\\begin{center}\n    \n\\end{center}");
        assert_eq!(
            e.selection,
            (
                1 + "\\begin{center}\n    ".len(),
                1 + "\\begin{center}\n    ".len()
            )
        );
        // con selezione: niente rientro.
        let e = insert_env("ab", (0, 2), "quote", "");
        assert_eq!(e.text, "\\begin{quote}\nab\n\\end{quote}");
        // commento magico: a capo aggiunto, cursore spostato.
        let e = insert_at_top((3, 3), "% !TEX root = ");
        assert_eq!(e.text, "% !TEX root = \n");
        assert_eq!(e.selection, (18, 18));
        // \ref della label successiva / precedente, ciclando.
        let t = "\\label{a} x \\label{b}";
        assert_eq!(ref_to_label(t, (10, 10), true).unwrap().text, "\\ref{b}");
        assert_eq!(
            ref_to_label(t, (100, 100).min((t.len(), t.len())), true)
                .unwrap()
                .text,
            "\\ref{a}"
        );
        assert_eq!(ref_to_label(t, (10, 10), false).unwrap().text, "\\ref{a}");
        assert!(ref_to_label("niente", (0, 0), true).is_none());
        // colonne in caratteri <-> byte.
        let t = "àb\ncè";
        assert_eq!(char_position_to_byte(t, 1, 1), 5);
        assert_eq!(byte_to_char_position(t, 5), (1, 1));
    }

    #[test]
    fn counts_words() {
        assert_eq!(word_count("ciao  mondo\nbello"), (3, 17, 2));
        assert_eq!(word_count(""), (0, 0, 0));
    }
}
