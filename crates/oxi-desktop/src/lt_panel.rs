//! LanguageTool locale (P-10), come `plugins/language_tool_plugin.py` di
//! upstream: con «Attiva controllo LanguageTool» il documento attivo è
//! ricontrollato 900 ms dopo l'ultima modifica e al cambio di scheda; i
//! problemi sono sottolineati in ambra nell'editor ed elencati nella
//! scheda «LanguageTool» del pannello in basso (stato, `riga:colonna -
//! messaggio`, clic per selezionare); il menu contestuale propone
//! «Sostituisci con: …» e «Seleziona nel documento». I documenti di
//! codice sono saltati, LaTeX è mascherato (`oxi_plugin::languagetool`),
//! un documento oltre il limite di caratteri non viene inviato.
//!
//! Meglio di upstream: le sottolineature seguono il testo mentre si
//! scrive (quelle toccate dalla modifica spariscono, le altre si
//! spostano) invece di restare dove erano fino al controllo seguente;
//! le correzioni si applicano anche dal pannello con un clic; gli
//! indirizzi web non vengono segnalati come errori.

use oxi_plugin::languagetool::{self, Match};

use super::*;

pub const TAB: usize = 7;
pub const PANEL: u8 = 18;
const MIN_HEIGHT: u16 = 200;
/// Righe mostrate nel pannello (il resto resta sottolineato nel testo).
const LIST_MAX: usize = 500;
const LATEX_EXTENSIONS: [&str; 7] = ["tex", "latex", "ltx", "sty", "cls", "dtx", "bib"];
/// Linguaggi trattati come prosa anche se evidenziati come codice.
const PROSE_CODE: [&str; 8] = [
    "rst",
    "restructuredtext",
    "asciidoc",
    "org",
    "textile",
    "mediawiki",
    "creole",
    "text",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    /// Byte nel testo attuale del documento.
    pub start: usize,
    pub end: usize,
    /// Riga e colonna (in caratteri), da 1.
    pub line: usize,
    pub col: usize,
    pub message: String,
    pub short: String,
    pub replacements: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Lt {
    pub diags: Vec<Diag>,
    /// Scheda a cui si riferiscono `diags`.
    pub tab: Option<TabId>,
    /// Testo e revisione su cui valgono `diags`.
    snapshot: String,
    rev: u64,
    /// Ultima (scheda, revisione) vista: un cambio pianifica un controllo.
    seen: Option<(TabId, u64)>,
    was_enabled: bool,
    generation: u64,
    running: bool,
    pending: bool,
    /// Richiesta in corso: scheda, revisione, testo, caratteri di prosa.
    request: Option<(TabId, u64, String, Vec<bool>)>,
    pub status: String,
    pub selected: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Fire(u64),
    Done(u64, Result<Vec<Match>, String>),
    Select(usize),
    Replace(usize, String),
    Recheck,
    Enable,
}

// ── Stato del documento ──────────────────────────────────────────────────

fn is_latex(state: &State, tab: TabId) -> bool {
    state
        .documents
        .get(&tab)
        .is_some_and(|e| e.highlight_mode() == HighlightMode::Latex)
        || path_of(state, tab).is_some_and(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| LATEX_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        })
}

fn path_of(state: &State, tab: TabId) -> Option<PathBuf> {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|t| t.id == tab)
        .and_then(|t| t.path.clone())
}

/// Prosa da controllare: testo, LaTeX, Markdown, Typst e pochi formati
/// di markup; il codice no (`_is_prose_editor`).
fn is_prose(state: &State, tab: TabId) -> bool {
    if is_latex(state, tab) {
        return true;
    }
    match state.documents.get(&tab).map(|e| e.highlight_mode()) {
        Some(HighlightMode::Code(language)) => PROSE_CODE.contains(&language.alias),
        Some(_) => true,
        None => false,
    }
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

fn locate(text: &str, starts: &[usize], byte: usize) -> (usize, usize) {
    let line = starts.partition_point(|&s| s <= byte).saturating_sub(1);
    let col = text[starts[line]..byte.min(text.len())].chars().count();
    (line + 1, col + 1)
}

/// Porta i suggerimenti dal testo controllato a quello attuale: restano
/// quelli prima e dopo la parte cambiata, spostati; quelli toccati no.
fn rebase(diags: &mut Vec<Diag>, old: &str, new: &str) {
    if old == new {
        return;
    }
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let mut prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let room = a.len().min(b.len()) - prefix;
    let mut suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(room)
        .take_while(|(x, y)| x == y)
        .count();
    while !old.is_char_boundary(a.len() - suffix) || !new.is_char_boundary(b.len() - suffix) {
        suffix -= 1;
    }
    let changed_end = a.len() - suffix;
    diags.retain_mut(|d| {
        // Anche una modifica a contatto cambia la parola.
        if d.end < prefix {
            true
        } else if d.start > changed_end {
            d.start = d.start + b.len() - a.len();
            d.end = d.end + b.len() - a.len();
            true
        } else {
            false
        }
    });
    let starts = line_starts(new);
    for d in diags.iter_mut() {
        (d.line, d.col) = locate(new, &starts, d.start);
    }
}

/// Suggerimenti validi sul testo attuale della scheda `tab` (chiamata da
/// `update_editor_diagnostics`).
pub fn current(state: &mut State, tab: TabId) -> &[Diag] {
    let Some(editor) = state.documents.get(&tab) else {
        return &[];
    };
    let lt = &mut state.lt;
    if lt.tab != Some(tab) {
        return &[];
    }
    if lt.rev != editor.revision() {
        let new = editor.text();
        rebase(&mut lt.diags, &lt.snapshot, new);
        lt.snapshot = new.to_string();
        lt.rev = editor.revision();
        lt.selected = None;
    }
    &state.lt.diags
}

/// Dopo una modifica: le sole ondulate LanguageTool seguono il testo
/// subito (le altre diagnostiche hanno i loro tempi).
fn follow_edit(state: &mut State, tab: TabId) {
    let count = state.lt.diags.len();
    let grammar = lt_grammar(current(state, tab));
    if state.lt.diags.len() != count {
        state.lt.status = match state.lt.diags.len() {
            0 => "Nessun problema rilevato".into(),
            n => format!("{n} suggerimenti LanguageTool"),
        };
    }
    if let Some(editor) = state.documents.get_mut(&tab) {
        let mut diags: Vec<oxi_editor::Diagnostic> = editor
            .diagnostics()
            .iter()
            .filter(|d| d.kind != oxi_editor::DiagKind::Grammar)
            .copied()
            .collect();
        diags.extend(grammar);
        editor.set_diagnostics(diags);
    }
}

fn clear(state: &mut State) {
    state.lt.diags.clear();
    state.lt.tab = None;
    state.lt.snapshot.clear();
    state.lt.selected = None;
}

// ── Pianificazione ───────────────────────────────────────────────────────

fn schedule(state: &mut State, delay: u64) -> Task<Msg> {
    state.lt.generation += 1;
    let generation = state.lt.generation;
    Task::perform(
        async move {
            std::thread::sleep(std::time::Duration::from_millis(delay));
        },
        move |()| Msg::Lt(Edit::Fire(generation)),
    )
}

/// Dopo ogni messaggio: attivazione/disattivazione e modifiche del
/// documento attivo pianificano un controllo.
pub fn after_update(state: &mut State) -> Task<Msg> {
    let enabled = state.settings.languagetool_enabled();
    if enabled != state.lt.was_enabled {
        state.lt.was_enabled = enabled;
        state.lt.seen = None;
        if !enabled {
            state.lt.generation += 1;
            state.lt.pending = false;
            clear(state);
            state.lt.status = "LanguageTool disattivato".into();
            state.panels.set_panel(PANEL, false);
            if !state.panels.has_dock_layout() && state.panels.bottom_tab == TAB {
                state.panels.bottom_open = false;
            }
            state.update_editor_diagnostics();
            return Task::none();
        }
        state.lt.status = "LanguageTool attivo; controllo in preparazione...".into();
    }
    if !enabled {
        return Task::none();
    }
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(rev) = state.documents.get(&tab).map(|e| e.revision()) else {
        return Task::none();
    };
    if state.lt.seen == Some((tab, rev)) {
        return Task::none();
    }
    if state.lt.seen.is_some_and(|(t, _)| t != tab) {
        clear(state);
        state.update_editor_diagnostics();
    } else if state.lt.tab == Some(tab) && !state.lt.diags.is_empty() {
        follow_edit(state, tab);
    }
    state.lt.seen = Some((tab, rev));
    schedule(state, languagetool::CHECK_DELAY_MS)
}

fn fire(state: &mut State) -> Task<Msg> {
    if !state.settings.languagetool_enabled() {
        return Task::none();
    }
    if state.lt.running {
        state.lt.pending = true;
        return Task::none();
    }
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let skip = |state: &mut State, status: String| {
        clear(state);
        state.lt.status = status;
        state.update_editor_diagnostics();
        Task::none()
    };
    if !is_prose(state, tab) {
        return skip(
            state,
            "Controllo LanguageTool saltato: documento non di prosa".into(),
        );
    }
    let Some(editor) = state.documents.get(&tab) else {
        return Task::none();
    };
    let text = editor.text().to_string();
    let rev = editor.revision();
    let max = usize::try_from(state.settings.languagetool_max_chars()).unwrap_or(100_000);
    let count = text.chars().count();
    if count > max {
        return skip(
            state,
            format!("Documento troppo grande per LanguageTool ({count} > {max} caratteri)"),
        );
    }
    if text.trim().is_empty() {
        return skip(state, "Documento vuoto".into());
    }
    let latex = is_latex(state, tab);
    let (masked, mut visible) = if latex {
        languagetool::mask_latex(&text)
    } else {
        (text.clone(), vec![true; count])
    };
    let masked = languagetool::mask_urls(&masked, &mut visible);
    if masked.trim().is_empty() {
        return skip(
            state,
            if latex {
                "Nessuna prosa da controllare nel documento LaTeX".into()
            } else {
                "Documento vuoto".into()
            },
        );
    }
    let settings = &state.settings;
    // Come il plugin: la variabile d'ambiente prima delle impostazioni.
    let endpoint = std::env::var("OXIPAD_LANGUAGETOOL_URL")
        .ok()
        .filter(|e| !e.trim().is_empty())
        .or_else(|| Some(settings.languagetool_endpoint()).filter(|e| !e.trim().is_empty()))
        .unwrap_or_else(|| languagetool::DEFAULT_ENDPOINT.to_string());
    let language = settings.languagetool_language();
    let auto_start = settings.languagetool_auto_start();
    let command = settings.languagetool_command();
    state.lt.running = true;
    state.lt.request = Some((tab, rev, text, visible));
    state.lt.status = "LanguageTool sta controllando il documento...".into();
    let generation = state.lt.generation;
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(languagetool::check(
            &endpoint, &language, &masked, auto_start, &command,
        ));
    });
    Task::perform(receiver, move |r| {
        Msg::Lt(Edit::Done(
            generation,
            r.unwrap_or_else(|_| Err("controllo interrotto".into())),
        ))
    })
}

fn done(state: &mut State, generation: u64, result: Result<Vec<Match>, String>) -> Task<Msg> {
    state.lt.running = false;
    let request = state.lt.request.take();
    if generation != state.lt.generation || !state.settings.languagetool_enabled() {
        // Il testo è cambiato nel frattempo: si ricontrolla subito.
        if std::mem::take(&mut state.lt.pending) {
            return schedule(state, 100);
        }
        return Task::none();
    }
    let Some((tab, rev, text, visible)) = request else {
        return Task::none();
    };
    let matches = match result {
        Ok(matches) => matches,
        Err(error) => {
            clear(state);
            state.lt.status = format!(
                "LanguageTool non raggiungibile. Avvia il server o controlla le impostazioni. ({error})"
            );
            state.update_editor_diagnostics();
            return Task::none();
        }
    };
    let bytes: Vec<usize> = text
        .char_indices()
        .map(|(b, _)| b)
        .chain(std::iter::once(text.len()))
        .collect();
    let starts = line_starts(&text);
    let diags: Vec<Diag> = matches
        .into_iter()
        .filter_map(|m| {
            let end_offset = m.offset.checked_add(m.length)?;
            if end_offset > visible.len() {
                return None;
            }
            if !visible[m.offset..end_offset].iter().all(|v| *v) {
                return None;
            }
            Some((m, end_offset))
        })
        .map(|(m, end_offset)| {
            let (start, end) = (bytes[m.offset], bytes[end_offset]);
            let (line, col) = locate(&text, &starts, start);
            Diag {
                start,
                end,
                line,
                col,
                message: m.message,
                short: m.short_message,
                replacements: m.replacements,
            }
        })
        .collect();
    state.lt.status = match diags.len() {
        0 => "Nessun problema rilevato".into(),
        n => format!("{n} suggerimenti LanguageTool"),
    };
    state.lt.diags = diags;
    state.lt.tab = Some(tab);
    state.lt.snapshot = text;
    state.lt.rev = rev;
    state.lt.selected = None;
    state.update_editor_diagnostics();
    Task::none()
}

/// Plugin › LanguageTool locale › Controlla documento corrente: attiva
/// se serve, mostra il pannello e controlla subito.
pub fn check_now(state: &mut State) -> Task<Msg> {
    if !state.settings.languagetool_enabled() {
        state.settings.toggle_languagetool_enabled();
        state.lt.was_enabled = true;
        state.lt.status = "LanguageTool attivo; controllo in preparazione...".into();
    }
    show(state);
    state.lt.seen = state
        .active()
        .and_then(|tab| state.documents.get(&tab).map(|e| (tab, e.revision())));
    schedule(state, 0)
}

/// Mostra la scheda (anche all'attivazione dal menu, come il dock).
pub fn show(state: &mut State) {
    ensure_dock_layout(state);
    state.panels.activate_panel(PANEL);
    state.panels.bottom_height = state.panels.bottom_height.max(MIN_HEIGHT);
}

/// Impostazioni salvate: nuovo controllo.
pub fn settings_changed(state: &mut State) {
    state.lt.seen = None;
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Fire(generation) => {
            if generation == state.lt.generation {
                return fire(state);
            }
        }
        Edit::Done(generation, result) => return done(state, generation, result),
        Edit::Recheck => {
            state.lt.seen = None;
            return schedule(state, 0);
        }
        Edit::Enable => {
            state.settings.toggle_languagetool_enabled();
            return after_update(state);
        }
        Edit::Select(index) => {
            let Some(tab) = state.lt.tab else {
                return Task::none();
            };
            if state.active() != Some(tab) {
                let _ = crate::update(state, Msg::Tab(tab));
            }
            let Some((start, end)) = current(state, tab).get(index).map(|d| (d.start, d.end))
            else {
                return Task::none();
            };
            state.lt.selected = Some(index);
            if let Some(editor) = state.documents.get_mut(&tab) {
                editor.set_selection(Selection {
                    anchor: ByteOffset(start as u64),
                    head: ByteOffset(end as u64),
                });
                editor.ensure_cursor_visible();
            }
            state.set_editor_keyboard(true);
        }
        Edit::Replace(index, value) => {
            let Some(tab) = state.lt.tab else {
                return Task::none();
            };
            let Some((start, end)) = current(state, tab).get(index).map(|d| (d.start, d.end))
            else {
                return Task::none();
            };
            state.edit_tab(tab, |source, _| {
                (end <= source.len()).then(|| textops::Edit {
                    start,
                    end,
                    text: value.clone(),
                    selection: (start + value.len(), start + value.len()),
                })
            });
            follow_edit(state, tab);
        }
    }
    Task::none()
}

/// `(inizio, fine, messaggio, correzioni)` per il menu contestuale.
pub type Entry = (usize, usize, String, Vec<String>);

/// Voci per il menu contestuale al cursore: `(inizio, fine, messaggio,
/// correzioni)`; `None` se non c'è un controllo valido per la scheda.
pub fn entries_at(state: &State, tab: TabId, caret: usize) -> Option<Vec<Entry>> {
    let lt = &state.lt;
    let current = state.documents.get(&tab).map(|e| e.revision());
    if lt.tab != Some(tab) || current != Some(lt.rev) {
        return None;
    }
    Some(
        lt.diags
            .iter()
            .filter(|d| d.start <= caret && caret <= d.end)
            .map(|d| (d.start, d.end, d.message.clone(), d.replacements.clone()))
            .collect(),
    )
}

// ── Vista ────────────────────────────────────────────────────────────────

fn small<'a>(c: Chrome, label: String, msg: Msg) -> Element<'a, Msg> {
    iced::widget::button(text(label).size(12).color(c.text))
        .on_press(msg)
        .padding(Padding::from([3.0, 8.0]))
        .style(chrome_button_style(c, 4.0))
        .into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let lt = &state.lt;
    let enabled = state.settings.languagetool_enabled();
    let mut top = iced::widget::row![
        text(if lt.status.is_empty() {
            "LanguageTool non attivo".to_string()
        } else {
            lt.status.clone()
        })
        .size(12)
        .color(c.text)
        .width(Length::Fill)
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    if enabled {
        top = top.push(small(c, "Ricontrolla".into(), Msg::Lt(Edit::Recheck)));
    } else {
        top = top.push(small(
            c,
            "Attiva controllo LanguageTool".into(),
            Msg::Lt(Edit::Enable),
        ));
    }
    top = top.push(small(c, "Impostazioni...".into(), Msg::LtOpen));
    let mut list = iced::widget::column![].spacing(1);
    for (index, d) in lt.diags.iter().enumerate().take(LIST_MAX) {
        let mut label = format!(
            "{}:{} - {}",
            d.line,
            d.col,
            if d.short.is_empty() {
                &d.message
            } else {
                &d.short
            }
        );
        if !d.short.is_empty() && d.short != d.message {
            label.push_str(&format!(" - {}", d.message));
        }
        let selected = lt.selected == Some(index);
        let mut line = iced::widget::row![
            iced::widget::button(text(label).size(12).color(c.text))
                .on_press(Msg::Lt(Edit::Select(index)))
                .width(Length::Fill)
                .padding(Padding::from([2.0, 6.0]))
                .style(move |_, status| iced::widget::button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgba8(220, 160, 40, 0.35)
                    } else if matches!(status, iced::widget::button::Status::Hovered) {
                        c.panel_alt
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: c.text,
                    ..Default::default()
                })
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        for value in d.replacements.iter().take(4) {
            line = line.push(small(
                c,
                format!("→ {value}"),
                Msg::Lt(Edit::Replace(index, value.clone())),
            ));
        }
        list = list.push(line);
    }
    if lt.diags.len() > LIST_MAX {
        list = list.push(
            text(format!(
                "… altri {} suggerimenti sottolineati nel testo",
                lt.diags.len() - LIST_MAX
            ))
            .size(11)
            .color(c.text_dim),
        );
    }
    iced::widget::column![
        top,
        scrollable(list.width(Length::Fill)).height(Length::Fill),
        text("Clic su un suggerimento per selezionarlo nel documento, su «→» per applicare la correzione.")
            .size(10)
            .color(c.text_dim),
    ]
    .spacing(6)
    .padding(6)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(start: usize, end: usize) -> Diag {
        Diag {
            start,
            end,
            line: 0,
            col: 0,
            message: String::new(),
            short: String::new(),
            replacements: Vec::new(),
        }
    }

    fn found(offset: usize, length: usize, fix: &str) -> Match {
        Match {
            offset,
            length,
            message: "Possibile errore di ortografia".into(),
            short_message: "Ortografia".into(),
            rule_id: "R".into(),
            category: "TYPOS".into(),
            replacements: vec![fix.into()],
        }
    }

    #[test]
    fn check_underlines_lists_follows_edits_and_fixes() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("lt-flusso");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        state.settings.set_languagetool(
            "http://127.0.0.1:9/v2/check",
            "languagetool",
            "it",
            100_000,
        );
        if state.settings.languagetool_auto_start() {
            state.settings.toggle_languagetool_auto_start();
        }
        let tab = state.active().unwrap();
        state.edit_tab(tab, |source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: "Città bela.\nUn esempio sbagliatto qui.\n".into(),
                selection: (0, 0),
            })
        });
        let _ = check_now(&mut state);
        assert!(state.settings.languagetool_enabled());
        assert!(state.panels.panel_open(PANEL));
        let _ = fire(&mut state);
        assert!(state.lt.running && state.lt.request.is_some());
        let generation = state.lt.generation;
        // «bela» (caratteri 6..10) e «sbagliatto» (23..33).
        let _ = done(
            &mut state,
            generation,
            Ok(vec![found(6, 4, "bella"), found(23, 10, "sbagliato")]),
        );
        assert_eq!(state.lt.status, "2 suggerimenti LanguageTool");
        let d = &state.lt.diags[1];
        assert_eq!(
            (d.start, d.end, d.line, d.col),
            (24, 34, 2, 12),
            "byte dopo «à»"
        );
        let grammar: Vec<(u64, u64)> = state
            .active_editor()
            .unwrap()
            .diagnostics()
            .iter()
            .filter(|d| d.kind == oxi_editor::DiagKind::Grammar)
            .map(|d| (d.start, d.end))
            .collect();
        assert_eq!(grammar, vec![(7, 11), (24, 34)]);
        let entries = entries_at(&state, tab, 9).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].3, vec!["bella".to_string()]);
        // Scrivere all'inizio sposta le sottolineature.
        state.edit_tab(tab, |_, _| {
            Some(textops::Edit {
                start: 0,
                end: 0,
                text: "La ".into(),
                selection: (3, 3),
            })
        });
        let _ = after_update(&mut state);
        let spans: Vec<(usize, usize)> = state.lt.diags.iter().map(|d| (d.start, d.end)).collect();
        assert_eq!(spans, vec![(10, 14), (27, 37)]);
        let drawn: Vec<(u64, u64)> = state
            .active_editor()
            .unwrap()
            .diagnostics()
            .iter()
            .filter(|d| d.kind == oxi_editor::DiagKind::Grammar)
            .map(|d| (d.start, d.end))
            .collect();
        assert_eq!(drawn, vec![(10, 14), (27, 37)], "ondulate spostate subito");
        // Correzione dal pannello.
        let _ = update(&mut state, Edit::Replace(1, "sbagliato".into()));
        assert_eq!(
            state.active_editor().unwrap().text(),
            "La Città bela.\nUn esempio sbagliato qui.\n"
        );
        assert_eq!(
            state.lt.diags.len(),
            1,
            "la parola corretta non è più sottolineata"
        );
        let _ = update(&mut state, Edit::Select(0));
        let sel = state.active_editor().unwrap().selection();
        assert_eq!((sel.anchor.0, sel.head.0), (10, 14));
        // Disattivare toglie tutto e chiude la scheda.
        state.settings.toggle_languagetool_enabled();
        let _ = after_update(&mut state);
        assert!(state.lt.diags.is_empty() && !state.panels.panel_open(PANEL));
        assert!(
            !state
                .active_editor()
                .unwrap()
                .diagnostics()
                .iter()
                .any(|d| d.kind == oxi_editor::DiagKind::Grammar)
        );
    }

    #[test]
    fn latex_markup_is_not_reported_and_code_is_skipped() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("lt-latex");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        state.settings.set_languagetool(
            "http://127.0.0.1:9/v2/check",
            "languagetool",
            "it",
            100_000,
        );
        let tex = env.file("a.tex");
        std::fs::write(&tex, "\\label{sbaglio} Testo erore.\n").unwrap();
        assert!(state.open_path_at(tex, 1, 1));
        let _ = check_now(&mut state);
        let _ = fire(&mut state);
        let generation = state.lt.generation;
        // Un errore nell'etichetta (mascherata) e uno nella prosa.
        let _ = done(
            &mut state,
            generation,
            Ok(vec![found(7, 7, "x"), found(22, 5, "errore")]),
        );
        let words: Vec<&str> = state
            .lt
            .diags
            .iter()
            .map(|d| &state.active_editor().unwrap().text()[d.start..d.end])
            .collect();
        assert_eq!(words, vec!["erore"]);
        // Codice: saltato.
        let rs = env.file("b.rs");
        std::fs::write(&rs, "fn main() {}\n").unwrap();
        assert!(state.open_path_at(rs, 1, 1));
        let _ = fire(&mut state);
        assert_eq!(
            state.lt.status,
            "Controllo LanguageTool saltato: documento non di prosa"
        );
        assert!(state.lt.diags.is_empty());
    }

    #[test]
    fn rebase_moves_untouched_and_drops_edited() {
        let old = "uno due tre\nquattro cinque";
        let mut diags = vec![diag(0, 3), diag(4, 7), diag(12, 19), diag(20, 26)];
        // «due» → «dueee»: la seconda sparisce, le altre restano/si spostano.
        rebase(&mut diags, old, "uno dueee tre\nquattro cinque");
        let spans: Vec<(usize, usize, usize, usize)> = diags
            .iter()
            .map(|d| (d.start, d.end, d.line, d.col))
            .collect();
        assert_eq!(spans, vec![(0, 3, 1, 1), (14, 21, 2, 1), (22, 28, 2, 9)]);
        // Lettere accentate: i confini restano sui caratteri.
        let mut diags = vec![diag(8, 13), diag(10, 16)];
        rebase(&mut diags, "è così: città", "è cosà: città");
        let spans: Vec<(usize, usize)> = diags.iter().map(|d| (d.start, d.end)).collect();
        assert_eq!(spans, vec![(10, 16)], "quella a contatto sparisce");
    }
}
