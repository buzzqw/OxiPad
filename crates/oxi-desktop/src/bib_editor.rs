//! «LaTeX › Bibliografia › Editor BibTeX…» (P-17), come
//! `ui/bibtex_editor_dialog.py` dell'upstream 2.3.1: tabella delle voci con
//! chiave, tipo, autore, titolo, anno, rivista/atti, DOI e URL modificabili
//! nelle celle; «Aggiungi voce», «Elimina voce», «Salva», «Chiudi» con la
//! richiesta di salvare le modifiche. Il file è quello attivo se è un
//! `.bib`, altrimenti l'unico `.bib` della cartella, una scelta fra quelli
//! presenti o il dialogo di apertura.
//!
//! Meglio di upstream: salvare riscrive solo le voci cambiate e, dentro
//! queste, solo i campi toccati (macro, `{{Maiuscole}}` e concatenazioni
//! restano); filtro delle voci e ordinamento per colonna; chiavi doppie e
//! non valide in rosso, con il salvataggio bloccato se una chiave o un
//! tipo renderebbero il file illeggibile; se il `.bib` è aperto in una
//! scheda la modifica passa da lì (annullabile, niente conflitti con il
//! buffer); tabella virtualizzata per bibliografie da migliaia di voci.

use std::collections::{BTreeSet, HashMap};

use iced::widget::{column, row};
use oxi_bibtex::table::{self, Change, TableEntry};

use super::*;

const ROW_H: f32 = 30.0;
const NUM_W: f32 = 44.0;
const NEW_KEY_ID: &str = "oxipad-bib-editor-new-key";
const LIST_ID: &str = "oxipad-bib-editor-list";
const RED: Color = Color::from_rgb(0.88, 0.31, 0.31);
const HEADERS: [&str; 8] = [
    "Chiave",
    "Tipo",
    "Autore",
    "Titolo",
    "Anno",
    "Rivista / Atti",
    "DOI",
    "URL",
];
/// Larghezze relative delle colonne.
const PORTIONS: [u16; 8] = [6, 6, 10, 13, 3, 8, 6, 6];

#[derive(Debug, Clone)]
pub struct Row {
    pub entry: TableEntry,
    pub cells: [String; 8],
    initial: [String; 8],
}

impl Row {
    fn new(entry: TableEntry) -> Self {
        let cells = entry.cells();
        Self {
            entry,
            initial: cells.clone(),
            cells,
        }
    }

    fn changed(&self) -> bool {
        self.entry.span.is_none() || self.cells != self.initial
    }

    /// La voce con le celle cambiate applicate.
    fn edited(&self) -> TableEntry {
        let mut entry = self.entry.clone();
        for col in 0..8 {
            if self.entry.span.is_none() || self.cells[col] != self.initial[col] {
                entry.set_cell(col, &self.cells[col]);
            }
        }
        entry
    }
}

#[derive(Debug)]
pub struct BibEditor {
    pub path: PathBuf,
    /// Testo da cui vengono gli span.
    source: String,
    pub rows: Vec<Row>,
    deleted: Vec<(usize, usize)>,
    pub selected: BTreeSet<usize>,
    pub filter: String,
    pub sort: Option<(usize, bool)>,
    /// Indici di `rows` nell'ordine mostrato.
    pub visible: Vec<usize>,
    scroll: f32,
    view_h: f32,
    pub confirm_close: bool,
    pub status: String,
    /// L'ultima voce aggiunta (riceve il fuoco della chiave).
    added: Option<usize>,
}

impl BibEditor {
    pub fn dirty(&self) -> bool {
        !self.deleted.is_empty() || self.rows.iter().any(Row::changed)
    }

    fn duplicates(&self) -> HashMap<String, usize> {
        let mut count: HashMap<String, usize> = HashMap::new();
        for row in &self.rows {
            *count.entry(row.cells[0].trim().to_lowercase()).or_default() += 1;
        }
        count.retain(|_, n| *n > 1);
        count
    }

    fn refresh(&mut self) {
        let needle = self.filter.trim().to_lowercase();
        let words: Vec<&str> = needle.split_whitespace().collect();
        let mut visible: Vec<usize> = (0..self.rows.len())
            .filter(|&i| {
                words.is_empty() || {
                    let hay = self.rows[i].cells.join(" ").to_lowercase();
                    words.iter().all(|w| hay.contains(w))
                }
            })
            .collect();
        if let Some((col, ascending)) = self.sort {
            visible.sort_by(|&a, &b| {
                let (x, y) = (&self.rows[a].cells[col], &self.rows[b].cells[col]);
                let order = x.to_lowercase().cmp(&y.to_lowercase());
                if ascending { order } else { order.reverse() }
            });
        }
        self.visible = visible;
    }
}

#[derive(Debug, Clone)]
pub enum Edit {
    Picked(Option<PathBuf>),
    Cell(usize, usize, String),
    Select(usize),
    Filter(String),
    Sort(usize),
    Add,
    Delete,
    Save,
    Close,
    CloseAnswer(u8),
    Scroll(f32, f32),
}

// ── Apertura ─────────────────────────────────────────────────────────────

/// Il `.bib` da modificare, come `_open_bibtex_editor` di upstream.
pub fn start(state: &mut State) -> Task<Msg> {
    if let Some(path) = active_path(state) {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("bib"))
        {
            return open(state, path);
        }
        let mut found: Vec<PathBuf> = path
            .parent()
            .and_then(|dir| std::fs::read_dir(dir).ok())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bib")))
            .collect();
        found.sort();
        match found.len() {
            0 => {}
            1 => return open(state, found.remove(0)),
            _ => {
                state.chooser = Some(Chooser {
                    title: "Editor BibTeX — file della bibliografia".to_string(),
                    items: found
                        .iter()
                        .map(|p| {
                            p.file_name()
                                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                        })
                        .collect(),
                    kind: ChooserKind::BibEditorFile,
                    filter: String::new(),
                    data: found.iter().map(|p| p.display().to_string()).collect(),
                });
                return Task::none();
            }
        }
    }
    state.status = "Scegli il file della bibliografia (.bib)...".to_string();
    Task::perform(open_dialog(), |paths| {
        Msg::BibEditor(Edit::Picked(paths.into_iter().next()))
    })
}

fn open_tab(state: &State, path: &Path) -> Option<TabId> {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|t| t.path.as_deref().is_some_and(|p| same_file_path(p, path)))
        .map(|t| t.id)
        .filter(|tab| state.documents.contains_key(tab))
}

pub fn open(state: &mut State, path: PathBuf) -> Task<Msg> {
    // Se è aperto, il testo della scheda (anche non salvato).
    let source = match open_tab(state, &path) {
        Some(tab) => state.documents[&tab].text().to_string(),
        None => match std::fs::read(&path) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => text,
                Err(_) => {
                    state.status = format!(
                        "{}: non è UTF-8, aprilo nell'editor per convertirlo",
                        path.display()
                    );
                    return Task::none();
                }
            },
            Err(e) => {
                state.status = format!("{}: {e}", path.display());
                return Task::none();
            }
        },
    };
    let rows: Vec<Row> = table::load(&source).into_iter().map(Row::new).collect();
    let mut editor = BibEditor {
        path,
        source,
        rows,
        deleted: Vec::new(),
        selected: BTreeSet::new(),
        filter: String::new(),
        sort: None,
        visible: Vec::new(),
        scroll: 0.0,
        view_h: 400.0,
        confirm_close: false,
        status: String::new(),
        added: None,
    };
    editor.refresh();
    editor.status = format!("{} voci", editor.rows.len());
    state.bib_editor = Some(editor);
    state.set_editor_keyboard(false);
    Task::none()
}

// ── Salvataggio ──────────────────────────────────────────────────────────

fn save(state: &mut State) -> bool {
    let Some(ed) = state.bib_editor.as_mut() else {
        return false;
    };
    let edited: Vec<(usize, TableEntry)> = ed
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.changed())
        .map(|(i, row)| (i, row.edited()))
        .collect();
    if let Some(problem) = edited.iter().find_map(|(_, e)| table::invalid(e)) {
        ed.status = format!("Non salvato: {problem}");
        return false;
    }
    let mut changes: Vec<Change> = ed
        .deleted
        .iter()
        .map(|&(s, e)| Change::Delete(s, e))
        .collect();
    let chars: Vec<char> = if edited.iter().any(|(_, e)| e.span.is_some()) {
        ed.source.chars().collect()
    } else {
        Vec::new()
    };
    for (_, entry) in &edited {
        changes.push(match entry.span {
            // Stesso stile (rientro, allineamento) della voce originale.
            Some((s, e)) => {
                let original: String = chars[s.min(chars.len())..e.min(chars.len())]
                    .iter()
                    .collect();
                Change::Replace(s, e, entry.serialize_like(&original))
            }
            None => Change::Append(entry.serialize()),
        });
    }
    let text = table::apply(&ed.source, &changes);
    let path = ed.path.clone();
    let count = edited.len() + ed.deleted.len();
    let written = match open_tab(state, &path) {
        Some(tab) => {
            let changed = source_changed(state, tab, &text);
            if changed {
                state.edit_tab(tab, |source, sel| {
                    (source != text).then(|| textops::Edit {
                        start: 0,
                        end: source.len(),
                        text: text.clone(),
                        selection: (sel.1.min(text.len()), sel.1.min(text.len())),
                    })
                });
            }
            if !changed || state.save_tab(tab) {
                Ok(())
            } else {
                Err(state.status.clone())
            }
        }
        None => write_atomic(&path, &text).map_err(|error| error.to_string()),
    };
    let Some(ed) = state.bib_editor.as_mut() else {
        return false;
    };
    match written {
        Ok(()) => {
            let filter = std::mem::take(&mut ed.filter);
            let sort = ed.sort;
            ed.source = text;
            ed.rows = table::load(&ed.source).into_iter().map(Row::new).collect();
            ed.deleted.clear();
            ed.selected.clear();
            ed.added = None;
            ed.filter = filter;
            ed.sort = sort;
            ed.refresh();
            ed.status = format!("Salvato: {count} voci cambiate, {} in tutto", ed.rows.len());
            true
        }
        Err(e) => {
            ed.status = format!("Salvataggio non riuscito: {e}");
            false
        }
    }
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map_or_else(|| "bib".into(), |n| n.to_string_lossy().into_owned());
    let temp = dir.join(format!(
        ".{name}.oxipad-tmp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = oxi_build::temp::create_private(&temp)?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = file.set_permissions(meta.permissions());
    }
    if let Err(error) = file.write_all(text.as_bytes()) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })?;
    oxi_build::temp::sync_parent_dir(path);
    Ok(())
}

fn close_now(state: &mut State) {
    state.bib_editor = None;
    state.set_editor_keyboard(true);
}

// ── Aggiornamento ────────────────────────────────────────────────────────

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    if let Edit::Picked(path) = edit {
        return match path {
            Some(path) => open(state, path),
            None => Task::none(),
        };
    }
    let ctrl = state.key_modifiers.control() || state.key_modifiers.shift();
    let Some(ed) = state.bib_editor.as_mut() else {
        return Task::none();
    };
    match edit {
        Edit::Picked(_) => {}
        Edit::Cell(row, col, value) => {
            if let Some(r) = ed.rows.get_mut(row) {
                r.cells[col.min(7)] = value;
                ed.confirm_close = false;
            }
        }
        Edit::Select(row) => {
            if ctrl {
                if !ed.selected.remove(&row) {
                    ed.selected.insert(row);
                }
            } else {
                ed.selected = BTreeSet::from([row]);
            }
        }
        Edit::Filter(text) => {
            ed.filter = text;
            ed.refresh();
        }
        Edit::Sort(col) => {
            ed.sort = match ed.sort {
                Some((c, true)) if c == col => Some((col, false)),
                Some((c, false)) if c == col => None,
                _ => Some((col, true)),
            };
            ed.refresh();
        }
        Edit::Add => {
            let keys: std::collections::HashSet<String> =
                ed.rows.iter().map(|r| r.cells[0].clone()).collect();
            let key = (1..)
                .map(|n| format!("newkey{n}"))
                .find(|k| !keys.contains(k))
                .unwrap_or_default();
            ed.rows.push(Row::new(TableEntry::new(&key)));
            let index = ed.rows.len() - 1;
            ed.filter.clear();
            ed.refresh();
            ed.selected = BTreeSet::from([index]);
            ed.added = Some(index);
            ed.confirm_close = false;
            // Riga in fondo alla vista, senza superare lo scorrimento possibile.
            let y = ed.visible.iter().position(|&i| i == index).unwrap_or(0) as f32 * ROW_H;
            let max = (ed.visible.len() as f32 * ROW_H - ed.view_h).max(0.0);
            let y = (y + ROW_H - ed.view_h).clamp(0.0, max);
            ed.scroll = y;
            return Task::batch([
                operation::scroll_to(
                    LIST_ID,
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                ),
                operation::focus(NEW_KEY_ID),
            ]);
        }
        Edit::Delete => {
            if ed.selected.is_empty() {
                ed.status = "Seleziona prima una voce (clic sul numero a sinistra).".into();
                return Task::none();
            }
            let selected = std::mem::take(&mut ed.selected);
            for &i in selected.iter().rev() {
                if i < ed.rows.len() {
                    let row = ed.rows.remove(i);
                    if let Some(span) = row.entry.span {
                        ed.deleted.push(span);
                    }
                }
            }
            ed.added = None;
            ed.confirm_close = false;
            ed.refresh();
            ed.status = format!("{} voci eliminate (non ancora salvate)", selected.len());
        }
        Edit::Save => {
            save(state);
        }
        Edit::Close => {
            if ed.dirty() {
                ed.confirm_close = true;
            } else {
                close_now(state);
            }
        }
        Edit::CloseAnswer(answer) => match answer {
            0 => {
                if save(state) {
                    close_now(state);
                }
            }
            1 => close_now(state),
            _ => ed.confirm_close = false,
        },
        Edit::Scroll(y, h) => {
            ed.scroll = y;
            ed.view_h = h;
        }
    }
    Task::none()
}

// ── Vista ────────────────────────────────────────────────────────────────

fn small<'a>(c: Chrome, label: &'static str, msg: Option<Msg>) -> Element<'a, Msg> {
    let mut b = iced::widget::button(text(label).size(13).color(c.text))
        .padding(Padding::from([6.0, 14.0]))
        .style(chrome_button_style(c, 4.0));
    if let Some(msg) = msg {
        b = b.on_press(msg);
    }
    b.into()
}

fn table_rows<'a>(ed: &'a BibEditor, c: Chrome) -> Element<'a, Msg> {
    let duplicates = ed.duplicates();
    let total = ed.visible.len();
    let first = ((ed.scroll / ROW_H).floor() as usize).min(total);
    let shown = ((ed.view_h.max(300.0) / ROW_H).ceil() as usize + 2).min(total - first);
    let mut list = column![Space::new().height(Length::Fixed(first as f32 * ROW_H))];
    for &index in &ed.visible[first..first + shown] {
        let r = &ed.rows[index];
        let selected = ed.selected.contains(&index);
        let changed = r.changed();
        let number = iced::widget::button(
            text(format!("{}{}", index + 1, if changed { "*" } else { "" }))
                .size(11)
                .color(if selected { Color::WHITE } else { c.text_dim }),
        )
        .on_press(Msg::BibEditor(Edit::Select(index)))
        .width(Length::Fixed(NUM_W))
        .padding(Padding::from([5.0, 4.0]))
        .style(move |_, status| iced::widget::button::Style {
            background: Some(Background::Color(if selected {
                Color::from_rgb(0.19, 0.55, 0.78)
            } else if matches!(status, iced::widget::button::Status::Hovered) {
                c.panel_alt
            } else {
                Color::TRANSPARENT
            })),
            text_color: c.text,
            ..Default::default()
        });
        let mut cells = row![number].spacing(2).align_y(iced::Alignment::Center);
        let bad_key = duplicates.contains_key(&r.cells[0].trim().to_lowercase())
            || table::invalid(&TableEntry::new(r.cells[0].trim())).is_some();
        for (col, (value, portion)) in r.cells.iter().zip(PORTIONS).enumerate() {
            let wrong = col == 0 && bad_key;
            let mut input = text_input("", value)
                .on_input(move |v| Msg::BibEditor(Edit::Cell(index, col, v)))
                .size(12)
                .padding(Padding::from([4.0, 5.0]))
                .width(Length::FillPortion(portion))
                .style(move |theme, status| {
                    let mut style = qt_line_edit_style(c)(theme, status);
                    if wrong {
                        style.border.color = RED;
                        style.value = RED;
                    }
                    style
                });
            if col == 0 && ed.added == Some(index) {
                input = input.id(NEW_KEY_ID);
            }
            cells = cells.push(input);
        }
        list = list.push(
            container(cells)
                .height(Length::Fixed(ROW_H))
                .align_y(iced::Alignment::Center),
        );
    }
    list = list.push(Space::new().height(Length::Fixed((total - first - shown) as f32 * ROW_H)));
    scrollable(list.width(Length::Fill).padding(Padding::ZERO.right(12.0)))
        .id(LIST_ID)
        .on_scroll(|v| Msg::BibEditor(Edit::Scroll(v.absolute_offset().y, v.bounds().height)))
        .height(Length::Fill)
        .into()
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let Some(ed) = &state.bib_editor else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let width = (state.window_size.0 - 60.0).clamp(640.0, 1400.0);
    let height = (state.window_size.1 - 120.0).max(360.0);
    let name = ed
        .path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let title = row![
        text(format!("Editor BibTeX — {name}"))
            .size(15)
            .color(c.text),
        text(
            ed.path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        )
        .size(11)
        .color(c.text_dim),
        Space::new().width(Length::Fill),
        text_input("Filtra voci…", &ed.filter)
            .on_input(|v| Msg::BibEditor(Edit::Filter(v)))
            .size(12)
            .width(Length::Fixed(240.0))
            .style(qt_line_edit_style(c)),
        text(if ed.visible.len() == ed.rows.len() {
            format!("{} voci", ed.rows.len())
        } else {
            format!("{} di {} voci", ed.visible.len(), ed.rows.len())
        })
        .size(12)
        .color(c.text_dim),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    let mut header = row![Space::new().width(Length::Fixed(NUM_W))].spacing(2);
    for (col, label) in HEADERS.iter().enumerate() {
        let arrow = match ed.sort {
            Some((c_, true)) if c_ == col => " ▲",
            Some((c_, false)) if c_ == col => " ▼",
            _ => "",
        };
        header = header.push(
            iced::widget::button(text(format!("{label}{arrow}")).size(12).color(c.text))
                .on_press(Msg::BibEditor(Edit::Sort(col)))
                .width(Length::FillPortion(PORTIONS[col]))
                .padding(Padding::from([4.0, 5.0]))
                .style(chrome_button_style(c, 0.0)),
        );
    }
    let header = container(header).padding(Padding::ZERO.right(12.0));
    let table = container(column![header, table_rows(ed, c)].spacing(2))
        .height(Length::Fill)
        .padding(2)
        .style(move |_| container::Style {
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        });
    let footer: Element<'_, Msg> = if ed.confirm_close {
        row![
            text("Modifiche non salvate. Salvare prima di chiudere?")
                .size(13)
                .color(RED),
            Space::new().width(Length::Fill),
            small(c, "Salva", Some(Msg::BibEditor(Edit::CloseAnswer(0)))),
            small(c, "Scarta", Some(Msg::BibEditor(Edit::CloseAnswer(1)))),
            small(c, "Annulla", Some(Msg::BibEditor(Edit::CloseAnswer(2)))),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
    } else {
        row![
            small(c, "Aggiungi voce", Some(Msg::BibEditor(Edit::Add))),
            small(
                c,
                "Elimina voce",
                (!ed.selected.is_empty()).then_some(Msg::BibEditor(Edit::Delete))
            ),
            text(ed.status.clone()).size(12).color(
                if ed.status.starts_with("Non salvato") || ed.status.starts_with("Salvataggio non")
                {
                    RED
                } else {
                    c.text_dim
                }
            ),
            Space::new().width(Length::Fill),
            small(c, "Salva", ed.dirty().then_some(Msg::BibEditor(Edit::Save))),
            small(c, "Chiudi", Some(Msg::BibEditor(Edit::Close))),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
    };
    let content = column![title, table, footer]
        .spacing(10)
        .height(Length::Fixed(height));
    sheet_tab::dialog(c, dark, content.into(), Msg::BibEditor(Edit::Close), width)
}

/// Vero se il tab aperto ha un contenuto diverso da `text`.
fn source_changed(state: &State, tab: TabId, text: &str) -> bool {
    state
        .documents
        .get(&tab)
        .is_some_and(|editor| editor.text() != text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    const SAMPLE: &str = "% commento iniziale\n@string{pub = \"Publisher\"}\n\n@book{knuth84,\n  author = {Donald E. Knuth},\n  title = {The TeXbook},\n  publisher = pub,\n  year = {1984},\n}\n\n@misc{site,\n  title = {50% coverage},\n  url = {https://example.com},\n}\n% coda\n";

    #[test]
    fn edit_add_delete_save_on_disk() {
        let env = Env::new("bib-editor-disco");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = env.file("refs.bib");
        std::fs::write(&path, SAMPLE).unwrap();
        let _ = open(&mut state, path.clone());
        let ed = state.bib_editor.as_ref().unwrap();
        assert_eq!(ed.rows.len(), 2);
        assert_eq!(ed.rows[0].cells[0], "knuth84");
        assert_eq!(ed.rows[0].cells[5], "pub");
        assert!(!ed.dirty());
        // Anno cambiato, come il test di upstream.
        let _ = update(&mut state, Edit::Cell(0, 4, "1999".into()));
        // Filtro e ordinamento non cambiano i dati.
        let _ = update(&mut state, Edit::Filter("coverage".into()));
        assert_eq!(state.bib_editor.as_ref().unwrap().visible, vec![1]);
        let _ = update(&mut state, Edit::Filter(String::new()));
        let _ = update(&mut state, Edit::Sort(0));
        let _ = update(&mut state, Edit::Sort(0));
        assert_eq!(
            state.bib_editor.as_ref().unwrap().visible,
            vec![1, 0],
            "chiave discendente"
        );
        // Nuova voce con chiave doppia: il salvataggio è permesso, una chiave con spazi no.
        let _ = update(&mut state, Edit::Add);
        let ed = state.bib_editor.as_ref().unwrap();
        assert_eq!(ed.rows[2].cells[0], "newkey1");
        assert_eq!(ed.added, Some(2));
        let _ = update(&mut state, Edit::Cell(2, 0, "con spazio".into()));
        let _ = update(&mut state, Edit::Save);
        assert!(
            state
                .bib_editor
                .as_ref()
                .unwrap()
                .status
                .starts_with("Non salvato")
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            SAMPLE,
            "nulla scritto"
        );
        let _ = update(&mut state, Edit::Cell(2, 0, "rossi2020".into()));
        let _ = update(&mut state, Edit::Cell(2, 1, "inproceedings".into()));
        let _ = update(&mut state, Edit::Cell(2, 2, "Mario Rossi".into()));
        let _ = update(&mut state, Edit::Cell(2, 5, "Atti del convegno".into()));
        // Elimina «site».
        let _ = update(&mut state, Edit::Select(1));
        let _ = update(&mut state, Edit::Delete);
        let _ = update(&mut state, Edit::Save);
        let saved = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            saved,
            "% commento iniziale\n@string{pub = \"Publisher\"}\n\n@book{knuth84,\n  author = {Donald E. Knuth},\n  title = {The TeXbook},\n  publisher = pub,\n  year = {1999},\n}\n\n% coda\n\n@inproceedings{rossi2020,\n  author = {Mario Rossi},\n  booktitle = {Atti del convegno},\n}\n"
        );
        let ed = state.bib_editor.as_ref().unwrap();
        assert!(!ed.dirty() && ed.rows.len() == 2);
        // Chiudere senza modifiche chiude subito; con modifiche chiede.
        let _ = update(&mut state, Edit::Cell(0, 3, "Altro".into()));
        let _ = update(&mut state, Edit::Close);
        assert!(state.bib_editor.as_ref().unwrap().confirm_close);
        let _ = update(&mut state, Edit::CloseAnswer(2));
        assert!(state.bib_editor.is_some());
        let _ = update(&mut state, Edit::Close);
        let _ = update(&mut state, Edit::CloseAnswer(1));
        assert!(state.bib_editor.is_none());
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("The TeXbook"),
            "scartato"
        );
    }

    #[test]
    fn menu_picks_the_open_bib_and_edits_through_the_tab() {
        let env = Env::new("bib-editor-scheda");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let dir = env.file("progetto");
        std::fs::create_dir_all(&dir).unwrap();
        let bib = dir.join("refs.bib");
        std::fs::write(&bib, SAMPLE).unwrap();
        std::fs::write(dir.join("main.tex"), "\\cite{knuth84}\n").unwrap();
        // Dal .tex: l'unico .bib della cartella.
        assert!(state.open_path_at(dir.join("main.tex"), 1, 1));
        let _ = crate::run_action(&mut state, Action::BibEditor);
        assert_eq!(
            state.bib_editor.as_ref().map(|e| e.path.clone()),
            Some(bib.clone())
        );
        close_now(&mut state);
        // Due .bib: si sceglie.
        std::fs::write(dir.join("altri.bib"), "@misc{x, title={y}}\n").unwrap();
        let _ = crate::run_action(&mut state, Action::BibEditor);
        assert_eq!(state.chooser.as_ref().map(|c| c.items.len()), Some(2));
        let _ = crate::update(&mut state, Msg::ChooserPick(1));
        assert_eq!(
            state.bib_editor.as_ref().map(|e| e.path.clone()),
            Some(bib.clone())
        );
        close_now(&mut state);
        // Aperto in una scheda con modifiche non salvate: si parte da quelle
        // e la modifica passa dalla scheda.
        assert!(state.open_path_at(bib.clone(), 1, 1));
        let tab = state.active().unwrap();
        state.edit_tab(tab, |_, _| {
            Some(textops::Edit {
                start: 0,
                end: 0,
                text: "% nuovo\n".into(),
                selection: (0, 0),
            })
        });
        let _ = crate::run_action(&mut state, Action::BibEditor);
        let _ = update(&mut state, Edit::Cell(1, 3, "Copertura".into()));
        let _ = update(&mut state, Edit::Save);
        let text = state.documents[&tab].text().to_string();
        assert!(text.starts_with("% nuovo\n% commento iniziale"));
        assert!(text.contains("title = {Copertura}"));
        assert_eq!(
            std::fs::read_to_string(&bib).unwrap(),
            text,
            "scheda salvata"
        );
        let _ = update(&mut state, Edit::Close);
        assert!(state.bib_editor.is_none());
    }
}
