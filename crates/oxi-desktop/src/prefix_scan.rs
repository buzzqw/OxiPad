//! Scansioni LaTeX del testo prima del cursore, riprese da punti di
//! controllo.
//!
//! Il completamento chiede a ogni tasto se il cursore è in un commento o
//! in un corpo verbatim ([`latex_completion_blocked`]) e quali ambienti
//! sono aperti ([`open_environments_before`]). Entrambe le risposte
//! dipendono da tutto il prefisso: scandirlo da capo costava ~3 ms per
//! tasto su 1 MB (e la finestra di 1 MiB usata prima per limitarne il
//! costo era un'approssimazione). [`PrefixScanCache`] salva lo stato
//! delle due macchine ogni [`STEP`] byte e riparte dall'ultimo punto
//! ancora valido: l'editor dice fin dove il testo è invariato
//! ([`oxi_editor::Editor::unchanged_prefix_since`]).
//!
//! Un punto di controllo in `p` vale finché i byte `..p + MARGIN` non
//! cambiano: le decisioni prese prima di `p` leggono al più qualche byte
//! oltre `p` (il confronto con `begin`/`end`), mentre le ricerche della
//! `}` riuscite finiscono prima di `p`. Dopo una ricerca fallita (`{`
//! senza `}` fino al cursore) l'esito dipende da dove sta il cursore, e
//! da lì in poi non si salvano punti di controllo.

use oxi_editor::Editor;

/// Distanza fra due punti di controllo.
const STEP: usize = 16 * 1024;
/// Byte oltre il punto di controllo che le decisioni precedenti possono
/// aver letto (con ampio margine).
const MARGIN: usize = 64;

const VERBATIM_ENVS: &[&[u8]] = &[
    b"verbatim",
    b"Verbatim",
    b"lstlisting",
    b"minted",
    b"BVerbatim",
    b"LVerbatim",
];

/// Stato di [`latex_completion_blocked`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct BlockedState {
    backslashes: usize,
    in_comment: bool,
    verbatim_depth: usize,
}

/// Stato di [`open_environments_before`]: ambienti aperti, dal più esterno.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct EnvState {
    stack: Vec<String>,
}

/// Commento (`%` non escapato) o verbatim aperto, da `i` a fine `bytes`.
/// `checkpoint` riceve gli stati salvabili (vedi il modulo).
fn scan_blocked(
    bytes: &[u8],
    mut i: usize,
    state: &mut BlockedState,
    mut checkpoint: impl FnMut(usize, &BlockedState),
) {
    let mut next_checkpoint = i + STEP;
    let mut reliable = true;
    while i < bytes.len() {
        if reliable && i >= next_checkpoint && i + MARGIN <= bytes.len() {
            checkpoint(i, state);
            next_checkpoint = i + STEP;
        }
        let b = bytes[i];
        if state.in_comment {
            if b == b'\n' {
                state.in_comment = false;
            }
            i += 1;
            continue;
        }
        if b == b'\\' {
            // \begin{verbatim} / \end{verbatim} (confronto senza allocazioni).
            for (word, is_begin) in [(b"begin" as &[u8], true), (b"end" as &[u8], false)] {
                let prefix_len = word.len() + 2;
                if bytes.len() - i > prefix_len && bytes[i + 1..].starts_with(word) {
                    let name_at = i + 1 + word.len();
                    if bytes[name_at] == b'{' {
                        let Some(close_rel) = bytes[name_at + 1..].iter().position(|&c| c == b'}')
                        else {
                            reliable = false;
                            continue;
                        };
                        let name = &bytes[name_at + 1..name_at + 1 + close_rel];
                        if VERBATIM_ENVS.contains(&name) {
                            if is_begin {
                                state.verbatim_depth += 1;
                            } else {
                                state.verbatim_depth = state.verbatim_depth.saturating_sub(1);
                            }
                            i = name_at + 1 + close_rel + 1;
                            state.backslashes = 0;
                            break;
                        }
                    }
                }
            }
            state.backslashes += 1;
            i += 1;
            continue;
        }
        if b == b'%' && state.backslashes.is_multiple_of(2) {
            state.in_comment = true;
        }
        state.backslashes = 0;
        i += 1;
    }
}

/// Ambienti `\begin{…}` non ancora chiusi, da `i` a fine `text`.
fn scan_envs(
    text: &str,
    mut i: usize,
    state: &mut EnvState,
    mut checkpoint: impl FnMut(usize, &EnvState),
) {
    let bytes = text.as_bytes();
    let mut next_checkpoint = i + STEP;
    let mut reliable = true;
    while i + 1 < bytes.len() {
        if reliable && i >= next_checkpoint && i + MARGIN <= bytes.len() {
            checkpoint(i, state);
            next_checkpoint = i + STEP;
        }
        if bytes[i] == b'\\' {
            for (word, is_begin) in [(b"begin" as &[u8], true), (b"end" as &[u8], false)] {
                let name_at = i + 1 + word.len();
                if bytes.len() - i >= word.len() + 2
                    && &bytes[i + 1..name_at] == word
                    && bytes[name_at] == b'{'
                {
                    let Some(close_rel) = bytes[name_at + 1..].iter().position(|&c| c == b'}')
                    else {
                        reliable = false;
                        continue;
                    };
                    let name = &text[name_at + 1..name_at + 1 + close_rel];
                    if is_begin {
                        state.stack.push(name.to_string());
                    } else if let Some(pos) = state.stack.iter().rposition(|open| open == name) {
                        state.stack.truncate(pos);
                    }
                    i = name_at + 1 + close_rel + 1;
                    break;
                }
            }
            i += 1;
            continue;
        }
        i += 1;
    }
}

/// Blocco upstream: commento LaTeX (`%` non escapato) o corpo verbatim
/// ancora aperto prima del cursore. Scansione completa del prefisso.
#[cfg(test)]
pub(crate) fn latex_completion_blocked(before_caret: &str) -> bool {
    let mut state = BlockedState::default();
    scan_blocked(before_caret.as_bytes(), 0, &mut state, |_, _| {});
    state.verbatim_depth > 0 || state.in_comment
}

/// Ambienti aperti prima del cursore, dal più interno. Scansione completa.
#[cfg(test)]
pub(crate) fn open_environments_before(before_caret: &str) -> Vec<String> {
    let mut state = EnvState::default();
    scan_envs(before_caret, 0, &mut state, |_, _| {});
    state.stack.reverse();
    state.stack
}

/// Punti di controllo delle due scansioni per un editor.
#[derive(Default)]
pub(crate) struct PrefixScanCache {
    /// `(istanza dell'editor, revisione)` a cui valgono i punti.
    key: Option<(u64, u64)>,
    blocked: Vec<(usize, BlockedState)>,
    envs: Vec<(usize, EnvState)>,
}

impl PrefixScanCache {
    /// `(bloccato, ambienti aperti dal più interno)` al byte `caret`,
    /// identici a [`latex_completion_blocked`] e [`open_environments_before`]
    /// su `&text[..caret]`.
    pub(crate) fn scan(&mut self, editor: &Editor, caret: usize) -> (bool, Vec<String>) {
        let text = editor.text();
        let mut caret = caret.min(text.len());
        while !text.is_char_boundary(caret) {
            caret -= 1;
        }
        let unchanged = match self.key {
            Some((instance, revision)) if instance == editor.instance_id() => {
                editor.unchanged_prefix_since(revision).unwrap_or(0)
            }
            _ => 0,
        };
        let valid = |point: usize| point.saturating_add(MARGIN) <= unchanged;
        self.blocked.retain(|(point, _)| valid(*point));
        self.envs.retain(|(point, _)| valid(*point));
        self.key = Some((editor.instance_id(), editor.revision()));
        let before = &text[..caret];

        let usable = self
            .blocked
            .partition_point(|(point, _)| point + MARGIN <= caret);
        self.blocked.truncate(usable);
        let (from, mut blocked) = self
            .blocked
            .last()
            .map_or((0, BlockedState::default()), |(point, state)| {
                (*point, state.clone())
            });
        let saved = &mut self.blocked;
        scan_blocked(before.as_bytes(), from, &mut blocked, |point, state| {
            saved.push((point, state.clone()));
        });

        let usable = self
            .envs
            .partition_point(|(point, _)| point + MARGIN <= caret);
        self.envs.truncate(usable);
        let (from, mut envs) = self
            .envs
            .last()
            .map_or((0, EnvState::default()), |(point, state)| {
                (*point, state.clone())
            });
        let saved = &mut self.envs;
        scan_envs(before, from, &mut envs, |point, state| {
            saved.push((point, state.clone()));
        });
        envs.stack.reverse();
        (blocked.verbatim_depth > 0 || blocked.in_comment, envs.stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxi_editor::{ByteOffset, Key, KeyInput, Message, Selection};

    /// Le scansioni originali (finestra di 1 MiB), copiate dal commit
    /// precedente: su testi sotto 1 MiB i risultati devono coincidere.
    fn original_blocked(before_caret: &str) -> bool {
        let bytes = before_caret.as_bytes();
        let start = bytes.len().saturating_sub(1_048_576);
        let bytes = &bytes[start..];
        let mut backslashes = 0usize;
        let mut in_comment = false;
        let mut verbatim_depth = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if in_comment {
                if b == b'\n' {
                    in_comment = false;
                }
                i += 1;
                continue;
            }
            if b == b'\\' {
                for (word, is_begin) in [(b"begin" as &[u8], true), (b"end" as &[u8], false)] {
                    let prefix_len = word.len() + 2;
                    if bytes.len() - i > prefix_len && bytes[i + 1..].starts_with(word) {
                        let name_at = i + 1 + word.len();
                        if bytes[name_at] == b'{'
                            && let Some(close_rel) =
                                bytes[name_at + 1..].iter().position(|&c| c == b'}')
                        {
                            let name = &bytes[name_at + 1..name_at + 1 + close_rel];
                            if VERBATIM_ENVS.contains(&name) {
                                if is_begin {
                                    verbatim_depth += 1;
                                } else {
                                    verbatim_depth = verbatim_depth.saturating_sub(1);
                                }
                                i = name_at + 1 + close_rel + 1;
                                backslashes = 0;
                                break;
                            }
                        }
                    }
                }
                backslashes += 1;
                i += 1;
                continue;
            }
            if b == b'%' && backslashes.is_multiple_of(2) {
                in_comment = true;
            }
            backslashes = 0;
            i += 1;
        }
        verbatim_depth > 0 || in_comment
    }

    fn original_envs(before_caret: &str) -> Vec<String> {
        let bytes_all = before_caret.as_bytes();
        let start = bytes_all.len().saturating_sub(1_048_576);
        let bytes = &bytes_all[start..];
        let mut stack: Vec<String> = Vec::new();
        let mut i = 0usize;
        while i + 1 < bytes.len() {
            if bytes[i] == b'\\' {
                for (word, is_begin) in [(b"begin" as &[u8], true), (b"end" as &[u8], false)] {
                    let name_at = i + 1 + word.len();
                    if bytes.len() - i >= word.len() + 2
                        && &bytes[i + 1..name_at] == word
                        && bytes[name_at] == b'{'
                        && let Some(close_rel) =
                            bytes[name_at + 1..].iter().position(|&c| c == b'}')
                    {
                        let name =
                            &before_caret[start + name_at + 1..start + name_at + 1 + close_rel];
                        if is_begin {
                            stack.push(name.to_string());
                        } else if let Some(pos) = stack.iter().rposition(|open| open == name) {
                            stack.truncate(pos);
                        }
                        i = name_at + 1 + close_rel + 1;
                        break;
                    }
                }
                i += 1;
                continue;
            }
            i += 1;
        }
        stack.reverse();
        stack
    }

    #[test]
    fn full_scans_match_the_original_ones() {
        let samples = [
            "",
            "\\",
            "% commento",
            "\\% non commento",
            "\\\\% commento",
            "\\begin{verbatim}\nx",
            "\\begin{verbatim}\nx\\end{verbatim}\n",
            "\\begin{verbatim}x\\end{verbatim}y",
            "\\begin{a}\\begin{b}\\end{a}",
            "\\begin{a}\\begin{b",
            "\\begin{a}\\end{",
            "\\begin{lstlisting}% dentro",
            "\\end{verbatim}%",
            "\\begin{a}\\begin{a}\\end{a}",
            "testo \\begin{equation} a % x\n \\end{equation} \\begin{itemize}",
        ];
        for sample in samples {
            for end in 0..=sample.len() {
                if !sample.is_char_boundary(end) {
                    continue;
                }
                let before = &sample[..end];
                assert_eq!(
                    latex_completion_blocked(before),
                    original_blocked(before),
                    "{before:?}"
                );
                assert_eq!(
                    open_environments_before(before),
                    original_envs(before),
                    "{before:?}"
                );
            }
        }
    }

    /// Cache e scansione completa coincidono comunque si scriva o si
    /// sposti il cursore, anche oltre più punti di controllo.
    #[test]
    fn cached_scan_matches_full_scan_while_editing() {
        let unit = "\\section{S}\ntesto % nota\n\\begin{equation}\n  a\n\\end{equation}\n\\begin{itemize}\n\\item x\n";
        let text = unit.repeat(3 * STEP / unit.len() + 3);
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(oxi_editor::HighlightMode::Latex);
        let mut cache = PrefixScanCache::default();
        let inputs = [
            "a",
            "%",
            "\\",
            "{",
            "}",
            "\\begin{verbatim}",
            "\\end{itemize}",
            "\n",
        ];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        for step in 0..600 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let len = editor.text().len() as u64;
            let mut at = (seed % (len + 1)) as usize;
            // Metà dei passi vicino alla fine, come chi scrive in fondo.
            if step % 2 == 0 {
                at = editor
                    .text()
                    .len()
                    .saturating_sub((seed >> 20) as usize % 200);
            }
            while !editor.text().is_char_boundary(at) {
                at -= 1;
            }
            editor.set_selection(Selection::caret(ByteOffset(at as u64)));
            match (seed >> 33) % 5 {
                0 => {
                    editor.handle(Message::Key(KeyInput::new(Key::Backspace)));
                }
                _ => {
                    let input = inputs[((seed >> 40) % inputs.len() as u64) as usize];
                    editor.handle(Message::Key(KeyInput::text(input)));
                }
            }
            let caret = editor.selection().head.0 as usize;
            let before = &editor.text()[..caret];
            let expected = (
                latex_completion_blocked(before),
                open_environments_before(before),
            );
            assert_eq!(cache.scan(&editor, caret), expected, "passo {step}");
        }
    }

    /// Un editor nuovo (documento ricaricato) non riusa punti di un altro.
    #[test]
    fn cache_does_not_mix_editors() {
        let first = Editor::from_text(&"\\begin{a}\n".repeat(STEP / 5));
        let second = Editor::from_text(&"x\n".repeat(STEP));
        let mut cache = PrefixScanCache::default();
        let (_, envs) = cache.scan(&first, first.text().len());
        assert!(!envs.is_empty());
        let (_, envs) = cache.scan(&second, second.text().len());
        assert!(envs.is_empty());
    }
}
