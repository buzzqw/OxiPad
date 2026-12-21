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

/// Operazioni sulle righe del menu Righe, come `core/line_operations.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOp {
    /// `sort_lines_asc`: alfabetico senza distinzione di maiuscole, stabile.
    SortAsc,
    SortDesc,
    SortLengthAsc,
    SortLengthDesc,
    /// `sort_lines_random`.
    SortRandom,
    /// `remove_duplicate_*`: prima occorrenza, confronto senza spazi ai lati.
    Dedup,
    /// «(in ordine)»: nell'upstream fa lo stesso di [`Self::Dedup`].
    DedupOrdered,
    /// `remove_unique_lines`: tiene solo le righe ripetute.
    RemoveUnique,
    /// `keep_unique_lines`: tiene solo le righe che compaiono una volta.
    KeepUnique,
    /// `remove_empty_lines`: righe vuote o di soli spazi.
    RemoveEmpty,
    /// `remove_whitespace_lines`: solo le righe di soli spazi/tab; le vuote restano.
    RemoveWhitespace,
    /// `remove_every_nth`: toglie la N-esima, 2N-esima, ... riga.
    RemoveEveryNth(usize),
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
                | Self::SortLengthAsc
                | Self::SortLengthDesc
                | Self::SortRandom
                | Self::Dedup
                | Self::DedupOrdered
                | Self::RemoveUnique
                | Self::KeepUnique
                | Self::RemoveEmpty
                | Self::RemoveWhitespace
                | Self::RemoveEveryNth(_)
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

/// Chiave di `str.casefold` (minuscolo Unicode, come l'ordinamento Python).
fn casefold(line: &str) -> String {
    line.to_lowercase()
}

/// Fisher-Yates con un generatore xorshift: come `random.shuffle`, non
/// riproducibile.
fn shuffle<T>(items: &mut [T]) {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64)
        | 1;
    for i in (1..items.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let j = (seed % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

fn transform_lines(lines: Vec<&str>, op: LineOp, tab: usize) -> Vec<String> {
    let tab = tab.max(1);
    let owned = || lines.iter().map(|l| (*l).to_string()).collect::<Vec<_>>();
    match op {
        LineOp::SortAsc => {
            let mut v = owned();
            v.sort_by_key(|line| casefold(line));
            v
        }
        LineOp::SortDesc => {
            // `sorted(reverse=True)` resta stabile: a parità l'ordine originale.
            let mut v = owned();
            v.sort_by_key(|line| std::cmp::Reverse(casefold(line)));
            v
        }
        LineOp::SortRandom => {
            let mut v = owned();
            shuffle(&mut v);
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
        LineOp::Dedup | LineOp::DedupOrdered => {
            let mut seen = std::collections::HashSet::new();
            lines
                .into_iter()
                .filter(|line| seen.insert(line.trim()))
                .map(str::to_string)
                .collect()
        }
        LineOp::RemoveUnique | LineOp::KeepUnique => {
            let mut counts = std::collections::HashMap::new();
            for line in &lines {
                *counts.entry(line.trim()).or_insert(0usize) += 1;
            }
            let keep_repeated = op == LineOp::RemoveUnique;
            lines
                .into_iter()
                .filter(|line| (counts[line.trim()] > 1) == keep_repeated)
                .map(str::to_string)
                .collect()
        }
        LineOp::RemoveEmpty => lines
            .into_iter()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect(),
        LineOp::RemoveWhitespace => lines
            .into_iter()
            .filter(|line| line.is_empty() || !line.trim().is_empty())
            .map(str::to_string)
            .collect(),
        LineOp::RemoveEveryNth(n) => {
            let n = n.max(1);
            lines
                .into_iter()
                .enumerate()
                .filter(|(index, _)| (index + 1) % n != 0)
                .map(|(_, line)| line.to_string())
                .collect()
        }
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
    // Come `str.title()` di Python (upstream): una lettera è maiuscola solo
    // dopo un carattere senza distinzione di caso; cifre, apostrofi e
    // punteggiatura azzerano lo stato. `is_cased` riconosce anche i caratteri
    // con mapping di caso non ASCII.
    fn is_cased(c: char) -> bool {
        c.to_lowercase().ne(c.to_uppercase())
    }
    let mut out = String::with_capacity(s.len());
    let mut previous_cased = false;
    for c in s.chars() {
        if is_cased(c) {
            if previous_cased {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
            previous_cased = true;
        } else {
            out.push(c);
            previous_cased = false;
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

/// `_insert` dell'upstream: sostituisce la selezione con `text`, cursore in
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

/// `_insert_env` dell'upstream: con selezione `\begin{env}opt\nSEL\n\end{env}`;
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

/// Cancella la selezione; senza selezione cancella il carattere dopo il
/// cursore (tasto Delete). `None` a fine documento.
#[must_use]
pub fn delete_forward(text: &str, sel: (usize, usize)) -> Option<Edit> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let end = if a != b {
        b
    } else if text[a..].starts_with("\r\n") {
        a + 2
    } else {
        a + text[a..].chars().next()?.len_utf8()
    };
    Some(Edit {
        start: a,
        end,
        text: String::new(),
        selection: (a, a),
    })
}

/// Intervallo della casella `[ ]` / `[x]` in una riga di task Markdown
/// (elenco puntato o numerato, rientro, virgolette `>` e spaziature
/// variabili tra marcatore e casella compresi).
fn task_checkbox(line: &str) -> Option<std::ops::Range<usize>> {
    let mut rest = line.trim_start();
    let mut offset = line.len() - rest.len();
    while let Some(after) = rest.strip_prefix('>') {
        rest = after.trim_start_matches([' ', '\t']);
        offset += after.len() - rest.len() + 1;
    }
    let mut marker = rest.as_bytes().first().copied()?;
    if matches!(marker, b'-' | b'*' | b'+') {
        rest = &rest[1..];
        offset += 1;
    } else {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > 9 {
            return None;
        }
        marker = *rest.as_bytes().get(digits)?;
        if !matches!(marker, b'.' | b')') {
            return None;
        }
        rest = &rest[digits + 1..];
        offset += digits + 1;
    }
    let after_space = rest.trim_start_matches([' ', '\t']);
    if after_space.len() == rest.len() {
        return None;
    }
    offset += rest.len() - after_space.len();
    rest = after_space;
    if rest.len() < 3 || !rest.starts_with('[') || rest.as_bytes()[2] != b']' {
        return None;
    }
    if !matches!(rest.as_bytes()[1], b' ' | b'x' | b'X') {
        return None;
    }
    Some(offset..offset + 3)
}

/// Alterna `[ ]` ↔ `[x]` sulla riga del cursore (o sulle righe selezionate).
#[must_use]
pub fn toggle_checklist(text: &str, sel: (usize, usize)) -> Option<Edit> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let (start, end) = line_block(text, a, b);
    let block = &text[start..end];
    let mut changed = false;
    let replaced = split_lines(block)
        .into_iter()
        .map(|line| {
            let Some(range) = task_checkbox(line) else {
                return line.to_string();
            };
            changed = true;
            let open = &line[range.clone()];
            let replacement = if open == "[ ]" { "[x]" } else { "[ ]" };
            format!(
                "{}{}{}",
                &line[..range.start],
                replacement,
                &line[range.end..]
            )
        })
        .collect::<Vec<_>>()
        .join(eol_of(text));
    changed.then(|| {
        let caret = if a != b {
            start
        } else {
            start + (sel.0 - start).min(replaced.len())
        };
        Edit {
            start,
            end,
            text: replaced,
            selection: (caret, caret),
        }
    })
}

/// Commenta (o decommenta) esplicitamente le righe selezionate, come
/// `core.text_tools.comment_lines`: prefisso dopo il rientro, spazio incluso,
/// righe vuote lasciate intatte.
#[must_use]
pub fn comment_lines(
    text: &str,
    sel: (usize, usize),
    prefix: &str,
    uncomment: bool,
) -> Option<Edit> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let (start, end) = line_block(text, a, b);
    let block = &text[start..end];
    let mut changed = false;
    let replaced = split_lines(block)
        .into_iter()
        .map(|line| {
            let stripped = line.trim_start();
            let indent = &line[..line.len() - stripped.len()];
            if uncomment {
                if let Some(rest) = stripped.strip_prefix(prefix) {
                    changed = true;
                    format!("{indent}{}", rest.strip_prefix(' ').unwrap_or(rest))
                } else {
                    line.to_string()
                }
            } else if stripped.is_empty() {
                line.to_string()
            } else {
                changed = true;
                format!("{indent}{prefix} {stripped}")
            }
        })
        .collect::<Vec<_>>()
        .join(eol_of(text));
    changed.then_some(Edit {
        start,
        end,
        text: replaced,
        selection: (start, start),
    })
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

/// Inserisce un commento magico senza duplicare la stessa direttiva: se
/// una riga del documento inizia con la stessa chiave (`% !TEX program =`,
/// `% !TEX root =`, …) viene sostituita invece di accumularne una nuova.
#[must_use]
pub fn insert_magic_comment(text: &str, sel: (usize, usize), line: &str) -> Option<Edit> {
    let directive = if let Some(at) = line.find('=') {
        line[..=at].trim_end()
    } else {
        line.trim_end()
    };
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        let content = raw.trim_end_matches(['\n', '\r']);
        if content.trim_start().starts_with(directive) {
            if content == line {
                return None;
            }
            let start = offset;
            let end = start + content.len();
            return Some(Edit {
                start,
                end,
                text: line.to_string(),
                selection: (start + line.len(), start + line.len()),
            });
        }
        offset += raw.len();
    }
    Some(insert_at_top(sel, line))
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
/// cursore, ciclando come l'upstream.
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

/// Rientro intelligente di un blocco di righe: segue `{}`, `()`, `[]`,
/// `\begin`/`\end` e conserva il rientro base della prima riga.
#[must_use]
pub fn smart_indent(text: &str, sel: (usize, usize), unit: &str) -> Option<Edit> {
    let unit = if unit.is_empty() { "    " } else { unit };
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let (start, end) = line_block(text, a, b);
    let block = &text[start..end];
    let lines = split_lines(block);
    let first = lines.first().copied().unwrap_or_default();
    let first_indent = &first[..first.len() - first.trim_start().len()];
    let mut base = first_indent.to_string();
    if starts_with_closer(first.trim_start()) {
        base = strip_indent(&base, unit);
    }

    let mut level = 0_i64;
    let mut out = Vec::with_capacity(lines.len());
    for line in &lines {
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }
        let closing = starts_with_closer(trimmed);
        if closing {
            level -= 1;
        }
        let indent_level = level.max(0) as usize;
        out.push(format!("{base}{}{trimmed}", unit.repeat(indent_level)));
        let mut delta = indent_delta(trimmed);
        if closing {
            // Il `}`/`\end` iniziale è già stato scontato prima della riga.
            delta += 1;
        }
        level = (level + delta).max(0);
    }
    let replacement = out.join(eol_of(text));
    if replacement == block {
        return None;
    }
    let new_len = replacement.len();
    Some(Edit {
        start,
        end,
        text: replacement,
        selection: (start + new_len.min(end - start), start + new_len),
    })
}

fn strip_indent(base: &str, unit: &str) -> String {
    if let Some(rest) = base.strip_prefix(unit) {
        return rest.to_string();
    }
    let spaces = unit.chars().filter(|c| *c == ' ').count();
    if spaces > 0 {
        return base.chars().skip(spaces).collect();
    }
    base.strip_prefix('\t').unwrap_or(base).to_string()
}

fn starts_with_closer(line: &str) -> bool {
    line.starts_with(['}', ')', ']']) || line.starts_with("\\end{")
}

/// Aperture meno chiusure di una riga; gli escape `\{` non contano.
fn indent_delta(line: &str) -> i64 {
    let mut delta = 0_i64;
    let mut index = 0;
    let bytes = line.as_bytes();
    while index < bytes.len() {
        let rest = &line[index..];
        if rest.starts_with("\\begin{") {
            delta += 1;
            index += rest.find('}').map_or("\\begin{".len(), |at| at + 1);
        } else if rest.starts_with("\\end{") {
            delta -= 1;
            index += rest.find('}').map_or("\\end{".len(), |at| at + 1);
        } else {
            let c = rest.chars().next().unwrap_or_default();
            let escaped = index > 0 && bytes[index - 1] == b'\\';
            if !escaped {
                match c {
                    '{' | '(' | '[' => delta += 1,
                    '}' | ')' | ']' => delta -= 1,
                    _ => {}
                }
            }
            index += c.len_utf8();
        }
    }
    delta
}

/// Formato riconosciuto da «Formatta documento».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFormat {
    Json,
    Xml,
}

/// Riconosce JSON o XML dal contenuto (non dall'estensione).
#[must_use]
pub fn detect_document_format(text: &str) -> Option<DocumentFormat> {
    let trimmed = text.trim_start();
    if trimmed.starts_with('<') {
        return Some(DocumentFormat::Xml);
    }
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
    {
        return Some(DocumentFormat::Json);
    }
    None
}

/// Pretty-print JSON con due spazi, conservando il newline finale.
pub fn format_json(text: &str) -> Result<String, String> {
    let value: crate::ordered_json::Json =
        serde_json::from_str(text).map_err(|error| format!("JSON non valido: {error}"))?;
    let mut out = value
        .pretty()
        .map_err(|error| format!("JSON non serializzabile: {error}"))?;
    if text.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    if text.ends_with('\n') {
        out.push_str(if text.contains("\r\n") { "\r\n" } else { "\n" });
    }
    Ok(out)
}

/// Pretty-print XML con due spazi: un token (tag, commento, testo) per riga.
pub fn format_xml(text: &str) -> Result<String, String> {
    if !text.trim_start().starts_with('<') {
        return Err("XML non valido: manca il primo tag".to_string());
    }
    let mut out = String::new();
    let mut depth: usize = 0;
    let mut index = 0;
    let bytes = text.as_bytes();
    while index < bytes.len() {
        let rest = &text[index..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |at| at + 3);
            push_xml_line(&mut out, depth, &rest[..end]);
            index += end;
        } else if rest.starts_with("<![CDATA[") {
            let end = rest.find("]]>").map_or(rest.len(), |at| at + 3);
            push_xml_line(&mut out, depth, &rest[..end]);
            index += end;
        } else if rest.starts_with("<?") {
            let end = rest.find("?>").map_or(rest.len(), |at| at + 2);
            push_xml_line(&mut out, depth, &rest[..end]);
            index += end;
        } else if rest.starts_with("<!") {
            let end = rest.find('>').map_or(rest.len(), |at| at + 1);
            push_xml_line(&mut out, depth, &rest[..end]);
            index += end;
        } else if rest.starts_with("</") {
            let end = rest.find('>').map_or(rest.len(), |at| at + 1);
            depth = depth.saturating_sub(1);
            push_xml_line(&mut out, depth, &rest[..end]);
            index += end;
        } else if rest.starts_with('<') {
            let end = xml_tag_end(rest);
            let tag = &rest[..end];
            push_xml_line(&mut out, depth, tag);
            let name: String = tag
                .trim_start_matches('<')
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '/' && *c != '>')
                .collect();
            let self_closing = tag.trim_end().ends_with("/>") || is_void_tag(&name);
            if !self_closing {
                depth += 1;
            }
            index += end;
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            let content = rest[..end].trim();
            if !content.is_empty() {
                push_xml_line(&mut out, depth, content);
            }
            index += end;
        }
    }
    if text.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    Ok(out)
}

fn push_xml_line(out: &mut String, depth: usize, token: &str) {
    out.push_str(&"  ".repeat(depth));
    out.push_str(token);
    out.push('\n');
}

fn xml_tag_end(rest: &str) -> usize {
    let mut quote: Option<char> = None;
    for (offset, c) in rest.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return offset + 1,
            None => {}
        }
    }
    rest.len()
}

fn is_void_tag(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

/// Sostituisce il documento attivo con la versione formattata.
pub fn format_document(text: &str) -> Result<Edit, String> {
    let format = detect_document_format(text).ok_or_else(|| {
        "Formatta documento: supporta solo JSON e XML; per gli altri linguaggi usa il plugin di formattazione".to_string()
    })?;
    let formatted = match format {
        DocumentFormat::Json => format_json(text)?,
        DocumentFormat::Xml => format_xml(text)?,
    };
    if formatted == text {
        return Err("Il documento è già formattato".to_string());
    }
    let len = formatted.len();
    Ok(Edit {
        start: 0,
        end: text.len(),
        text: formatted,
        selection: (len, len),
    })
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
        // l'editor di riferimento confronta le righe senza spazi iniziali/finali.
        let text = "a\n  a \nb";
        let edit = line_op(text, (0, 0), LineOp::Dedup, 4).unwrap();
        assert_eq!(apply(text, &edit), "a\nb");
    }

    #[test]
    fn toggle_checklist_handles_markdown_task_variants() {
        let cases = [
            ("- [ ] fare", (0, 0), "- [x] fare"),
            ("- [x] fare", (0, 0), "- [ ] fare"),
            ("* [ ] fare", (2, 2), "* [x] fare"),
            ("-  [ ] fare", (0, 0), "-  [x] fare"),
            ("  1. [ ] fare", (0, 0), "  1. [x] fare"),
            ("2) [x] fare", (0, 0), "2) [ ] fare"),
            ("> - [ ] citazione", (0, 0), "> - [x] citazione"),
            ("  - [ ] fare", (4, 4), "  - [x] fare"),
        ];
        for (before, sel, after) in cases {
            let edit = toggle_checklist(before, sel).unwrap();
            assert_eq!(apply(before, &edit), after, "{before:?}");
            // Il toggle inverso riporta al testo iniziale.
            let back = toggle_checklist(after, sel).unwrap();
            assert_eq!(apply(after, &back), before, "{after:?}");
        }
        let edit = toggle_checklist("+ [X] fare", (2, 2)).unwrap();
        assert_eq!(apply("+ [X] fare", &edit), "+ [ ] fare");
        assert!(toggle_checklist("seconda riga", (0, 0)).is_none());
        assert!(toggle_checklist("1234567890. [ ] oltre il limite", (0, 0)).is_none());
        assert!(toggle_checklist("- [y] non valido", (0, 0)).is_none());
        let text = "- [ ] uno\n- [x] due\n";
        let edit = toggle_checklist(text, (0, text.len())).unwrap();
        assert_eq!(apply(text, &edit), "- [x] uno\n- [ ] due\n");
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
        // upstream: «Rimuovi righe vuote» toglie anche quelle di soli spazi,
        // «Rimuovi righe solo spazi» lascia quelle vuote.
        let e = line_op(text, (0, 0), LineOp::RemoveEmpty, 4).unwrap();
        assert_eq!(apply(text, &e), "a\nb");
        let e = line_op(text, (0, 0), LineOp::RemoveWhitespace, 4).unwrap();
        assert_eq!(apply(text, &e), "a\n\nb");
    }

    #[test]
    fn upstream_sorts_ignore_case_and_are_stable() {
        let text = "b\nB\na\nA\n";
        let asc = line_op(text, (0, 0), LineOp::SortAsc, 4).unwrap();
        assert_eq!(apply(text, &asc), "a\nA\nb\nB\n");
        let text = "a\nb\nA\nB\n";
        let desc = line_op(text, (0, 0), LineOp::SortDesc, 4).unwrap();
        assert_eq!(apply(text, &desc), "b\nB\na\nA\n");
        let text = "ccc\na\nbb\nd";
        let len = line_op(text, (0, 0), LineOp::SortLengthDesc, 4).unwrap();
        assert_eq!(apply(text, &len), "ccc\nbb\na\nd");
    }

    #[test]
    fn upstream_unique_lines() {
        let text = "x\ny\n x\nz";
        let e = line_op(text, (0, 0), LineOp::RemoveUnique, 4).unwrap();
        assert_eq!(apply(text, &e), "x\n x");
        let e = line_op(text, (0, 0), LineOp::KeepUnique, 4).unwrap();
        assert_eq!(apply(text, &e), "y\nz");
    }

    #[test]
    fn upstream_remove_every_nth() {
        let text = "1\n2\n3\n4\n5\n";
        let e = line_op(text, (0, 0), LineOp::RemoveEveryNth(2), 4).unwrap();
        assert_eq!(apply(text, &e), "1\n3\n5\n");
    }

    #[test]
    fn random_sort_is_a_permutation() {
        let text = "1\n2\n3\n4\n5\n6\n7\n8";
        let shuffled = match line_op(text, (0, 0), LineOp::SortRandom, 4) {
            Some(edit) => apply(text, &edit),
            None => text.to_string(),
        };
        let mut lines: Vec<&str> = shuffled.split('\n').collect();
        lines.sort_unstable();
        assert_eq!(lines.join("\n"), text);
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
    fn dedup_ordered_without_selection_acts_on_document() {
        let text = "b\na\nb\nc\na";
        let edit = line_op(text, (0, 0), LineOp::DedupOrdered, 4).expect("modifica");
        assert_eq!(apply(text, &edit), "b\na\nc");
    }

    #[test]
    fn delete_forward_on_crlf_removes_both_bytes() {
        let text = "ab\r\ncd";
        let edit = delete_forward(text, (2, 2)).expect("modifica");
        assert_eq!(apply(text, &edit), "abcd");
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
    fn title_case_matches_python_str_title() {
        // Attese di `str.title()` (upstream): le cifre e gli apostrofi non
        // sono "cased", quindi la lettera successiva torna maiuscola.
        for (input, expected) in [
            ("abc123def", "Abc123Def"),
            ("1abc", "1Abc"),
            ("d'angelo", "D'Angelo"),
            ("o’neil", "O’Neil"),
            ("a_b", "A_B"),
            ("école déjà", "École Déjà"),
        ] {
            let edit = change_case(input, (0, input.len()), Case::Title).unwrap();
            assert_eq!(edit.text, expected, "titolo di {input:?}");
        }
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
    fn upstream_insert_semantics() {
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

    #[test]
    fn smart_indent_follows_braces_and_latex_environments() {
        let text = "if (x) {\ny();\n}\n";
        let edit = smart_indent(text, (0, text.len()), "    ").unwrap();
        assert_eq!(apply(text, &edit), "if (x) {\n    y();\n}\n");

        let text = "\\begin{itemize}\n\\item a\n\\end{itemize}\n";
        let edit = smart_indent(text, (0, text.len()), "  ").unwrap();
        assert_eq!(
            apply(text, &edit),
            "\\begin{itemize}\n  \\item a\n\\end{itemize}\n"
        );
    }

    #[test]
    fn format_document_recognizes_json_and_xml() {
        let json = "{\"b\":2,\"a\":[1,2]}";
        let edit = format_document(json).unwrap();
        assert_eq!(
            apply(json, &edit),
            "{\n  \"b\": 2,\n  \"a\": [\n    1,\n    2\n  ]\n}"
        );
        assert_eq!(detect_document_format(json), Some(DocumentFormat::Json));

        let xml = "<root><item a=\"1\">testo</item><br/></root>";
        let edit = format_document(xml).unwrap();
        assert_eq!(
            apply(xml, &edit),
            "<root>\n  <item a=\"1\">\n    testo\n  </item>\n  <br/>\n</root>\n"
        );
        assert_eq!(detect_document_format(xml), Some(DocumentFormat::Xml));
        assert!(format_document("solo testo").is_err());
        assert!(format_json("{non json").is_err());
    }
}
