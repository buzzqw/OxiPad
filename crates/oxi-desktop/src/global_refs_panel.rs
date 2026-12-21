//! Pannello inferiore «Riferimenti» (scheda 8): definizioni `\label` del
//! progetto LaTeX raccolte con `LatexIndex`/`active_latex_sources`, con
//! filtro testuale e righe cliccabili (apre il file e va alla riga).
//! Sostituisce l'info dialog statico «Riferimenti LaTeX globali».

use iced::widget::{column, row};

use super::*;

pub const TAB: usize = 8;
pub const PANEL: u8 = 19;
const MIN_HEIGHT: u16 = 200;
const ROW_H: f32 = 20.0;
const LIST_ID: &str = "oxipad-global-refs-list";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefEntry {
    pub key: String,
    pub file: Option<PathBuf>,
    /// Riga 0-based nel file.
    pub line: usize,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Refresh,
    Filter(String),
    Activate(usize),
    Scroll(f32, f32),
}

#[derive(Debug, Default)]
pub struct GlobalRefs {
    pub loaded: bool,
    pub entries: Vec<RefEntry>,
    /// Indici in `entries` dopo il filtro, ricalcolati solo al cambio
    /// di filtro/dati (mai per frame).
    pub visible: Vec<usize>,
    pub filter: String,
    pub selected: Option<usize>,
    pub scroll: f32,
    pub view_h: f32,
}

/// Indici delle voci che corrispondono al filtro (chiave o percorso).
pub fn filtered_indices(entries: &[RefEntry], filter: &str) -> Vec<usize> {
    let needle = filter.trim().to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            needle.is_empty()
                || entry.key.to_lowercase().contains(&needle)
                || entry
                    .file
                    .as_ref()
                    .is_some_and(|path| path.display().to_string().to_lowercase().contains(&needle))
        })
        .map(|(index, _)| index)
        .collect()
}

fn rebuild_visible(refs: &mut GlobalRefs) {
    refs.visible = filtered_indices(&refs.entries, &refs.filter);
    if refs
        .selected
        .is_some_and(|sel| !refs.visible.contains(&sel))
    {
        refs.selected = None;
    }
}

/// File `.bib` referenziati nel sorgente (`\bibliography{a,b}`,
/// `\addbibresource{x.bib}`), con il nome così scritto nel documento.
pub fn bibliography_files(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |name: &str| {
        let name = name.trim().trim_matches(['{', '}', ' ', '"']).to_string();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    };
    let bytes = text.as_bytes();
    for (needle, separator) in [
        ("\\bibliography{", true),
        ("\\addbibresource{", false),
        ("\\addglobalbib{", false),
    ] {
        let mut from = 0;
        while let Some(found) = text[from..].find(needle) {
            let start = from + found + needle.len();
            let Some(close) = text[start..].find('}') else {
                break;
            };
            let body = &text[start..start + close];
            if separator {
                for item in body.split(',') {
                    push(item);
                }
            } else {
                push(body);
            }
            from = start + close;
            if from >= bytes.len() {
                break;
            }
        }
    }
    out
}

/// Voci `@tipo{chiave,` di un file BibTeX con riga 0-based.
pub fn bib_entries(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (line, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start();
        if !trimmed.starts_with('@') {
            continue;
        }
        let Some(open) = trimmed.find('{') else {
            continue;
        };
        // Salta tipi di commento (@comment, @preamble, @string).
        let kind = trimmed[1..open].trim().to_ascii_lowercase();
        if matches!(kind.as_str(), "comment" | "preamble" | "string") {
            continue;
        }
        let rest = &trimmed[open + 1..];
        let key: String = rest
            .chars()
            .take_while(|ch| *ch != ',' && *ch != '}' && !ch.is_whitespace())
            .collect();
        if !key.is_empty() {
            out.push((key, line));
        }
    }
    out
}

fn bib_entries_push(list: &mut Vec<RefEntry>, key: String, file: PathBuf, line: usize) {
    if !list
        .iter()
        .any(|entry| entry.key == key && entry.file.as_ref() == Some(&file))
    {
        list.push(RefEntry {
            key,
            file: Some(file),
            line,
        });
    }
}

/// Raccolta definizioni dal progetto attivo. Falso se il documento non
/// è LaTeX (come il vecchio info dialog: solo messaggio di stato).
fn populate(state: &mut State) -> bool {
    let Some((path, text, files)) = state.active_latex_sources() else {
        state.status = "Il documento non è LaTeX".to_string();
        return false;
    };
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    let mut bib_list = Vec::new();
    for file in files {
        let Ok(canonical) = file.canonicalize() else {
            continue;
        };
        if !seen.insert(canonical) {
            continue;
        }
        let is_current = path
            .as_ref()
            .and_then(|path| path.canonicalize().ok())
            .zip(file.canonicalize().ok())
            .is_some_and(|(a, b)| a == b);
        let content = if is_current {
            text.clone()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        let bib_names = bibliography_files(&content);
        if !bib_names.is_empty() {
            let base = file.parent().unwrap_or(Path::new("."));
            for name in bib_names {
                let candidate = if Path::new(&name).is_absolute() {
                    PathBuf::from(&name)
                } else {
                    base.join(&name)
                };
                let candidate = if candidate.extension().is_some() {
                    candidate
                } else {
                    candidate.with_extension("bib")
                };
                if let Ok(bib_text) = fs::read_to_string(&candidate) {
                    for (key, line) in bib_entries(&bib_text) {
                        bib_entries_push(&mut bib_list, key, candidate.clone(), line);
                    }
                }
            }
        }
        sources.push(IndexedSource::new(Some(file), content));
    }
    let index = LatexIndex::build(sources, path.clone());
    let mut entries: Vec<RefEntry> = index
        .definitions
        .iter()
        .map(|item| RefEntry {
            key: item.key.clone(),
            file: item.file.clone(),
            line: item.line,
        })
        .collect();
    entries.extend(bib_list);
    state.global_refs.entries = entries;
    state.global_refs.selected = None;
    state.global_refs.scroll = 0.0;
    rebuild_visible(&mut state.global_refs);
    true
}

fn show(state: &mut State) {
    state.global_refs.loaded = true;
    ensure_dock_layout(state);
    state.panels.activate_panel(PANEL);
    state.panels.bottom_height = state.panels.bottom_height.max(MIN_HEIGHT);
}

/// Azione di menu: apre (popolando) o chiude il pannello, come il
/// checkable upstream di prima.
pub fn toggle(state: &mut State) {
    if state.panels.panel_open(PANEL) {
        state.panels.set_panel(PANEL, false);
        if !state.panels.has_dock_layout() && state.panels.bottom_tab == TAB {
            state.panels.bottom_open = false;
        }
        state.set_editor_keyboard(true);
        return;
    }
    if populate(state) {
        show(state);
    }
}

fn open(state: &mut State) {
    if !state.global_refs.loaded && !populate(state) {
        return;
    }
    show(state);
}

fn activate(state: &mut State, index: usize) {
    let Some(entry) = state.global_refs.entries.get(index).cloned() else {
        return;
    };
    state.global_refs.selected = Some(index);
    let Some(file) = entry.file.clone() else {
        state.status = format!("Etichetta senza file: {}", entry.key);
        return;
    };
    if !state.open_path_at(file, entry.line as u64 + 1, 1) {
        state.status = format!("File non trovato per \\label{{{}}}", entry.key);
        return;
    }
    // Seleziona la chiave nella riga, se presente.
    if let Some(editor) = state.active_editor_mut() {
        let line_text = editor.line_text(entry.line as u64).to_string();
        if let Some(at) = line_text.find(&entry.key) {
            let base = editor.offset_for(entry.line as u64, 0).0 as usize;
            editor.set_selection(Selection {
                anchor: ByteOffset((base + at) as u64),
                head: ByteOffset((base + at + entry.key.len()) as u64),
            });
            editor.ensure_cursor_visible();
        }
    }
    state.status = format!("{} — riga {}", entry.key, entry.line + 1);
    state.set_editor_keyboard(true);
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Open => open(state),
        Edit::Refresh => {
            if populate(state) {
                show(state);
            }
        }
        Edit::Filter(value) => {
            state.global_refs.filter = value;
            rebuild_visible(&mut state.global_refs);
        }
        Edit::Scroll(y, h) => {
            state.global_refs.scroll = y;
            state.global_refs.view_h = h;
        }
        Edit::Activate(index) => activate(state, index),
    }
    Task::none()
}

fn small<'a>(c: Chrome, label: impl Into<String>, msg: Msg) -> Element<'a, Msg> {
    iced::widget::button(text(label.into()).size(12).color(c.text))
        .on_press(msg)
        .padding(Padding::from([3.0, 8.0]))
        .style(chrome_button_style(c, 4.0))
        .into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let refs = &state.global_refs;
    if !refs.loaded {
        return container(
            iced::widget::tooltip(
                small(c, "Apri riferimenti", Msg::GlobalRefs(Edit::Open)),
                menu_view::tooltip_box(
                    "Raccoglie dal progetto LaTeX attivo tutte le definizioni \\label, anche \
                 nei file inclusi, e le elenca qui sotto pronte da aprire alla loro riga.",
                    c.panel_alt,
                    c.border,
                    c.text,
                ),
                iced::widget::tooltip::Position::Top,
            )
            .delay(std::time::Duration::from_millis(500))
            .gap(4),
        )
        .center(Length::Fill)
        .into();
    }
    let top = row![
        iced::widget::tooltip(
            text_input("Filtra etichette…", &refs.filter)
                .style(qt_line_edit_style(c))
                .on_input(|v| Msg::GlobalRefs(Edit::Filter(v)))
                .size(12)
                .width(Length::Fill)
                .padding(Padding::from([3.0, 8.0])),
            menu_view::tooltip_box(
                "Mostra solo le etichette la cui chiave o il cui percorso di file contiene \
                 il testo digitato, senza distinguere maiuscole e minuscole.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        iced::widget::tooltip(
            small(c, "↻", Msg::GlobalRefs(Edit::Refresh)),
            menu_view::tooltip_box(
                "Ricostruisce l'elenco rileggendo il documento attivo e gli altri file del \
                 progetto LaTeX (il testo corrente non salvato è incluso); selezione e \
                 scorrimento tornano all'inizio, il filtro digitato resta.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        text(format!(
            "{} / {} etichette",
            refs.visible.len(),
            refs.entries.len()
        ))
        .size(11)
        .color(c.text_dim),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    // Lista virtualizzata: solo la finestra visibile diventa widget.
    let total = refs.visible.len();
    let first = ((refs.scroll / ROW_H).floor().max(0.0) as usize).min(total);
    let shown = ((refs.view_h.max(400.0) / ROW_H).ceil() as usize + 2).min(total - first);
    let mut list = column![Space::new().height(Length::Fixed(first as f32 * ROW_H))].spacing(0);
    for &index in &refs.visible[first..first + shown] {
        let entry = &refs.entries[index];
        let file = entry
            .file
            .as_ref()
            .map_or_else(String::new, |path| path.display().to_string());
        let label = format!("{}  —  {}:{}", entry.key, file, entry.line + 1);
        let selected = refs.selected == Some(index);
        let tip = if entry.file.is_some() {
            format!(
                "Apre {} alla riga {} e seleziona la chiave \\label{{{}}} nel documento.",
                file,
                entry.line + 1,
                entry.key
            )
        } else {
            format!(
                "Etichetta senza file associato: il clic mostra solo «Etichetta senza \
                 file: {}» nella barra di stato.",
                entry.key
            )
        };
        list = list.push(
            iced::widget::tooltip(
                list_row_button(
                    c,
                    container(text(label).size(12).font(Font::MONOSPACE).color(c.text))
                        .height(Length::Fixed(ROW_H))
                        .width(Length::Fill)
                        .padding(Padding::from([0.0, 8.0]))
                        .clip(true),
                    selected,
                    None,
                    Msg::GlobalRefs(Edit::Activate(index)),
                ),
                menu_view::tooltip_box(&tip, c.panel_alt, c.border, c.text),
                iced::widget::tooltip::Position::Top,
            )
            .delay(std::time::Duration::from_millis(500))
            .gap(4),
        );
    }
    if total == 0 {
        list = list.push(
            container(
                text(if refs.entries.is_empty() {
                    "Nessuna etichetta nel progetto."
                } else {
                    "Nessuna etichetta corrisponde al filtro."
                })
                .size(11)
                .color(c.text_dim),
            )
            .padding(Padding::from([4.0, 8.0])),
        );
    }
    list = list.push(Space::new().height(Length::Fixed((total - first - shown) as f32 * ROW_H)));
    column![
        top,
        scrollable(list.width(Length::Fill))
            .id(LIST_ID)
            .on_scroll(|v| Msg::GlobalRefs(Edit::Scroll(v.absolute_offset().y, v.bounds().height,)))
            .height(Length::Fill),
    ]
    .spacing(4)
    .padding(6)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, file: &str, line: usize) -> RefEntry {
        RefEntry {
            key: key.to_string(),
            file: (!file.is_empty()).then(|| PathBuf::from(file)),
            line,
        }
    }

    #[test]
    fn filter_matches_key_and_path_case_insensitive() {
        let entries = vec![
            entry("sec:uno", "/tmp/a.tex", 2),
            entry("fig:x", "/tmp/b.tex", 5),
            entry("sec:due", "", 0),
        ];
        assert_eq!(filtered_indices(&entries, ""), vec![0, 1, 2]);
        assert_eq!(filtered_indices(&entries, "SEC"), vec![0, 2]);
        assert_eq!(filtered_indices(&entries, "b.tex"), vec![1]);
        assert!(filtered_indices(&entries, "zzz").is_empty());
    }

    #[test]
    fn toggle_opens_populates_and_closes_latex_panel() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("global-refs");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        toggle(&mut state);
        assert!(state.global_refs.loaded);
        assert!(state.panels.panel_open(PANEL));
        assert!(
            state
                .global_refs
                .entries
                .iter()
                .any(|entry| entry.key == "sec:uno"),
            "entries={:?}",
            state.global_refs.entries
        );
        toggle(&mut state);
        assert!(!state.panels.panel_open(PANEL), "secondo click chiude");
    }

    #[test]
    fn bibliography_files_and_entries_are_discovered() {
        let tex =
            "\\bibliography{refs, more}\\addbibresource{extra.bib}\\addbibresource{extra.bib}";
        assert_eq!(bibliography_files(tex), vec!["refs", "more", "extra.bib"]);
        let bib = "@comment{x}\n@article{knuth84,\n  title={Literate Programming}\n}\n@book{lamport94, title={LaTeX}}\n";
        assert_eq!(
            bib_entries(bib),
            vec![("knuth84".to_string(), 1), ("lamport94".to_string(), 4)]
        );
    }

    #[test]
    fn activate_opens_file_at_label_line() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("global-refs-goto");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        toggle(&mut state);
        let index = state
            .global_refs
            .entries
            .iter()
            .position(|entry| entry.key == "sec:uno")
            .unwrap();
        let _ = update(&mut state, Edit::Activate(index));
        let sel = state.active_editor().unwrap().selection();
        let text = state.active_editor().unwrap().text().to_string();
        assert_eq!(&text[sel.anchor.0 as usize..sel.head.0 as usize], "sec:uno");
        assert!(state.status.contains("sec:uno"));
    }
}
