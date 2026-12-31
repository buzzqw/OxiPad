//! Confronta e unisci (P-05), come `plugins/compare_plugin.py`: due (o tre)
//! sorgenti scelte tra le schede aperte, un file o gli appunti; ignora
//! spazi (nessuno / a fine riga / tutti); differenze con contatore e
//! statistiche +aggiunte −rimosse ~cambiate, «▲ Prec.» / «Succ. ▼»,
//! «Copia B ➔ A», «Copia A ➔ B», «Annulla», «⟳ Aggiorna»; evidenziazione
//! dei caratteri cambiati; confronto a 3 vie con una base (conflitti in
//! arancione); «Modifica inline»; «Salva A/B su file», «✅ Salva modifiche
//! negli editor». Scorciatoie come upstream: Alt+←/→ copia, Alt+↑/↓
//! naviga, Ctrl+Z annulla, F5 aggiorna, Esc chiude.
//!
//! Meglio di upstream: le righe sono disegnate solo nella parte visibile
//! (nessun limite di lunghezza; prima OxiPad si fermava a 2000 righe), i
//! numeri di riga stanno su ogni lato, «Modifica inline» modifica la riga
//! cliccata due volte senza riallineare a mano.

use std::ops::Range;

use iced::widget::{column, row};
use similar::{DiffTag, capture_diff_slices};

use super::*;

pub const VIEW_ID: &str = "oxipad-compare-view";
pub const EDIT_ID: &str = "oxipad-compare-edit";
const ROW_H: f32 = 18.0;
const UNDO_LIMIT: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    Tab(TabId),
    File(PathBuf),
    Clipboard,
    /// Testo dato (risposta AI per «↔ Diff»).
    Text,
}

#[derive(Debug, Clone)]
pub struct Source {
    pub name: String,
    pub text: String,
    pub origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    A,
    B,
    Base,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ws {
    #[default]
    None,
    Trailing,
    All,
}

impl Ws {
    const ALL: [Ws; 3] = [Ws::None, Ws::Trailing, Ws::All];
}

impl std::fmt::Display for Ws {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::i18n::tr(match self {
            Ws::None => "Non ignorare",
            Ws::Trailing => "Spazi a fine riga",
            Ws::All => "Tutti gli spazi",
        }))
    }
}

/// Voce delle tendine delle sorgenti (indice, etichetta).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice(pub usize, pub String);

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::i18n::tr(self.1.as_str()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Delete,
    Insert,
    Replace,
    /// 3 vie: cambia solo A, solo B, entrambi allo stesso modo, conflitto.
    AOnly,
    BOnly,
    Same,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub a: Range<usize>,
    pub b: Range<usize>,
    pub base: Range<usize>,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub a: Option<usize>,
    pub base: Option<usize>,
    pub b: Option<usize>,
    pub hunk: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct CompareUi {
    pub sources: Vec<Source>,
    pub a: usize,
    pub b: usize,
    pub base: usize,
    pub ws: Ws,
    pub three_way: bool,
    pub lines_a: Vec<String>,
    pub lines_b: Vec<String>,
    pub lines_base: Vec<String>,
    pub hunks: Vec<Hunk>,
    pub rows: Vec<Row>,
    pub current: Option<usize>,
    pub stats: (usize, usize, usize),
    undo: Vec<(Vec<String>, Vec<String>)>,
    pub edit_mode: bool,
    pub editing: Option<(Side, usize, String)>,
    scroll_y: f32,
    view_h: f32,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Pick(Side, Choice),
    PickFile(Side),
    FilePicked(Side, Option<PathBuf>),
    Clipboard(Side),
    ClipboardRead(Side, Option<String>),
    Swap,
    Ws(Ws),
    ThreeWay(bool),
    Run,
    Prev,
    Next,
    Select(usize),
    CopyToA,
    CopyToB,
    Undo,
    Refresh,
    InlineMode(bool),
    LineOpen(Side, usize),
    LineText(String),
    LineSubmit,
    Save(Side),
    Saved(Side, Option<PathBuf>),
    ApplyToEditors,
    Scrolled(f32, f32),
    Close,
}

fn split_lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_string).collect()
}

fn strip_end(line: &str) -> &str {
    line.trim_end_matches(['\n', '\r'])
}

fn prep(lines: &[String], ws: Ws) -> Vec<String> {
    lines
        .iter()
        .map(|line| match ws {
            Ws::None => line.clone(),
            Ws::Trailing => line.trim_end().to_string(),
            Ws::All => line.chars().filter(|c| !c.is_whitespace()).collect(),
        })
        .collect()
}

type Ops = Vec<(DiffTag, Range<usize>, Range<usize>)>;

fn ops(old: &[String], new: &[String]) -> Ops {
    capture_diff_slices(similar::Algorithm::Myers, old, new)
        .iter()
        .map(similar::DiffOp::as_tag_tuple)
        .collect()
}

/// Riga del secondo testo corrispondente a una riga uguale del primo.
fn translate(ops: &Ops, at: usize) -> Option<usize> {
    ops.iter().find_map(|(tag, old, new)| {
        (*tag == DiffTag::Equal && old.contains(&at)).then(|| new.start + (at - old.start))
    })
}

/// Intervallo del secondo testo che corrisponde a `lo..hi` del primo,
/// confini di blocco compresi (inserimenti nel punto `lo`/`hi` inclusi).
fn side_range(ops: &Ops, lo: usize, hi: usize) -> Range<usize> {
    // Oltre l'ultima operazione (inserimento in fondo): fine del testo.
    let tail = ops.last().map_or(0, |(_, _, new)| new.end);
    let start = ops
        .iter()
        .find(|(_, old, _)| lo < old.end || (old.is_empty() && old.start == lo))
        .map_or(tail, |(tag, old, new)| {
            if *tag == DiffTag::Equal {
                new.start + (lo - old.start)
            } else {
                new.start
            }
        });
    let end = ops
        .iter()
        .rev()
        .find(|(_, old, _)| {
            (old.start < hi && hi <= old.end) || (old.is_empty() && old.start == hi)
        })
        .map_or(start, |(tag, old, new)| {
            if *tag == DiffTag::Equal {
                new.start + (hi - old.start)
            } else {
                new.end
            }
        });
    start..end.max(start)
}

impl CompareUi {
    pub fn new(sources: Vec<Source>, a: usize, b: usize) -> Self {
        let mut ui = Self {
            base: a,
            sources,
            a,
            b,
            ws: Ws::None,
            three_way: false,
            lines_a: Vec::new(),
            lines_b: Vec::new(),
            lines_base: Vec::new(),
            hunks: Vec::new(),
            rows: Vec::new(),
            current: None,
            stats: (0, 0, 0),
            undo: Vec::new(),
            edit_mode: false,
            editing: None,
            scroll_y: 0.0,
            view_h: 600.0,
        };
        ui.load();
        ui
    }

    /// Righe di lavoro dalle sorgenti scelte, poi il confronto.
    fn load(&mut self) {
        self.lines_a = split_lines(&self.sources[self.a].text);
        self.lines_b = split_lines(&self.sources[self.b].text);
        self.lines_base = split_lines(&self.sources[self.base].text);
        self.undo.clear();
        self.editing = None;
        self.run();
    }

    /// Le modifiche (unioni, righe modificate) tornano nelle sorgenti.
    fn store(&mut self) {
        let a = self.lines_a.concat();
        let b = self.lines_b.concat();
        self.sources[self.a].text = a;
        if self.b != self.a {
            self.sources[self.b].text = b;
        }
    }

    pub fn run(&mut self) {
        let pa = prep(&self.lines_a, self.ws);
        let pb = prep(&self.lines_b, self.ws);
        self.hunks.clear();
        self.rows.clear();
        if self.three_way {
            self.run_three_way(&pa, &pb);
        } else {
            self.run_two_way(&pa, &pb);
        }
        self.current = match self.current {
            _ if self.hunks.is_empty() => None,
            Some(index) => Some(index.min(self.hunks.len() - 1)),
            None => Some(0),
        };
    }

    fn run_two_way(&mut self, pa: &[String], pb: &[String]) {
        let (mut added, mut deleted, mut changed) = (0, 0, 0);
        for (tag, old, new) in ops(pa, pb) {
            let kind = match tag {
                DiffTag::Equal => {
                    for (i, j) in old.clone().zip(new.clone()) {
                        self.rows.push(Row {
                            a: Some(i),
                            base: None,
                            b: Some(j),
                            hunk: None,
                        });
                    }
                    continue;
                }
                DiffTag::Delete => Kind::Delete,
                DiffTag::Insert => Kind::Insert,
                DiffTag::Replace => Kind::Replace,
            };
            match kind {
                Kind::Delete => deleted += old.len(),
                Kind::Insert => added += new.len(),
                _ => {
                    added += new.len();
                    deleted += old.len();
                    changed += old.len().min(new.len());
                }
            }
            let hunk = self.hunks.len();
            for k in 0..old.len().max(new.len()) {
                self.rows.push(Row {
                    a: (k < old.len()).then_some(old.start + k),
                    base: None,
                    b: (k < new.len()).then_some(new.start + k),
                    hunk: Some(hunk),
                });
            }
            self.hunks.push(Hunk {
                a: old,
                b: new,
                base: 0..0,
                kind,
            });
        }
        self.stats = (added, deleted, changed);
    }

    fn run_three_way(&mut self, pa: &[String], pb: &[String]) {
        let pbase = prep(&self.lines_base, self.ws);
        let ops_a = ops(&pbase, pa);
        let ops_b = ops(&pbase, pb);
        let mut changes: Vec<(usize, usize)> = ops_a
            .iter()
            .chain(&ops_b)
            .filter(|(tag, _, _)| *tag != DiffTag::Equal)
            .map(|(_, old, _)| (old.start, old.end))
            .collect();
        changes.sort_unstable();
        let mut blocks: Vec<(usize, usize)> = Vec::new();
        for (lo, hi) in changes {
            match blocks.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => blocks.push((lo, hi)),
            }
        }
        let (mut conflicts, mut only, mut same) = (0, 0, 0);
        let mut at = 0;
        let push_equal = |rows: &mut Vec<Row>, from: usize, to: usize| {
            for i in from..to {
                rows.push(Row {
                    a: translate(&ops_a, i),
                    base: Some(i),
                    b: translate(&ops_b, i),
                    hunk: None,
                });
            }
        };
        for (lo, hi) in blocks {
            push_equal(&mut self.rows, at, lo);
            let a = side_range(&ops_a, lo, hi);
            let b = side_range(&ops_b, lo, hi);
            let base_lines = &pbase[lo..hi];
            let kind = if pa[a.clone()] == *base_lines {
                only += 1;
                Kind::BOnly
            } else if pb[b.clone()] == *base_lines {
                only += 1;
                Kind::AOnly
            } else if pa[a.clone()] == pb[b.clone()] {
                same += 1;
                Kind::Same
            } else {
                conflicts += 1;
                Kind::Conflict
            };
            let hunk = self.hunks.len();
            for k in 0..a.len().max(b.len()).max(hi - lo) {
                self.rows.push(Row {
                    a: (k < a.len()).then_some(a.start + k),
                    base: (k < hi - lo).then_some(lo + k),
                    b: (k < b.len()).then_some(b.start + k),
                    hunk: Some(hunk),
                });
            }
            self.hunks.push(Hunk {
                a,
                b,
                base: lo..hi,
                kind,
            });
            at = hi;
        }
        push_equal(&mut self.rows, at, pbase.len());
        self.stats = (only, same, conflicts);
    }

    fn remember(&mut self) {
        self.undo.push((self.lines_a.clone(), self.lines_b.clone()));
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    /// Copia il blocco corrente da A a B (`to_b`) o da B ad A.
    pub fn copy(&mut self, to_b: bool) -> bool {
        let Some(hunk) = self
            .current
            .and_then(|index| self.hunks.get(index))
            .cloned()
        else {
            return false;
        };
        self.remember();
        if to_b {
            let lines = self.lines_a[hunk.a.clone()].to_vec();
            self.lines_b.splice(hunk.b, lines);
        } else {
            let lines = self.lines_b[hunk.b.clone()].to_vec();
            self.lines_a.splice(hunk.a, lines);
        }
        self.store();
        self.run();
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some((a, b)) = self.undo.pop() else {
            return false;
        };
        self.lines_a = a;
        self.lines_b = b;
        self.store();
        self.run();
        true
    }

    fn row_of_hunk(&self, hunk: usize) -> Option<usize> {
        self.rows.iter().position(|row| row.hunk == Some(hunk))
    }

    fn lines(&self, side: Side) -> &Vec<String> {
        match side {
            Side::A => &self.lines_a,
            Side::B => &self.lines_b,
            Side::Base => &self.lines_base,
        }
    }

    fn label(&self) -> String {
        if self.hunks.is_empty() {
            return "Nessuna differenza".to_string();
        }
        let position = self.current.map_or(String::new(), |index| {
            format!("  [{}/{}]", index + 1, self.hunks.len())
        });
        format!(
            "{}: {}{position}",
            crate::i18n::tr("Differenze"),
            self.hunks.len()
        )
    }
}

fn scroll_to_current(ui: &CompareUi) -> Task<Msg> {
    let Some(row) = ui.current.and_then(|hunk| ui.row_of_hunk(hunk)) else {
        return Task::none();
    };
    let y = (row as f32 * ROW_H - ui.view_h / 3.0).max(0.0);
    operation::scroll_to(
        VIEW_ID,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(y),
        },
    )
}

fn tab_sources(state: &State) -> Vec<Source> {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .enumerate()
        .filter_map(|(index, tab)| {
            let editor = state.documents.get(&tab.id)?;
            let name = match &tab.title {
                oxi_ui_model::TabTitle::Name(name) => name.clone(),
                oxi_ui_model::TabTitle::Untitled => format!("(Tab {})", index + 1),
            };
            Some(Source {
                name,
                text: editor.text().to_string(),
                origin: Origin::Tab(tab.id),
            })
        })
        .collect()
}

/// Apre il confronto: A = scheda attiva, B = `other` (o la scheda dopo).
pub fn open(state: &mut State, other: Option<Source>) -> Task<Msg> {
    let mut sources = tab_sources(state);
    if sources.is_empty() {
        sources.push(Source {
            name: "(vuoto)".into(),
            text: String::new(),
            origin: Origin::Clipboard,
        });
    }
    let active = state.active();
    let a = sources
        .iter()
        .position(|source| Some(&source.origin) == active.map(Origin::Tab).as_ref())
        .unwrap_or(0);
    let b = match other {
        Some(source) => {
            sources.push(source);
            sources.len() - 1
        }
        None if sources.len() > 1 => (a + 1) % sources.len(),
        None => a,
    };
    state.compare = Some(CompareUi::new(sources, a, b));
    state.set_editor_keyboard(false);
    scroll_to_current(state.compare.as_ref().expect("appena aperto"))
}

pub fn file_source(path: &Path) -> Result<Source, String> {
    const MAX_COMPARE_BYTES: u64 = 4 * 1024 * 1024;
    if let Ok(meta) = fs::metadata(path)
        && meta.len() > MAX_COMPARE_BYTES
    {
        return Err(format!(
            "File troppo grande per il confronto (max 4 MB): {}",
            path.display()
        ));
    }
    // Stessa decodifica dell'apertura: BOM e codifiche non UTF-8 non devono
    // comparire come differenze né finire nel testo unito.
    let (editor, _, _) = app::state_documents::open_file_editor(path)
        .map_err(|error| format!("Errore lettura file: {error}"))?;
    Ok(Source {
        name: format!(
            "[File] {}",
            path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned()
            )
        ),
        text: editor.text().to_string(),
        origin: Origin::File(path.to_path_buf()),
    })
}

fn set_side(ui: &mut CompareUi, side: Side, index: usize) {
    match side {
        Side::A => ui.a = index,
        Side::B => ui.b = index,
        Side::Base => ui.base = index,
    }
    ui.current = None;
    ui.load();
}

fn add_source(ui: &mut CompareUi, side: Side, source: Source) {
    // Gli appunti sostituiscono la voce «[Appunti]» precedente.
    let index = match ui
        .sources
        .iter()
        .position(|s| s.origin == source.origin && source.origin == Origin::Clipboard)
    {
        Some(index) => {
            ui.sources[index] = source;
            index
        }
        None => {
            ui.sources.push(source);
            ui.sources.len() - 1
        }
    };
    set_side(ui, side, index);
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    if matches!(edit, Edit::Close) {
        state.compare = None;
        state.set_editor_keyboard(true);
        // Modifiche esterne arrivate durante il confronto.
        follow_file_tick(state);
        return Task::none();
    }
    if let Edit::ApplyToEditors = edit {
        return apply_to_editors(state);
    }
    let Some(ui) = state.compare.as_mut() else {
        return Task::none();
    };
    match edit {
        Edit::Pick(side, Choice(index, _)) => set_side(ui, side, index),
        Edit::PickFile(side) => {
            return Task::perform(open_dialog(), move |paths| {
                Msg::Compare(Edit::FilePicked(side, paths.into_iter().next()))
            });
        }
        Edit::FilePicked(side, Some(path)) => match file_source(&path) {
            Ok(source) => add_source(ui, side, source),
            Err(error) => state.status = error,
        },
        Edit::FilePicked(_, None) => {}
        Edit::Clipboard(side) => {
            return iced::clipboard::read()
                .map(move |text| Msg::Compare(Edit::ClipboardRead(side, text)));
        }
        Edit::ClipboardRead(side, text) => match text.filter(|text| !text.is_empty()) {
            Some(text) => add_source(
                ui,
                side,
                Source {
                    name: "[Appunti]".into(),
                    text,
                    origin: Origin::Clipboard,
                },
            ),
            None => state.status = "Appunti vuoti: gli appunti non contengono testo.".into(),
        },
        Edit::Swap => {
            std::mem::swap(&mut ui.a, &mut ui.b);
            ui.load();
        }
        Edit::Ws(ws) => {
            ui.ws = ws;
            ui.run();
        }
        Edit::ThreeWay(on) => {
            ui.three_way = on;
            ui.current = None;
            ui.run();
        }
        Edit::Run => ui.run(),
        Edit::Prev | Edit::Next => {
            let count = ui.hunks.len();
            if count == 0 {
                return Task::none();
            }
            let current = ui.current.unwrap_or(0);
            ui.current = Some(if matches!(edit, Edit::Next) {
                (current + 1) % count
            } else {
                (current + count - 1) % count
            });
            return scroll_to_current(ui);
        }
        Edit::Select(hunk) => ui.current = Some(hunk),
        Edit::CopyToA | Edit::CopyToB => {
            if ui.three_way && matches!(edit, Edit::CopyToA | Edit::CopyToB) && ui.a == ui.b {
                return Task::none();
            }
            if ui.copy(matches!(edit, Edit::CopyToB)) {
                return scroll_to_current(ui);
            }
        }
        Edit::Undo => {
            if !ui.undo() {
                state.status = "Confronto: niente da annullare".into();
            }
        }
        Edit::Refresh => {
            // Le sorgenti si rileggono: schede dal testo attuale, file dal disco.
            for index in 0..ui.sources.len() {
                let fresh = match &ui.sources[index].origin {
                    Origin::Tab(tab) => state.documents.get(tab).map(|e| e.text().to_string()),
                    Origin::File(path) => fs::read(path)
                        .ok()
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
                    Origin::Clipboard | Origin::Text => None,
                };
                if let Some(text) = fresh {
                    ui.sources[index].text = text;
                }
            }
            ui.load();
            state.status = "Confronto aggiornato dalle sorgenti".into();
        }
        Edit::InlineMode(on) => {
            ui.edit_mode = on;
            ui.editing = None;
        }
        Edit::LineOpen(side, line) => {
            if ui.edit_mode && side != Side::Base {
                let text = ui
                    .lines(side)
                    .get(line)
                    .map(|line| strip_end(line).to_string())
                    .unwrap_or_default();
                ui.editing = Some((side, line, text));
                return operation::focus(EDIT_ID);
            }
        }
        Edit::LineText(value) => {
            if let Some((_, _, text)) = &mut ui.editing {
                *text = value;
            }
        }
        Edit::LineSubmit => {
            if let Some((side, line, text)) = ui.editing.take() {
                ui.remember();
                let lines = if side == Side::A {
                    &mut ui.lines_a
                } else {
                    &mut ui.lines_b
                };
                if let Some(old) = lines.get_mut(line) {
                    let ending = &old[strip_end(old).len()..];
                    *old = format!("{text}{ending}");
                }
                ui.store();
                ui.run();
            }
        }
        Edit::Save(side) => {
            let name = ui.sources[if side == Side::A { ui.a } else { ui.b }]
                .name
                .clone();
            let name = name.trim_start_matches("[File] ").to_string();
            return Task::perform(save_as_dialog(name), move |path| {
                Msg::Compare(Edit::Saved(side, path))
            });
        }
        Edit::Saved(side, Some(path)) => {
            let text = if side == Side::A {
                ui.lines_a.concat()
            } else {
                ui.lines_b.concat()
            };
            state.status = match fs::write(&path, text) {
                Ok(()) => format!("Salvato: {}", path.display()),
                Err(error) => format!("Errore scrittura file: {error}"),
            };
        }
        Edit::Saved(_, None) => {}
        Edit::Scrolled(y, h) => {
            ui.scroll_y = y;
            ui.view_h = h;
        }
        Edit::ApplyToEditors | Edit::Close => {}
    }
    Task::none()
}

/// Le sorgenti che sono schede ricevono il testo unito (un passo di
/// annullamento per scheda).
fn apply_to_editors(state: &mut State) -> Task<Msg> {
    let Some(ui) = &state.compare else {
        return Task::none();
    };
    let updates: Vec<(TabId, String)> = [ui.a, ui.b]
        .into_iter()
        .filter_map(|index| match &ui.sources[index].origin {
            Origin::Tab(tab) => Some((*tab, ui.sources[index].text.clone())),
            _ => None,
        })
        .collect();
    let mut applied = 0;
    for (tab, text) in updates {
        if let Some(editor) = state.documents.get_mut(&tab)
            && editor.text() != text
        {
            let length = editor.buffer().len_bytes();
            editor.set_selection(Selection {
                anchor: oxi_editor::ByteOffset(0),
                head: oxi_editor::ByteOffset(length),
            });
            editor.insert(&text);
            let modified = editor.is_modified();
            state
                .doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            state.model.apply(Command::SetModified { tab, modified });
            applied += 1;
        }
    }
    state.status = format!("Merge completato: modifiche applicate a {applied} tab.");
    Task::none()
}

/// Scorciatoie della finestra (Alt+frecce, Ctrl+Z, F5, Esc).
pub fn key(
    state: &mut State,
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    let ui = state.compare.as_ref()?;
    if ui.editing.is_some() {
        return matches!(key, keyboard::Key::Named(Named::Escape)).then(|| {
            if let Some(ui) = state.compare.as_mut() {
                ui.editing = None;
            }
            Task::none()
        });
    }
    let edit = match key {
        keyboard::Key::Named(Named::ArrowLeft) if modifiers.alt() => Edit::CopyToA,
        keyboard::Key::Named(Named::ArrowRight) if modifiers.alt() => Edit::CopyToB,
        keyboard::Key::Named(Named::ArrowUp) if modifiers.alt() => Edit::Prev,
        keyboard::Key::Named(Named::ArrowDown) if modifiers.alt() => Edit::Next,
        keyboard::Key::Named(Named::F5) => Edit::Refresh,
        keyboard::Key::Named(Named::Escape) => Edit::Close,
        keyboard::Key::Character(c) if modifiers.command() && c.as_str() == "z" => Edit::Undo,
        _ => return None,
    };
    Some(update(state, edit))
}

fn colors(kind: Kind, side: Side) -> Option<Color> {
    let rgba = |r, g, b, a| Some(Color::from_rgba8(r, g, b, a));
    match (kind, side) {
        (Kind::Delete, _) => rgba(0xe0, 0x50, 0x50, 0.28),
        (Kind::Insert, _) => rgba(0x4c, 0xaf, 0x50, 0.28),
        (Kind::Replace, _) => rgba(0x30, 0x8c, 0xc6, 0.25),
        (Kind::Conflict, _) => rgba(0xff, 0x98, 0x00, 0.35),
        (Kind::Same, Side::Base) => rgba(0xe0, 0x50, 0x50, 0.18),
        (Kind::Same, _) => rgba(0x4c, 0xaf, 0x50, 0.22),
        (Kind::AOnly, Side::A) | (Kind::BOnly, Side::B) => rgba(0x4c, 0xaf, 0x50, 0.28),
        (Kind::AOnly | Kind::BOnly, Side::Base) => rgba(0xe0, 0x50, 0x50, 0.18),
        (Kind::AOnly | Kind::BOnly, _) => None,
    }
}

/// Pezzi di una riga con i caratteri cambiati rispetto all'altra.
fn char_spans(line: &str, other: &str, old_side: bool) -> Vec<(String, bool)> {
    if line.len() > 2000 || other.len() > 2000 {
        return vec![(line.to_string(), false)];
    }
    let (old, new) = if old_side {
        (line, other)
    } else {
        (other, line)
    };
    let diff = similar::TextDiff::from_chars(old, new);
    // Righe che non si somigliano: segnare i caratteri sarebbe solo rumore.
    if diff.ratio() < 0.5 {
        return vec![(line.to_string(), false)];
    }
    let mut spans: Vec<(String, bool)> = Vec::new();
    for change in diff.iter_all_changes() {
        let mine = match change.tag() {
            similar::ChangeTag::Equal => Some(false),
            similar::ChangeTag::Delete if old_side => Some(true),
            similar::ChangeTag::Insert if !old_side => Some(true),
            _ => None,
        };
        if let Some(changed) = mine {
            match spans.last_mut() {
                Some((text, flag)) if *flag == changed => text.push_str(change.value()),
                _ => spans.push((change.value().to_string(), changed)),
            }
        }
    }
    spans
}

fn cell<'a>(
    ui: &'a CompareUi,
    c: Chrome,
    side: Side,
    row: &Row,
    width: Length,
) -> Element<'a, Msg> {
    let index = match side {
        Side::A => row.a,
        Side::B => row.b,
        Side::Base => row.base,
    };
    let hunk = row.hunk.and_then(|h| ui.hunks.get(h));
    let current = row.hunk.is_some() && row.hunk == ui.current;
    let mut background = hunk.and_then(|hunk| colors(hunk.kind, side));
    if current && let Some(color) = &mut background {
        color.a = (color.a * 1.8).min(0.6);
    }
    let number = text(index.map_or(String::new(), |i| (i + 1).to_string()))
        .size(11)
        .font(Font::MONOSPACE)
        .color(c.text_dim)
        .width(Length::Fixed(42.0))
        .align_x(iced::alignment::Horizontal::Right);
    let content: Element<'a, Msg> = match (&ui.editing, index) {
        (Some((edit_side, line, value)), Some(i)) if *edit_side == side && *line == i => {
            text_input("", value)
                .id(EDIT_ID)
                .on_input(|value| Msg::Compare(Edit::LineText(value)))
                .on_submit(Msg::Compare(Edit::LineSubmit))
                .size(12)
                .font(Font::MONOSPACE)
                .padding(Padding::from([0.0, 2.0]))
                .into()
        }
        (_, Some(i)) => {
            let line = strip_end(&ui.lines(side)[i]);
            let other = match (hunk.map(|h| h.kind), side) {
                (Some(Kind::Replace), Side::A) => row.b.map(|j| strip_end(&ui.lines_b[j])),
                (Some(Kind::Replace), Side::B) => row.a.map(|j| strip_end(&ui.lines_a[j])),
                _ => None,
            };
            let strong = background.map(|color| Color { a: 0.6, ..color });
            let spans: Vec<iced::widget::text::Span<'a, Msg>> = match other {
                Some(other) => char_spans(line, other, side == Side::A)
                    .into_iter()
                    .map(|(piece, changed)| {
                        let span = iced::widget::span(piece).color(c.text);
                        match (changed, strong) {
                            (true, Some(color)) => span.background(color),
                            _ => span,
                        }
                    })
                    .collect(),
                None => vec![iced::widget::span(line.replace('\t', "    ")).color(c.text)],
            };
            iced::widget::rich_text(spans)
                .size(12)
                .font(Font::MONOSPACE)
                .wrapping(iced::widget::text::Wrapping::None)
                .into()
        }
        (_, None) => Space::new().into(),
    };
    let body =
        container(row![number, Space::new().width(6), content].align_y(iced::Alignment::Center))
            .height(Length::Fixed(ROW_H))
            .width(width)
            .clip(true)
            .style(move |_| container::Style {
                background: background.map(Background::Color),
                ..Default::default()
            });
    let mut area = mouse_area(body);
    if let Some(hunk) = row.hunk {
        area = area.on_press(Msg::Compare(Edit::Select(hunk)));
    }
    if let Some(i) = index
        && ui.edit_mode
    {
        area = area.on_double_click(Msg::Compare(Edit::LineOpen(side, i)));
    }
    area.into()
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let Some(ui) = &state.compare else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let button = |label: &str, message: Option<Msg>| -> Element<'_, Msg> {
        let mut b = iced::widget::button(text(label.to_string()).size(12))
            .padding(Padding::from([4.0, 9.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(message) = message {
            b = b.on_press(message);
        }
        b.into()
    };
    let choices: Vec<Choice> = ui
        .sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let duplicate = ui.sources.iter().filter(|s| s.name == source.name).count() > 1;
            Choice(
                index,
                if duplicate {
                    format!("{} ({})", source.name, index + 1)
                } else {
                    source.name.clone()
                },
            )
        })
        .collect();
    let chooser = |label: &'static str, side: Side, selected: usize| {
        row![
            text(label).size(12).color(c.text),
            iced::widget::pick_list(
                choices.clone(),
                choices.get(selected).cloned(),
                move |choice| Msg::Compare(Edit::Pick(side, choice))
            )
            .text_size(12)
            .width(Length::Fixed(210.0)),
            button("File…", Some(Msg::Compare(Edit::PickFile(side)))),
            button("Appunti", Some(Msg::Compare(Edit::Clipboard(side)))),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center)
    };
    let mut top = row![
        chooser("A:", Side::A, ui.a),
        iced::widget::tooltip(
            button("⇄", Some(Msg::Compare(Edit::Swap))),
            container(text("Scambia A/B").size(11))
                .padding(4)
                .style(container::rounded_box),
            iced::widget::tooltip::Position::Bottom,
        ),
        chooser("B:", Side::B, ui.b),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    top = top.push(Space::new().width(Length::Fill));
    let options = row![
        text("Ignora spazi:").size(12).color(c.text),
        iced::widget::pick_list(Ws::ALL, Some(ui.ws), |ws| Msg::Compare(Edit::Ws(ws)))
            .text_size(12),
        iced::widget::checkbox(ui.three_way)
            .label(crate::i18n::tr("A 3 vie"))
            .on_toggle(|on| Msg::Compare(Edit::ThreeWay(on)))
            .size(14)
            .text_size(12),
        button("⇄ Confronta", Some(Msg::Compare(Edit::Run))),
        Space::new().width(Length::Fill),
        if ui.three_way {
            Element::from(chooser("Base:", Side::Base, ui.base))
        } else {
            Space::new().into()
        },
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let stats = if ui.three_way {
        format!(
            "  {} di un lato  {} uguali  {} conflitti",
            ui.stats.0, ui.stats.1, ui.stats.2
        )
    } else {
        format!("  +{}  -{}  ~{}", ui.stats.0, ui.stats.1, ui.stats.2)
    };
    let has_hunk = ui.current.is_some();
    let navigation = row![
        text(ui.label()).size(12).color(c.text),
        text(stats).size(12).color(c.text_dim),
        Space::new().width(Length::Fill),
        button("▲ Prec.", has_hunk.then_some(Msg::Compare(Edit::Prev))),
        button("Succ. ▼", has_hunk.then_some(Msg::Compare(Edit::Next))),
        button(
            "Copia B ➔ A",
            has_hunk.then_some(Msg::Compare(Edit::CopyToA))
        ),
        button(
            "Copia A ➔ B",
            has_hunk.then_some(Msg::Compare(Edit::CopyToB))
        ),
        button(
            "Annulla",
            (!ui.undo.is_empty()).then_some(Msg::Compare(Edit::Undo))
        ),
        button("⟳ Aggiorna", Some(Msg::Compare(Edit::Refresh))),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let width = Length::FillPortion(1);
    let header = |side: Side, index: usize| {
        let prefix = match side {
            Side::A => "A",
            Side::B => "B",
            Side::Base => "Base",
        };
        container(
            text(format!("{prefix}: {}", ui.sources[index].name))
                .size(12)
                .color(c.text_dim),
        )
        .width(width)
        .padding(Padding::from([2.0, 6.0]))
    };
    let mut headers = row![header(Side::A, ui.a)].spacing(4);
    if ui.three_way {
        headers = headers.push(header(Side::Base, ui.base));
    }
    headers = headers.push(header(Side::B, ui.b));
    // Solo le righe visibili (più un margine) diventano widget.
    let first = ((ui.scroll_y / ROW_H) as usize).saturating_sub(20);
    let last = (first + (ui.view_h / ROW_H) as usize + 60).min(ui.rows.len());
    let mut lines = column![Space::new().height(Length::Fixed(first as f32 * ROW_H))];
    for row in &ui.rows[first.min(last)..last] {
        let mut cells = row![cell(ui, c, Side::A, row, width)].spacing(4);
        if ui.three_way {
            cells = cells.push(cell(ui, c, Side::Base, row, width));
        }
        cells = cells.push(cell(ui, c, Side::B, row, width));
        lines = lines.push(cells);
    }
    lines = lines.push(Space::new().height(Length::Fixed((ui.rows.len() - last) as f32 * ROW_H)));
    let view = container(
        scrollable(lines)
            .id(VIEW_ID)
            .on_scroll(|viewport| {
                Msg::Compare(Edit::Scrolled(
                    viewport.absolute_offset().y,
                    viewport.bounds().height,
                ))
            })
            .height(Length::Fill),
    )
    .height(Length::Fill)
    .style(move |_| container::Style {
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 3.0.into(),
        },
        ..Default::default()
    });
    let bottom = row![
        iced::widget::checkbox(ui.edit_mode)
            .label(crate::i18n::tr("Modifica inline"))
            .on_toggle(|on| Msg::Compare(Edit::InlineMode(on)))
            .size(14)
            .text_size(12),
        text(if ui.edit_mode {
            "doppio clic su una riga per modificarla, Invio conferma"
        } else {
            "Alt+←/→ copia, Alt+↑/↓ differenza, Ctrl+Z annulla, F5 aggiorna"
        })
        .size(11)
        .color(c.text_dim),
        Space::new().width(Length::Fill),
        button("Salva A su file", Some(Msg::Compare(Edit::Save(Side::A)))),
        button("Salva B su file", Some(Msg::Compare(Edit::Save(Side::B)))),
        button(
            "✅ Salva modifiche negli editor",
            Some(Msg::Compare(Edit::ApplyToEditors))
        ),
        settings_button(c, "Chiudi", Msg::Compare(Edit::Close)),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let panel = container(
        column![
            text("Confronta e unisci").size(18).color(c.text),
            top,
            options,
            navigation,
            headers,
            view,
            bottom,
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    container(mouse_area(panel).on_press(Msg::PanelPress))
        .padding(Padding::from([24.0, 24.0]))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(name: &str, text: &str) -> Source {
        Source {
            name: name.into(),
            text: text.into(),
            origin: Origin::Clipboard,
        }
    }

    #[test]
    fn two_way_aligns_counts_and_merges_both_ways_with_undo() {
        let mut ui = CompareUi::new(
            vec![source("a", "a\nb\nc\n"), source("b", "a\nx\nc\nd\n")],
            0,
            1,
        );
        assert_eq!(ui.hunks.len(), 2);
        assert_eq!(ui.hunks[0].kind, Kind::Replace);
        assert_eq!(ui.hunks[1].kind, Kind::Insert);
        assert_eq!(ui.stats, (2, 1, 1));
        assert_eq!(ui.label(), "Differenze: 2  [1/2]");
        assert_eq!(
            ui.rows[0],
            Row {
                a: Some(0),
                base: None,
                b: Some(0),
                hunk: None
            }
        );
        // Caratteri cambiati della riga sostituita.
        assert_eq!(
            char_spans("abc", "axc", true),
            vec![("a".into(), false), ("b".into(), true), ("c".into(), false)]
        );
        // A ➔ B finché non restano differenze; Annulla torna indietro.
        while ui.current.is_some() {
            assert!(ui.copy(true));
        }
        assert_eq!(ui.lines_b.concat(), "a\nb\nc\n");
        assert_eq!(ui.sources[1].text, "a\nb\nc\n");
        assert!(ui.undo() && ui.undo());
        assert_eq!(ui.lines_b.concat(), "a\nx\nc\nd\n");
        // B ➔ A sul primo blocco.
        assert!(ui.copy(false));
        assert_eq!(ui.lines_a.concat(), "a\nx\nc\n");
    }

    #[test]
    fn whitespace_modes_hide_space_only_changes() {
        let mut ui = CompareUi::new(
            vec![source("a", "x = 1\ny\n"), source("b", "x=1  \ny\n")],
            0,
            1,
        );
        assert_eq!(ui.hunks.len(), 1);
        ui.ws = Ws::Trailing;
        ui.run();
        assert_eq!(ui.hunks.len(), 1, "solo gli spazi finali sono ignorati");
        ui.ws = Ws::All;
        ui.run();
        assert!(ui.hunks.is_empty());
        assert_eq!(ui.label(), "Nessuna differenza");
    }

    #[test]
    fn three_way_finds_one_sided_changes_and_conflicts() {
        let base = "uno\ndue\ntre\nquattro\ncinque\n";
        let a = "uno\nDUE\ntre\nquattro\nCINQUE A\n";
        let b = "uno\ndue\ntre\nQUATTRO\nCINQUE B\n";
        let mut ui = CompareUi::new(
            vec![source("base", base), source("a", a), source("b", b)],
            1,
            2,
        );
        ui.base = 0;
        ui.three_way = true;
        ui.load();
        let kinds: Vec<Kind> = ui.hunks.iter().map(|h| h.kind).collect();
        assert_eq!(kinds, vec![Kind::AOnly, Kind::Conflict]);
        assert_eq!(ui.hunks[1].base, 3..5);
        assert_eq!(ui.hunks[1].a, 3..5);
        assert_eq!(ui.stats, (1, 0, 1));
        // Le righe uguali restano allineate sui tre lati.
        assert!(ui.rows.contains(&Row {
            a: Some(2),
            base: Some(2),
            b: Some(2),
            hunk: None
        }));
        // Risolvere il conflitto prendendo A: B diventa uguale ad A lì.
        ui.current = Some(1);
        assert!(ui.copy(true));
        assert_eq!(ui.lines_b.concat(), "uno\ndue\ntre\nquattro\nCINQUE A\n");
    }

    #[test]
    fn three_way_with_an_append_at_the_end_is_one_sided() {
        let base = "a\nb\n";
        let mut ui = CompareUi::new(vec![source("base", base), source("b", "a\nb\nc\n")], 0, 1);
        ui.base = 0;
        ui.three_way = true;
        ui.load();
        assert_eq!(ui.hunks.len(), 1);
        assert_eq!(ui.hunks[0].kind, Kind::BOnly);
        assert_eq!(ui.hunks[0].a, 2..2, "A non si ripete");
        assert_eq!(ui.hunks[0].b, 2..3);
        assert_eq!(ui.rows.len(), 3);
    }

    #[test]
    fn opening_from_the_menu_uses_the_tabs_and_applies_back() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("compare-merge");
        let (mut state, _) = fresh(&env, 2, Doc::Md);
        let _ = run_action(&mut state, Action::CompareMerge);
        let ui = state.compare.as_ref().expect("finestra aperta");
        assert!(ui.sources.len() >= 2);
        assert_ne!(ui.a, ui.b, "B è un'altra scheda");
        let a_tab = match ui.sources[ui.a].origin {
            Origin::Tab(tab) => tab,
            _ => panic!("A è la scheda attiva"),
        };
        if ui.current.is_some() {
            let _ = update(&mut state, Edit::CopyToA);
            let _ = update(&mut state, Edit::ApplyToEditors);
            let ui = state.compare.as_ref().unwrap();
            assert_eq!(state.documents[&a_tab].text(), ui.sources[ui.a].text);
            assert!(
                state.status.contains("Merge completato"),
                "{}",
                state.status
            );
        }
        let _ = update(&mut state, Edit::Close);
        assert!(state.compare.is_none());
    }
}
