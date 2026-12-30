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

/// Riconosce `\begin{env}` / `\end{env}` a `i` (byte) e restituisce
/// `(fine, is_begin, nome)`.
fn env_command_at(bytes: &[u8], i: usize) -> Option<(usize, bool, String)> {
    if bytes.get(i) != Some(&b'\\') {
        return None;
    }
    let (is_begin, word): (bool, &[u8]) = if bytes.get(i + 1..)?.starts_with(b"begin") {
        (true, b"begin")
    } else if bytes.get(i + 1..)?.starts_with(b"end") {
        (false, b"end")
    } else {
        return None;
    };
    let name_at = i + 1 + word.len();
    if bytes.get(name_at) != Some(&b'{') {
        return None;
    }
    let close = name_at + 1 + bytes[name_at + 1..].iter().position(|&b| b == b'}')?;
    let name = std::str::from_utf8(&bytes[name_at + 1..close])
        .ok()?
        .to_string();
    Some((close + 1, is_begin, name))
}

/// Stato di [`latex_completion_blocked`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct BlockedState {
    backslashes: usize,
    in_comment: bool,
    verbatim: Option<String>,
}

/// Stato di [`open_environments_before`]: ambienti aperti, dal più esterno.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct EnvState {
    stack: Vec<String>,
    backslashes: usize,
    in_comment: bool,
    verbatim: Option<String>,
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
    while i < bytes.len() {
        if i >= next_checkpoint && i + MARGIN <= bytes.len() {
            checkpoint(i, state);
            next_checkpoint = i + STEP;
        }
        let b = bytes[i];
        if state.in_comment {
            if b == b'\n' {
                state.in_comment = false;
                state.backslashes = 0;
            }
            i += 1;
            continue;
        }
        if let Some(open) = state.verbatim.clone() {
            if b == b'\\'
                && let Some((end, is_begin, name)) = env_command_at(bytes, i)
                && !is_begin
                && name.trim_end_matches('*') == open
            {
                state.verbatim = None;
                state.backslashes = 0;
                i = end;
                continue;
            }
            state.backslashes = 0;
            i += 1;
            continue;
        }
        if b == b'\\' {
            if state.backslashes.is_multiple_of(2)
                && let Some((end, is_begin, name)) = env_command_at(bytes, i)
                && oxi_latex::is_verbatim_environment(&name)
            {
                if is_begin {
                    state.verbatim = Some(name.trim_end_matches('*').to_string());
                }
                state.backslashes = 0;
                i = end;
                continue;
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
    while i < bytes.len() {
        if i >= next_checkpoint && i + MARGIN <= bytes.len() {
            checkpoint(i, state);
            next_checkpoint = i + STEP;
        }
        let b = bytes[i];
        if state.in_comment {
            if b == b'\n' {
                state.in_comment = false;
                state.backslashes = 0;
            }
            i += 1;
            continue;
        }
        if let Some(open) = state.verbatim.clone() {
            if b == b'\\'
                && let Some((end, is_begin, name)) = env_command_at(bytes, i)
                && !is_begin
                && name.trim_end_matches('*') == open
            {
                state.verbatim = None;
                if let Some(pos) = state.stack.iter().rposition(|item| item == &name) {
                    state.stack.truncate(pos);
                }
                state.backslashes = 0;
                i = end;
                continue;
            }
            state.backslashes = 0;
            i += 1;
            continue;
        }
        if b == b'\\' {
            if state.backslashes.is_multiple_of(2)
                && let Some((end, is_begin, name)) = env_command_at(bytes, i)
            {
                if is_begin {
                    if oxi_latex::is_verbatim_environment(&name) {
                        state.verbatim = Some(name.trim_end_matches('*').to_string());
                    }
                    state.stack.push(name);
                } else if let Some(pos) = state.stack.iter().rposition(|open| open == &name) {
                    state.stack.truncate(pos);
                }
                state.backslashes = 0;
                i = end;
                continue;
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

/// Blocco upstream: commento LaTeX (`%` non escapato) o corpo verbatim
/// ancora aperto prima del cursore. Scansione completa del prefisso.
#[cfg(test)]
pub(crate) fn latex_completion_blocked(before_caret: &str) -> bool {
    let mut state = BlockedState::default();
    scan_blocked(before_caret.as_bytes(), 0, &mut state, |_, _| {});
    state.verbatim.is_some() || state.in_comment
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
        (blocked.verbatim.is_some() || blocked.in_comment, envs.stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxi_editor::{ByteOffset, Key, KeyInput, Message, Selection};

    #[test]
    fn comments_and_verbatim_edge_cases() {
        assert!(latex_completion_blocked("\\begin{verbatim}\nx"));
        assert!(!latex_completion_blocked(
            "\\begin{verbatim}\nx\\end{verbatim}\n"
        ));
        assert!(latex_completion_blocked("\\begin{verbatim*}x"));
        assert!(!latex_completion_blocked("\\begin{comment}x\\end{comment}"));
        // Un \begin dentro un commento non apre nulla.
        assert!(!latex_completion_blocked("% \\begin{verbatim}\nx"));
        assert!(latex_completion_blocked("% commento"));
        // `\\` è un a capo e `%` che segue apre un commento; `\%` no.
        assert!(latex_completion_blocked("\\\\% commento"));
        assert!(!latex_completion_blocked("\\% non commento"));
        assert!(latex_completion_blocked("\\begin{lstlisting}% dentro"));

        assert_eq!(
            open_environments_before("\\begin{a}\\begin{b}"),
            vec!["b", "a"]
        );
        assert_eq!(
            open_environments_before("\\begin{a}\\begin{b}\\end{b}"),
            vec!["a"]
        );
        assert!(open_environments_before("% \\begin{itemize}\n").is_empty());
        assert_eq!(open_environments_before("\\begin{a}\\end"), vec!["a"]);
        assert!(open_environments_before("\\end{only}").is_empty());
        // I comandi dentro un verbatim non cambiano lo stack.
        assert!(
            open_environments_before("\\begin{verbatim}\\begin{fake}\\end{fake}\\end{verbatim}")
                .is_empty()
        );
        assert_eq!(
            open_environments_before("\\begin{a}\\begin{verbatim}\\begin{fake}"),
            vec!["verbatim", "a"]
        );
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
            let len = editor.len_bytes() as u64;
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
        let (_, envs) = cache.scan(&first, first.len_bytes());
        assert!(!envs.is_empty());
        let (_, envs) = cache.scan(&second, second.len_bytes());
        assert!(envs.is_empty());
    }
}
